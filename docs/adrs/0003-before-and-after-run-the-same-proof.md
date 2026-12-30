---
status: proposed
date: 2026-12-30
decision-makers: Ryan Grippeling
---

# Before and after run the same proof against base and head

## Context and Problem Statement

A reviewer needs to see the difference, and a proof that passes on both sides shows nothing changed.

## Considered Options

- Run the same proof against the base commit and the head commit, in two worktrees with the same invented data
- Record only the head
- Compare against a stored baseline from the default branch

## Decision Outcome

Chosen option: the same proof on both commits: the difference is measured, not claimed, and a test that also passes on base is reported as still holding.

### Consequences

- Good: "shown" means base failed or differed and head passed, in that run.
- Bad: two application instances per run, so a job takes longer and needs twice the memory.

### Confirmation

The gate tests include a proof that passes on both sides; it must be reported as `still holds`, never as `shown`.
