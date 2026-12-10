---
name: security-review
description: >-
  Audit Tracewerk local filesystem access, path traversal defenses, symlink
  handling, and untrusted plain-text, YAML, Markdown, JSON, and XML parsers.
---

# Skill: Security Review (Local Parser and Filesystem Surface)

Tracewerk is strictly offline with zero network, database, or authentication code. Focus security checks exclusively on its real attack surface: untrusted local files and filesystem traversal.

## Mandatory Security Checks
1. **Workspace Containment (`REQ-0005`, `REQ-0014`):**
   - Canonicalize workspace root and every configured source root; reject any source root or followed symlink resolving outside the workspace with `E_WORKSPACE_ESCAPE` (`exit 2`).
   - Detect symlink loops cleanly (`walkdir` loop error -> `E_SYMLINK_LOOP`, `exit 2`) without infinite recursion or stack overflow.
   - Apply include/exclude globs before opening files so excluded binary or sensitive files are never read.
2. **Safe File Creation and Read-Only Guarantee (`REQ-0003`, `REQ-0009`):**
   - Never open project source files for writing.
   - Create new policy files (`--init-policy`) with atomic `OpenOptions::new().write(true).create_new(true)` so existing policy files can never be overwritten (TOCTOU-safe).
   - Ensure `--out`, `--json-out`, and `--md-out` write only to explicit user-supplied output paths.
3. **Untrusted Parser Hardening (`REQ-0001`, `REQ-0002`, `REQ-0004`, `REQ-0014`):**
   - Reject invalid UTF-8 (`E_UTF8`) and lone-CR (`\r` without `\n`, `E_LONE_CR`) cleanly without panicking.
   - Reject 0-byte, truncated, or malformed JUnit XML, YAML, TOML, and intermediate JSON with `E_PARSE` (`exit 2`), never panicking on malformed nesting or unexpected types.
   - Avoid unbounded recursion in XML, YAML, and graph cycle traversal (use iterative traversal or explicit visited sets).
4. **Memory Safety and Supply Chain (`ADR-0001`):**
   - Enforce `#![forbid(unsafe_code)]` across workspace crates.
   - Add only vetted, permissive-licensed crates listed in `ADR-0001`; reject unrequested network or shell-execution dependencies.
