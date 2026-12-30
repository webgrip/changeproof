use std::fmt::Write as _;

use serde_json::Value;

use crate::evidence::{Outcome, Step};

/// What one Hurl file did on one side: its requests and answers, in the words a reviewer reads.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub outcome: Outcome,
    pub steps: Vec<Step>,
    pub detail: Option<String>,
    /// Every request and its answer, as the film shows them.
    pub exchange: String,
}

/// Reads the run of `file` from Hurl's `--report-json`. `body` reads a stored response body by the path the
/// report gives. Headers that change on every run, such as `Date`, are left out of the exchange.
pub fn run(report: &str, file: &str, body: &dyn Fn(&str) -> Option<String>) -> Result<Run, String> {
    let all: Value = serde_json::from_str(report).map_err(|e| format!("the Hurl report is not valid: {e}"))?;
    let found = all
        .as_array()
        .and_then(|runs| runs.iter().find(|r| r["filename"].as_str().is_some_and(|f| f.ends_with(file))))
        .ok_or_else(|| format!("the Hurl report has no run of {file}"))?;
    let mut steps = Vec::new();
    let mut exchange = String::new();
    let mut failures = Vec::new();
    let mut clock = 0.0;
    for entry in found["entries"].as_array().map(Vec::as_slice).unwrap_or_default() {
        let failed: Vec<String> =
            entry["asserts"].as_array().into_iter().flatten().filter(|a| a["success"] == false).map(|a| assertion(&a["message"])).collect();
        let Some(call) = entry["calls"].as_array().and_then(|c| c.last()) else { continue };
        let method = call["request"]["method"].as_str().unwrap_or("GET");
        let url = call["request"]["url"].as_str().unwrap_or_default();
        let target = path_of(url);
        let status = call["response"]["status"].as_u64().unwrap_or(0);
        let seconds = entry["time"].as_f64().unwrap_or(0.0) / 1000.0;
        steps.push(Step {
            text: format!("{method} {target} → {status}"),
            start: clock,
            end: clock + seconds,
            outcome: if failed.is_empty() { Outcome::Passed } else { Outcome::Failed },
            still: None,
        });
        clock += seconds;
        if !exchange.is_empty() {
            exchange.push('\n');
        }
        let _ = writeln!(exchange, "{method} {target}\n{status}");
        if let Some(text) = call["response"]["body"].as_str().and_then(body) {
            exchange.push_str(&pretty(&text));
            exchange.push('\n');
        }
        failures.extend(failed);
    }
    let outcome = if found["success"] == true { Outcome::Passed } else { Outcome::Failed };
    let detail =
        (outcome == Outcome::Failed).then(|| if failures.is_empty() { "a request failed".to_owned() } else { failures.join("; ") });
    Ok(Run { outcome, steps, detail, exchange })
}

fn path_of(url: &str) -> &str {
    url.split_once("://").and_then(|(_, rest)| rest.find('/').map(|i| &rest[i..])).unwrap_or(url)
}

/// A JSON body indented, anything else as it came, cut to what fits a card.
fn pretty(text: &str) -> String {
    let shown =
        serde_json::from_str::<Value>(text).ok().and_then(|v| serde_json::to_string_pretty(&v).ok()).unwrap_or_else(|| text.to_owned());
    let lines: Vec<&str> = shown.lines().take(14).collect();
    lines.join("\n")
}

/// Hurl's assert failure as one line: the assert, then what came back.
fn assertion(message: &Value) -> String {
    let text = message.as_str().unwrap_or("assert failed");
    let mut what = None;
    let mut actual = None;
    for line in text.lines() {
        let line = line.trim_start_matches(|c: char| c.is_ascii_digit() || c == ' ' || c == '|').trim();
        if let Some(rest) = line.strip_prefix("actual:") {
            actual = Some(rest.trim().to_owned());
        } else if !line.is_empty()
            && !line.starts_with("-->")
            && !line.starts_with("expected:")
            && !line.starts_with("Assert")
            && !line.starts_with("...")
        {
            what = Some(line.to_owned());
        }
    }
    match (what, actual) {
        (Some(w), Some(a)) => format!("{w}, but got {a}"),
        (Some(w), None) => w,
        _ => text.lines().next().unwrap_or("assert failed").to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FAILED: &str = r#"[{"filename":"proof/api/total.hurl","success":false,"entries":[{"time":6,
      "asserts":[{"line":2,"success":true},{"line":4,"success":false,"message":"Assert failure\n  --> proof/api/total.hurl:4:0\n   |\n   | GET {{host}}/api/total?prices=10,20,12.5\n   | ...\n 4 | jsonpath \"$.total\" == 42.5\n   |   actual:   integer <30>\n   |   expected: float <42.5>\n   |"}],
      "calls":[{"request":{"method":"GET","url":"http://localhost:3000/api/total?prices=10,20,12.5"},
                "response":{"status":200,"body":"store/x_response.json","headers":[{"name":"Date","value":"now"}]}}]}]}]"#;

    #[test]
    fn a_failed_assert_says_what_was_asked_and_what_came_back() {
        let run =
            run(FAILED, "proof/api/total.hurl", &|path| (path == "store/x_response.json").then(|| r#"{"total":30}"#.to_owned())).unwrap();
        assert_eq!(run.outcome, Outcome::Failed);
        assert_eq!(run.detail.as_deref(), Some(r#"jsonpath "$.total" == 42.5, but got integer <30>"#));
        assert_eq!(run.steps[0].text, "GET /api/total?prices=10,20,12.5 → 200");
        assert_eq!(run.steps[0].outcome, Outcome::Failed);
        assert_eq!(run.exchange, "GET /api/total?prices=10,20,12.5\n200\n{\n  \"total\": 30\n}\n");
    }

    #[test]
    fn a_passing_run_has_no_detail_and_a_missing_file_is_an_error() {
        let passed = FAILED
            .replace(r#""success":false,"entries""#, r#""success":true,"entries""#)
            .replace(r#""line":4,"success":false"#, r#""line":4,"success":true"#);
        let run = run(&passed, "total.hurl", &|_| None).unwrap();
        assert_eq!((run.outcome, run.detail), (Outcome::Passed, None));
        assert!(super::run(&passed, "other.hurl", &|_| None).is_err());
    }
}
