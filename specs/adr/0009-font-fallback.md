---
id: ADR-0009
status: accepted
date: 2026-12-12
supersedes: ADR-0008
---

# ADR-0009: Desktop Font Roles and OS Fallback

## Context
`ADR-0008` decision 4 embeds Inter and JetBrains Mono and reads no host fonts.
The human confirmed in issue #66 that the OS may supply glyphs that neither
embedded font contains. The font roles also need a testable rule.

## Decision
1. Supersede only decision 4 of `ADR-0008`. Every other decision of `ADR-0008`
   stays in force.
2. Embed Inter and JetBrains Mono in the executable.
3. Use Inter for general UI text. Use JetBrains Mono for Tracewerk IDs, file
   paths, and hashes.
4. Use an OS fallback font only for a glyph that neither embedded font
   contains. Never use an OS font for a glyph that an embedded font contains.
5. Name no particular system font in code, tests, or specs.

## Rejected Alternatives
- **No fallback at all.** Missing glyphs would show as empty boxes for
  characters in workspace text.
- **Name a fixed system font as fallback.** The result would depend on the
  host, and tests would need that font installed.

## Consequences
- The unit test for `REQ-0049` checks the 2 bundled families, the role of each
  family, and the fallback policy. It needs no system font.
- The font choice stays the same on every host for all glyphs that the 2
  embedded fonts contain.
