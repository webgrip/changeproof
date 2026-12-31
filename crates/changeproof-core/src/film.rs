use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::criteria;
use crate::evidence::{Evidence, Outcome, Proof, Step, Surface};
use crate::ploeg;
use crate::verdict::{Judged, Verdict, judge};

pub const WIDTH: u32 = 1920;
pub const HEIGHT: u32 = 1080;

/// A place on the frame, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

/// Where a recording plays.
pub const STAGE: Area = Area { x: 48, y: 104, w: 1352, h: 760 };
/// The caption under the stage: what happens now, then the verdict.
pub const BAND: Area = Area { x: 48, y: 880, w: 1352, h: 168 };
/// The label of a stretch that plays faster than it happened, at the right end of the caption band.
pub const CHIP: Area = Area { x: 1066, y: 936, w: 300, h: 56 };
/// Seconds the last frame of a recording stands under its verdict, at least.
pub const VERDICT: f64 = 1.8;

/// The change and why it was made, for the opening and the rail.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct About {
    pub title: String,
    pub why: String,
    /// The ticket's reference, such as `VIK-123`, when the description or the ticket names one.
    #[serde(default)]
    pub ticket: String,
}

/// A few changed lines from the diff.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Excerpt {
    pub file: String,
    pub lines: Vec<String>,
}

/// One part of the film, in order.
#[derive(Debug, Clone, PartialEq)]
pub enum Beat {
    /// A page over the whole frame.
    Card { html: String, seconds: f64 },
    /// A recording in the stage. `chrome` is the frame around it, transparent where the recording shows.
    /// Each piece plays a stretch of the recording under its caption; then the last frame stands under
    /// `verdict` for `hold` seconds, and `chrome_after` shows the criterion's new state in the rail.
    Clip { media: String, chapter: usize, chrome: String, pieces: Vec<Piece>, verdict: String, hold: f64, chrome_after: String },
}

/// A stretch of a recording: one step.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub from: f64,
    pub to: f64,
    /// Seconds the stretch takes in the film; shorter than `to - from` means sped up.
    pub play: f64,
    /// Seconds its last frame then stands, so its caption can be read.
    pub freeze: f64,
    pub band: String,
    /// Says that the stretch plays faster than it happened.
    pub chip: Option<String>,
}

impl Piece {
    #[must_use]
    pub fn seconds(&self) -> f64 {
        self.play + self.freeze
    }
}

impl Beat {
    #[must_use]
    pub fn seconds(&self) -> f64 {
        match self {
            Self::Card { seconds, .. } => *seconds,
            Self::Clip { pieces, hold, .. } => pieces.iter().map(Piece::seconds).sum::<f64>() + hold,
        }
    }
}

/// The whole film, and the beat at which each criterion's chapter starts.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub beats: Vec<Beat>,
    pub starts: Vec<(String, usize)>,
}

impl Plan {
    #[must_use]
    pub fn seconds(&self) -> f64 {
        self.beats.iter().map(Beat::seconds).sum()
    }

    /// Whether the film holds a recording; without one it is not made.
    #[must_use]
    pub fn has_recording(&self) -> bool {
        self.beats.iter().any(|b| matches!(b, Beat::Clip { .. }))
    }
}

/// Seconds a text needs on screen: 20 characters a second, as subtitles are timed, plus a moment to find
/// it, and never less than 1.3.
#[must_use]
pub fn reading_seconds(text: &str) -> f64 {
    let characters = text.chars().count();
    (f64::from(u32::try_from(characters).unwrap_or(u32::MAX)) / 20.0 + 0.3).max(1.3)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mark {
    Open,
    Now,
    Shown,
    Failed,
    Unproven,
}

#[derive(Debug, Clone, PartialEq)]
struct Row {
    text: String,
    result: Mark,
}

/// What a chapter shows for one criterion.
enum Shot<'a> {
    Recording(&'a Judged<'a>),
    Answer(&'a Judged<'a>),
}

