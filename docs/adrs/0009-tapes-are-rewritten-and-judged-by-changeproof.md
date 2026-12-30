---
status: proposed
date: 2026-12-30
decision-makers: Ryan Grippeling
---

# Tapes are rewritten for recording and judged by changeproof

## Context and Problem Statement

A VHS tape expresses an expectation with `Wait /pattern/`. When the pattern never appears, VHS stops with
"recording failed" and writes no video. The base side of a merge request is exactly where the expectation
must fail, and the reviewer needs to see that failure.

## Considered Options

- Rewrite each `Wait /pattern/` to a `Sleep` of its timeout, record, and judge the patterns against the
  screen text VHS writes
- Run each tape twice: once as written for the verdict, once without waits for the video
- Ask authors for a second kind of expectation outside the tape

## Decision Outcome

Chosen option: rewrite and judge, because one recording gives both the video and the verdict, the tape
stays an ordinary VHS tape, and fixed pauses make the timing the same on every run.

### Consequences

- Good: the failing side is filmed; the author writes one tape.
- Good: the screen text, and so the verdict, repeats exactly between runs.
- Bad: a command slower than its `Wait` timeout is judged before it finished; the timeout must cover it.
- Bad: patterns are Rust regular expressions, close to but not the same as VHS's Go syntax.

### Confirmation

The tape unit tests cover the rewrite and the judging; the end-to-end test films a failing base side and
checks that its screen text and verdict repeat between two runs.
