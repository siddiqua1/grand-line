//! One synthetic quota window per scenario, shared across projects and roles.
use super::{Config, Role, Settings, validate_settings};
use rusqlite::{OptionalExtension, Transaction, TransactionBehavior, params};
use serde::Serialize;
use serde_json::{Value, json};
use std::{collections::BTreeMap, error::Error};

type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;

pub struct Claim<'a> {
    pub project: &'a str,
    pub unit: &'a str,
    pub role: &'a str,
    pub points: u8,
}

#[derive(Serialize)]
struct Balance {
    used: u8,
    reserved: u8,
    available: u8,
}

fn label(value: &str) -> Result<()> {
    if value.trim().is_empty() || value.len() > 128 || value.chars().any(char::is_control) {
        return Err("Expected a nonempty label up to 128 bytes".into());
    }
    Ok(())
}

fn balances(
    tx: &Transaction<'_>,
    scenario: &str,
    config: &Config,
) -> Result<BTreeMap<String, Balance>> {
    let mut result = BTreeMap::new();
    let mut usage = tx.prepare(
        "SELECT coalesce(sum(points),0) FROM simulated_claim
                             WHERE scenario=?1 AND provider=?2",
    )?;
    for route in config
        .profiles
        .values()
        .chain(config.fallbacks.values().flatten())
        .chain(config.provider_reserves.keys())
    {
        let provider = route.name();
        if result.contains_key(provider) {
            continue;
        }
        let used = usage.query_row([scenario, provider], |r| r.get(0))?;
        let reserved = config
            .provider_reserves
            .get(route)
            .copied()
            .unwrap_or_default();
        result.insert(
            provider.to_owned(),
            Balance {
                used,
                reserved,
                available: (100 - reserved).saturating_sub(used),
            },
        );
    }
    Ok(result)
}

#[derive(Serialize)]
#[serde(tag = "state", rename_all = "lowercase")]
enum Decision {
    Replay {
        provider: String,
        revision: i64,
        fallback: bool,
    },
    Claimed {
        provider: &'static str,
        revision: i64,
        fallback: bool,
        skipped: Vec<Value>,
    },
    Blocked {
        skipped: Vec<Value>,
    },
}

impl Claim<'_> {
    fn apply(
        &self,
        tx: &Transaction<'_>,
        scenario: &str,
        config: &Config,
        revision: i64,
        balances: &mut BTreeMap<String, Balance>,
        after: Option<&str>,
    ) -> Result<Decision> {
        let Claim {
            project,
            unit,
            role,
            points,
        } = *self;
        label(project)?;
        label(unit)?;
        if !(1..=100).contains(&points) {
            return Err("Expected 1 to 100 capacity points".into());
        }
        let previous = tx
            .query_row(
                "SELECT role,points,provider,revision,fallback FROM simulated_claim
             WHERE scenario=?1 AND project=?2 AND unit=?3",
                params![scenario, project, unit],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, u8>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, i64>(3)?,
                        r.get::<_, bool>(4)?,
                    ))
                },
            )
            .optional()?;
        if let Some((prior_role, cost, provider, version, fallback)) = previous {
            if role != prior_role || cost != points {
                return Err("Unit already claimed with different role or cost".into());
            }
            return Ok(Decision::Replay {
                provider,
                revision: version,
                fallback,
            });
        }

        let key: Role = serde_json::from_value(json!(role)).map_err(|_| "Unknown role")?;
        let primary = config
            .profiles
            .get(&key)
            .ok_or("Role has no active profile")?;
        let mut routes =
            std::iter::once(primary).chain(config.fallbacks.get(&key).into_iter().flatten());
        if let Some(provider) = after
            && !routes.any(|route| route.name() == provider)
        {
            return Err("Source route is absent from the approved policy".into());
        }
        let mut skipped = Vec::new();
        for route in routes {
            let provider = route.name();
            let balance = balances
                .get_mut(provider)
                .ok_or("Missing provider balance")?;
            if points > balance.available {
                skipped.push(json!({"provider":provider,"available":balance.available,"reserved":balance.reserved}));
                continue;
            }
            let fallback = route != primary;
            tx.execute(
                "INSERT INTO simulated_claim(scenario,project,unit,role,provider,points,revision,fallback)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
                params![scenario,project,unit,role,provider,points,revision,fallback])?;
            balance.used += points;
            balance.available -= points;
            return Ok(Decision::Claimed {
                provider,
                revision,
                fallback,
                skipped,
            });
        }
        Ok(Decision::Blocked { skipped })
    }
}

