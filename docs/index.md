# changeproof

Evidence for a merge request that a reviewer can watch, made by a program from the merge request's own
tests: before, after, and the proof of each acceptance criterion.

| Read | For |
| --- | --- |
| [Plan](plan.md) | what it makes, which surfaces, the milestones and open questions |
| [Architecture](concepts/architecture.md) | crates, the adapter contract, verdicts, composition |
| [Prove a command-line change](how-to/prove-a-cli-change.md) | a tape and a regression test, start to finish |
| [Try it on an existing merge request](how-to/try-on-an-existing-merge-request.md) | `--config`, without changing the merge request |
| [Trial on ploeg#719](research/2026-12-30-trial-on-ploeg-pr-719.md) | a real merge request, the benchmark, what it found |
| [Trials on three Ploeg fixes](research/2026-12-30-trials-on-three-ploeg-fixes.md) | #722, #715, #708: verdicts, times, what broke |
| [changeproof.toml](reference/proof-config.md) | the configuration a project adds |
| [Command line](reference/cli.md) | `run`, `report`, `guard`, exit codes and the package |
| [Contribute](how-to/contribute.md) | tasks, gates, commits |
| [Decisions](adrs/README.md) | why it is built this way |
| [Prior art](research/2026-12-30-mr-video-proof-landscape.md) | what exists and what we add |
