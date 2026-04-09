use clap::Parser;
use load_balancer::cli::DEFAULT_LISTEN;
use load_balancer::Cli;

#[test]
fn parses_required_backends() {
    let c = Cli::try_parse_from([
        "load_balancer",
        "--backends",
        "http://127.0.0.1:3001",
        "http://127.0.0.1:3002",
    ])
    .expect("parse");
    assert_eq!(c.backends.len(), 2);
}

#[test]
fn default_listen() {
    let c = Cli::try_parse_from(["load_balancer", "--backends", "http://a"]).expect("parse");
    assert_eq!(c.listen, DEFAULT_LISTEN);
}
