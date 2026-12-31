use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::Value;

use crate::config::{Film, Language};
use crate::criteria;
use crate::evidence::{Evidence, Outcome, Proof, Side, Surface};
use crate::film::{About, Excerpt, reading_seconds};
use crate::learn::{self, Found, Lesson};
use crate::patterns::{self, Note, Pattern};
use crate::ploeg;
use crate::replay::{Call, Replay};
use crate::verdict::{Judged, Verdict, judge};

/// Seconds between the end of a spoken sentence and what follows it.
const BREATH: f64 = 0.35;
/// Seconds of a test's opening that are played: before the first click a page only loads.
const OPENING: f64 = 0.5;
/// Seconds a page may still need to show what a step did.
const SETTLE: f64 = 0.3;
/// Letters of what a page showed that fit in a sentence.
const QUOTED: usize = 48;
/// Seconds a wait for something that never came takes in the film.
const WAIT: f64 = 1.2;

/// The page a reviewer operates and the film drawn from it: every scene, its words and when they come.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Story {
    pub language: Language,
    pub title: String,
    pub why: String,
    pub ticket: String,
    pub criteria: Vec<Criterion>,
    pub scenes: Vec<Scene>,
    pub seconds: f64,
    /// What the change can teach, for the page alone.
    pub lessons: Vec<Lesson>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Criterion {
    pub text: String,
    /// `shown`, `not_shown` or `not_tried`, as in the report.
    pub result: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Scene {
    pub start: f64,
    pub seconds: f64,
    /// What the scene is, in a word or two.
    pub chip: String,
    /// The criterion the scene is about.
    pub criterion: Option<usize>,
    /// The criteria that already have their mark when the scene starts.
    pub done: Vec<usize>,
    pub lines: Vec<Line>,
    #[serde(flatten)]
    pub what: What,
}

/// A sentence at the top of the picture, from `at` seconds into its scene until the next one.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Line {
    pub at: f64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum What {
    Take(Take),
    Contrast(Contrast),
    Cause { rows: Vec<Exchange> },
    Code { file: String, rows: Vec<String>, notes: Vec<Note> },
    Answer { before: Vec<Marked>, after: Vec<Marked> },
    Pattern(Pattern),
    Close { title: String, more: Vec<String>, preview: Option<String> },
}

/// A replay of the page on one side.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Take {
    /// The replay's file in the package.
    pub replay: String,
    pub side: Side,
    pub pieces: Vec<Piece>,
    /// When the verdict falls, in seconds into the scene.
    pub verdict: f64,
    pub good: bool,
    /// The words the verdict rests on, in full, to find the place on the page to mark.
    pub checks: String,
    /// What the old code did with this criterion, when no scene shows it.
    pub was: Option<String>,
    /// The part of the screen it is about, to look at from close by.
    pub part: Option<(u32, u32, u32, u32)>,
}

/// The same place on the old and the new screen, next to each other.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Contrast {
    #[serde(flatten)]
    pub screens: Screens,
    /// What went wrong on the old screen.
    pub was: String,
    /// What is right on the new one, in the words of the step that failed before.
    pub now: String,
}

/// The last screen of one test on both sides, by their paths in the package, and where they differ.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Screens {
    pub before: String,
    pub after: String,
    /// Left, top, width and height of the part to show.
    pub part: (u32, u32, u32, u32),
}

/// A stretch of the replay: from `at` in the scene it plays `from` to `to` in `play` seconds, then stands.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Piece {
    pub at: f64,
    pub from: f64,
    pub to: f64,
    pub play: f64,
    /// Says that the stretch plays faster than it happened.
    pub faster: Option<String>,
}

/// One request, and its answer on both sides.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Exchange {
    pub label: String,
    /// A header the request has now and did not have before.
    pub header: Option<String>,
    pub before: String,
    pub after: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Marked {
    pub text: String,
    /// Whether the other side lacks this line.
    pub differs: bool,
}

/// What the story is made of, besides the evidence.
#[derive(Debug, Clone, Copy)]
pub struct Sources<'a> {
    pub description: &'a str,
    pub about: &'a About,
    pub code: &'a [Excerpt],
    /// The lessons the whole change calls for.
    pub learn: &'a [Found],
    /// The API exchanges, by their media path.
    pub texts: &'a BTreeMap<String, String>,
    /// The replays, by their path in the package.
    pub replays: &'a BTreeMap<String, Replay>,
    /// Where the last screens of a test differ, by the path of its replay on the new code.
    pub screens: &'a BTreeMap<String, Screens>,
    pub film: &'a Film,
    /// Seconds each sentence takes when spoken; empty for a silent film.
    pub spoken: &'a BTreeMap<String, f64>,
}

/// Where the replay of a recording is kept, next to it.
#[must_use]
pub fn replay_path(media: &str) -> Option<String> {
    media.strip_suffix(".webm").map(|stem| format!("{stem}.replay.json"))
}

