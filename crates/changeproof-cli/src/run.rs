use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use changeproof_core::config::{Config, Film};
use changeproof_core::evidence::{Evidence, Proof, Side};
use changeproof_core::publish::own_words;
use changeproof_core::story::{self, Sources};
use changeproof_core::{card, film, guard, learn, ploeg, report};

use crate::{compose, served, stage, surfaces};

/// What `changeproof run` needs from the command line.
#[derive(Debug)]
pub struct Request {
    pub repo: PathBuf,
    pub base: String,
    pub head: String,
    pub out: Option<PathBuf>,
    pub description: Option<PathBuf>,
    pub config: Option<PathBuf>,
    pub proofs: Option<PathBuf>,
    pub ticket: Option<PathBuf>,
    pub title: Option<String>,
    pub require_all: bool,
}

/// How a run ended, for the exit code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    Proven,
    Broken,
    WithoutProof,
    Refused,
}

/// One side's checkout, made with `git worktree` and removed when dropped.
#[derive(Debug)]
pub struct Worktree {
    repo: PathBuf,
    pub path: PathBuf,
    pub side: Side,
}

impl Drop for Worktree {
    fn drop(&mut self) {
        let _ = git(&self.repo, &["worktree", "remove", "--force", &self.path.display().to_string()]);
    }
}

/// Wall-clock time per phase, for the benchmark in the manifest; never part of the evidence.
#[derive(Debug)]
struct Clock {
    start: std::time::Instant,
    last: std::time::Instant,
    laps: Vec<(String, f64)>,
}

impl Clock {
    fn new() -> Self {
        let now = std::time::Instant::now();
        Self { start: now, last: now, laps: Vec::new() }
    }

    fn lap(&mut self, phase: &str) {
        let now = std::time::Instant::now();
        self.laps.push((phase.to_owned(), (now - self.last).as_secs_f64()));
        self.last = now;
    }

    fn total(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }
}

pub fn run(request: &Request) -> Result<(PathBuf, Ending)> {
    let mut clock = Clock::new();
    let repo = request.repo.canonicalize().with_context(|| format!("cannot open {}", request.repo.display()))?;
    let base = git(&repo, &["rev-parse", "--verify", &format!("{}^{{commit}}", request.base)])?;
    let head = git(&repo, &["rev-parse", "--verify", &format!("{}^{{commit}}", request.head)])?;
    let out = match &request.out {
        Some(o) => o.clone(),
        None => repo.join(".changeproof").join(&head[..12]),
    };
    if out.exists() {
        std::fs::remove_dir_all(&out).with_context(|| format!("cannot clear {}", out.display()))?;
    }
    std::fs::create_dir_all(out.join(".work"))?;
    let out = out.canonicalize()?;

    let after = worktree(&repo, &out, &head, Side::After)?;
    let before = worktree(&repo, &out, &base, Side::Before)?;
    let config_text = match &request.config {
        Some(path) => std::fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?,
        None => std::fs::read_to_string(after.path.join("changeproof.toml"))
            .context("the head commit has no changeproof.toml; pass --config")?,
    };
    let config = Config::parse(&config_text).map_err(anyhow::Error::msg)?;
    if let Some(extra) = &request.proofs {
        for tree in [&after, &before] {
            surfaces::copy(extra, &tree.path)
                .with_context(|| format!("cannot copy {} into the {} side", extra.display(), surfaces::side_name(tree.side)))?;
        }
    }
    let changed: Vec<String> = git(&repo, &["diff", "--name-only", &base, &head])?.lines().map(str::to_owned).collect();
    clock.lap("checkout");

    let mut proofs: Vec<Proof> = Vec::new();
    for tree in [&before, &after] {
        let side = if tree.side == Side::Before { "before" } else { "after" };
        proofs.extend(surfaces::unit(&config, tree, &after, &changed)?);
        clock.lap(&format!("unit {side}"));
        proofs.extend(surfaces::cli(&config, tree, &after, &out)?);
        clock.lap(&format!("cli {side}"));
        proofs.extend(served::served(&config, tree, &after, &out, &changed)?);
        clock.lap(&format!("app {side}"));
    }
    served::differences(&mut proofs, &out)?;
    let written = match &request.description {
        Some(p) => own_words(&std::fs::read_to_string(p).with_context(|| format!("cannot read {}", p.display()))?),
        None => String::new(),
    };
    let ticket = match &request.ticket {
        Some(p) => std::fs::read_to_string(p).with_context(|| format!("cannot read {}", p.display()))?,
        None => String::new(),
    };
    let description = if changeproof_core::criteria::from_description(&ticket).is_empty() { written.clone() } else { ticket.clone() };
    let problem = film::why(&ticket);
    let about = film::About {
        title: film::headline(&match &request.title {
            Some(t) => t.clone(),
            None => git(&repo, &["log", "-1", "--format=%s", &head])?,
        }),
        why: if problem.is_empty() { film::why(&written) } else { problem },
        ticket: [ticket.as_str(), written.as_str(), &git(&repo, &["log", "-1", "--format=%B", &head])?]
            .iter()
            .map(|t| film::ticket(t))
            .find(|t| !t.is_empty())
            .unwrap_or_default(),
    };
    let diff = the_code(&repo, &config, &base, &head)?;
    let code = film::excerpts(&diff);
    let learn = learn::recognise(&film::changes(&diff), &film::changes(&git(&repo, &["diff", "-U0", "--no-color", &base, &head])?));
    let evidence = Evidence::new(base, head, proofs);
    std::fs::write(out.join("evidence.json"), serde_json::to_string_pretty(&evidence)? + "\n")?;
    std::fs::write(
        out.join("film.json"),
        serde_json::to_string_pretty(&serde_json::json!({ "about": about, "code": code, "learn": learn, "film": config.film }))? + "\n",
    )?;
    let rendered = report::render(&evidence, &description);
    std::fs::write(out.join("report.md"), &rendered.markdown)?;
    finish_film(&evidence, &description, &about, &code, &learn, &config.film, &out)?;
    clock.lap("compose");

    drop(before);
    drop(after);
    std::fs::remove_dir_all(out.join(".work")).ok();

    let findings = scan(&out, &config.guard.deny)?;
    for f in &findings {
        eprintln!("refused: {} in {}", f.what, f.source);
    }
    clock.lap("guard");
    compose::manifest(&evidence, &out, &clock.laps)?;
    for (phase, seconds) in &clock.laps {
        eprintln!("{phase:>12}  {seconds:>7.2}s");
    }
    eprintln!("{:>12}  {:>7.2}s", "total", clock.total());

    let ending = if !findings.is_empty() {
        Ending::Refused
    } else if rendered.broken > 0 {
        Ending::Broken
    } else if request.require_all && rendered.without_proof > 0 {
        Ending::WithoutProof
    } else {
        Ending::Proven
    };
    Ok((out, ending))
}

