# Security Policy

## Supported versions

Only the newest release gets security fixes. Tracewerk is at `0.x`, so a fix comes as a new
release and not as an update of an older one.

## Report a vulnerability

Please do not open a public issue. Use the private form instead:
<https://github.com/hgn/tracewerk/security/advisories/new>

Tell us the version (`tracewerk --version`), the operating system, and the steps or an input file
that show the problem. We answer in the advisory. After a fix is released, we publish the advisory
and name you there if you want that.

## What we check

- A nightly job compares all Rust dependencies on `main` with the RustSec advisory database.
- Exceptions are listed with a reason in `implementation/deny.toml`.
- Each release has an SBOM (CycloneDX) for the command line tool and one for the desktop app, so
  you can check a released version yourself.
