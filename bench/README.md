# Benchmark configs

TOML files here bind the load balancer to **`127.0.0.1:18080`** and three test backends on **`127.0.0.1:13001–13003`**. Health checks are disabled for steadier synthetic load.

- `bench-config.toml` — `round-robin`
- `bench-config-lc.toml` — `least-connections`
- `bench-config-random.toml` — `random`

From the repo root, run **`pwsh -File scripts/run-benchmark.ps1`** or see the **Benchmark** section in the main [README.md](../README.md).

## Compare with other load balancers

Configs and ports live under **[competitors/](competitors/README.md)** (nginx, HAProxy, Caddy vs the same `13001–13003` backends).

- **PowerShell:** `pwsh -File scripts/run-benchmark-compare.ps1` (optional `-N` / `-C` for request count and concurrency)
- **Bash:** `bash scripts/run-benchmark-compare.sh` (optional `BENCH_N` / `BENCH_C`)

Install competitor binaries via your OS package manager or WSL; missing tools are skipped with a message.
