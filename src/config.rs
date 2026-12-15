use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs::File, io::Read, process::Command};

mod doctor;
pub use doctor::doctor;
mod simulation;
mod store;
mod walkthrough;
pub use simulation::{Base, Claim, Handoff};
pub use store::Settings;
pub use walkthrough::{Action, ActionConflict, History, Walkthrough};

const LIMIT: usize = 65536;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Config {
    layout: Layout,
    profiles: BTreeMap<Role, Provider>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    fallbacks: BTreeMap<Role, Vec<Provider>>,
    provider_reserves: BTreeMap<Provider, u8>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Layout {
    Fleet,
    Focus,
    Review,
    Planning,
    Debugging,
}

#[derive(Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
enum Role {
    Architect,
    Coordinator,
    Implementation,
    Review,
}

#[derive(Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
enum Provider {
    Codex,
    Antigravity,
    Opencode,
    Claude,
    Pi,
}

impl Config {
    fn validate_settings(&self) -> Result<(), String> {
        if self.profiles.is_empty() {
            return Err("expected at least one profile".into());
        }
        if self
            .provider_reserves
            .values()
            .any(|&percent| percent > 100)
        {
            return Err("provider reserves must be percentages from 0 to 100".into());
        }
        for (role, routes) in &self.fallbacks {
            let primary = self
                .profiles
                .get(role)
                .ok_or("fallback requires a primary profile")?;
            for (i, route) in routes.iter().enumerate() {
                if route == primary || routes[..i].contains(route) {
                    return Err("duplicate provider in routing order".into());
                }
            }
        }
        Ok(())
    }

    fn reserves(&self) -> BTreeMap<&'static str, u8> {
        self.profiles
            .values()
            .chain(self.fallbacks.values().flatten())
            .chain(self.provider_reserves.keys())
            .map(|provider| {
                (
                    provider.name(),
                    self.provider_reserves
                        .get(provider)
                        .copied()
                        .unwrap_or_default(),
                )
            })
            .collect()
    }

    fn reassessment_routes(
        &self,
        role: &str,
        source: &str,
    ) -> Result<Vec<&'static str>, &'static str> {
        let routes: Vec<_> = self
            .routes(role, Some(source))?
            .map(|(name, _)| name)
            .collect();
        if routes.is_empty() {
            return Err("No later provider in the active policy");
        }
        Ok(routes)
    }

    fn routes(
        &self,
        role: &str,
        after: Option<&str>,
    ) -> Result<impl Iterator<Item = (&'static str, bool)> + '_, &'static str> {
        let key: Role =
            serde_json::from_value(serde_json::Value::from(role)).map_err(|_| "Unknown role")?;
        let primary = self
            .profiles
            .get(&key)
            .ok_or("Role has no active profile")?;
        let mut routes =
            std::iter::once(primary).chain(self.fallbacks.get(&key).into_iter().flatten());
        if let Some(provider) = after
            && !routes.any(|route| route.name() == provider)
        {
            return Err("Source route is absent from the approved policy");
        }
        Ok(routes.map(move |route| (route.name(), route != primary)))
    }
}

impl Provider {
    fn name(&self) -> &'static str {
        match self {
            Self::Codex => "codex",
            Self::Antigravity => "antigravity",
            Self::Opencode => "opencode",
            Self::Claude => "claude",
            Self::Pi => "pi",
        }
    }
}

/// Return only validated settings. Parser diagnostics can contain sensitive input.
pub fn preview(source: &str) -> Result<String, String> {
    let bytes = if let Some(pin) = source.strip_prefix("github:") {
        fetch(&github_url(pin)?)?
    } else {
        if source.contains("://") || source.starts_with("//") {
            return Err("expected a local file or pinned GitHub source".into());
        }
        let mut bytes = Vec::new();
        File::open(source)
            .and_then(|file| file.take(LIMIT as u64 + 1).read_to_end(&mut bytes))
            .map_err(|_| "cannot read local configuration")?;
        bytes
    };
    validate(&bytes)
}

