# Try changeproof on an existing merge request

To see what changeproof says about a merge request that has no `changeproof.toml`, keep the configuration
outside the repository and pass it with `--config`. The merge request stays as it is.

1. Fetch both commits: `git fetch origin <base-sha> <head-sha>`.
2. Save the description: for GitHub, `gh api repos/<owner>/<repo>/pulls/<n> --jq .body > mr.md`.
3. Write `changeproof.toml` next to it. Point `[unit]` at the project's test command with a JUnit report,
   and take the merge request's tests along to the old code with `from_head = ["**/*_test.go"]` (or the
   pattern for your language). A tape may live outside the repository too: give its full path.
4. Run:

   ```sh
   changeproof run --base <base-sha> --head <head-sha> --config changeproof.toml --description mr.md --out proof
   ```

The timings per phase are printed and kept in `manifest.json`. A worked example, with numbers:
[the trial on ploeg-hq/ploeg#719](../research/2026-12-30-trial-on-ploeg-pr-719.md).
