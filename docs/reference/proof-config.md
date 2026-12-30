# changeproof.toml

Draft: the shape M1 and M2 implement. Unknown keys are refused.

```toml
[app]
start = "npm run start"            # how to start one side; {port} and {worktree} are filled in
ready = "http://127.0.0.1:{port}/health"
seed = "npm run seed:invented"     # invented data only; runs on both sides

[web]
tests = "e2e/**/*.spec.ts"
tag = "@proof"
viewport = { width = 1600, height = 900 }
locale = "en-GB"
timezone = "Europe/Amsterdam"
clock = "2026-01-15T09:00:00Z"

[cli]
tapes = "proof/cli/*.tape"
build = "cargo build --release"    # per side; the tape runs the side's own binary

[api]
files = "proof/api/*.hurl"

[unit]
command = "cargo test --workspace -- -Z unstable-options --format junit"
report = "target/junit.xml"

[guard]
deny = ["@example-customer.com"]   # real names and domains that must never be on screen

[publish]
forge = "forgejo"                  # forgejo, gitlab or github
```

Criteria come from the merge request's description: every list item under a heading named
`Acceptance criteria` (or `Done when`). A proof matches a criterion when its title is the same text.
