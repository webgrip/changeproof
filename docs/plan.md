# Plan

changeproof turns a merge request into evidence a reviewer can watch: what the application did before,
what it does now, and which test proves each change. A program makes it, from the merge request's own
tests, on every push. No language model runs, and the same commit gives the same verdicts.

Prior art and why this is not already solved: [research](research/2026-12-30-mr-video-proof-landscape.md).

## Who it is for

| Person | Wants | Gets |
| --- | --- | --- |
| The reviewer | to understand what changed and why, without checking out the branch | a short video, two stills and a table of criteria with their proof, in the merge request |
| The author | to show the change works, once, without filming by hand | proof that is made from the tests they write anyway |
| The team lead or client | to see what a release brings | the same packages, collected per release |
| An agent that opens merge requests | a way to prove its work that a person trusts | the same contract as a person; it writes tests, not videos |

## What a proof package holds

Made per push to a merge request, in `.changeproof/<sha>/`:

| File | What |
| --- | --- |
| `proof.html` | the same story as a page to operate, for a change on a screen |
| `proof.mp4` | the problem, its cause, the code and each criterion; under a minute where it can |
| `before.png`, `after.png` | the moment that shows the difference best, per criterion |
| `report.md` | the comment: every criterion, its proof, and its verdict; criteria without proof; what was not shown and why |
| `evidence.json` | every step of every surface, on both sides, with times, results and media; the input of the video |
| `manifest.json` | the commit pair, every tool version, and a hash of every file |
| `captions.vtt` | the captions as a track |

## The idea in one picture

```
merge request ── base commit ──┐                ┌── before ──┐
                               ├─ run each proof ┤            ├─ verdict ─ compose ─ guard ─ publish
               head commit ────┘  per surface    └── after ───┘
```

