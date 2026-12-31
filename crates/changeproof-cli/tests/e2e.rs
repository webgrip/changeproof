use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, MutexGuard, PoisonError};

static SHOP_PORT: Mutex<()> = Mutex::new(());

/// The shop listens on one fixed port, so only one test at a time may start it.
fn shop_port() -> MutexGuard<'static, ()> {
    SHOP_PORT.lock().unwrap_or_else(PoisonError::into_inner)
}

fn fixture() -> PathBuf {
    shop_or("cli-total")
}

fn shop_or(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").join(name)
}

fn tools_present() -> bool {
    let has = |tool: &str, arg: &str| Command::new(tool).arg(arg).output().is_ok_and(|o| o.status.success());
    let pytest = Command::new("python3").args(["-m", "pytest", "--version"]).output().is_ok_and(|o| o.status.success());
    let all = has("vhs", "--version") && has("ffmpeg", "-version") && pytest;
    assert!(all || std::env::var_os("CHANGEPROOF_E2E").is_none(), "CHANGEPROOF_E2E is set, but vhs, ffmpeg or pytest is missing");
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
    repository_of(&fixture(), head)
}

fn repository_of(fixture: &Path, head: &Path) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["init", "-q", "-b", "main"]);
    git(dir.path(), &["config", "user.email", "fixture@example.test"]);
    git(dir.path(), &["config", "user.name", "Fixture"]);
    copy(&fixture.join("base"), dir.path());
    git(dir.path(), &["add", "-A"]);
    git(dir.path(), &["commit", "-q", "-m", "base"]);
    copy(head, dir.path());
    git(dir.path(), &["add", "-A"]);
    git(dir.path(), &["commit", "-q", "-m", "head"]);
    dir
}

fn run(repo: &Path, out: &Path) -> i32 {
    run_with(repo, out, &fixture().join("description.md"))
}

fn run_with(repo: &Path, out: &Path, description: &Path) -> i32 {
    Command::new(env!("CARGO_BIN_EXE_changeproof"))
        .args(["run", "--base", "HEAD~1", "--repo"])
        .arg(repo)
        .arg("--out")
        .arg(out)
        .arg("--description")
        .arg(description)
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
    assert!(
        report.contains("| The total includes every price | command line | ✅ shown: failed before (the terminal never shows Total: 42.50), passes now |"),
        "{report}"
    );
    assert!(report.contains("| The total includes every price | test | ✅ shown: failed before ("), "{report}");
    assert!(report.contains("1 other test passed before and still passes."), "{report}");
    assert!(report.contains("### Without proof\n\n- Totals print with two decimals"), "{report}");
    assert!(read(&a.join("before/cli/total.txt")).contains("Total: 30.00"));
    assert!(read(&a.join("after/cli/total.txt")).contains("Total: 42.50"));
    assert!(a.join("proof.mp4").metadata().unwrap().len() > 10_000);

    for same in ["evidence.json", "report.md"] {
        assert_eq!(read(&a.join(same)), read(&b.join(same)), "{same} differs between two runs of one commit pair");
    }
    for screen in ["before/cli/total.txt", "after/cli/total.txt"] {
        let last = |dir: &Path| changeproof_core::tape::last_frame(&read(&dir.join(screen)));
        assert_eq!(last(&a), last(&b), "the last screen of {screen} differs between two runs of one commit pair");
    }
}

#[test]
fn a_fix_that_does_not_work_is_broken_fails_the_run_and_is_filmed_failing() {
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
    assert!(out.path().join("p/proof.mp4").exists(), "a criterion that still fails gets a chapter that ends in red");
    assert!(out.path().join("p/film-sheet.png").exists());
}

fn web_tools_present(tools: &[(&str, &str)]) -> bool {
    let has = |tool: &str, arg: &str| Command::new(tool).arg(arg).output().is_ok_and(|o| o.status.success());
    let missing: Vec<&str> = tools.iter().filter(|(tool, arg)| !has(tool, arg)).map(|(tool, _)| *tool).collect();
    assert!(missing.is_empty() || std::env::var_os("CHANGEPROOF_E2E").is_none(), "CHANGEPROOF_E2E is set, but {missing:?} cannot run");
    missing.is_empty()
}

