use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write as _;
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use changeproof_core::replay::Replay;
use changeproof_core::story::{self, Screens, Sources, Story, What};
use changeproof_core::visual;
use serde_json::{Value, json};
use tungstenite::{Message, WebSocket};

use crate::compose::{self, TOO_LONG};

const PAGE: &str = include_str!("assets/story/story.html");
const STYLE: &str = include_str!("assets/story/story.css");
const SCRIPT: &str = include_str!("assets/story/story.js");
const PLAYER: &str = include_str!("assets/vendor/rrweb.min.js");
const SANS: &[u8] = include_bytes!("assets/story/fonts/bricolage.woff2");
const MONO: &[u8] = include_bytes!("assets/story/fonts/mono.woff2");

const FRAMES: f64 = 30.0;
const PAINTERS: usize = 4;

/// Every replay in the package, by its path there.
pub fn replays(out: &Path) -> Result<BTreeMap<String, Replay>> {
    let mut found = BTreeMap::new();
    for file in crate::run::files(out)? {
        let name = file.strip_prefix(out).unwrap_or(&file).display().to_string();
        if name.ends_with(".replay.json") {
            let text = std::fs::read_to_string(&file)?;
            found.insert(name.clone(), serde_json::from_str(&text).with_context(|| format!("{name} is not a replay"))?);
        }
    }
    Ok(found)
}

/// Where the last screens of each test differ between the old and the new code, by its replay on the new code.
pub fn screens(replays: &BTreeMap<String, Replay>, out: &Path) -> Result<BTreeMap<String, Screens>> {
    let mut found = BTreeMap::new();
    for replay in replays.keys().filter(|r| r.starts_with("after/")) {
        let after = replay.replace(".replay.json", ".png");
        let before = after.replacen("after/", "before/", 1);
        if !out.join(&after).exists() || !out.join(&before).exists() {
            continue;
        }
        let (old, new) = (image::open(out.join(&before))?.to_rgb8(), image::open(out.join(&after))?.to_rgb8());
        if let Some(part) = visual::closeup(&old, &new) {
            found.insert(replay.clone(), Screens { before, after, part });
        }
    }
    Ok(found)
}

/// The pictures the scenes show, ready to stand inside the page.
fn pictures(story: &Story, out: &Path) -> Result<BTreeMap<String, String>> {
    let mut found = BTreeMap::new();
    for scene in &story.scenes {
        let What::Contrast(contrast) = &scene.what else { continue };
        for name in [&contrast.screens.before, &contrast.screens.after] {
            let bytes = std::fs::read(out.join(name)).with_context(|| format!("cannot read {name}"))?;
            found.insert(name.clone(), format!("data:image/png;base64,{}", STANDARD.encode(bytes)));
        }
    }
    Ok(found)
}

/// Makes `proof.html`, the page a reviewer operates, and `proof.mp4`, the same page drawn frame by frame.
/// Returns the second at which each criterion's scene starts.
pub fn make(first: &Story, from: &Sources<'_>, evidence: &changeproof_core::evidence::Evidence, out: &Path) -> Result<Vec<(String, f64)>> {
    let work = out.join(".work").join("story");
    std::fs::remove_dir_all(&work).ok();
    std::fs::create_dir_all(&work)?;
    let voices = match &from.film.voice {
        Some(command) => speak(command, first, &work)?,
        None => BTreeMap::new(),
    };
    let spoken: BTreeMap<String, f64> = voices.iter().map(|(text, (_, seconds))| (text.clone(), *seconds)).collect();
    let story = if spoken.is_empty() {
        first.clone()
    } else {
        story::tell(evidence, &Sources { spoken: &spoken, ..*from }).context("the story lost its scenes")?
    };
    std::fs::write(out.join("story.json"), serde_json::to_string_pretty(&story)? + "\n")?;
    let sound = if voices.is_empty() { None } else { Some(mix(&story, &voices, &work)?) };
    let page = out.join("proof.html");
    std::fs::write(&page, html(&story, from.replays, &pictures(&story, out)?, sound.as_deref())?)?;
    let frames = work.join("frames");
    std::fs::create_dir_all(&frames)?;
    let count = paint(&page, &frames, story.seconds)?;
    encode(&frames, sound.as_deref(), &out.join("proof.mp4"))?;
    sheet(&story, &frames, count, &out.join("film-sheet.png"))?;
    if let Some(at) = story.telling() {
        let still = frames.join(format!("{:05}.jpg", frame_at(at).min(count - 1)));
        let mut command = compose::ffmpeg();
        command.arg("-i").arg(still).args(["-vf", "scale=1280:-1,format=rgb24", "-frames:v", "1"]).arg(out.join("card.png"));
        compose::run(command, "make the picture of the card")?;
    }
    std::fs::remove_dir_all(&frames).ok();
    if story.seconds > TOO_LONG {
        eprintln!("the film takes {:.0} s; a reviewer watches about {TOO_LONG:.0} s: give fewer criteria a recording", story.seconds);
    }
    Ok(story.starts().into_iter().map(|(criterion, at)| (criterion, (at * 10.0).round() / 10.0)).collect())
}

