use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use changeproof_core::evidence::Evidence;
use changeproof_core::{film, visual};
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::run::files;

/// Seconds past which a film is reported as too long for a reviewer.
pub const TOO_LONG: f64 = 60.0;

/// One page to draw: its file, its HTML and its size.
struct Drawing {
    png: PathBuf,
    html: String,
    w: u32,
    h: u32,
}

/// Makes `proof.mp4` from the plan: every beat is its own short video, joined at the end, and
/// `film-sheet.png` holds a still of every beat. Returns the second at which each criterion's chapter
/// starts. Writes nothing when the plan holds no recording.
pub fn video(plan: &film::Plan, out: &Path) -> Result<Vec<(String, f64)>> {
    if !plan.has_recording() {
        return Ok(Vec::new());
    }
    let work = out.join(".work").join("film");
    std::fs::create_dir_all(&work)?;
    let chrome = chrome()?;
    let crops = crops(plan, out, &work)?;
    let mut drawings = Vec::new();
    let mut parts = Vec::new();
    for (i, beat) in plan.beats.iter().enumerate() {
        let name = |what: &str| work.join(format!("{i:02}-{what}.png"));
        let mut add = |png: PathBuf, html: &str, w: u32, h: u32| {
            drawings.push(Drawing { png: png.clone(), html: based(html, out), w, h });
            png
        };
        match beat {
            film::Beat::Card { html, seconds } => {
                let png = add(name("card"), html, film::WIDTH, film::HEIGHT);
                parts.push(Part::Card { png, seconds: *seconds });
            }
            film::Beat::Clip { media, chapter, chrome: frame, pieces, verdict, hold, chrome_after } => {
                let frame = add(name("frame"), frame, film::WIDTH, film::HEIGHT);
                let frame_after = add(name("frame-after"), chrome_after, film::WIDTH, film::HEIGHT);
                let verdict = add(name("verdict"), verdict, film::BAND.w, film::BAND.h);
                let mut bands = Vec::new();
                for (k, piece) in pieces.iter().enumerate() {
                    let band = add(name(&format!("band-{k}")), &piece.band, film::BAND.w, film::BAND.h);
                    let chip = piece.chip.as_ref().map(|c| add(name(&format!("chip-{k}")), c, film::CHIP.w, film::CHIP.h));
                    bands.push((band, chip));
                }
                parts.push(Part::Clip {
                    hold: *hold,
                    media: out.join(media),
                    crop: crops.get(chapter).copied().flatten(),
                    pieces: pieces.clone(),
                    frame,
                    frame_after,
                    verdict,
                    bands,
                });
            }
        }
    }
    draw_all(&chrome, &drawings)?;
    let files: Vec<PathBuf> = (0..parts.len()).map(|i| work.join(format!("beat-{i:02}.mp4"))).collect();
    let jobs: Vec<(&Part, &PathBuf)> = parts.iter().zip(&files).collect();
    std::thread::scope(|scope| {
        let handles: Vec<_> = jobs
            .chunks(jobs.len().div_ceil(3).max(1))
            .map(|chunk| scope.spawn(move || chunk.iter().try_for_each(|(part, file)| part.encode(file))))
            .collect();
        handles.into_iter().try_for_each(|h| h.join().unwrap_or_else(|_| Err(anyhow::anyhow!("an encoding thread stopped"))))
    })?;
    let mut at = Vec::new();
    let mut clock = 0.0;
    for file in &files {
        at.push(clock);
        clock += duration(file)?;
    }
    join(&files, &work, &out.join("proof.mp4"))?;
    sheet(&out.join("proof.mp4"), plan, &at, &work, &out.join("film-sheet.png"))?;
    if clock > TOO_LONG {
        eprintln!(
            "the film takes {clock:.0} s; a reviewer watches about {TOO_LONG:.0} s: give fewer criteria a recording or shorten their steps"
        );
    }
    Ok(plan.starts.iter().map(|(criterion, beat)| (criterion.clone(), (at[*beat] * 10.0).round() / 10.0)).collect())
}

