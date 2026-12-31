# Run changeproof in CI

Every pull or merge request gets one comment that is replaced on each push: a picture of old next to new, the
film, a link to the page to operate, and per acceptance criterion what the old and the new code did. The job fails when a proof is broken.

## GitHub Actions

```yaml
on: pull_request
permissions:
  contents: read
  pull-requests: write
jobs:
  changeproof:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
        with:
          fetch-depth: 0
      - uses: actions/setup-node@v7
        with:
          node-version: 24
      - run: npx playwright install --with-deps chromium
      - uses: webgrip/changeproof@v2.5.2
```

The action installs the release binary, runs every proof on both sides, keeps the package as an artifact
named `changeproof`, writes the report into the job summary and comments on the pull request. GitHub's API takes
no uploads for comments, so the comment links to the artifact with the film and to the page.

To show the picture inside the comment, set `media-branch: changeproof-pictures` and give the job
`contents: write`. The picture is committed to that branch, which shares no history with the code. Not tried
yet: whether GitHub shows the picture in a private repository, and runs the page's scripts from an artifact.

| Input | Default |
| --- | --- |
| `version` | `latest` |
| `base`, `head` | the pull request's base and head |
| `title`, `description` | the pull request's title and body |
| `publish` | `true` |
| `media-branch` | empty: no picture in the comment |
| `require-all` | `false`: a criterion without proof does not fail the job |
| `token` | `github.token` |

The job above runs the pull request's own code with a token that may write. To keep those apart, film in a
read-only job and comment in a second one, which runs only changeproof:

```yaml
permissions:
  contents: read
jobs:
  film:
    runs-on: ubuntu-latest
    outputs:
      film-url: ${{ steps.film.outputs.film-url }}
      page-url: ${{ steps.film.outputs.page-url }}
    steps:
      - uses: actions/checkout@v7
        with:
          fetch-depth: 0
          persist-credentials: false
      - run: npx playwright install --with-deps chromium
      - uses: webgrip/changeproof@v2.5.2
        id: film
        with:
          publish: "false"
  comment:
    needs: film
    if: always() && needs.film.outputs.film-url != '' && github.event.pull_request.head.repo.full_name == github.repository
    runs-on: ubuntu-latest
    permissions:
      contents: write
      pull-requests: write
    steps:
      - uses: webgrip/changeproof/comment@v2.5.2
        with:
          film-url: ${{ needs.film.outputs.film-url }}
          page-url: ${{ needs.film.outputs.page-url }}
          media-branch: changeproof-pictures
```

A new test exists only on the new code. Name its folder in [`from_head`](../reference/proof-config.md) in
`changeproof.toml`, so it runs on the old code as well; without that the card has nothing to show under Before.

Set `place: description` to put the card on top of the pull request's description instead of in a comment.

### Open the page in one click

GitHub serves an artifact as a download, so host the page somewhere that serves HTML and give `page-url` that
address. `proof.html` is one file that loads nothing from the network, so any static host will do. With Cloudflare,
a job between the two above can publish it at an address of its own per pull request:

```yaml
      - uses: actions/download-artifact@v8
        with: { name: changeproof, path: package }
      - run: |
          mkdir site
          cp package/proof.html site/index.html
          cp package/proof.mp4 site/film.mp4
          printf 'name = "my-changes"\ncompatibility_date = "2026-12-01"\nworkers_dev = false\npreview_urls = true\n[assets]\ndirectory = "site"\n[previews]\n' > wrangler.toml
          npx wrangler@4.156.2 preview --name "pr-${{ github.event.pull_request.number }}" --json
```

The address is public, also for a private repository, unless you put a login in front of it.

A pull request from a fork gets no comment: GitHub gives its jobs a read-only token.

Install what your surfaces need before it: Node and a Playwright browser for `[web]`, Hurl for `[api]`,
VHS for `[cli]`. ffmpeg and Chrome are on GitHub's Ubuntu runners. Hurl's Linux release is built for
Ubuntu 24.04 and does not start on 26.04, so run an `[api]` job on `ubuntu-24.04`.

## GitLab CI

```yaml
include:
  - remote: https://raw.githubusercontent.com/webgrip/changeproof/v2.5.2/ci/changeproof.gitlab-ci.yml
```

The job runs on merge request pipelines in the Playwright image and keeps the package as an artifact.
Give it a `GITLAB_TOKEN` variable (masked, a project access token with `api`) to comment: GitLab plays the
uploaded film inside the note, with the before and after screens below it.

## Forgejo Actions

Use the GitHub action by its full address, and publish with the Forgejo forge so the film and screens are
attached to the comment:

```yaml
      - uses: https://github.com/webgrip/changeproof@v2.5.2
        with:
          publish: "false"
      - run: changeproof publish "$RUNNER_TEMP/changeproof" --forge forgejo --repo "$GITHUB_REPOSITORY" --number "${{ github.event.pull_request.number }}"
        env:
          CHANGEPROOF_TOKEN: ${{ secrets.FORGEJO_TOKEN }}
```

## Anywhere else

```sh
changeproof run --base "$BASE" --description mr.md --title "$TITLE" --out proof
changeproof publish proof --forge gitlab --repo group/project --number 42
```

`publish` guards the package again before anything leaves the machine and exits 2 when it refuses.
