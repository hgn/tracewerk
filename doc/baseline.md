# Baselines

A trace baseline freezes the complete trace chain of a product at one moment:
which requirements existed, how they refine each other, and which architecture,
code and tests back each of them. Years later you can still show that state,
prove that nothing in it was altered, and compare it with any other state.

> Status: design. This page describes the target mechanism. The commands shown
> here are the intended interface.

## The problem in one story

Your team ships release 2.4 of a product. Three years later one of these
things happens:

- An auditor asks: "Show me, for the version you shipped, which requirements
  were verified by which tests, and prove the tests passed."
- A customer reports a fault and asks whether requirement "Mark paid orders
  ready" was covered in 2.4 or only added in 2.5.
- Your safety assessor wants to know what changed between 2.3 and 2.4 and
  whether every affected link was reviewed again.

By then everything has moved on. The requirements were edited, tests were
renamed, the architecture page in the wiki was rewritten, the Jira stories were
closed and changed, and the customer specification that once arrived as a
Word file by e-mail exists in four slightly different copies on four laptops.
Running Tracewerk today shows today's chain. It cannot tell you what was true
back then.

A trace baseline solves exactly this. When you release, you create one. It
records the chain together with a precise, checkable reference to every
source it came from. You can then answer all three questions above from the
baseline alone.

## What you get

| Property | What it means for you |
|---|---|
| Complete | Requirements, links, architecture, code and test evidence in one place, for one product state. |
| Frozen | A baseline never changes after it is created. A new state means a new baseline. |
| Verifiable | One command proves that the baseline still matches the sources it names, bit for bit. |
| Comparable | Any two baselines can be compared: what was added, removed, changed, and which links became suspect. |
| Readable without Tracewerk | Everything is plain, sorted JSON with SHA-256 hashes. An auditor can read it in ten years with any text editor. |
| Cheap | If nothing in the chain changed, nothing new is stored. Many baselines of a slowly moving product cost almost no space. |

The standards for safety and medical software (ISO 26262, DO-178C,
IEC 62304, Automotive SPICE, EN 50716) all demand that trace evidence is
identified, versioned, change controlled and retrievable for a released
configuration. None of them prescribes a format. A trace baseline is one
concrete way to meet that demand.

## How it works at a glance

```text
baselines/release-2.4.json            the baseline: one small manifest file in Git
   |
   |-- per source: items file + SHA-256 ----> trace/<source>.items.jsonl
   |                                          what the chain means
   |-- per source: pin ----------------------> exact state in the origin system
   |                                          (Git commit, DOORS baseline, frozen file)
   |-- per source: locators + SHA-256 -------> baselines/release-2.4/<source>.loc.jsonl
   |                                          where each item sits in that state
   |-- per source: results + SHA-256 --------> baselines/release-2.4/<source>.results.jsonl
   |                                          test outcomes of that state
   '-- report + SHA-256 ---------------------> baselines/release-2.4/report.json
                                              the computed chain and coverage
```

Three ideas carry the design:

1. **Separate meaning from location.** What a requirement says and how it links
   is stored apart from where it happens to sit in a file.
2. **Identify content by its hash.** Equal content always has the same
   fingerprint, so unchanged data never produces a change.
3. **Pin every source.** Each source is referenced by an exact, immutable
   state. Where the origin system cannot provide one, Tracewerk freezes a copy.

## Meaning, location and observations

Tracewerk converts every source into its [intermediate format](intermediate-format.md).
That format keeps three kinds of data apart:

| Kind | Example | Changes | In a baseline |
|---|---|---|---|
| Meaning | Requirement text, attributes, links | Rarely, only by real edits | Referenced by hash, shared between baselines |
| Location | File, line, DOORS object, Jira key | With almost every edit | Frozen once for that baseline |
| Observation | Test outcomes | With every test run | Frozen once for that baseline |

Every item carries two fingerprints: `text_hash` for what it says and
`link_hash` for how it links. Normalization strips formatting before hashing,
and the `TW:` token, not the line number, anchors each item in its source. So
imports can run as often as you like: if nothing in the meaning changed, no
file changes. The [intermediate format](intermediate-format.md) page defines
records, fingerprints, normalization and canonical serialization in detail.

```console
$ tracewerk import
counter-requirements   unchanged
pickup-spec            unchanged
stories                1 item text changed (BAK-142), 2 links now suspect
customer-spec          unchanged
```

## Sources and pins

A baseline must name, for each source, the exact state it was built from. That
reference is the pin. Pins differ in how strongly the origin system guarantees
the state:

| Source | Pin | Strength |
|---|---|---|
| Git repository | Commit or tree hash | Immutable |
| IBM DOORS Next | Baseline or global configuration URI (OSLC) | Immutable |
| IBM DOORS classic | Module and baseline number | Immutable |
| Jama, Polarion, codebeamer | Project and baseline or revision ID | Immutable |
| Confluence | Page ID and version number, plus frozen copy | Versioned, but old versions can be deleted |
| Jira | Frozen export only | No baselines in the system |
| Word file sent by e-mail | Frozen file only | Nothing to refer to |

"Frozen" means Tracewerk stores the raw export or file byte for byte in a
content-addressed store, named by its SHA-256. For such sources the pin is
that hash. The same content is stored once, no matter how many baselines use
it.

### The worst case: a Word file sent around by e-mail

No system remembers its versions, and several copies may circulate. Tracewerk
takes over the job:

- On import, the file is frozen. Its version is its hash, not its file name or
  date.
- The document has a stable logical ID, set in the manifest or as a
  `TW:DOC:<id>` token inside the document. The chain refers to "document X in
  version `sha256:...`".
- The import records who imported it, when, from which file name and with which
  converter version. For e-mailed documents this is the only provenance there
  is.
- Two different files with the same document ID and no clear order are
  reported as a conflict. That is the typical accident with e-mailed documents,
  and you want to know about it before a release.
- `tracewerk check` lists every source that has no pin. In release mode that is
  an error.

## The baseline manifest

A baseline is one small file in the repository. It names, per source, the
items file, the pin, the locators and the test results, each with its hash,
and the computed report of the whole chain:

```json
{
  "format": "tracewerk-baseline/1",
  "name": "release-2.4",
  "created_by": "tracewerk 1.6.0",
  "workspace_hash": "sha256:5d1c...",
  "report": { "path": "baselines/release-2.4/report.json", "sha256": "4e2a..." },
  "sources": [
    {
      "name": "counter-requirements",
      "items": { "path": "trace/counter-requirements.items.jsonl", "sha256": "9f3a..." },
      "pin": { "kind": "git", "commit": "3bf9736...", "strength": "immutable" },
      "locators": { "path": "baselines/release-2.4/counter-requirements.loc.jsonl", "sha256": "c21e..." }
    },
    {
      "name": "pickup-spec",
      "items": { "path": "trace/pickup-spec.items.jsonl", "sha256": "77b0..." },
      "pin": { "kind": "doors-next", "configuration": "https://doors.example/rm/cm/baseline/_8fQ...", "strength": "immutable" },
      "locators": { "path": "baselines/release-2.4/pickup-spec.loc.jsonl", "sha256": "e04a..." }
    },
    {
      "name": "stories",
      "items": { "path": "trace/stories.items.jsonl", "sha256": "a4c9..." },
      "pin": { "kind": "frozen", "sha256": "e81d...", "query": "project = BAK", "fetched_at": "2026-12-15T21:04:11Z", "strength": "frozen" },
      "locators": { "path": "baselines/release-2.4/stories.loc.jsonl", "sha256": "1b77..." }
    },
    {
      "name": "customer-spec",
      "items": { "path": "trace/customer-spec.items.jsonl", "sha256": "51ff..." },
      "pin": { "kind": "frozen", "sha256": "0b7c...", "original_name": "customer-spec-pickup.docx", "imported_by": "j.doe", "strength": "frozen" },
      "locators": { "path": "baselines/release-2.4/customer-spec.loc.jsonl", "sha256": "90d2..." }
    },
    {
      "name": "test-results",
      "pin": { "kind": "git", "commit": "3bf9736...", "strength": "immutable" },
      "results": { "path": "baselines/release-2.4/test-results.results.jsonl", "sha256": "d83f..." }
    }
  ]
}
```

Every items file names the producer and normalizer that wrote it, so the
baseline knows exactly how its data was derived. Because files are identified
by content, two baselines of an unchanged product point to the same items
files. A new baseline then costs only its manifest, its locators, its results
and its report.

## Working with baselines

### Create

```console
$ tracewerk baseline create release-2.4
Resolving pins
  counter-requirements   git 3bf9736                      immutable
  pickup-spec            doors-next baseline _8fQ...      immutable
  stories                frozen sha256:e81d...            frozen (Jira has no baselines)
  customer-spec          frozen sha256:0b7c...            frozen (no origin system)
Writing baselines/release-2.4.json, 4 locator files, 1 results file, report.json
Workspace hash sha256:5d1c...
```