impl Story {
    /// The second at which one still says the most: old next to new, else the first criterion on the new code.
    #[must_use]
    pub fn telling(&self) -> Option<f64> {
        let contrast = self.scenes.iter().find(|s| matches!(s.what, What::Contrast(_)));
        let proof = || self.scenes.iter().find(|s| matches!(&s.what, What::Take(t) if t.side == Side::After));
        contrast.or_else(proof).map(|s| s.start + s.seconds - 0.2)
    }

    /// Every sentence once, in the order the film says them.
    #[must_use]
    pub fn sentences(&self) -> Vec<String> {
        let mut seen = BTreeSet::new();
        self.scenes.iter().flat_map(|s| &s.lines).filter(|l| seen.insert(l.text.clone())).map(|l| l.text.clone()).collect()
    }

    /// The second at which each criterion's scene starts.
    #[must_use]
    pub fn starts(&self) -> Vec<(String, f64)> {
        self.scenes
            .iter()
            .filter(|s| !matches!(&s.what, What::Take(t) if t.side == Side::Before) && !matches!(&s.what, What::Contrast(_)))
            .filter_map(|s| Some((self.criteria[s.criterion?].text.clone(), s.start)))
            .collect()
    }
}

/// Tells the change from the evidence alone: the problem on the old code, its cause in the requests, the
/// code, each criterion on the new code, the pattern when a rule knows it, and the result. `None` when no
/// criterion has a replay: then there is nothing on a screen to show.
#[must_use]
pub fn tell(evidence: &Evidence, from: &Sources<'_>) -> Option<Story> {
    let judged = judge(evidence);
    let rows = criteria_of(evidence, from.description);
    let shots: Vec<Option<&Judged>> = rows.iter().map(|row| shot(&judged, &row.text, from)).collect();
    if !shots.iter().flatten().any(|j| replay_of(j.after, from).is_some()) {
        return None;
    }
    let words = Words { language: from.film.language };
    let teller = Teller { from, words };
    let mut scenes = Vec::new();
    let mut shown_failure = None;
    let opening = shots.iter().enumerate().find_map(|(i, s)| {
        let j = s.as_ref()?;
        let (path, replay) = replay_of(j.before, from)?;
        (j.before?.outcome == Outcome::Failed).then_some((i, *j, path, replay))
    });
    if let Some((i, j, path, replay)) = opening {
        let detail = j.before.and_then(|b| b.detail.as_deref()).unwrap_or_default();
        scenes.push(teller.problem(i, path, replay, detail, screens_of(j, from)));
        scenes.extend(teller.contrast(i, &rows[i], j, &words.failure(detail)));
        shown_failure = Some(i);
        if let Some((_, now)) = replay_of(j.after, from) {
            scenes.extend(teller.cause(replay, now));
        }
    }
    let pattern = patterns::recognise(from.code, from.film.language)
        .or_else(|| from.learn.iter().find_map(|f| patterns::called(&f.id, from.code, from.film.language)));
    scenes.extend(from.code.iter().enumerate().map(|(k, e)| teller.code(k, e, pattern.as_ref())));
    let mut done = Vec::new();
    for (i, shot) in shots.iter().enumerate() {
        let Some(j) = shot else { continue };
        let contrast = match j.before.filter(|b| b.outcome == Outcome::Failed && shown_failure != Some(i)) {
            Some(b) => teller.contrast(i, &rows[i], j, &words.failure(b.detail.as_deref().unwrap_or_default())),
            None => None,
        };
        let told = contrast.is_some();
        scenes.extend(contrast.map(|scene| Scene { done: done.clone(), ..scene }));
        let mut scene = match replay_of(j.after, from) {
            Some((path, replay)) => {
                let was = j
                    .before
                    .filter(|b| !told && b.outcome == Outcome::Failed && shown_failure != Some(i))
                    .and_then(|b| b.detail.as_deref());
                teller.proof(i, path, replay, &rows[i], was, j)
            }
            None => match teller.answer(i, &rows[i], j) {
                Some(scene) => scene,
                None => continue,
            },
        };
        scene.done.clone_from(&done);
        done.push(i);
        scenes.push(scene);
    }
    scenes.extend(pattern.map(|p| teller.pattern(p)));
    scenes.push(teller.close(&rows, &judged));
    let mut clock = 0.0;
    for scene in &mut scenes {
        scene.start = round(clock);
        clock += scene.seconds;
    }
    Some(Story {
        language: from.film.language,
        title: from.about.title.clone(),
        why: from.about.why.clone(),
        ticket: from.about.ticket.clone(),
        criteria: rows,
        scenes,
        seconds: round(clock),
        lessons: learn::teach(from.learn, from.film.language),
    })
}

