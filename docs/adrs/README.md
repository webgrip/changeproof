# Decisions

Architecture decisions in MADR 4.0. A record is immutable once accepted; a change of mind is a new record
that supersedes it. Only the owner accepts a record.

Status: `proposed` (waiting for the owner), `accepted`, `rejected`, `deprecated`, `superseded by NNNN`.

| ADR | Decision | Status | Last updated |
| --- | --- | --- | --- |
| [0001](0001-the-merge-requests-own-tests-are-the-script.md) | The merge request's own tests are the script; no model at run time | proposed | 2026-12-30 |
| [0002](0002-every-surface-reports-into-one-evidence-file.md) | Every surface reports into one evidence file through an adapter | proposed | 2026-12-30 |
| [0003](0003-before-and-after-run-the-same-proof.md) | Before and after run the same proof against base and head | proposed | 2026-12-30 |
| [0004](0004-deterministic-by-construction.md) | Deterministic by construction | proposed | 2026-12-30 |
| [0005](0005-rust-core-tools-per-surface.md) | A Rust core; each surface's own tool does the driving | proposed | 2026-12-30 |
| [0006](0006-compose-with-ffmpeg.md) | Compose with ffmpeg, not with a browser renderer | proposed | 2026-12-30 |
| [0007](0007-one-comment-forgejo-first.md) | One comment per merge request, Forgejo first | proposed | 2026-12-30 |
| [0008](0008-a-guard-refuses-real-data.md) | A guard refuses a package that shows real data or secrets | proposed | 2026-12-30 |
| [0009](0009-tapes-are-rewritten-and-judged-by-changeproof.md) | Tapes are rewritten for recording and judged by changeproof | proposed | 2026-12-30 |
| [0010](0010-github-is-the-home.md) | changeproof lives on GitHub, under MIT | accepted | 2026-12-30 |
| [0011](0011-the-film-reads-at-a-glance.md) | The film reads at a glance: cards, colour and a start per criterion | superseded by 0013 | 2026-12-30 |
| [0012](0012-browser-api-and-screens-through-the-projects-own-tests.md) | Browser, API and screens prove through the project's own tests | proposed | 2026-12-30 |
| [0013](0013-the-film-follows-the-reviewer.md) | The film follows the reviewer: problem, criteria, chapters, cut waiting | proposed; 0014 would supersede it | 2026-12-30 |
| [0014](0014-one-replay-draws-the-page-and-the-film.md) | One replay draws the page and the film | proposed | 2026-12-31 |
