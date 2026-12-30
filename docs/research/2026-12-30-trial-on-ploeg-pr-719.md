# Trial on a real merge request: ploeg-hq/ploeg#719

Question: does changeproof prove a real merge request without changing it, how long does it take, and
does it repeat?

## The merge request

[ploeg-hq/ploeg#719](https://github.com/ploeg-hq/ploeg/pull/719) fixes Ploeg's own change-proof reader: a
criterion with a Markdown link in it got no result. It adds `TestWithReportAnswersACriterionWithALink`, which
its description says "failed before the change", and has a "Done when | Proof" table with two rows.

## Set-up, outside the merge request

`--config` with a `changeproof.toml` and a tape kept next to it, so the merge request stays as it is:

```toml
[cli]
build = "go test -count=1 -run XXX ./pkg/changeproof/ > /dev/null 2>&1; true"
mask = ['\d+\.\d+s']
proofs = [{ tape = "/path/to/go-test.tape", criterion = "A report that leaves out a link's address answers its criterion" }]

[unit]
command = "gotestsum --junitfile .cp-junit.xml -- -count=1 ./pkg/changeproof/"
report = ".cp-junit.xml"
from_head = ["**/*_test.go"]
criteria = { "github.com/ploeg-hq/ploeg/pkg/changeproof::TestWithReportAnswersACriterionWithALink" = "A report that leaves out a link's address answers its criterion" }
```

The tape types `go test -count=1 -run TestWithReportAnswersACriterionWithALink ./pkg/changeproof/` and
waits for `ok`.

## Result

| Row in the description | changeproof |
| --- | --- |
| A report that leaves out a link's address answers its criterion | shown: the test and the terminal fail before (`result = "", want "shown"`) and pass after |
| The how-to shows the form the prompt asks for | without proof: no test names it, which is true |

36 other tests of the package passed before and still pass. `report.json` follows Ploeg's
`change-proof.v1` contract.

## Benchmark

On a 4-core cloud container, VHS 2.0.1, Go 1.27.4.

| Phase | Cold (seconds) | Warm (seconds) |
| --- | --- | --- |
| Check out both commits | 0.35 | 0.34 |
| Tests before | 12.21 | 0.34 |
| Terminal before (build warm-up, VHS) | 19.91 | 7.8 |
| Tests after | 0.34 | 0.37 |
| Terminal after | 18.87 | 7.7 |
| Compose the video | 6.02 | 2.6 |
| Guard and manifest | 0.55 | 0.18 |
| **Total** | **58.3** | **19.0 to 19.4** |

Cold includes downloading Go 1.27.4 and building the package's test binary the first time. The video went
from 24.2 to 9.2 seconds once a `Wait` ends when the prompt returns, instead of always lasting its timeout.

## What repeats

After the fixes below, two warm runs give byte-identical `evidence.json`, `report.md` and `report.json`.
The recordings differ in their bytes.

## Found and fixed by this trial

| Finding | Fix |
| --- | --- |
| The criteria were in a table, not under a heading | the first column of a "Done when" table is read |
| A link in a criterion made it another criterion | matching ignores markup, case, spacing and a link's address |
| A Go subtest got a row of its own, named after the test | a subtest proves its parent's criterion |
| `go test` prints its duration, so two runs looked different | `[cli] mask` blanks such output before comparing |
| Parallel Go subtests came out in another order every run | proofs are sorted before they are written |
| A `Wait` of 8 seconds made the clip 8 seconds even when `go test` took one | a `Wait` also ends when the shell prompt returns |
| Trying a merge request meant changing it | `--config` |

## Compared with Ploeg's change film today

Ploeg asks an agent to write `scripts/change-film.mjs` per repository and to fill the "Where to see it"
column per merge request; a manual GitLab job runs it against a preview. changeproof needs no agent at run
time, takes its script from the tests the merge request already has, runs both commits, and writes the same
`report.json`, so Ploeg can read it without changes.
