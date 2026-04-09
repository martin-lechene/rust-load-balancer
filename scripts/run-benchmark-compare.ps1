#Requires -Version 5.1
<#
.SYNOPSIS
    Benchmarks rust load_balancer vs nginx / HAProxy / Caddy on the same three backends.

.DESCRIPTION
    Ports: backends 13001-13003; rust 18080; nginx 18081; HAProxy 18082; Caddy 18083.
    Skips a competitor if its binary is not on PATH.
    Example: pwsh -File scripts/run-benchmark-compare.ps1 -N 4000 -C 40
#>
param(
    [int]$N = 2500,
    [int]$C = 40
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
$Release = Join-Path $Root "target/release"
$Py = Join-Path $Root "scripts/bench_http.py"
$NginxPrefix = (Resolve-Path (Join-Path $Root "bench/competitors/nginx-prefix")).Path
$HaproxyCfg = Join-Path $Root "bench/competitors/haproxy.cfg"
$Caddyfile = Join-Path $Root "bench/competitors/Caddyfile"

function Stop-OurProxies {
    Get-Process -Name "load_balancer" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    if (Get-Command nginx -ErrorAction SilentlyContinue) {
        & nginx -p $NginxPrefix -s quit 2>$null
        Start-Sleep -Milliseconds 500
    }
    Get-Process -Name "haproxy" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    Get-Process -Name "caddy" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Seconds 1
}

function Invoke-Bench {
    param([string]$Url, [string]$Label)
    $code = (curl.exe -s -o NUL -w "%{http_code}" $Url)
    Write-Host "[$Label] GET -> HTTP $code"
    python $Py -n $N -c $C -t 120 $Url
}

Get-Process -Name "backend_server", "load_balancer" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Stop-OurProxies
Start-Sleep -Seconds 1

Push-Location $Root
try {
    cargo build --release -q

    foreach ($port in 13001, 13002, 13003) {
        Start-Process (Join-Path $Release "backend_server.exe") -ArgumentList "--port", "$port" -WindowStyle Hidden | Out-Null
    }
    Start-Sleep -Seconds 2

    Write-Host "=== Same workload: n=$N c=$C (scripts/bench_http.py) ===" -ForegroundColor Cyan

    # Rust round-robin (matches bench/bench-config.toml)
    Stop-OurProxies
    Start-Process (Join-Path $Release "load_balancer.exe") -ArgumentList "--config", (Join-Path $Root "bench/bench-config.toml") -WindowStyle Hidden | Out-Null
    Start-Sleep -Seconds 3
    Invoke-Bench "http://127.0.0.1:18080/" "rust load_balancer (round-robin)"
    Stop-OurProxies

    if (Get-Command nginx -ErrorAction SilentlyContinue) {
        Start-Process -FilePath "nginx" -ArgumentList "-p", $NginxPrefix, "-c", "nginx.conf" -WindowStyle Hidden | Out-Null
        Start-Sleep -Seconds 2
        Invoke-Bench "http://127.0.0.1:18081/" "nginx (upstream round-robin)"
        Stop-OurProxies
    }
    else {
        Write-Host "[skip] nginx not on PATH" -ForegroundColor DarkYellow
    }

    if (Get-Command haproxy -ErrorAction SilentlyContinue) {
        Start-Process -FilePath "haproxy" -ArgumentList "-f", $HaproxyCfg -WindowStyle Hidden | Out-Null
        Start-Sleep -Seconds 2
        Invoke-Bench "http://127.0.0.1:18082/" "HAProxy (roundrobin)"
        Stop-OurProxies
    }
    else {
        Write-Host "[skip] haproxy not on PATH" -ForegroundColor DarkYellow
    }

    if (Get-Command caddy -ErrorAction SilentlyContinue) {
        Start-Process -FilePath "caddy" -ArgumentList "run", "--config", $Caddyfile, "--adapter", "caddyfile" -WorkingDirectory $Root -WindowStyle Hidden | Out-Null
        Start-Sleep -Seconds 2
        Invoke-Bench "http://127.0.0.1:18083/" "Caddy (round_robin)"
        Stop-OurProxies
    }
    else {
        Write-Host "[skip] caddy not on PATH" -ForegroundColor DarkYellow
    }
}
finally {
    Stop-OurProxies
    Get-Process -Name "backend_server" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    Pop-Location
}
