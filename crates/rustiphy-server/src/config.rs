//! Server settings: a TOML file for what can be read by anyone, environment
//! variables (or the files they point to) for secrets.

use std::collections::BTreeSet;
use std::fs;
use std::net::IpAddr;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use reqwest::Url;
use serde::{Deserialize, Serialize};

use crate::plan::Edition;
use crate::tenant::{Role, is_slug};

const MASTER_KEY: &str = "RUSTIPHY_MASTER_KEY";
const ADMIN_TOKEN: &str = "RUSTIPHY_ADMIN_TOKEN";
const POLAR_PRODUCT_PRO: &str = "POLAR_PRODUCT_ID_PRO";
const POLAR_PRODUCT_TEAM: &str = "POLAR_PRODUCT_ID_TEAM";
const POLAR_ACCESS_TOKEN: &str = "POLAR_ACCESS_TOKEN";
/// Secrets shorter than this can be guessed.
const MIN_SECRET: usize = 32;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Config {
    pub host: IpAddr,
    /// 0 picks a free one.
    pub port: u16,
    pub data_dir: PathBuf,
    /// Address users reach the server at, for webhook and SSO callback URLs.
    pub public_url: String,
    pub edition: Edition,
    /// Turn off only to use the admin pages over plain HTTP.
    pub secure_cookies: bool,
    /// Read the client address from the last `X-Forwarded-For` entry. Only
    /// behind a reverse proxy that sets it: anyone else could forge it.
    pub trust_proxy: bool,
    /// Hosts repositories may be cloned from.
    pub allowed_git_hosts: BTreeSet<String>,
    /// Accept `file://` remotes: they can read any repository of this machine.
    pub allow_local_remotes: bool,
    pub requests_per_minute_per_key: u32,
    pub requests_per_minute_per_ip: u32,
    pub auth_failures_per_minute_per_ip: u32,
    pub max_mcp_request_bytes: usize,
    pub max_mcp_response_bytes: usize,
    pub max_webhook_bytes: usize,
    /// How long to wait for more pushes before syncing.
    pub sync_debounce_ms: u64,
    pub parallel_syncs: usize,
    /// Longest a single git command may run.
    pub git_timeout_secs: u64,
    /// Commits of history downloaded; the index only needs the last one.
    pub git_clone_depth: u32,
    /// Largest folder of one repository: history, files and index.
    pub max_repo_mb: u64,
    /// Stores are compacted once every this many syncs of a repository.
    pub compact_every: u64,
    /// Workspaces kept in memory; the least recently used leave first.
    pub loaded_workspaces: usize,
    #[serde(rename = "git_credential")]
    pub git_credentials: Vec<GitCredential>,
    pub oidc: Option<OidcConfig>,
    pub billing: Option<BillingConfig>,
    #[serde(skip)]
    pub secrets: Secrets,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            host: IpAddr::from([127, 0, 0, 1]),
            port: 7850,
            data_dir: PathBuf::from("rustiphy-data"),
            public_url: "http://localhost:7850".to_owned(),
            edition: Edition::Cloud,
            secure_cookies: true,
            trust_proxy: false,
            allowed_git_hosts: ["github.com", "gitlab.com"].map(str::to_owned).into(),
            allow_local_remotes: false,
            requests_per_minute_per_key: 120,
            requests_per_minute_per_ip: 300,
            auth_failures_per_minute_per_ip: 10,
            max_mcp_request_bytes: 256 * 1024,
            max_mcp_response_bytes: 256 * 1024,
            max_webhook_bytes: 5 * 1024 * 1024,
            sync_debounce_ms: 2000,
            parallel_syncs: 2,
            git_timeout_secs: 600,
            git_clone_depth: 1,
            max_repo_mb: 1024,
            compact_every: 20,
            loaded_workspaces: 32,
            git_credentials: Vec::new(),
            oidc: None,
            billing: None,
            secrets: Secrets::default(),
        }
    }
}

