# Video proof on a merge request: what exists in open source

Question: can a merge request get a video that proves what it changed, made by a program and not by a
language model, and what do we have to build on top of what exists?

Checked 2026-12-30. Last commit and licence come from each repository itself (anonymous git clone);
descriptions from the README, not from blogs. Stars were not available from this session.

## Verdict

Every piece exists, but nobody combines them the way we need. The open-source tools fall into two
groups: product-demo makers (a script you write separately, often written by an AI assistant) and
visual-regression tools (screenshots, no story). The closest to "proof per merge request" is
reshoot-action, which has no licence file and works only on GitHub. Missing everywhere: the merge
request's own test as the script, before and after from the same test, the diff in the video, and
Forgejo or GitLab support.

## The landscape

### Before/after on a pull request

| Project | What it does | Script comes from | LLM needed | Licence, last commit |
| --- | --- | --- | --- | --- |
| [reshoot-action](https://github.com/kiromoussa/reshoot-action) | Re-records a demo on every PR; one comment with a before/after frame per changed step; a step that can no longer find its button fails the check | `reshoot.yml` steps | No (optional Azure OpenAI script) | **none**, 2026-10-19 |
| [satoramoto/zen #271](https://github.com/satoramoto/zen/pull/271) | Records every Storybook story a PR adds or changes; for a fix also the base, side by side | Storybook stories | No | one repo, not a package |
| [fullsend #165](https://github.com/fullsend-ai/fullsend/issues/165) | Proposal: captioned e2e videos posted to PRs | e2e tests | No | Apache-2.0, issue only |
| [parttio/unified-testing-tool #768](https://github.com/parttio/unified-testing-tool/issues/768) | "An annotated video of what a test does, for review", on demand per test | the test's own steps | No | none found, 2026-12-29 |
| [podman-desktop quadlet #1847](https://github.com/podman-desktop/extension-podman-quadlet/pull/1847) | Captioned smoke-test video with chapters as a CI artifact; captions from `test.step` | `test.step` | No | project PR |
| [replayio/action-playwright](https://github.com/replayio/action-playwright) | Records tests with Replay and links replays in a PR comment | tests | No | MIT, 2024-05-23, needs a Replay account |

### Tests or traces to video

| Project | What it does | LLM needed | Licence, last commit |
| --- | --- | --- | --- |
| Playwright 1.59+ `page.screencast` | Built-in recording with action annotations and chapter titles | No | Apache-2.0 |
| [playwright-recast](https://github.com/ThePatriczek/playwright-recast) | `trace.zip` to a polished video: speeds up idle time, subtitles from BDD step titles, cursor, zoom, burned-in captions, a reporter that makes one video per suite run | No; TTS only via OpenAI, ElevenLabs or Polly | MIT, 2026-12-28 |
| Demo-Forge, testreel, Screenwright | Mentioned in a 2026 guide as tools that turn Playwright tests into MP4 | ? | repositories not found |
| [DocuRun](https://github.com/lovasoa/docurun) | Markdown with Playwright blocks runs as tests and becomes docs with screenshots | No | none, 2024-08-17 |
| [Scenarioo](https://github.com/scenarioo/scenarioo) | Browsable docs from UI tests, screenshots | No | other, 2022-11-11 |

### Narrated demos from a script

| Project | Script | Voice | LLM needed | Licence, last commit |
| --- | --- | --- | --- | --- |
| [DemoHunter](https://github.com/oaiz-io/demohunter) | `.tour.ts`, Playwright-style; captions, chapters, **checksummed manifest**, offline when the narration cache is complete | OpenAI, ElevenLabs | No | MIT, 2026-12-25 |
| [Kwartz Showcase](https://github.com/kwartz-ai/kwartz-showcase) | TypeScript scenes; checks after every render (cut off, covered by a caption, loudness); read-only mode | **Kokoro, local** | No (an agent skill is optional) | Apache-2.0, 2026-10-12 |
| [Showpilot](https://github.com/vijaykumargowdakk/showpilot) | Script written by your AI assistant; auto-zoom camera, 4K | local AI voice | **Yes, by design** | MIT, 2026-12-12 |
| [narrated-demos](https://github.com/Sharodeworld/narrated-demos) | YAML; narration first so recording follows it | ElevenLabs | No | MIT, 2026-11-18 |
| [ai-demo-generator-oss](https://github.com/grodriguez1983/ai-demo-generator-oss) | YAML flow | TTS | **Yes, writes the narration** | MIT, 2026-10-08 |
| [recovoice](https://github.com/elcoosp/recovoice) | One Markdown file, Tauri apps | TTS | ? | MIT, 2026-09-21 |
| [awesome-product-demo-video-genai](https://github.com/diy2learn/awesome-product-demo-video-genai) | List of more tools | | | list, 2026-11-02 |

### Visual regression (pictures, no story)

| Project | Licence, last commit | Note |
| --- | --- | --- |
| [Argos](https://github.com/argos-ci/argos) | MIT, 2026-12-28 | deterministic comparison, optional AI layer on top; mostly used as a service |
| [BackstopJS](https://github.com/garris/BackstopJS) | MIT, 2026-09-08 | self-hosted |
| [Visual Regression Tracker](https://github.com/Visual-Regression-Tracker/Visual-Regression-Tracker) | Apache-2.0, 2026-11-13 | self-hosted server with review screen |
| [reg-suit](https://github.com/reg-viz/reg-suit) | MIT, 2026-03-16 | plugins for storage and reporting |
| [Lost Pixel](https://github.com/lost-pixel/lost-pixel) | MIT, 2026-04-22 | one blog calls it archived; not verified |
| [odiff](https://github.com/dmtrKovalenko/odiff) | MIT, 2026-12-08 | fast image diff, a building block |
| Playwright `toHaveScreenshot` | Apache-2.0 | inside existing tests |

### Terminal and DOM recordings

| Project | Licence, last commit | Note |
| --- | --- | --- |
| [VHS](https://github.com/charmbracelet/vhs) + [vhs-action](https://github.com/charmbracelet/vhs-action) | MIT, 2026-12 | `.tape` script to video; the action regenerates on a PR |
| [asciinema](https://github.com/asciinema/asciinema) | GPL-3.0, 2026-12-04 | records live sessions as text |
| [t-rec](https://github.com/sassman/t-rec-rs) | GPL-3.0, 2026-07-08 | terminal to GIF |
| [terminalizer](https://github.com/faressoft/terminalizer), [autocast](https://github.com/k9withabone/autocast) | MIT 2024-08, GPL 2023-07 | quiet |
| [rrweb](https://github.com/rrweb-io/rrweb) (+ rrvideo) | MIT, 2026-12-29 | records the DOM, replays and converts to video; PostHog saw the same recording give videos of different lengths |

### Video from code and voices

| Project | Licence, last commit | Note |
| --- | --- | --- |
| [Motion Canvas](https://github.com/motion-canvas/motion-canvas), [Revideo](https://github.com/redotvideo/revideo) | MIT, 2026-07 | animation from TypeScript |
| [Remotion](https://github.com/remotion-dev/remotion) | Remotion License, 2026-12-30 | paid for companies above a few people |
| [MoviePy](https://github.com/Zulko/moviepy) | MIT, 2026-08-26 | Python editing |
| [editly](https://github.com/mifi/editly) | MIT, 2025-02-20 | quiet |
| seekframe (ours) | | motion graphics and ElevenLabs per line |
| [Piper](https://github.com/OHF-Voice/piper1-gpl) | GPL-3.0, 2026-12-28 | local voice, CLI; misreads prices and dates per one test |
| [Kokoro](https://github.com/hexgrad/kokoro) | Apache-2.0, 2025-08-06 | local voice, 82M parameters, CPU |

Whether Piper or Kokoro give byte-identical audio for the same text is not documented; test it by
hashing two runs.

## What we would add on top

1. **The merge request's own test is the script.** Acceptance criterion as the test title, `test.step`
   names as captions. No second file (YAML, tour, storyboard) that drifts from the code.
2. **Before and after from the same test.** Run it against the target branch and the merge request's
   branch. On the target branch it may fail: that failure is the bug being shown. On the branch it must
   pass, and a criterion gets its tick only after its assertion passed.
3. **The diff in the video,** read from git: the lines a reviewer would ask about.
4. **Forgejo and GitLab,** not only GitHub: post the video, stills and a criteria table as one comment
   that is updated on every push.
5. **No model and no cloud at render time.** Captions by default; a local voice (Kokoro or Piper) with a
   cache keyed on the text; a checksummed manifest (the idea DemoHunter uses) so the same commit gives
   the same video.
6. **Invented data only,** with a check that refuses real names, mail addresses and keys on screen.
7. **Changes you cannot see in a browser:** a VHS tape for a CLI, test output as a terminal scene, and
   for architecture a LikeC4 view that highlights what changed between the two branches.

## Building blocks to reuse

- Playwright `page.screencast` (chapters, action labels) or `video: 'on'` plus the JSON reporter for step times.
- playwright-recast (MIT) as a renderer from traces, if its output is good enough; otherwise ffmpeg directly.
- odiff for "did this step change" between the two runs, the way reshoot-action decides it.
- VHS for terminals.
- Kokoro or Piper for an optional voice.

reshoot-action has the closest design but no licence: read it for ideas, copy nothing.
