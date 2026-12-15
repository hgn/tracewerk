# Trace baselines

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
baselines/release-2.4.json          the baseline: one small manifest file in Git
   |
   |-- per source: semantic file + SHA-256 ----> trace/<source>.json
   |                                              what the chain means
   |-- per source: pin -------------------------> exact state in the origin system
   |                                              (Git commit, DOORS baseline, frozen file)
   '-- per source: locators + SHA-256 ---------> baselines/release-2.4/<source>.loc.json
                                                  where each item sits in that state
```

Three ideas carry the design:

1. **Separate meaning from location.** What a requirement says and how it links
   is stored apart from where it happens to sit in a file.
2. **Identify content by its hash.** Equal content always has the same
   fingerprint, so unchanged data never produces a change.
3. **Pin every source.** Each source is referenced by an exact, immutable
   state. Where the origin system cannot provide one, Tracewerk freezes a copy.

## Two layers: meaning and location

Tracewerk reads every source (Markdown, YAML, code, test reports, and through
adapters Word, DOORS, Jira, Confluence) into an internal intermediate format.
That format is split into two layers.

| | Semantic layer | Location layer |
|---|---|---|
| Holds | ID, kind, title, normalized text, attributes, links (REF, ARCH, IMPL, VER) | File, line, paragraph, page, source revision, import time |
| Changes when | The meaning of the chain changes | Almost always: someone adds a line above, a page is reflowed |
| Stored | Committed in Git as `trace/<source>.json` | Local cache, not committed. Frozen once per baseline. |
| Used for | Coverage, diffs, suspect links, baselines | Showing you where to look, opening the editor |

Why the split matters: if line numbers were part of the committed data, adding
one comment at the top of a file would change the data of every requirement
below it. Every import would produce a diff, and real changes would drown in
noise.

### The anchor is the token, not the line

Every traced item carries a `TW:` token in its source: `TW:DEF:` in a
requirement, `TW:IMPL:` in code, `TW_VER_` in a test name. That token is
already unique. So a location does not need a line number to be reliable. It
needs the pinned source state and the token as anchor:

```text
0EE29B129ADF18AC  ->  git   src/orders.py          anchor TW:IMPL:0EE29B129ADF18AC
0EE29B1CAA7F0B45  ->  doors object 12, version 7   attribute TW-Def
0EE29B129ADF18AC  ->  jira  BAK-142                field Description
```

Line, page and paragraph are computed when you look, by finding the anchor in
the pinned state. They are display data, never identity.

## Fingerprints

Each item in the semantic layer gets two fingerprints, both SHA-256:

| Fingerprint | Computed over | Changes when |
|---|---|---|
| `text_hash` | The normalized text and attributes of the item | Someone changes what the item says |
| `link_hash` | The sorted set of the item's links | The chain around the item changes |

Normalization removes everything that is presentation, not meaning:

| Removed or unified | Example |
|---|---|
| Unicode variants | Composed and decomposed umlauts become one form (NFC) |
| Whitespace | Line wrapping, double spaces, trailing blanks |
| Markup and styling | Bold, fonts, colors, Markdown emphasis |
| Typography | Smart quotes, soft hyphens, non-breaking spaces |
| Generated text | Automatic numbering such as "2.1", fields, tables of contents |
| Editing artifacts | Tracked changes and comments in Word |

The result decides what an import means:

| What changed in a source | `text_hash` | `link_hash` | Effect |
|---|---|---|---|
| Formatting, wrapping, position | same | same | Nothing. No file is written. |
| The wording of a requirement | new | same | Content changed. Links to it become suspect. |
| A `TW:REF` was added or removed | same | new | The chain changed. |
| Both | new | new | Both effects. |

## Import as often as you like

Imports are meant to run all the time, on every save, every CI run, every
hour. They must not create noise in Git. Four rules guarantee that:

1. **Canonical output.** Keys and lists are sorted, numbers and strings have one
   spelling, there are no timestamps. Equal content gives equal bytes.
2. **Write only on change.** A semantic file is rewritten only when its canonical
   content differs. After an import without real change, `git status` is clean.
3. **Hash tree.** Item hashes roll up into one hash per source and one per
   workspace. Equal workspace hash means nothing changed, answered in one
   comparison even for tens of thousands of requirements. Otherwise only the
   changed branches are visited.
4. **Skip unchanged sources.** A source whose raw bytes, Git blob, Jira
   version or HTTP ETag did not change is not converted again.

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
semantic file with its hash, the pin and the locator file:

```json
{
  "format": "tracewerk-baseline/1",
  "name": "release-2.4",
  "created_by": "tracewerk 1.6.0",
  "normalizer": "2",
  "workspace_hash": "sha256:5d1c...",
  "sources": [
    {
      "name": "counter-requirements",
      "semantic": { "path": "trace/counter-requirements.json", "sha256": "9f3a..." },
      "pin": { "kind": "git", "commit": "3bf9736...", "strength": "immutable" },
      "locators": { "path": "baselines/release-2.4/counter-requirements.loc.json", "sha256": "c21e..." }
    },
    {
      "name": "pickup-spec",
      "semantic": { "path": "trace/pickup-spec.json", "sha256": "77b0..." },
      "pin": { "kind": "doors-next", "configuration": "https://doors.example/rm/cm/baseline/_8fQ...", "strength": "immutable" },
      "locators": { "path": "baselines/release-2.4/pickup-spec.loc.json", "sha256": "e04a..." }
    },
    {
      "name": "stories",
      "semantic": { "path": "trace/stories.json", "sha256": "a4c9..." },
      "pin": { "kind": "frozen", "sha256": "e81d...", "query": "project = BAK", "fetched_at": "2026-12-15T21:04:11Z", "strength": "frozen" },
      "locators": { "path": "baselines/release-2.4/stories.loc.json", "sha256": "1b77..." }
    },
    {
      "name": "customer-spec",
      "semantic": { "path": "trace/customer-spec.json", "sha256": "51ff..." },
      "pin": { "kind": "frozen", "sha256": "0b7c...", "original_name": "customer-spec-pickup.docx", "strength": "frozen" },
      "locators": { "path": "baselines/release-2.4/customer-spec.loc.json", "sha256": "90d2..." }
    }
  ]
}
```

Because files are identified by content, two baselines of an unchanged
product point to the same semantic files. A new baseline then costs only its
manifest and its locator files.

## Working with baselines

### Create

```console
$ tracewerk baseline create release-2.4
Resolving pins
  counter-requirements   git 3bf9736                      immutable
  pickup-spec            doors-next baseline _8fQ...      immutable
  stories                frozen sha256:e81d...            frozen (Jira has no baselines)
  customer-spec          frozen sha256:0b7c...            frozen (no origin system)
