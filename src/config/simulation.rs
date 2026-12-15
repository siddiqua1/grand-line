//! One synthetic quota window per scenario, shared across projects and roles.
use super::{Config, Settings};
use rusqlite::{OptionalExtension, Transaction, TransactionBehavior, params};
use serde::Serialize;
use serde_json::{Value, json};
use std::{collections::BTreeMap, error::Error};

pub(super) type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;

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

impl Balance {
    fn new(used: u8, reserved: u8) -> Self {
        Self {
            used,
            reserved,
            available: (100 - reserved).saturating_sub(used),
        }
    }

    fn with_reserve(&self, reserve: u8) -> Option<Self> {
        (self.used.saturating_add(reserve) <= 100).then(|| Self::new(self.used, reserve))
    }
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
    let mut usage = tx.prepare_cached(
        "SELECT coalesce(sum(points),0) FROM simulated_claim
                             WHERE scenario=?1 AND provider=?2",
    )?;
    for (provider, reserved) in config.reserves() {
        let used = usage.query_row([scenario, provider], |r| r.get(0))?;
        result.insert(provider.to_owned(), Balance::new(used, reserved));
    }
    Ok(result)
}

#[derive(serde::Deserialize, Serialize)]
struct Skipped {
    provider: String,
    available: u8,
    reserved: u8,
}

#[derive(Serialize)]
#[serde(tag = "state", rename_all = "lowercase")]
enum Decision {
    Replay {
        provider: String,
        revision: i64,
        fallback: bool,
        skipped: Option<Vec<Skipped>>,
    },
    Claimed {
        provider: &'static str,
        revision: i64,
        fallback: bool,
        skipped: Vec<Skipped>,
    },
    Blocked {
        skipped: Vec<Skipped>,
    },
}

impl Claim<'_> {
    pub(super) fn allocate(&self, tx: &Transaction<'_>, scenario: &str) -> Result<()> {
        let (revision, config) = policy(tx)?;
        let mut capacity = balances(tx, scenario, &config)?;
        match self.apply(tx, scenario, &config, revision, &mut capacity, None)? {
            Decision::Claimed { .. } => Ok(()),
            _ => Err("Expected a new allocation".into()),
        }
    }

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
                "SELECT role,points,provider,revision,fallback,skipped FROM simulated_claim
             LEFT JOIN simulated_fallback USING(scenario,project,unit)
             WHERE scenario=?1 AND project=?2 AND unit=?3",
                params![scenario, project, unit],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, u8>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, i64>(3)?,
                        r.get::<_, bool>(4)?,
                        r.get::<_, Option<String>>(5)?,
                    ))
                },
            )
            .optional()?;
        if let Some((prior_role, cost, provider, version, fallback, history)) = previous {
            if role != prior_role || cost != points {
                return Err("Unit already claimed with different role or cost".into());
            }
            return Ok(Decision::Replay {
                provider,
                revision: version,
                fallback,
                skipped: if fallback {
                    history.as_deref().map(serde_json::from_str).transpose()?
                } else {
                    Some(Vec::new())
                },
            });
        }

        let Route {
            provider,
            fallback,
            skipped,
        } = config.choose_route(role, after, balances, points)?;
        let Some(provider) = provider else {
            return Ok(Decision::Blocked { skipped });
        };
        let balance = balances
            .get_mut(provider)
            .ok_or("Missing provider balance")?;
        tx.execute(
                "INSERT INTO simulated_claim(scenario,project,unit,role,provider,points,revision,fallback)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
                params![scenario,project,unit,role,provider,points,revision,fallback])?;
        if fallback {
            tx.execute(
                "INSERT INTO simulated_fallback(scenario,project,unit,skipped) VALUES(?1,?2,?3,?4)",
                params![scenario, project, unit, serde_json::to_string(&skipped)?],
            )?;
        }
        balance.used += points;
        balance.available -= points;
        Ok(Decision::Claimed {
            provider,
            revision,
            fallback,
            skipped,
        })
    }
}

#[derive(Serialize)]
struct Route {
    provider: Option<&'static str>,
    fallback: bool,
    skipped: Vec<Skipped>,
}

