use serde::{Deserialize, Serialize};

/// The version of `evidence.json` this crate reads and writes.
pub const EVIDENCE_VERSION: u32 = 1;

/// Everything every adapter recorded for one commit pair.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Evidence {
    pub version: u32,
    pub base: String,
    pub head: String,
    pub proofs: Vec<Proof>,
}

/// One proof run on one side.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Proof {
    pub id: String,
    pub surface: Surface,
    pub criterion: String,
    pub side: Side,
    pub outcome: Outcome,
    #[serde(default)]
    pub steps: Vec<Step>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// What the proof observed, reduced to a comparable value: a response body hash, a terminal text hash.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub text: String,
    pub start: f64,
    pub end: f64,
    pub outcome: Outcome,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub still: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Surface {
    Web,
    Behaviour,
    Cli,
    Api,
    Unit,
    Visual,
    Unseen,
    Architecture,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Before,
    After,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Passed,
    Failed,
    Skipped,
}

impl Evidence {
    pub fn parse(json: &str) -> Result<Self, EvidenceError> {
        let evidence: Self = serde_json::from_str(json).map_err(|e| EvidenceError::Invalid(e.to_string()))?;
        if evidence.version != EVIDENCE_VERSION {
            return Err(EvidenceError::Version(evidence.version));
        }
        Ok(evidence)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EvidenceError {
    Invalid(String),
    Version(u32),
}

impl std::fmt::Display for EvidenceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(why) => write!(f, "evidence.json is not valid: {why}"),
            Self::Version(v) => write!(f, "evidence.json has version {v}; this changeproof reads version {EVIDENCE_VERSION}"),
        }
    }
}

impl std::error::Error for EvidenceError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_field_or_version_is_refused() {
        let ok = r#"{"version":1,"base":"a","head":"b","proofs":[]}"#;
        assert!(Evidence::parse(ok).is_ok());
        assert_eq!(Evidence::parse(r#"{"version":2,"base":"a","head":"b","proofs":[]}"#), Err(EvidenceError::Version(2)));
        assert!(matches!(Evidence::parse(r#"{"version":1,"base":"a","head":"b","proofs":[],"extra":1}"#), Err(EvidenceError::Invalid(_))));
    }
}
