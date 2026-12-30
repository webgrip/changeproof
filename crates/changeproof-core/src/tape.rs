use regex::Regex;
use sha2::{Digest, Sha256};

use crate::evidence::Outcome;

const DEFAULT_TYPING: f64 = 0.05;
const DEFAULT_WAIT: f64 = 2.0;
/// A line that holds only VHS's shell prompt: the command finished, whatever it printed.
const PROMPT_BACK: &str = r"(?m:^>\s*$)";

/// A VHS tape made ready to record both sides, and what it expects to see.
///
/// VHS stops without a video when a `Wait` never matches, and the side before the change is exactly
/// where an expectation must be allowed to fail. So every `Wait /pattern/` waits for the pattern or for
/// the shell prompt to come back, whichever comes first, and changeproof checks the pattern afterwards
/// against the screen text VHS wrote.
#[derive(Debug, Clone, PartialEq)]
pub struct Recording {
    pub tape: String,
    pub steps: Vec<TapeStep>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapeStep {
    pub text: String,
    pub start: f64,
    pub end: f64,
    pub expect: Option<String>,
}

/// Rewrites a tape to write `video` and `screen` (the text dump), without the tape's own outputs.
pub fn rewrite(tape: &str, video: &str, screen: &str) -> Result<Recording, String> {
    let mut out = vec![format!("Output \"{video}\""), format!("Output \"{screen}\"")];
    let mut steps = Vec::new();
    let mut clock = 0.0;
    let mut typing = DEFAULT_TYPING;
    for (n, raw) in tape.lines().enumerate() {
        let line = raw.trim();
        let (command, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let (name, at) = command.split_once('@').map_or((command, None), |(c, d)| (c, Some(d)));
        let at = at.map(|d| duration(d).ok_or_else(|| format!("line {}: cannot read the duration \"{d}\"", n + 1))).transpose()?;
        match name {
            "Output" | "Screenshot" => continue,
            "Set" if rest.trim_start().starts_with("TypingSpeed") => {
                let value = rest.trim_start().trim_start_matches("TypingSpeed").trim();
                typing = duration(value).ok_or_else(|| format!("line {}: cannot read the typing speed \"{value}\"", n + 1))?;
            }
            "Type" => {
                let typed = quoted(rest).ok_or_else(|| format!("line {}: Type needs quoted text", n + 1))?;
                let end = clock + f64::from(u32::try_from(typed.chars().count()).unwrap_or(u32::MAX)) * at.unwrap_or(typing);
                steps.push(TapeStep { text: format!("$ {typed}"), start: clock, end, expect: None });
                clock = end;
            }
            "Sleep" => {
                clock += duration(rest.trim()).ok_or_else(|| format!("line {}: cannot read the duration \"{}\"", n + 1, rest.trim()))?;
            }
            "Wait" | "Wait+Screen" | "Wait+Line" => {
                let wait = at.unwrap_or(DEFAULT_WAIT);
                let ms = (wait * 1000.0).round();
                if let Some(pattern) = slashed(rest) {
                    Regex::new(pattern).map_err(|e| format!("line {}: the pattern /{pattern}/ is not valid: {e}", n + 1))?;
                    steps.push(TapeStep {
                        text: format!("shows {}", readable(pattern)),
                        start: clock,
                        end: clock + wait,
                        expect: Some(pattern.to_owned()),
                    });
                    out.push(format!("Wait+Screen@{ms}ms /(?:{pattern})|{PROMPT_BACK}/"));
                } else {
                    out.push(format!("Wait@{ms}ms"));
                }
                clock += wait;
                continue;
            }
            _ if KEYS.contains(&name) => clock += typing * count(rest),
            _ => {}
        }
        out.push(raw.to_owned());
    }
    Ok(Recording { tape: out.join("\n") + "\n", steps })
}

const KEYS: [&str; 14] =
    ["Enter", "Backspace", "Tab", "Space", "Up", "Down", "Left", "Right", "Escape", "Delete", "PageUp", "PageDown", "Ctrl+C", "Ctrl+L"];

fn count(rest: &str) -> f64 {
    rest.trim().parse::<u32>().map_or(1.0, f64::from)
}

fn duration(text: &str) -> Option<f64> {
    let text = text.trim();
    if let Some(ms) = text.strip_suffix("ms") {
        return ms.trim().parse::<f64>().ok().map(|v| v / 1000.0);
    }
    text.strip_suffix('s').unwrap_or(text).trim().parse::<f64>().ok()
}

fn quoted(text: &str) -> Option<&str> {
    let text = text.trim();
    let quote = text.chars().next().filter(|c| matches!(c, '"' | '\'' | '`'))?;
    text[1..].strip_suffix(quote)
}

/// A pattern as a reader sees it: `Total: 42\.50` reads as `Total: 42.50`.
fn readable(pattern: &str) -> String {
    let mut out = String::with_capacity(pattern.len());
    let mut chars = pattern.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' && chars.peek().is_some_and(|n| !n.is_alphanumeric()) {
            continue;
        }
        out.push(c);
    }
    out
}

