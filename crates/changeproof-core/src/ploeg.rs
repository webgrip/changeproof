use serde_json::{Value, json};

use crate::criteria;
use crate::evidence::{Evidence, Surface};
use crate::verdict::{Judged, Verdict, judge};

/// The report Ploeg reads at `change-proof/report.json` (its contract `change-proof.v1`): one result per
/// row of the merge request's "Done when" table. `film` is the package's video, when there is one.
#[must_use]
pub fn report(evidence: &Evidence, description: &str, film: Option<&str>) -> Value {
    let judged = judge(evidence);
    let mut rows = criteria::from_description(description);
    if rows.is_empty() {
        for j in judged.iter().filter(|j| says_something(j)) {
            if !rows.iter().any(|r| criteria::same(r, j.criterion)) {
                rows.push(j.criterion.to_owned());
            }
        }
    }
    let results: Vec<Value> = rows.iter().map(|row| result(row, &judged)).collect();
    let mut out = json!({ "version": 1, "criteria": results });
    if let Some(film) = film {
        out["film"] = json!(film);
    }
    out
}

fn result(row: &str, judged: &[Judged<'_>]) -> Value {
    let proofs: Vec<&Judged> = judged.iter().filter(|j| criteria::same(j.criterion, row)).collect();
    if let Some(broken) = proofs.iter().find(|j| j.verdict == Verdict::Broken) {
        let detail = broken.after.and_then(|a| a.detail.as_deref()).unwrap_or("it fails on the merge request's commit");
        return json!({ "doneWhen": row, "result": "not_shown", "note": clip(&format!("{}: {detail}", label(broken))) });
    }
    let names = |verdict: Verdict, screen: bool| {
        proofs.iter().filter(|j| j.verdict == verdict && (j.surface == Surface::Visual) == screen).map(|j| label(j)).collect::<Vec<_>>()
    };
    let (fixed, new, screens) = (names(Verdict::Shown, false), names(Verdict::ShownByNewProof, false), names(Verdict::Shown, true));
    if !fixed.is_empty() || !new.is_empty() || !screens.is_empty() {
        let mut parts = Vec::new();
        if !fixed.is_empty() {
            parts.push(format!("failed before, passes now: {}", fixed.join(", ")));
        }
        if !new.is_empty() {
            parts.push(format!("new, passes now: {}", new.join(", ")));
        }
        if !screens.is_empty() {
            parts.push(format!("changed: {}", screens.join(", ")));
        }
        return json!({ "doneWhen": row, "result": "shown", "note": clip(&parts.join("; ")) });
    }
    if let Some(holds) = proofs.iter().find(|j| j.verdict == Verdict::StillHolds) {
        return json!({ "doneWhen": row, "result": "shown", "note": clip(&format!("passes now, and passed before: {}", label(holds))) });
    }
    json!({ "doneWhen": row, "result": "not_tried", "note": "No proof names this criterion." })
}

/// Without criteria in the description, the proofs name the rows: only those that show the change,
/// are broken by it, or record a surface such as the terminal. A test that passed before and still passes
/// says nothing about this change, and a project has hundreds.
fn says_something(j: &Judged<'_>) -> bool {
    match j.surface {
        Surface::Unit => matches!(j.verdict, Verdict::Shown | Verdict::ShownByNewProof | Verdict::Broken),
        _ => j.verdict != Verdict::NotRun,
    }
}

/// How a person names a proof: the terminal recording by its tape, a test by its name.
fn label(j: &Judged<'_>) -> String {
    let id = j.id.split_once(':').map_or(j.id, |(_, rest)| rest);
    let file = id.split(" › ").next().unwrap_or(id);
    let name = file.rsplit('/').next().unwrap_or(file);
    match j.surface {
        Surface::Cli => format!("terminal {name}"),
        Surface::Unit => format!("test {}", id.rsplit("::").next().unwrap_or(id)),
        Surface::Web => format!("browser {name}"),
        Surface::Behaviour => format!("scenario {name}"),
        Surface::Api => format!("API {name}"),
        Surface::Visual => match j.after.and_then(|a| a.detail.as_deref()) {
            Some(detail) => format!("screen of {name} ({detail})"),
            None => format!("screen of {name}"),
        },
        _ => id.to_owned(),
    }
}

fn clip(text: &str) -> String {
    text.chars().take(600).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVIDENCE: &str = r#"{"version":1,"base":"a","head":"b","proofs":[
      {"id":"unit:t::shown","surface":"unit","criterion":"A [linked](https://x.example) row works","side":"before","outcome":"failed"},
      {"id":"unit:t::shown","surface":"unit","criterion":"A [linked](https://x.example) row works","side":"after","outcome":"passed"},
      {"id":"unit:t::broken","surface":"unit","criterion":"It never breaks","side":"after","outcome":"failed","detail":"expected 1"}]}"#;

    #[test]
    fn every_row_gets_a_result_ploeg_can_read() {
        let description =
            "| Done when | Proof |\n| --- | --- |\n| A linked row works | x |\n| It never breaks | y |\n| Docs explain it | z |\n";
        let report = report(&Evidence::parse(EVIDENCE).unwrap(), description, Some("proof.mp4"));
        assert_eq!(report["version"], 1);
        assert_eq!(report["film"], "proof.mp4");
        let results: Vec<(&str, &str)> = report["criteria"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| (c["doneWhen"].as_str().unwrap(), c["result"].as_str().unwrap()))
            .collect();
        assert_eq!(results, [("A linked row works", "shown"), ("It never breaks", "not_shown"), ("Docs explain it", "not_tried")]);
        assert_eq!(report["criteria"][1]["note"], "test broken: expected 1");
        assert_eq!(report["criteria"][0]["note"], "failed before, passes now: test shown");
    }

    #[test]
    fn a_new_test_is_not_said_to_have_failed_before() {
        let json = r#"{"version":1,"base":"a","head":"b","proofs":[
          {"id":"unit:p::TestNew","surface":"unit","criterion":"New behaviour","side":"after","outcome":"passed"}]}"#;
        let report = report(&Evidence::parse(json).unwrap(), "", None);
        assert_eq!(report["criteria"][0]["note"], "new, passes now: test TestNew");
    }

    #[test]
    fn without_a_description_the_proofs_that_say_something_name_the_rows() {
        let with_unchanged = EVIDENCE.replace(
            "]}",
            r#",{"id":"unit:t::old","surface":"unit","criterion":"An old test","side":"before","outcome":"passed"},
               {"id":"unit:t::old","surface":"unit","criterion":"An old test","side":"after","outcome":"passed"}]}"#,
        );
        let report = report(&Evidence::parse(&with_unchanged).unwrap(), "", None);
        let rows: Vec<&str> = report["criteria"].as_array().unwrap().iter().map(|c| c["doneWhen"].as_str().unwrap()).collect();
        assert_eq!(rows, ["It never breaks", "A [linked](https://x.example) row works"]);
        assert!(report.get("film").is_none());
    }
}
