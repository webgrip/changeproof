# changeproof

Evidence for a merge request that a reviewer can watch: what the application did before, what it does now,
and which test proves each change. Made by a program from the merge request's own tests, on every push,
for every surface an application has: screens, behaviour, command line, HTTP API, unit and regression tests.

No language model runs. The same commit gives the same verdicts.

- [Plan](docs/plan.md): what it makes, the surfaces, the milestones
- [Architecture](docs/concepts/architecture.md): the adapter contract and the verdicts
- [Decisions](docs/adrs/README.md)
- [Prior art](docs/research/2026-12-30-mr-video-proof-landscape.md)

`changeproof run` proves changes in the browser (Playwright, Gherkin), on the command line (VHS), in an HTTP API (Hurl) and in unit tests (JUnit), before and after, and `changeproof publish` puts the result on the merge request. A change on a screen also gets a page to operate and a film. Start with [Prove a web change](docs/how-to/prove-a-web-change.md) or [Prove a command-line change](docs/how-to/prove-a-cli-change.md).

The page carries [rrweb](https://github.com/rrweb-io/rrweb) (MIT) and the fonts Bricolage Grotesque and JetBrains Mono (OFL 1.1); their licences are next to them in `crates/changeproof-cli/src/assets`.

```sh
cargo install --git https://github.com/webgrip/changeproof changeproof-cli
changeproof run --base origin/main --description mr.md
```

## Develop

```sh
mise run setup
mise run verify     # fmt, clippy with warnings denied, tests, cargo-deny
```