/// The page with everything it needs inside, so it opens from a file and asks the network for nothing.
fn html(story: &Story, replays: &BTreeMap<String, Replay>, pictures: &BTreeMap<String, String>, sound: Option<&Path>) -> Result<String> {
    let font = |family: &str, bytes: &[u8]| {
        format!(
            "@font-face {{ font-family: \"{family}\"; src: url(data:font/woff2;base64,{}); font-weight: 100 800 }}\n",
            STANDARD.encode(bytes)
        )
    };
    let audio = match sound {
        Some(file) => format!(" src=\"data:audio/mpeg;base64,{}\"", STANDARD.encode(std::fs::read(file)?)),
        None => String::new(),
    };
    let language = serde_json::to_value(story.language)?.as_str().unwrap_or("en").to_owned();
    let parts: BTreeMap<&str, String> = BTreeMap::from([
        ("language", language),
        ("title", story.title.replace('&', "&amp;").replace('<', "&lt;")),
        ("fonts", font("Bricolage", SANS) + &font("JetBrains Mono", MONO)),
        ("css", STYLE.to_owned()),
        ("audio", audio),
        ("rrweb", PLAYER.replace("</script", "<\\/script")),
        ("story", in_script(&serde_json::to_string(story)?)),
        ("replays", in_script(&serde_json::to_string(replays)?)),
        ("pictures", serde_json::to_string(pictures)?),
        ("js", SCRIPT.to_owned()),
    ]);
    let mut page = String::new();
    let mut rest = PAGE;
    while let Some((before, after)) = rest.split_once("{{") {
        let (name, tail) = after.split_once("}}").context("the page has an open placeholder")?;
        page.push_str(before);
        page.push_str(parts.get(name).with_context(|| format!("the page asks for {name}"))?);
        rest = tail;
    }
    page.push_str(rest);
    Ok(page)
}

/// JSON that can stand inside a script element, whatever text the change put in it.
fn in_script(json: &str) -> String {
    json.replace('<', "\\u003c").replace('\u{2028}', "\\u2028").replace('\u{2029}', "\\u2029")
}

/// Speaks every sentence with the project's own command, and gives each one's file and length.
fn speak(command: &str, story: &Story, work: &Path) -> Result<BTreeMap<String, (PathBuf, f64)>> {
    let mut voices = BTreeMap::new();
    for (i, text) in story.sentences().into_iter().enumerate() {
        let file = work.join(format!("voice-{i:02}.wav"));
        let mut child = Command::new("sh")
            .arg("-c")
            .arg(command)
            .env("CHANGEPROOF_VOICE_OUT", &file)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .with_context(|| format!("cannot run the voice `{command}`"))?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(text.as_bytes()).ok();
        }
        if !child.wait()?.success() || !file.exists() {
            bail!("the voice `{command}` did not speak “{text}”");
        }
        let seconds = compose::duration(&file)?;
        voices.insert(text, (file, seconds));
    }
    Ok(voices)
}

/// Lays every spoken sentence at its moment, on one track as long as the film.
fn mix(story: &Story, voices: &BTreeMap<String, (PathBuf, f64)>, work: &Path) -> Result<PathBuf> {
    let target = work.join("voice.mp3");
    let mut command = compose::ffmpeg();
    let mut graph = String::new();
    let mut inputs = String::new();
    let mut count = 0;
    for scene in &story.scenes {
        for line in &scene.lines {
            let Some((file, _)) = voices.get(&line.text) else { continue };
            command.arg("-i").arg(file);
            let at = (scene.start + line.at + 0.1) * 1000.0;
            let _ = write!(graph, "[{count}:a]aresample=44100,aformat=channel_layouts=mono,adelay={at:.0}[a{count}];");
            let _ = write!(inputs, "[a{count}]");
            count += 1;
        }
    }
    let _ = write!(graph, "{inputs}amix=inputs={count}:normalize=0,apad,atrim=duration={:.3}[out]", story.seconds);
    command.args(["-filter_complex", &graph, "-map", "[out]", "-b:a", "96k", "-map_metadata", "-1", "-fflags", "+bitexact"]).arg(&target);
    compose::run(command, "mix the voice")?;
    Ok(target)
}

