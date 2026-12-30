/// Headings, or first table columns, under which a merge request lists what it must do, compared after
/// normalising.
const HEADINGS: [&str; 5] = ["acceptance criteria", "done when", "acceptatiecriteria", "criterion", "criteria"];

/// The acceptance criteria in a merge request's description: every list item under a matching heading, up
/// to the next heading, and the first cell of every row of a table whose first column is a matching name.
/// Checkbox and list markers are removed; the words are kept as written.
#[must_use]
pub fn from_description(description: &str) -> Vec<String> {
    let mut under_heading = false;
    let mut table = Table::Outside;
    let mut out = Vec::new();
    for line in description.lines() {
        let trimmed = line.trim();
        if let Some(cells) = row(trimmed) {
            table = match table {
                Table::Outside => {
                    if cells.first().is_some_and(|c| is_heading(c)) {
                        Table::Header
                    } else {
                        Table::Other
                    }
                }
                Table::Header if cells.iter().all(|c| is_separator(c)) => Table::Rows,
                Table::Rows => {
                    if let Some(first) = cells.first().filter(|c| !c.is_empty()) {
                        out.push((*first).to_owned());
                    }
                    Table::Rows
                }
                other => other,
            };
            continue;
        }
        table = Table::Outside;
        if let Some(heading) = heading_text(trimmed) {
            under_heading = is_heading(heading);
            continue;
        }
        if under_heading && let Some(item) = list_item(trimmed) {
            out.push(item.to_owned());
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Table {
    Outside,
    Header,
    Rows,
    Other,
}

fn row(line: &str) -> Option<Vec<&str>> {
    let inner = line.strip_prefix('|')?.strip_suffix('|')?;
    Some(inner.split('|').map(str::trim).collect())
}

fn is_separator(cell: &str) -> bool {
    !cell.is_empty() && cell.chars().all(|c| matches!(c, '-' | ':' | ' '))
}

fn is_heading(text: &str) -> bool {
    let n = normalize(text);
    HEADINGS.iter().any(|h| n == *h)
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

/// A criterion as it is compared: a Markdown link reads as its text, emphasis and code marks are dropped,
/// case and spacing do not count. Two writers who mean the same row match; a script that drops a link's
/// address still matches the row that had it.
#[must_use]
pub fn normalize(text: &str) -> String {
    plain_words(text).trim_end_matches(['.', ':']).to_lowercase()
}

/// Markdown as plain words: a link reads as its text, emphasis and code marks go, spacing is single.
#[must_use]
pub fn plain_words(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        plain.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        if let Some((close, end)) = after.find("](").and_then(|close| after[close + 2..].find(')').map(|end| (close, close + 2 + end))) {
            plain.push_str(&after[..close]);
            rest = &after[end + 1..];
        } else {
            plain.push('[');
            rest = after;
        }
    }
    plain.push_str(rest);
    let stripped: String = plain.chars().filter(|c| !matches!(c, '*' | '`' | '_')).collect();
    stripped.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether a proof's criterion is the same row as a criterion in the description.
#[must_use]
pub fn same(a: &str, b: &str) -> bool {
    normalize(a) == normalize(b)
}

/// Criteria that no proof claims.
#[must_use]
pub fn without_proof<'a>(criteria: &'a [String], proven: &[&str]) -> Vec<&'a str> {
    criteria.iter().map(|c| c.trim()).filter(|c| !proven.iter().any(|p| same(p, c))).collect()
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
    fn the_first_column_of_a_done_when_table_holds_the_criteria() {
        let description = "\
Two follow-ups.

| Done when | Proof |
| --- | --- |
| A report that leaves out a link's address answers its criterion | `TestWithReport`, failed before |
| The how-to shows the form the prompt asks for | Compared with `proofContract` |

| Other | Table |
| --- | --- |
| not | this |
";
        assert_eq!(
            from_description(description),
            ["A report that leaves out a link's address answers its criterion", "The how-to shows the form the prompt asks for"]
        );
    }

    #[test]
    fn markup_case_spacing_and_a_links_address_do_not_count() {
        assert!(same("Opens [the order](https://x.example/o/1) page", "opens the order  page"));
        assert!(same("**Totals** print with `two` decimals.", "Totals print with two decimals"));
        assert!(!same("Totals print with two decimals", "Totals print with three decimals"));
        assert_eq!(normalize("a [b] c"), "a [b] c");
    }

    #[test]
    fn a_criterion_matches_a_proof_on_the_same_words() {
        let criteria = from_description(DESCRIPTION);
        let missing =
            without_proof(&criteria, &["Status is any of open, paid shows both", "existing links keep working", "A saved filter"]);
        assert_eq!(missing, ["A saved filter loads", "Counts match the list"]);
    }
}