pub(crate) fn criteria_of(evidence: &Evidence, description: &str) -> Vec<Criterion> {
    let report = ploeg::report(evidence, description, None);
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    report["criteria"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| Criterion { text: text(&c["doneWhen"]), result: text(&c["result"]) })
        .collect()
}

/// The proof that shows a criterion best: one with a replay, a broken one first, else an API exchange.
fn shot<'a>(judged: &'a [Judged<'a>], criterion: &str, from: &Sources<'_>) -> Option<&'a Judged<'a>> {
    let mine = || judged.iter().filter(|j| criteria::same(j.criterion, criterion) && j.verdict != Verdict::NotRun);
    mine()
        .filter(|j| j.surface != Surface::Visual && replay_of(j.after, from).is_some())
        .min_by_key(|j| (j.verdict != Verdict::Broken, j.verdict == Verdict::StillHolds))
        .or_else(|| mine().find(|j| j.surface == Surface::Api))
}

fn replay_of<'a>(proof: Option<&Proof>, from: &Sources<'a>) -> Option<(&'a str, &'a Replay)> {
    let path = replay_path(proof?.media.as_deref()?)?;
    from.replays.get_key_value(&path).filter(|(_, r)| !r.steps.is_empty()).map(|(k, r)| (k.as_str(), r))
}

fn screens_of<'a>(judged: &Judged<'_>, from: &Sources<'a>) -> Option<&'a Screens> {
    from.screens.get(&replay_path(judged.after?.media.as_deref()?)?)
}

fn round(seconds: f64) -> f64 {
    (seconds * 1000.0).round() / 1000.0
}

struct Teller<'a> {
    from: &'a Sources<'a>,
    words: Words,
}

