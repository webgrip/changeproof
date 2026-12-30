---
status: proposed
date: 2026-12-30
decision-makers: Ryan Grippeling
---

# The merge request's own tests are the script

## Context and Problem Statement

A video that proves a change needs a script: what to open, what to do, what to check. Agents can write one per merge request, but that costs tokens every time, varies between runs, and drifts from the code.

## Considered Options

- The merge request's own tests, tagged as proof, are the script; titles are criteria, steps are captions
- A separate storyboard file per merge request (reshoot.yml, DemoHunter tours)
- An agent writes and films a storyboard per merge request

## Decision Outcome

Chosen option: the tests: they exist anyway, they fail when the change breaks, and a program can read them. No model runs when the package is made.

### Consequences

- Good: proof costs nothing extra once the test is written, and cannot drift from the code.
- Good: the same commit gives the same script.
- Bad: a team without end-to-end tests gets little until it writes some; the report says so instead of inventing proof.

### Confirmation

The CLI and web fixtures produce a package with no network access to any model API, and the e2e test asserts that every caption in `evidence.json` is a step text from the test source.
