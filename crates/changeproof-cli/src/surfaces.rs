use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};
use changeproof_core::config::Config;
use changeproof_core::evidence::{Outcome, Proof, Side, Step, Surface};
use changeproof_core::{glob, junit, tape};

use crate::run::{Worktree, shell};

pub fn side_name(side: Side) -> &'static str {
    match side {
        Side::Before => "before",
        Side::After => "after",
    }
}

/// Runs the project's test command on one side and turns every test case into a proof.
pub fn unit(config: &Config, tree: &Worktree, head: &Worktree, changed: &[String]) -> Result<Vec<Proof>> {
    let Some(unit) = &config.unit else { return Ok(Vec::new()) };
    let cases = if tree.side == Side::Before {
        take_from_head(&unit.from_head, tree, head, changed)?;
        let with_head = run_tests(unit, tree)?.unwrap_or_default();
        if junit::lost_suites(&with_head) {
            restore(tree)?;
            let own = run_tests(unit, tree)?.unwrap_or_default();
            take_from_head(&unit.from_head, tree, head, changed)?;
            junit::before(with_head, own)
        } else {
            with_head
        }
    } else {
        match run_tests(unit, tree)? {
            Some(cases) => cases,
            None => bail!("the test command wrote no {} on the head commit", unit.report),
        }
    };
    Ok(cases
        .into_iter()
        .map(|c| Proof {
            criterion: junit::criterion_for(&c, &unit.criteria),
            id: format!("unit:{}", c.id),
            surface: Surface::Unit,
            side: tree.side,
            outcome: c.outcome,
            steps: Vec::new(),
            media: None,
            detail: c.message,
            observed: None,
        })
        .collect())
}

/// Copies the merge request's proof files (`from_head`) into the base worktree.
pub fn take_from_head(paths: &[String], tree: &Worktree, head: &Worktree, changed: &[String]) -> Result<()> {
    for entry in paths {
        if glob::is_pattern(entry) {
            for path in changed.iter().filter(|p| glob::matches(entry, p) && head.path.join(p).is_file()) {
                copy(&head.path.join(path), &tree.path.join(path)).with_context(|| format!("cannot take {path} from the head commit"))?;
            }
        } else {
            copy(&head.path.join(entry), &tree.path.join(entry)).with_context(|| format!("cannot take {entry} from the head commit"))?;
        }
    }
    Ok(())
}

/// Puts the worktree back to its commit: files taken from the head commit and the last report go.
fn restore(tree: &Worktree) -> Result<()> {
    crate::run::git(&tree.path, &["checkout", "--", "."])?;
    crate::run::git(&tree.path, &["clean", "-fdq"])?;
    Ok(())
}

/// Runs the test command and reads its report; `None` when it wrote none.
fn run_tests(unit: &changeproof_core::config::UnitSurface, tree: &Worktree) -> Result<Option<Vec<junit::Case>>> {
    let report = tree.path.join(&unit.report);
    std::fs::remove_file(&report).ok();
    shell(&tree.path, &unit.command)?;
    match std::fs::read_to_string(&report) {
        Ok(xml) => junit::parse(&xml).map(Some).map_err(anyhow::Error::msg),
        Err(_) => Ok(None),
    }
}

/// Records every tape on one side with VHS and judges its expectations against the screen text.
pub fn cli(config: &Config, tree: &Worktree, head: &Worktree, out: &Path) -> Result<Vec<Proof>> {
    let Some(cli) = &config.cli else { return Ok(Vec::new()) };
    let side = side_name(tree.side);
    let dir = out.join(side).join("cli");
    std::fs::create_dir_all(&dir)?;
    let built = match &cli.build {
        Some(command) => shell(&tree.path, command)?,
        None => (true, String::new()),
    };
    let mut proofs = Vec::new();
    for proof in &cli.proofs {
        let source = std::fs::read_to_string(head.path.join(&proof.tape))
            .with_context(|| format!("cannot read {} on the head commit", proof.tape))?;
        let stem = Path::new(&proof.tape).file_stem().and_then(|s| s.to_str()).unwrap_or("tape").to_owned();
        let video = dir.join(format!("{stem}.mp4"));
        let screen = dir.join(format!("{stem}.txt"));
        let recording = tape::rewrite(&source, &video.display().to_string(), &screen.display().to_string())
            .map_err(|e| anyhow::anyhow!("{}: {e}", proof.tape))?;
        let mut result = Proof {
            id: format!("cli:{}", proof.tape),
            surface: Surface::Cli,
            criterion: proof.criterion.clone(),
            side: tree.side,
            outcome: Outcome::Failed,
            steps: Vec::new(),
            media: None,
            detail: None,
            observed: None,
        };
        if !built.0 {
            result.detail = Some(format!("the build failed: {}", tail(&built.1)));
            proofs.push(result);
            continue;
        }
        let tapes = out.join(".work").join("tapes").join(side);
        std::fs::create_dir_all(&tapes)?;
        let tape_file = tapes.join(format!("{stem}.tape"));
        std::fs::write(&tape_file, &recording.tape)?;
        let vhs = std::env::var("CHANGEPROOF_VHS").unwrap_or_else(|_| "vhs".to_owned());
        let output = Command::new(&vhs)
            .arg(&tape_file)
            .current_dir(&tree.path)
            .output()
            .with_context(|| format!("cannot run {vhs}; install VHS or set CHANGEPROOF_VHS"))?;
        if !output.status.success() {
            result.detail = Some(format!("VHS failed: {}", tail(&String::from_utf8_lossy(&output.stderr))));
            proofs.push(result);
            continue;
        }
        let text = std::fs::read_to_string(&screen).with_context(|| format!("VHS wrote no {}", screen.display()))?;
        let outcomes = tape::judge(&recording.steps, &text).map_err(anyhow::Error::msg)?;
        result.steps = recording
            .steps
            .iter()
            .zip(&outcomes)
            .map(|(s, o)| Step { text: s.text.clone(), start: s.start, end: s.end, outcome: *o, still: None })
            .collect();
        result.outcome = if outcomes.iter().all(|o| *o == Outcome::Passed) { Outcome::Passed } else { Outcome::Failed };
        if result.outcome == Outcome::Failed {
            let missing: Vec<&str> = result.steps.iter().filter(|s| s.outcome == Outcome::Failed).map(|s| s.text.as_str()).collect();
            result.detail = Some(format!("the terminal never {}", missing.join(", ")));
        }
        let last = tape::masked(&tape::last_frame(&text), &cli.mask).map_err(anyhow::Error::msg)?;
        result.observed = Some(tape::fingerprint(&last));
        result.media = Some(format!("{side}/cli/{stem}.mp4"));
        proofs.push(result);
    }
    Ok(proofs)
}

pub fn copy(from: &Path, to: &Path) -> Result<()> {
    if from.is_dir() {
        std::fs::create_dir_all(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            copy(&entry.path(), &to.join(entry.file_name()))?;
        }
    } else {
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(from, to)?;
    }
    Ok(())
}

pub fn tail(text: &str) -> String {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(5)..].join(" / ")
}
