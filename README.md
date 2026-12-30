# changeproof

Evidence for a merge request that a reviewer can watch: what the application did before, what it does now,
and which test proves each change. Made by a program from the merge request's own tests, on every push,
for every surface an application has: screens, behaviour, command line, HTTP API, unit and regression tests.

No language model runs. The same commit gives the same verdicts.

- [Plan](docs/plan.md): what it makes, the surfaces, the milestones
- [Architecture](docs/concepts/architecture.md): the adapter contract and the verdicts
- [Decisions](docs/adrs/README.md)
- [Prior art](docs/research/2026-12-30-mr-video-proof-landscape.md)

Status: M0, the repository and the core. Nothing to install yet.

## Develop

```sh
mise run setup
mise run verify     # fmt, clippy with warnings denied, tests, cargo-deny
```
