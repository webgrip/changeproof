---
status: proposed
date: 2026-12-30
decision-makers: Ryan Grippeling
---

# Every surface reports into one evidence file through an adapter

## Context and Problem Statement

An application shows itself through screens, a command line, an HTTP API and tests. Each has its own tool and output. The verdict, the video and the report should not care which.

## Considered Options

- One evidence file (`evidence.json`) with proofs and steps per side; one adapter per surface writes it
- A pipeline per surface, each with its own report and video
- Only web screens

## Decision Outcome

Chosen option: one evidence file: verdicts, composition and publishing are written once, and a new surface is one adapter.

### Consequences

- Good: the core is pure and tested on JSON alone.
- Good: a reviewer gets one package per merge request, whatever it touched.
- Bad: the evidence model must stay general enough for surfaces we do not know yet; changes to it are versioned.

### Confirmation

Golden tests feed `evidence.json` from each surface's fixture into the core and compare the report; `evidence.json` carries a `version`.
