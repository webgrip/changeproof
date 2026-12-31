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

## Browser, scenarios, screens and the API

```toml
[app]
build = "npm ci"                    # run first in each worktree
start = "npm start"                 # keeps running; stopped with its whole process group when the side is done
ready = "http://localhost:3000/"    # polled until it answers below 400
ready_seconds = 120
env = { PORT = "3000" }

[web]
config = "playwright.config.ts"     # the project's own config; leave out to use `tests` as the test folder
tests = "proof/web"
from_head = ["proof"]               # new tests also run against the old code
prepare = "npx bddgen"              # after from_head, before the tests: playwright-bdd turns .feature files into tests
project = "chromium"                # optional: one Playwright project
grep = "@proof"                     # optional: only tests whose title matches
base_url = "http://localhost:3000"  # optional: overrides the config's baseURL
slow_mo = 0                         # extra milliseconds after every action; Playwright's cursor already paces them
criteria = { "adds up the cart" = "The cart total includes every item" }
mask = [".customer-name"]           # optional: elements whose text must stay out of the replay

[api]
from_head = ["proof/api"]
variables = { host = "http://localhost:3000" }
proofs = [{ file = "proof/api/total.hurl", criterion = "The API totals every price" }]
```

| Key | Meaning |
| --- | --- |
| `app` | how a side is built and served; both sides run one after the other, on the same port |
| `web.config` | changeproof writes a config next to it that imports it and turns on video with Playwright's cursor, click point and target box (from Playwright 1.59, the cursor from 1.63), a final screenshot, a 1280×720 viewport, `en-GB`, UTC, one worker and no retries, with its own reporter; nothing else in the project's config changes, so its `webServer` still works |
| `web` steps | each `test.step` is a caption in the film, green when it passed and red with what the page had when it failed. In a Gherkin scenario every Given, When and Then is a step |
| `web.criteria` | a test's title to its criterion; without one the title is the criterion. A scenario's name is its title |
| `web.mask` | CSS selectors. Their text becomes asterisks in the replay; as soon as one is set, every input field is masked and the bodies of answers are left out too. Passwords are always masked. The `.webm` recording and the screenshots still show everything |
| screens | the last screen of every browser test on both sides is compared pixel by pixel. The package holds `-changed.png`, the after screen with what changed in red and framed, and `-zoom-before.png` and `-zoom-after.png`, both cut around the change |
| `api.proofs[].file` | a Hurl file in the head commit, run with `--test` against each side; its asserts decide, and its requests and answers are shown before and after |

The browser proofs need `@playwright/test` in the project and its browser installed; the API proofs need
[Hurl](https://hurl.dev) 7. Step times are measured, so they differ a little between two runs; verdicts
and what the proofs saw do not.

## The film

```toml
[film]
language = "en"                     # en or nl: the sentences changeproof adds
voice = "my-voice"                  # optional: reads a sentence on stdin and writes a WAV to $CHANGEPROOF_VOICE_OUT
preview = "pr-12.example.test"      # optional: where a reviewer can try the change, shown at the end
```

| Key | Meaning |
| --- | --- |
| `film.language` | criteria, steps and the problem stay as they are written |
| `film.voice` | a shell command, run once per sentence; the film waits for each sentence. Without it the film is silent |

Without `[film]` the film is silent and in English.

## Acceptance criteria

`--description` gives changeproof the merge request's description. A criterion is every list item under a
heading named `Acceptance criteria`, `Done when` or `Acceptatiecriteria`, and the first cell of every row of
a table whose first column has one of those names. A proof matches a criterion when the words are the
same; markup, case, spacing and a link's address do not count. A criterion without a match is listed as
without proof.
