# Architecture

```mermaid
flowchart LR
  mr[merge request<br/>base + head] --> discover
  cfg[changeproof.toml] --> discover
  discover --> prepare[prepare<br/>two worktrees, seeded data]
  prepare --> adapters
  subgraph adapters [adapters, one per surface]
    web[web · Playwright]
    cli[cli · VHS]
    api[api · Hurl]
    unit[unit · JUnit]
    visual[visual · odiff]
  end
  adapters --> evidence[evidence.json]
  evidence --> verdict
  verdict --> compose[compose · ffmpeg]
  compose --> guard
  guard --> package[.changeproof/sha]
  package --> publish[publish · Forgejo, GitLab, GitHub]
```

## Crates

| Crate | Holds | Depends on the outside world |
| --- | --- | --- |
| `changeproof-core` | the evidence model, verdicts, criterion matching, the report, the guard's rules, the composition plan | no: pure, fully unit tested |
| `changeproof-cli` | the `changeproof` command: config, worktrees, adapters, ffmpeg, publishing | yes |

Adapters and publishers start as modules in the CLI crate and move to crates of their own when a second
host needs them.

## The adapter contract

An adapter gets a side (`before` or `after`), a worktree and its slice of `changeproof.toml`. It runs the
surface's own tool and returns steps:

| Field | Meaning |
| --- | --- |
| `proof` | the proof's id: the test title, the tape's or Hurl file's path |
| `criterion` | the text a reviewer reads; for a test, its title |
| `side` | `before` or `after` |
| `steps[]` | `text` (the caption), `start` and `end` in seconds into `media`, `outcome` (`passed`, `failed`, `skipped`) and an optional `still` |
| `media` | the recording this proof produced, relative to the package |
| `outcome` | the proof's own result |
| `detail` | for a failure: the message and the step |

An adapter never decides what the change shows. It reports what happened; the core decides.

## Verdicts

Per criterion, from its proof on both sides:

| Before | After | Verdict |
| --- | --- | --- |
| failed, or a different result | passed | shown |
| passed | passed, the same | still holds |
| any | failed | broken: the job fails |
| missing (the proof is new) | passed | shown, with "new proof" |
| no proof matches the criterion | | without proof |

## Composition

The video is a fixed sequence, computed from the verdicts:

1. Title card: the merge request's title and the one-line why from its description.
2. Per criterion that is shown: before (at most 15 seconds), after with a tick per passed step.
3. The code: at most three excerpts from the diff, chosen by the proofs' own files.
4. What is around it: criteria that still hold, those without proof, what was not shown.

ffmpeg cuts, scales and joins the recordings and burns in captions from `evidence.json`. Cards are rendered
from fixed templates with fixed fonts in the repository.