impl Teller<'_> {
    /// Seconds a sentence needs: to be read, and to be spoken when the film has a voice.
    fn needs(&self, text: &str) -> f64 {
        let spoken = self.from.spoken.get(text).map_or(0.0, |s| s + BREATH);
        reading_seconds(text).max(spoken)
    }

    /// Sentences one after the other, each for as long as it needs plus `extra`.
    fn lines(&self, texts: Vec<String>, extra: f64) -> (Vec<Line>, f64) {
        let mut at = 0.0;
        let lines = texts
            .into_iter()
            .map(|text| {
                let line = Line { at: round(at), text };
                at += self.needs(&line.text) + extra;
                line
            })
            .collect();
        (lines, round(at))
    }

    fn scene(chip: &str, criterion: Option<usize>, seconds: f64, lines: Vec<Line>, what: What) -> Scene {
        Scene { start: 0.0, seconds: round(seconds), chip: chip.to_owned(), criterion, done: Vec::new(), lines, what }
    }

    /// Old next to new, when the test failed on the old code, passes now, and the screens show it.
    fn contrast(&self, criterion: usize, row: &Criterion, judged: &Judged<'_>, failure: &str) -> Option<Scene> {
        let screens = screens_of(judged, self.from)?;
        let (_, old) = replay_of(judged.before, self.from)?;
        if judged.after?.outcome != Outcome::Passed {
            return None;
        }
        let now = old.steps.iter().find(|s| s.outcome == Outcome::Failed).map_or_else(|| row.text.clone(), |s| s.text.clone());
        let reading = 0.6 + reading_seconds(failure) + reading_seconds(&now);
        let what = What::Contrast(Contrast { screens: screens.clone(), was: failure.to_owned(), now });
        let (lines, needs) = self.lines(vec![row.text.clone()], 1.0);
        Some(Self::scene(self.words.contrast(), Some(criterion), needs.max(reading + 1.0).max(5.0), lines, what))
    }

    fn problem(&self, criterion: usize, path: &str, replay: &Replay, detail: &str, screens: Option<&Screens>) -> Scene {
        let failure = &self.words.failure(detail);
        let failing = replay.steps.iter().position(|s| s.outcome == Outcome::Failed).unwrap_or(replay.steps.len() - 1);
        let why = if self.from.about.why.is_empty() { &self.from.about.title } else { &self.from.about.why };
        let mut pieces = Vec::new();
        let mut at = 0.0;
        for k in 0..failing {
            at = self.piece(&mut pieces, replay, k, at, 0.4, 2.4);
        }
        let late = if replay.clicks.is_empty() { 0.0 } else { round((self.needs(why) - at).max(0.0) / 2.0) };
        for piece in &mut pieces {
            piece.at = round(piece.at + late);
        }
        at = (at + late).max(self.needs(why));
        let verdict = round(at + 0.3);
        let wait = &replay.steps[failing];
        let from = pieces.last().map_or(wait.start, |p| p.to.max(wait.start)).min(wait.end);
        let took = wait.end - from;
        let play = took.clamp(0.1, WAIT);
        pieces.push(Piece { at: round(at), from, to: wait.end, play: round(play), faster: self.words.faster(took / play) });
        let lines = vec![Line { at: 0.0, text: why.clone() }, Line { at: round(at), text: failure.to_owned() }];
        let seconds = at + self.needs(failure).max(play) + 0.6;
        let take = Take {
            replay: path.to_owned(),
            side: Side::Before,
            pieces,
            verdict,
            good: false,
            checks: detail.to_owned(),
            was: None,
            part: screens.map(|s| s.part),
        };
        Self::scene(self.words.before(), Some(criterion), seconds, lines, What::Take(take))
    }

    /// Adds the stretch of step `k`, at least `least` and at most `most` seconds, and returns when it ends.
    fn piece(&self, pieces: &mut Vec<Piece>, replay: &Replay, k: usize, at: f64, least: f64, most: f64) -> f64 {
        let step = &replay.steps[k];
        let click = |after: f64| replay.clicks.iter().map(|c| c.t).find(|t| *t >= after);
        let ends = replay.steps.get(k + 1).map_or(replay.length, |next| next.start).max(step.end);
        let settled = (ends + SETTLE).min(replay.length).min(click(ends).map_or(f64::MAX, |t| t - 0.05));
        let opens = if pieces.is_empty() && click(0.0).is_none_or(|t| t > step.end) { step.end - OPENING } else { 0.0 };
        let from = pieces.last().map_or(0.0, |p| p.to).max(step.start).max(opens);
        let to = settled.max(ends).max(from);
        let took = to - from;
        let play = took.min(most);
        pieces.push(Piece { at: round(at), from, to, play: round(play), faster: self.words.faster(took / play.max(0.01)) });
        at + play.max(least)
    }

    fn proof(&self, criterion: usize, path: &str, replay: &Replay, row: &Criterion, was: Option<&str>, judged: &Judged<'_>) -> Scene {
        let mut pieces = Vec::new();
        let mut lines = Vec::new();
        let mut at = 0.0;
        let mut verdict = 0.0;
        for (k, step) in replay.steps.iter().enumerate() {
            let needs = self.needs(&step.text);
            lines.push(Line { at: round(at), text: step.text.clone() });
            verdict = at + (step.end - step.start).min(needs + 0.8) + 0.3;
            at = self.piece(&mut pieces, replay, k, at, needs, needs + 0.8);
        }
        let good = judged.verdict != Verdict::Broken;
        let mut checks = replay.steps.last().map(|s| s.text.clone()).unwrap_or_default();
        if !good {
            judged.after.and_then(|a| a.detail.as_deref()).unwrap_or_default().clone_into(&mut checks);
            let failure = self.words.failure(&checks);
            verdict = at;
            lines.push(Line { at: round(at), text: failure.clone() });
            at += self.needs(&failure);
        }
        let seconds = at.max(verdict + 1.2) + 0.4;
        let was = was.map(|w| self.words.failure(w));
        let chip = if row.result == "not_shown" { self.words.still_wrong() } else { self.words.after() };
        let take = Take {
            replay: path.to_owned(),
            side: Side::After,
            pieces,
            verdict: round(verdict),
            good,
            checks,
            was,
            part: screens_of(judged, self.from).map(|s| s.part),
        };
        Self::scene(chip, Some(criterion), seconds, lines, What::Take(take))
    }

    /// The requests that differ between the old and the new run of the same test.
    fn cause(&self, before: &Replay, after: &Replay) -> Option<Scene> {
        let answered = |r: &Replay| -> Vec<Call> { r.calls.iter().filter(|c| c.end.is_some()).cloned().collect() };
        let (old, new) = (answered(before), answered(after));
        let mut rows = Vec::new();
        let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
        for a in &old {
            let nth = seen.entry(&a.label).or_default();
            let twin = new.iter().filter(|b| b.label == a.label).nth(*nth);
            *nth += 1;
            let Some(b) = twin else { continue };
            let header = b.headers.iter().find(|(name, _)| !a.headers.iter().any(|(n, _)| n == name)).map(|(name, _)| title_case(name));
            let (was, is) = differing(a, b);
            if header.is_some() || was != is {
                rows.push(Exchange { label: a.label.clone(), header, before: was, after: is });
            }
        }
        if rows.is_empty() {
            return None;
        }
        let changing = rows.iter().any(|r| !r.label.starts_with("GET "));
        if changing {
            rows.retain(|r| !r.label.starts_with("GET "));
        }
        let skip = rows.len().saturating_sub(3);
        rows.drain(..skip);
        let says = match rows.iter().find_map(|r| r.header.clone()) {
            Some(header) => vec![self.words.new_header(&header)],
            None => vec![self.words.same_question()],
        };
        let (lines, seconds) = self.lines(says, 1.6);
        Some(Self::scene(self.words.cause(), None, seconds.max(4.5), lines, What::Cause { rows }))
    }

    fn code(&self, k: usize, excerpt: &Excerpt, pattern: Option<&Pattern>) -> Scene {
        let notes: Vec<Note> = pattern.iter().flat_map(|p| &p.notes).filter(|n| n.excerpt == k).cloned().collect();
        let says = match pattern {
            Some(p) if k == 0 => p.fix.clone(),
            _ => self.words.changed_in(excerpt.file.rsplit('/').next().unwrap_or(&excerpt.file)),
        };
        let (lines, needs) = self.lines(vec![says], 0.6);
        let reading: f64 = notes.iter().map(|n| reading_seconds(&n.text)).sum();
        let what = What::Code { file: excerpt.file.clone(), rows: excerpt.lines.clone(), notes };
        Self::scene(self.words.code(pattern.is_some()), None, needs.max(reading + 1.4).max(3.6), lines, what)
    }

    fn answer(&self, criterion: usize, row: &Criterion, judged: &Judged<'_>) -> Option<Scene> {
        let text = |p: Option<&Proof>| p.and_then(|p| p.media.as_ref()).and_then(|m| self.from.texts.get(m)).map_or("", String::as_str);
        let (before, after) = (text(judged.before), text(judged.after));
        if after.is_empty() {
            return None;
        }
        let marked = |mine: &str, other: &str| -> Vec<Marked> {
            let there: BTreeSet<&str> = other.lines().map(str::trim).collect();
            mine.lines()
                .filter(|l| !l.trim().is_empty())
                .take(14)
                .map(|l| Marked { text: l.to_owned(), differs: !other.is_empty() && !there.contains(l.trim()) })
                .collect()
        };
        let (lines, seconds) = self.lines(vec![row.text.clone()], 1.4);
        let what = What::Answer { before: marked(before, after), after: marked(after, before) };
        let chip = if row.result == "not_shown" { self.words.still_wrong() } else { self.words.after() };
        Some(Self::scene(chip, Some(criterion), seconds.max(4.0), lines, what))
    }

    fn pattern(&self, pattern: Pattern) -> Scene {
        let says = vec![self.words.called(&pattern.name), pattern.means.clone(), pattern.care.clone()];
        let (lines, seconds) = self.lines(says, 0.5);
        Self::scene(self.words.pattern(), None, seconds, lines, What::Pattern(pattern))
    }

    fn close(&self, rows: &[Criterion], judged: &[Judged<'_>]) -> Scene {
        let shown = rows.iter().filter(|r| r.result == "shown").count();
        let still = judged.iter().filter(|j| j.surface == Surface::Unit && j.verdict == Verdict::StillHolds).count();
        let mut more = Vec::new();
        if still > 0 {
            more.push(self.words.still_pass(still));
        }
        let title = self.words.shown(shown, rows.len());
        let (lines, seconds) = self.lines(vec![self.from.about.title.clone()], 1.6);
        let what = What::Close { title, more, preview: self.from.film.preview.clone() };
        let mut scene = Self::scene(self.words.close(), None, seconds.max(3.4), lines, what);
        scene.done = (0..rows.len()).collect();
        scene
    }
}

