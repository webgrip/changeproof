use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use changeproof_core::evidence::Evidence;
use changeproof_core::film;
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::run::files;

/// Draws the film the core planned: cards as pages in headless Chromium, recordings under a red or green
/// bar, joined by ffmpeg into `proof.mp4`. Returns the second at which each criterion is first shown, for
/// Ploeg's report. Writes nothing when the plan holds no recording.
pub fn video(plan: &film::Plan, out: &Path) -> Result<Vec<(String, f64)>> {
    if !plan.segments.iter().any(|s| matches!(s, film::Segment::Clip { .. })) {
        return Ok(Vec::new());
    }
    let pages = out.join(".work").join("pages");
    std::fs::create_dir_all(&pages)?;
    let chrome = chrome()?;
    let mut command = Command::new(std::env::var("CHANGEPROOF_FFMPEG").unwrap_or_else(|_| "ffmpeg".to_owned()));
    command.args(["-y", "-nostdin", "-loglevel", "error"]);
    let (w, h, bar) = (film::WIDTH, film::HEIGHT, film::BAR);
    let mut graph = String::new();
    let mut input = 0;
    let mut starts = Vec::new();
    let mut clock = 0.0;
    for (i, segment) in plan.segments.iter().enumerate() {
        for (criterion, _) in plan.criterion_starts.iter().filter(|(_, at)| *at == i) {
            starts.push((criterion.clone(), (clock * 10.0_f64).round() / 10.0));
        }
        match segment {
            film::Segment::Card { html, seconds } => {
                let png = draw(&chrome, &pages, &format!("{i}"), &based(html, out), w, h)?;
                command.args(["-loop", "1", "-framerate", "30", "-t", &format!("{seconds}")]).arg("-i").arg(&png);
                let _ = write!(graph, "[{input}:v]scale={w}:{h},setsar=1,format=yuv420p,fps=30[s{i}];");
                input += 1;
                clock += seconds;
            }
            film::Segment::Clip { media, bar_html, passed, captions } => {
                let frame = if *passed { "0x16a34a" } else { "0xdc2626" };
                let png = draw(&chrome, &pages, &format!("{i}"), &based(bar_html, out), w, bar)?;
                let clip = out.join(media);
                command.args(["-loop", "1", "-framerate", "30"]).arg("-i").arg(&png);
                command.arg("-i").arg(&clip);
                let cap = film::CAPTION;
                let area = h - bar - cap;
                let _ = write!(
                    graph,
                    "color=c=0x0f1115:s={w}x{h}:r=30[bg{i}];[{input}:v]scale={w}:{bar},setsar=1[b{i}];\
                     [{next}:v]fps=30,scale={cw}:{ch}:force_original_aspect_ratio=decrease,setsar=1,pad=iw+12:ih+12:6:6:color={frame}[c{i}];\
                     [bg{i}][b{i}]overlay=0:0:shortest=1[bb{i}];[bb{i}][c{i}]overlay=(W-w)/2:{bar}+({area}-h)/2:shortest=1,\
                     tpad=stop_mode=clone:stop_duration={hold}[m{i}_0];",
                    next = input + 1,
                    cw = w - 92,
                    ch = area - 36,
                    hold = film::HOLD,
                );
                input += 2;
                for (k, caption) in captions.iter().enumerate() {
                    let png = draw(&chrome, &pages, &format!("{i}-{k}"), &caption.html, w, cap)?;
                    command.args(["-loop", "1", "-framerate", "30"]).arg("-i").arg(&png);
                    let until = captions.get(k + 1).map_or(1.0e6, |c| c.start);
                    let _ = write!(
                        graph,
                        "[m{i}_{k}][{input}:v]overlay=0:{y}:enable='between(t,{from:.2},{until:.2})':shortest=1[m{i}_{n}];",
                        y = h - cap,
                        from = caption.start,
                        n = k + 1,
                    );
                    input += 1;
                }
                let _ = write!(graph, "[m{i}_{}]format=yuv420p[s{i}];", captions.len());
                clock += duration(&clip)? + film::HOLD;
            }
        }
    }
    for i in 0..plan.segments.len() {
        let _ = write!(graph, "[s{i}]");
    }
    let _ = write!(graph, "concat=n={}:v=1:a=0[out]", plan.segments.len());
    command.args(["-filter_complex", &graph, "-map", "[out]"]);
    command.args(["-c:v", "libx264", "-preset", "medium", "-crf", "20", "-pix_fmt", "yuv420p", "-threads", "1"]);
    command.args(["-fflags", "+bitexact", "-flags:v", "+bitexact", "-map_metadata", "-1"]);
    command.arg(out.join("proof.mp4"));
    let output = command.output().context("cannot run ffmpeg; install it or set CHANGEPROOF_FFMPEG")?;
    if !output.status.success() {
        bail!("ffmpeg could not compose proof.mp4: {}", String::from_utf8_lossy(&output.stderr).trim());
    }
    Ok(starts)
}

/// Draws one page to a PNG of the given size.
fn draw(chrome: &Path, dir: &Path, n: &str, html: &str, w: u32, h: u32) -> Result<PathBuf> {
    let page = dir.join(format!("{n}.html"));
    let png = dir.join(format!("{n}.png"));
    std::fs::write(&page, html)?;
    let output = Command::new(chrome)
        .args(["--headless", "--no-sandbox", "--hide-scrollbars", "--disable-gpu", "--force-device-scale-factor=1"])
        .arg(format!("--window-size={w},{h}"))
        .arg(format!("--screenshot={}", png.display()))
        .arg(format!("file://{}", page.display()))
        .output()
        .with_context(|| format!("cannot run {}", chrome.display()))?;
    if !png.exists() {
        bail!("Chromium drew no card: {}", String::from_utf8_lossy(&output.stderr).trim());
    }
    Ok(png)
}

/// A page whose pictures are named from the package folder, as the plan names them.
fn based(html: &str, out: &Path) -> String {
    let root = std::fs::canonicalize(out).unwrap_or_else(|_| out.to_path_buf());
    html.replacen("<head>", &format!("<head><base href=\"file://{}/\">", root.display()), 1)
}

/// The Chromium that draws the cards: `CHANGEPROOF_CHROME`, a browser on `PATH`, or a Playwright one.
fn chrome() -> Result<PathBuf> {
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

fn duration(media: &Path) -> Result<f64> {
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
