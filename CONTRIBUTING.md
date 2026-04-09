# Contributing

Thank you for your interest in this project. This document describes **branching**, **local checks**, and how we use **CI/CD**.

## Code of conduct

Participants are expected to follow our [Code of Conduct](CODE_OF_CONDUCT.md).

## Branching model (GitHub Flow)

We keep a single long-lived default branch **`main`** that is always **deployable / releasable**.

1. **Fork** the repository (or clone with write access if you are a maintainer).
2. Create a **feature branch** from `main`:
   ```bash
   git fetch origin
   git checkout -b feat/short-description origin/main
   ```
3. Make **small, focused commits** with clear messages.
4. Open a **Pull Request** into `main`.
5. After review and green CI, a maintainer **squash-merges** or **merge-commits** according to repo preference (squash keeps history linear; merge preserves commit granularity).

### Branch name prefixes (convention)

| Prefix   | Use case                          | Example              |
|----------|-----------------------------------|----------------------|
| `feat/`  | New feature or behavior           | `feat/admin-metrics` |
| `fix/`   | Bug fix                           | `fix/retry-timeout`  |
| `docs/`  | Documentation only                | `docs/bench-readme`  |
| `chore/` | Tooling, CI, deps without feature | `chore/dependabot`   |
| `refactor/` | Internal change, same behavior | `refactor/upstream`  |

Optional: `issue-123-feat-...` if you track tickets.

### Release branches (only if needed)

For **hotfixes** on an old release line, maintainers may create `release/x.y` from the release tag, fix, tag `vX.Y.Z+1`, then merge back to `main`. Day-to-day contributors still use `feat/*` → `main`.

## Commits

- Prefer **imperative** subjects: `Add health check backoff`, not `Added…`.
- **Conventional Commits** are welcome (not mandatory): `feat:`, `fix:`, `docs:`, `chore:`, `ci:`.
- One logical change per commit when possible; PR description can summarize the series.

## Local checks (must pass before opening a PR)

```bash
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```

Use **`--locked`** in CI; ensure `Cargo.lock` is committed and updated when dependencies change:

```bash
cargo build --locked
```

## Pull requests

- Fill in the PR template.
- Link **related issues** (`Fixes #123`).
- Keep diffs **focused**; unrelated refactors belong in a separate PR.
- Update **README** / **bench** docs if behavior or usage changes.

## CI/CD overview

| Workflow        | Trigger                    | Purpose                                      |
|-----------------|----------------------------|----------------------------------------------|
| **CI**          | Push/PR to `main`/`master` | `fmt`, `clippy`, `test`, release build on Ubuntu + Windows |
| **Security audit** | Weekly + manual          | `cargo audit` (RustSec advisory DB)          |
| **Release**     | Tag `v*.*.*`               | Tests, builds binaries, GitHub Release       |
| **Dependabot**  | Scheduled                  | PRs for Cargo + GitHub Actions updates       |

### Maintainer: branch protection (GitHub settings)

Recommended for `main`:

- Require a **pull request** before merging.
- Require **status checks** to pass: both CI jobs (or aggregate) green.
- Require **linear history** or **squash** if you prefer a clean log.
- Optionally: require **1 approval** for external contributors.

These options live in **Settings → Branches → Branch protection rules** (not in this repo).

## Releases

- Tag with **SemVer**: `vMAJOR.MINOR.PATCH` (e.g. `v1.0.1`).
- Pushing the tag triggers **Release** workflow: prebuilt `load_balancer` and `backend_server` for Linux, Windows, and macOS (aarch64) are attached to the GitHub Release.
- Update `version` in `Cargo.toml` in the same PR or commit that prepares the release (maintainers).

## Security

Do **not** open public issues for vulnerabilities. See [SECURITY.md](SECURITY.md).

## Questions

Open a GitHub **issue** (use the feature request template if it is an idea) or ask in your PR. Enable [Discussions](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/enabling-or-disabling-github-discussions-for-a-repository) on the repo if the maintainers want a Q&A space.
