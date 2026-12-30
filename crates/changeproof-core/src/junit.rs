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
}

/// Reads every `testcase` in a JUnit XML report, the format most test runners write.
pub fn parse(xml: &str) -> Result<Vec<Case>, String> {
    let mut reader = Reader::from_str(xml);
    let mut cases = Vec::new();
    let mut open: Option<Case> = None;
    loop {
        match reader.read_event().map_err(|e| format!("JUnit report: {e}"))? {
            Event::Start(e) if e.name().as_ref() == "testcase" => open = Some(case(&e)?),
            Event::Empty(e) if e.name().as_ref() == "testcase" => cases.push(case(&e)?),
            Event::Start(e) | Event::Empty(e) if open.is_some() => {
                let tag = e.name().as_ref().to_owned();
                if let Some(c) = open.as_mut() {
                    match tag.as_str() {
                        "failure" | "error" => {
                            c.outcome = Outcome::Failed;
                            c.message = attr(&e, "message")?.or(c.message.take());
                        }
                        "skipped" => c.outcome = Outcome::Skipped,
                        _ => {}
                    }
                }
            }
            Event::End(e) if e.name().as_ref() == "testcase" => cases.extend(open.take()),
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(cases)
}

fn case(e: &quick_xml::events::BytesStart<'_>) -> Result<Case, String> {
    let name = attr(e, "name")?.ok_or("a testcase without a name")?;
    let id = match attr(e, "classname")? {
        Some(class) if !class.is_empty() => format!("{class}::{name}"),
        _ => name.clone(),
    };
    Ok(Case { id, name, outcome: Outcome::Passed, message: None })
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

/// The criterion a test proves: its mapping, else its parent test's mapping (a subtest such as Go's
/// `Parent/case` proves what its parent proves), else its own name read as words.
#[must_use]
pub fn criterion_for(case: &Case, mapped: &std::collections::BTreeMap<String, String>) -> String {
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
    let words = name.strip_prefix("test_").unwrap_or(name).replace('_', " ");
    let mut chars = words.chars();
    chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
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
    fn a_broken_report_is_an_error_not_an_empty_list() {
        assert!(parse("<testsuite><testcase name=\"a\"></testsuite>").is_err());
    }

    #[test]
    fn a_subtest_proves_what_its_parent_proves() {
        let mapped = std::collections::BTreeMap::from([("pkg::TestLink".to_owned(), "A link answers".to_owned())]);
        let case = |id: &str, name: &str| Case { id: id.into(), name: name.into(), outcome: Outcome::Passed, message: None };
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
    }
}
