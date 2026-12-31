use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::config::Language;
use crate::film::Excerpt;
use crate::patterns;

/// Patterns and technologies a page offers at most: more is a reading list, not a lesson.
const PATTERNS: usize = 2;
const TECHNOLOGIES: usize = 4;
/// Letters of a changed line that fit under a lesson.
const QUOTED: usize = 140;

#[derive(Debug, Clone, Deserialize)]
struct Both {
    en: String,
    nl: String,
}

impl Both {
    fn say(&self, language: Language) -> String {
        match language {
            Language::En => &self.en,
            Language::Nl => &self.nl,
        }
        .clone()
    }
}

/// What one level of experience has to know, and where it is told in full.
#[derive(Debug, Clone, Deserialize)]
struct Told {
    #[serde(flatten)]
    text: Both,
    read: String,
    link: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Pattern,
    Technology,
}

/// One entry of `lessons.toml`: when it belongs to a change, and what it teaches.
#[derive(Debug, Clone, Deserialize)]
struct Entry {
    id: String,
    kind: Kind,
    /// The pattern of the film whose sign gives this lesson away.
    pattern: Option<String>,
    files: Option<String>,
    line: Option<String>,
    /// Looks at the tests of the change instead of its code.
    #[serde(default)]
    tests: bool,
    /// Offered only when nothing else was found.
    #[serde(default)]
    otherwise: bool,
    name: Both,
    what: Both,
    junior: Told,
    medior: Told,
    senior: Told,
    staff: Told,
}

#[derive(Debug, Deserialize)]
struct Book {
    lesson: Vec<Entry>,
}

fn book() -> Vec<Entry> {
    toml::from_str::<Book>(include_str!("lessons.toml")).map(|b| b.lesson).unwrap_or_default()
}

/// A lesson that belongs to a change, and the line that says so.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Found {
    pub id: String,
    pub file: String,
    pub line: String,
}

/// A lesson in the page's language, with a text and a source for each level, from junior to staff.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Lesson {
    pub kind: Kind,
    pub name: String,
    pub what: String,
    pub file: String,
    pub line: String,
    pub levels: Vec<Level>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Level {
    pub text: String,
    pub read: String,
    pub link: String,
}

/// The lessons a change calls for: patterns first, then the technologies with the most changed lines, and
/// what its tests are made with last.
#[must_use]
pub fn recognise(code: &[Excerpt], tests: &[Excerpt]) -> Vec<Found> {
    let book = book();
    let mut patterns = Vec::new();
    let mut technologies = Vec::new();
    let mut checks = Vec::new();
    for entry in book.iter().filter(|e| !e.otherwise) {
        let Some((weight, found)) = place(entry, if entry.tests { tests } else { code }) else { continue };
        match entry.kind {
            _ if entry.tests => checks.push(found),
            Kind::Pattern => patterns.push(found),
            Kind::Technology => technologies.push((weight, found)),
        }
    }
    technologies.sort_by_key(|(weight, _)| std::cmp::Reverse(*weight));
    patterns.truncate(PATTERNS);
    technologies.truncate(TECHNOLOGIES);
    let found: Vec<Found> = patterns.into_iter().chain(technologies.into_iter().map(|(_, f)| f)).chain(checks).collect();
    if found.is_empty() {
        return book.iter().filter(|e| e.otherwise).map(|e| Found { id: e.id.clone(), file: String::new(), line: String::new() }).collect();
    }
    found
}

/// Whether a line only names code from elsewhere: true of the change, but it shows a reader nothing.
fn brings_in(line: &str) -> bool {
    let code = line.trim_start_matches(['+', '-']).trim_start();
    ["import ", "from ", "use ", "#include"].iter().any(|word| code.starts_with(word))
}

/// How many changed lines speak for the lesson, and the first of them that does something.
fn place(entry: &Entry, changed: &[Excerpt]) -> Option<(usize, Found)> {
    let files = entry.files.as_deref().and_then(|f| Regex::new(f).ok());
    let sign = entry.pattern.as_deref().and_then(patterns::sign);
    let (side, line) = match sign {
        Some((side, line)) => (side, Regex::new(line).ok()),
        None => ('+', entry.line.as_deref().and_then(|l| Regex::new(l).ok())),
    };
    let speaks = |l: &str| {
        l.strip_prefix(side).is_some_and(|rest| match &line {
            Some(line) => line.is_match(rest),
            None => rest.chars().filter(|c| c.is_alphanumeric()).count() > 5,
        })
    };
    let sign_at = |rest: &str| line.as_ref().and_then(|l| l.find(rest)).map_or(0, |m| m.start());
    let hits: Vec<(&str, &str)> = changed
        .iter()
        .filter(|e| files.as_ref().is_none_or(|f| f.is_match(&e.file)))
        .flat_map(|e| e.lines.iter().filter(|l| speaks(l)).map(|l| (e.file.as_str(), l.as_str())))
        .collect();
    let (file, line) = hits.iter().find(|(_, l)| !brings_in(l)).or_else(|| hits.first())?;
    let at = line.char_indices().nth(1).map_or(line.len(), |(i, _)| i);
    let (mark, rest) = line.split_at(at);
    let sign = sign_at(rest);
    Some((hits.len(), Found { id: entry.id.clone(), file: (*file).to_owned(), line: format!("{mark}{}", quoted(rest, sign)) }))
}