/// A beat, ready to encode.
enum Part {
    Card {
        png: PathBuf,
        seconds: f64,
    },
    Clip {
        hold: f64,
        media: PathBuf,
        crop: Option<Crop>,
        pieces: Vec<film::Piece>,
        frame: PathBuf,
        frame_after: PathBuf,
        verdict: PathBuf,
        bands: Vec<(PathBuf, Option<PathBuf>)>,
    },
}

impl Part {
    fn encode(&self, file: &Path) -> Result<()> {
        let mut command = ffmpeg();
        let graph = match self {
            Self::Card { png, seconds } => {
                command.args(["-loop", "1", "-framerate", "30", "-t", &format!("{seconds:.2}")]).arg("-i").arg(png);
                "[0:v]format=yuv420p[out]".to_owned()
            }
            Self::Clip { hold, media, crop, pieces, frame, frame_after, verdict, bands } => {
                let total: f64 = pieces.iter().map(film::Piece::seconds).sum::<f64>() + hold;
                let still = |command: &mut Command, png: &Path| {
                    command.args(["-loop", "1", "-framerate", "30", "-t", &format!("{total:.2}")]).arg("-i").arg(png);
                };
                command.arg("-i").arg(media);
                still(&mut command, frame);
                still(&mut command, frame_after);
                still(&mut command, verdict);
                let mut input = 4;
                let mut graph = String::new();
                let n = pieces.len();
                let _ = write!(graph, "[0:v]split={n}");
                for k in 0..n {
                    let _ = write!(graph, "[r{k}]");
                }
                graph.push(';');
                for (k, p) in pieces.iter().enumerate() {
                    let factor = p.play / (p.to - p.from).max(0.01);
                    let _ = write!(
                        graph,
                        "[r{k}]trim=start={:.3}:end={:.3},setpts=(PTS-STARTPTS)*{factor:.5},fps=30,tpad=stop_mode=clone:stop_duration={:.3}[p{k}];",
                        p.from, p.to, p.freeze
                    );
                }
                for k in 0..n {
                    let _ = write!(graph, "[p{k}]");
                }
                let zoom = crop.map(|(x, y, w, h)| format!("crop={w}:{h}:{x}:{y},")).unwrap_or_default();
                let s = film::STAGE;
                let _ = write!(
                    graph,
                    "concat=n={n}:v=1:a=0,tpad=stop_mode=clone:stop_duration={:.2},{zoom}scale={}:{}:force_original_aspect_ratio=decrease:flags=lanczos,setsar=1[rec];\
                     color=c=0x0f1115:s={}x{}:r=30:d={total:.2}[bg];[bg][rec]overlay=x={}+({}-w)/2:y={}+({}-h)/2:shortest=1[v0];",
                    hold,
                    s.w,
                    s.h,
                    film::WIDTH,
                    film::HEIGHT,
                    s.x,
                    s.w,
                    s.y,
                    s.h
                );
                let verdict_at = total - hold;
                let mut layer = 0;
                let mut over = |graph: &mut String, input: usize, x: u32, y: u32, when: &str| {
                    let _ = write!(graph, "[v{layer}][{input}:v]overlay={x}:{y}:enable='{when}'[v{}];", layer + 1);
                    layer += 1;
                };
                over(&mut graph, 1, 0, 0, &format!("lt(t,{verdict_at:.3})"));
                over(&mut graph, 2, 0, 0, &format!("gte(t,{verdict_at:.3})"));
                let b = film::BAND;
                let c = film::CHIP;
                let mut clock = 0.0;
                for ((band, chip), p) in bands.iter().zip(pieces) {
                    still(&mut command, band);
                    over(&mut graph, input, b.x, b.y, &format!("between(t,{clock:.3},{:.3})", clock + p.seconds() - 0.001));
                    input += 1;
                    if let Some(chip) = chip {
                        still(&mut command, chip);
                        over(&mut graph, input, c.x, c.y, &format!("between(t,{clock:.3},{:.3})", clock + p.play));
                        input += 1;
                    }
                    clock += p.seconds();
                }
                over(&mut graph, 3, b.x, b.y, &format!("gte(t,{verdict_at:.3})"));
                let _ = write!(graph, "[v{layer}]format=yuv420p[out]");
                graph
            }
        };
        command.args(["-filter_complex", &graph, "-map", "[out]", "-r", "30"]);
        encode_args(&mut command);
        command.arg(file);
        run(command, "compose a beat of the film")
    }
}

