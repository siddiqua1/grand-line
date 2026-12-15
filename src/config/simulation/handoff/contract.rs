//! The CLI approves named checks. Repository data cannot change the approval.
use super::{
    Handoff, Result, Settings,
    evidence::{CONFIG_CHECK, Record},
    label,
};
use rusqlite::{OptionalExtension, Transaction, TransactionBehavior, params};
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub(crate) const GATE: &str = "all-checks-v1";

impl Settings {
    pub fn approve_contract(
        &mut self,
        scenario: &str,
        project: &str,
        unit: &str,
        expected: i64,
        checks: &[String],
    ) -> Result<Value> {
        let required = checks.iter().collect::<BTreeSet<_>>();
        if !(1..=16).contains(&checks.len()) || required.len() != checks.len() {
            return Err("Approve 1 to 16 distinct check names".into());
        }
        for check in checks {
            label(check)?;
            if check.to_ascii_lowercase().starts_with("builtin.") && check != CONFIG_CHECK {
                return Err("Unknown built-in check".into());
            }
            if !check
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
            {
                return Err("Use simple check names".into());
            }
        }
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let revision = expected.checked_add(1).ok_or("Invalid revision")?;
        let count = tx.execute(
            "INSERT INTO simulated_contract(scenario,project,unit,revision,gate,required)
             SELECT scenario,project,unit,?4,?5,?6 FROM simulated_claim
             WHERE scenario=?1 AND project=?2 AND unit=?3
             AND ?7=(SELECT coalesce(max(revision),0) FROM simulated_contract
                     WHERE scenario=?1 AND project=?2 AND unit=?3)
             AND NOT EXISTS(SELECT 1 FROM simulated_handoff WHERE scenario=?1 AND project=?2
                     AND unit=?3 AND (successor IS NOT NULL OR substr(base,1,4)!='git:'))",
            params![
                scenario,
                project,
                unit,
                revision,
                GATE,
                serde_json::to_string(&required)?,
                expected
            ],
        )?;
        if count != 1 {
            return Err("Missing claim, stale revision or incompatible handoff".into());
        }
        tx.commit()?;
        Ok(
            json!({"scenario":scenario,"project":project,"unit":unit,"contract":revision,"gate":GATE,"required":required}),
        )
    }
}

pub(super) fn verify(
    tx: &Transaction<'_>,
    scenario: &str,
    h: &Handoff<'_>,
    record: Option<&Record>,
) -> Result<Option<i64>> {
    let approval = tx
        .query_row(
            "SELECT revision,gate,required FROM simulated_contract
        WHERE scenario=?1 AND project=?2 AND unit=?3 ORDER BY revision DESC LIMIT 1",
            params![scenario, h.project, h.unit],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            },
        )
        .optional()?;
    match (approval, record) {
        (None, None) => Ok(None),
        (None, Some(_)) => Err("Approve a contract before submitting Git evidence".into()),
        (Some(_), None) => Err("Approved contracts require Git evidence".into()),
        (Some((revision, gate, required)), Some(record)) => {
            let mut names = record
                .checks
                .iter()
                .map(|check| check.name.as_str())
                .collect::<Vec<_>>();
            names.sort_unstable();
            if record.scenario != scenario
                || record.contract != revision
                || record.gate != GATE
                || gate != GATE
                || serde_json::to_string(&names)? != required
            {
                return Err("Evidence does not match the current contract and gate".into());
            }
            Ok(Some(revision))
        }
    }
}

/// Only a newly approved revision can replace the current pending handoff.
/// The previous revision retains its original commit, blob and work reference.
pub(super) fn bind(
    tx: &Transaction<'_>,
    scenario: &str,
    h: &Handoff<'_>,
    record: Option<&Record>,
) -> Result<bool> {
    let Some(revision) = verify(tx, scenario, h, record)? else {
        return Ok(false);
    };
    Ok(tx.execute(
        "UPDATE simulated_contract SET base=?5,blob=?6,pending=?7
        WHERE scenario=?1 AND project=?2 AND unit=?3 AND revision=?4 AND base IS NULL",
        params![
            scenario, h.project, h.unit, revision, h.base, h.evidence, h.pending
        ],
    )? == 1)
}