Creating a baseline is a deliberate act, usually as part of a release. It is
the only moment when locations, test results and the computed report are
written to the repository. Commit
the result and create a signed tag on that commit.

### Verify

```console
$ tracewerk baseline verify release-2.4
manifest                       ok
items files (4)                ok, hashes match
locator files (4)              ok, hashes match
results files (1)              ok, hashes match
pins                           4 of 4 resolved
re-derived items               identical to baseline
recomputed report              identical to baseline
anchors                        212 of 212 found
```

Verify converts the pinned sources again and recomputes the chain from the
frozen data. It expects the same hashes for the items and the same report. If
they match, the chain provably came from exactly these sources, and the
computed result is the one that was released. If an origin system is unreachable or deleted its baseline, verify
says so per source. Frozen sources can always be verified.

### Compare

```console
$ tracewerk baseline diff release-2.3 release-2.4
requirements   +3  -1  ~4 text changed
links          +7  -2
suspect        5 links need review (content changed on one end)
coverage       verified 41 -> 44, failed 1 -> 0, unverified 6 -> 5
```

This is the report a safety assessor or a medical regulator asks for: the
difference between two released states and its effect.

### List

```console
$ tracewerk baseline list
release-2.4   2026-12-15   44 of 50 verified   signed
release-2.3   2026-09-02   41 of 48 verified   signed
```

## Suspect links and reviews

A link is suspect when the content on either end changed since someone last
confirmed that the link is still correct. Tracewerk detects this with the
[`text_hash`](intermediate-format.md#fingerprints-and-normalization) of both ends.

The confirmation itself is a human decision, not derived data. It is stored in
a small review ledger in the repository, keyed by content:

```text
(text_hash of child, link kind, text_hash of parent)  ->  reviewed by, date
```

Because the key is the content and not a version number, a review stays valid
in every baseline that contains the same two texts, and it comes back by
itself when a change is reverted. Tracewerk can always recompute derived data.
It can never recompute a review, so the ledger is part of every baseline.

## Integrity

- All hashes are SHA-256. Where the data lives in Git, the Git blob ID (SHA-256
  object format) can be used directly, so the content can still be fetched with
  `git cat-file` after a file was moved.
- The manifest is written in canonical form and has its own hash.
- A signed Git tag on the commit that adds the manifest closes the chain: the
  signature covers the commit, the commit covers the manifest, the manifest
  covers every file and every pin.
- The baseline records the Tracewerk version, and every items file records its
  producer and normalizer version. Tool
  qualification under DO-330 or ISO 26262 is tied to a tool version, so this belongs to
  the evidence.

## Where everything lives

| Path | Content | In Git |
|---|---|---|
| `trace/<source>.items.jsonl` | Meaning, one file per source | Yes, changes only with meaning |
| `trace/frozen/<sha256>` | Frozen raw exports and files | Yes, through Git LFS for large binaries |
| `trace/reviews.jsonl` | Review ledger for suspect links | Yes |
| `baselines/<name>.json` | Baseline manifest | Yes |
| `baselines/<name>/<source>.loc.jsonl` | Locators and diagnostics frozen for that baseline | Yes |
| `baselines/<name>/<source>.results.jsonl` | Test outcomes frozen for that baseline | Yes |
| `baselines/<name>/report.json` | Computed chain and coverage of that baseline | Yes |
| `.tracewerk/cache/` | Live locators, results and import state | No |

## When the converter changes

If a converter improves its normalization, hashes may change although no
source changed. Every items file records its normalizer version, and a
converter update is applied as its own commit, never hidden in a normal
import. Old baselines stay valid because their files name the versions they
were built with. Details are in
[the intermediate format](intermediate-format.md#when-the-normalization-rules-change).

## Design decisions

| Question | Decision | Reason |
|---|---|---|
| Commit all derived data on every import? | No. Only the items files, and only when their meaning changes. | Locations change constantly and would bury real changes in noise. |
| Rely on the baselines of DOORS or Jama alone? | Pin them, freeze everything without guarantees. | Jira has no baselines, Confluence and SharePoint delete old versions, a mailed Word file has nothing. |
| Store line numbers? | Only inside a baseline, as display data in the locators. | The `TW:` token is the stable anchor. |
| SHA-1 or SHA-256? | SHA-256. | SHA-1 is no longer collision resistant; Git itself moved to SHA-256. |
| Name it snapshot? | No, baseline. | Auditors, standards and requirement tools all say baseline. A snapshot sounds temporary. |