fn title_case(header: &str) -> String {
    header
        .split('-')
        .map(|part| {
            let mut letters = part.chars();
            letters.next().map(|c| c.to_uppercase().collect::<String>() + letters.as_str()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join("-")
}

/// Two answers to the same request, reduced to what differs: at most two fields of a JSON object, else the
/// start of the body. A moment in time differs on every run, so it does not count.
fn differing(old: &Call, new: &Call) -> (String, String) {
    let short = |call: &Call| -> String {
        if call.lost {
            return "×".to_owned();
        }
        let body: String = call.body.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(36).collect();
        format!("{} {body}", call.status.unwrap_or_default()).trim_end().to_owned()
    };
    let (Ok(Value::Object(was)), Ok(Value::Object(is))) = (serde_json::from_str(&old.body), serde_json::from_str(&new.body)) else {
        return if old.body == new.body && old.status == new.status && old.lost == new.lost {
            (String::new(), String::new())
        } else {
            (short(old), short(new))
        };
    };
    let moment = |v: Option<&Value>| match v {
        Some(Value::Number(n)) => n.as_f64().is_some_and(|n| n > 1e11),
        Some(Value::String(s)) => s.len() >= 19 && s.as_bytes()[4] == b'-' && s.as_bytes()[10] == b'T',
        _ => false,
    };
    let keys: BTreeSet<&String> = was.keys().chain(is.keys()).collect();
    let fields: Vec<&String> =
        keys.into_iter().filter(|k| was.get(*k) != is.get(*k) && !moment(was.get(*k)) && !moment(is.get(*k))).take(2).collect();
    let say = |side: &serde_json::Map<String, Value>| {
        fields.iter().map(|k| format!("{k}: {}", side.get(*k).map_or("–".to_owned(), short_value))).collect::<Vec<_>>().join(", ")
    };
    if fields.is_empty() {
        let id = was.iter().find(|(k, _)| k.as_str() == "id").map(|(k, v)| format!("{k}: {}", short_value(v))).unwrap_or_default();
        return (id.clone(), id);
    }
    (say(&was), say(&is))
}

fn short_value(value: &Value) -> String {
    let text = value.as_str().map_or_else(|| value.to_string(), str::to_owned);
    if text.chars().count() > 24 { text.chars().take(23).chain(['…']).collect() } else { text }
}

/// The sentences changeproof adds. Criteria, steps and the problem stay as the author wrote them.
#[derive(Clone, Copy)]
pub(crate) struct Words {
    pub(crate) language: Language,
}

impl Words {
    pub(crate) fn pick<'a>(self, en: &'a str, nl: &'a str) -> &'a str {
        match self.language {
            Language::En => en,
            Language::Nl => nl,
        }
    }

    fn before(self) -> &'static str {
        self.pick("Before", "Eerst")
    }

    fn contrast(self) -> &'static str {
        self.pick("The difference", "Het verschil")
    }

    fn after(self) -> &'static str {
        self.pick("Now", "Nu")
    }

    fn still_wrong(self) -> &'static str {
        self.pick("Still wrong", "Nog fout")
    }

    fn cause(self) -> &'static str {
        self.pick("The cause", "De oorzaak")
    }

    fn code(self, fixes: bool) -> &'static str {
        if fixes { self.pick("The fix", "De oplossing") } else { self.pick("The code", "De code") }
    }

    fn pattern(self) -> &'static str {
        self.pick("The pattern", "Het patroon")
    }

    fn close(self) -> &'static str {
        self.pick("Done", "Klaar")
    }

    fn same_question(self) -> String {
        self.pick(
            "The page asks the same thing. The server gave a different answer.",
            "De pagina vraagt hetzelfde. De server gaf een ander antwoord.",
        )
        .to_owned()
    }

    fn new_header(self, header: &str) -> String {
        match self.language {
            Language::En => format!("Before, nothing told these requests apart. Now each one carries an {header}."),
            Language::Nl => format!("Eerst had geen verzoek een kenmerk. Nu draagt elk verzoek een {header}."),
        }
    }

    fn changed_in(self, file: &str) -> String {
        match self.language {
            Language::En => format!("This changed in {file}."),
            Language::Nl => format!("Dit veranderde in {file}."),
        }
    }

    fn called(self, name: &str) -> String {
        match self.language {
            Language::En => format!("This is called: {}.", lower_first(name)),
            Language::Nl => format!("Dit heet: {}.", lower_first(name)),
        }
    }

    fn still_pass(self, count: usize) -> String {
        match (self.language, count) {
            (Language::En, 1) => "1 other test passed before and still passes.".to_owned(),
            (Language::En, n) => format!("{n} other tests passed before and still pass."),
            (Language::Nl, 1) => "1 andere test slaagde al en slaagt nog steeds.".to_owned(),
            (Language::Nl, n) => format!("{n} andere tests slaagden al en slagen nog steeds."),
        }
    }

    pub(crate) fn shown(self, shown: usize, all: usize) -> String {
        match self.language {
            Language::En => format!("{shown} of {all} shown working"),
            Language::Nl => format!("{shown} van {all} gezien"),
        }
    }

    fn faster(self, times: f64) -> Option<String> {
        (times >= 1.5).then(|| match self.language {
            Language::En => format!("▶▶ {times:.0}× faster"),
            Language::Nl => format!("▶▶ {times:.0}× sneller"),
        })
    }

    /// The failure as a sentence.
    pub(crate) fn failure(self, detail: &str) -> String {
        if detail == "expected “visible”, the page showed “hidden”" {
            return self
                .pick("It should be on the screen, but it is not", "Het hoort op het scherm te staan, maar staat er niet")
                .to_owned();
        }
        if let Some(wanted) = detail.strip_prefix("expected ").and_then(|d| d.strip_suffix(", the page showed “”")) {
            return match self.language {
                Language::En => format!("{wanted} should be here, but it is empty"),
                Language::Nl => format!("Hier hoort {wanted} te staan, maar het is leeg"),
            };
        }
        let detail = quoted(detail);
        let text = match self.language {
            Language::En => detail,
            Language::Nl => detail
                .replace("expected ", "verwacht ")
                .replace("the page never showed ", "de pagina toonde nooit ")
                .replace("the page showed ", "de pagina toonde "),
        };
        let mut letters = text.chars();
        letters.next().map_or_else(
            || self.pick("It did not do this", "Dit deed het niet").to_owned(),
            |c| c.to_uppercase().collect::<String>() + letters.as_str(),
        )
    }
}