/// Plans the film from the evidence: the problem, one chapter per criterion with a recording or an API
/// answer, and the result. The criteria are the rows the report gives Ploeg, so film and report agree.
/// `lengths` gives each recording's length in seconds; `texts` the API exchanges by their media path.
#[must_use]
pub fn plan(
    evidence: &Evidence,
    description: &str,
    about: &About,
    code: &[Excerpt],
    texts: &BTreeMap<String, String>,
    lengths: &BTreeMap<String, f64>,
) -> Plan {
    let rows = rows(&ploeg::report(evidence, description, None));
    let judged = judge(evidence);
    let shots: Vec<Option<Shot>> = rows.iter().map(|row| shot(&judged, &row.text)).collect();
    let chaptered: Vec<usize> = shots.iter().enumerate().filter(|(_, s)| s.is_some()).map(|(i, _)| i).collect();
    let marks = |now: Option<usize>, done_through: Option<usize>, all: bool| -> Vec<Mark> {
        rows.iter()
            .enumerate()
            .map(|(i, r)| {
                if all || done_through.is_some_and(|d| shots[i].is_some() && i <= d && Some(i) != now) {
                    r.result
                } else if Some(i) == now {
                    Mark::Now
                } else {
                    Mark::Open
                }
            })
            .collect()
    };
    let rail_with = |m: Vec<Mark>| rail_html(about, &rows, &m);
    let mut beats = vec![Beat::Card {
        html: frame(&about.title, &rail_with(marks(None, None, false)), &Stage::Content(&problem_html(about)), Tone::Plain, true),
        seconds: (reading_seconds(&about.why) + 0.6).clamp(3.0, 5.0),
    }];
    let mut starts = Vec::new();
    let mut failures_shown: Vec<String> = Vec::new();
    for (chapter, &i) in chaptered.iter().enumerate() {
        let row = &rows[i];
        let header = format!("<span class=\"count\">Criterion {} of {}</span>{}", i + 1, rows.len(), esc(&row.text));
        let now = rail_with(marks(Some(i), i.checked_sub(1), false));
        let done = rail_with(marks(None, Some(i), false));
        starts.push((row.text.clone(), beats.len()));
        match &shots[i] {
            Some(Shot::Recording(j)) => {
                if let Some(before) = j.before.filter(|b| b.media.is_some() && b.outcome != Outcome::Passed) {
                    let failure = failure_words(before);
                    if !failures_shown.contains(&failure) {
                        failures_shown.push(failure.clone());
                        beats.push(before_beat(before, chapter, &header, &now, &failure, lengths));
                    }
                }
                if let Some(after) = j.after.filter(|a| a.media.is_some()) {
                    beats.push(after_beat(after, j.verdict, chapter, &header, &now, &done, &row.text, lengths));
                }
            }
            Some(Shot::Answer(j)) => {
                let text = |p: Option<&Proof>| p.and_then(|p| p.media.as_ref()).and_then(|m| texts.get(m)).cloned();
                let after = text(j.after).unwrap_or_default();
                let html = api_html(text(j.before).as_deref(), j.before.and_then(|b| b.detail.as_deref()), &after);
                beats.push(Beat::Card {
                    html: frame(&header, &done, &Stage::Content(&html), Tone::Plain, true),
                    seconds: (reading_seconds(&after) * 0.5 + 1.5).clamp(3.0, 5.0),
                });
            }
            None => {}
        }
    }
    let closing = close_html(&rows, &judged, &failures_shown, code);
    beats.push(Beat::Card {
        html: frame("The result", &rail_with(marks(None, None, true)), &Stage::Content(&closing.0), Tone::Plain, true),
        seconds: (reading_seconds(&closing.1) * 0.6).clamp(3.0, 5.0),
    });
    Plan { beats, starts }
}

