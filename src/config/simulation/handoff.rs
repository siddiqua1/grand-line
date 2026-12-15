//! Synthetic allocations with either label-only or Git-backed evidence.
mod contract;
pub(super) use contract::GATE;
mod evidence;
use super::{Claim, Decision, Result, Settings, balances, label, policy};
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use serde::Serialize;
use serde_json::{Value, json};
use std::path::Path;

#[derive(Serialize)]
pub struct Handoff<'a> {
    pub project: &'a str,
    pub unit: &'a str,
    pub base: &'a str,
    pub evidence: &'a str,
    pub pending: &'a str,
}

pub enum Base<'a> {
    Label(&'a str),
    Repository(&'a Path),
}

enum Action<'a> {
    Reassess { contract: Option<i64>, policy: i64 },
    Resume { successor: &'a str, points: u8 },
}

fn clear_failure(
    tx: &rusqlite::Transaction<'_>,
    scenario: &str,
    project: &str,
    unit: &str,
) -> Result<()> {
    tx.execute(
        "DELETE FROM simulated_inspection_failure
        WHERE scenario=?1 AND project=?2 AND unit=?3",
        params![scenario, project, unit],
    )?;
    Ok(())
}

impl Settings {
    fn inspect_resume(
        &self,
        scenario: &str,
        project: &str,
        unit: &str,
        repo: &Path,
    ) -> Result<evidence::Pin> {
        // Snapshot the target before Git I/O without holding the SQLite writer.
        let (base, blob): (String, String) = self
            .0
            .query_row(
                "SELECT base,evidence FROM simulated_handoff
             WHERE scenario=?1 AND project=?2 AND unit=?3 AND substr(base,1,4)='git:'",
                params![scenario, project, unit],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?
            .ok_or("Missing Git checkpoint")?;
        let result = evidence::inspect(repo, project, unit).and_then(|pin| {
            if pin.base != base || pin.evidence != blob {
                return Err("Git snapshot differs from checkpoint".into());
            }
            Ok(pin)
        });
        if result.is_err() {
            self.0.execute(
                "INSERT INTO simulated_inspection_failure(scenario,project,unit,revision)
                 SELECT a.scenario,a.project,a.unit,a.revision
                 FROM simulated_contract a JOIN simulated_handoff h USING(scenario,project,unit)
                 WHERE a.scenario=?1 AND a.project=?2 AND a.unit=?3 AND h.successor IS NULL
                   AND a.base=h.base AND a.blob=h.evidence AND h.base=?4 AND h.evidence=?5
                 ON CONFLICT DO NOTHING",
                params![scenario, project, unit, base, blob],
            )?;
        }
        result
    }

    pub fn checkpoint_git(
        &mut self,
        scenario: &str,
        project: &str,
        unit: &str,
        repo: &Path,
        pending: &str,
    ) -> Result<Value> {
        let pin = evidence::inspect(repo, project, unit)?;
        self.save(
            scenario,
            Handoff {
                project,
                unit,
                base: &pin.base,
                evidence: &pin.evidence,
                pending,
            },
            Some(&pin.record),
        )
    }
    pub fn checkpoint(&mut self, scenario: &str, handoff: Handoff<'_>) -> Result<Value> {
        if handoff.base.starts_with("git:") {
            return Err("Use checkpoint-git for Git-backed evidence".into());
        }
        self.save(scenario, handoff, None)
    }

    fn save(
        &mut self,
        scenario: &str,
        handoff: Handoff<'_>,
        record: Option<&evidence::Record>,
    ) -> Result<Value> {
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
        let replacement = contract::bind(&tx, scenario, &handoff, record)?;
        let inserted = tx.execute(
            "INSERT INTO simulated_handoff(scenario,project,unit,base,evidence,pending)
             SELECT scenario,project,unit,?4,?5,?6 FROM simulated_claim
             WHERE scenario=?1 AND project=?2 AND unit=?3
             ON CONFLICT(scenario,project,unit) DO UPDATE SET
             base=excluded.base,evidence=excluded.evidence,pending=excluded.pending
             WHERE ?7 AND simulated_handoff.successor IS NULL",
            params![
                scenario,
                project,
                unit,
                base,
                evidence,
                pending,
                replacement
            ],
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
        if let Some(record) = record {
            clear_failure(&tx, scenario, project, unit)?;
            let local = record.verified.len();
            tx.execute(
                "INSERT INTO simulated_verification(scenario,project,unit,revision,local,reported)
                 VALUES (?1,?2,?3,?4,?5,?6)
                 ON CONFLICT(scenario,project,unit,revision) DO NOTHING",
                params![
                    scenario,
                    project,
                    unit,
                    record.contract,
                    local,
                    record.checks.len() - local
                ],
            )?;
        }
        tx.commit()?;
        let verified = record.map_or(&[][..], |r| r.verified.as_slice());
        Ok(json!({"checkpoint":handoff,"created":inserted==1,"verified":verified}))
    }

    pub fn resume(
        &mut self,
        scenario: &str,
        project: &str,
        unit: &str,
        source: Base<'_>,
        successor: &str,
        points: u8,
    ) -> Result<Value> {
        self.transfer(
            scenario,
            project,
            unit,
            source,
            Action::Resume { successor, points },
        )
    }

    pub fn reassess(
        &mut self,
        scenario: &str,
        project: &str,
        unit: &str,
        source: Base<'_>,
        contract: Option<i64>,
        policy: i64,
    ) -> Result<Value> {
        self.transfer(
            scenario,
            project,
            unit,
            source,
            Action::Reassess { contract, policy },
        )
    }

    fn transfer(
        &mut self,
        scenario: &str,
        project: &str,
        unit: &str,
        source: Base<'_>,
        action: Action<'_>,
    ) -> Result<Value> {
        let pin;
        let (base, observed) = match source {
            Base::Label(label) if label.starts_with("git:") => {
                return Err("Use resume-git to recheck the repository".into());
            }
            Base::Label(label) => (label, None),
            Base::Repository(repo) => {
                pin = self.inspect_resume(scenario, project, unit, repo)?;
                (pin.base.as_str(), Some(&pin))
            }
        };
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
        if observed.is_some_and(|pin| pin.evidence != evidence) {
            return Err("Checkpoint evidence has changed".into());
        }
        let checkpoint = Handoff {
            project,
            unit,
            base,
            evidence: &evidence,
            pending: &pending,
        };
        let contract =
            contract::verify(&tx, scenario, &checkpoint, observed.map(|pin| &pin.record))?;
        let (active, config) = policy(&tx)?;
        let (successor, points) = match action {
            Action::Reassess {
                contract: expected,
                policy,
            } => {
                if existing.is_some()
                    || active == revision
                    || active != policy
                    || expected != contract
                {
                    return Err(
                        "Expected a pending handoff, matching contract and changed active policy"
                            .into(),
                    );
                }
                let routes: Vec<_> = config
                    .routes(&role, Some(&provider))?
                    .map(|(name, _)| name)
                    .collect();
                if routes.is_empty() {
                    return Err("No later provider in the active policy".into());
                }
                let changed = tx.execute(
                    "INSERT INTO simulated_reassessment(scenario,project,unit,contract,policy)
                     VALUES(?1,?2,?3,?4,?5)
                     ON CONFLICT(scenario,project,unit) DO UPDATE SET
                       contract=excluded.contract,policy=excluded.policy
                     WHERE contract IS NOT excluded.contract OR policy!=excluded.policy",
                    params![scenario, project, unit, contract, policy],
                )?;
                if changed > 0 {
                    tx.execute("DELETE FROM simulated_capacity_block WHERE scenario=?1 AND project=?2 AND unit=?3",
                        params![scenario, project, unit])?;
                }
                clear_failure(&tx, scenario, project, unit)?;
                tx.commit()?;
                return Ok(
                    json!({"source_revision":revision,"policy":policy,"contract":contract,"routes":routes}),
                );
            }
            Action::Resume { successor, points } => (successor, points),
        };
        if let Some(existing) = &existing {
            if existing != successor {
                return Err("Checkpoint already resumed by another unit".into());
            }
        } else if active != revision && !tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM simulated_reassessment WHERE scenario=?1 AND project=?2
                AND unit=?3 AND contract IS ?4 AND policy=?5)",
            params![scenario,project,unit,contract,active],|r|r.get::<_,bool>(0))? {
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
            active,
            &mut capacity,
            Some(&provider),
        )?;
        match (&decision, existing.is_some()) {
            (Decision::Replay { .. }, true) => {}
            (Decision::Blocked { .. }, false) => {
                tx.execute(
                    "INSERT INTO simulated_capacity_block(scenario,project,unit,contract,requested)
                     VALUES(?1,?2,?3,?4,?5)
                     ON CONFLICT(scenario,project,unit) DO UPDATE SET
                        contract=excluded.contract,requested=excluded.requested
                     WHERE contract IS NOT excluded.contract OR requested!=excluded.requested",
                    params![scenario, project, unit, contract, points],
                )?;
            }
            (Decision::Replay { .. }, false) => return Err("Successor must be a fresh unit".into()),
            (_, true) => return Err("Recorded successor allocation missing".into()),
            (Decision::Claimed { .. }, false) => {
                tx.execute(
                    "DELETE FROM simulated_capacity_block WHERE scenario=?1 AND project=?2 AND unit=?3",
                    params![scenario,project,unit],
                )?;
                tx.execute(
                    "UPDATE simulated_handoff SET successor=?4
                         WHERE scenario=?1 AND project=?2 AND unit=?3",
                    params![scenario, project, unit, successor],
                )?;
            }
        }
        if observed.is_some() {
            clear_failure(&tx, scenario, project, unit)?;
        }
        tx.commit()?;
        Ok(
            json!({"checkpoint":checkpoint,"source_provider":provider,"successor":successor,"decision":decision}),
        )
    }
}
