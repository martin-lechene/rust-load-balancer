# Exported patch

The file `0001-docs-bench-add-measured-RPS-table-and-reproducible-h.patch` is a **`git format-patch`** export of the commit that added the benchmark table, `bench/` configs, `scripts/bench_http.py`, `scripts/run-benchmark.ps1`, and the `backend_server` `--port` fix.

Apply on a clean tree (from the parent commit):

```bash
git am exports/0001-docs-bench-add-measured-RPS-table-and-reproducible-h.patch
```

Regenerate after editing that commit:

```bash
git format-patch -1 <commit_sha> -o exports/
```
