use std::fmt::Write as _;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::evidence::{Evidence, Surface};
use crate::ploeg;
use crate::verdict::{Verdict, judge};

pub const WIDTH: u32 = 1280;
pub const HEIGHT: u32 = 720;
/// Height of the coloured bar above a recording.
pub const BAR: u32 = 92;
/// Seconds a recording holds its last frame, so a result printed at the very end can be read.
pub const HOLD: f64 = 2.0;

/// What the merge request is, for the title card: its title and the one paragraph that says why.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct About {
    pub title: String,
    pub why: String,
}

/// A few changed lines from the diff, for the code card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Excerpt {
    pub file: String,
    pub lines: Vec<String>,
}

/// One part of the film, in order.
#[derive(Debug, Clone, PartialEq)]
pub enum Segment {
    /// A still card: a page drawn from `html`, shown for `seconds`.
    Card { html: String, seconds: f64 },
    /// A recording under a coloured bar; the bar is a page drawn from `bar_html`.
    Clip { media: String, bar_html: String, passed: bool },
}

/// The whole film: its segments, and where in it each criterion is first shown.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub segments: Vec<Segment>,
    pub criterion_starts: Vec<(String, usize)>,
}

/// Plans the film: what the change is, each criterion's verdict, every shown recording before then after
/// with a red or green bar, the code that changed, and the summary. The criteria rows are the ones the
/// report gives Ploeg, so the film and the report never disagree.
#[must_use]
pub fn plan(evidence: &Evidence, description: &str, about: &About, code: &[Excerpt]) -> Plan {
    let rows = rows(&ploeg::report(evidence, description, None));
    let mut segments = vec![card(
        &title_html(about, &rows),
        &format!("{} {} {}", about.title, about.why, rows.iter().map(|r| r.text.as_str()).collect::<Vec<_>>().join(" ")),
    )];
    let mut criterion_starts = Vec::new();
    for j in judge(evidence) {
        if j.surface != Surface::Cli || !matches!(j.verdict, Verdict::Shown | Verdict::ShownByNewProof) {
            continue;
        }
        let Some(after) = j.after.and_then(|p| p.media.clone()) else { continue };
        criterion_starts.push((j.criterion.to_owned(), segments.len()));
        if let Some(before) = j.before.and_then(|p| p.media.clone()) {
            segments.push(Segment::Clip { media: before, bar_html: bar_html(false, "Before the change", j.criterion), passed: false });
        }
        segments.push(Segment::Clip { media: after, bar_html: bar_html(true, "After the change", j.criterion), passed: true });
    }
    for excerpt in code.iter().take(2) {
        segments.push(card(&code_html(excerpt), &excerpt.lines.join(" ")));
    }
    segments.push(card(&summary_html(&rows, evidence), &rows.iter().map(|r| r.text.as_str()).collect::<Vec<_>>().join(" ")));
    Plan { segments, criterion_starts }
}

/// Seconds a card stays: long enough to read its words, never shorter than 3 or longer than 9.
#[must_use]
pub fn reading_seconds(words: &str) -> f64 {
    let count = words.split_whitespace().count();
    (1.5 + f64::from(u32::try_from(count).unwrap_or(u32::MAX)) * 0.22).clamp(3.0, 9.0)
}

fn card(html: &str, words: &str) -> Segment {
    Segment::Card { html: html.to_owned(), seconds: (reading_seconds(words) * 10.0).round() / 10.0 }
}

#[derive(Debug, Clone, PartialEq)]
struct Row {
    text: String,
    result: String,
    note: String,
}

fn rows(report: &Value) -> Vec<Row> {
    report["criteria"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|c| Row {
                    text: c["doneWhen"].as_str().unwrap_or_default().to_owned(),
                    result: c["result"].as_str().unwrap_or_default().to_owned(),
                    note: c["note"].as_str().unwrap_or_default().to_owned(),
                })
                .collect()
        })
        .unwrap_or_default()
}