fn slashed(text: &str) -> Option<&str> {
    text.trim().strip_prefix('/')?.strip_suffix('/').filter(|p| !p.is_empty())
}

/// Each step's outcome against the screen text: an expectation passes when its pattern appears.
pub fn judge(steps: &[TapeStep], screen: &str) -> Result<Vec<Outcome>, String> {
    steps
        .iter()
        .map(|s| match &s.expect {
            None => Ok(Outcome::Passed),
            Some(p) => Regex::new(p).map(|r| if r.is_match(screen) { Outcome::Passed } else { Outcome::Failed }).map_err(|e| e.to_string()),
        })
        .collect()
}

/// The last frame of a VHS text dump, with trailing spaces and empty lines removed.
#[must_use]
pub fn last_frame(screen: &str) -> String {
    let frames: Vec<&str> = screen.split('─').filter(|f| !f.trim().is_empty()).collect();
    let last = frames.last().copied().unwrap_or("");
    last.lines().map(str::trim_end).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

/// The screen with every match of the masks replaced by `…`, so output that differs on every run, such
/// as a duration, does not make two runs of one commit look different.
pub fn masked(text: &str, masks: &[String]) -> Result<String, String> {
    masks.iter().try_fold(text.to_owned(), |acc, m| {
        Regex::new(m).map(|r| r.replace_all(&acc, "…").into_owned()).map_err(|e| format!("the mask /{m}/ is not valid: {e}"))
    })
}

/// A short fingerprint of what the terminal showed at the end, to tell "passed with other output" apart.
#[must_use]
pub fn fingerprint(text: &str) -> String {
    Sha256::digest(text.as_bytes()).iter().take(8).fold(String::new(), |mut hex, b| {
        use std::fmt::Write as _;
        let _ = write!(hex, "{b:02x}");
        hex
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TAPE: &str = r#"Output demo.gif
Set Shell bash
Set TypingSpeed 100ms
Type "total 10 20"
Enter
Wait+Screen@3s /Total: 30/
Sleep 1s
Screenshot shot.png
"#;

    #[test]
    fn outputs_are_replaced_and_a_wait_also_ends_when_the_prompt_returns() {
        let r = rewrite(TAPE, "/out/a.mp4", "/out/a.txt").unwrap();
        assert_eq!(
            r.tape,
            "Output \"/out/a.mp4\"\nOutput \"/out/a.txt\"\nSet Shell bash\nSet TypingSpeed 100ms\nType \"total 10 20\"\nEnter\nWait+Screen@3000ms /(?:Total: 30)|(?m:^>\\s*$)/\nSleep 1s\n"
        );
        let summary: Vec<(&str, f64, f64, Option<&str>)> = r
            .steps
            .iter()
            .map(|s| (s.text.as_str(), (s.start * 10.0).round() / 10.0, (s.end * 10.0).round() / 10.0, s.expect.as_deref()))
            .collect();
        assert_eq!(summary, [("$ total 10 20", 0.0, 1.1, None), ("shows Total: 30", 1.2, 4.2, Some("Total: 30"))]);
    }

    #[test]
    fn a_caption_shows_the_pattern_without_its_escapes() {
        let r = rewrite("Wait /Total: 42\\.50 \\(incl\\)/", "v", "t").unwrap();
        assert_eq!(r.steps[0].text, "shows Total: 42.50 (incl)");
        assert_eq!(r.steps[0].expect.as_deref(), Some("Total: 42\\.50 \\(incl\\)"));
        assert_eq!(readable("\\d+ items"), "\\d+ items");
    }

    #[test]
    fn a_bad_pattern_or_duration_names_its_line() {
        assert_eq!(rewrite("Wait /(/", "v", "t").unwrap_err().split(':').next(), Some("line 1"));
        assert!(rewrite("Type", "v", "t").unwrap_err().contains("line 1: Type needs quoted text"));
        assert!(rewrite("Sleep soon", "v", "t").unwrap_err().contains("soon"));
    }

    #[test]
    fn expectations_are_judged_against_the_whole_screen_text() {
        let r = rewrite(TAPE, "v", "t").unwrap();
        assert_eq!(judge(&r.steps, "> total 10 20\nTotal: 30\n").unwrap(), [Outcome::Passed, Outcome::Passed]);
        assert_eq!(judge(&r.steps, "> total 10 20\nTotal: 10\n").unwrap(), [Outcome::Passed, Outcome::Failed]);
    }

    #[test]
    fn a_mask_hides_what_changes_on_every_run() {
        let masks = vec![r"\d+\.\d+s".to_owned()];
        assert_eq!(masked("ok  pkg  0.007s", &masks).unwrap(), masked("ok  pkg  0.006s", &masks).unwrap());
        assert!(masked("x", &["(".to_owned()]).is_err());
    }

    #[test]
    fn the_last_frame_is_what_the_terminal_showed_at_the_end() {
        let dump = "> echo a\n\n────────────\n> echo a\na   \n>\n\n────────────\n";
        assert_eq!(last_frame(dump), "> echo a\na\n>");
        assert_eq!(fingerprint("x"), fingerprint("x"));
        assert_ne!(fingerprint("x"), fingerprint("y"));
    }
}
