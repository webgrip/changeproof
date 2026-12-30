use std::path::{Path, PathBuf};
use std::process::Command;

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/cli-total")
}

fn tools_present() -> bool {
    let has = |tool: &str, arg: &str| Command::new(tool).arg(arg).output().is_ok_and(|o| o.status.success());
    let pytest = Command::new("python3").args(["-m", "pytest", "--version"]).output().is_ok_and(|o| o.status.success());
    let all = has("vhs", "--version") && has("ttyd", "--version") && has("ffmpeg", "-version") && pytest;
    assert!(all || std::env::var_os("CHANGEPROOF_E2E").is_none(), "CHANGEPROOF_E2E is set, but vhs, ttyd, ffmpeg or pytest is missing");
    all
}

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git").arg("-C").arg(dir).args(args).status().unwrap();
    assert!(status.success(), "git {args:?}");
}

fn copy(from: &Path, to: &Path) {
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            std::fs::create_dir_all(&target).unwrap();
            copy(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// A repository with the fixture's bug as the base commit and its head on top.
fn repository(head: &Path) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["init", "-q", "-b", "main"]);
    git(dir.path(), &["config", "user.email", "fixture@example.test"]);
    git(dir.path(), &["config", "user.name", "Fixture"]);
    copy(&fixture().join("base"), dir.path());
    git(dir.path(), &["add", "-A"]);
    git(dir.path(), &["commit", "-q", "-m", "base"]);
    copy(head, dir.path());
    git(dir.path(), &["add", "-A"]);
    git(dir.path(), &["commit", "-q", "-m", "head"]);
    dir
}

fn run(repo: &Path, out: &Path) -> i32 {
    Command::new(env!("CARGO_BIN_EXE_changeproof"))
        .args(["run", "--base", "HEAD~1", "--repo"])
        .arg(repo)
        .arg("--out")
        .arg(out)
        .arg("--description")
        .arg(fixture().join("description.md"))
        .status()
        .unwrap()
        .code()
        .unwrap_or(-1)
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn a_fix_is_shown_on_the_terminal_and_by_its_regression_test_and_the_evidence_repeats() {
    if !tools_present() {
        return;
    }
    let repo = repository(&fixture().join("head"));
    let first = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();
    assert_eq!(run(repo.path(), &first.path().join("p")), 0);
    assert_eq!(run(repo.path(), &second.path().join("p")), 0);
    let (a, b) = (first.path().join("p"), second.path().join("p"));

    let report = read(&a.join("report.md"));
    assert!(report.contains("| The total includes every price | command line | ✅ shown: failed before, passes now |"), "{report}");
    assert!(report.contains("| The total includes every price | test | ✅ shown: failed before, passes now |"), "{report}");
    assert!(report.contains("1 other test passed before and still passes."), "{report}");
    assert!(report.contains("### Without proof\n\n- Totals print with two decimals"), "{report}");
    assert!(read(&a.join("before/cli/total.txt")).contains("Total: 30.00"));
    assert!(read(&a.join("after/cli/total.txt")).contains("Total: 42.50"));
    assert!(a.join("proof.mp4").metadata().unwrap().len() > 10_000);

    for same in ["evidence.json", "report.md", "before/cli/total.txt", "after/cli/total.txt"] {
        assert_eq!(read(&a.join(same)), read(&b.join(same)), "{same} differs between two runs of one commit pair");
    }
}

#[test]
fn a_fix_that_does_not_work_is_broken_and_fails_the_run() {
    if !tools_present() {
        return;
    }
    let head = tempfile::tempdir().unwrap();
    copy(&fixture().join("head"), head.path());
    std::fs::copy(fixture().join("base/total.py"), head.path().join("total.py")).unwrap();
    let repo = repository(head.path());
    let out = tempfile::tempdir().unwrap();
    assert_eq!(run(repo.path(), &out.path().join("p")), 1);
    let report = read(&out.path().join("p/report.md"));
    assert!(report.contains("❌ broken: fails now"), "{report}");
    assert!(report.contains("the terminal never shows Total: 42.50"), "{report}");
    assert!(!out.path().join("p/proof.mp4").exists());
}
