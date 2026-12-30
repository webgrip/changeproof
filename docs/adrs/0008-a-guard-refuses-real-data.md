---
status: proposed
date: 2026-12-30
decision-makers: Ryan Grippeling
---

# A guard refuses a package that shows real data or secrets

## Context and Problem Statement

A proof video travels: to colleagues, clients, chats. A screen with a real customer or a token on it is a leak.

## Considered Options

- A guard that scans every text in the package against secret patterns and a project denylist, and refuses it
- Trust the seed data
- Blur by hand

## Decision Outcome

Chosen option: the guard: nothing leaves CI until it passed.

### Consequences

- Good: a leak stops the job, not a reader.
- Bad: text inside pixels is not scanned until OCR is added; the seed must stay invented.

### Confirmation

The gate tests put a fake token and a denylisted domain in a fixture's output; both must refuse the package.
