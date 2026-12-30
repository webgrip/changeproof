---
status: proposed
date: 2026-12-30
decision-makers: Ryan Grippeling
---

# The film reads at a glance: cards, colour and a start per criterion

## Context and Problem Statement

The first films joined two terminal recordings with a small label. A reviewer had to read the terminal
to know what changed, which side was which and whether it passed. The owner asked for films that are
clear at once: colour for what fails and passes, graphics, the terminal only where it is the right
surface, and the style of the change films Ploeg and Unfold already show (Unfold ADR-0094), which
reviewers called clear.

## Considered Options

- A planned film: a title card with every criterion and its verdict, each recording under a red or green
  bar and frame, a card with the code that changed, and a closing card with the result; cards drawn as
  pages in headless Chromium, joined by ffmpeg
- Text drawn by ffmpeg on the recordings
- Rendering every frame in a browser scene

## Decision Outcome

Chosen option: the planned film. The core plans it from the evidence and the same rows it gives Ploeg, so
the film and the report never disagree. Chromium draws each card once, which takes half a second and gives
the same picture on every run, with real typography; ffmpeg only joins pictures and recordings. Each
criterion's start time goes into `report.json`, so Unfold's button can start the film at it.

### Consequences

- Good: red is before and failing, green is after and passing, everywhere; a criterion without proof is
  grey.
- Good: a reviewer sees what changed, why, the code and the verdict without reading a terminal.
- Bad: drawing cards needs a Chromium; changeproof finds a Playwright one or takes `CHANGEPROOF_CHROME`.
- Neutral: a recording is still the surface's own; screens come with the browser surface (M2).

### Confirmation

The film unit tests check the order of segments, the colours of the bars, escaping, reading time and the
code excerpt; the trials on Ploeg merge requests are looked at frame by frame.
