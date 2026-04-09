# Benchmark configs

TOML files here bind the load balancer to **`127.0.0.1:18080`** and three test backends on **`127.0.0.1:13001–13003`**. Health checks are disabled for steadier synthetic load.

- `bench-config.toml` — `round-robin`
- `bench-config-lc.toml` — `least-connections`
- `bench-config-random.toml` — `random`

From the repo root, run **`pwsh -File scripts/run-benchmark.ps1`** or see the **Benchmark** section in the main [README.md](../README.md).
