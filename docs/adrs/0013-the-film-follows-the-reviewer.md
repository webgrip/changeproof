---
status: superseded by 0014
date: 2026-12-30
decision-makers: Ryan Grippeling
supersedes: "0011"
---

# The film follows the reviewer: problem, criteria, chapters, cut waiting

## Context and Problem Statement

ADR-0011 gave the film cards, colour and a start per criterion. On a real pull request (unfold#826) the
owner found it far too long (78 seconds for two criteria), unclear about what happens on screen and why
that is good, and silent about the acceptance criteria, the ticket and its context. It played every test
in full on both sides, loading and timeouts included. [Research on twelve published video
skills and Playwright's own](../research/2026-12-30-what-makes-a-change-film-clear.md) agrees on what fixes that.

## Considered Options

- A film that follows the reviewer: the problem, a rail with the criteria, one chapter per criterion, the
  old code only where it fails, the new code step by step, waiting cut
- Keep ADR-0011's film and speed it up
- A hand-written storyboard per merge request

## Decision Outcome

Chosen option: a film that follows the reviewer, planned from the evidence alone.

- **1920×1080**: a header with the change's title, the stage with the recording, a caption band under it,
  and a rail on the right with the ticket, the problem and every criterion, open, shown or failed.
- **Opening**: the problem in one sentence, in the stage, for as long as it takes to read.
- **A chapter per criterion with a recording**: the old code from the step before the failing one, with
  the failure in words ("Expected €42.50, the page showed €30.00"), only when that failure was not shown
  already; then the new code, every step with its caption, ending on the step that proves the criterion.
- **Time follows the reader**: each step stays at least 1.5 seconds or its words at 2.7 a second, and at
  most 0.8 seconds longer; a longer step is sped up and says so ("▶▶ 3× faster", "▶▶ 4 s wait, sped up").
  Everything before the first step is cut.
- **What happens is visible**: Playwright's cursor and click point are switched on in the recording, and
  both sides of a chapter are cut to the area of the screen that changes.
- **Close**: how many criteria were shown, what the old code did, how many other tests still pass.
- No code card and no separate screen card: the merge request shows the code, and the comment shows the
  screens.
- The package gets `film-sheet.png`, one still per beat, and the run says the film's length; past a
  minute it warns.

A hand-written storyboard tells a better story, but it is a second script beside the tests that can say
something the tests never checked; ADR-0001 keeps the tests as the script. Speeding the old film up would
speed the reading up too.

### Consequences

- Good: two criteria take about half a minute, and every second says what it shows.
- Good: the criteria and the ticket are on screen the whole time.
- Bad: a step's time in the recording is measured, so a cut can be a fraction of a second off; the
  sheet of stills shows it.
- Bad: a criterion proven only by a unit test has no chapter; it is ticked in the rail and named at
  the close.

### Confirmation

The film unit tests check the beats, the time of every piece, the speed labels, the deduplicated failures
and the rail. The trial on unfold#826 is judged on its sheet of stills and its length.
