#!/usr/bin/env python3
"""
HTTP load generator using only the stdlib (no hey/wrk required).
Usage: python scripts/bench_http.py [-n N] [-c C] [-t SEC] URL
"""
from __future__ import annotations

import argparse
import concurrent.futures
import statistics
import sys
import time
import urllib.error
import urllib.request


def fetch(url: str, timeout: float) -> tuple[bool, float]:
    t0 = time.perf_counter()
    try:
        with urllib.request.urlopen(url, timeout=timeout) as r:
            ok = 200 <= r.status < 300
            return ok, (time.perf_counter() - t0) * 1000
    except (urllib.error.URLError, OSError, ValueError):
        return False, (time.perf_counter() - t0) * 1000


def main() -> int:
    p = argparse.ArgumentParser(description="Simple concurrent HTTP benchmark")
    p.add_argument("url", help="Target URL (e.g. http://127.0.0.1:8080/)")
    p.add_argument("-n", type=int, default=10_000, help="Total requests")
    p.add_argument("-c", type=int, default=100, help="Concurrent workers")
    p.add_argument("-t", type=float, default=60.0, help="Per-request timeout (s)")
    args = p.parse_args()

    if args.n < 1 or args.c < 1:
        print("n and c must be >= 1", file=sys.stderr)
        return 2

    per_worker = args.n // args.c
    remainder = args.n % args.c

    def worker(idx: int) -> list[tuple[bool, float]]:
        count = per_worker + (1 if idx < remainder else 0)
        return [fetch(args.url, args.t) for _ in range(count)]

    latencies: list[float] = []
    errors = 0
    t_start = time.perf_counter()
    with concurrent.futures.ThreadPoolExecutor(max_workers=args.c) as pool:
        futures = [pool.submit(worker, i) for i in range(args.c)]
        for fut in concurrent.futures.as_completed(futures):
            for ok, ms in fut.result():
                latencies.append(ms)
                if not ok:
                    errors += 1
    elapsed = time.perf_counter() - t_start

    ok_count = args.n - errors
    rps = args.n / elapsed if elapsed > 0 else 0.0
    lat_sorted = sorted(latencies)
    p50 = statistics.median(lat_sorted)
    p95_idx = max(0, min(len(lat_sorted) - 1, int(len(lat_sorted) * 0.95)))
    p99_idx = max(0, min(len(lat_sorted) - 1, int(len(lat_sorted) * 0.99)))
    p95 = lat_sorted[p95_idx]
    p99 = lat_sorted[p99_idx]

    print(
        f"RESULT n={args.n} c={args.c} elapsed_s={elapsed:.4f} rps={rps:.2f} "
        f"ok={ok_count} fail={errors} p50_ms={p50:.2f} p95_ms={p95:.2f} p99_ms={p99:.2f}"
    )
    return 0 if errors == 0 else 1


if __name__ == "__main__":
    raise SystemExit(main())
