//! TOML configuration file (`--config`) for the load balancer binary.

use std::fs;
use std::path::Path;

use anyhow::Context;
use serde::Deserialize;

use crate::cli::{
    Algorithm, Cli, DEFAULT_HEALTH_CHECK_INTERVAL, DEFAULT_IP_HASH_CACHE, DEFAULT_LISTEN,
    DEFAULT_MAX_RETRIES, DEFAULT_TIMEOUT_SECS,
};

/// On-disk layout for `config.toml` (see `config.example.toml` in the repo root).
#[derive(Debug, Deserialize)]
pub struct FileConfig {
    #[serde(default = "default_listen")]
    pub listen: String,
    pub backends: Vec<String>,
    #[serde(default)]
    pub algorithm: Algorithm,
    #[serde(default = "default_health_interval")]
    pub health_check_interval: u64,
    #[serde(default = "default_timeout")]
    pub timeout: u64,
    #[serde(default = "default_max_retries")]
    pub max_retries: usize,
    #[serde(default = "default_ip_hash_cache")]
    pub ip_hash_cache_capacity: usize,
    pub admin_token: Option<String>,
}

fn default_listen() -> String {
    DEFAULT_LISTEN.to_string()
}

fn default_health_interval() -> u64 {
    DEFAULT_HEALTH_CHECK_INTERVAL
}

fn default_timeout() -> u64 {
    DEFAULT_TIMEOUT_SECS
}

fn default_max_retries() -> usize {
    DEFAULT_MAX_RETRIES
}

fn default_ip_hash_cache() -> usize {
    DEFAULT_IP_HASH_CACHE
}

impl FileConfig {
    /// Read and parse a TOML file from `path`.
    pub fn load(path: &Path) -> anyhow::Result<Self> {
        let raw = fs::read_to_string(path)
            .with_context(|| format!("read config file {}", path.display()))?;
        toml::from_str(&raw).with_context(|| format!("parse TOML {}", path.display()))
    }

    /// Turn file settings into [`Cli`], preserving `config` path for logging if needed.
    #[must_use]
    pub fn into_cli(self, config_path: Option<std::path::PathBuf>) -> Cli {
        Cli {
            listen: self.listen,
            backends: self.backends,
            algorithm: self.algorithm,
            health_check_interval: self.health_check_interval,
            timeout: self.timeout,
            max_retries: self.max_retries,
            ip_hash_cache_capacity: self.ip_hash_cache_capacity,
            admin_token: self.admin_token,
            config: config_path,
        }
    }
}

/// Resolve [`Cli`]: with `--config`, load TOML. Only `--backends` and `--listen` can override the file
/// from the CLI (other options are taken from TOML only, to avoid clap defaults masking file values).
pub fn resolve_cli(cli: Cli) -> anyhow::Result<Cli> {
    let Some(ref path) = cli.config else {
        anyhow::ensure!(
            !cli.backends.is_empty(),
            "no backends: pass --backends … or --config config.toml"
        );
        return Ok(cli);
    };

    let file = FileConfig::load(path)?;
    anyhow::ensure!(
        !file.backends.is_empty(),
        "config file {}: backends must be a non-empty array",
        path.display()
    );

    let mut merged = file.into_cli(Some(path.clone()));

    if !cli.backends.is_empty() {
        merged.backends.clone_from(&cli.backends);
    }
    if cli.listen.as_str() != DEFAULT_LISTEN {
        merged.listen.clone_from(&cli.listen);
    }

    Ok(merged)
}