fn validate(bytes: &[u8]) -> Result<String, String> {
    if bytes.len() > LIMIT {
        return Err("configuration exceeds 64 KiB".into());
    }
    let input = std::str::from_utf8(bytes).map_err(|_| "expected UTF-8 configuration")?;
    let config: Config = toml::from_str(input).map_err(|_| "invalid Grand Line configuration")?;
    render(&config)
}

fn render(config: &Config) -> Result<String, String> {
    config.validate_settings()?;
    serde_json::to_string_pretty(config).map_err(|_| "cannot render preview".into())
}

fn github_url(pin: &str) -> Result<String, String> {
    let invalid = "expected github:owner/repo@<40 hexadecimal commit digits>";
    let (slug, sha) = pin.split_once('@').ok_or(invalid)?;
    let (owner, repo) = slug.split_once('/').ok_or(invalid)?;
    if !(1..=39).contains(&owner.len())
        || owner.starts_with('-')
        || owner.ends_with('-')
        || !owner
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        || !(1..=100).contains(&repo.len())
        || matches!(repo, "." | "..")
        || !repo
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        || sha.len() != 40
        || !sha.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(invalid.into());
    }
    Ok(format!(
        "https://raw.githubusercontent.com/{slug}/{sha}/grand-line.toml"
    ))
}

fn fetch(url: &str) -> Result<Vec<u8>, String> {
    // Disable curlrc before any other option. Reject redirects even with a valid TOML body.
    let output = Command::new("curl")
        .args([
            "-q",
            "--silent",
            "--fail",
            "--proto",
            "=https",
            "--noproxy",
            "*",
            "--connect-timeout",
            "5",
            "--max-time",
            "15",
            "--max-filesize",
            &LIMIT.to_string(),
            "--write-out",
            "%{http_code}",
            url,
        ])
        .output()
        .map_err(|_| "cannot start curl")?;
    let mut body = output.stdout;
    if !output.status.success() || !body.ends_with(b"200") {
        return Err("cannot fetch pinned GitHub configuration".into());
    }
    body.truncate(body.len() - 3);
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn example_is_previewed_as_json() {
        let result = preview(concat!(env!("CARGO_MANIFEST_DIR"), "/grand-line.toml")).unwrap();
        let json: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(json["layout"], "fleet");
        assert_eq!(json["profiles"]["architect"], "codex");
        assert_eq!(json["provider_reserves"]["codex"], 20);
    }

    #[test]
    fn rejects_unknown_or_unsafe_settings_without_echoing_input() {
        let example = include_str!("../grand-line.toml");
        for input in [
            format!("hook = 'secret'\n{example}"),
            format!("{example}\ntoken = 'secret'"),
            example.replace("fleet", "secret"),
            example.replace("architect", "secret"),
            example.replace("codex", "secret"),
            example.replace("20", "101"),
            example.replace("20", "-1"),
            example.replace(r#"["codex"]"#, r#"["antigravity"]"#),
            example.replace(r#"["codex"]"#, r#"["codex", "codex"]"#),
            example.replace("implementation = [", "coordinator = ["),
        ] {
            assert!(!validate(input.as_bytes()).unwrap_err().contains("secret"));
        }
        assert!(validate(&vec![b' '; LIMIT + 1]).is_err());
    }

    #[test]
    fn only_pinned_raw_github_sources() {
        let sha = "ab".repeat(20);
        assert_eq!(
            github_url(&format!("a-b/r_1.test@{sha}")).unwrap(),
            format!("https://raw.githubusercontent.com/a-b/r_1.test/{sha}/grand-line.toml")
        );
        for slug in [
            "a/..", "a/b/c", "a/b?x", "a/b#x", "a/b%2f", "a/b@c", "/b", "a/",
        ] {
            assert!(github_url(&format!("{slug}@{sha}")).is_err());
        }
        assert!(preview("github:a/b@main").is_err());
        assert!(preview("https://example.org/config").is_err());
    }
}
