use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use changeproof_core::config::{ApiSurface, App, Config, WebSurface};
use changeproof_core::evidence::{Outcome, Proof, Side, Surface};
use changeproof_core::{hurl, replay, tape, visual, web};
use sha2::{Digest, Sha256};

use crate::run::{Worktree, shell};
use crate::surfaces::{side_name, tail, take_from_head};

const REPORTER: &str = include_str!("assets/reporter.mjs");
const WRAPPER: &str = include_str!("assets/config.mjs");
const REPLAY: &str = include_str!("assets/replay.mjs");
const RECORDER: &str = include_str!("assets/vendor/rrweb.min.js");

/// Builds the application on one side, starts it, runs the browser and HTTP proofs against it and stops it.
pub fn served(config: &Config, tree: &Worktree, head: &Worktree, out: &Path, changed: &[String]) -> Result<Vec<Proof>> {
    if config.web.is_none() && config.api.is_none() {
        return Ok(Vec::new());
    }
    let side = side_name(tree.side);
    let app = config.app.clone().unwrap_or(App {
        build: None,
        start: None,
        ready: None,
        ready_seconds: 120,
        env: std::collections::BTreeMap::default(),
    });
    let mut from_head: Vec<String> = config.web.iter().flat_map(|w| w.from_head.clone()).collect();
    from_head.extend(config.api.iter().flat_map(|a| a.from_head.clone()));
    if tree.side == Side::Before {
        take_from_head(&from_head, tree, head, changed)?;
    }
    if let Some(build) = &app.build {
        let (ok, text) = shell(&tree.path, build)?;
        if !ok {
            if tree.side == Side::After {
                bail!("the app's build failed on the head commit: {}", tail(&text));
            }
            eprintln!("the app's build failed on the base commit: {}", tail(&text));
            return Ok(failed_api(config.api.as_ref(), tree.side, &format!("the build failed: {}", tail(&text))));
        }
    }
    if let Some(prepare) = config.web.as_ref().and_then(|w| w.prepare.as_ref()) {
        let (ok, text) = shell(&tree.path, prepare)?;
        if !ok {
            eprintln!("`{prepare}` failed on the {side} side: {}", tail(&text));
        }
    }
    let log = out.join(".work").join(format!("app-{side}.log"));
    let running = match &app.start {
        Some(start) => Some(Running::start(&tree.path, start, &app, &log)?),
        None => None,
    };
    if let Some(url) = &app.ready
        && let Err(e) = wait_until_ready(url, app.ready_seconds, running.as_ref())
    {
        drop(running);
        let logged = std::fs::read_to_string(&log).unwrap_or_default();
        if tree.side == Side::After {
            bail!("{e}; the app said: {}", tail(&logged));
        }
        eprintln!("{e} on the base commit; the app said: {}", tail(&logged));
        return Ok(failed_api(config.api.as_ref(), tree.side, &format!("the app never served: {}", tail(&logged))));
    }
    let mut proofs = Vec::new();
    if let Some(surface) = &config.web {
        proofs.extend(browser(surface, tree, out)?);
    }
    if let Some(surface) = &config.api {
        proofs.extend(api(surface, tree, head, out)?);
    }
    drop(running);
    Ok(proofs)
}

fn failed_api(api: Option<&ApiSurface>, side: Side, detail: &str) -> Vec<Proof> {
    api.into_iter()
        .flat_map(|a| &a.proofs)
        .map(|p| Proof {
            id: format!("api:{}", p.file),
            surface: Surface::Api,
            criterion: p.criterion.clone(),
            side,
            outcome: Outcome::Failed,
            steps: Vec::new(),
            media: None,
            detail: Some(detail.to_owned()),
            observed: None,
        })
        .collect()
}

/// The application's process group, stopped when dropped.
struct Running {
    child: Child,
}

impl Running {
    fn start(dir: &Path, command: &str, app: &App, log: &Path) -> Result<Self> {
        use std::os::unix::process::CommandExt;
        if let Some(parent) = log.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let file = std::fs::File::create(log)?;
        let child = Command::new("sh")
            .arg("-c")
            .arg(command)
            .current_dir(dir)
            .envs(&app.env)
            .stdin(Stdio::null())
            .stdout(file.try_clone()?)
            .stderr(file)
            .process_group(0)
            .spawn()
            .with_context(|| format!("cannot start `{command}`"))?;
        Ok(Self { child })
    }

    fn exited(&mut self) -> bool {
        self.child.try_wait().ok().flatten().is_some()
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let group = format!("-{}", self.child.id());
        let _ = Command::new("kill").args(["-TERM", "--", &group]).status();
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if self.exited() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let _ = Command::new("kill").args(["-KILL", "--", &group]).status();
        let _ = self.child.wait();
    }
}

