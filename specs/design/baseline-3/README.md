# Tracewerk desktop · work with requirements

Baseline 3 design contract for [#83](https://github.com/hgn/tracewerk/issues/83).
Open the [clickable wireframes](prototype.html) locally. The prototype simulates a session.
The [technical specification](../../spec.md) defines shipped behavior for this baseline.
See [presentation rules](presentation.md), [token bindings](tokens.json) and
[task tests and inspection](evaluation.md).

Use the `artifactKinds` colors in `tokens.json` for kind labels and marks on each surface.
Keep the kind name or a named icon beside the color in both themes.

## Start with the work

At a bakery, an engineer needs to know why a pickup label has no passing evidence.
A developer needs a verification link for the same requirement. A tester needs to
distinguish a skipped run from a failure. The person responsible for the release needs
to explain which requirement remains at risk. They can all use one identity and one
set of sources, with different starting points.

The [IREB handbook](https://cockpit.ireb.org/media/pages/downloads/cpre-requirements-management-handbook/bb31fbe9d6-1730296784/ireb-cpre-handbook-for-requirements-management-en-v2.1.pdf#page=181)
identifies elicitation, documentation, validation and negotiation, and management as
iterative activities. [Reqtify](https://www.3ds.com/fileadmin/PRODUCTS-SERVICES/CATIA/PDF/Reqtify-dataheet.pdf#page=2)
shows how to follow evidence across engineering sources, assess impact and support review.
Neither source establishes how often Tracewerk users perform an action.

### Frequency hypothesis

Treat these four of twenty task families as candidates for 80% of active time.
The numbers are planning weights for field validation. No observations have been collected.

| Daily job | Assumed time | Reason to keep it near the work |
| --- | ---: | --- |
| Find and inspect a requirement | 30% | Everyone needs a stable starting point. |
| Diagnose an uncovered item and recheck | 20% | A failure sends the user to code or tests and back. |
| Prepare a definition or copy a link | 15% | An interruption here risks using the wrong ID. |
| Revise wording and check impact | 15% | Changing the ID would disconnect existing evidence. |

The other sixteen families share the remaining 20% provisionally. In the session they
include opening another project, retrying bad input, resolving stale drafts, recovering
clipboard errors, changing theme, learning shortcuts, managing panels and inspecting
warnings. At product maturity they also include onboarding sources, configuring policies,
planning reviews, comparing baselines, resolving suspect links, exploring a coverage
matrix, preparing handovers and exporting reports. A rare recovery task becomes primary
when it blocks the user. Never hide Retry inside a menu.

### Product horizon

| Phase | Question and final destination | Baseline 3 boundary |
| --- | --- | --- |
| Discover | What did a stakeholder ask for? Capture a candidate and check near matches. | Search before preparing an offline draft. No intake service. |
| Specify | How can others refer to this decision? Establish a stable identity and refine it. | Copy a definition or typed link into the working editor. |
| Implement | Where is the obligation fulfilled? Navigate architecture, source and verification. | Follow local evidence. No external connector. |
| Verify | Which check failed and what was skipped? Prioritize an actionable list. | Dashboard filters, inspector and reload. |
| Maintain | What must be reconsidered after a change? Inspect impact, then compare versions. | Current impact only. Comparison needs explicit snapshots later. |
| Review and release | Can a reviewer reconstruct the decision and its evidence? | Inspect findings. Use existing CLI reports. Later add review queues, matrix, decision history and export. |
| Operate | How do teams repeat this across projects? | Configured local workspace. Later evaluate guided onboarding, policy editing, adapters and Windows separately. |

Later capabilities require separate decisions on permissions, persistence and provenance.
Give each a route from the relevant task. Do not populate the pilot with disabled future tabs.

## Daily sequences and decisions

### F1 · Triage to evidence · HLR-0012

1. Open a manifest. Without one, offer Open and New ID on the empty dashboard.
2. See coverage with its denominator. Separate requirement states, test outcomes and
   violations. They overlap. Do not sum those counts.
3. Choose Skipped. On Market Bell select Print a pickup label. See the skipped test,
   class, source and line. If there is no verification, show the missing evidence
   instead of a failed test.
4. Follow a parent. Clear a filter that hides it. Reveal the row even outside the old
   viewport. Back restores the previous dashboard category, search, scroll and selection.
5. After work in the editor or test runner, Reload. Keep valid context. If the item
   left the list, announce why and present the remaining results. Dashboard is always reachable.

### F2 · Find or create · HLR-0010

1. Search for the concept. If the requirement exists, select it and take F3.
2. Otherwise choose New ID. An engineer who only needs the ID can copy it now.
3. Enter a title and multiline description. Preview the target Markdown or YAML.
   Change format or undo a wording edit without changing the identity.
4. Copy the definition. Show that it is still a draft. Paste into a configured source
   and save in the user's editor. The clipboard action must not change coverage.
5. Reload and search by ID. One matching definition confirms insertion. If absent,
   keep the draft available. If ambiguous, show the conflicting locations.

### F3 · Link existing work · HLR-0010

1. Find the existing requirement. Verify its title and ID in the inspector.
2. Choose Copy link and the intended use. A child points to its parent with REF.
   Design uses ARCH, implementation uses IMPL and test code uses VER.
3. Check the preview and copy. All four use the selected ID. Only a new definition
   needs a fresh identity. A static VER link alone provides no passing result.
4. Paste in the target source, save externally, reload and inspect the new location.

### F4 · Revise and review · HLR-0011

1. Select the requirement. Inspect upstream obligations and downstream evidence
   before changing the text. Impact shows reachable items. The graph shows neighbors.
2. Choose Revise. Verify the source path, title and read-only identity. Edit the
   description, keeping notes, metadata and references separate.
3. Compare original and proposed text. If the source changed meanwhile, take R2.
   Otherwise copy a replacement for that definition. Preserve unrelated source text.
4. Replace the original in the editor and save. Reload. Verify the same ID, the new
   words and the original relationships. Repeat the impact check. No test is rerun by Reload.

## Exceptions and recovery

| Route | Trigger | User's next action and result |
| --- | --- | --- |
| R1 | Invalid input | Diagnostics replace results. Fix the source externally, then Retry. Valid input with violations still opens the workspace. |
| R2 | Outdated or ambiguous revision | Block misleading replacement. Keep typed words available. Reload, identify one current source and reconcile before copying. |
| R3 | Generation or clipboard failure | State the failed step, preserve entered text and retry only that step. Never report success early. |
| R4 | Zero matches | Show the query and Clear filter. Retain the previous selection in history. |
| R5 | Unsaved work | Use Undo and Redo for edits. Dismiss temporary panes without losing work. Confirm only the irreversible loss of a draft. |
| R6 | Source disappeared | Keep edits. Copy plain title and description only. Restore the source and reconcile before copying the definition. |

## Information architecture

| Surface | Permanent | Contextual | Secondary |
| --- | --- | --- | --- |
| Shell | Dashboard, Search, New ID, Reload, Back | Progress and result of the current action | Open another workspace, theme and shortcut help via More |
| Dashboard | Workspace identity, coverage, work lists | Filter by missing, skipped or failed evidence | Expand warnings and long violation details |
| Work area | Results with selection and matching detail | Graph, inspector, Copy link, Revise, Impact | Expand metadata, individual sources and test details |
| Draft | Identity, title, description and one primary transfer action | Format preview, compare, copy just the ID | Details of unsupported fields and recovery |
| Failure | Cause, location and next action | Retry, reload or return to draft | Expand raw diagnostics |

Use one application window. Only the native file chooser and an irreversible discard
decision require modal interaction. Each route has a visible return action. Restore
focus to the invoking row or control. Preserve the same working set through a resize.
At most one suggested action is filled in each active surface. Keep rare options at
most two activations from their owning surface.

### Wireframe map

```text
Start  ── Open ──┬─ Dashboard ── category ── list ── requirement ── impact
  │              │      ▲                     ▲         │  │
  │              │      └──── Dashboard ──────┘         │  └── copy link
  │              └─ Diagnostics ── Retry ── recheck     └── revise
  └── New ID ──────────────── draft ── preview ── copy ── external editor
                               ▲           │                   │
                               └─ conflict ┘           save → Reload
```

[Use the wireframes](prototype.html) to count actions before adjusting visual detail.
A task ends when the user can explain the result or resume work in the editor.
