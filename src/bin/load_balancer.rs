#[tokio::main]
async fn main() {
    load_balancer::init_tracing();
    if let Err(e) = load_balancer::run().await {
        tracing::error!(error = %e, "fatal");
        std::process::exit(1);
    }
}
