use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs::File, io::Read, process::Command};

mod store;
pub use store::Settings;

const LIMIT: usize = 65536;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Config {
    layout: Layout,
    profiles: BTreeMap<Role, Provider>,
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
    if config.profiles.is_empty() {
        return Err("expected at least one profile".into());
    }
    if config
        .provider_reserves
        .values()
        .any(|&percent| percent > 100)
    {
        return Err("provider reserves must be percentages from 0 to 100".into());
    }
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
