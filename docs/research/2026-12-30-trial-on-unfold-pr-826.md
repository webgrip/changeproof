# Trial on unfold#826: the browser surface on a real pull request

**Verdict:** changeproof shows both promises of unfold#826 in the browser, with the right verdict on each
side, in 82 seconds. One of the two proofs was wrong at first, and changeproof's report made that visible
at once.

## What was tried

[unfold#826](https://github.com/unfold-hq/unfold/pull/826), "feat(agents): fill in the Team by what
matters most", base `b0010d686e50`, head `032c67760847`. Its description promises that **Fill it in for
me** puts an agent on each step and that **Undo** puts every step back. The pull request has no proof test
of its own for changeproof, so two Playwright tests were written from those two sentences and passed with
`--proofs`. Unfold's demo mode served each side; nothing in Unfold was changed.

```toml
[app]
build = "cd apps/unfold && npm ci && cd ../.. && npm install --no-save --no-package-lock @playwright/test@1.63.0"
start = "cd apps/unfold && npm run demo"
ready = "http://127.0.0.1:4080/"

[web]
tests = "proof/web"
base_url = "http://127.0.0.1:4080"
slow_mo = 400
```

## Result

| Criterion | Before | After |
| --- | --- | --- |
| Fill it in for me puts an agent on each step | the page never showed **Fill it in for me** | Strong builder does Build and Careful reviewer does Review; Build shows 9 of 10 |
| Undo puts every step back | the page never showed **Fill it in for me** | House builder is back on Build after Undo |

Both screens changed (0.6% and 7.8% of the screen). The film is 78 seconds: the change, each test before
in red and after in green with a caption per step, the zoomed screens, the code and the result.

| Phase | Seconds |
| --- | --- |
| checkout | 0.7 |
| app before (npm ci, demo start, two tests) | 21.5 |
| app after | 16.9 |
| compose | 32.0 |
| total | 81.9 |

## What it taught

- **A proof that depends on another test's state is wrong, and the report shows it.** The first Undo test
  ran after the Fill test in the same demo, which keeps its state: Strong builder was on Build already, so
  filling changed nothing and no Undo appeared. The report said *broken: fails now*, and the last screen
  showed why. The test now puts House builder on Build first.
- **A timeout said nothing.** "locator.selectOption: Timeout 4000ms exceeded" became "the page never
  showed getByLabel('Fill it in for me')", read from Playwright's call log.
- **A merged pull request has no proofs.** `--proofs` copies a folder into both sides, so it can be tried
  as it is.
- **Monorepos work** through shell commands in `[app]`: the app lives in `apps/unfold`, the test runner at
  the root.