fn shot<'a>(judged: &'a [Judged<'a>], row: &str) -> Option<Shot<'a>> {
    let mine: Vec<&Judged> = judged.iter().filter(|j| criteria::same(j.criterion, row)).collect();
    let watchable = |j: &&&Judged| {
        matches!(j.surface, Surface::Web | Surface::Behaviour | Surface::Cli)
            && matches!(j.verdict, Verdict::Shown | Verdict::ShownByNewProof | Verdict::Broken)
            && j.after.is_some_and(|a| a.media.is_some())
    };
    let rank = |j: &&Judged| match j.surface {
        Surface::Web | Surface::Behaviour => 0,
        _ => 1,
    };
    if let Some(j) = mine.iter().filter(watchable).min_by_key(|j| (j.verdict != Verdict::Broken, rank(j))) {
        let broken_first = mine.iter().filter(watchable).find(|j| j.verdict == Verdict::Broken);
        return Some(Shot::Recording(broken_first.unwrap_or(j)));
    }
    mine.into_iter()
        .find(|j| j.surface == Surface::Api && matches!(j.verdict, Verdict::Shown | Verdict::ShownByNewProof | Verdict::Broken))
        .map(Shot::Answer)
}

fn before_beat(before: &Proof, chapter: usize, header: &str, rail: &str, failure: &str, lengths: &BTreeMap<String, f64>) -> Beat {
    let media = before.media.clone().unwrap_or_default();
    let length = lengths.get(&media).copied().unwrap_or(f64::MAX);
    let steps = steps_of(before, length);
    let failing = steps.iter().position(|s| s.outcome == Outcome::Failed).unwrap_or(steps.len().saturating_sub(1));
    let first = failing.saturating_sub(1);
    let pieces = pieces(&steps, first, failing, None, length, true);
    Beat::Clip {
        media,
        chapter,
        chrome: frame(header, rail, &Stage::Recording, Tone::Before, false),
        pieces,
        verdict: verdict_html(false, "Before this change", &[failure]),
        hold: hold(&[failure]),
        chrome_after: frame(header, rail, &Stage::Recording, Tone::Before, false),
    }
}

#[allow(clippy::too_many_arguments)]
fn after_beat(
    after: &Proof,
    verdict: Verdict,
    chapter: usize,
    header: &str,
    rail: &str,
    done: &str,
    criterion: &str,
    lengths: &BTreeMap<String, f64>,
) -> Beat {
    let media = after.media.clone().unwrap_or_default();
    let length = lengths.get(&media).copied().unwrap_or(f64::MAX);
    let steps = steps_of(after, length);
    let checks = if verdict == Verdict::Broken { 0 } else { closing_checks(&steps) };
    let last = steps.len() - 1 - checks;
    let end = steps.last().map(|s| s.end);
    let pieces = pieces(&steps, 0, last, end, length, false);
    let (html, lines) = if verdict == Verdict::Broken {
        let failure = failure_words(after);
        (verdict_html(false, "Still fails with this change", &[failure.as_str()]), vec![failure])
    } else {
        let lines: Vec<String> = if checks > 0 {
            steps[steps.len() - checks..].iter().map(|s| s.text.clone()).collect()
        } else {
            vec![after.steps.last().map_or(criterion, |s| s.text.as_str()).to_owned()]
        };
        let shown: Vec<&str> = lines.iter().map(String::as_str).collect();
        (verdict_html(true, "With this change", &shown), lines)
    };
    let said: Vec<&str> = lines.iter().map(String::as_str).collect();
    Beat::Clip {
        media,
        chapter,
        chrome: frame(header, rail, &Stage::Recording, Tone::After, false),
        pieces,
        verdict: html,
        hold: hold(&said),
        chrome_after: frame(header, done, &Stage::Recording, Tone::After, false),
    }
}

/// How many steps at the end only check what the screen already shows: they pass at once, so nothing moves
/// while they run, and the verdict says them instead. At most two, and never every step.
fn closing_checks(steps: &[Step]) -> usize {
    let instant = steps.iter().rev().take_while(|s| s.outcome == Outcome::Passed && s.end - s.start < 0.4).count();
    instant.min(2).min(steps.len().saturating_sub(1))
}

/// Seconds the verdict stands: long enough to read, never shorter than [`VERDICT`].
fn hold(lines: &[&str]) -> f64 {
    round((reading_seconds(&lines.join(" ")) + 0.3).max(VERDICT))
}

/// The steps of a recording, or the whole recording as one step when the test named none.
fn steps_of(proof: &Proof, length: f64) -> Vec<Step> {
    if proof.steps.is_empty() {
        return vec![Step { text: proof.criterion.clone(), start: 0.0, end: length.min(60.0), outcome: proof.outcome, still: None }];
    }
    proof.steps.clone()
}

/// Cuts steps `first..=last` into pieces that follow the reader: a step stays as long as its caption
/// needs and at most 0.8 seconds longer; a longer one plays faster and says so. A test's first step opens
/// the page: only its last moment plays, and the page as it stands holds for the caption, so loading is
/// never filmed. The first piece of a part plays no more than its caption needs. On the old code the failing step is a wait
/// for something that never came: it takes 1.2 seconds and says how long it was. `end` lets the last piece
/// run on to the end of the checks that follow it.
fn pieces(steps: &[Step], first: usize, last: usize, end: Option<f64>, length: f64, before: bool) -> Vec<Piece> {
    let total = last + 1 - first;
    (first..=last)
        .map(|k| {
            let step = &steps[k];
            let needed = reading_seconds(&step.text);
            let failed = step.outcome == Outcome::Failed;
            let to = if k == last { (end.unwrap_or(step.end).max(step.end) + 0.4).min(length) } else { steps[k + 1].start };
            let from = if k == first { (step.start - 0.15).max(0.0) } else { step.start };
            let opening = k == 0 && !failed;
            let from = if opening {
                from.max(to - 0.3)
            } else if k == first && !(before && failed) {
                from.max(to - needed)
            } else {
                from
            };
            let to = to.max(from + 0.1);
            let span = to - from;
            let (play, chip) = if before && failed && span > 1.2 {
                (1.2, Some(chip_html(&format!("▶▶ {:.0} s wait, sped up", span.round()))))
            } else if span > needed + 0.8 {
                let play = needed + 0.8;
                let speed = span / play;
                (play, (speed >= 1.5).then(|| chip_html(&format!("▶▶ {:.0}× faster", speed.round()))))
            } else {
                (span, None)
            };
            let freeze = (needed - play).max(0.0);
            Piece {
                from: round(from),
                to: round(to),
                play: round(play),
                freeze: round(freeze),
                band: band_html(k + 1 - first, total, &step.text, failed),
                chip,
            }
        })
        .collect()
}

fn round(seconds: f64) -> f64 {
    (seconds * 100.0).round() / 100.0
}

/// What the old code did, in words a reviewer reads: the proof's detail without test runner terms.
fn failure_words(proof: &Proof) -> String {
    proof.detail.clone().unwrap_or_else(|| "it did not do this".to_owned())
}

fn rows(report: &Value) -> Vec<Row> {
    report["criteria"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|c| Row {
                    text: c["doneWhen"].as_str().unwrap_or_default().to_owned(),
                    result: match c["result"].as_str() {
                        Some("shown") => Mark::Shown,
                        Some("not_shown") => Mark::Failed,
                        _ => Mark::Unproven,
                    },
                })
                .collect()
        })
        .unwrap_or_default()
}

