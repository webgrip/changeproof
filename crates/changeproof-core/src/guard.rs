/// Prefixes of credentials that must never appear in a package, with what they are.
const SECRET_PREFIXES: [(&str, &str); 9] = [
    ("ghp_", "GitHub token"),
    ("github_pat_", "GitHub token"),
    ("glpat-", "GitLab token"),
    ("xoxb-", "Slack token"),
    ("xoxp-", "Slack token"),
    ("AKIA", "AWS access key"),
    ("sk-ant-", "Anthropic key"),
    ("-----BEGIN", "private key"),
    ("hvs.", "OpenBao or Vault token"),
];

/// Why a package may not leave CI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub source: String,
    pub what: String,
}

/// Scans one text from the package (a caption, the report, terminal output, a response body) for secrets
/// and for anything on the project's denylist, compared without case.
#[must_use]
pub fn scan(source: &str, text: &str, deny: &[String]) -> Vec<Finding> {
    let mut findings = Vec::new();
    for word in text.split(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '=' | ':' | ',' | '(' | ')' | '<' | '>')) {
        if let Some((_, what)) = SECRET_PREFIXES.iter().find(|(p, _)| word.starts_with(p) && word.len() >= p.len() + 8) {
            findings.push(Finding { source: source.to_owned(), what: (*what).to_owned() });
        }
    }
    if text.contains("-----BEGIN") && text.contains("PRIVATE KEY") && !findings.iter().any(|f| f.what == "private key") {
        findings.push(Finding { source: source.to_owned(), what: "private key".to_owned() });
    }
    let lower = text.to_lowercase();
    for d in deny.iter().filter(|d| !d.trim().is_empty()) {
        if lower.contains(&d.to_lowercase()) {
            findings.push(Finding { source: source.to_owned(), what: format!("denylisted text \"{d}\"") });
        }
    }
    findings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_or_a_denylisted_name_is_found() {
        let deny = vec!["@real-customer.example".to_owned()];
        let found = scan("caption", "export TOKEN=ghp_0123456789abcdefghij and mail jan@real-customer.example", &deny);
        let what: Vec<&str> = found.iter().map(|f| f.what.as_str()).collect();
        assert_eq!(what, ["GitHub token", "denylisted text \"@real-customer.example\""]);
    }

    #[test]
    fn invented_data_and_short_lookalikes_pass() {
        let deny = vec!["@real-customer.example".to_owned(), String::new()];
        assert_eq!(scan("caption", "Ada Lovelace <ada@example.test> paid order AKIA-12 with sk-", &deny), vec![]);
    }

    #[test]
    fn a_private_key_block_is_found_once() {
        let found = scan("terminal", "-----BEGIN OPENSSH PRIVATE KEY-----\nabc\n", &[]);
        assert_eq!(found.len(), 1);
    }
}
