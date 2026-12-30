/// Whether a path matches a pattern with `*` (within one folder), `**` (any number of folders) and `?`.
#[must_use]
pub fn matches(pattern: &str, path: &str) -> bool {
    let pattern: Vec<&str> = pattern.split('/').collect();
    let path: Vec<&str> = path.split('/').collect();
    parts(&pattern, &path)
}

/// Whether the text holds a wildcard, so it is a pattern and not a path.
#[must_use]
pub fn is_pattern(text: &str) -> bool {
    text.contains(['*', '?'])
}

fn parts(pattern: &[&str], path: &[&str]) -> bool {
    match pattern.split_first() {
        None => path.is_empty(),
        Some((&"**", rest)) => (0..=path.len()).any(|skip| parts(rest, &path[skip..])),
        Some((first, rest)) => {
            path.split_first().is_some_and(|(p, path_rest)| segment(first.as_bytes(), p.as_bytes()) && parts(rest, path_rest))
        }
    }
}

fn segment(pattern: &[u8], text: &[u8]) -> bool {
    match pattern.split_first() {
        None => text.is_empty(),
        Some((b'*', rest)) => (0..=text.len()).any(|skip| segment(rest, &text[skip..])),
        Some((b'?', rest)) => !text.is_empty() && segment(rest, &text[1..]),
        Some((c, rest)) => text.first() == Some(c) && segment(rest, &text[1..]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stars_stay_in_a_folder_and_double_stars_cross_them() {
        assert!(matches("**/*_test.go", "pkg/changeproof/changeproof_test.go"));
        assert!(matches("**/*_test.go", "main_test.go"));
        assert!(matches("pkg/*/x_test.go", "pkg/a/x_test.go"));
        assert!(!matches("pkg/*_test.go", "pkg/a/x_test.go"));
        assert!(!matches("**/*_test.go", "pkg/changeproof/changeproof.go"));
        assert!(matches("tests/test_?.py", "tests/test_a.py"));
        assert!(is_pattern("**/*.go") && !is_pattern("tests"));
    }
}