pub fn ffmpeg() -> Command {
    let mut command = Command::new(std::env::var("CHANGEPROOF_FFMPEG").unwrap_or_else(|_| "ffmpeg".to_owned()));
    command.args(["-y", "-nostdin", "-loglevel", "error"]);
    command
}

fn encode_args(command: &mut Command) {
    command.args([
        "-c:v",
        "libx264",
        "-preset",
        "veryfast",
        "-tune",
        "stillimage",
        "-crf",
        "21",
        "-pix_fmt",
        "yuv420p",
        "-g",
        "30",
        "-threads",
        "2",
    ]);
    command.args(["-fflags", "+bitexact", "-flags:v", "+bitexact", "-map_metadata", "-1"]);
}

pub fn run(mut command: Command, what: &str) -> Result<()> {
    let output = command.output().context("cannot run ffmpeg; install it or set CHANGEPROOF_FFMPEG")?;
    if !output.status.success() {
        bail!("ffmpeg could not {what}: {}", String::from_utf8_lossy(&output.stderr).trim());
    }
    Ok(())
}

/// Joins the beats, which share one encoding, without encoding them again.
fn join(files: &[PathBuf], work: &Path, target: &Path) -> Result<()> {
    let list = work.join("beats.txt");
    let text = files.iter().fold(String::new(), |mut text, f| {
        let _ = writeln!(text, "file '{}'", f.display());
        text
    });
    std::fs::write(&list, text)?;
    let mut command = ffmpeg();
    command.args(["-f", "concat", "-safe", "0", "-i"]).arg(&list).args(["-c", "copy", "-map_metadata", "-1", "-fflags", "+bitexact"]);
    command.arg(target);
    run(command, "join the beats")
}

/// One still of every beat, as it ends, on one sheet: what a person checks before anyone else sees the film.
fn sheet(film_file: &Path, plan: &film::Plan, at: &[f64], work: &Path, target: &Path) -> Result<()> {
    let mut stills = Vec::new();
    for (i, beat) in plan.beats.iter().enumerate() {
        let when = at[i] + (beat.seconds() - 0.4).max(0.1);
        let still = work.join(format!("still-{i:02}.png"));
        let mut command = ffmpeg();
        command.args(["-ss", &format!("{when:.2}")]).arg("-i").arg(film_file).args(["-frames:v", "1"]).arg(&still);
        run(command, "take a still")?;
        stills.push(still);
    }
    tile(&stills, target)
}

/// Puts pictures on one sheet, three to a row.
pub fn tile(stills: &[PathBuf], target: &Path) -> Result<()> {
    let columns = 3.min(stills.len()).max(1);
    let mut command = ffmpeg();
    for still in stills {
        command.arg("-i").arg(still);
    }
    let mut graph = String::new();
    let mut inputs = String::new();
    for i in 0..stills.len() {
        let _ = write!(graph, "[{i}:v]scale=640:360,format=rgb24[s{i}];");
        let _ = write!(inputs, "[s{i}]");
    }
    if stills.len() == 1 {
        graph.push_str("[s0]null[out]");
    } else {
        let layout: Vec<String> = (0..stills.len()).map(|i| format!("{}_{}", (i % columns) * 640, (i / columns) * 360)).collect();
        let _ = write!(graph, "{inputs}xstack=inputs={}:layout={}:fill=0x0f1115[out]", stills.len(), layout.join("|"));
    }
    command.args(["-filter_complex", &graph, "-map", "[out]", "-frames:v", "1"]).arg(target);
    run(command, "make the sheet of stills")
}

