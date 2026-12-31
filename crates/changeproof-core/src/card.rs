use std::fmt::Write as _;

use crate::config::Language;
use crate::criteria;
use crate::evidence::{Evidence, Outcome, Proof, Surface};
use crate::film::About;
use crate::report::MARKER;
use crate::story::{Words, criteria_of};
use crate::verdict::{Judged, Verdict, judge};

/// The card a reviewer sees first on a merge request: how many criteria were shown working, the problem, and
/// per criterion what the old and the new code did. `None` when the description names no criteria.
#[must_use]
pub fn render(evidence: &Evidence, about: &About, description: &str, language: Language) -> Option<String> {
    let words = Words { language };
    let rows = criteria_of(evidence, description);
    if rows.is_empty() {
        return None;
    }
    let judged = judge(evidence);
    let shown = rows.iter().filter(|r| r.result == "shown").count();
    let mut card = format!("{MARKER}\n## {}\n", words.shown(shown, rows.len()));
    let why = if about.why.is_empty() { &about.title } else { &about.why };
    let _ = writeln!(card, "\n{why}\n");
    let _ = writeln!(
        card,
        "| {} | {} | {} |\n| --- | --- | --- |",
        words.pick("Done when", "Klaar als"),
        words.pick("Before", "Eerst"),
        words.pick("Now", "Nu")
    );
    for row in &rows {
        let (before, now) = telling(&judged, &row.text)
            .map_or_else(|| (String::new(), words.pick("⚪ no proof", "⚪ geen bewijs").to_owned()), |j| (old(words, j), new(words, j)));
        let _ = writeln!(card, "| {} | {} | {} |", cell(&row.text), cell(&before), cell(&now));
    }
    Some(card)
}

/// The proof that says most about a criterion: a broken one first, then one that failed before, and a picture
/// of the screen only when nothing else ran.
fn telling<'a>(judged: &'a [Judged<'a>], criterion: &str) -> Option<&'a Judged<'a>> {
    judged
        .iter()
        .filter(|j| criteria::same(j.criterion, criterion) && j.verdict != Verdict::NotRun)
        .min_by_key(|j| (j.verdict != Verdict::Broken, j.surface == Surface::Visual, j.verdict == Verdict::StillHolds))
}

fn old(words: Words, judged: &Judged<'_>) -> String {
    match judged.before {
        Some(b) if b.outcome == Outcome::Failed => format!("❌ {}", failure(words, b)),
        Some(b) if b.outcome == Outcome::Passed && judged.surface != Surface::Visual => words.pick("✅ worked", "✅ werkte").to_owned(),
        None => words.pick("⚪ this test did not run here", "⚪ deze test draaide hier niet").to_owned(),
        _ => String::new(),
    }
}

fn new(words: Words, judged: &Judged<'_>) -> String {
    let after = judged.after;
    if judged.verdict == Verdict::Broken {
        return format!("❌ {}", after.map_or_else(String::new, |a| failure(words, a)));
    }
    if judged.verdict == Verdict::StillHolds {
        return words.pick("✅ still works", "✅ werkt nog").to_owned();
    }
    let step = judged.before.and_then(|b| b.steps.iter().find(|s| s.outcome == Outcome::Failed));
    format!("✅ {}", step.map_or_else(|| words.pick("works", "werkt"), |s| s.text.as_str()))
}

fn failure(words: Words, proof: &Proof) -> String {
    match proof.detail.as_deref() {
        Some(detail) if !detail.is_empty() => words.failure(detail),
        _ => words.pick("fails", "faalt").to_owned(),
    }
}

fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace('\n', " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVIDENCE: &str = r#"{"version":1,"base":"a","head":"b","proofs":[
      {"id":"1","surface":"web","criterion":"A note outlives a refresh","side":"before","outcome":"failed","detail":"expected “Hi | you”, the page showed “”",
       "steps":[{"text":"The text is still there","start":0,"end":1,"outcome":"failed"}]},
      {"id":"1","surface":"web","criterion":"A note outlives a refresh","side":"after","outcome":"passed"},
      {"id":"2","surface":"web","criterion":"The form is empty again","side":"before","outcome":"passed"},
      {"id":"2","surface":"web","criterion":"The form is empty again","side":"after","outcome":"passed"},
      {"id":"3","surface":"unit","criterion":"Old links work","side":"before","outcome":"passed"},
      {"id":"3","surface":"unit","criterion":"Old links work","side":"after","outcome":"failed","detail":"got 404"},
      {"id":"4","surface":"web","criterion":"A new test","side":"after","outcome":"passed"}]}"#;

    #[test]
    fn a_card_says_per_criterion_what_the_old_and_the_new_code_did() {
        let evidence = Evidence::parse(EVIDENCE).unwrap();
        let about = About { title: "Keep a note".into(), why: "A note was lost.".into(), ticket: String::new() };
        let description = "## Done when\n\n- A note outlives a refresh\n- The form is empty again\n- Old links work\n- A new test\n- Nobody looked at this\n";
        let card = render(&evidence, &about, description, Language::En).unwrap();
        assert!(card.starts_with(MARKER), "{card}");
        for part in [
            "\n\nA note was lost.\n\n",
            "| A note outlives a refresh | ❌ “Hi \\| you” should be here, but it is empty | ✅ The text is still there |",
            "| The form is empty again | ✅ worked | ✅ still works |",
            "| Old links work | ✅ worked | ❌ Got 404 |",
            "| A new test | ⚪ this test did not run here | ✅ works |",
            "| Nobody looked at this |  | ⚪ no proof |",
        ] {
            assert!(card.contains(part), "{part}\n{card}");
        }
        assert!(render(&evidence, &about, description, Language::Nl).unwrap().contains("| Klaar als | Eerst | Nu |"));
    }
}