#[test]
fn a_shop_fix_is_shown_in_the_browser_in_a_scenario_by_the_api_and_on_screen() {
    if !web_tools_present(&[("npm", "--version"), ("hurl", "--version"), ("ffmpeg", "-version")]) {
        return;
    }
    let _port = shop_port();
    let shop = shop_or("web-cart");
    let repo = repository_of(&shop, &shop.join("head"));
    let out = tempfile::tempdir().unwrap();
    let package = out.path().join("p");
    assert_eq!(run_with(repo.path(), &package, &shop.join("description.md")), 0);

    let report = read(&package.join("report.md"));
    for row in [
        "| The cart total includes every item | screen | ✅ shown: failed before (expected “€42.50”, the page showed “€30.00”), passes now |",
        "| The cart total includes every item | screen picture | ✅ changed: less than 0.1% of the screen changed |",
        "| The API totals every price | HTTP API | ✅ shown: failed before (jsonpath \"$.total\" == 42.5, but got integer <30>), passes now |",
        "| A single item costs what its price says | behaviour | ✅ shown: failed before (expected “€12.50”, the page showed “€0.00”), passes now |",
    ] {
        assert!(report.contains(row), "{row}\n{report}");
    }
    let evidence = read(&package.join("evidence.json"));
    for step in ["Open the shop", "Given I open the shop", "Then the total is €12.50", "GET /api/total?prices=10,20,12.5 → 200"] {
        assert!(evidence.contains(step), "{step}");
    }
    assert!(read(&package.join("before/api/total.txt")).contains("\"total\": 30"));
    assert!(read(&package.join("after/api/total.txt")).contains("\"total\": 42.5"));
    for picture in ["specs-the-cart-total-includes-every-item-changed.png", "specs-the-cart-total-includes-every-item-zoom-after.png"] {
        assert!(package.join("after/web").join(picture).exists(), "{picture}");
    }
    assert!(
        read(&package.join("card.md"))
            .contains("| The cart total includes every item | ❌ Expected “€42.50”, the page showed “€30.00” | ✅ The total is €42.50 |")
    );
    assert!(package.join("card.png").exists());
    let ploeg = read(&package.join("report.json"));
    assert!(ploeg.contains("\"seconds\""), "{ploeg}");
    assert!(package.join("proof.mp4").metadata().unwrap().len() > 100_000);
    assert!(package.join("film-sheet.png").exists());
    let page = read(&package.join("proof.html"));
    assert!(page.contains("connect-src 'none'") || page.contains("default-src 'none'"), "the page may not reach the network");
    let story = read(&package.join("story.json"));
    let told: serde_json::Value = serde_json::from_str(&story).unwrap();
    let lessons = told["lessons"].as_array().unwrap();
    assert!(!lessons.is_empty() && lessons.iter().all(|l| l["levels"].as_array().is_some_and(|v| v.len() == 4)), "{lessons:?}");
    for said in ["Off-by-one error", "server.mjs", "A single item costs what its price says"] {
        assert!(story.contains(said), "{said}\n{story}");
    }
    let replay = read(&package.join("after/web/specs-the-cart-total-includes-every-item.replay.json"));
    for kept in ["\"dark\":false", "Add Coffee mug", "GET /api/total"] {
        assert!(replay.contains(kept), "the replay lost {kept}");
    }
    assert!(!told["scenes"].to_string().contains("cart.mjs"), "the proof itself is not the change");
    for side in ["before", "after"] {
        assert!(package.join(side).join("web/specs-the-cart-total-includes-every-item.replay.json").exists(), "{side}");
    }
    let seconds = film_seconds(&package.join("proof.mp4"));
    assert!((15.0..60.0).contains(&seconds), "the film takes {seconds} s");
}

#[test]
fn a_screen_is_compared_after_its_fades_are_over_and_a_package_is_drawn_again_from_a_relative_path() {
    if !web_tools_present(&[("npm", "--version"), ("ffmpeg", "-version")]) {
        return;
    }
    let _port = shop_port();
    let shop = shop_or("web-cart");
    let head = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(head.path().join("proof/web")).unwrap();
    for (name, text) in [
        (
            "changeproof.toml",
            "[app]\nbuild = \"npm ci --no-audit --no-fund --loglevel=error\"\nstart = \"npm start\"\nready = \"http://localhost:3000/\"\n\n[web]\nconfig = \"playwright.config.mjs\"\nfrom_head = [\"proof\", \"playwright.config.mjs\"]\n",
        ),
        ("playwright.config.mjs", "export default { testDir: 'proof/web', use: { baseURL: 'http://localhost:3000' } };\n"),
        ("proof/web/fade.spec.mjs", FADE),
    ] {
        std::fs::write(head.path().join(name), text).unwrap();
    }
    let repo = repository_of(&shop, head.path());
    let description = head.path().join("description.md");
    std::fs::write(&description, "A curtain falls slowly.\n\n## Done when\n\n- The curtain falls\n").unwrap();
    let out = tempfile::tempdir().unwrap();
    let package = out.path().join("p");
    assert_eq!(run_with(repo.path(), &package, &description), 0);
    let screen = std::fs::read_dir(package.join("after/web"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.to_string_lossy().ends_with("the-curtain-falls.png"))
        .unwrap();
    assert_eq!(image::open(screen).unwrap().to_rgb8().get_pixel(640, 360).0, [0, 0, 0], "the curtain was caught halfway");

    let drawn = Command::new(env!("CARGO_BIN_EXE_changeproof"))
        .current_dir(out.path())
        .args(["compose", "p", "--description"])
        .arg(&description)
        .output()
        .unwrap();
    assert!(drawn.status.success(), "{}", String::from_utf8_lossy(&drawn.stderr));
}

const FADE: &str = "\
import { test } from '@playwright/test';

test('The curtain falls', async ({ page }) => {
  await test.step('Pull the cord', async () => {
    await page.goto('/');
    await page.evaluate(() => {
      const curtain = document.createElement('div');
      curtain.style.cssText = 'position:fixed;inset:0;background:#000;opacity:0;transition:opacity 60s';
      document.body.append(curtain);
      curtain.offsetTop;
      curtain.style.opacity = 1;
    });
  });
});
";

fn film_seconds(film: &Path) -> f64 {
    let output =
        Command::new("ffprobe").args(["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0"]).arg(film).output().unwrap();
    String::from_utf8_lossy(&output.stdout).trim().parse().unwrap()
}
