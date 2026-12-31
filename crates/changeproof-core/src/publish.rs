use std::fmt::Write as _;

use crate::report::MARKER;

/// Where the reviewer finds the film and a picture of the change, as the forge serves them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Links {
    /// Markdown the forge renders as a player, such as GitLab's `![film](/uploads/…/proof.mp4)`.
    pub film_embed: Option<String>,
    pub film_url: Option<String>,
    /// A picture of the change, shown large.
    pub picture: Option<String>,
    /// The page a reviewer operates.
    pub page_url: Option<String>,
    /// For each changed screen: its criterion and the before and after pictures.
    pub screens: Vec<Screen>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Screen {
    pub criterion: String,
    pub before: String,
    pub after: String,
}

/// The comment changeproof keeps on a merge request: the picture, the film and the page, then what changed on
/// screen, then the card with the report folded below it, or the report alone. It starts with the report's
/// marker, so the next run finds and replaces it instead of adding one.
#[must_use]
pub fn comment(card: Option<&str>, report: &str, links: &Links) -> String {
    let lead = card.unwrap_or(report);
    let body = lead.strip_prefix(MARKER).unwrap_or(lead).trim_start();
    let (heading, rest) = body.split_once('\n').unwrap_or((body, ""));
    let mut out = format!("{MARKER}\n{heading}\n");
    if let Some(picture) = &links.picture {
        let _ = writeln!(out, "\n![The change, before and now]({picture})");
    }
    if let Some(embed) = &links.film_embed {
        let _ = writeln!(out, "\n{embed}");
    }
    let film =
        links.film_url.as_ref().filter(|_| links.film_embed.is_none()).map(|url| format!("▶ [Watch the film of this change]({url})"));
    let page = links.page_url.as_ref().map(|url| format!("[Try it yourself]({url})"));
    let shown: Vec<String> = film.into_iter().chain(page).collect();
    if !shown.is_empty() {
        let _ = writeln!(out, "\n{}", shown.join(" · "));
    }
    if !links.screens.is_empty() {
        out.push_str("\n| Criterion | Before | After |\n| --- | --- | --- |\n");
        for s in &links.screens {
            let _ = writeln!(out, "| {} | ![before]({}) | ![after]({}) |", s.criterion.replace('|', "\\|"), s.before, s.after);
        }
    }
    out.push_str(rest);
    if card.is_some() {
        let all = report.strip_prefix(MARKER).unwrap_or(report).trim();
        let _ = writeln!(out, "\n<details><summary>Every proof</summary>\n\n{all}\n\n</details>");
    }
    out
}

/// Whether a comment is the one changeproof wrote.
#[must_use]
pub fn is_ours(body: &str) -> bool {
    body.trim_start().starts_with(MARKER)
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPORT: &str = "<!-- changeproof -->\n## Proof\n\n`aaa` → `bbb`\n\n| Criterion | Surface | Result |\n";

    #[test]
    fn the_film_and_screens_come_before_the_report_and_the_marker_stays_first() {
        let links = Links {
            film_embed: Some("![film](/uploads/x/proof.mp4)".into()),
            film_url: Some("https://example.test/f".into()),
            page_url: Some("https://example.org/p".into()),
            picture: Some("/c.png".into()),
            screens: vec![Screen { criterion: "Totals | all".into(), before: "/b.png".into(), after: "/a.png".into() }],
        };
        let body = comment(None, REPORT, &links);
        assert!(is_ours(&body));
        assert!(body.starts_with("<!-- changeproof -->\n## Proof\n\n![The change, before and now](/c.png)\n\n![film](/uploads/x/proof.mp4)\n\n[Try it yourself](https://example.org/p)\n"), "{body}");
        assert!(body.contains("| Totals \\| all | ![before](/b.png) | ![after](/a.png) |\n\n`aaa` → `bbb`"), "{body}");
        assert!(!body.contains("example.test"));
    }

    #[test]
    fn without_an_embed_the_film_is_a_link_and_without_any_the_report_is_left_as_it_is() {
        let linked = comment(None, REPORT, &Links { film_url: Some("https://example.test/f".into()), ..Links::default() });
        assert!(linked.contains("▶ [Watch the film of this change](https://example.test/f)"));
        assert_eq!(comment(None, REPORT, &Links::default()), REPORT);
        let carded = comment(Some("<!-- changeproof -->\n## 1 of 1 shown working\n\nWhy.\n"), REPORT, &Links::default());
        assert!(carded.starts_with("<!-- changeproof -->\n## 1 of 1 shown working\n\nWhy.\n"), "{carded}");
        assert!(carded.contains("<summary>Every proof</summary>\n\n## Proof\n") && carded.matches(MARKER).count() == 1, "{carded}");
        assert!(!is_ours("a person's comment"));
    }
}
