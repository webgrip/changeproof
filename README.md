# changeproof

Evidence for a merge request that a reviewer can watch: what the application did before, what it does now,
and which test proves each change. Made by a program from the merge request's own tests, on every push,
for every surface an application has: screens, behaviour, command line, HTTP API, unit and regression tests.

No language model runs. The same commit gives the same verdicts.

- [Plan](docs/plan.md): what it makes, the surfaces, the milestones
- [Architecture](docs/concepts/architecture.md): the adapter contract and the verdicts
- [Decisions](docs/adrs/README.md)
- [Prior art](docs/research/2026-12-30-mr-video-proof-landscape.md)

Status: M1. `changeproof run` proves command-line changes (VHS tapes) and unit and regression tests (JUnit), before and after; see [Prove a command-line change](docs/how-to/prove-a-cli-change.md). Web, API and publishing come next.

```sh
cargo install --git https://github.com/webgrip/changeproof changeproof-cli
changeproof run --base origin/main --description mr.md
```

## Develop

```sh
mise run setup
mise run verify     # fmt, clippy with warnings denied, tests, cargo-deny
```
