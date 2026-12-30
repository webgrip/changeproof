use std::fmt::Write as _;

use crate::criteria;
use crate::evidence::{Evidence, Outcome, Surface};
use crate::verdict::{Judged, Verdict, judge};

/// The marker that lets a publisher find and update its own comment.
pub const MARKER: &str = "<!-- changeproof -->";

/// The merge request comment: every proof's verdict, criteria without proof, and what failed.
#[must_use]
pub fn render(evidence: &Evidence, description: &str) -> Report {
    let judged = judge(evidence);
    let criteria = criteria::from_description(description);
    let proven: Vec<&str> = judged.iter().filter(|j| j.after.is_some()).map(|j| j.criterion).collect();
    let missing = criteria::without_proof(&criteria, &proven);
    let mut md = String::new();
    let _ = writeln!(md, "{MARKER}\n## Proof\n");
    let _ = writeln!(md, "`{}` → `{}`\n", short(&evidence.base), short(&evidence.head));
    let unchanged_test = |j: &&Judged| j.surface == Surface::Unit && j.verdict == Verdict::StillHolds;
    let skipped_test = |j: &&Judged| {
        j.surface == Surface::Unit
            && j.verdict == Verdict::NotRun
            && j.after.is_some_and(|a| a.outcome == Outcome::Skipped)
            && j.before.is_none_or(|b| b.outcome == Outcome::Skipped)
    };
    let unchanged = judged.iter().filter(unchanged_test).count();
    let skipped = judged.iter().filter(skipped_test).count();
    let mut rows: Vec<&Judged> = judged.iter().filter(|j| !unchanged_test(j) && !skipped_test(j)).collect();
    let place = |j: &Judged| criteria.iter().position(|c| criteria::same(c, j.criterion)).unwrap_or(usize::MAX);
    let rank = |s: Surface| match s {
        Surface::Unit => 1,
        Surface::Visual => 2,
        _ => 0,
    };
    rows.sort_by_key(|j| (place(j), rank(j.surface)));
    if judged.is_empty() {
        md.push_str("No proofs ran.\n");
    } else if !rows.is_empty() {
        md.push_str("| Criterion | Surface | Result |\n| --- | --- | --- |\n");
        for j in &rows {
            let _ = writeln!(md, "| {} | {} | {} |", cell(j.criterion), surface(j.surface), cell(&outcome(j)));
        }
    }
    if unchanged > 0 {
        let (noun, verb) = if unchanged == 1 { ("test", "passes") } else { ("tests", "pass") };
        let _ = writeln!(md, "\n{unchanged} other {noun} passed before and still {verb}.");
    }
    if skipped > 0 {
        let (noun, verb) = if skipped == 1 { ("test was", "proves") } else { ("tests were", "prove") };
        let _ = writeln!(md, "\n{skipped} {noun} skipped on both sides and {verb} nothing here.");
    }
    if !missing.is_empty() {
        md.push_str("\n### Without proof\n\n");
        for c in &missing {
            let _ = writeln!(md, "- {c}");
        }
    }
    let broken: Vec<&Judged> = judged.iter().filter(|j| j.verdict == Verdict::Broken).collect();
    if !broken.is_empty() {
        md.push_str("\n### Broken\n\n");
        for j in &broken {
            let detail = j.after.and_then(|a| a.detail.as_deref()).unwrap_or("no detail recorded");
            let _ = writeln!(md, "- **{}**: {}", cell(j.criterion), cell(detail));
        }
    }
    Report { markdown: md, broken: broken.len(), without_proof: missing.len() }
}

/// A rendered comment and the counts a CI job decides on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub markdown: String,
    pub broken: usize,
    pub without_proof: usize,
}

fn short(sha: &str) -> &str {
    sha.get(..12).unwrap_or(sha)
}

fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace('\n', " ")
}

fn surface(s: Surface) -> &'static str {
    match s {
        Surface::Web => "screen",
        Surface::Behaviour => "behaviour",
        Surface::Cli => "command line",
        Surface::Api => "HTTP API",
        Surface::Unit => "test",
        Surface::Visual => "screen picture",
        Surface::Unseen => "not visible",
        Surface::Architecture => "architecture",
    }
}