/// For every chapter, the part of its recordings to show: around what changes between the start and the end
/// of the new code's run, and between the old code's last screen and the new code's.
/// A part of a recording, as `(x, y, width, height)`.
type Crop = (u32, u32, u32, u32);

fn crops(plan: &film::Plan, out: &Path, work: &Path) -> Result<BTreeMap<usize, Option<Crop>>> {
    let mut by_chapter: BTreeMap<usize, Vec<(&str, &[film::Piece])>> = BTreeMap::new();
    for beat in &plan.beats {
        if let film::Beat::Clip { media, chapter, pieces, .. } = beat {
            by_chapter.entry(*chapter).or_default().push((media, pieces));
        }
    }
    let mut found = BTreeMap::new();
    for (chapter, clips) in by_chapter {
        let mut frames = Vec::new();
        for (k, (media, pieces)) in clips.iter().enumerate() {
            let (Some(first), Some(last)) = (pieces.first(), pieces.last()) else { continue };
            let settled = if pieces.len() > 1 { (first.to - 0.08).max(first.from) } else { first.from + 0.05 };
            let start = grab(&out.join(media), settled, &work.join(format!("crop-{chapter}-{k}-start.png")))?;
            let end = grab(&out.join(media), (last.to - 0.08).max(0.0), &work.join(format!("crop-{chapter}-{k}-end.png")))?;
            frames.push((start, end));
        }
        let mut areas = Vec::new();
        let mut size = None;
        if let Some((start, end)) = frames.last() {
            size = Some(end.dimensions());
            areas.extend(visual::compare(start, end).areas);
            if frames.len() > 1 && frames[0].1.dimensions() == end.dimensions() {
                areas.extend(visual::compare(&frames[0].1, end).areas);
            }
        }
        let crop = size.and_then(|(w, h)| visual::frame_around(&areas, w, h, 0.6));
        found.insert(chapter, crop);
    }
    Ok(found)
}

fn grab(media: &Path, at: f64, png: &Path) -> Result<image::RgbImage> {
    let mut command = ffmpeg();
    command.args(["-ss", &format!("{at:.3}")]).arg("-i").arg(media).args(["-frames:v", "1"]).arg(png);
    run(command, "take a frame for the zoom")?;
    if !png.exists() {
        let mut command = ffmpeg();
        command.args(["-sseof", "-0.1"]).arg("-i").arg(media).args(["-frames:v", "1"]).arg(png);
        run(command, "take the last frame for the zoom")?;
    }
    Ok(image::open(png).with_context(|| format!("cannot read {}", png.display()))?.to_rgb8())
}

/// How Chromium draws a film. Without the last flag a Linux Chromium puts every letter on a whole pixel, which leaves
/// uneven gaps in small text once the film enlarges it.
pub const DRAWING: [&str; 6] =
    ["--headless", "--no-sandbox", "--hide-scrollbars", "--disable-gpu", "--force-device-scale-factor=1", "--font-render-hinting=none"];

/// Draws every page, four at a time.
fn draw_all(chrome: &Path, drawings: &[Drawing]) -> Result<()> {
    let chunks: Vec<&[Drawing]> = drawings.chunks(drawings.len().div_ceil(4).max(1)).collect();
    std::thread::scope(|scope| {
        let handles: Vec<_> = chunks.iter().map(|chunk| scope.spawn(move || chunk.iter().try_for_each(|d| draw(chrome, d)))).collect();
        handles.into_iter().try_for_each(|h| h.join().unwrap_or_else(|_| Err(anyhow::anyhow!("a drawing thread stopped"))))
    })
}