fn encode(frames: &Path, sound: Option<&Path>, target: &Path) -> Result<()> {
    let mut command = compose::ffmpeg();
    command.args(["-framerate", "30", "-i"]).arg(frames.join("%05d.jpg"));
    if let Some(sound) = sound {
        command.arg("-i").arg(sound).args(["-c:a", "aac", "-b:a", "128k", "-shortest"]);
    }
    command.args([
        "-c:v",
        "libx264",
        "-preset",
        "veryfast",
        "-crf",
        "20",
        "-pix_fmt",
        "yuv420p",
        "-g",
        "60",
        "-movflags",
        "+faststart",
        "-fflags",
        "+bitexact",
        "-flags:v",
        "+bitexact",
        "-map_metadata",
        "-1",
    ]);
    command.arg(target);
    compose::run(command, "encode the film")
}

/// One still per scene, near its end: what a person checks before anyone else sees the film.
fn sheet(story: &Story, frames: &Path, count: usize, target: &Path) -> Result<()> {
    let stills: Vec<PathBuf> = story
        .scenes
        .iter()
        .map(|s| {
            let at = frame_at(s.start + s.seconds - 0.2).min(count - 1);
            frames.join(format!("{at:05}.jpg"))
        })
        .collect();
    compose::tile(&stills, target)
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn frame_at(seconds: f64) -> usize {
    (seconds * FRAMES).round().max(0.0) as usize
}

/// Draws every frame of the page, with a few browsers at once. Each frame is the page at one moment, so
/// neither the machine's speed nor the number of browsers changes what is drawn.
fn paint(page: &Path, frames: &Path, seconds: f64) -> Result<usize> {
    let chrome = compose::chrome()?;
    let count = frame_at(seconds).max(1);
    let share = count.div_ceil(PAINTERS);
    std::thread::scope(|scope| {
        let painters: Vec<_> = (0..PAINTERS)
            .map(|k| {
                let chrome = &chrome;
                scope.spawn(move || {
                    let range = k * share..((k + 1) * share).min(count);
                    if range.is_empty() {
                        return Ok(());
                    }
                    let mut browser = Browser::open(chrome, &frames.join(format!("browser-{k}")), page)?;
                    range.into_iter().try_for_each(|n| {
                        #[allow(clippy::cast_precision_loss)]
                        let jpeg = browser.frame(n as f64 / FRAMES)?;
                        std::fs::write(frames.join(format!("{n:05}.jpg")), jpeg).context("cannot write a frame")
                    })
                })
            })
            .collect();
        painters.into_iter().try_for_each(|p| p.join().unwrap_or_else(|_| Err(anyhow::anyhow!("a painting thread stopped"))))
    })?;
    Ok(count)
}

/// A Chromium with the page open, driven over its own debugging protocol.
struct Browser {
    child: Child,
    socket: WebSocket<TcpStream>,
    session: String,
    last: u64,
}

impl Drop for Browser {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Browser {
    fn open(chrome: &Path, profile: &Path, page: &Path) -> Result<Self> {
        std::fs::create_dir_all(profile)?;
        let port_file = profile.join("DevToolsActivePort");
        let mut child = Command::new(chrome)
            .args(crate::compose::DRAWING)
            .args([
                "--remote-debugging-port=0",
                "--no-first-run",
                "--disable-background-networking",
                "--disable-component-update",
                "--window-size=1920,1080",
            ])
            .arg(format!("--user-data-dir={}", profile.display()))
            .arg("about:blank")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .with_context(|| format!("cannot run {}", chrome.display()))?;
        match Self::connect(&port_file) {
            Ok(socket) => {
                let mut browser = Self { child, socket, session: String::new(), last: 0 };
                browser.load(page)?;
                Ok(browser)
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                Err(e)
            }
        }
    }

    fn connect(port_file: &Path) -> Result<WebSocket<TcpStream>> {
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            if let Ok(text) = std::fs::read_to_string(port_file)
                && let Some((port, path)) = text.trim().split_once('\n')
            {
                let stream = TcpStream::connect(format!("127.0.0.1:{port}"))?;
                stream.set_read_timeout(Some(Duration::from_secs(60)))?;
                let (socket, _) = tungstenite::client(format!("ws://127.0.0.1:{port}{path}"), stream)
                    .map_err(|e| anyhow::anyhow!("cannot talk to Chromium: {e}"))?;
                return Ok(socket);
            }
            if Instant::now() > deadline {
                bail!("Chromium did not start within 30 s");
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn load(&mut self, page: &Path) -> Result<()> {
        let target = self.call("Target.createTarget", &json!({ "url": "about:blank" }))?;
        let attached = self.call("Target.attachToTarget", &json!({ "targetId": target["targetId"], "flatten": true }))?;
        attached["sessionId"].as_str().unwrap_or_default().clone_into(&mut self.session);
        self.call(
            "Emulation.setDeviceMetricsOverride",
            &json!({ "width": 1920, "height": 1080, "deviceScaleFactor": 1, "mobile": false }),
        )?;
        self.call("Network.enable", &json!({}))?;
        self.call("Network.setBlockedURLs", &json!({ "urls": ["http://*", "https://*"] }))?;
        self.call("Page.navigate", &json!({ "url": format!("file://{}#film-frames", page.display()) }))?;
        let deadline = Instant::now() + Duration::from_secs(60);
        while self.evaluate("document.readyState === 'complete' && Boolean(window.ready)")? != json!(true) {
            if Instant::now() > deadline {
                bail!("the page did not load; open {} in a browser to see why", page.display());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        self.evaluate("window.ready")?;
        Ok(())
    }

    fn frame(&mut self, at: f64) -> Result<Vec<u8>> {
        self.evaluate(&format!("window.seek({at:.5}); new Promise((done) => requestAnimationFrame(() => done(true)))"))?;
        let shot = self.call("Page.captureScreenshot", &json!({ "format": "jpeg", "quality": 94 }))?;
        STANDARD.decode(shot["data"].as_str().unwrap_or_default()).context("Chromium sent no picture")
    }

    fn evaluate(&mut self, expression: &str) -> Result<Value> {
        let answer = self.call("Runtime.evaluate", &json!({ "expression": expression, "awaitPromise": true, "returnByValue": true }))?;
        if let Some(problem) = answer.get("exceptionDetails") {
            let what = problem["exception"]["description"].as_str().or(problem["text"].as_str()).unwrap_or_default();
            bail!("the page failed: {what}");
        }
        Ok(answer["result"]["value"].clone())
    }

    fn call(&mut self, method: &str, params: &Value) -> Result<Value> {
        self.last += 1;
        let mut message = json!({ "id": self.last, "method": method, "params": params });
        if !self.session.is_empty() {
            message["sessionId"] = json!(self.session);
        }
        self.socket.send(Message::text(message.to_string())).map_err(|e| anyhow::anyhow!("Chromium stopped: {e}"))?;
        loop {
            let Message::Text(text) = self.socket.read().map_err(|e| anyhow::anyhow!("Chromium stopped during {method}: {e}"))? else {
                continue;
            };
            let answer: Value = serde_json::from_str(text.as_str())?;
            if answer["id"].as_u64() != Some(self.last) {
                continue;
            }
            if let Some(error) = answer.get("error") {
                bail!("{method} failed: {}", error["message"].as_str().unwrap_or_default());
            }
            return Ok(answer["result"].clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_keep_their_own_width_so_small_text_is_not_spaced_out() {
        let Ok(chrome) = crate::compose::chrome() else {
            eprintln!("skipped: no Chromium");
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let page = dir.path().join("page.html");
        let text = "Post a note for everyone";
        let html = format!(
            "<style>@font-face {{ font-family: Sans; src: url(data:font/woff2;base64,{}) }} span {{ font: 14px Sans }}</style><span>{text}</span><br><span style=\"font-size: 140px; white-space: nowrap\">{text}</span><script>window.ready = document.fonts.ready</script>",
            STANDARD.encode(MONO)
        );
        std::fs::write(&page, html).unwrap();
        let mut browser = Browser::open(&chrome, &dir.path().join("profile"), &page).unwrap();
        let widths = browser.evaluate("[...document.querySelectorAll('span')].map((s) => s.getBoundingClientRect().width)").unwrap();
        let (small, large) = (widths[0].as_f64().unwrap(), widths[1].as_f64().unwrap());
        assert!((small * 10.0 - large).abs() < large * 0.005, "14px: {small}, 140px: {large}");
    }

    #[test]
    fn text_from_the_change_cannot_leave_its_script() {
        let safe = in_script(&serde_json::to_string("</script><script>alert(1)</script>\u{2028}").unwrap());
        assert!(!safe.contains('<') && !safe.contains('\u{2028}'), "{safe}");
        assert_eq!(serde_json::from_str::<String>(&safe).unwrap(), "</script><script>alert(1)</script>\u{2028}");
    }
}