/// Lets one organization clone private repositories of one host. Tied to the
/// organization: a shared credential would open one tenant's code to the others.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GitCredential {
    pub org: String,
    pub host: String,
    #[serde(default = "default_git_user")]
    pub username: String,
    /// Environment variable holding the token.
    pub token_env: String,
    #[serde(skip)]
    pub token: Secret,
}

fn default_git_user() -> String {
    "x-access-token".to_owned()
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OidcConfig {
    pub issuer: String,
    pub client_id: String,
    pub client_secret_env: String,
    #[serde(skip)]
    pub client_secret: Secret,
    /// Who may sign in, by domain of their verified email address.
    #[serde(rename = "domain")]
    pub domains: Vec<DomainRule>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DomainRule {
    pub domain: String,
    pub org: String,
    /// Role given at the first sign-in; admins can change it afterwards.
    pub role: Role,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BillingConfig {
    pub provider: String,
    /// Selects the API checkouts are created with. The secret, the token and
    /// the product ids must come from the same environment.
    #[serde(default)]
    pub mode: BillingMode,
    pub webhook_secret_env: String,
    #[serde(skip)]
    pub webhook_secret: Secret,
    /// Read from the environment for `polar` only.
    #[serde(skip)]
    pub products: Products,
    /// Creates checkouts at Polar. Empty when it is not set: webhooks still work.
    #[serde(skip)]
    pub access_token: Secret,
    /// Stands in for the API of the provider in tests.
    #[serde(skip)]
    pub api_url: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BillingMode {
    #[default]
    Sandbox,
    Production,
}

/// Product id of each paid plan at the provider.
#[derive(Debug, Clone, Default)]
pub struct Products {
    pub pro: String,
    pub team: String,
}

/// A value that never shows in a debug print.
#[derive(Clone, Default)]
pub struct Secret(String);

impl Secret {
    pub fn new(value: String) -> Self {
        Self(value)
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("<secret>")
    }
}

#[derive(Debug, Clone, Default)]
pub struct Secrets {
    /// Derives the webhook secrets, which are then stored nowhere.
    pub master_key: Secret,
    /// Signs the server operator in to the admin pages.
    pub admin_token: Secret,
}

/// Command-line values, which win over the file.
#[derive(Debug, Default)]
pub struct Overrides {
    pub host: Option<IpAddr>,
    pub port: Option<u16>,
    pub data_dir: Option<PathBuf>,
}

impl Config {
    pub fn load(file: Option<&Path>, over: Overrides) -> Result<Self> {
        let mut config = match file {
            Some(file) => {
                let text = fs::read_to_string(file)
                    .with_context(|| format!("cannot read {}", file.display()))?;
                toml_edit::de::from_str(&text)
                    .with_context(|| format!("invalid configuration in {}", file.display()))?
            }
            None => Self::default(),
        };
        config.host = over.host.unwrap_or(config.host);
        config.port = over.port.unwrap_or(config.port);
        config.data_dir = over.data_dir.unwrap_or(config.data_dir);
        config.secrets = Secrets {
            master_key: strong(MASTER_KEY)?,
            admin_token: strong(ADMIN_TOKEN)?,
        };
        for c in &mut config.git_credentials {
            c.token = secret(&c.token_env)?;
        }
        if let Some(oidc) = &mut config.oidc {
            oidc.client_secret = secret(&oidc.client_secret_env)?;
        }
        if let Some(billing) = &mut config.billing {
            billing.webhook_secret = strong(&billing.webhook_secret_env)?;
            if billing.provider == "polar" {
                let id = |name| secret(name).map(|id| id.expose().to_owned());
                billing.products = Products {
                    pro: id(POLAR_PRODUCT_PRO)?,
                    team: id(POLAR_PRODUCT_TEAM)?,
                };
                billing.access_token = optional(POLAR_ACCESS_TOKEN)?;
                ensure!(
                    billing.products.pro != billing.products.team,
                    "{POLAR_PRODUCT_PRO} and {POLAR_PRODUCT_TEAM} are the same product"
                );
            }
        }
        config.check()?;
        Ok(config)
    }

    fn check(&mut self) -> Result<()> {
        self.data_dir = std::path::absolute(&self.data_dir)?;
        self.public_url = self.public_url.trim_end_matches('/').to_owned();
        Url::parse(&self.public_url).context("public_url is not a URL")?;
        ensure!(self.parallel_syncs > 0, "parallel_syncs must be positive");
        ensure!(
            self.git_timeout_secs > 0,
            "git_timeout_secs must be positive"
        );
        ensure!(self.git_clone_depth > 0, "git_clone_depth must be positive");
        ensure!(self.max_repo_mb > 0, "max_repo_mb must be positive");
        ensure!(self.compact_every > 0, "compact_every must be positive");
        ensure!(
            self.loaded_workspaces > 0,
            "loaded_workspaces must be positive"
        );
        for c in &self.git_credentials {
            ensure!(is_slug(&c.org), "git_credential: bad org {:?}", c.org);
        }
        if let Some(oidc) = &self.oidc {
            ensure!(
                is_safe_endpoint(&oidc.issuer),
                "oidc.issuer must be an https URL"
            );
            let mut seen = BTreeSet::new();
            for rule in &oidc.domains {
                ensure!(is_slug(&rule.org), "oidc: bad org {:?}", rule.org);
                ensure!(
                    seen.insert(rule.domain.to_lowercase()),
                    "oidc: domain {} is mapped twice",
                    rule.domain
                );
            }
        }
        Ok(())
    }
}

/// https, or plain HTTP to this machine for local tests.
pub fn is_safe_endpoint(url: &str) -> bool {
    Url::parse(url).is_ok_and(|u| {
        u.scheme() == "https"
            || u.scheme() == "http" && matches!(u.host_str(), Some("127.0.0.1" | "localhost"))
    })
}

/// `NAME`, or the content of the file `NAME_FILE` points to (Docker secrets).
fn secret(name: &str) -> Result<Secret> {
    let value = match std::env::var(format!("{name}_FILE")) {
        Ok(file) if !file.is_empty() => {
            fs::read_to_string(&file).with_context(|| format!("cannot read {name}_FILE"))?
        }
        _ => std::env::var(name).with_context(|| format!("{name} is not set"))?,
    };
    let value = value.trim().to_owned();
    ensure!(!value.is_empty(), "{name} is empty");
    Ok(Secret(value))
}

/// Empty when neither `NAME` nor `NAME_FILE` is set.
fn optional(name: &str) -> Result<Secret> {
    let is_set = |name: &str| std::env::var(name).is_ok_and(|v| !v.trim().is_empty());
    if is_set(name) || is_set(&format!("{name}_FILE")) {
        return secret(name);
    }
    Ok(Secret::default())
}

fn strong(name: &str) -> Result<Secret> {
    let value = secret(name)?;
    ensure!(
        value.0.len() >= MIN_SECRET,
        "{name} needs at least {MIN_SECRET} characters, try: openssl rand -hex 32"
    );
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_example_configuration_is_valid_and_hides_secrets() {
        let text = include_str!("../../../deploy/server.toml");
        let config: Config = toml_edit::de::from_str(text).unwrap();
        assert_eq!(config.edition, Edition::Cloud);
        // The commented examples must parse too.
        let all: String = text
            .lines()
            .map(|l| l.strip_prefix("#: ").unwrap_or(l).to_owned() + "\n")
            .collect();
        let mut config: Config = toml_edit::de::from_str(&all).unwrap();
        config.check().unwrap();
        assert!(config.oidc.is_some() && config.billing.is_some());
        config.secrets.master_key = Secret::new("hunter2".to_owned());
        assert!(!format!("{config:?}").contains("hunter2"));
    }
}