/// The diff a reviewer would read first: without tests, proofs, docs, lock files and changeproof's own config.
fn the_code(repo: &Path, config: &Config, base: &str, head: &str) -> Result<String> {
    let mut leave_out: Vec<String> = [
        "**/*_test.*",
        "**/test_*",
        "**/*.test.*",
        "**/*.spec.*",
        "**/test/**",
        "**/tests/**",
        "**/__tests__/**",
        "**/testdata/**",
        "**/*.md",
        "**/*.lock",
        "**/*-lock.*",
        "**/playwright.config.*",
        "docs/**",
        "changeproof.toml",
    ]
    .map(str::to_owned)
    .to_vec();
    let proofs = config.web.iter().flat_map(|w| w.from_head.iter().chain([&w.tests]));
    let proofs = proofs.chain(config.api.iter().flat_map(|a| &a.from_head)).chain(config.unit.iter().flat_map(|u| &u.from_head));
    for path in proofs {
        leave_out.push(path.clone());
        leave_out.push(format!("{}/**", path.trim_end_matches('/')));
    }
    let leave_out: Vec<String> = leave_out.iter().map(|p| format!(":(glob,exclude){p}")).collect();
    let mut args = vec!["diff", "-U3", "--no-color", base, head, "--", "."];
    args.extend(leave_out.iter().map(String::as_str));
    git(repo, &args)
}

fn worktree(repo: &Path, out: &Path, commit: &str, side: Side) -> Result<Worktree> {
    let name = match side {
        Side::Before => "before",
        Side::After => "after",
    };
    let path = out.join(".work").join(name);
    git(repo, &["worktree", "add", "--detach", "--force", &path.display().to_string(), commit])?;
    Ok(Worktree { repo: repo.to_path_buf(), path, side })
}

pub fn scan(out: &Path, deny: &[String]) -> Result<Vec<guard::Finding>> {
    let mut findings = Vec::new();
    for file in files(out)? {
        let is_text = file.extension().is_some_and(|e| e == "md" || e == "txt" || e == "json");
        if is_text {
            let text = std::fs::read_to_string(&file)?;
            let name = file.strip_prefix(out).unwrap_or(&file).display().to_string();
            findings.extend(guard::scan(&name, &text, deny));
        }
    }
    Ok(findings)
}

/// Every file under `dir`, sorted, so whatever reads them does so in one order on every machine.
pub fn files(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in std::fs::read_dir(&d)? {
            let path = entry?.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                out.push(path);
            }
        }
    }
    out.sort();
    Ok(out)
}