fn policy(tx: &Transaction<'_>) -> Result<(i64, Config)> {
    let (revision, raw): (i64, Option<String>) =
        tx.query_row("SELECT revision,active FROM settings WHERE id=1", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?;
    let raw = raw.ok_or("Activate a reviewed configuration before simulating")?;
    let config: Config = serde_json::from_str(&raw).map_err(|_| "Invalid saved configuration")?;
    validate_settings(&config)?;

    Ok((revision, config))
}

mod handoff;
pub use handoff::{Base, Handoff};

impl Settings {
    /// Serialize claims and policy changes across CLI processes.
    pub fn simulate(&mut self, scenario: &str, request: Option<Claim<'_>>) -> Result<Value> {
        label(scenario)?;
        let mode = if request.is_some() {
            TransactionBehavior::Immediate
        } else {
            TransactionBehavior::Deferred
        };
        let tx = self.0.transaction_with_behavior(mode)?;

        let (revision, config) = policy(&tx)?;
        let mut balances = balances(&tx, scenario, &config)?;
        let decision = match request {
            Some(claim) => {
                Some(claim.apply(&tx, scenario, &config, revision, &mut balances, None)?)
            }
            None => None,
        };
        let mut projects = BTreeMap::<String, BTreeMap<String, u8>>::new();
        {
            let mut query = tx.prepare(
                "SELECT project,provider,sum(points) FROM simulated_claim
                                    WHERE scenario=?1 GROUP BY project,provider",
            )?;
            let mut rows = query.query([scenario])?;
            while let Some(row) = rows.next()? {
                projects
                    .entry(row.get(0)?)
                    .or_default()
                    .insert(row.get(1)?, row.get(2)?);
            }
        }
        let recent = tx
            .prepare(
                "SELECT c.project, c.unit, c.role, c.provider, c.points, c.revision, c.fallback, h.unit
             FROM simulated_claim c LEFT JOIN simulated_handoff h
             ON h.scenario=c.scenario AND h.project=c.project AND h.successor=c.unit
             WHERE c.scenario=?1 ORDER BY c.rowid DESC LIMIT 10",
            )?
            .query_map([scenario], |row| {
                Ok(json!({
                    "project": row.get::<_,String>(0)?,
                    "unit": row.get::<_,String>(1)?,
                    "role": row.get::<_,String>(2)?,
                    "provider": row.get::<_,String>(3)?,
                    "points": row.get::<_,u8>(4)?,
                    "revision": row.get::<_,i64>(5)?,
                    "fallback": row.get::<_,bool>(6)?,
                    "resumed_from": row.get::<_,Option<String>>(7)?
                }))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let pending = tx
            .prepare(
                "SELECT h.project,h.unit,c.revision,substr(h.base,1,4)='git:',
                    a.revision,a.base IS h.base AND a.blob IS h.evidence AND a.gate IS ?2, v.local,v.reported, f.revision IS NOT NULL
             FROM simulated_handoff h JOIN simulated_claim c USING(scenario,project,unit)
             LEFT JOIN simulated_contract a ON a.scenario=h.scenario AND a.project=h.project
                AND a.unit=h.unit AND a.revision=(SELECT max(revision) FROM simulated_contract
                    WHERE scenario=h.scenario AND project=h.project AND unit=h.unit)
             LEFT JOIN simulated_verification v ON v.scenario=a.scenario AND v.project=a.project
                AND v.unit=a.unit AND v.revision=a.revision
             LEFT JOIN simulated_inspection_failure f ON f.scenario=a.scenario AND f.project=a.project
                AND f.unit=a.unit AND f.revision=a.revision
             WHERE h.scenario=?1 AND h.successor IS NULL
             ORDER BY c.revision,h.project,h.unit",
            )?
            .query_map(params![scenario, handoff::GATE], |row| {
                let git = row.get::<_,bool>(3)?;
                let current = row.get::<_,bool>(5)?;
                let verification = match (git && current, row.get::<_,Option<u8>>(6)?) {
                    (true, Some(local)) => Some(json!({"local":local,"reported":row.get::<_,u8>(7)?})),
                    _ => None,
                };
                Ok(json!({
                    "project":row.get::<_,String>(0)?,
                    "unit":row.get::<_,String>(1)?,
                    "revision":row.get::<_,i64>(2)?,
                    "git":git,
                    "verification":verification,
                    "contract":row.get::<_,Option<i64>>(4)?,
                    "inspection_failed":git && current && row.get::<_,bool>(8)?,
                    "needs_evidence":git && !current
                }))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        tx.commit()?;
        Ok(
            json!({"simulation":scenario,"active_revision":revision,"decision":decision,"balances":balances,"projects":projects,"recent":recent,"pending_handoffs":pending}),
        )
    }
}
