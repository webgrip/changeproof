use quick_xml::Reader;
use quick_xml::events::Event;

use crate::evidence::Outcome;

/// One test case from a JUnit report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Case {
    /// `classname::name`, the key that pairs a test across both sides.
    pub id: String,
    pub name: String,
    pub outcome: Outcome,
    pub message: Option<String>,
    /// The case stands for its whole suite, not for one test: how runners such as gotestsum report a
    /// package that did not build or could not start.
    pub whole_suite: bool,
}

/// Reads every `testcase` in a JUnit XML report, the format most test runners write.
pub fn parse(xml: &str) -> Result<Vec<Case>, String> {
    let mut reader = Reader::from_str(xml);
    let mut cases = Vec::new();
    let mut open: Option<Case> = None;
    let mut suite = String::new();
    let mut failure_text: Option<String> = None;
    loop {
        match reader.read_event().map_err(|e| format!("JUnit report: {e}"))? {
            Event::Start(e) | Event::Empty(e) if e.name().as_ref() == "testsuite" => suite = attr(&e, "name")?.unwrap_or_default(),
            Event::Start(e) if e.name().as_ref() == "testcase" => open = Some(case(&e, &suite)?),
            Event::Empty(e) if e.name().as_ref() == "testcase" => cases.push(case(&e, &suite)?),
            Event::Start(e) | Event::Empty(e) if open.is_some() => {
                let tag = e.name().as_ref().to_owned();
                if let Some(c) = open.as_mut() {
                    match tag.as_str() {
                        "failure" | "error" => {
                            c.outcome = Outcome::Failed;
                            c.message = attr(&e, "message")?.filter(|m| !m.trim().is_empty() && m != "Failed").or(c.message.take());
                            failure_text = Some(String::new());
                        }
                        "skipped" => c.outcome = Outcome::Skipped,
                        _ => {}
                    }
                }
            }
            Event::Text(t) => {
                if let Some(text) = failure_text.as_mut() {
                    text.push_str(&t.xml_content(quick_xml::XmlVersion::Implicit1_0));
                }
            }
            Event::GeneralRef(r) => {
                if let Some(text) = failure_text.as_mut() {
                    match r.resolve_char_ref().map_err(|e| format!("JUnit report: {e}"))? {
                        Some(c) => text.push(c),
                        None => text.push_str(match &*r.xml_content(quick_xml::XmlVersion::Implicit1_0) {
                            "lt" => "<",
                            "gt" => ">",
                            "amp" => "&",
                            "quot" => "\"",
                            "apos" => "'",
                            _ => "",
                        }),
                    }
                }
            }
            Event::End(e) if matches!(e.name().as_ref(), "failure" | "error") => {
                if let (Some(c), Some(text)) = (open.as_mut(), failure_text.take())
                    && c.message.is_none()
                    && !text.trim().is_empty()
                {
                    c.message = Some(text.trim().to_owned());
                }
            }
            Event::End(e) if e.name().as_ref() == "testcase" => cases.extend(open.take()),
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(cases)
}

fn case(e: &quick_xml::events::BytesStart<'_>, suite: &str) -> Result<Case, String> {
    let name = attr(e, "name")?.ok_or("a testcase without a name")?;
    let class = attr(e, "classname")?.filter(|c| !c.is_empty());
    let whole_suite = class.is_none() && !suite.is_empty();
    let id = match class.as_deref().or((!suite.is_empty()).then_some(suite)) {
        Some(class) => format!("{class}::{name}"),
        None => name.clone(),
    };
    Ok(Case { id, name, outcome: Outcome::Passed, message: None, whole_suite })
}

fn attr(e: &quick_xml::events::BytesStart<'_>, key: &str) -> Result<Option<String>, String> {
    for a in e.attributes() {
        let a = a.map_err(|e| format!("JUnit report: {e}"))?;
        if a.key.as_ref() == key {
            return a
                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                .map(|v| Some(v.into_owned()))
                .map_err(|e| format!("JUnit report: {e}"));
        }
    }
    Ok(None)
}

/// Whether the run before the change lost suites: the merge request's tests did not build or start
/// against the old code, so those suites reported one failure instead of their tests.
#[must_use]
pub fn lost_suites(cases: &[Case]) -> bool {
    cases.iter().any(|c| c.whole_suite && c.outcome == Outcome::Failed)
}

/// The tests before the change: what ran with the merge request's tests, and for every test that could
/// not run that way, what the old code's own tests said. A test that is in neither is new.
#[must_use]
pub fn before(with_head_tests: Vec<Case>, own_tests: Vec<Case>) -> Vec<Case> {
    let mut out: Vec<Case> = with_head_tests.into_iter().filter(|c| !c.whole_suite).collect();
    for c in own_tests.into_iter().filter(|c| !c.whole_suite) {
        if !out.iter().any(|o| o.id == c.id) {
            out.push(c);
        }
    }
    out
}

/// The criterion a test proves: its mapping, else its parent test's mapping (a subtest such as Go's
/// `Parent/case` proves what its parent proves), else its own name read as words.
#[must_use]
pub fn criterion_for(case: &Case, mapped: &std::collections::BTreeMap<String, String>) -> String {
    if case.whole_suite {
        let suite = case.id.rsplit_once("::").map_or(case.id.as_str(), |(s, _)| s);
        return format!("The tests of {suite} build and run");
    }
    let parent = case
        .name
        .split_once('/')
        .map(|(parent_name, _)| format!("{}{parent_name}", &case.id[..case.id.len().saturating_sub(case.name.len())]));
    mapped.get(&case.id).or_else(|| parent.as_ref().and_then(|p| mapped.get(p))).cloned().unwrap_or_else(|| criterion_from_name(&case.name))
}

/// The criterion a test proves when nothing maps it: its name, with underscores read as spaces and a
/// `test_` prefix dropped.
#[must_use]
pub fn criterion_from_name(name: &str) -> String {
    let (test, case) = name.split_once('/').map_or((name, None), |(t, c)| (t, Some(c)));
    let test = test.strip_prefix("test_").unwrap_or(test);
    let test = if test.contains('_') {
        test.replace('_', " ")
    } else {
        camel_words(test.strip_prefix("Test").filter(|r| !r.is_empty()).unwrap_or(test))
    };
    let mut words = test;
    if let Some(case) = case {
        words.push_str(": ");
        words.push_str(&case.replace('_', " "));
    }
    let mut chars = words.chars();
    chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

/// `CancelClosesHTTPWork` reads as `cancel closes HTTP work`: a word starts at a capital that follows a
/// small letter, or at the last capital of a run of capitals before a small letter; runs of capitals keep
/// their case.
fn camel_words(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut words: Vec<String> = Vec::new();
    let mut word = String::new();
    for (i, &c) in chars.iter().enumerate() {
        let prev = i.checked_sub(1).map(|p| chars[p]);
        let next = chars.get(i + 1).copied();
        let starts = c.is_uppercase()
            && prev.is_some_and(|p| p.is_lowercase() || p.is_ascii_digit() || (p.is_uppercase() && next.is_some_and(char::is_lowercase)));
        if starts && !word.is_empty() {
            words.push(std::mem::take(&mut word));
        }
        word.push(c);
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
        .into_iter()
        .map(|w| if w.chars().filter(|c| c.is_uppercase()).count() > 1 { w } else { w.to_lowercase() })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPORT: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<testsuites><testsuite name="pytest" tests="3">
  <testcase classname="tests.test_total" name="test_total_includes_every_price" time="0.001">
    <failure message="assert 30.0 == 42.5">long trace</failure>
  </testcase>
  <testcase classname="tests.test_total" name="test_an_empty_list_totals_zero" time="0.001"/>
  <testcase classname="tests.test_total" name="test_later"><skipped message="not yet"/></testcase>
</testsuite></testsuites>"#;

    #[test]
    fn every_case_with_its_outcome_and_message() {
        let cases = parse(REPORT).unwrap();
        let summary: Vec<(&str, Outcome, Option<&str>)> = cases.iter().map(|c| (c.id.as_str(), c.outcome, c.message.as_deref())).collect();
        assert_eq!(
            summary,
            [
                ("tests.test_total::test_total_includes_every_price", Outcome::Failed, Some("assert 30.0 == 42.5")),
                ("tests.test_total::test_an_empty_list_totals_zero", Outcome::Passed, None),
                ("tests.test_total::test_later", Outcome::Skipped, None),
            ]
        );
    }

    #[test]
    fn a_package_that_did_not_build_is_one_case_for_its_whole_suite_with_the_reason() {
        let xml = r#"<testsuites><testsuite name="github.com/o/r/pkg/a" tests="0" failures="1">
  <testcase classname="" name="TestMain" time="0.000000">
    <failure message="Failed" type="">FAIL&#x9;github.com/o/r/pkg/a [build failed]&#xA;</failure>
  </testcase></testsuite>
  <testsuite name="github.com/o/r/pkg/b"><testcase classname="github.com/o/r/pkg/b" name="TestB"/></testsuite></testsuites>"#;
        let cases = parse(xml).unwrap();
        assert_eq!(cases[0].id, "github.com/o/r/pkg/a::TestMain");
        assert!(cases[0].whole_suite);
        assert_eq!(cases[0].message.as_deref(), Some("FAIL\tgithub.com/o/r/pkg/a [build failed]"));
        assert!(!cases[1].whole_suite);
        assert_eq!(criterion_for(&cases[0], &std::collections::BTreeMap::new()), "The tests of github.com/o/r/pkg/a build and run");
    }

    #[test]
    fn a_suite_that_did_not_build_with_the_new_tests_falls_back_to_its_own_tests() {
        let case =
            |id: &str, outcome: Outcome, whole_suite: bool| Case { id: id.into(), name: id.into(), outcome, message: None, whole_suite };
        let with_head = vec![case("a::TestMain", Outcome::Failed, true), case("b::TestB", Outcome::Failed, false)];
        assert!(lost_suites(&with_head));
        let own = vec![case("a::TestOld", Outcome::Passed, false), case("b::TestB", Outcome::Passed, false)];
        let merged: Vec<(String, Outcome)> = before(with_head, own).into_iter().map(|c| (c.id, c.outcome)).collect();
        assert_eq!(merged, [("b::TestB".into(), Outcome::Failed), ("a::TestOld".into(), Outcome::Passed)]);
    }

    #[test]
    fn a_broken_report_is_an_error_not_an_empty_list() {
        assert!(parse("<testsuite><testcase name=\"a\"></testsuite>").is_err());
    }

    #[test]
    fn a_subtest_proves_what_its_parent_proves() {
        let mapped = std::collections::BTreeMap::from([("pkg::TestLink".to_owned(), "A link answers".to_owned())]);
        let case =
            |id: &str, name: &str| Case { id: id.into(), name: name.into(), outcome: Outcome::Passed, message: None, whole_suite: false };
        assert_eq!(criterion_for(&case("pkg::TestLink/without_address", "TestLink/without_address"), &mapped), "A link answers");
        assert_eq!(criterion_for(&case("pkg::TestLink", "TestLink"), &mapped), "A link answers");
        assert_eq!(criterion_for(&case("pkg::test_other", "test_other"), &mapped), "Other");
        let go = std::collections::BTreeMap::from([("github.com/o/r/pkg::TestLink".to_owned(), "A link answers".to_owned())]);
        assert_eq!(criterion_for(&case("github.com/o/r/pkg::TestLink/without_address", "TestLink/without_address"), &go), "A link answers");
    }

    #[test]
    fn a_test_name_reads_as_a_criterion() {
        assert_eq!(criterion_from_name("test_total_includes_every_price"), "Total includes every price");
        assert_eq!(criterion_from_name("a_proof_shows"), "A proof shows");
        assert_eq!(
            criterion_from_name("TestCancelClosesStoppedWorkOnlyWhenItsTaskIsOutOfReach"),
            "Cancel closes stopped work only when its task is out of reach"
        );
        assert_eq!(criterion_from_name("TestAGatewayServesHTTPOnPort8080"), "A gateway serves HTTP on port8080");
        assert_eq!(criterion_from_name("TestCancel/a_404_closes"), "Cancel: a 404 closes");
    }
}
