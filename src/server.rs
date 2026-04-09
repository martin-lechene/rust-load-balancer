use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::Arc;

use anyhow::Context;
use hyper::body::Incoming;
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use tokio::net::TcpListener;
use tracing::info;

use crate::handler::dispatch;
use crate::load_balancer::LoadBalancer;

/// Accept connections and serve HTTP/1.1 (one task per connection).
pub async fn serve(
    addr: SocketAddr,
    lb: Arc<LoadBalancer>,
    admin_token: Option<Arc<str>>,
) -> anyhow::Result<()> {
    let listener = TcpListener::bind(addr)
        .await
        .with_context(|| format!("bind {addr}"))?;
    info!(%addr, stats = %format!("http://{addr}/__lb/stats"), "ready");

    loop {
        let (stream, remote) = listener.accept().await?;
        let lb = Arc::clone(&lb);
        let admin_token = admin_token.clone();
        tokio::spawn(async move {
            let io = TokioIo::new(stream);
            let service = service_fn(move |req: http::Request<Incoming>| {
                let lb = Arc::clone(&lb);
                let admin_token = admin_token.clone();
                async move {
                    Ok::<_, Infallible>(dispatch(lb, req, remote, admin_token.as_deref()).await)
                }
            });
            if let Err(e) = http1::Builder::new().serve_connection(io, service).await {
                tracing::debug!(error = %e, "connection closed");
            }
        });
    }
}
