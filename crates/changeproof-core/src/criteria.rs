/// Headings under which a merge request lists what it must do, compared without case.
const HEADINGS: [&str; 3] = ["acceptance criteria", "done when", "acceptatiecriteria"];

/// The acceptance criteria in a merge request's description: every list item under a matching heading,
/// up to the next heading. Checkbox and list markers are removed; nothing else is changed.
#[must_use]
pub fn from_description(description: &str) -> Vec<String> {
    let mut inside = false;
    let mut out = Vec::new();
    for line in description.lines() {
        let trimmed = line.trim();
        if let Some(heading) = heading_text(trimmed) {
            inside = HEADINGS.iter().any(|h| heading.eq_ignore_ascii_case(h));
            continue;
        }
        if inside && let Some(item) = list_item(trimmed) {
            out.push(item.to_owned());
        }
    }
    out
}

fn heading_text(line: &str) -> Option<&str> {
    let rest = line.trim_start_matches('#');
    (rest.len() < line.len() && rest.starts_with(' ')).then(|| rest.trim().trim_end_matches(':'))
}

fn list_item(line: &str) -> Option<&str> {
    let body = line
        .strip_prefix("- ")
        .or_else(|| line.strip_prefix("* "))
        .or_else(|| line.split_once(". ").filter(|(n, _)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).map(|(_, r)| r))?;
    let body = body.strip_prefix("[ ] ").or_else(|| body.strip_prefix("[x] ")).or_else(|| body.strip_prefix("[X] ")).unwrap_or(body);
    let body = body.trim();
    (!body.is_empty()).then_some(body)
}

/// Criteria that no proof claims, matched on the exact text after trimming.
#[must_use]
pub fn without_proof<'a>(criteria: &'a [String], proven: &[&str]) -> Vec<&'a str> {
    criteria.iter().map(|c| c.trim()).filter(|c| !proven.iter().any(|p| p.trim() == *c)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESCRIPTION: &str = "\
Fixes the status filter.

## Acceptance criteria
- [ ] Status is any of open, paid shows both
- [x] Existing links keep working
* A saved filter loads
1. Counts match the list

## Notes
- not a criterion
";

    #[test]
    fn list_items_under_the_heading_are_criteria_and_nothing_else() {
        assert_eq!(
            from_description(DESCRIPTION),
            ["Status is any of open, paid shows both", "Existing links keep working", "A saved filter loads", "Counts match the list"]
        );
    }

    #[test]
    fn other_headings_and_a_missing_section_give_no_criteria() {
        assert_eq!(from_description("# Done when:\n- It works"), ["It works"]);
        assert_eq!(from_description("Nothing here\n- a list\n"), Vec::<String>::new());
        assert_eq!(from_description("#hashtag\n- not after a real heading"), Vec::<String>::new());
    }

    #[test]
    fn a_criterion_matches_a_proof_only_on_the_same_text() {
        let criteria = from_description(DESCRIPTION);
        let missing = without_proof(&criteria, &["Status is any of open, paid shows both", "existing links keep working"]);
        assert_eq!(missing, ["Existing links keep working", "A saved filter loads", "Counts match the list"]);
    }
}