fn wait_until_ready(url: &str, seconds: u64, running: Option<&Running>) -> Result<()> {
    let agent: ureq::Agent =
        ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(2))).http_status_as_error(false).proxy(None).build().into();
    let deadline = Instant::now() + Duration::from_secs(seconds);
    let _ = running;
    while Instant::now() < deadline {
        if let Ok(response) = agent.get(url).call()
            && response.status().as_u16() < 400
        {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    bail!("{url} did not answer within {seconds}s")
}

/// Runs the project's Playwright tests with recording on, through a config that wraps the project's own.
fn browser(surface: &WebSurface, tree: &Worktree, out: &Path) -> Result<Vec<Proof>> {
    let side = side_name(tree.side);
    let work = out.join(".work").join("playwright").join(side);
    std::fs::create_dir_all(&work)?;
    let reporter = work.join("reporter.mjs");
    let wrapper = work.join("config.mjs");
    std::fs::write(&reporter, REPORTER)?;
    std::fs::write(&wrapper, WRAPPER)?;
    std::fs::write(work.join("replay.mjs"), REPLAY)?;
    std::fs::write(work.join("rrweb.js"), RECORDER)?;
    let report = work.join("tests.json");
    std::fs::remove_file(&report).ok();
    let (config_path, import) = match &surface.config {
        Some(own) => {
            let own_path = Path::new(own);
            let extension = own_path.extension().and_then(|e| e.to_str()).unwrap_or("mjs");
            let name = own_path.file_name().and_then(|n| n.to_str()).unwrap_or(own);
            let generated = tree.path.join(own_path.with_file_name(format!("changeproof.playwright.config.{extension}")));
            (generated, format!("import base from './{name}';\n"))
        }
        None => (tree.path.join("changeproof.playwright.config.mjs"), "const base = {};\n".to_owned()),
    };
    let settings = serde_json::json!({
        "reporter": reporter.display().to_string(),
        "outputFile": report.display().to_string(),
        "outputDir": work.join("results").display().to_string(),
        "root": tree.path.display().to_string(),
        "slowMo": surface.slow_mo,
        "from": surface.config.as_deref().and_then(|c| Path::new(c).parent()).map(|p| p.display().to_string()).unwrap_or_default(),
        "recorder": work.join("rrweb.js").display().to_string(),
        "replays": work.join("replays").display().to_string(),
        "mask": surface.mask,
        "baseURL": surface.base_url,
        "testDir": if surface.config.is_none() { Some(tree.path.join(&surface.tests).display().to_string()) } else { None },
    });
    std::fs::write(
        &config_path,
        format!(
            "{import}import {{ changeproof }} from {};\nexport default changeproof(base, {settings});\n",
            serde_json::to_string(&wrapper.display().to_string())?
        ),
    )?;
    let mut command = Command::new("npx");
    command.args(["--no-install", "playwright", "test", "--config"]).arg(&config_path).current_dir(&tree.path);
    if let Some(project) = &surface.project {
        command.args(["--project", project]);
    }
    if let Some(grep) = &surface.grep {
        command.args(["--grep", grep]);
    }
    let output = command.output().context("cannot run npx playwright; the project needs @playwright/test")?;
    std::fs::remove_file(&config_path).ok();
    let Ok(json) = std::fs::read_to_string(&report) else {
        let said = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
        if tree.side == Side::After {
            bail!("Playwright ran no test on the head commit: {}", tail(&said));
        }
        eprintln!("Playwright ran no test on the base commit: {}", tail(&said));
        return Ok(Vec::new());
    };
    let tests = web::parse(&json).map_err(anyhow::Error::msg)?;
    let dir = out.join(side).join("web");
    std::fs::create_dir_all(&dir)?;
    let mut proofs = Vec::new();
    for found in web::recorded(&tests, &surface.criteria, tree.side) {
        let mut proof = Proof {
            id: found.id.clone(),
            surface: found.surface,
            criterion: found.criterion.clone(),
            side: tree.side,
            outcome: found.outcome,
            steps: found.steps.clone(),
            media: None,
            detail: found.detail.clone(),
            observed: None,
        };
        if let Some(video) = &found.video {
            std::fs::copy(video, dir.join(format!("{}.webm", found.slug))).with_context(|| format!("cannot copy {video}"))?;
            proof.media = Some(format!("{side}/web/{}.webm", found.slug));
            keep_replay(&found, &dir)?;
        }
        if let Some(shot) = &found.screenshot {
            let target = dir.join(format!("{}.png", found.slug));
            std::fs::copy(shot, &target).with_context(|| format!("cannot copy {shot}"))?;
            proofs.push(Proof {
                id: format!("visual:{}", found.id.split_once(':').map_or(found.id.as_str(), |(_, rest)| rest)),
                surface: Surface::Visual,
                criterion: found.criterion.clone(),
                side: tree.side,
                outcome: Outcome::Passed,
                steps: Vec::new(),
                media: Some(format!("{side}/web/{}.png", found.slug)),
                detail: None,
                observed: Some(pixels(&target)?),
            });
        }
        proofs.push(proof);
    }
    Ok(proofs)
}

/// Keeps the replay of a test next to its recording. A test without one still has its recording.
fn keep_replay(found: &web::Recorded, dir: &Path) -> Result<()> {
    let Some(raw) = found.replay.as_ref().and_then(|r| std::fs::read_to_string(r).ok()) else { return Ok(()) };
    match replay::from_recorder(&raw, &found.spans) {
        Ok(kept) => std::fs::write(dir.join(format!("{}.replay.json", found.slug)), serde_json::to_string(&kept)? + "\n")?,
        Err(e) => eprintln!("no replay of “{}”: {e}", found.criterion),
    }
    Ok(())
}

/// A fingerprint of what a screen shows, independent of how the PNG was encoded.
fn pixels(png: &Path) -> Result<String> {
    let picture = image::open(png).with_context(|| format!("cannot read {}", png.display()))?.to_rgb8();
    let (w, h) = picture.dimensions();
    let mut hash = Sha256::new();
    hash.update(w.to_le_bytes());
    hash.update(h.to_le_bytes());
    hash.update(picture.as_raw());
    let hex = hash.finalize().iter().fold(String::new(), |mut hex, b| {
        let _ = write!(hex, "{b:02x}");
        hex
    });
    Ok(format!("sha256:{hex}"))
}

/// Runs each Hurl file of the head commit against the application on this side.
fn api(surface: &ApiSurface, tree: &Worktree, head: &Worktree, out: &Path) -> Result<Vec<Proof>> {
    let side = side_name(tree.side);
    let dir = out.join(side).join("api");
    std::fs::create_dir_all(&dir)?;
    let hurl_bin = std::env::var("CHANGEPROOF_HURL").unwrap_or_else(|_| "hurl".to_owned());
    let mut proofs = Vec::new();
    for proof in &surface.proofs {
        let stem = Path::new(&proof.file).file_stem().and_then(|s| s.to_str()).unwrap_or("api").to_owned();
        let report_dir = out.join(".work").join("hurl").join(side).join(&stem);
        std::fs::remove_dir_all(&report_dir).ok();
        let file = head.path.join(&proof.file);
        let mut command = Command::new(&hurl_bin);
        command.args(["--test", "--no-color", "--report-json"]).arg(&report_dir).current_dir(&tree.path);
        for (name, value) in &surface.variables {
            command.args(["--variable", &format!("{name}={value}")]);
        }
        command.arg(&file);
        command.output().with_context(|| format!("cannot run {hurl_bin}; install Hurl or set CHANGEPROOF_HURL"))?;
        let report =
            std::fs::read_to_string(report_dir.join("report.json")).with_context(|| format!("Hurl wrote no report for {}", proof.file))?;
        let body = |path: &str| std::fs::read_to_string(report_dir.join(path)).ok();
        let run = hurl::run(&report, &proof.file, &body).map_err(anyhow::Error::msg)?;
        std::fs::write(dir.join(format!("{stem}.txt")), &run.exchange)?;
        proofs.push(Proof {
            id: format!("api:{}", proof.file),
            surface: Surface::Api,
            criterion: proof.criterion.clone(),
            side: tree.side,
            outcome: run.outcome,
            steps: run.steps,
            media: Some(format!("{side}/api/{stem}.txt")),
            detail: run.detail,
            observed: Some(tape::fingerprint(&run.exchange)),
        });
    }
    Ok(proofs)
}

/// Marks what changed between the before and after screen of every browser proof that has both, and says
/// how much changed in the after proof's detail.
pub fn differences(proofs: &mut [Proof], out: &Path) -> Result<()> {
    let befores: Vec<(String, String)> = proofs
        .iter()
        .filter(|p| p.surface == Surface::Visual && p.side == Side::Before)
        .filter_map(|p| Some((p.id.clone(), p.media.clone()?)))
        .collect();
    for proof in proofs.iter_mut().filter(|p| p.surface == Surface::Visual && p.side == Side::After) {
        let (Some((_, before)), Some(after)) = (befores.iter().find(|(id, _)| *id == proof.id), proof.media.clone()) else { continue };
        let old = image::open(out.join(before))?.to_rgb8();
        let new = image::open(out.join(&after))?.to_rgb8();
        let difference = visual::compare(&old, &new);
        let target: PathBuf = out.join(after.replace(".png", "-changed.png"));
        difference.picture.save(&target).with_context(|| format!("cannot write {}", target.display()))?;
        let (x, y, w, h) = visual::focus(&difference.areas, new.width(), new.height());
        for (picture, name) in [(&old, "-zoom-before.png"), (&new, "-zoom-after.png")] {
            let zoom = image::imageops::crop_imm(
                picture,
                x,
                y,
                w.min(picture.width().saturating_sub(x)),
                h.min(picture.height().saturating_sub(y)),
            )
            .to_image();
            zoom.save(out.join(after.replace(".png", name)))?;
        }
        proof.detail = Some(visual::describe(difference.changed));
    }
    Ok(())
}
