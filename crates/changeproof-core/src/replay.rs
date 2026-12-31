use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::evidence::Outcome;
use crate::web::TestStep;

/// What a page did during one test: every change to it, every click, every request with its answer and
/// every step of the test, in seconds from the moment the page first stood.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Replay {
    /// The recorder's events, with `timestamp` in milliseconds from the start.
    pub changes: Vec<Value>,
    pub calls: Vec<Call>,
    pub clicks: Vec<Click>,
    pub steps: Vec<Span>,
    pub length: f64,
    /// Fonts and pictures the page loaded, by address, as data addresses, so the replay needs no network.
    #[serde(default)]
    pub files: BTreeMap<String, String>,
    /// Whether the page was told that the reader prefers dark.
    #[serde(default)]
    pub dark: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Call {
    pub t: f64,
    pub end: Option<f64>,
    pub label: String,
    #[serde(default)]
    pub headers: Vec<(String, String)>,
    #[serde(default)]
    pub status: Option<u16>,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub lost: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Click {
    pub t: f64,
    pub x: f64,
    pub y: f64,
    /// Left, top, width and height of what was clicked.
    #[serde(rename = "box")]
    pub area: [f64; 4],
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Span {
    pub text: String,
    pub start: f64,
    pub end: f64,
    pub outcome: Outcome,
}

#[derive(Deserialize)]
struct Raw {
    changes: Vec<Value>,
    calls: Vec<RawCall>,
    #[serde(default)]
    files: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct RawCall {
    t: f64,
    end: Option<f64>,
    method: String,
    path: String,
    #[serde(default)]
    headers: Vec<(String, String)>,
    status: Option<u16>,
    #[serde(default)]
    body: String,
    #[serde(default)]
    lost: bool,
}

/// Seconds the page stands after the last thing that happened, so its effect can be seen.
const REST: f64 = 0.6;
const META: u64 = 4;
const CUSTOM: u64 = 5;

/// Places the recorder's file and the test's steps on one clock that starts when the first real page stood.
pub fn from_recorder(json: &str, steps: &[TestStep]) -> Result<Replay, String> {
    let raw: Raw = serde_json::from_str(json).map_err(|e| format!("the recording is not valid: {e}"))?;
    let stamp = |change: &Value| change["timestamp"].as_f64().unwrap_or_default();
    let first = raw
        .changes
        .iter()
        .position(|c| c["type"].as_u64() == Some(META) && c["data"]["href"].as_str().is_some_and(|h| h != "about:blank"))
        .ok_or("the test opened no page")?;
    let zero = stamp(&raw.changes[first]);
    let at = |t: f64| round(((t - zero) / 1000.0).max(0.0));
    let mut changes = Vec::new();
    let mut clicks = Vec::new();
    let page = |c: &&Value| c["data"]["tag"] == "page";
    let dark = raw.changes.iter().rfind(page).is_some_and(|c| c["data"]["payload"]["dark"] == true);
    for mut change in raw.changes.into_iter().skip(first) {
        let t = stamp(&change);
        if change["type"].as_u64() == Some(CUSTOM) {
            let p = &change["data"]["payload"];
            if change["data"]["tag"] != "click" {
                continue;
            }
            let number = |v: &Value| v.as_f64().unwrap_or_default();
            clicks.push(Click {
                t: at(t),
                x: number(&p["x"]),
                y: number(&p["y"]),
                area: [0, 1, 2, 3].map(|i| number(&p["box"][i])),
                name: p["name"].as_str().unwrap_or_default().to_owned(),
            });
            continue;
        }
        change["timestamp"] = serde_json::json!((t - zero).round());
        changes.push(change);
    }
    let steps: Vec<Span> = steps
        .iter()
        .map(|s| Span {
            text: s.title.clone(),
            start: at(s.start),
            end: at(s.start + s.duration),
            outcome: if s.error.is_some() { Outcome::Failed } else { Outcome::Passed },
        })
        .collect();
    let calls: Vec<Call> = raw
        .calls
        .into_iter()
        .filter(|c| c.t >= zero)
        .map(|c| Call {
            t: at(c.t),
            end: c.end.map(at),
            label: format!("{} {}", c.method, c.path),
            headers: c.headers,
            status: c.status,
            body: c.body,
            lost: c.lost,
        })
        .collect();
    let last_change = changes.last().and_then(|c| c["timestamp"].as_f64()).unwrap_or_default() / 1000.0;
    let last_answer = calls.iter().filter_map(|c| c.end).fold(last_change, f64::max);
    let length = round(steps.iter().map(|s| s.end).fold(last_answer, f64::max) + REST);
    Ok(Replay { changes, calls, clicks, steps, length, files: raw.files, dark })
}

fn round(seconds: f64) -> f64 {
    (seconds * 1000.0).round() / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAW: &str = r#"{"changes":[
      {"type":5,"data":{"tag":"page","payload":{"dark":true}},"timestamp":999},
      {"type":4,"data":{"href":"about:blank"},"timestamp":1000},
      {"type":4,"data":{"href":"http://localhost/"},"timestamp":1500},
      {"type":2,"data":{},"timestamp":1510},
      {"type":5,"data":{"tag":"click","payload":{"x":10,"y":20,"box":[1,2,3,4],"name":"Add"}},"timestamp":2500},
      {"type":3,"data":{},"timestamp":2600}],
     "files":{"http://localhost/a.woff2":"data:font/woff2;base64,AA=="},"calls":[{"t":1400,"method":"GET","path":"/early"},{"t":2550,"end":2590,"method":"GET","path":"/api","status":200,"body":"{}"}]}"#;

    #[test]
    fn everything_is_timed_from_the_first_real_page() {
        let steps = [
            TestStep { title: "Open".into(), start: 1100.0, duration: 500.0, error: None },
            TestStep { title: "Look".into(), start: 2600.0, duration: 2000.0, error: Some("no".into()) },
        ];
        let replay = from_recorder(RAW, &steps).unwrap();
        assert_eq!(replay.changes.len(), 3);
        assert_eq!(replay.changes[0]["timestamp"], 0.0);
        assert_eq!((replay.clicks[0].t, replay.clicks[0].name.as_str()), (1.0, "Add"));
        assert_eq!((replay.clicks.len(), replay.dark, replay.files.len()), (1, true, 1));
        assert_eq!((replay.steps[0].start, replay.steps[0].end), (0.0, 0.1));
        assert_eq!((replay.steps[1].outcome, replay.length), (Outcome::Failed, 3.7));
        assert_eq!(replay.calls.iter().map(|c| c.label.as_str()).collect::<Vec<_>>(), ["GET /api"]);
    }

    #[test]
    fn a_test_that_opened_no_page_has_no_replay() {
        assert!(from_recorder(r#"{"changes":[],"calls":[]}"#, &[]).is_err());
    }
}
