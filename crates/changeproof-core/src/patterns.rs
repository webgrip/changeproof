use regex::Regex;
use serde::Serialize;

use crate::config::Language;
use crate::film::Excerpt;

/// A piece of text in every language the film speaks.
struct Both {
    en: &'static str,
    nl: &'static str,
}

impl Both {
    fn say(&self, language: Language) -> String {
        match language {
            Language::En => self.en,
            Language::Nl => self.nl,
        }
        .to_owned()
    }
}

/// A line of the diff that gives a pattern away, and what a reader should know about that line.
struct Sign {
    /// `+` for a line the change adds, `-` for one it takes away.
    side: char,
    line: &'static str,
    note: Both,
}

struct Known {
    id: &'static str,
    /// The first sign must be in the diff; the others only add notes.
    signs: &'static [Sign],
    name: Both,
    means: Both,
    fix: Both,
    meet: &'static [Both],
    care: Both,
    read: &'static str,
    link: &'static str,
}

/// The patterns a rule can recognise in a diff. The words are written once, here; without a match the film
/// leaves the lesson out.
const KNOWN: &[Known] = &[
    Known {
        id: "idempotency",
        signs: &[
            Sign {
                side: '+',
                line: r"(?i)idempotency[-_]?key",
                note: Both { en: "The key goes along with the request.", nl: "De sleutel gaat mee met het verzoek." },
            },
            Sign {
                side: '+',
                line: r"(?i)\.(has|contains_key|containsKey|exists)\(\s*&?key",
                note: Both {
                    en: "Key seen before? Give the same answer and make nothing new.",
                    nl: "Sleutel al gezien? Geef hetzelfde antwoord, en maak niets nieuws.",
                },
            },
            Sign {
                side: '+',
                line: r"(?i)\.(set|insert|put|save)\(\s*key",
                note: Both { en: "A new key: remember its answer.", nl: "Een nieuwe sleutel: onthoud het antwoord." },
            },
        ],
        name: Both { en: "Idempotency", nl: "Idempotentie" },
        means: Both {
            en: "The same request, however often it comes, takes effect once.",
            nl: "Hetzelfde verzoek, hoe vaak ook, heeft één keer effect.",
        },
        fix: Both {
            en: "Each action gets a key, and that key goes with every request.",
            nl: "Elke actie krijgt een sleutel, en die gaat met elk verzoek mee.",
        },
        meet: &[
            Both { en: "Payments", nl: "Betalingen" },
            Both { en: "Webhooks", nl: "Webhooks" },
            Both { en: "Queues", nl: "Wachtrijen" },
            Both { en: "Automatic retries", nl: "Opnieuw proberen" },
        ],
        care: Both {
            en: "Check where the keys are kept: keys in memory are gone after a restart.",
            nl: "Kijk waar de sleutels staan: sleutels in het geheugen zijn weg na een herstart.",
        },
        read: "MDN: Idempotency-Key",
        link: "https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Idempotency-Key",
    },
    Known {
        id: "off-by-one",
        signs: &[Sign {
            side: '-',
            line: r"\.slice\(0,\s*-1\)|\[\s*:\s*-1\s*\]",
            note: Both { en: "This leaves the last one out.", nl: "Dit laat de laatste weg." },
        }],
        name: Both { en: "Off-by-one error", nl: "Off-by-one-fout" },
        means: Both {
            en: "A count or a range that stops one too early or too late.",
            nl: "Een telling of reeks die één te vroeg of te laat stopt.",
        },
        fix: Both { en: "The code now uses the whole list.", nl: "De code gebruikt nu de hele lijst." },
        meet: &[
            Both { en: "Totals", nl: "Totalen" },
            Both { en: "Page numbers", nl: "Paginanummers" },
            Both { en: "Date ranges", nl: "Periodes" },
            Both { en: "Loops", nl: "Lussen" },
        ],
        care: Both {
            en: "Test the edges: an empty list, one item, and the last item.",
            nl: "Test de randen: een lege lijst, één regel, en de laatste regel.",
        },
        read: "Wikipedia: Off-by-one error",
        link: "https://en.wikipedia.org/wiki/Off-by-one_error",
    },
    Known {
        id: "keep-what-was-typed",
        signs: &[
            Sign {
                side: '+',
                line: r"(?i)\b((keep|preserve|restore|retain|clear)_?(typed|drafts?)|(keep|preserve|restore|retain)_?(folds|focus|scroll|selection|input))",
                note: Both {
                    en: "Here the code decides what happens to what a person typed or opened.",
                    nl: "Hier beslist de code wat er gebeurt met wat iemand typte of opende.",
                },
            },
            Sign {
                side: '+',
                line: r"\b(defaultValue|defaultSelected|drawnValue)\b",
                note: Both {
                    en: "The value the page drew, apart from what a person made of it.",
                    nl: "De waarde die de pagina tekende, los van wat iemand ervan maakte.",
                },
            },
        ],
        name: Both { en: "Keep state on a redraw", nl: "Toestand bewaren" },
        means: Both {
            en: "A page that draws itself again keeps what a person typed.",
            nl: "Een pagina die opnieuw tekent, bewaart wat iemand typte.",
        },
        fix: Both {
            en: "What a person did is remembered first, and put back after drawing.",
            nl: "Wat iemand deed wordt eerst onthouden, en na het tekenen teruggezet.",
        },
        meet: &[
            Both { en: "Live dashboards", nl: "Live dashboards" },
            Both { en: "Chat", nl: "Chat" },
            Both { en: "Long forms", nl: "Lange formulieren" },
            Both { en: "Auto-refresh", nl: "Automatisch verversen" },
        ],
        care: Both {
            en: "Check that the field does become empty once the form is sent.",
            nl: "Kijk of het veld wel leeg wordt als het formulier is verstuurd.",
        },
        read: "React: Preserving and Resetting State",
        link: "https://react.dev/learn/preserving-and-resetting-state",
    },
];