/// The detail with every long quote cut off, so that the sentence can be read in one go.
fn quoted(detail: &str) -> String {
    let mut parts = detail.split('“');
    let mut text = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let (quote, rest) = part.split_once('”').unwrap_or((part, ""));
        let short: String = quote.chars().take(QUOTED).collect();
        text.push('“');
        if short.len() < quote.len() {
            text.push_str(short.rsplit_once(' ').map_or(short.as_str(), |(whole, _)| whole).trim_end());
            text.push('…');
        } else {
            text.push_str(quote);
        }
        text.push('”');
        text.push_str(rest);
    }
    text
}

fn lower_first(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map(|c| c.to_lowercase().collect::<String>() + letters.as_str()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::evidence::Proof;
    use crate::replay::Span;

    const CRITERION: &str = "One order per click";

    fn replay(outcome: Outcome, calls: Vec<Call>) -> Replay {
        let span = |text: &str, start, end, outcome| Span { text: text.into(), start, end, outcome };
        Replay {
            calls,
            steps: vec![span("Press Order twice", 0.0, 1.0, Outcome::Passed), span("There is one order", 1.0, 3.0, outcome)],
            length: 3.6,
            ..Replay::default()
        }
    }

    fn post(id: u32, key: Option<&str>) -> Call {
        Call {
            t: 0.5,
            end: Some(0.9),
            label: "POST /orders".into(),
            headers: key.map(|k| ("idempotency-key".to_owned(), k.to_owned())).into_iter().collect(),
            status: Some(201),
            body: format!(r#"{{"id":{id},"at":1798675742371}}"#),
            lost: false,
        }
    }

    fn proof(side: Side, outcome: Outcome) -> Proof {
        let dir = if side == Side::Before { "before" } else { "after" };
        Proof {
            id: "one-order".into(),
            surface: Surface::Web,
            criterion: CRITERION.into(),
            side,
            outcome,
            steps: Vec::new(),
            media: Some(format!("{dir}/web/one.webm")),
            detail: (outcome == Outcome::Failed).then(|| "expected “1”, the page showed “2”".to_owned()),
            observed: None,
        }
    }

    fn told(film: &Film, spoken: &BTreeMap<String, f64>, replays: &BTreeMap<String, Replay>) -> Option<Story> {
        told_with(film, spoken, replays, false)
    }

    fn told_with(film: &Film, spoken: &BTreeMap<String, f64>, replays: &BTreeMap<String, Replay>, differ: bool) -> Option<Story> {
        let none = BTreeMap::new();
        let evidence =
            Evidence::new("a".into(), "b".into(), vec![proof(Side::Before, Outcome::Failed), proof(Side::After, Outcome::Passed)]);
        let about = About { title: "One order".into(), why: "A double click pays twice.".into(), ticket: String::new() };
        let code = [Excerpt { file: "src/orders.js".into(), lines: vec!["+const same = answers.has(key);".into()] }];
        let texts = BTreeMap::new();
        let description = format!("A double click pays twice.\n\n## Done when\n\n- {CRITERION}\n");
        let screens = BTreeMap::from([(
            "after/web/one.replay.json".to_owned(),
            Screens { before: "before/web/one.png".into(), after: "after/web/one.png".into(), part: (10, 20, 480, 351) },
        )]);
        tell(
            &evidence,
            &Sources {
                description: &description,
                about: &about,
                code: &code,
                learn: &[],
                texts: &texts,
                replays,
                screens: if differ { &screens } else { &none },
                film,
                spoken,
            },
        )
    }

    fn both() -> BTreeMap<String, Replay> {
        BTreeMap::from([
            ("before/web/one.replay.json".to_owned(), replay(Outcome::Failed, vec![post(1, None), post(2, None)])),
            ("after/web/one.replay.json".to_owned(), replay(Outcome::Passed, vec![post(1, Some("k")), post(1, Some("k"))])),
        ])
    }

    #[test]
    fn a_change_is_told_as_problem_cause_code_proof_and_result() {
        let story = told(&Film::default(), &BTreeMap::new(), &both()).unwrap();
        let chips: Vec<&str> = story.scenes.iter().map(|s| s.chip.as_str()).collect();
        assert_eq!(chips, ["Before", "The cause", "The code", "Now", "Done"]);
        assert_eq!(story.scenes[0].lines.last().unwrap().text, "Expected “1”, the page showed “2”");
        let What::Cause { rows } = &story.scenes[1].what else { panic!("no cause") };
        assert_eq!(rows[1].header.as_deref(), Some("Idempotency-Key"));
        assert_eq!((rows[1].before.as_str(), rows[1].after.as_str()), ("id: 2", "id: 1"));
        assert_eq!(story.starts(), [(CRITERION.to_owned(), story.scenes[3].start)]);
    }

    #[test]
    fn old_and_new_stand_next_to_each_other_right_after_the_problem() {
        let story = told_with(&Film::default(), &BTreeMap::new(), &both(), true).unwrap();
        let chips: Vec<&str> = story.scenes.iter().map(|s| s.chip.as_str()).collect();
        assert_eq!(chips, ["Before", "The difference", "The cause", "The code", "Now", "Done"]);
        let What::Contrast(contrast) = &story.scenes[1].what else { panic!("no contrast") };
        assert_eq!((contrast.was.as_str(), contrast.now.as_str()), ("Expected “1”, the page showed “2”", "There is one order"));
        assert_eq!(story.starts(), [(CRITERION.to_owned(), story.scenes[4].start)]);
        assert_eq!(story.telling(), Some(story.scenes[1].start + story.scenes[1].seconds - 0.2));
    }

    #[test]
    fn a_pattern_outside_the_shown_lines_still_gets_its_lesson() {
        let none = BTreeMap::new();
        let evidence =
            Evidence::new("a".into(), "b".into(), vec![proof(Side::Before, Outcome::Failed), proof(Side::After, Outcome::Passed)]);
        let learn = [Found { id: "off-by-one".into(), file: "src/total.js".into(), line: "-prices.slice(0, -1)".into() }];
        let from = Sources {
            description: "",
            about: &About::default(),
            code: &[],
            learn: &learn,
            texts: &BTreeMap::new(),
            replays: &both(),
            screens: &none,
            film: &Film::default(),
            spoken: &BTreeMap::new(),
        };
        let story = tell(&evidence, &from).unwrap();
        assert!(story.scenes.iter().any(|s| matches!(&s.what, What::Pattern(p) if p.name == "Off-by-one error")));
        assert_eq!(story.lessons.len(), 1);
    }

    #[test]
    fn a_failure_reads_without_knowing_the_test() {
        let en = Words { language: Language::En };
        assert_eq!(en.failure("expected “Hello”, the page showed “”"), "“Hello” should be here, but it is empty");
        assert_eq!(en.failure("expected “visible”, the page showed “hidden”"), "It should be on the screen, but it is not");
    }

    #[test]
    fn scenes_follow_each_other_and_every_verdict_falls_inside_its_scene() {
        let story = told(&Film::default(), &BTreeMap::new(), &both()).unwrap();
        let mut clock = 0.0;
        for scene in &story.scenes {
            assert!((scene.start - clock).abs() < 0.01, "{} starts at {}", scene.chip, scene.start);
            clock = scene.start + scene.seconds;
            if let What::Take(take) = &scene.what {
                assert!(take.verdict + 1.0 <= scene.seconds, "{} is cut off", scene.chip);
                assert!(take.pieces.windows(2).all(|p| p[0].at + p[0].play <= p[1].at + 0.01));
            }
        }
        assert!((story.seconds - clock).abs() < 0.01);
    }

    #[test]
    fn a_long_quote_is_cut_in_the_film_and_kept_for_the_mark() {
        let long = format!("expected “ready”, the page showed “{}”", "word ".repeat(20).trim_end());
        let said = Words { language: Language::En }.failure(&long);
        assert!(said.starts_with("Expected “ready”, the page showed “word word") && said.ends_with("…”"), "{said}");
        assert!(said.chars().count() < 90, "{said}");
    }

    #[test]
    fn a_page_that_loads_is_skipped_and_gets_a_moment_to_show_what_a_step_did() {
        let mut slow = both();
        let after = slow.get_mut("after/web/one.replay.json").unwrap();
        after.steps[0].end = 1.0;
        let story = told(&Film::default(), &BTreeMap::new(), &slow).unwrap();
        let What::Take(take) = &story.scenes[3].what else { panic!("no take") };
        assert_eq!((take.pieces[0].from, take.pieces[0].to), (0.5, 1.3));
        assert_eq!((take.pieces[1].from, take.pieces[1].to), (1.3, 3.6));
    }

    #[test]
    fn a_spoken_sentence_gets_the_time_it_takes() {
        let silent = told(&Film::default(), &BTreeMap::new(), &both()).unwrap();
        let spoken = BTreeMap::from([("A double click pays twice.".to_owned(), 9.0)]);
        let voiced = told(&Film::default(), &spoken, &both()).unwrap();
        assert!(voiced.scenes[0].lines[1].at >= 9.0);
        assert_eq!(voiced.sentences(), silent.sentences());
    }

    #[test]
    fn the_same_run_tells_the_same_story_in_the_chosen_language() {
        let film = Film { language: Language::Nl, ..Film::default() };
        let story = told(&film, &BTreeMap::new(), &both()).unwrap();
        assert_eq!(story, told(&film, &BTreeMap::new(), &both()).unwrap());
        assert_eq!(story.scenes[0].lines.last().unwrap().text, "Verwacht “1”, de pagina toonde “2”");
    }

    #[test]
    fn without_a_replay_there_is_no_story() {
        assert!(told(&Film::default(), &BTreeMap::new(), &BTreeMap::new()).is_none());
    }
}
