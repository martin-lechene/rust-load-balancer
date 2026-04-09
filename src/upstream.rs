use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use serde::Serialize;

/// One upstream HTTP server tracked by the load balancer.
pub struct Backend {
    pub url: String,
    pub weight: u32,
    pub active_connections: Arc<AtomicU64>,
    pub total_requests: Arc<AtomicU64>,
    pub total_errors: Arc<AtomicU64>,
    pub total_latency_ms: Arc<AtomicU64>,
    healthy: Arc<AtomicBool>,
}

impl Backend {
    #[must_use]
    pub fn new(url: String, weight: u32) -> Self {
        Self {
            url,
            weight,
            active_connections: Arc::new(AtomicU64::new(0)),
            total_requests: Arc::new(AtomicU64::new(0)),
            total_errors: Arc::new(AtomicU64::new(0)),
            total_latency_ms: Arc::new(AtomicU64::new(0)),
            healthy: Arc::new(AtomicBool::new(true)),
        }
    }

    #[must_use]
    pub fn is_healthy(&self) -> bool {
        self.healthy.load(Ordering::Relaxed)
    }

    pub fn set_healthy(&self, v: bool) {
        self.healthy.store(v, Ordering::Relaxed);
    }

    #[must_use]
    pub fn stats(&self) -> BackendStats {
        let req = self.total_requests.load(Ordering::Relaxed);
        let err = self.total_errors.load(Ordering::Relaxed);
        let lat = self.total_latency_ms.load(Ordering::Relaxed);
        BackendStats {
            url: self.url.clone(),
            healthy: self.is_healthy(),
            weight: self.weight,
            active_connections: self.active_connections.load(Ordering::Relaxed),
            total_requests: req,
            total_errors: err,
            error_rate: if req > 0 {
                #[allow(clippy::cast_precision_loss)]
                {
                    err as f64 / req as f64
                }
            } else {
                0.0
            },
            avg_latency_ms: if req > 0 { lat / req } else { 0 },
        }
    }
}

#[derive(Serialize)]
pub struct BackendStats {
    pub url: String,
    pub healthy: bool,
    pub weight: u32,
    pub active_connections: u64,
    pub total_requests: u64,
    pub total_errors: u64,
    pub error_rate: f64,
    pub avg_latency_ms: u64,
}
