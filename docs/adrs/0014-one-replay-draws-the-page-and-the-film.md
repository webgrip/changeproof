---
status: accepted
date: 2026-12-31
decision-makers: Ryan Grippeling
supersedes: "0013"
---

# One replay draws the page and the film

## Context and Problem Statement

ADR-0013's film shows a recording with captions under it. The owner compared it with a film made by hand
for the same kind of change and chose the other one: text at the top, the cause, the code with notes, the
pattern a reader can take along, a voice, and a page to operate next to the film. Made by hand, that costs
hours per change and can say something the tests never checked. Which part can a program make from the
tests alone?

## Considered Options

- Keep the page's own changes during the test (a replay), and draw both the page and the film from it
- Keep the video recording and lay the new form over it with ffmpeg
- A storyboard per change, written by a person or a model, drawn by a separate video program

## Decision Outcome

Chosen option: one replay for both, because the picture stays sharp at any zoom, every click and request
has an exact time, and the page and the film cannot tell two stories.

- **Recording**: rrweb runs in the page during the project's own Playwright tests and keeps every change of
  the page, every click and every request with its answer. The video recording stays, for a project whose
  page rrweb cannot follow.
- **Story**: a pure function of the evidence, the replays, the diff and the description. The problem on the
  old code, the requests that differ, the changed code, each criterion on the new code, the pattern, the
  result. Text sits at the top, and the lowest tenth stays empty for a player's controls.
- **Words**: criteria, steps and the problem are the author's. The rest are fixed sentences in English or
  Dutch. A pattern comes from a fixed list and needs a rule that matches the diff; without a match the
  film has no lesson. No model runs, so ADR-0001 holds.
- **Page**: `proof.html`, one file that asks nothing from the network: play, step through, open a request,
  put the old and the new run next to each other.
- **Film**: `proof.mp4`, drawn frame by frame from that page by the Chromium that ran the tests. ffmpeg
  encodes it.
- **Voice**: off by default. A project names a command that turns a sentence into a WAV file, and the film
  waits for each sentence.
- **Without a replay** (a terminal, unit tests or an API only) ADR-0006's ffmpeg film stays as it was.

Laying the form over a video keeps one tool less, but zooming blurs, and a click or a request has to be
guessed from the picture. A storyboard per change tells the best story and is a second script beside the
tests, which ADR-0001 rules out.

### Consequences

- Good: a reviewer can stop, look at an answer and compare, instead of only watching.
- Good: the same story file can be drawn again without running a test.
- Bad: this takes back part of ADR-0006, which chose ffmpeg over a browser as renderer; it needs Chromium,
  which a web proof already has.
- Bad: drawing takes about a second for each second of film on a four-core machine.
- Bad: a replay holds the text and the answers of the page. `[web] mask` keeps parts out, and the guard
  reads the replays too.
- Bad: a canvas, a video or a frame from another site does not replay.

### Confirmation

Unit tests check the order of the scenes, that every verdict falls inside its scene, the time a spoken
sentence gets and that the same run tells the same story. The end-to-end test on the shop fixture checks
the page, the replays, the pattern and the film's length.
