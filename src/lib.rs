//! HTTP load balancer library: upstream selection, health checks, admin API.

#![deny(unsafe_code)]

pub mod cli;
pub mod config_file;
pub mod health;
pub mod http_common;
pub mod load_balancer;
pub mod server;
pub mod upstream;

mod handler;

pub use cli::{Algorithm, Cli};
pub use load_balancer::LoadBalancer;
pub use upstream::{Backend, BackendStats};

use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use clap::Parser;
use tracing::info;

/// Run tracing subscriber (call once from binary `main`).
pub fn init_tracing() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();
}

/// Parse CLI (and optional `--config` TOML), build [`LoadBalancer`], run the server.
pub async fn run() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let cli = config_file::resolve_cli(cli)?;
    run_with_cli(cli).await
}

/// Same as [`run`] but with an already-parsed CLI (useful for tests).
pub async fn run_with_cli(cli: Cli) -> anyhow::Result<()> {
    let backends: Vec<Arc<Backend>> = cli
        .backends
        .iter()
        .enumerate()
        .map(|(i, url)| {
            let weight = u32::try_from(i.saturating_add(1)).unwrap_or(u32::MAX);
            Arc::new(Backend::new(url.trim_end_matches('/').to_string(), weight))
        })
        .collect();

    info!(
        version = env!("CARGO_PKG_VERSION"),
        algorithm = ?cli.algorithm,
        listen = %cli.listen,
        "Rust load balancer starting"
    );
    for b in &backends {
        info!(backend = %b.url, weight = b.weight, "upstream");
    }

    let lb = LoadBalancer::new(
        backends.clone(),
        cli.algorithm,
        Duration::from_secs(cli.timeout),
        cli.max_retries,
        cli.ip_hash_cache_capacity,
    );

    if cli.health_check_interval > 0 {
        let bk = backends.clone();
        let iv = Duration::from_secs(cli.health_check_interval);
        tokio::spawn(async move {
            health::health_checker(bk, iv).await;
        });
        info!(seconds = cli.health_check_interval, "health checks enabled");
    }

    let addr = cli
        .listen
        .parse()
        .with_context(|| format!("invalid listen address {:?}", cli.listen))?;

    let admin_token = cli.admin_token.map(|s| Arc::from(s.into_boxed_str()));

    server::serve(addr, lb, admin_token).await
}
