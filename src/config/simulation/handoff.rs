//! Synthetic checkpoint references only. No transcript, file or command transfer.
use super::{Claim, Decision, Result, Settings, balances, label, policy};
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use serde::Serialize;
use serde_json::{Value, json};

#[derive(Serialize)]
pub struct Handoff<'a> {
    pub project: &'a str,
    pub unit: &'a str,
    pub base: &'a str,
    pub evidence: &'a str,
    pub pending: &'a str,
}

impl Settings {
    pub fn checkpoint(&mut self, scenario: &str, handoff: Handoff<'_>) -> Result<Value> {
        let Handoff {
            project,
            unit,
            base,
            evidence,
            pending,
        } = handoff;
        for field in [scenario, project, unit, base, evidence, pending] {
            label(field)?
        }
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let inserted = tx.execute(
            "INSERT INTO simulated_handoff(scenario,project,unit,base,evidence,pending)
             SELECT scenario,project,unit,?4,?5,?6 FROM simulated_claim
             WHERE scenario=?1 AND project=?2 AND unit=?3
             ON CONFLICT(scenario,project,unit) DO NOTHING",
            params![scenario, project, unit, base, evidence, pending],
        )?;
        if inserted == 0 {
            let matches: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM simulated_handoff WHERE scenario=?1 AND project=?2
                 AND unit=?3 AND base=?4 AND evidence=?5 AND pending=?6)",
                params![scenario, project, unit, base, evidence, pending],
                |r| r.get(0),
            )?;
            if !matches {
                return Err("Missing claim or conflicting checkpoint".into());
            }
        }
        tx.commit()?;
        Ok(json!({"checkpoint":handoff,"created":inserted==1}))
    }

    pub fn resume(
        &mut self,
        scenario: &str,
        project: &str,
        unit: &str,
        base: &str,
        successor: &str,
        points: u8,
    ) -> Result<Value> {
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let (role, provider, revision, evidence, pending, existing) = tx
            .query_row(
                "SELECT c.role,c.provider,c.revision,h.evidence,h.pending,h.successor
             FROM simulated_handoff h JOIN simulated_claim c USING(scenario,project,unit)
             WHERE h.scenario=?1 AND h.project=?2 AND h.unit=?3 AND h.base=?4",
                params![scenario, project, unit, base],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, Option<String>>(5)?,
                    ))
                },
            )
            .optional()?
            .ok_or("Missing checkpoint or base mismatch")?;
        let checkpoint = Handoff {
            project,
            unit,
            base,
            evidence: &evidence,
            pending: &pending,
        };
        let (active, config) = policy(&tx)?;
        if let Some(existing) = &existing {
            if existing != successor {
                return Err("Checkpoint already resumed by another unit".into());
            }
        } else if active != revision {
            return Err("Routing policy changed. Reassessment required before resuming.".into());
        }
        let claim = Claim {
            project,
            unit: successor,
            role: &role,
            points,
        };
        let mut capacity = balances(&tx, scenario, &config)?;
        let decision = claim.apply(
            &tx,
            scenario,
            &config,
            revision,
            &mut capacity,
            Some(&provider),
        )?;
        match (&decision, existing.is_some()) {
            (Decision::Replay { .. }, true) | (Decision::Blocked { .. }, false) => {}
            (Decision::Replay { .. }, false) => return Err("Successor must be a fresh unit".into()),
            (_, true) => return Err("Recorded successor allocation missing".into()),
            (Decision::Claimed { .. }, false) => {
                tx.execute(
                    "UPDATE simulated_handoff SET successor=?4
                         WHERE scenario=?1 AND project=?2 AND unit=?3",
                    params![scenario, project, unit, successor],
                )?;
            }
        }
        tx.commit()?;
        Ok(
            json!({"checkpoint":checkpoint,"source_provider":provider,"successor":successor,"decision":decision}),
        )
    }
}
