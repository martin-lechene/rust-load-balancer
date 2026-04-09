# Prepare config.toml and build release binaries (Windows).
$Root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Set-Location $Root

$cfg = Join-Path $Root "config.toml"
$example = Join-Path $Root "config.example.toml"
if (-not (Test-Path $cfg)) {
    Copy-Item $example $cfg
    Write-Host "Created config.toml from config.example.toml — edit it, then run:"
    Write-Host "  cargo run --release -- --config config.toml"
} else {
    Write-Host "config.toml already exists; skipping copy."
}

cargo build --release
Write-Host "Built: $Root\target\release\load_balancer.exe"
Write-Host "       $Root\target\release\backend_server.exe"
