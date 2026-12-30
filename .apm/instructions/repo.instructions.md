---
description: What every session in changeproof must know
---

# changeproof

changeproof turns a merge request into evidence a reviewer can watch, from the merge request's own tests,
without a language model. Start at [docs/index.md](docs/index.md); the plan and milestones are in [docs/plan.md](docs/plan.md).

- Logic that decides (verdicts, criteria, the report, the guard, the composition plan) lives in `crates/changeproof-core` and is tested there without any external tool. Adapters, ffmpeg and publishers live in `crates/changeproof-cli`.
- Adapters report what happened; they never decide what a change shows.
- Nothing may make the same commit pair give a different verdict: no sleeps, no clocks, no randomness, no network beyond the application under test.
- `evidence.json` is versioned: a change to its shape bumps `EVIDENCE_VERSION` and its golden files in the same commit.
- A change to a gate (what makes `changeproof` exit 1) lands with a test that fails without it.
- Fixtures use invented data only.
- Run `mise run verify` before a commit. Decisions go in `docs/adrs/` (MADR 4.0); only the owner accepts one.
