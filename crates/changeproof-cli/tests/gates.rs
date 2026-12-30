use std::process::Command;

fn changeproof(args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_changeproof")).args(args).output().expect("the binary runs");
    (out.status.code().unwrap_or(-1), String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned())
}

fn write(dir: &tempfile::TempDir, name: &str, text: &str) -> String {
    let path = dir.path().join(name);
    std::fs::write(&path, text).unwrap();
    path.display().to_string()
}

fn evidence(after: &str) -> String {
    format!(
        r#"{{"version":1,"base":"a","head":"b","proofs":[
        {{"id":"p","surface":"cli","criterion":"It prints the total","side":"before","outcome":"failed"}},
        {{"id":"p","surface":"cli","criterion":"It prints the total","side":"after","outcome":"{after}"}}]}}"#
    )
}

#[test]
fn a_shown_change_passes_and_a_broken_one_fails() {
    let dir = tempfile::tempdir().unwrap();
    let ok = write(&dir, "ok.json", &evidence("passed"));
    let (code, out, _) = changeproof(&["report", "--evidence", &ok]);
    assert_eq!(code, 0);
    assert!(out.contains("| It prints the total | command line | ✅ shown"));
    let broken = write(&dir, "broken.json", &evidence("failed"));
    assert_eq!(changeproof(&["report", "--evidence", &broken]).0, 1);
}

#[test]
fn a_criterion_without_proof_fails_only_when_all_are_required() {
    let dir = tempfile::tempdir().unwrap();
    let ev = write(&dir, "ev.json", &evidence("passed"));
    let desc = write(&dir, "mr.md", "## Acceptance criteria\n- It prints the total\n- It prints the tax\n");
    let (code, out, _) = changeproof(&["report", "--evidence", &ev, "--description", &desc]);
    assert_eq!(code, 0);
    assert!(out.contains("### Without proof\n\n- It prints the tax"));
    assert_eq!(changeproof(&["report", "--evidence", &ev, "--description", &desc, "--require-all"]).0, 1);
}

#[test]
fn the_guard_refuses_a_secret_and_passes_invented_data() {
    let dir = tempfile::tempdir().unwrap();
    let clean = write(&dir, "clean.txt", "Ada Lovelace paid 12 euro");
    assert_eq!(changeproof(&["guard", &clean]).0, 0);
    let leak = write(&dir, "leak.txt", "token glpat-abcdefghijklmnop");
    let (code, _, err) = changeproof(&["guard", &clean, &leak, "--deny", "lovelace"]);
    assert_eq!(code, 1);
    assert!(err.contains("GitLab token"));
    assert!(err.contains("denylisted text \"lovelace\""));
}
