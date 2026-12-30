use std::collections::BTreeMap;

use crate::evidence::{Evidence, Outcome, Proof, Side, Surface};

/// What one proof shows about the change, from its runs on both sides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Failed or observed something else on base, passed on head.
    Shown,
    /// Did not exist on base, passes on head.
    ShownByNewProof,
    /// Passed on both sides with the same observation: the change keeps it working.
    StillHolds,
    /// Failed on head: the merge request breaks what it claims.
    Broken,
    /// Never ran on head, or was skipped there.
    NotRun,
}

/// A proof's verdict with what the report needs to say about it.
#[derive(Debug, Clone, PartialEq)]
pub struct Judged<'a> {
    pub id: &'a str,
    pub criterion: &'a str,
    pub surface: Surface,
    pub verdict: Verdict,
    pub before: Option<&'a Proof>,
    pub after: Option<&'a Proof>,
}

/// Judges every proof in the evidence, ordered by proof id so the result never depends on adapter order.
#[must_use]
pub fn judge(evidence: &Evidence) -> Vec<Judged<'_>> {
    let mut pairs: BTreeMap<&str, (Option<&Proof>, Option<&Proof>)> = BTreeMap::new();
    for proof in &evidence.proofs {
        let entry = pairs.entry(proof.id.as_str()).or_default();
        match proof.side {
            Side::Before => entry.0 = Some(proof),
            Side::After => entry.1 = Some(proof),
        }
    }
    pairs
        .into_iter()
        .filter_map(|(id, (before, after))| {
            let any = after.or(before)?;
            Some(Judged { id, criterion: &any.criterion, surface: any.surface, verdict: decide(before, after), before, after })
        })
        .collect()
}

fn decide(before: Option<&Proof>, after: Option<&Proof>) -> Verdict {
    let Some(after) = after else { return Verdict::NotRun };
    match after.outcome {
        Outcome::Skipped => Verdict::NotRun,
        Outcome::Failed => Verdict::Broken,
        Outcome::Passed => match before {
            None => Verdict::ShownByNewProof,
            Some(b) if b.outcome != Outcome::Passed => Verdict::Shown,
            Some(b) if b.observed.is_some() && b.observed != after.observed => Verdict::Shown,
            Some(_) => Verdict::StillHolds,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::evidence::EVIDENCE_VERSION;

    fn proof(id: &str, side: Side, outcome: Outcome, observed: Option<&str>) -> Proof {
        Proof {
            id: id.into(),
            surface: Surface::Web,
            criterion: format!("criterion {id}"),
            side,
            outcome,
            steps: vec![],
            media: None,
            detail: None,
            observed: observed.map(Into::into),
        }
    }

    fn verdicts(proofs: Vec<Proof>) -> Vec<(String, Verdict)> {
        let evidence = Evidence { version: EVIDENCE_VERSION, base: "a".into(), head: "b".into(), proofs };
        judge(&evidence).into_iter().map(|j| (j.id.to_owned(), j.verdict)).collect()
    }

    #[test]
    fn a_proof_that_fails_before_and_passes_after_shows_the_change() {
        let v = verdicts(vec![proof("p", Side::Before, Outcome::Failed, None), proof("p", Side::After, Outcome::Passed, None)]);
        assert_eq!(v, [("p".into(), Verdict::Shown)]);
    }

    #[test]
    fn passing_on_both_sides_is_not_a_change() {
        let v = verdicts(vec![proof("p", Side::Before, Outcome::Passed, None), proof("p", Side::After, Outcome::Passed, None)]);
        assert_eq!(v, [("p".into(), Verdict::StillHolds)]);
    }

    #[test]
    fn a_different_observation_on_both_passing_sides_shows_the_change() {
        let v =
            verdicts(vec![proof("p", Side::Before, Outcome::Passed, Some("old")), proof("p", Side::After, Outcome::Passed, Some("new"))]);
        assert_eq!(v, [("p".into(), Verdict::Shown)]);
    }

    #[test]
    fn failing_after_is_broken_whatever_happened_before() {
        for before in [Outcome::Passed, Outcome::Failed] {
            let v = verdicts(vec![proof("p", Side::Before, before, None), proof("p", Side::After, Outcome::Failed, None)]);
            assert_eq!(v, [("p".into(), Verdict::Broken)]);
        }
    }

    #[test]
    fn a_new_proof_a_missing_after_and_a_skip_are_told_apart() {
        let v = verdicts(vec![
            proof("new", Side::After, Outcome::Passed, None),
            proof("gone", Side::Before, Outcome::Passed, None),
            proof("skip", Side::Before, Outcome::Failed, None),
            proof("skip", Side::After, Outcome::Skipped, None),
        ]);
        assert_eq!(v, [("gone".into(), Verdict::NotRun), ("new".into(), Verdict::ShownByNewProof), ("skip".into(), Verdict::NotRun)]);
    }
}
