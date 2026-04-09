# Security policy

## Supported versions

We aim to support the **latest tagged release** and **`main`** with security fixes when applicable. Older minor versions may receive fixes at maintainer discretion.

## Reporting a vulnerability

**Please do not report security issues through public GitHub issues.**

- Use [GitHub Security Advisories](https://github.com/martin-lechene/rust-load-balancer/security/advisories/new) to report vulnerabilities privately, or
- Contact the repository maintainers through a private channel if one is published on their profile.

Include:

- Description of the issue and impact
- Steps to reproduce (or proof of concept) if safe to share
- Affected versions or commits if known

We will acknowledge receipt as soon as practical and coordinate disclosure after a fix is available.

## Automated dependency review

The repository runs **`cargo audit`** on a weekly schedule (see `.github/workflows/audit.yml`). Maintainers review Dependabot pull requests for dependency updates.
