---
id: ADR-0016
status: proposed
date: 2026-12-21
supersedes: null
---

# ADR-0016: Origin System Key and Origin Icon Policy

## Context
Later importers will bring artifacts from Jama, SharePoint, GitHub and DOORS
(`HLR-0001`). The user must see where each artifact is managed. The source
format does not tell this: a DOORS item can arrive as ReqIF. `ADR-0004`
(accepted) fixes the key list of intermediate file `schema_version = 1` and
cannot change.

## Decision
1. **Origin key:** Each record in `requirements[]`, `links[]` and
   `test_results[]` may hold an optional `origin` key with a lowercase origin
   system id matching `^[a-z][a-z0-9-]*$`. An absent key means `workspace`.
   An unknown id is valid input. Sort keys do not change.
2. **Schema version:** The key is backward compatible, so `schema_version`
   stays `1`. This ADR adds `origin` to the record key list of `ADR-0004`
   decision 3 and leaves all other parts of `ADR-0004` in force.
3. **Built-in source adapters** leave the key out. Their outputs stay
   bit-identical (`REQ-0034`).
4. **Icon policy:** Origin icons are own neutral monochrome icons in the line
   style of Lucide. No vendor logo or trademarked mark is used. The icon
   follows the origin system, never the source format. An id without a table
   row uses the default icon.
5. **Extension:** A new importer adds one row to the origin icon table in
   `specs/spec.md` and one SVG asset.

## Rejected Alternatives
- `schema_version = 2`: breaks every existing external producer for one
  optional key.
- Derive the origin from the source format: a DOORS export in ReqIF would show
  a ReqIF icon, not DOORS.
- Vendor logos: trademark terms, color marks that break the monochrome rule
  and `REQ-0089`.
- Reject unknown ids: blocks a new importer until the desktop app knows it.
- Edit `ADR-0004` in place: violates ADR immutability.

## Consequences
- The core reads and carries `origin`. The check JSON report adds `origin` to
  requirements, link items and `ver_tests` items. Markdown and terminal output
  do not change.
- Golden fixtures of existing extract outputs keep their digests.
- `REQ-0108` allows Lucide for controls plus one Tracewerk origin icon set.
