# Vision

Confirmed for baseline-4.5 in the discovery catch-up for proposal #271.

## Problem

Requirements, design decisions, implementation and test results live in separate project files.
Teams need to follow those links, understand what is covered, find broken links and assess the
impact of a change while keeping their existing tools and sources.

## User groups

Requirements authors define and refine requirements. Developers link design and implementation
to those requirements. Testers investigate missing, skipped and failed verification. Reviewers
and release leads inspect coverage, evidence and change impact. CI operators run the same checks
headlessly.

## Goals

- VIS-G1: Preserve stable requirement identities and read trace links and evidence from a
  configured local workspace.
- VIS-G2: Detect input and traceability problems, explain coverage and show upstream and
  downstream change impact.
- VIS-G3: Give users a desktop workflow to find requirements, follow evidence, work through
  findings and review release readiness.
- VIS-G4: Let users prepare new definitions, links and revisions for their editor, then verify the
  saved result after reloading.
- VIS-G5: Give desktop and headless users consistent analysis, with deterministic reports for
  automation.
- VIS-G6: Users can install a published version and verify its integrity and licences without a
  project checkout.

## Non-goals

Cross-repository resolution, remote fetching, external tool connectors, hosted services,
built-in authentication or audit history, snapshot comparison, automatic repair and in-place
source editing are outside the current scope.

## Success criteria

A user can find a requirement, follow its recorded links to source locations and explain its
coverage using the available evidence. They can distinguish missing evidence from skipped or
failed tests, address a finding in their editor and check the result after reloading. The desktop
and CLI agree on the analysis. Repeated CLI checks of equivalent sources produce identical reports.

Visual calm supports readability while users read and follow evidence in the Trace view.
Selection, keyboard focus, the active trace path and status remain distinguishable in both
desktop themes.

## Constraints

Tracewerk runs offline on Linux x86_64 and analyses one configured local workspace at a time.
Project sources stay under the user's control. Desktop drafts stay in the session until copied,
and users save them in their own editor. The desktop uses the approved design tokens and supports
keyboard and pointer navigation.

## Domain in one paragraph

A requirement has a stable Tracewerk ID. Refinement links connect it to parent requirements.
Architecture, implementation and verification links point to evidence in the workspace.
Testcase outcomes show which linked checks passed, failed or were skipped. Tracewerk evaluates
those links, outcomes and requirement policies to report integrity, coverage and impact.
Categories group requirements for browsing without creating trace links.