/// The result of one proof in words, with what it saw where that helps: what the old code showed, how much
/// of the screen changed.
fn outcome(j: &Judged) -> String {
    let before = j.before.and_then(|b| b.detail.as_deref());
    let after = j.after.and_then(|a| a.detail.as_deref());
    match (j.surface, j.verdict) {
        (Surface::Visual, Verdict::Shown) => format!("✅ changed: {}", after.unwrap_or("the screen changed")),
        (Surface::Visual, Verdict::StillHolds) => "➖ the screen looks the same".to_owned(),
        (_, Verdict::Shown) if before.is_some() => {
            format!("✅ shown: failed before ({}), passes now", before.unwrap_or_default())
        }
        (_, verdict) => result(verdict).to_owned(),
    }
}

fn result(v: Verdict) -> &'static str {
    match v {
        Verdict::Shown => "✅ shown: failed before, passes now",
        Verdict::ShownByNewProof => "✅ shown: new proof, passes",
        Verdict::StillHolds => "➖ still holds: passed before and now",
        Verdict::Broken => "❌ broken: fails now",
        Verdict::NotRun => "⚪ not run",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVIDENCE: &str = r#"{
      "version": 1, "base": "aaaaaaaaaaaaaaaa", "head": "bbbbbbbbbbbbbbbb",
      "proofs": [
        {"id": "filter", "surface": "web", "criterion": "Status is any of open, paid shows both", "side": "before", "outcome": "failed"},
        {"id": "filter", "surface": "web", "criterion": "Status is any of open, paid shows both", "side": "after", "outcome": "passed"},
        {"id": "links", "surface": "unit", "criterion": "Existing links keep working", "side": "before", "outcome": "passed"},
        {"id": "links", "surface": "unit", "criterion": "Existing links keep working", "side": "after", "outcome": "failed", "detail": "expected 200 | got 404"}
      ]
    }"#;

    const DESCRIPTION: &str =
        "## Acceptance criteria\n- Status is any of open, paid shows both\n- Existing links keep working\n- A saved filter loads\n";

    #[test]
    fn the_report_matches_its_golden_file() {
        let report = render(&Evidence::parse(EVIDENCE).unwrap(), DESCRIPTION);
        assert_eq!(report.markdown, include_str!("../tests/golden/report.md"));
        assert_eq!((report.broken, report.without_proof), (1, 1));
    }

    #[test]
    fn unit_tests_that_kept_passing_are_counted_not_listed() {
        let json = r#"{"version":1,"base":"a","head":"b","proofs":[
          {"id":"t1","surface":"unit","criterion":"One","side":"before","outcome":"passed"},
          {"id":"t1","surface":"unit","criterion":"One","side":"after","outcome":"passed"},
          {"id":"t2","surface":"unit","criterion":"Two","side":"before","outcome":"passed"},
          {"id":"t2","surface":"unit","criterion":"Two","side":"after","outcome":"passed"},
          {"id":"t3","surface":"unit","criterion":"Three","side":"before","outcome":"failed"},
          {"id":"t3","surface":"unit","criterion":"Three","side":"after","outcome":"passed"}]}"#;
        let report = render(&Evidence::parse(json).unwrap(), "");
        assert!(report.markdown.contains("| Three | test | ✅ shown"));
        assert!(!report.markdown.contains("| One |"));
        assert!(report.markdown.contains("2 other tests passed before and still pass."));
    }

    #[test]
    fn tests_skipped_on_both_sides_are_counted_not_listed() {
        let json = r#"{"version":1,"base":"a","head":"b","proofs":[
          {"id":"q","surface":"unit","criterion":"Qualification","side":"before","outcome":"skipped"},
          {"id":"q","surface":"unit","criterion":"Qualification","side":"after","outcome":"skipped"},
          {"id":"n","surface":"unit","criterion":"Skipped now","side":"before","outcome":"passed"},
          {"id":"n","surface":"unit","criterion":"Skipped now","side":"after","outcome":"skipped"}]}"#;
        let report = render(&Evidence::parse(json).unwrap(), "");
        assert!(!report.markdown.contains("| Qualification |"));
        assert!(report.markdown.contains("1 test was skipped on both sides and proves nothing here."));
        assert!(report.markdown.contains("| Skipped now | test | ⚪ not run |"));
    }

    #[test]
    fn no_proofs_says_so() {
        let evidence = Evidence::parse(r#"{"version":1,"base":"a","head":"b","proofs":[]}"#).unwrap();
        let report = render(&evidence, "");
        assert!(report.markdown.contains("No proofs ran."));
        assert!(report.markdown.starts_with(MARKER));
    }
}