/// A pattern found in the change, in the film's language.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Pattern {
    pub name: String,
    pub means: String,
    pub fix: String,
    pub meet: Vec<String>,
    pub care: String,
    pub read: String,
    pub link: String,
    #[serde(skip)]
    pub notes: Vec<Note>,
}

/// What to know about one line of one excerpt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Note {
    #[serde(skip)]
    pub excerpt: usize,
    pub row: usize,
    pub text: String,
}

/// The side and the line that give the pattern called `id` away.
#[must_use]
pub fn sign(id: &str) -> Option<(char, &'static str)> {
    KNOWN.iter().find(|known| known.id == id)?.signs.first().map(|sign| (sign.side, sign.line))
}

/// The first known pattern whose sign is in the changed lines.
#[must_use]
pub fn recognise(code: &[Excerpt], language: Language) -> Option<Pattern> {
    KNOWN.iter().find_map(|known| {
        place(known.signs.first()?, code, language)?;
        Some(told(known, code, language))
    })
}

/// The pattern called `id`, found elsewhere in the change than in the lines the film shows.
#[must_use]
pub fn called(id: &str, code: &[Excerpt], language: Language) -> Option<Pattern> {
    KNOWN.iter().find(|known| known.id == id).map(|known| told(known, code, language))
}

fn told(known: &Known, code: &[Excerpt], language: Language) -> Pattern {
    Pattern {
        name: known.name.say(language),
        means: known.means.say(language),
        fix: known.fix.say(language),
        meet: known.meet.iter().map(|m| m.say(language)).collect(),
        care: known.care.say(language),
        read: known.read.to_owned(),
        link: known.link.to_owned(),
        notes: known.signs.iter().filter_map(|sign| place(sign, code, language)).collect(),
    }
}

fn place(sign: &Sign, code: &[Excerpt], language: Language) -> Option<Note> {
    let line = Regex::new(sign.line).ok()?;
    code.iter().enumerate().find_map(|(excerpt, e)| {
        let row = e.lines.iter().position(|l| l.strip_prefix(sign.side).is_some_and(|rest| line.is_match(rest)))?;
        Some(Note { excerpt, row, text: sign.note.say(language) })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn excerpt(lines: &[&str]) -> Excerpt {
        Excerpt { file: "src/a.js".into(), lines: lines.iter().map(|l| (*l).to_owned()).collect() }
    }

    #[test]
    fn a_pattern_is_named_only_when_its_sign_is_in_a_changed_line() {
        let fixed =
            [excerpt(&[" function total(prices) {", "-  return prices.slice(0, -1).reduce(sum, 0);", "+  return prices.reduce(sum, 0);"])];
        let found = recognise(&fixed, Language::En).unwrap();
        assert_eq!((found.name.as_str(), found.notes[0].row), ("Off-by-one error", 1));
        assert_eq!(recognise(&[excerpt(&["   prices.slice(0, -1)", "+  other()"])], Language::En), None);
        assert_eq!(recognise(&[excerpt(&["+  return prices.slice(0, -1);"])], Language::En), None);
    }

    #[test]
    fn every_sign_that_is_there_gets_a_note_on_its_own_line() {
        let code = [
            excerpt(&["+const answered = new Map();", "+  if (answered.has(key)) return answered.get(key);"]),
            excerpt(&["+    await fetch('/orders', { headers: { 'Idempotency-Key': key } });"]),
        ];
        let found = recognise(&code, Language::Nl).unwrap();
        assert_eq!(found.name, "Idempotentie");
        assert_eq!(found.notes.iter().map(|n| (n.excerpt, n.row)).collect::<Vec<_>>(), [(1, 0), (0, 1)]);
    }

    #[test]
    fn every_sign_is_a_valid_expression() {
        for sign in KNOWN.iter().flat_map(|k| k.signs) {
            Regex::new(sign.line).unwrap();
        }
    }
}