Writing baselines/release-2.4.json and 4 locator files
Workspace hash sha256:5d1c...
```

Creating a baseline is a deliberate act, usually as part of a release. It is
the only moment when the location layer is written to the repository. Commit
the result and create a signed tag on that commit.

### Verify

```console
$ tracewerk baseline verify release-2.4
manifest                       ok
semantic files (4)             ok, hashes match
locator files (4)              ok, hashes match
pins                           4 of 4 resolved
re-derived semantic layer      identical to baseline
anchors                        212 of 212 found
```

Verify recomputes the semantic layer from the pinned sources and expects the
same hashes. If they match, the chain provably came from exactly these
sources. If an origin system is unreachable or deleted its baseline, verify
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
`text_hash` of both ends.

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
- The baseline records the Tracewerk version and the normalizer version. Tool
  qualification under DO-330 or ISO 26262 is tied to a tool version, so this
  belongs to the evidence.

## Where everything lives

| Path | Content | In Git |
|---|---|---|
| `trace/<source>.json` | Semantic layer, one file per source | Yes, changes only with meaning |
| `trace/frozen/<sha256>` | Frozen raw exports and files | Yes, through Git LFS for large binaries |
| `trace/reviews.json` | Review ledger for suspect links | Yes |
| `baselines/<name>.json` | Baseline manifest | Yes |
| `baselines/<name>/<source>.loc.json` | Locators frozen for that baseline | Yes |
| `.tracewerk/cache/` | Live location layer, import state | No |

## When the converter changes

Normalization rules live in code. If a converter improves, for example the
Word adapter reads tables better, hashes may change although no document
changed. That must never hide inside a normal import:

- Every semantic file records the normalizer version that produced it.
- A converter update is applied as its own step and its own commit, for
  example "re-baseline semantic layer for normalizer 3".
- Golden tests per adapter pin the normalized output of reference documents,
  so a rule change is always visible in review.

Old baselines stay valid: their manifest names the normalizer version they
were built with.

## Design decisions

| Question | Decision | Reason |
|---|---|---|
| Commit all derived data on every import? | No. Only the semantic layer, and only when it changes. | Locations change constantly and would bury real changes in noise. |
| Rely on the baselines of DOORS or Jama alone? | Pin them, freeze everything without guarantees. | Jira has no baselines, Confluence and SharePoint delete old versions, a mailed Word file has nothing. |
| Store line numbers? | Only inside a baseline, as display data. | The `TW:` token is the stable anchor. |
| SHA-1 or SHA-256? | SHA-256. | SHA-1 is no longer collision resistant; Git itself moved to SHA-256. |
| Name it snapshot? | No, baseline. | Auditors, standards and requirement tools all say baseline. A snapshot sounds temporary. |
