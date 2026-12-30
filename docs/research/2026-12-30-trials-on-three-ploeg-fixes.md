# Trials on three Ploeg fixes: #722, #715 and #708

Question: what does changeproof say about merge requests it was not built for, and what breaks?

Each merge request was run as it is, with `--config` and one generated tape that runs the merge
request's new tests (`go test -run '<new tests>' <packages>`). Ploeg's tests start an embedded Postgres,
which refuses to run as root, so the runs were made as a normal user.

## Results

| Merge request | changeproof says | The merge request says |
| --- | --- | --- |
| [#722](https://github.com/ploeg-hq/ploeg/pull/722) a fix round waits for every check | the new test fails before and passes now in all six cases; its counterpart passed before and still passes; 554 other tests still pass | "The new test fails on the old code in all six cases, and passes now. Its counterpart … passes on both." |
| [#715](https://github.com/ploeg-hq/ploeg/pull/715) open every port before serving | the new test is a new proof: it needs code the old commit lacks; the terminal shows the build failing before and `ok` after | "A new test: when one port is taken, the gateway does not start" |
| [#708](https://github.com/ploeg-hq/ploeg/pull/708) a cancel closes work whose task is out of reach | `TestCancelClosesStoppedWorkOnlyWhenItsTaskIsOutOfReach` fails before and passes now; `TestOnlyARefusedOrMissingTaskIsOutOfReach` is new; 1,233 other tests still pass; 4 skipped on both sides | "The first fails with the new check switched off." |

Every verdict agrees with what the author wrote. None of these descriptions has a criteria table, so the
tests name the criteria.

## Time

Seconds per phase, on a 4-core cloud container with warm Go caches.

| Phase | #722 | #715 | #708 |
| --- | --- | --- | --- |
| Tests before | 26.7 | 3.8 | 201.8 |
| Terminal before | 18.3 | 7.7 | 18.4 |
| Tests after | 19.9 | 2.7 | 106.8 |
| Terminal after | 17.8 | 8.4 | 25.6 |
| Compose | 9.3 | 2.2 | 35.4 |
| **Total** | **93** | **25** | **389** |

#708 runs two packages, one with an embedded Postgres per test, and its tests did not build against the
old code, so the old code ran twice (see below). The test time is the project's own; changeproof adds the
terminal recordings and the composition, about 30 to 80 seconds.

## Found and fixed

| Finding | Fix |
| --- | --- |
| Go names tests in CamelCase, which read as one word | `TestCancelClosesStoppedWork` reads as "Cancel closes stopped work" |
| When the merge request's tests need new code, the package does not build on the old commit, and every existing test looked new | changeproof then also runs the old code's own tests, so existing tests compare fairly and only the new ones are new |
| gotestsum reports such a package as one case named `TestMain` without a class | the case takes its suite's name, reads as "The tests of <package> build and run", and its reason comes from the failure text |
| Tests skipped on both sides filled the table | they are counted in one line |
| A result printed in the last second of a clip was hard to see | every clip holds its last frame two seconds longer |
| Changing the video meant running every test again | `changeproof compose <package>` rebuilds video, reports and manifest from the evidence |
| The embedded Postgres refuses root | not a changeproof problem: run as a normal user, as the project's own checks do |
