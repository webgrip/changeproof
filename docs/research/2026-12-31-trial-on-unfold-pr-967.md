# Trial on unfold#967: version 2.1.0 on a real application

**Verdict:** changeproof 2.1.0 made the page and the film of a real pull request in 98 seconds, with the
right verdict on every criterion. The replay follows an application with a strict content security policy.
The trial showed eight defects in the film that the shop fixture hides; they are fixed.

## What was tried

[unfold#967](https://github.com/unfold-hq/unfold/pull/967), "say what the test of a criterion did, for a
change without a page", base `18bf1aa96c7c`, head `517dc641bd6a`. The pull request lists no criteria and has
no browser test of its own, so three criteria and three Playwright tests were written from its description
and passed with `--proofs`. Unfold's demo served each side; the tests answered the one request the demo has
no data for. Nothing was changed in Unfold and nothing was put on the pull request.

| Criterion | Before | After |
| --- | --- | --- |
| A criterion without a page says what its test did | "Not tried" | "Its test passed", "Its test failed", "Its test did not run" |
| A failed test goes back to the agents by name | there is no "Send back and name it" button | the message names the test |
| A change with a film still reads as it did | passes | passes |

| Phase | Seconds |
| --- | --- |
| app before (npm ci, demo start, three tests) | 19.5 |
| app after | 12.3 |
| compose | 62.8 |
| total | 97.8 |

## What it taught

- **The frame was on the wrong line.** Three rows said "Not tried" and the last was framed, while the first
  one failed. The frame now goes to the longest text on the page that the check names.
- **A real application loads.** The film opened on four seconds of loading screen. Before the first click
  only the last half second of the opening is played.
- **The picture ran behind the words.** Three checks took a few milliseconds, and the page scrolled after
  them. Every step now gets 0.3 seconds more of the recording, up to the next click.
- **Most requests say nothing.** The rail listed a status poll. It now lists what follows the first click,
  and every request that writes.
- **A row is not a sentence.** "goes on where it wasNot triedProof" came from the text of a whole row. The
  film cuts a quote at 48 letters; the report keeps all of it.
- **The replay looked different from the test.** It took the reader's dark mode, and the application's own font
  was missing. The replay now keeps the fonts and pictures the page loaded, and the light or dark it was
  tested in.
- **Checks without a click are changes too.** The page now puts before and after next to each other for them as well.
- **Not every change is a fix.** The code scene says "The code", and "The fix" only when a pattern is
  recognised.

## Not tried

Publishing the result on a pull request, and running in the project's own CI.