/// Draws one page to a PNG of its size, transparent where the page draws nothing.
fn draw(chrome: &Path, drawing: &Drawing) -> Result<()> {
    let page = drawing.png.with_extension("html");
    std::fs::write(&page, &drawing.html)?;
    let output = Command::new(chrome)
        .args(DRAWING)
        .arg("--default-background-color=00000000")
        .arg(format!("--window-size={},{}", drawing.w, drawing.h))
        .arg(format!("--screenshot={}", drawing.png.display()))
        .arg(format!("file://{}", page.display()))
        .output()
        .with_context(|| format!("cannot run {}", chrome.display()))?;
    if !drawing.png.exists() {
        bail!("Chromium drew no page: {}", String::from_utf8_lossy(&output.stderr).trim());
    }
    Ok(())
}

/// A page whose pictures are named from the package folder, as the plan names them.
fn based(html: &str, out: &Path) -> String {
    let root = std::fs::canonicalize(out).unwrap_or_else(|_| out.to_path_buf());
    html.replacen("<head>", &format!("<head><base href=\"file://{}/\">", root.display()), 1)
}

/// The Chromium that draws the cards: `CHANGEPROOF_CHROME`, a browser on `PATH`, or a Playwright one.
pub fn chrome() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("CHANGEPROOF_CHROME") {
        return Ok(PathBuf::from(path));
    }
    for name in ["chrome-headless-shell", "chromium", "chromium-browser", "google-chrome"] {
        if let Ok(found) = which(name) {
            return Ok(found);
        }
    }
    let mut roots = vec![PathBuf::from("/opt/pw-browsers")];
    if let Some(home) = std::env::var_os("HOME") {
        roots.push(PathBuf::from(home).join(".cache/ms-playwright"));
    }
    for root in roots {
        let Ok(entries) = std::fs::read_dir(&root) else { continue };
        let mut dirs: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
        dirs.sort();
        for dir in dirs.iter().rev() {
            for exe in ["chrome-headless-shell-linux64/chrome-headless-shell", "chrome-linux64/chrome", "chrome-linux/chrome"] {
                let candidate = dir.join(exe);
                if candidate.is_file() {
                    return Ok(candidate);
                }
            }
        }
    }
    bail!("no Chromium to draw the cards: install one (npx playwright install chromium-headless-shell) or set CHANGEPROOF_CHROME")
}

fn which(name: &str) -> Result<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path).map(|d| d.join(name)).find(|p| p.is_file()).ok_or_else(|| anyhow::anyhow!("{name} not found"))
}

pub fn duration(media: &Path) -> Result<f64> {
    let output = Command::new("ffprobe")
        .args(["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0"])
        .arg(media)
        .output()
        .context("cannot run ffprobe")?;
    String::from_utf8_lossy(&output.stdout).trim().parse::<f64>().with_context(|| format!("ffprobe could not read {}", media.display()))
}

/// Writes `manifest.json`: the commit pair, the tools that made the package, and a hash of every file.
pub fn manifest(evidence: &Evidence, out: &Path, laps: &[(String, f64)]) -> Result<()> {
    let mut hashes = BTreeMap::new();
    for file in files(out)? {
        let name = file.strip_prefix(out).unwrap_or(&file).display().to_string();
        if name == "manifest.json" {
            continue;
        }
        let bytes = std::fs::read(&file)?;
        let digest = Sha256::digest(&bytes).iter().fold(String::new(), |mut hex, b| {
            let _ = write!(hex, "{b:02x}");
            hex
        });
        hashes.insert(name, digest);
    }
    let manifest = json!({
        "base": evidence.base,
        "head": evidence.head,
        "changeproof": env!("CARGO_PKG_VERSION"),
        "tools": { "vhs": version("vhs", "--version"), "ffmpeg": version("ffmpeg", "-version") },
        "files": hashes,
        "seconds": laps.iter().map(|(phase, s)| (phase.clone(), (s * 100.0).round() / 100.0)).collect::<BTreeMap<_, _>>(),
    });
    std::fs::write(out.join("manifest.json"), serde_json::to_string_pretty(&manifest)? + "\n")?;
    Ok(())
}

fn version(tool: &str, flag: &str) -> Option<String> {
    let output = Command::new(tool).arg(flag).output().ok()?;
    String::from_utf8_lossy(&output.stdout).lines().next().map(|l| l.trim().to_owned())
}
