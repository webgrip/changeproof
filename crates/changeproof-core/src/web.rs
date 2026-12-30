use std::collections::BTreeMap;

use serde::Deserialize;

use crate::evidence::{Outcome, Side, Step, Surface};

/// One Playwright test as changeproof's reporter writes it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Test {
    #[serde(default)]
    pub project: String,
    pub file: String,
    pub titles: Vec<String>,
    pub status: String,
    pub start: f64,
    pub duration: f64,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub steps: Vec<TestStep>,
    #[serde(default)]
    pub attachments: Vec<Attachment>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct TestStep {
    pub title: String,
    pub start: f64,
    pub duration: f64,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Attachment {
    pub name: String,
    pub path: String,
}

/// What a test proves, ready to become a proof once its recording is in the package.
#[derive(Debug, Clone, PartialEq)]
pub struct Recorded {
    pub id: String,
    pub slug: String,
    pub surface: Surface,
    pub criterion: String,
    pub outcome: Outcome,
    pub steps: Vec<Step>,
    pub detail: Option<String>,
    pub video: Option<String>,
    pub screenshot: Option<String>,
}

pub fn parse(json: &str) -> Result<Vec<Test>, String> {
    serde_json::from_str(json).map_err(|e| format!("the Playwright report is not valid: {e}"))
}

/// Turns the reporter's tests into proofs for one side. A scenario from a `.feature` file is behaviour,
/// any other test is web. Steps are timed from the start of the recording, which Playwright begins when the
/// test opens its page, just before its first step.
#[must_use]
pub fn recorded(tests: &[Test], criteria: &BTreeMap<String, String>, _side: Side) -> Vec<Recorded> {
    tests
        .iter()
        .map(|t| {
            let title = t.titles.last().cloned().unwrap_or_default();
            let surface = if t.file.contains(".feature") { Surface::Behaviour } else { Surface::Web };
            let kind = if surface == Surface::Behaviour { "behaviour" } else { "web" };
            let file = t.file.trim_start_matches(".features-gen/").trim_end_matches(".spec.js");
            let id = format!("{kind}:{file} › {}", t.titles.join(" › "));
            let criterion = criteria.get(&title).cloned().unwrap_or_else(|| title.clone());
            let outcome = match t.status.as_str() {
                "passed" => Outcome::Passed,
                "skipped" => Outcome::Skipped,
                _ => Outcome::Failed,
            };
            let origin = t.steps.first().map_or(t.start, |s| s.start - 50.0);
            let steps = t
                .steps
                .iter()
                .map(|s| Step {
                    text: s.title.clone(),
                    start: round(((s.start - origin) / 1000.0).max(0.0)),
                    end: round(((s.start + s.duration - origin) / 1000.0).max(0.0)),
                    outcome: if s.error.is_some() { Outcome::Failed } else { Outcome::Passed },
                    still: None,
                })
                .collect();
            let detail = if outcome == Outcome::Failed { t.error.as_deref().map(short_error) } else { None };
            let attachment = |name: &str| t.attachments.iter().rev().find(|a| a.name == name).map(|a| a.path.clone());
            Recorded {
                slug: slug(&format!("{}-{}", t.project, t.titles.join("-"))),
                id,
                surface,
                criterion,
                outcome,
                steps,
                detail,
                video: attachment("video"),
                screenshot: attachment("screenshot"),
            }
        })
        .collect()
}

/// The lines of a Playwright error a person needs: what was expected and what the page had.
#[must_use]
pub fn short_error(message: &str) -> String {
    let lines: Vec<&str> = message.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let compared = lines.iter().any(|l| l.starts_with("Expected") || l.starts_with("Received"));
    if !compared && let Some(target) = lines.iter().find_map(|l| l.strip_prefix("- waiting for ")) {
        return format!("the page never showed {target}");
    }
    let pick: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|l| l.starts_with("Expected") || l.starts_with("Received") || l.starts_with("Error:") || l.starts_with("Timeout"))
        .filter(|l| !l.starts_with("Error: expect(locator)") || lines.len() == 1)
        .take(3)
        .collect();
    let text = if pick.is_empty() { lines.first().copied().unwrap_or_default().to_owned() } else { pick.join("; ") };
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn slug(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').chars().take(80).collect()
}

fn round(seconds: f64) -> f64 {
    (seconds * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPORT: &str = r#"[
      {"project":"specs","file":"proof/web/cart.spec.mjs","titles":["The cart total includes every item"],"status":"failed",
       "start":1000,"duration":4000,"error":"Error: expect(locator).toHaveText(expected) failed\n\nLocator: getByTestId('total')\nExpected: \"€42.50\"\nReceived: \"€30.00\"\nTimeout: 2000ms",
       "steps":[{"title":"Open the shop","start":1450,"duration":350},{"title":"The total is €42.50","start":1900,"duration":2000,"error":"Error: expect failed"}],
       "attachments":[{"name":"screenshot","path":"/w/a.png"},{"name":"video","path":"/w/v.webm"}]},
      {"project":"scenarios","file":".features-gen/proof/features/cart.feature.spec.js","titles":["Cart","A single item costs what its price says"],
       "status":"passed","start":0,"duration":900,"steps":[{"title":"Given I open the shop","start":140,"duration":300}],"attachments":[]}
    ]"#;

    #[test]
    fn a_failed_test_keeps_its_steps_timed_from_the_recording_and_what_the_page_had() {
        let tests = parse(REPORT).unwrap();
        let found = recorded(&tests, &BTreeMap::new(), Side::Before);
        let web = &found[0];
        assert_eq!((web.surface, web.outcome), (Surface::Web, Outcome::Failed));
        assert_eq!(web.id, "web:proof/web/cart.spec.mjs › The cart total includes every item");
        assert_eq!(web.slug, "specs-the-cart-total-includes-every-item");
        assert_eq!(
            web.steps.iter().map(|s| (s.start, s.end, s.outcome)).collect::<Vec<_>>(),
            [(0.05, 0.4, Outcome::Passed), (0.5, 2.5, Outcome::Failed)]
        );
        assert_eq!(web.detail.as_deref(), Some("Expected: \"€42.50\"; Received: \"€30.00\"; Timeout: 2000ms"));
        assert_eq!((web.video.as_deref(), web.screenshot.as_deref()), (Some("/w/v.webm"), Some("/w/a.png")));
    }

    #[test]
    fn an_action_that_timed_out_names_what_the_page_never_showed() {
        let message =
            "TimeoutError: locator.selectOption: Timeout 4000ms exceeded.\nCall log:\n  - waiting for getByLabel('Fill it in for me')\n";
        assert_eq!(short_error(message), "the page never showed getByLabel('Fill it in for me')");
    }

    #[test]
    fn a_scenario_is_behaviour_and_its_title_or_mapping_is_the_criterion() {
        let tests = parse(REPORT).unwrap();
        let criteria = BTreeMap::from([("A single item costs what its price says".to_owned(), "One item costs its price".to_owned())]);
        let scenario = &recorded(&tests, &criteria, Side::After)[1];
        assert_eq!(scenario.surface, Surface::Behaviour);
        assert_eq!(scenario.id, "behaviour:proof/features/cart.feature › Cart › A single item costs what its price says");
        assert_eq!(scenario.criterion, "One item costs its price");
        assert_eq!(scenario.detail, None);
        assert!(parse("{").is_err());
    }
}