/// The part of a long line around the place that gave the lesson away.
fn quoted(line: &str, at: usize) -> String {
    let before = line[..at].chars().count();
    let all = line.chars().count();
    if all <= QUOTED {
        return line.trim().to_owned();
    }
    let from = if before > QUOTED / 2 { before - QUOTED / 4 } else { 0 };
    let part: String = line.chars().skip(from).take(QUOTED).collect();
    let (start, end) = (if from > 0 { "… " } else { "" }, if from + QUOTED < all { " …" } else { "" });
    format!("{start}{}{end}", part.trim())
}

/// The words of the lessons that were found.
#[must_use]
pub fn teach(found: &[Found], language: Language) -> Vec<Lesson> {
    let book = book();
    let level = |told: &Told| Level { text: told.text.say(language), read: told.read.clone(), link: told.link.clone() };
    found
        .iter()
        .filter_map(|f| {
            let entry = book.iter().find(|e| e.id == f.id)?;
            Some(Lesson {
                kind: entry.kind,
                name: entry.name.say(language),
                what: entry.what.say(language),
                file: f.file.clone(),
                line: f.line.clone(),
                levels: [&entry.junior, &entry.medior, &entry.senior, &entry.staff].map(level).to_vec(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn changed(file: &str, lines: &[&str]) -> Excerpt {
        Excerpt { file: file.into(), lines: lines.iter().map(|l| (*l).to_owned()).collect() }
    }

    fn ids(found: &[Found]) -> Vec<&str> {
        found.iter().map(|f| f.id.as_str()).collect()
    }

    #[test]
    fn the_book_opens_and_every_rule_in_it_works() {
        let book = toml::from_str::<Book>(include_str!("lessons.toml")).unwrap().lesson;
        assert_eq!(book.iter().map(|e| &e.id).collect::<BTreeSet<_>>().len(), book.len());
        assert_eq!(book.iter().filter(|e| e.otherwise).count(), 1);
        for entry in &book {
            for rule in [&entry.files, &entry.line].into_iter().flatten() {
                Regex::new(rule).unwrap();
            }
            let ruled = entry.files.is_some() || entry.line.is_some() || entry.otherwise;
            assert!(ruled || entry.pattern.as_deref().and_then(patterns::sign).is_some(), "{} is never found", entry.id);
            for told in [&entry.junior, &entry.medior, &entry.senior, &entry.staff] {
                assert!(told.link.starts_with("https://") && told.text.en != told.text.nl, "{}", entry.id);
            }
        }
    }

    #[test]
    fn a_change_teaches_its_pattern_then_its_technologies_then_its_tests() {
        let code = [
            changed("web/dom.js", &["+  document.querySelector('#note').focus();", "+const typed = document.forms;"]),
            changed(
                "web/status.js",
                &["+import { keepTyped } from './dom.js';", "-  render(page);", "+  render(page, { keepTyped: true });"],
            ),
            changed(".github/workflows/ci.yml", &["+  runs-on: ubuntu-latest"]),
        ];
        let tests = [changed("proof/note.spec.js", &["+import { test } from '@playwright/test';"])];
        let found = recognise(&code, &tests);
        assert_eq!(ids(&found), ["keep-what-was-typed", "dom", "github-actions", "browser-tests"]);
        assert_eq!((found[0].file.as_str(), found[0].line.as_str()), ("web/status.js", "+render(page, { keepTyped: true });"));
    }

    #[test]
    fn a_long_line_is_quoted_around_the_place_that_matters() {
        let line = format!("+render({}, {{ keepTyped: true }});", "é".repeat(400));
        let found = recognise(&[changed("web/status.js", &[&line])], &[]);
        assert!(found[0].line.starts_with("+… é") && found[0].line.contains("keepTyped: true"), "{}", found[0].line);
    }

    #[test]
    fn unchanged_lines_teach_nothing_and_a_page_is_never_without_a_lesson() {
        let found = recognise(&[changed("a.txt", &[" document.title", "+hello there"])], &[]);
        assert_eq!(ids(&found), ["reading-a-change"]);
        assert_eq!(teach(&found, Language::Nl)[0].levels.len(), 4);
    }
}
