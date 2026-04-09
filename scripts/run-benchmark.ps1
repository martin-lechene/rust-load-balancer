#Requires -Version 5.1
<#
.SYNOPSIS
    Starts 3 backend_server + load_balancer with bench/*.toml configs and runs scripts/bench_http.py.

.DESCRIPTION
    Uses ports 13001-13003 (backends) and 18080 (load balancer). Kills existing backend_server/load_balancer first.
    Run from repo root:  pwsh -File scripts/run-benchmark.ps1
#>
$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
$Release = Join-Path $Root "target/release"
$Py = Join-Path $Root "scripts/bench_http.py"
$Url = "http://127.0.0.1:18080/"

Get-Process -Name "backend_server", "load_balancer" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Seconds 2

Push-Location $Root
try {
    cargo build --release -q

    foreach ($port in 13001, 13002, 13003) {
        Start-Process (Join-Path $Release "backend_server.exe") -ArgumentList "--port", "$port" -WindowStyle Hidden | Out-Null
    }
    Start-Sleep -Seconds 2

    function Invoke-BenchPhase {
        param([string]$ConfigRel, [string]$Label)
        Get-Process -Name "load_balancer" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
        Start-Sleep -Seconds 2
        $cfg = Join-Path $Root $ConfigRel
        Start-Process (Join-Path $Release "load_balancer.exe") -ArgumentList "--config", $cfg -WindowStyle Hidden | Out-Null
        Start-Sleep -Seconds 3
        $code = (curl.exe -s -o NUL -w "%{http_code}" $Url)
        Write-Host "[$Label] GET / -> HTTP $code"
        python $Py -n 2500 -c 40 -t 120 $Url
    }

    Invoke-BenchPhase "bench/bench-config.toml" "round-robin"
    Invoke-BenchPhase "bench/bench-config-lc.toml" "least-connections"
    Invoke-BenchPhase "bench/bench-config-random.toml" "random"
}
finally {
    Get-Process -Name "load_balancer", "backend_server" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    Pop-Location
}