pub fn git(repo: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new("git").arg("-C").arg(repo).args(args).output().context("cannot run git")?;
    if !output.status.success() {
        bail!("git {} failed: {}", args.join(" "), String::from_utf8_lossy(&output.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

/// Runs a project's own shell command in a worktree; the output is kept for the detail of a failure.
pub fn shell(dir: &Path, command: &str) -> Result<(bool, String)> {
    let output = Command::new("sh").arg("-c").arg(command).current_dir(dir).output().with_context(|| format!("cannot run `{command}`"))?;
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    Ok((output.status.success(), text))
}

/// Rebuilds the video, Ploeg's report and the manifest of a package from its `evidence.json`, without
/// running anything again: for a new layout, or after the recordings were made elsewhere.
pub fn recompose(out: &Path, description: Option<&Path>, title: Option<&str>) -> Result<()> {
    let out = &out.canonicalize().with_context(|| format!("cannot open {}", out.display()))?;
    let json = std::fs::read_to_string(out.join("evidence.json")).with_context(|| format!("{} holds no evidence.json", out.display()))?;
    let evidence = Evidence::parse(&json)?;
    let description = match description {
        Some(p) => own_words(&std::fs::read_to_string(p).with_context(|| format!("cannot read {}", p.display()))?),
        None => String::new(),
    };
    let laps: Vec<(String, f64)> = std::fs::read_to_string(out.join("manifest.json"))
        .ok()
        .and_then(|m| serde_json::from_str::<serde_json::Value>(&m).ok())
        .and_then(|m| m.get("seconds").and_then(|s| s.as_object().cloned()))
        .map(|s| s.into_iter().filter_map(|(k, v)| v.as_f64().map(|v| (k, v))).collect())
        .unwrap_or_default();
    let saved: serde_json::Value =
        std::fs::read_to_string(out.join("film.json")).ok().and_then(|f| serde_json::from_str(&f).ok()).unwrap_or_default();
    let about: film::About = serde_json::from_value(saved["about"].clone()).unwrap_or_default();
    let settings: Film = serde_json::from_value(saved["film"].clone()).unwrap_or_default();
    let about = film::About {
        title: title.map_or(about.title, film::headline),
        why: if description.is_empty() { about.why } else { film::why(&description) },
        ticket: about.ticket,
    };
    let code: Vec<film::Excerpt> = serde_json::from_value(saved["code"].clone()).unwrap_or_default();
    let learn: Vec<learn::Found> = serde_json::from_value(saved["learn"].clone()).unwrap_or_else(|_| learn::recognise(&code, &[]));
    std::fs::write(
        out.join("film.json"),
        serde_json::to_string_pretty(&serde_json::json!({ "about": about, "code": code, "learn": learn, "film": settings }))? + "\n",
    )?;
    for made in ["proof.mp4", "proof.html", "story.json", "film-sheet.png", "card.png", "card.md"] {
        std::fs::remove_file(out.join(made)).ok();
    }
    std::fs::write(out.join("report.md"), report::render(&evidence, &description).markdown)?;
    finish_film(&evidence, &description, &about, &code, &learn, &settings, out)?;
    std::fs::remove_dir_all(out.join(".work")).ok();
    compose::manifest(&evidence, out, &laps)
}

/// Makes the film and Ploeg's `report.json`, with the second at which each criterion is shown. A change on a
/// screen gets the page a reviewer operates and the film drawn from it; without a replay the recordings are
/// joined as they are.
fn finish_film(
    evidence: &Evidence,
    description: &str,
    about: &film::About,
    code: &[film::Excerpt],
    learn: &[learn::Found],
    settings: &Film,
    out: &Path,
) -> Result<()> {
    let texts: std::collections::BTreeMap<String, String> = evidence
        .proofs
        .iter()
        .filter_map(|p| p.media.as_ref().filter(|m| Path::new(m).extension().is_some_and(|e| e.eq_ignore_ascii_case("txt"))))
        .filter_map(|m| Some((m.clone(), std::fs::read_to_string(out.join(m)).ok()?)))
        .collect();
    let lengths: std::collections::BTreeMap<String, f64> = evidence
        .proofs
        .iter()
        .filter_map(|p| p.media.as_ref())
        .filter(|m| Path::new(m).extension().is_some_and(|e| e.eq_ignore_ascii_case("webm") || e.eq_ignore_ascii_case("mp4")))
        .filter_map(|m| Some((m.clone(), compose::duration(&out.join(m)).ok()?)))
        .collect();
    let replays = stage::replays(out)?;
    let screens = stage::screens(&replays, out)?;
    let silent = std::collections::BTreeMap::new();
    let from =
        Sources { description, about, code, learn, texts: &texts, replays: &replays, screens: &screens, film: settings, spoken: &silent };
    let starts = match story::tell(evidence, &from) {
        Some(story) => stage::make(&story, &from, evidence, out)?,
        None => compose::video(&film::plan(evidence, description, about, code, &texts, &lengths), out)?,
    };
    let made = out.join("proof.mp4").exists().then_some("proof.mp4");
    let mut for_ploeg = ploeg::report(evidence, description, made);
    if let Some(rows) = for_ploeg["criteria"].as_array_mut() {
        for row in rows {
            let text = row["doneWhen"].as_str().unwrap_or_default().to_owned();
            if let Some((_, at)) = starts.iter().find(|(c, _)| changeproof_core::criteria::same(c, &text)) {
                row["seconds"] = serde_json::json!(at);
            }
        }
    }
    if let Some(card) = card::render(evidence, about, description, settings.language) {
        std::fs::write(out.join("card.md"), card)?;
    }
    std::fs::write(out.join("report.json"), serde_json::to_string_pretty(&for_ploeg)? + "\n")?;
    Ok(())
}
