use std::io::Write;

use clap::Parser;
use load_balancer::cli::Cli;
use load_balancer::config_file::resolve_cli;

#[test]
fn resolve_from_config_file_without_cli_backends() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("lb.toml");
    let mut f = std::fs::File::create(&path).expect("create");
    writeln!(
        f,
        r#"listen = "127.0.0.1:9999"
backends = ["http://127.0.0.1:1", "http://127.0.0.1:2"]
algorithm = "random"
health_check_interval = 0
"#
    )
    .expect("write");

    let cli = Cli::try_parse_from([
        "load_balancer",
        "--config",
        path.to_str().expect("utf8 path"),
    ])
    .expect("parse");

    let r = resolve_cli(cli).expect("resolve");
    assert_eq!(r.listen, "127.0.0.1:9999");
    assert_eq!(r.backends.len(), 2);
    assert_eq!(r.algorithm, load_balancer::cli::Algorithm::Random);
    assert_eq!(r.health_check_interval, 0);
}

#[test]
fn cli_backends_override_file_when_config_set() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("lb.toml");
    std::fs::write(
        &path,
        r#"listen = "127.0.0.1:8080"
backends = ["http://ignore:1"]
"#,
    )
    .expect("write");

    let cli = Cli::try_parse_from([
        "load_balancer",
        "--config",
        path.to_str().unwrap(),
        "--backends",
        "http://only:9",
    ])
    .expect("parse");

    let r = resolve_cli(cli).expect("resolve");
    assert_eq!(r.backends, vec!["http://only:9".to_string()]);
}
