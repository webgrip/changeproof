use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};
use changeproof_core::evidence::{Evidence, Surface};
use changeproof_core::verdict::{Verdict, judge};
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::run::files;

const WIDTH: u32 = 1280;
const HEIGHT: u32 = 720;
/// Seconds each clip holds its last frame, so a result printed at the very end can be read.
const HOLD: u32 = 2;

/// Joins every shown terminal proof, before then after, into `proof.mp4` with a label on each clip.
/// Writes nothing when no proof with a recording on both sides shows a change.
pub fn video(evidence: &Evidence, out: &Path) -> Result<()> {
    let mut clips: Vec<(String, String)> = Vec::new();
    for j in judge(evidence) {
        if j.surface != Surface::Cli || j.verdict != Verdict::Shown {
            continue;
        }
        let (Some(before), Some(after)) = (j.before.and_then(|p| p.media.clone()), j.after.and_then(|p| p.media.clone())) else { continue };
        clips.push((before, format!("Before: {}", j.criterion)));
        clips.push((after, format!("After: {}  ✓", j.criterion)));
    }
    if clips.is_empty() {
        return Ok(());
    }
    let labels = out.join(".work").join("labels");
    std::fs::create_dir_all(&labels)?;
    let mut command = Command::new(std::env::var("CHANGEPROOF_FFMPEG").unwrap_or_else(|_| "ffmpeg".to_owned()));
    command.args(["-y", "-nostdin", "-loglevel", "error"]);
    let mut graph = String::new();
    for (i, (media, label)) in clips.iter().enumerate() {
        command.arg("-i").arg(out.join(media));
        let label_file = labels.join(format!("{i}.txt"));
        std::fs::write(&label_file, label)?;
        let _ = write!(
            graph,
            "[{i}:v]scale={WIDTH}:{HEIGHT}:force_original_aspect_ratio=decrease,pad={WIDTH}:{HEIGHT}:(ow-iw)/2:(oh-ih)/2:color=0x171717,setsar=1,fps=30,tpad=stop_mode=clone:stop_duration={HOLD},\
             drawtext=font='DejaVu Sans':textfile='{}':fontsize=26:fontcolor=white:x=40:y=36:box=1:boxcolor=0x000000@0.65:boxborderw=14[v{i}];",
            label_file.display()
        );
    }
    for i in 0..clips.len() {
        let _ = write!(graph, "[v{i}]");
    }
    let _ = write!(graph, "concat=n={}:v=1:a=0[out]", clips.len());
    command.args(["-filter_complex", &graph, "-map", "[out]"]);
    command.args(["-c:v", "libx264", "-preset", "medium", "-crf", "20", "-pix_fmt", "yuv420p", "-threads", "1"]);
    command.args(["-fflags", "+bitexact", "-flags:v", "+bitexact", "-map_metadata", "-1"]);
    command.arg(out.join("proof.mp4"));
    let output = command.output().context("cannot run ffmpeg; install it or set CHANGEPROOF_FFMPEG")?;
    if !output.status.success() {
        bail!("ffmpeg could not compose proof.mp4: {}", String::from_utf8_lossy(&output.stderr).trim());
    }
    Ok(())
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
