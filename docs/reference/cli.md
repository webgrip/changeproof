# Command line

## changeproof run

```sh
changeproof run --base origin/main [--head HEAD] [--repo .] [--out DIR] [--description mr.md] [--config FILE] [--title TEXT] [--ticket FILE] [--proofs DIR] [--require-all]
```

Checks out base and head in two worktrees, runs every proof in `changeproof.toml` against both, and writes
the package to `.changeproof/<head>/` (or `--out`). `--config` uses a `changeproof.toml` from outside the
repository, to try a merge request as it is. The time per phase is printed and kept in the manifest.

| Exit | Means |
| --- | --- |
| 0 | every proof holds on head |
| 1 | a proof fails on head: the merge request breaks what it claims |
| 2 | the guard refused the package: it shows a secret or denylisted text |
| 3 | a criterion has no proof, and `--require-all` is set |

`--title` names the merge request in the film; without it, the head commit's subject does, without a
Conventional Commits prefix. `--ticket` gives the ticket as Markdown: its first paragraph is the problem
the film opens on, and its acceptance criteria, when it has them, are the film's, in its words. A
reference such as `VIK-123` in the ticket, the description or the head commit goes in the rail.

Needs on the machine: git; for the film ffmpeg and a Chromium (a Playwright one is found by itself, or set
`CHANGEPROOF_CHROME`); for `[cli]` VHS 2 (`CHANGEPROOF_VHS` and `CHANGEPROOF_FFMPEG`
point at other binaries); for `[unit]` whatever the project's test command needs.

## The package

| File | What |
| --- | --- |
| `report.md` | the merge request comment |
| `report.json` | one result per criterion in Ploeg's `change-proof.v1` contract, with the second in the film where it is shown, so Ploeg and Unfold read it as their change proof |
| `evidence.json` | every proof on both sides, with its steps, times and outcomes |
| `proof.html` | the page to operate, one file without network: play or step through the change, open a request, put the old and the new run next to each other ([ADR-0014](../adrs/0014-one-replay-draws-the-page-and-the-film.md)); only when a browser test has a replay; its tab *Learn more* names the patterns and technologies in the change, each with a text and a source for a junior, a medior, a senior and a staff engineer |
| `proof.mp4` | the film, 1920×1080, drawn from that page: the problem, the old and the new screen next to each other where they differ, its cause in the requests, the code, each criterion on the new code, the pattern when a rule knows it, the result. Without a replay it is cut from the recordings with ffmpeg; only when a recording shows a change |
| `card.md`, `card.png` | the comment for the merge request and its picture, a still of the film with old next to new; the picture only when a browser test has a replay |
| `film-sheet.png` | one still of every part of the film as it ends, to check the film without playing it |
| `story.json` | the scenes of the film with their words and times |
| `film.json` | the title, the why, the code excerpts and the film's settings, so `compose` can draw it again |
| `before/web/<test>.replay.json`, `after/web/<test>.replay.json` | what the page did during the test: its changes, clicks, requests and steps |
| `before/cli/<tape>.mp4`, `after/cli/<tape>.mp4` | each side's recording |
| `before/cli/<tape>.txt`, `after/cli/<tape>.txt` | the screen text VHS wrote, which the expectations are judged on |
| `manifest.json` | the commit pair, the tool versions, a hash of every file and the seconds per phase |

## What repeats

Two runs of one commit pair give the same `evidence.json`, `report.md` and `report.json`; the end-to-end test
checks this. Output that changes by itself, such as a test runner's duration, needs a `[cli] mask`. The recordings differ in their bytes, because VHS captures the screen in real time; their
hashes in `manifest.json` show it.

## changeproof compose

```sh
changeproof compose PACKAGE [--description mr.md] [--title TEXT]
```

Rebuilds `proof.html`, `proof.mp4`, `report.md`, `report.json` and `manifest.json` of a package from its `evidence.json`,
without running any proof again.

## changeproof report

```sh
changeproof report --evidence evidence.json [--description mr.md] [--require-all]
```

Writes the comment from an evidence file. Exit 1 when a proof is broken, also 1 with `--require-all` when a
criterion has no proof.

## changeproof guard

```sh
changeproof guard FILE... [--deny TEXT]...
```

Scans files for credentials and denylisted text. Exit 1 on a finding, with each finding on stderr.

## publish

```sh
changeproof publish PACKAGE --forge github|gitlab|forgejo --repo OWNER/NAME --number N [--api URL] [--film-url URL] [--page-url URL] [--media-branch NAME] [--place comment|description] [--deny TEXT]
```

Puts the package on the pull or merge request as one comment and replaces it on the next run; a comment
is changeproof's when it starts with `<!-- changeproof -->`. The comment is `card.md`: how many criteria were
shown working, `card.png`, the film, a link to the page, and per criterion what the old and the new code did.
`report.md` is folded below it. GitLab and Forgejo get the picture and the film as uploads, or the zoomed
before and after screens when there is no picture. GitHub's API takes no uploads for comments: `--film-url` links to
where the film is, and `--media-branch` commits the picture to a branch that shares no history with the code.
`--page-url` links to where `proof.html` is served, and the picture opens it too.

`--place description` puts the card on top of the description instead, between `<!-- changeproof -->` and
`<!-- /changeproof -->`, and removes the comment of an earlier run. The next run replaces only what is between the
markers; the author's words stay as they are, and `run` reads the criteria and the reason from those words alone.
The token must be able to edit the merge request.

The token comes from `CHANGEPROOF_TOKEN`, or `GITHUB_TOKEN`, `GITLAB_TOKEN` or `FORGEJO_TOKEN`. The API
defaults to GitHub's and GitLab's, or `CI_API_V4_URL` in a GitLab job; Forgejo needs `--api`.

| Exit | Meaning |
| --- | --- |
| 0 | the card is written |
| 1 | the forge refused or could not be reached; the message says why |
| 2 | the guard refused the package, and nothing was sent |
