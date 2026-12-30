---
status: proposed
date: 2026-12-30
decision-makers: Ryan Grippeling
---

# A Rust core; each surface's own tool does the driving

## Context and Problem Statement

The tool must be fast, run in any CI image, and use the tools teams already use for each surface.

## Considered Options

- A Rust core and CLI that call Playwright, VHS, Hurl, test runners and ffmpeg as processes
- A Node.js tool built around Playwright
- Reimplement drivers in Rust

## Decision Outcome

Chosen option: a Rust core with process adapters: one static binary, and each surface keeps its own best tool.

### Consequences

- Good: one binary to install; the logic is testable without any of the tools.
- Bad: the web adapter needs Node.js and a browser in the image.

### Confirmation

`cargo test` covers the core without Node.js, a browser or ffmpeg installed.
