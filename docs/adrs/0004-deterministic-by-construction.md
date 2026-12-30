---
status: proposed
date: 2026-12-30
decision-makers: Ryan Grippeling
---

# Deterministic by construction

## Context and Problem Statement

Evidence that changes between runs of the same commit is not evidence.

## Considered Options

- Pin every tool, fix every source of variation (clock, viewport, fonts, locale, data, waits), hash every output
- Accept variation and rely on retries

## Decision Outcome

Chosen option: by construction: verdicts and texts must be identical for the same commit pair; the video should be byte-identical, and any measured difference is recorded in the manifest.

### Consequences

- Good: a re-run proves the same thing; caching by hash becomes possible.
- Bad: applications with their own randomness or time need a hook to fix it, and the setup asks more of a project.

### Confirmation

CI renders the e2e package twice and compares `manifest.json`.
