---
status: accepted
date: 2026-12-30
decision-makers: Ryan Grippeling
---

# changeproof lives on GitHub, under MIT

## Context and Problem Statement

Webgrip repositories usually lead on Forgejo. changeproof is meant for anyone's merge requests, and most of
its prior art is open source on GitHub.

## Considered Options

- GitHub, public, MIT, with GitHub Actions
- Forgejo-leading with a GitHub mirror

## Decision Outcome

Chosen option: GitHub, public, under MIT, with GitHub Actions for the gates and releases, as the owner
decided on 2026-12-30. Publishing proof to Forgejo merge requests ([0007](0007-one-comment-forgejo-first.md))
is a separate question and stays first.

### Consequences

- Good: anyone can use, read and contribute; CI runs where the code is.
- Bad: Webgrip's own Forgejo runners and images are not used; the actions are pinned to commits instead.
- Bad: only shared agent-instructions collections may be pinned, because the repository is public.

### Confirmation

`.github/workflows/ci.yml` runs the gates on every pull request and push to `main`; `LICENSE` is MIT.