const STYLE: &str = r#"<style>
*{box-sizing:border-box;margin:0}
body{width:1920px;height:1080px;overflow:hidden;font-family:Inter,"DejaVu Sans",Arial,sans-serif;color:#e8eaed;background:transparent}
body.solid{background:#0f1115}
.head{position:absolute;left:48px;top:0;width:1352px;height:96px;display:flex;align-items:center;gap:18px;font-size:30px;font-weight:650;background:#0f1115;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.head .title{flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;display:flex;align-items:center;gap:18px}
.head .count{font-size:18px;font-weight:700;letter-spacing:.1em;text-transform:uppercase;color:#9aa0a6;background:#1d2128;border-radius:8px;padding:8px 12px;flex:none}
.stage{position:absolute;left:48px;top:104px;width:1352px;height:760px;border-radius:14px}
.stage.content{background:#161a20;padding:64px 72px;display:flex;flex-direction:column;justify-content:center}
.stage.before{box-shadow:0 0 0 5px #dc2626}.stage.after{box-shadow:0 0 0 5px #16a34a}
.tag{flex:none;font-size:20px;font-weight:800;letter-spacing:.08em;padding:9px 16px;border-radius:9px}
.tag.before{background:#dc2626;color:#fff}.tag.after{background:#16a34a;color:#fff}
.bandbg{position:absolute;left:48px;top:880px;width:1352px;height:168px;background:#0f1115}
.fill{position:absolute;background:#0f1115}
.rail{position:absolute;left:1440px;top:0;width:480px;height:1080px;background:#161a20;padding:40px 36px;display:flex;flex-direction:column;gap:12px}
.k{font-size:16px;font-weight:800;letter-spacing:.14em;text-transform:uppercase;color:#9aa0a6;margin-top:14px}
.change{font-size:22px;font-weight:650;line-height:1.3}
.ticket{display:inline-block;font-size:18px;font-weight:700;background:#2a2f38;border-radius:7px;padding:4px 10px;margin-bottom:4px}
.problem{font-size:21px;line-height:1.4;color:#c4c7cc}
ol{list-style:none;padding:0;display:flex;flex-direction:column;gap:12px}
li{display:flex;gap:14px;align-items:flex-start;font-size:21px;line-height:1.3;padding:10px 12px;border-radius:10px}
li .m{flex:none;width:34px;height:34px;border-radius:9px;display:flex;align-items:center;justify-content:center;font-size:20px;font-weight:800}
li small{display:block;font-size:15px;color:#9aa0a6;margin-top:3px;text-transform:uppercase;letter-spacing:.08em;font-weight:700}
li.open .m{background:#2a2d33;color:#9aa0a6}li.open{color:#9aa0a6}
li.now{background:#232a35;box-shadow:inset 0 0 0 2px #e8eaed}li.now .m{background:#e8eaed;color:#0f1115}
li.shown .m{background:#123d24;color:#4ade80}li.shown small{color:#4ade80}
li.failed .m{background:#46171a;color:#f87171}li.failed small{color:#f87171}
li.unproven .m{background:#2a2d33;color:#9aa0a6}
.more{font-size:17px;color:#9aa0a6}
.foot{margin-top:auto;font-size:15px;color:#7b8189;line-height:1.4}
.kicker{font-size:20px;font-weight:800;letter-spacing:.14em;text-transform:uppercase;color:#9aa0a6;margin-bottom:22px}
.big{font-size:52px;line-height:1.2;font-weight:700}
.sub{font-size:26px;line-height:1.45;color:#c4c7cc;margin-top:26px}
.result{font-size:46px;font-weight:750;margin-bottom:30px}.result.pass{color:#4ade80}.result.fail{color:#f87171}
.line{font-size:26px;line-height:1.4;color:#c4c7cc;margin:10px 0}
.columns{display:flex;gap:28px;margin-top:8px}.side{flex:1;min-width:0;border-radius:14px;overflow:hidden;background:#0f1115}
.side .h{padding:14px 22px;font-size:22px;font-weight:800}.side.fail .h{background:#7f1d1d;color:#fee2e2}.side.pass .h{background:#14532d;color:#dcfce7}
pre{font:22px/1.5 "JetBrains Mono","DejaVu Sans Mono",monospace;padding:20px 24px;white-space:pre-wrap;overflow:hidden;max-height:420px}
.side .n{padding:0 22px 18px;font-size:19px;color:#fca5a5}
.band{width:1352px;height:168px;display:flex;align-items:center;gap:22px;padding:0 360px 0 34px;background:#1d2128;border-radius:14px}
.band .i{flex:none;font-size:18px;font-weight:800;color:#9aa0a6;letter-spacing:.06em}
.band .t{font-size:34px;font-weight:650;line-height:1.25}
.band.fail .t{color:#fecaca}
.verdict{width:1352px;height:168px;display:flex;align-items:center;gap:24px;padding:0 34px;border-radius:14px}
.verdict.pass{background:#14532d}.verdict.fail{background:#7f1d1d}
.verdict .m{flex:none;font-size:56px;font-weight:800}
.verdict .w{font-size:19px;font-weight:800;letter-spacing:.1em;text-transform:uppercase;opacity:.85}
.verdict .t{font-size:34px;font-weight:700;line-height:1.25;margin-top:6px}.verdict .t.two{font-size:28px;margin-top:4px}
.chip{width:300px;height:56px;display:flex;align-items:center;justify-content:center;font-size:22px;font-weight:800;background:rgba(15,17,21,.88);color:#fbbf24;border-radius:28px;border:2px solid #fbbf24}
</style>"#;

fn page(body: &str, solid: bool) -> String {
    let class = if solid { " class=\"solid\"" } else { "" };
    format!("<!doctype html><html><head><meta charset=\"utf-8\">{STYLE}</head><body{class}>{body}</body></html>")
}

/// A small page, drawn on its own and laid over the frame.
fn piece_page(body: &str, w: u32, h: u32) -> String {
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\">{STYLE}<style>body{{width:{w}px;height:{h}px;background:transparent}}</style></head><body>{body}</body></html>"
    )
}

fn esc(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tone {
    Plain,
    Before,
    After,
}

enum Stage<'a> {
    Recording,
    Content(&'a str),
}

/// The whole frame: header, stage, caption band and rail. Around a recording it is transparent where the
/// recording plays, and the stage carries a red or green edge and a label saying which code this is.
fn frame(header: &str, rail: &str, stage: &Stage<'_>, tone: Tone, solid: bool) -> String {
    let (edge, tag) = match tone {
        Tone::Plain => ("", String::new()),
        Tone::Before => (" before", "<span class=\"tag before\">✗ BEFORE · OLD CODE</span>".to_owned()),
        Tone::After => (" after", "<span class=\"tag after\">✓ AFTER · THIS CHANGE</span>".to_owned()),
    };
    let stage = match stage {
        Stage::Recording => format!("<div class=\"stage{edge}\"></div>"),
        Stage::Content(html) => format!("<div class=\"stage content\">{html}</div>"),
    };
    let header = format!("<span class=\"title\">{header}</span>{tag}");
    let fill = "<div class=\"fill\" style=\"left:0;top:0;width:48px;height:1080px\"></div>\
                <div class=\"fill\" style=\"left:1400px;top:0;width:40px;height:1080px\"></div>\
                <div class=\"fill\" style=\"left:48px;top:96px;width:1352px;height:8px\"></div>\
                <div class=\"fill\" style=\"left:48px;top:864px;width:1352px;height:16px\"></div>\
                <div class=\"fill\" style=\"left:48px;top:1048px;width:1352px;height:32px\"></div>";
    page(&format!("{fill}<div class=\"head\">{header}</div>{stage}<div class=\"bandbg\"></div>{rail}"), solid)
}

fn rail_html(about: &About, rows: &[Row], marks: &[Mark]) -> String {
    let mut out = String::from("<aside class=\"rail\"><div class=\"k\">The change</div>");
    if !about.ticket.is_empty() {
        let _ = write!(out, "<div><span class=\"ticket\">{}</span></div>", esc(&about.ticket));
    }
    let _ = write!(out, "<div class=\"change\">{}</div>", esc(&clip_words(&about.title, 18)));
    if !about.why.is_empty() {
        let _ = write!(out, "<div class=\"k\">The problem</div><div class=\"problem\">{}</div>", esc(&clip_words(&about.why, 34)));
    }
    out.push_str("<div class=\"k\">Done when</div><ol>");
    for (row, mark) in rows.iter().zip(marks).take(6) {
        let (class, sign, word) = match mark {
            Mark::Open => ("open", "○", ""),
            Mark::Now => ("now", "▶", "showing now"),
            Mark::Shown => ("shown", "✓", "shown"),
            Mark::Failed => ("failed", "✗", "fails"),
            Mark::Unproven => ("unproven", "–", "no proof"),
        };
        let word = if word.is_empty() { String::new() } else { format!("<small>{word}</small>") };
        let _ =
            write!(out, "<li class=\"{class}\"><span class=\"m\">{sign}</span><div>{}{word}</div></li>", esc(&clip_words(&row.text, 16)));
    }
    out.push_str("</ol>");
    if rows.len() > 6 {
        let _ = write!(out, "<div class=\"more\">and {} more</div>", rows.len() - 6);
    }
    out.push_str("<div class=\"foot\">A real run of both commits. Stretches that play faster say so.</div></aside>");
    out
}

fn clip_words(text: &str, words: usize) -> String {
    let all: Vec<&str> = text.split_whitespace().collect();
    if all.len() <= words { all.join(" ") } else { format!("{}…", all[..words].join(" ")) }
}

fn problem_html(about: &About) -> String {
    let problem = if about.why.is_empty() { about.title.as_str() } else { about.why.as_str() };
    format!(
        "<div class=\"kicker\">The problem</div><div class=\"big\">{}</div><div class=\"sub\">This change: {}</div>",
        esc(problem),
        esc(&about.title)
    )
}

fn band_html(n: usize, of: usize, text: &str, failed: bool) -> String {
    let class = if failed { "band fail" } else { "band" };
    piece_page(
        &format!("<div class=\"{class}\"><span class=\"i\">STEP {n}/{of}</span><span class=\"t\">{}</span></div>", esc(text)),
        BAND.w,
        BAND.h,
    )
}

fn verdict_html(passed: bool, when: &str, lines: &[&str]) -> String {
    let (class, mark) = if passed { ("pass", "✓") } else { ("fail", "✗") };
    let size = if lines.len() > 1 { " two" } else { "" };
    let said = lines.iter().fold(String::new(), |mut out, l| {
        let _ = write!(out, "<div class=\"t{size}\">{}</div>", esc(l));
        out
    });
    piece_page(
        &format!(
            "<div class=\"verdict {class}\"><span class=\"m\">{mark}</span><div><div class=\"w\">{}</div>{said}</div></div>",
            esc(when)
        ),
        BAND.w,
        BAND.h,
    )
}

fn chip_html(text: &str) -> String {
    piece_page(&format!("<div class=\"chip\">{}</div>", esc(text)), CHIP.w, CHIP.h)
}

fn api_html(before: Option<&str>, why: Option<&str>, after: &str) -> String {
    let side = |class: &str, tag: &str, text: &str, note: Option<&str>| {
        let note = note.map(|n| format!("<div class=\"n\">{}</div>", esc(n))).unwrap_or_default();
        format!("<div class=\"side {class}\"><div class=\"h\">{tag}</div><pre>{}</pre>{note}</div>", esc(text))
    };
    let mut columns = String::new();
    if let Some(b) = before {
        columns.push_str(&side("fail", "✗ Before · old code", b, why));
    }
    columns.push_str(&side("pass", "✓ After · this change", after, None));
    format!("<div class=\"kicker\">What the API answers</div><div class=\"columns\">{columns}</div>")
}

/// The closing page and its words, for its reading time.
fn close_html(rows: &[Row], judged: &[Judged<'_>], failures: &[String], code: &[Excerpt]) -> (String, String) {
    let shown = rows.iter().filter(|r| r.result == Mark::Shown).count();
    let failed = rows.iter().filter(|r| r.result == Mark::Failed).count();
    let unproven = rows.iter().filter(|r| r.result == Mark::Unproven).count();
    let (class, headline) = if failed > 0 {
        ("fail", format!("✗ {failed} of {} criteria still fail", rows.len()))
    } else {
        ("pass", format!("✓ {shown} of {} criteria shown working", rows.len()))
    };
    let mut lines: Vec<String> = Vec::new();
    if let Some(first) = failures.first() {
        lines.push(format!("Before this change: {first}."));
    }
    if unproven > 0 {
        lines.push(format!("{unproven} without proof in this film."));
    }
    let still = judged.iter().filter(|j| j.surface == Surface::Unit && j.verdict == Verdict::StillHolds).count();
    if still > 0 {
        let (noun, verb) = if still == 1 { ("test", "passes") } else { ("tests", "pass") };
        lines.push(format!("{still} other {noun} passed before and still {verb}."));
    }
    if !code.is_empty() {
        let files: Vec<&str> = code.iter().map(|e| e.file.rsplit('/').next().unwrap_or(&e.file)).collect();
        lines.push(format!("Most changed: {}.", files.join(", ")));
    }
    let mut html = format!("<div class=\"kicker\">The result</div><div class=\"result {class}\">{}</div>", esc(&headline));
    for line in &lines {
        let _ = write!(html, "<div class=\"line\">{}</div>", esc(line));
    }
    (html, format!("{headline} {}", lines.join(" ")))
}

/// The lines a reviewer would look at first, from a unified diff of the change without its tests and
/// docs: the two files with the most changed lines, from each its biggest hunk, starting a few lines
/// before its first change and at most 16 lines long.
#[must_use]
pub fn excerpts(diff: &str) -> Vec<Excerpt> {
    let files = hunks(diff);
    let changed = |lines: &[String]| lines.iter().filter(|l| l.starts_with(['+', '-'])).count();
    let mut scored: Vec<(usize, String, Vec<String>)> = files
        .into_iter()
        .filter_map(|(file, hunks)| {
            let total = hunks.iter().map(|h| changed(h)).sum::<usize>();
            let best = hunks.into_iter().max_by_key(|h| changed(h))?;
            (total > 0).then_some((total, file, best))
        })
        .collect();
    scored.sort_by(|a, b| checks(&a.2).cmp(&checks(&b.2)).then_with(|| b.0.cmp(&a.0)).then_with(|| a.1.cmp(&b.1)));
    scored
        .into_iter()
        .take(2)
        .map(|(_, file, hunk)| {
            let first = hunk.iter().position(|l| l.starts_with(['+', '-'])).unwrap_or(0);
            let from = first.saturating_sub(3);
            Excerpt { file, lines: hunk.into_iter().skip(from).take(16).collect() }
        })
        .collect()
}

/// Every file of the diff with all its lines, the file with the most changed lines first.
#[must_use]
pub fn changes(diff: &str) -> Vec<Excerpt> {
    let mut files: Vec<Excerpt> = hunks(diff).into_iter().map(|(file, hunks)| Excerpt { file, lines: hunks.concat() }).collect();
    files.sort_by_key(|e| std::cmp::Reverse(e.lines.iter().filter(|l| l.starts_with(['+', '-'])).count()));
    files
}

fn hunks(diff: &str) -> Vec<(String, Vec<Vec<String>>)> {
    let mut files: Vec<(String, Vec<Vec<String>>)> = Vec::new();
    for line in diff.lines() {
        if let Some(rest) = line.strip_prefix("diff --git a/") {
            let name = rest.split_once(" b/").map_or(rest, |(_, b)| b).to_owned();
            files.push((name, Vec::new()));
        } else if line.starts_with("@@") {
            if let Some((_, hunks)) = files.last_mut() {
                hunks.push(Vec::new());
            }
        } else if let Some(hunk) = files.last_mut().and_then(|(_, h)| h.last_mut())
            && (line.starts_with(['+', '-', ' ']) && !line.starts_with("+++") && !line.starts_with("---"))
        {
            hunk.push(line.to_owned());
        }
    }
    files
}

/// Whether the lines a change adds are a test, also when neither its name nor its folder says so.
fn checks(hunk: &[String]) -> bool {
    let asserts = |line: &&String| {
        let code = line[1..].trim_start().trim_start_matches("await ");
        line.starts_with('+') && (code.starts_with("assert") || code.starts_with("expect("))
    };
    hunk.iter().filter(asserts).count() >= 2
}

/// The problem in a sentence or two: the first paragraph of plain prose, cut after the sentence that
/// passes 60 characters, and never longer than 220.
#[must_use]
pub fn why(description: &str) -> String {
    let mut out = String::new();
    for line in description.lines() {
        let t = line.trim();
        let skip = t.starts_with("<!--") || t.starts_with('_') || t.starts_with('#') || t.starts_with('|') || t.starts_with("```");
        if t.is_empty() {
            if !out.is_empty() {
                break;
            }
            continue;
        }
        if skip || t.starts_with("- ") || t.starts_with("* ") {
            if !out.is_empty() {
                break;
            }
            continue;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(t);
    }
    let plain = criteria::plain_words(&out);
    let mut kept = String::new();
    for sentence in plain.split_inclusive(". ") {
        kept.push_str(sentence);
        if kept.trim_end().chars().count() >= 60 {
            break;
        }
    }
    let kept = kept.trim_end().to_owned();
    if kept.chars().count() > 220 {
        let cut: String = kept.chars().take(217).collect();
        format!("{}…", cut.trim_end())
    } else {
        kept
    }
}

/// A title as a person writes it: a Conventional Commits prefix such as `feat(agents): ` goes, and the
/// first letter is a capital.
#[must_use]
pub fn headline(title: &str) -> String {
    let rest = title.split_once(": ").filter(|(prefix, _)| {
        let kind = prefix.trim_end_matches('!').split('(').next().unwrap_or_default();
        !kind.is_empty() && kind.chars().all(|c| c.is_ascii_lowercase()) && !prefix.contains(' ')
    });
    let text = rest.map_or(title, |(_, rest)| rest).trim();
    let mut chars = text.chars();
    chars.next().map(|c| c.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default()
}

/// A ticket reference such as `VIK-123` or `ABC-9`: the first word of capitals, a hyphen and digits.
#[must_use]
pub fn ticket(text: &str) -> String {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .find(|word| {
            word.split_once('-').is_some_and(|(letters, digits)| {
                (2..=10).contains(&letters.len())
                    && letters.chars().all(|c| c.is_ascii_uppercase())
                    && !digits.is_empty()
                    && digits.chars().all(|c| c.is_ascii_digit())
            })
        })
        .unwrap_or_default()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVIDENCE: &str = r#"{"version":1,"base":"a","head":"b","proofs":[
      {"id":"web:cart","surface":"web","criterion":"The cart total includes every item","side":"before","outcome":"failed",
       "detail":"expected “€42.50”, the page showed “€30.00”","media":"before/web/cart.webm","steps":[
         {"text":"Open the shop","start":0.05,"end":0.4,"outcome":"passed"},
         {"text":"Add three items","start":0.4,"end":1.4,"outcome":"passed"},
         {"text":"The total is €42.50","start":1.4,"end":3.4,"outcome":"failed"}]},
      {"id":"web:cart","surface":"web","criterion":"The cart total includes every item","side":"after","outcome":"passed",
       "media":"after/web/cart.webm","steps":[
         {"text":"Open the shop","start":0.05,"end":0.4,"outcome":"passed"},
         {"text":"Add three items","start":0.4,"end":6.4,"outcome":"passed"},
         {"text":"The total is €42.50","start":6.4,"end":6.42,"outcome":"passed"}]},
      {"id":"web:one","surface":"web","criterion":"One item costs its price","side":"before","outcome":"failed",
       "detail":"expected “€42.50”, the page showed “€30.00”","media":"before/web/one.webm","steps":[
         {"text":"The total is €12.50","start":0.1,"end":2.1,"outcome":"failed"}]},
      {"id":"web:one","surface":"web","criterion":"One item costs its price","side":"after","outcome":"passed",
       "media":"after/web/one.webm","steps":[{"text":"The total is €12.50","start":0.1,"end":0.2,"outcome":"passed"}]},
      {"id":"unit:x","surface":"unit","criterion":"An empty cart totals zero","side":"before","outcome":"passed"},
      {"id":"unit:x","surface":"unit","criterion":"An empty cart totals zero","side":"after","outcome":"passed"}]}"#;

    const DESCRIPTION: &str =
        "## Done when\n- The cart total includes every item\n- One item costs its price\n- Totals print two decimals\n";

    fn plan_of() -> Plan {
        let about = About { title: "Count the last item".into(), why: "The cart left the last item out.".into(), ticket: "VIK-7".into() };
        let lengths = BTreeMap::from([
            ("before/web/cart.webm".to_owned(), 3.9),
            ("after/web/cart.webm".to_owned(), 7.0),
            ("before/web/one.webm".to_owned(), 2.5),
            ("after/web/one.webm".to_owned(), 0.9),
        ]);
        plan(&Evidence::parse(EVIDENCE).unwrap(), DESCRIPTION, &about, &[], &BTreeMap::new(), &lengths)
    }

    fn kinds(plan: &Plan) -> Vec<String> {
        plan.beats
            .iter()
            .map(|b| match b {
                Beat::Card { .. } => "card".to_owned(),
                Beat::Clip { media, .. } => media.clone(),
            })
            .collect()
    }

    #[test]
    fn the_film_opens_on_the_problem_and_shows_a_failure_only_once() {
        let plan = plan_of();
        assert_eq!(kinds(&plan), ["card", "before/web/cart.webm", "after/web/cart.webm", "after/web/one.webm", "card"]);
        assert_eq!(plan.starts, [("The cart total includes every item".to_owned(), 1), ("One item costs its price".to_owned(), 3)]);
        let Beat::Card { html, .. } = &plan.beats[0] else { panic!() };
        assert!(html.contains("The cart left the last item out.") && html.contains("VIK-7"));
        assert!(html.contains("<li class=\"open\">"));
        let Beat::Card { html, .. } = &plan.beats[4] else { panic!() };
        assert!(html.contains("✓ 2 of 3 criteria shown working"), "{html}");
        assert!(html.contains("Before this change: expected “€42.50”, the page showed “€30.00”."));
        assert!(html.contains("1 without proof in this film.") && html.contains("1 other test passed before and still passes."));
    }

    #[test]
    fn the_old_code_shows_only_the_step_before_its_failure_and_the_wait_is_labelled() {
        let plan = plan_of();
        let Beat::Clip { pieces, verdict, chrome, .. } = &plan.beats[1] else { panic!() };
        assert_eq!(pieces.len(), 2);
        assert_eq!((pieces[0].from, pieces[0].to), (0.25, 1.4));
        assert_eq!(pieces[0].chip, None);
        let wait = &pieces[1];
        assert_eq!((wait.from, wait.to, wait.play), (1.4, 3.8, 1.2));
        assert!(wait.chip.as_deref().is_some_and(|c| c.contains("▶▶ 2 s wait, sped up")));
        assert!(wait.band.contains("band fail") && wait.band.contains("STEP 2/2"));
        assert!(verdict.contains("verdict fail") && verdict.contains("Before this change"));
        assert!(chrome.contains("BEFORE · OLD CODE") && chrome.contains("<li class=\"now\">"));
    }

    #[test]
    fn the_new_code_plays_every_step_as_long_as_its_caption_needs() {
        let plan = plan_of();
        let Beat::Clip { pieces, verdict, chrome_after, .. } = &plan.beats[2] else { panic!() };
        assert_eq!(pieces.len(), 2, "the closing check goes into the verdict");
        assert_eq!((pieces[0].from, pieces[0].play, pieces[0].freeze), (0.1, 0.3, 1.0));
        let slow = &pieces[1];
        assert_eq!((slow.to, slow.play, slow.freeze), (6.82, 2.1, 0.0));
        assert!(slow.chip.as_deref().is_some_and(|c| c.contains("▶▶ 3× faster")));
        assert!(verdict.contains("verdict pass") && verdict.contains("The total is €42.50"));
        assert!(chrome_after.contains("<li class=\"shown\">"));
        assert!(plan.seconds() < 24.0, "{}", plan.seconds());
    }

    #[test]
    fn words_are_escaped_and_reading_time_has_a_floor() {
        let about = About { title: "Use <b> & \"quotes\"".into(), why: String::new(), ticket: String::new() };
        let plan = plan(&Evidence::parse(EVIDENCE).unwrap(), "", &about, &[], &BTreeMap::new(), &BTreeMap::new());
        let Beat::Card { html, .. } = &plan.beats[0] else { panic!() };
        assert!(html.contains("Use &lt;b&gt; &amp; &quot;quotes&quot;"));
        assert!((reading_seconds("one") - 1.3).abs() < 1e-9);
        assert!((reading_seconds(&"x".repeat(60)) - 3.3).abs() < 1e-9);
    }

    #[test]
    fn the_excerpt_is_the_biggest_change_of_the_most_changed_files() {
        let diff = "\
diff --git a/small.go b/small.go
@@ -1,3 +1,3 @@
 package small
-const a = 1
+const a = 2
diff --git a/big.go b/big.go
--- a/big.go
+++ b/big.go
@@ -1,2 +1,2 @@
 one
-two
+TWO
@@ -10,8 +10,10 @@ func f() {
 a
 b
 c
 d
-e
+E
+F
+G
 h
";
        let found = excerpts(diff);
        assert_eq!(found.iter().map(|e| e.file.as_str()).collect::<Vec<_>>(), ["big.go", "small.go"]);
        assert_eq!(found[0].lines, [" b", " c", " d", "-e", "+E", "+F", "+G", " h"]);
        assert_eq!(excerpts(""), Vec::<Excerpt>::new());
    }

    #[test]
    fn a_test_script_comes_after_the_code_it_checks_wherever_it_lives() {
        let diff = "\
diff --git a/scripts/browser/feeds.mjs b/scripts/browser/feeds.mjs
--- a/scripts/browser/feeds.mjs
+++ b/scripts/browser/feeds.mjs
@@ -1,1 +1,6 @@
 open();
+type('hello');
+refresh();
+assert.equal(note(), 'hello');
+await expect(page).toBeOpen();
+done();
diff --git a/src/form.js b/src/form.js
--- a/src/form.js
+++ b/src/form.js
@@ -1,1 +1,1 @@
-clear();
+keep();
";
        let found = excerpts(diff);
        assert_eq!(found.iter().map(|e| e.file.as_str()).collect::<Vec<_>>(), ["src/form.js", "scripts/browser/feeds.mjs"]);
    }

    #[test]
    fn the_problem_is_the_first_sentence_of_prose_that_says_enough() {
        let description = "<!-- attribution -->\n_Requested by **Ryan**_\n\n## What was wrong\n\nPloeg sent the writer back at the first **failing** job, before the others reported. Others still ran.\n\nSecond paragraph.\n";
        assert_eq!(why(description), "Ploeg sent the writer back at the first failing job, before the others reported.");
        assert_eq!(why("Short. And then the rest of what went wrong here."), "Short. And then the rest of what went wrong here.");
        assert_eq!(why(""), "");
    }

    #[test]
    fn a_title_reads_without_its_commit_prefix() {
        assert_eq!(headline("feat(agents): fill in the Team by what matters most"), "Fill in the Team by what matters most");
        assert_eq!(headline("fix!: keep it"), "Keep it");
        assert_eq!(headline("Note: this stays"), "Note: this stays");
        assert_eq!(headline("count the last item"), "Count the last item");
    }

    #[test]
    fn a_ticket_is_capitals_a_hyphen_and_digits() {
        assert_eq!(ticket("Work from the board carries VIK-123, see https://x"), "VIK-123");
        assert_eq!(ticket("utf-8 and A-1 and fix-up"), "");
    }
}
