use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// `changeproof.toml` at the root of the repository, read from the head commit.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub cli: Option<CliSurface>,
    #[serde(default)]
    pub unit: Option<UnitSurface>,
    #[serde(default)]
    pub app: Option<App>,
    #[serde(default)]
    pub web: Option<WebSurface>,
    #[serde(default)]
    pub api: Option<ApiSurface>,
    #[serde(default)]
    pub film: Film,
    #[serde(default)]
    pub guard: Guard,
}

/// How the film and its page speak.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Film {
    #[serde(default)]
    pub language: Language,
    /// A shell command that reads one sentence on stdin and writes it, spoken, to the WAV file named in
    /// `CHANGEPROOF_VOICE_OUT`. Without one the film is silent.
    #[serde(default)]
    pub voice: Option<String>,
    /// Where a reviewer can try the change, shown at the end.
    #[serde(default)]
    pub preview: Option<String>,
}

/// The language of the words changeproof adds; criteria, steps and the problem stay as written.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    En,
    Nl,
}

/// The application the web and API proofs talk to, built and started on each side in turn.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct App {
    /// A shell command run in the worktree before anything else on that side, such as `npm ci`.
    #[serde(default)]
    pub build: Option<String>,
    /// A shell command that serves the application and keeps running; stopped when the side is done.
    #[serde(default)]
    pub start: Option<String>,
    /// A URL that answers below 400 once the application serves.
    #[serde(default)]
    pub ready: Option<String>,
    /// Seconds to wait for `ready`.
    #[serde(default = "default_ready_seconds")]
    pub ready_seconds: u64,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
}

fn default_ready_seconds() -> u64 {
    120
}

/// Browser proofs: the project's Playwright tests, recorded on both sides. Gherkin scenarios through
/// playwright-bdd are Playwright tests too, and their Given, When and Then become the film's steps.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WebSurface {
    /// The project's Playwright config; changeproof records with it. Without one, `tests` is the test folder.
    #[serde(default)]
    pub config: Option<String>,
    #[serde(default = "default_web_tests")]
    pub tests: String,
    /// Paths taken from the head commit into the base worktree, so the new tests also run on the old code.
    #[serde(default)]
    pub from_head: Vec<String>,
    /// A shell command run after `from_head` and before the tests, such as `npx bddgen`.
    #[serde(default)]
    pub prepare: Option<String>,
    /// Runs only this Playwright project.
    #[serde(default)]
    pub project: Option<String>,
    /// Runs only tests whose title matches this, such as `@proof`.
    #[serde(default)]
    pub grep: Option<String>,
    #[serde(default)]
    pub base_url: Option<String>,
    /// Milliseconds Playwright waits after each action, on top of the pace its cursor sets.
    #[serde(default)]
    pub slow_mo: u32,
    /// A test's title to the criterion it proves, when the title is not the criterion.
    #[serde(default)]
    pub criteria: BTreeMap<String, String>,
    /// CSS selectors whose text never enters a replay. A replay holds the text of the whole page, also what
    /// is out of view. Naming any also masks every input.
    #[serde(default)]
    pub mask: Vec<String>,
}

fn default_web_tests() -> String {
    "proof/web".to_owned()
}

/// HTTP proofs: Hurl files run against the application on both sides.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApiSurface {
    pub proofs: Vec<ApiProof>,
    #[serde(default)]
    pub from_head: Vec<String>,
    /// Hurl variables, such as `host`.
    #[serde(default)]
    pub variables: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApiProof {
    pub file: String,
    pub criterion: String,
}

/// Command-line proofs: VHS tapes, run against a build of each side.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CliSurface {
    /// A shell command that builds the side, run in its worktree before its tapes.
    #[serde(default)]
    pub build: Option<String>,
    pub proofs: Vec<CliProof>,
    /// Patterns for output that changes on every run, such as a duration; blanked before two runs'
    /// screens are compared.
    #[serde(default)]
    pub mask: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CliProof {
    pub tape: String,
    pub criterion: String,
}

/// Unit and regression tests: one command per side that writes a JUnit report.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnitSurface {
    pub command: String,
    pub report: String,
    /// Paths taken from the head commit into the base worktree before the tests run, so the merge
    /// request's new tests also run against the old code. That is what makes a regression test red there.
    #[serde(default)]
    pub from_head: Vec<String>,
    /// A test's id (`classname::name`) to the criterion it proves, when its name is not the criterion.
    #[serde(default)]
    pub criteria: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Guard {
    #[serde(default)]
    pub deny: Vec<String>,
}

impl Config {
    pub fn parse(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| format!("changeproof.toml: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_config_reads_and_an_unknown_key_is_refused() {
        let config = Config::parse(
            r#"
            [cli]
            build = "make"
            mask = ['\d+\.\d+s']
            proofs = [{ tape = "proof/cli/total.tape", criterion = "The total includes every price" }]
            [unit]
            command = "pytest --junitxml=report.xml"
            report = "report.xml"
            from_head = ["tests"]
            criteria = { "tests.test_total::test_every_price" = "The total includes every price" }
            [guard]
            deny = ["@real.example"]
            "#,
        )
        .unwrap();
        assert_eq!(config.cli.unwrap().proofs[0].tape, "proof/cli/total.tape");
        let unit = config.unit.unwrap();
        assert_eq!((unit.criteria.len(), unit.from_head.as_slice()), (1, ["tests".to_owned()].as_slice()));
        assert_eq!(config.guard.deny, ["@real.example"]);
        assert!(Config::parse("[web]\nfolder = \"x\"").unwrap_err().contains("unknown field"));
        let served = Config::parse(
            r#"
            [app]
            build = "npm ci"
            start = "npm start"
            ready = "http://localhost:3000/"
            [web]
            config = "playwright.config.ts"
            prepare = "npx bddgen"
            [api]
            variables = { host = "http://localhost:3000" }
            proofs = [{ file = "proof/api/total.hurl", criterion = "The API totals every price" }]
            "#,
        )
        .unwrap();
        let web = served.web.unwrap();
        assert_eq!((web.tests.as_str(), web.slow_mo, served.app.unwrap().ready_seconds), ("proof/web", 0, 120));
        assert_eq!(served.api.unwrap().proofs[0].file, "proof/api/total.hurl");
    }
}
