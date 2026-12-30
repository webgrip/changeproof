use std::collections::BTreeMap;

use serde::Deserialize;

/// `changeproof.toml` at the root of the repository, read from the head commit.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub cli: Option<CliSurface>,
    #[serde(default)]
    pub unit: Option<UnitSurface>,
    #[serde(default)]
    pub guard: Guard,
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
        assert!(Config::parse("[web]\ntests = \"x\"").unwrap_err().contains("unknown field"));
    }
}
