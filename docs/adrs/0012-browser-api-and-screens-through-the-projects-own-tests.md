---
status: proposed
date: 2026-12-30
decision-makers: Ryan Grippeling
---

# Browser, API and screens prove through the project's own tests

## Context and Problem Statement

A merge request that changes what a person sees needs a film of the application, not of a terminal. The
owner asked for films that show the change working in the product, clear at a glance, and for every
surface an application has: browser, behaviour, API and how it looks. ADR-0001 says the merge request's
own tests are the script, and ADR-0004 that the evidence repeats.

## Considered Options

- Wrap the project's own Playwright config and record its tests; Hurl for HTTP; compare the last screens
- A changeproof scripting language for browser steps
- A visual testing service

## Decision Outcome

Chosen option: wrap the project's own config. changeproof writes a config that imports the project's and
turns on what a film needs (video, a final screenshot, a fixed viewport, locale and time zone, one worker,
no retries, a slowed pace) and a reporter of its own that writes each test's steps with their times. So
the project keeps its fixtures, projects and `webServer`, Gherkin through playwright-bdd needs nothing
extra, and the steps a developer already writes are the captions. Hurl files are the API proofs, because
they are plain text a reviewer reads and Hurl reports every request and answer. The screens are compared
in changeproof with a pixel threshold, and the change is framed and cut out, because a reviewer wants to
see where it changed, not a score.

### Consequences

- Good: no new language; a test that already exists becomes a proof by naming it after the criterion.
- Good: a failed step shows what the page had, from Playwright's own error.
- Bad: step times are measured, so they differ by milliseconds between runs; the verdicts, screens and
  answers do not. ADR-0004 holds for what the evidence concludes, not for these times.
- Bad: the project needs `@playwright/test` and its browser on the runner, and Hurl for the API.

### Confirmation

`fixtures/web-cart` has a bug and its fix; the end-to-end test runs it and checks each surface's row,
the steps, both API answers and the screen pictures. Unit tests cover the reporter's format, the Hurl
report, the screen comparison and the film plan.
