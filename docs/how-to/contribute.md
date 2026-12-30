# Contribute

- `mise run setup` once, then every tool through `mise exec --` or a `mise run` task.
- `mise run verify` before a commit: formatting, clippy with warnings denied, tests, licences and advisories.
- Decisions go in `docs/adrs/` as MADR 4.0; only the owner accepts one.
- Logic that decides (verdicts, matching, the report, the guard) belongs in `changeproof-core` and is tested
  there without any external tool.
- Conventional Commits, signed off, explicit pathspecs; never `git add -A`.
- No comments in code: names, types and tests carry intent; reasoning goes in `docs/`.
- A bug fix lands with a test that fails without it.
