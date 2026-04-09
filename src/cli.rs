use std::path::PathBuf;

use clap::{Parser, ValueEnum};

/// Default bind address (CLI and TOML).
pub const DEFAULT_LISTEN: &str = "127.0.0.1:8080";
/// Default health probe interval in seconds.
pub const DEFAULT_HEALTH_CHECK_INTERVAL: u64 = 5;
/// Default upstream request timeout in seconds.
pub const DEFAULT_TIMEOUT_SECS: u64 = 30;
/// Default max retries on upstream failure.
pub const DEFAULT_MAX_RETRIES: usize = 2;
/// Default LRU capacity for IP-hash affinity.
pub const DEFAULT_IP_HASH_CACHE: usize = 10_000;

/// High-performance HTTP load balancer (Tokio + Hyper 1).
#[derive(Parser, Debug)]
#[command(
    name = "load_balancer",
    about = "A high-performance HTTP load balancer in Rust",
    version = env!("CARGO_PKG_VERSION")
)]
pub struct Cli {
    /// Load settings from a TOML file (see `config.example.toml`). If set, `--backends` is optional;
    /// when you still pass `--backends`, it overrides the file's list.
    #[arg(long, global = true, value_name = "FILE")]
    pub config: Option<PathBuf>,

    /// Address to listen on (e.g. 127.0.0.1:8080)
    #[arg(short, long, default_value = DEFAULT_LISTEN)]
    pub listen: String,

    /// Upstream base URLs (scheme + host + optional port); required unless `--config` is set
    #[arg(short, long, num_args = 1.., required_unless_present = "config")]
    pub backends: Vec<String>,

    /// Load balancing algorithm
    #[arg(short, long, default_value = "round-robin")]
    pub algorithm: Algorithm,

    /// Health check interval in seconds (0 = disabled)
    #[arg(long, default_value_t = DEFAULT_HEALTH_CHECK_INTERVAL)]
    pub health_check_interval: u64,

    /// Per-request timeout when calling a backend (seconds)
    #[arg(long, default_value_t = DEFAULT_TIMEOUT_SECS)]
    pub timeout: u64,

    /// Max retries after backend failure (5xx / network / timeout)
    #[arg(long, default_value_t = DEFAULT_MAX_RETRIES)]
    pub max_retries: usize,

    /// Max entries for IP-hash affinity cache (LRU eviction)
    #[arg(long, default_value_t = DEFAULT_IP_HASH_CACHE)]
    pub ip_hash_cache_capacity: usize,

    /// If set, `/__lb/*` requires `Authorization: Bearer <token>` or `X-Admin-Token: <token>`
    #[arg(long)]
    pub admin_token: Option<String>,
}

#[derive(ValueEnum, Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
#[clap(rename_all = "kebab-case")]
pub enum Algorithm {
    #[default]
    RoundRobin,
    LeastConnections,
    Random,
    IpHash,
    WeightedRoundRobin,
}
