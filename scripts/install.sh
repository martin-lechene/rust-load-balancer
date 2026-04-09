#!/usr/bin/env bash
# Prepare local config (ignored by git) and build release binaries.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

if [[ ! -f "$ROOT/config.toml" ]]; then
  cp "$ROOT/config.example.toml" "$ROOT/config.toml"
  echo "Created config.toml from config.example.toml — edit upstream URLs and options, then:"
  echo "  cargo run --release -- --config config.toml"
  echo "  # or: cargo install --path \"$ROOT\" --locked && load_balancer --config \"$ROOT/config.toml\""
else
  echo "config.toml already exists; skipping copy."
fi

cargo build --release
echo "Built: $ROOT/target/release/load_balancer"
echo "       $ROOT/target/release/backend_server"
