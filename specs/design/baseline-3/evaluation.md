# Evaluation plan and design inspection

## Inspection method

Apply [ISO 9241-110:2020](https://www.iso.org/standard/75258.html) as an interaction
review framework and [Nielsen's heuristics](https://www.nngroup.com/articles/ten-usability-heuristics/)
as prompts for finding problems. This is a design inspection. No human sessions or
formal conformance assessment have taken place.

Check every surface with these seven questions.

1. Task suitability. Can the user finish without unrelated decisions?
2. Self-description. Are the current object, state and next action explicit?
3. Conformity with expectations. Do labels, Back and shortcuts follow the desktop?
4. Learnability. Can a first-time user discover the path without memorizing it?
5. Controllability. Can the user go back and change a decision?
6. Robustness against use errors. Can a mistake be prevented or recovered from?
7. Engagement. Does progress reflect actual work and make the next step meaningful?

For a second pass use N1 status visibility, N2 familiar terms, N3 control and exit,
N4 consistency, N5 prevention, N6 recognition, N7 efficiency, N8 minimal content,
N9 recovery and N10 contextual help. In the table, the codes identify the highest
risks for each surface. The checks are review targets, not claims of user success.

| Surface | Inspection finding | Required response and observable check | Focus |
| --- | --- | --- | --- |
| Empty workspace | A mandatory picker interrupts someone who only needs an ID. | Allow New ID without a workspace. Canceling Open returns to the start. | 1, 5 · N3, N7 |
| Dashboard | A failed test and an uncovered requirement can overlap. | Label denominators and separate work lists. A zero count opens a clear empty state. | 2, 7 · N1, N2 |
| Search and results | A hidden filter makes a valid ID look absent. | Show the query and scope. Provide Clear and a count. Check exact lower-case ID lookup. | 2, 4 · N6, N7 |
| Detail and graph | At Northline scale the selected parent may be off screen. | Reveal the selected row. Back restores query, selection, scroll and keyboard focus. | 3, 5 · N3, N4 |
| Inspector and link choice | Generating a new ID while linking would disconnect evidence. | Show destination ID and token preview. Copy all four roles against one ID. | 1, 6 · N5, N10 |
| Impact | Reachable items can be mistaken for changes since a release. | Name the current selection and direction. Back returns to its detail. | 2, 4 · N2, N6 |
| New draft | Copy success can sound like a successful save. | Use explicit draft wording. Verify unchanged coverage and the same ID after editing. | 2, 6 · N1, N5 |
| Revision | A replacement might drop a parent or overwrite newer text. | Protect ID, preserve fields, compare and block stale replacement. Test undo and redo. | 5, 6 · N3, N5 |
| Conflict | A forced refresh can erase typed words. | Keep user text, show the current source alongside it and provide a safe return. | 5, 6 · N3, N9 |
| Input error and Retry | Showing old coverage could mislead the reviewer. | Show cause and location. Retry loads corrected input in one action. | 2, 6 · N1, N9 |
| More and help | A dense toolbar buries frequent work. | Limit top-level actions, reveal shortcuts in context, restore focus on Esc. | 1, 4 · N8, N10 |
| Discard decision | A generic confirmation hides the loss. | Identify the draft, default to Keep editing. Esc keeps it. | 5, 6 · N3, N5 |

## Observation protocol

Recruit six practitioners for a formative round. Include two requirements authors,
two developers and two verification or review engineers. Include keyboard-first use
and both new and experienced users. Observe normal work with consent. Use only the
example workspaces for screen recordings. Keep identifiers and recordings outside Git.
Use the same tasks on the wireframes and native build where supported. Counterbalance
task order and workspace order. Start each timed task from a documented state.
Do not coach. Ask the user to explain the result before revealing the next task.

| Task prompt | Initial state | Completion evidence | Interaction budget |
| --- | --- | --- | --- |
| Why is the pickup label uncovered? | Market Bell dashboard | Finds skipped test and distinguishes it from the deadline. | At most 2 activations to detail |
| Give the developer a verification reference for that label. | Label detail | VER with its existing ID. | At most 3 activations |
| Prepare a new delivery instruction for an editor. | Empty start | ID copied once, same ID in a multiline definition, no belief that it was saved. | 2 activations to ID copy |
| Reword the label requirement and check who depends on it. | Label detail | Same ID, REF and note after external save and reload. Can identify an affected parent. | At most 1 activation to begin revision |
| Find OPS-000031, inspect its parent and come back. | Northline dashboard | Correct parent, original filter, selected row visible. | At most 4 activations excluding typing |
| Recover after the manifest is fixed. | Invalid input | Identifies path and reloads valid data. | 1 Retry |

Count intentional clicks or key commands, excluding text entry and native file chooser
interactions. Also record elapsed task time, first wrong turn, assistance, modal and
window switches, recovery, perceived confidence from 1 to 5 and a short verbatim note.
Use a separate unprompted work sample to estimate task frequency. Measure active time
by task family over at least two workdays per participant. Exclude waiting for a test
run and count it separately. Rank families by active time and compare the four largest
shares with the 80% hypothesis. Do not infer daily frequencies from scripted tasks.

A proposed release target is at least five of six unassisted completions per task
and zero lost edits, duplicate IDs caused by the UI or false save confirmations.
Treat this as a formative decision rule. If a target is missed, reproduce the first
wrong turn, revise one path and repeat with fresh participants. Recheck failed
keyboard tasks without a pointer. Verify the [display matrix](presentation.md)
separately. Never substitute screenshots for participant observations.

### Blank observation record

```text
Participant code | role | experience | input | client size | scale | build
Task | initial state | result | time | activations | window switches
First wrong turn | recovery | help needed | confidence | participant words
Finding | severity | proposed change | linked requirement | retest result
```