const STYLE: &str = r#"<style>
*{box-sizing:border-box}
body{margin:0;width:1280px;height:720px;overflow:hidden;background:#0f1115;color:#e8eaed;font-family:Inter,"DejaVu Sans",Arial,sans-serif}
.page{height:100%;display:flex;flex-direction:column;justify-content:center;padding:0 88px}
.kicker{font-size:18px;letter-spacing:.14em;text-transform:uppercase;color:#9aa0a6;margin-bottom:14px}
h1{font-size:44px;line-height:1.15;margin:0 0 16px;font-weight:700}
.why{font-size:22px;line-height:1.45;color:#c4c7cc;margin:0 0 30px;max-width:1080px}
.row{display:flex;align-items:flex-start;gap:18px;font-size:23px;line-height:1.35;margin:9px 0}
.icon{flex:0 0 40px;height:40px;border-radius:10px;display:flex;align-items:center;justify-content:center;font-size:24px;font-weight:700}
.shown .icon{background:#123d24;color:#4ade80}.not_shown .icon{background:#46171a;color:#f87171}.not_tried .icon{background:#2a2d33;color:#9aa0a6}
.note{display:block;font-size:17px;color:#9aa0a6;margin-top:3px}
.bar{height:92px;display:flex;align-items:center;gap:22px;padding:0 40px;font-size:26px;font-weight:700}
.bar.pass{background:#14532d;color:#dcfce7}.bar.fail{background:#7f1d1d;color:#fee2e2}
.tag{font-size:17px;letter-spacing:.12em;text-transform:uppercase;padding:7px 14px;border-radius:8px;background:rgba(0,0,0,.28)}
.crit{font-weight:500}
pre{font:19px/1.5 "JetBrains Mono","DejaVu Sans Mono",monospace;background:#161a20;border-radius:14px;padding:22px 26px;margin:0;white-space:pre-wrap;overflow:hidden}
.add{color:#86efac;background:#0f2a19;display:block}.del{color:#fca5a5;background:#2c1214;display:block}.ctx{color:#9aa0a6;display:block}
.file{font:18px "JetBrains Mono","DejaVu Sans Mono",monospace;color:#9aa0a6;margin-bottom:14px}
.foot{font-size:19px;color:#9aa0a6;margin-top:22px}
</style>"#;

fn page(body: &str) -> String {
    format!("<!doctype html><html><head><meta charset=\"utf-8\">{STYLE}</head><body>{body}</body></html>")
}

fn esc(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn icon(result: &str) -> &'static str {
    match result {
        "shown" => "✓",
        "not_shown" => "✗",
        _ => "○",
    }
}

fn row_html(out: &mut String, row: &Row, with_note: bool) {
    let _ = write!(out, "<div class=\"row {}\"><div class=\"icon\">{}</div><div>{}", esc(&row.result), icon(&row.result), esc(&row.text));
    if with_note && !row.note.is_empty() {
        let _ = write!(out, "<span class=\"note\">{}</span>", esc(&row.note));
    }
    out.push_str("</div></div>");
}

fn title_html(about: &About, rows: &[Row]) -> String {
    let mut body = String::from("<div class=\"page\"><div class=\"kicker\">What this merge request changes</div>");
    let _ = write!(body, "<h1>{}</h1>", esc(&about.title));
    if !about.why.is_empty() {
        let _ = write!(body, "<p class=\"why\">{}</p>", esc(&about.why));
    }
    for row in rows.iter().take(6) {
        row_html(&mut body, row, false);
    }
    if rows.len() > 6 {
        let _ = write!(body, "<div class=\"foot\">and {} more</div>", rows.len() - 6);
    }
    body.push_str("</div>");
    page(&body)
}

fn bar_html(passed: bool, tag: &str, criterion: &str) -> String {
    let (class, mark) = if passed { ("pass", "✓ passes") } else { ("fail", "✗ fails") };
    page(&format!(
        "<div class=\"bar {class}\"><span class=\"tag\">{}</span><span>{mark}</span><span class=\"crit\">{}</span></div>",
        esc(tag),
        esc(criterion)
    ))
}

fn code_html(excerpt: &Excerpt) -> String {
    let mut lines = String::new();
    for line in excerpt.lines.iter().take(16) {
        let class = match line.chars().next() {
            Some('+') => "add",
            Some('-') => "del",
            _ => "ctx",
        };
        let _ = write!(lines, "<span class=\"{class}\">{}</span>", esc(line));
    }
    page(&format!(
        "<div class=\"page\"><div class=\"kicker\">The code that changed</div><div class=\"file\">{}</div><pre>{lines}</pre></div>",
        esc(&excerpt.file)
    ))
}

fn summary_html(rows: &[Row], evidence: &Evidence) -> String {
    let judged = judge(evidence);
    let still = judged.iter().filter(|j| j.surface == Surface::Unit && j.verdict == Verdict::StillHolds).count();
    let mut body = String::from("<div class=\"page\"><div class=\"kicker\">Result</div>");
    for row in rows.iter().take(7) {
        row_html(&mut body, row, true);
    }
    if still > 0 {
        let (noun, verb) = if still == 1 { ("test", "passes") } else { ("tests", "pass") };
        let _ = write!(body, "<div class=\"foot\">{still} other {noun} passed before and still {verb}.</div>");
    }
    body.push_str("</div>");
    page(&body)
}

/// The lines a reviewer would look at first, from a unified diff of the change without its tests and
/// docs: the two files with the most changed lines, from each its biggest hunk, starting a few lines
/// before its first change and at most 16 lines long.
#[must_use]
pub fn excerpts(diff: &str) -> Vec<Excerpt> {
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
    let changed = |lines: &[String]| lines.iter().filter(|l| l.starts_with(['+', '-'])).count();
    let mut scored: Vec<(usize, String, Vec<String>)> = files
        .into_iter()
        .filter_map(|(file, hunks)| {
            let total = hunks.iter().map(|h| changed(h)).sum::<usize>();
            let best = hunks.into_iter().max_by_key(|h| changed(h))?;
            (total > 0).then_some((total, file, best))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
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

/// The first paragraph of a description that is plain prose: what a person reads as "why".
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
    let plain = crate::criteria::plain_words(&out);
    if plain.chars().count() > 260 {
        let cut: String = plain.chars().take(257).collect();
        format!("{}…", cut.trim_end())
    } else {
        plain
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVIDENCE: &str = r#"{"version":1,"base":"a","head":"b","proofs":[
      {"id":"cli:t","surface":"cli","criterion":"Totals include every price","side":"before","outcome":"failed","media":"before/cli/t.mp4"},
      {"id":"cli:t","surface":"cli","criterion":"Totals include every price","side":"after","outcome":"passed","media":"after/cli/t.mp4"},
      {"id":"unit:x","surface":"unit","criterion":"An empty list totals zero","side":"before","outcome":"passed"},
      {"id":"unit:x","surface":"unit","criterion":"An empty list totals zero","side":"after","outcome":"passed"}]}"#;

    fn evidence() -> Evidence {
        Evidence::parse(EVIDENCE).unwrap()
    }

    #[test]
    fn the_film_opens_with_the_change_then_shows_before_in_red_and_after_in_green() {
        let about = About { title: "Totals skip no price".into(), why: "The last price was left out.".into() };
        let code =
            vec![Excerpt { file: "total.py".into(), lines: vec!["-    return sum(prices[:-1])".into(), "+    return sum(prices)".into()] }];
        let plan = plan(&evidence(), "## Done when\n- Totals include every price\n- Totals print two decimals\n", &about, &code);
        let kinds: Vec<&str> = plan
            .segments
            .iter()
            .map(|s| match s {
                Segment::Card { .. } => "card",
                Segment::Clip { passed: false, .. } => "before",
                Segment::Clip { passed: true, .. } => "after",
            })
            .collect();
        assert_eq!(kinds, ["card", "before", "after", "card", "card"]);
        assert_eq!(plan.criterion_starts, [("Totals include every price".to_owned(), 1)]);
        let Segment::Card { html, .. } = &plan.segments[0] else { panic!() };
        assert!(html.contains("Totals skip no price") && html.contains("The last price was left out."));
        assert!(html.contains("row shown") && html.contains("row not_tried"));
        let Segment::Clip { bar_html, media, .. } = &plan.segments[1] else { panic!() };
        assert!(bar_html.contains("bar fail") && bar_html.contains("✗ fails"));
        assert_eq!(media, "before/cli/t.mp4");
        let Segment::Card { html, .. } = &plan.segments[3] else { panic!() };
        assert!(html.contains("<span class=\"del\">-    return sum(prices[:-1])</span>"));
        let Segment::Card { html, .. } = &plan.segments[4] else { panic!() };
        assert!(html.contains("1 other test passed before and still passes."));
    }

    #[test]
    fn text_is_escaped_and_cards_stay_long_enough_to_read() {
        let about = About { title: "Use <b> & \"quotes\"".into(), why: String::new() };
        let plan = plan(&evidence(), "", &about, &[]);
        let Segment::Card { html, seconds } = &plan.segments[0] else { panic!() };
        assert!(html.contains("Use &lt;b&gt; &amp; &quot;quotes&quot;"));
        assert!((3.0..=9.0).contains(seconds));
        assert_eq!(reading_seconds("one"), 3.0);
        assert_eq!(reading_seconds(&"word ".repeat(200)), 9.0);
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
        assert_eq!(
            found[0].lines,
            ["b", "c", "d", "-e", "+E", "+F", "+G", " h"].map(|l| if l.len() == 1 { format!(" {l}") } else { l.to_owned() })
        );
        assert_eq!(excerpts(""), Vec::<Excerpt>::new());
    }

    #[test]
    fn why_is_the_first_paragraph_of_prose() {
        let description = "<!-- attribution -->\n_Requested by **Ryan**_\n\n## What was wrong\n\nPloeg sent the writer back at the first **failing** job.\nOthers still ran.\n\nSecond paragraph.\n";
        assert_eq!(why(description), "Ploeg sent the writer back at the first failing job. Others still ran.");
        assert_eq!(why(""), "");
    }
}
