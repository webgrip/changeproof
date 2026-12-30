---
status: proposed
date: 2026-12-30
decision-makers: Ryan Grippeling
---

# One comment per merge request, Forgejo first

## Context and Problem Statement

Webgrip's repositories lead on Forgejo; the prior art posts only to GitHub.

## Considered Options

- One publisher interface; Forgejo first, then GitLab and GitHub; one comment, found by a marker and updated
- A new comment per push
- Only CI artifacts

## Decision Outcome

Chosen option: one comment per merge request: reviewers see the current proof, and the history is in the comment's edits.

### Consequences

- Good: no comment noise; works for fork merge requests when the publisher runs in a trusted job.
- Bad: three forge APIs to keep working.

### Confirmation

An integration test against a fake forge (httptest) asserts that a second push edits the same comment.
