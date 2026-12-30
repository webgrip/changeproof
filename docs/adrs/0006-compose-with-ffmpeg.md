---
status: proposed
date: 2026-12-30
decision-makers: Ryan Grippeling
---

# Compose with ffmpeg, not with a browser renderer

## Context and Problem Statement

seekframe renders motion graphics frame by frame in a browser: about 15 minutes per minute of video on four cores. A proof per push must be ready in a few minutes.

## Considered Options

- Join the recordings with ffmpeg; cards from fixed templates; captions burned in
- Render every frame in a browser scene, as seekframe does
- Remotion or Motion Canvas

## Decision Outcome

Chosen option: ffmpeg: the recordings are already video, so composition is cutting, scaling and overlaying.

### Consequences

- Good: a package in about the length of the video, plus the test runs.
- Bad: less motion design; a polished release video can still go through seekframe.

### Confirmation

The e2e test measures composition time and fails above twice the video's length.
