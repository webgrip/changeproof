# changeproof.toml

At the root of the repository, read from the head commit. Unknown keys are refused, so a typo fails
the run instead of being ignored.

## Available now

```toml
[cli]
build = "cargo build --release"     # optional: run in each side's worktree before its tapes
mask = ['\d+\.\d+s']                # optional: output that changes on every run, such as a duration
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
| `cli.mask` | patterns blanked in the screen before two runs are compared, for output such as durations or dates |
| `unit.command` | the project's own test command; its exit code is ignored, the report counts |
| `unit.from_head` | paths, or patterns such as `**/*_test.go` over the files the merge request changes, taken into the base worktree, so a new regression test also runs against the old code, where it must fail. When a suite does not build that way, because the new tests need new code, the old code's own tests run too: existing tests compare fairly and the new ones count as new |
| `unit.criteria` | a test's id (`classname::name`) to its criterion; a subtest (`Name/case`) proves what its parent proves; without a mapping, the test's name is read as the criterion |
| `guard.deny` | compared without case against every text in the package |

## Later milestones

`[web]` (Playwright), `[api]` (Hurl), `[visual]` (odiff), `[behaviour]` (Gherkin), `[app]` (how to start
and seed a side) and `[publish]` (the forge) are planned; see the [plan](../plan.md).

## Acceptance criteria

`--description` gives changeproof the merge request's description. A criterion is every list item under a
heading named `Acceptance criteria`, `Done when` or `Acceptatiecriteria`, and the first cell of every row of
a table whose first column has one of those names. A proof matches a criterion when the words are the
same; markup, case, spacing and a link's address do not count. A criterion without a match is listed as
without proof.
