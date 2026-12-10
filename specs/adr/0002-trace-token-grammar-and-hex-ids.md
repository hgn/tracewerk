---
id: ADR-0002
status: accepted
date: 2026-12-10
supersedes: null
---

# ADR-0002: Trace Token Grammar and Compact Hex IDs

## Context
Fragile regex scraping of legacy numbering breaks across tools and parallel Git branches, while unrestricted `TW_` matching causes false positives on C macros such as `TW_TIMEOUT`. Test function names in Rust, Python, C, and Java forbid colons and hyphens.

## Decision
1. **Tracewerk ID (16 uppercase hex chars, `[0-9A-F]{16}`, 64 bits):**
   - Prefix: 5 hex chars (20 bits) encoding whole UTC hours since `2020-01-01T00:00:00Z` (valid through year 2139; bytewise ASCII order matches chronological hour order).
   - Suffix: 11 hex chars (44 bits) from OS cryptographic entropy (`getrandom`). Analytic pairwise collision probability in the same UTC hour is $2^{-44} \approx 5.68 \times 10^{-14}$, and below $3 \times 10^{-8}$ for 1,000 IDs in one hour.
   - Only 16-character uppercase hex Tracewerk IDs are valid in tokens (no legacy `REQ-0001` aliases).
2. **Five link roles:** `DEF` (definition), `REF` (refinement), `ARCH` (architecture link), `IMPL` (implementation), `VER` (verification).
3. **Token forms:**
   - Primary colon syntax: `TW:<ROLE>:<HEX16>` (word-bounded). Any word-bounded `TW:<ALPHA>:<NON_SPACE>` with an unknown role or invalid ID is a malformed trace token (`exit 1`).
   - Identifier fallback syntax (for function names and JUnit `testcase name`): `TW_<ROLE>_<HEX16>`. Only the five known role prefixes `TW_(DEF|REF|ARCH|IMPL|VER)_` trigger parsing so unrelated macros like `TW_TIMEOUT` are ignored.

## Rejected Alternatives
- Base62 mixed-case IDs: harder to read and breaks on case-insensitive tools.
- Full 36-char UUIDv7: verbose in code comments and diffs.
- Allowing legacy hyphenated IDs: breaks identifier fallback in test function names and weakens grammar strictness.

## Consequences
- Diagnostics and reports always pair each 16-hex ID with its requirement title when available.
- Existing legacy documents require explicit `TW:DEF:<HEX16>` markers or external conversion into an intermediate file.