1. **Discover** what the merge request touches and which proofs apply (`changeproof.toml`, tags in tests,
   the acceptance criteria in the merge request's description).
2. **Prepare** two worktrees, base and head, each with its own seeded, invented data.
3. **Run** every proof against both sides with the surface's own tool, recording what a person would see.
4. **Decide** per criterion: shown (fails or differs on base, passes on head), still holds (passes on both),
   broken (fails on head), or without proof.
5. **Compose** the video and stills from the evidence with ffmpeg: a fixed layout, no judgement.
6. **Guard** the package: refuse it when it shows anything that looks like real data or a secret.
7. **Publish** one comment on the merge request, updated on every push, with the files attached.

## Surfaces

An application shows itself in many ways. Each surface has one adapter that turns its own tool's output
into steps in `evidence.json`. A proof is always a test that can fail.

| Surface | The proof is | Tool | Before / after means | Shown as |
| --- | --- | --- | --- | --- |
| Web screen, functional end to end | a Playwright test tagged `@proof`; its title is the criterion, its `test.step`s the captions | Playwright (`page.screencast`, clock, JSON report) | the same test on both; base may fail, head must pass | the screen, before then after, a tick per passed step |
| Behaviour | a Gherkin scenario | playwright-bdd or Cucumber, messages as NDJSON | as above, Given/When/Then as captions | the screen, with the scenario's lines |
| Command line and terminal UI | a `.tape` file in `proof/cli/` | VHS, with a text golden | the tape against the base build and the head build | the terminal, before then after, and a text diff |
| HTTP API | a `.hurl` file in `proof/api/` | Hurl, JUnit report | the requests against both | request and response cards, the response diff |
| Unit and regression | tests the merge request adds or changes | the project's test runner, JUnit XML | which tests fail on base and pass on head | a red-to-green table and the test's code |
| Visual | Playwright screenshots of named states | Playwright, odiff | the same state on both | before, after and the difference |
| Not visible (jobs, queues, migrations) | a named test | the test runner | as unit | a line in the report with the test and its result; never a tick in the video |
| Architecture | the LikeC4 model in the repository | LikeC4 layout | the model on both commits | the diagram with what changed lit up (later) |

New surfaces come in as adapters with the same contract ([architecture](concepts/architecture.md)).

## Deterministic by construction

The same commit pair must give the same verdicts every time, and the video should be byte-identical.

- Every tool version is pinned with mise, and recorded in the manifest.
- The browser runs with a fixed viewport, device scale, locale, time zone, fonts, `reducedMotion`, and a
  frozen clock (Playwright `clock.install` before navigation). Animations are disabled for stills.
- Waits are on conditions, never on fixed sleeps. A step that times out is a failed step.
- Data is seeded from a fixed script with invented records; no network beyond the application under test.
- Composition is a pure function of `evidence.json` and the media it names: same input, same ffmpeg
  arguments, same encoder settings.
- A determinism check renders twice in CI and compares the manifest. Where a tool cannot give identical
  pixels, the verdicts and step texts must still be identical, and the difference is recorded.

## The rules the verdict follows

- A criterion gets a tick only after its assertion passed on head, in that run.
- "Shown" needs base to fail or differ on the same proof. Passing on both is "still holds", not a change.
- A proof that fails on head fails the job and the comment says which step, with a still of that moment.
- A criterion in the merge request's description without a matching proof is listed as "without proof".
  Matching is exact text, after trimming; no guessing.
- Nothing is skipped silently: every proof that did not run is listed with the reason.

## Safety

- Proofs run code from the merge request: in CI they run without secrets, the way fork pull requests do.
- The guard scans every text in the package (captions, report, terminal output, HTTP bodies) for secret
  patterns and a project denylist of real names and domains, and refuses the package on a hit.
- Media leave CI only as the package; the published comment links attachments, not the CI workspace.

## How changeproof proves itself

| Level | What | Where |
| --- | --- | --- |
| Unit | the evidence model, verdicts, matching, the report, the guard | `crates/*/src`, `cargo test` |
| Golden | `evidence.json` in, `report.md` and the ffmpeg plan out, compared with committed files | `crates/changeproof-core/tests/golden` |
| End to end | a fixture repository per surface with two commits (a bug, then its fix): a web app, a CLI, an API | `fixtures/`, `mise run e2e` |
| Gates | each rule fails once on purpose: head fails, base passes too, a criterion without proof, a secret on screen | `tests/gates` |
| Determinism | the e2e package twice, manifests equal | CI |
| Its own merge requests | changeproof runs on its own merge requests from M2 on | `.github/workflows` |

## Milestones

Each one ends with something a person can use, and its own proof.

| # | Delivers | Done when |
| --- | --- | --- |
| M0 | This repository: standards, plan, decisions, a core that builds and tests, CI | `mise run verify` is green in CI; the owner has read the plan |
| M1 | The core: evidence model, verdicts, report, guard; CLI surface with VHS; unit surface from JUnit | `changeproof run` on the CLI fixture writes a package with a before/after terminal video and a red-to-green table (done: the end-to-end test in CI) |
| M2 | Web surface: Playwright adapter, two worktrees, seeded data, frozen clock | the web fixture gives a video with ticks; the determinism check passes |
| M3 | Publishing: one comment on Forgejo, then GitLab and GitHub; a reusable workflow | a merge request in a test repository on Forgejo gets the comment, updated on a second push |
| M4 | HTTP API with Hurl, visual with odiff, behaviour with Gherkin | each surface has a fixture and a golden |
| M5 | Ploeg: Ploeg's agents write proofs and Ploeg asks changeproof for the package | an agent-opened merge request carries a package; `report.json` already follows Ploeg's `change-proof.v1` contract |
| M6 | Optional: a voice (the hook is there, `[film] voice`; which voice is open), architecture diagrams from LikeC4, release reels | each behind a flag, off by default |

## Not doing

- No language model at run time: no generated narration, no AI review of the video.
- No hosted service: it runs in the project's own CI.
- No editing timeline or studio: the layout is fixed and good.
- No recording of a person's screen: only what a proof drives.

## Decisions to make

The records are in [decisions](adrs/README.md). Open questions for the owner:

1. Which application is the first real user after the fixtures?
2. Is 100 seconds the right maximum, and is one video per merge request right, or one per criterion?

Decided: GitHub, public, MIT ([0010](adrs/0010-github-is-the-home.md)).
