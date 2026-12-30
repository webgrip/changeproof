# changeproof.toml

At the root of the repository, read from the head commit. Unknown keys are refused, so a typo fails
the run instead of being ignored.

## Available now

```toml
[cli]
build = "cargo build --release"     # optional: run in each side's worktree before its tapes
proofs = [
  { tape = "proof/cli/total.tape", criterion = "The total includes every price" },
]

[unit]
command = "python3 -m pytest -q --junitxml=.changeproof-junit.xml tests"
report = ".changeproof-junit.xml"   # the JUnit XML the command writes, relative to the worktree
from_head = ["tests"]               # taken from the head commit into the base worktree first
criteria = { "tests.test_total::test_total_includes_every_price" = "The total includes every price" }

[guard]
deny = ["@real-customer.example"]   # text that must never appear in the package
```

| Key | Meaning |
| --- | --- |
| `cli.proofs[].tape` | a VHS tape in the head commit; it runs against both sides |
| `cli.proofs[].criterion` | the acceptance criterion the tape proves, in the merge request's words |
| `unit.command` | the project's own test command; its exit code is ignored, the report counts |
| `unit.from_head` | files or folders the merge request adds or changes for its proof, such as tests; copying them into the base worktree makes a new regression test run against the old code, where it must fail |
| `unit.criteria` | a test's id (`classname::name`) to its criterion; without it, the test's name is read as the criterion |
| `guard.deny` | compared without case against every text in the package |

## Later milestones

`[web]` (Playwright), `[api]` (Hurl), `[visual]` (odiff), `[behaviour]` (Gherkin), `[app]` (how to start
and seed a side) and `[publish]` (the forge) are planned; see the [plan](../plan.md).

## Acceptance criteria

`--description` gives changeproof the merge request's description. Every list item under a heading named
`Acceptance criteria`, `Done when` or `Acceptatiecriteria` is a criterion. A proof matches a criterion when
its criterion is the same text, after trimming; a criterion without a match is listed as without proof.