impl Config {
    fn choose_route(
        &self,
        role: &str,
        after: Option<&str>,
        balances: &BTreeMap<String, Balance>,
        points: u8,
    ) -> Result<Route> {
        let mut skipped = Vec::new();
        for (provider, fallback) in self.routes(role, after)? {
            let balance = balances.get(provider).ok_or("Missing provider balance")?;
            if points > balance.available {
                skipped.push(Skipped {
                    provider: provider.to_owned(),
                    available: balance.available,
                    reserved: balance.reserved,
                });
                continue;
            }
            return Ok(Route {
                provider: Some(provider),
                fallback,
                skipped,
            });
        }
        Ok(Route {
            provider: None,
            fallback: false,
            skipped,
        })
    }
}

fn policy(tx: &Transaction<'_>) -> Result<(i64, Config)> {
    let (revision, raw): (i64, Option<String>) =
        tx.query_row("SELECT revision,active FROM settings WHERE id=1", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?;
    let raw = raw.ok_or("Activate a reviewed configuration before simulating")?;
    let config: Config = serde_json::from_str(&raw).map_err(|_| "Invalid saved configuration")?;
    config.validate_settings()?;

    Ok((revision, config))
}

mod handoff;
pub use handoff::{Base, Handoff};

impl Settings {
    pub(super) fn preview_route(
        tx: &Transaction<'_>,
        scenario: &str,
        provider: &str,
        reserve: u8,
        points: u8,
    ) -> Result<Value> {
        let (revision, config) = policy(tx)?;
        let mut pools = balances(tx, scenario, &config)?;
        let pool = pools.get_mut(provider).ok_or("Unknown provider")?;
        if !(1..=100).contains(&points) {
            return Err("Invalid routing preview".into());
        }
        *pool = pool.with_reserve(reserve).ok_or("Invalid reserve")?;
        let route = config.choose_route("implementation", None, &pools, points)?;
        Ok(json!({"policy":revision,"route":route}))
    }

    /// Adjust only unspent points. Earlier allocations keep their original policy.
    pub(super) fn set_reserve(
        tx: &Transaction<'_>,
        scenario: &str,
        provider: super::Provider,
        expected: i64,
        reserve: u8,
    ) -> Result<bool> {
        let (revision, mut config) = policy(tx)?;
        if expected != revision {
            return Ok(false);
        }
        let pools = balances(tx, scenario, &config)?;
        let Some(pool) = pools.get(provider.name()) else {
            return Ok(false);
        };
        if reserve == pool.reserved || pool.with_reserve(reserve).is_none() {
            return Ok(false);
        }
        config.provider_reserves.insert(provider, reserve);
        Ok(tx.execute(
        "UPDATE settings SET active=?1,revision=revision+1 WHERE id=1 AND revision=?2 AND pending IS NULL",
        params![super::render(&config)?, revision],
    )? == 1)
    }

    /// Serialize claims and policy changes across CLI processes.
    pub fn simulate(&mut self, scenario: &str, request: Option<Claim<'_>>) -> Result<Value> {
        label(scenario)?;
        let mode = if request.is_some() {
            TransactionBehavior::Immediate
        } else {
            TransactionBehavior::Deferred
        };
        let tx = self.0.transaction_with_behavior(mode)?;

        let report = Self::report(&tx, scenario, request)?;
        tx.commit()?;
        Ok(report)
    }

    pub(super) fn report(
        tx: &Transaction<'_>,
        scenario: &str,
        request: Option<Claim<'_>>,
    ) -> Result<Value> {
        let (revision, config) = policy(tx)?;
        let mut balances = balances(tx, scenario, &config)?;
        let probes = super::doctor::cached(tx)?;
        let decision = match request {
            Some(claim) => {
                Some(claim.apply(tx, scenario, &config, revision, &mut balances, None)?)
            }
            None => None,
        };
        let mut projects = BTreeMap::<String, BTreeMap<String, u8>>::new();
        {
            let mut query = tx.prepare_cached(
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
            .prepare_cached(
                "SELECT c.project, c.unit, c.role, c.provider, c.points, c.revision, c.fallback, h.unit, f.skipped
             FROM simulated_claim c LEFT JOIN simulated_handoff h
             ON h.scenario=c.scenario AND h.project=c.project AND h.successor=c.unit
             LEFT JOIN simulated_fallback f ON f.scenario=c.scenario AND f.project=c.project AND f.unit=c.unit
             WHERE c.scenario=?1 ORDER BY c.rowid DESC LIMIT 10",
            )?
            .query_and_then([scenario], |row| -> Result<Value> {
                let history: Option<String> = row.get(8)?;
                let skipped = history.as_deref().map(serde_json::from_str::<Vec<Skipped>>).transpose()?;
                Ok(json!({
                    "skipped": skipped,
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
            .collect::<Result<Vec<_>>>()?;
        let pending = tx
            .prepare_cached(
                "SELECT h.project,h.unit,c.revision,substr(h.base,1,4)='git:',
                    a.revision,a.base IS h.base AND a.blob IS h.evidence AND a.gate IS ?2, v.local,v.reported, f.revision IS NOT NULL,
                    b.requested,c.role,c.provider,r.policy
             FROM simulated_handoff h JOIN simulated_claim c USING(scenario,project,unit)
             LEFT JOIN simulated_contract a ON a.scenario=h.scenario AND a.project=h.project
                AND a.unit=h.unit AND a.revision=(SELECT max(revision) FROM simulated_contract
                    WHERE scenario=h.scenario AND project=h.project AND unit=h.unit)
             LEFT JOIN simulated_verification v ON v.scenario=a.scenario AND v.project=a.project
                AND v.unit=a.unit AND v.revision=a.revision
             LEFT JOIN simulated_inspection_failure f ON f.scenario=a.scenario AND f.project=a.project
                AND f.unit=a.unit AND f.revision=a.revision
             LEFT JOIN simulated_reassessment r ON r.scenario=h.scenario AND r.project=h.project
                AND r.unit=h.unit AND r.contract IS a.revision
             LEFT JOIN simulated_capacity_block b ON b.scenario=h.scenario AND b.project=h.project
                AND b.unit=h.unit AND b.contract IS a.revision AND coalesce(r.policy,c.revision)=?3
             WHERE h.scenario=?1 AND h.successor IS NULL
             ORDER BY c.revision,h.project,h.unit",
            )?
            .query_and_then(params![scenario, handoff::GATE,revision], |row| -> Result<Value> {
                let git = row.get::<_,bool>(3)?;
                let current = row.get::<_,bool>(5)?;
                let original: i64 = row.get(2)?;
                let reassessed: Option<i64> = row.get(12)?;
                let policy_preview = if reassessed.unwrap_or(original) != revision {
                    let role: String = row.get(10)?;
                    let source: String = row.get(11)?;
                    let (providers, blocker) = match config.reassessment_routes(&role, &source) {
                        Ok(routes) => (routes, None),
                        Err(reason) => (Vec::new(), Some(reason)),
                    };
                    let routes: Vec<_> = providers.into_iter().map(|provider| {
                        let balance = &balances[provider];
                        json!({"provider":provider,"available":balance.available,"reserved":balance.reserved})
                    }).collect();
                    Some(json!({"policy":revision,"source":source,"role":role,"routes":routes,"blocker":blocker}))
                } else {
                    None
                };
                let mut capacity_block = None;
                if let Some(requested) = row.get::<_,Option<u8>>(9)? && (!git || current) {
                    let role: String = row.get(10)?;
                    let source: String = row.get(11)?;
                    let mut remaining = Vec::new();
                    let mut covered = 0;
                    for (provider, _) in config.routes(&role,Some(&source))? {
                        let available = balances[provider].available;
                        // Earlier providers take every request up to their largest available balance.
                        let retry_min = (available > covered).then_some(covered + 1);
                        covered = covered.max(available);
                        remaining.push(json!({"provider":provider,"available":available,"retry_min":retry_min,
                            "shortfall":requested.saturating_sub(available)}));
                    }
                    capacity_block = Some(json!({"requested":requested,"routes":remaining}));
                }
                let verification = match (git && current, row.get::<_,Option<u8>>(6)?) {
                    (true, Some(local)) => Some(json!({"local":local,"reported":row.get::<_,u8>(7)?})),
                    _ => None,
                };
                Ok(json!({
                    "project":row.get::<_,String>(0)?,
                    "unit":row.get::<_,String>(1)?,
                    "revision":original,
                    "reassessed":reassessed,
                    "policy_preview":policy_preview,
                    "git":git,
                    "verification":verification,
                    "capacity_block":capacity_block,
                    "contract":row.get::<_,Option<i64>>(4)?,
                    "inspection_failed":git && current && row.get::<_,bool>(8)?,
                    "needs_evidence":git && !current
                }))
            })?
            .collect::<Result<Vec<_>>>()?;
        Ok(
            json!({"simulation":scenario,"probes":probes,"active_revision":revision,"decision":decision,"balances":balances,"projects":projects,"recent":recent,"pending_handoffs":pending}),
        )
    }
}
