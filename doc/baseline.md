# Baselines

A trace baseline freezes the complete trace chain of a product at one moment:
which requirements existed, how they refine each other, and which architecture,
code and tests back each of them. Years later you can still show that state,
prove that nothing in it was altered, and compare it with any other state.

For a walk through all steps, see the [minimal example](example/minimal.md).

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

![Each system has its own versions over time. Without a baseline nobody knows which version of each system belonged to release 2.4. With a baseline one line pins exactly one state per system.](images/baseline-problem.svg)

A trace baseline solves exactly this. When you release, you create one. It
records the chain together with a precise, checkable reference to every
source it came from. You can then answer all three questions above from the
baseline alone.

## What you get

| Property | What it means for you |
|---|---|
| Complete | Requirements, links, architecture, code and test evidence in one place, for one product state. |
| Frozen | A baseline never changes after it is created. A new state means a new baseline. |
| Verifiable | One command proves, offline, that the baseline still matches the sources it names, bit for bit. |
| Consistent | The test results in a baseline belong to exactly the code state it pins. |
| Comparable | Any two baselines can be compared: what was added, removed, changed, and which links became suspect. |
| Readable without Tracewerk | Everything is plain, sorted JSON with SHA-256 hashes. An auditor can read it in ten years with any text editor. |
| Cheap | If nothing in the chain changed, nothing new is stored. Many baselines of a slowly moving product cost almost no space. |

The standards for safety and medical software (ISO 26262, DO-178C,
IEC 62304, Automotive SPICE, EN 50716) all demand that trace evidence is
identified, versioned, change controlled and retrievable for a released
configuration. None of them prescribes a format. A trace baseline is one
concrete way to meet that demand.

## One trace repository per product

Every product has exactly one **trace repository**. It is a plain Git
repository that holds the evidence, not the product:

| In the trace repository | Not in the trace repository |
|---|---|
| `tracewerk.toml`: which sources make up the product | Source code, tests, build files |
| Imported data in the [intermediate format](intermediate-format.md) | Requirements that authors keep next to the code |
| Title and description of every ID in [`id-data/`](intermediate-format.md#id-data-one-file-per-id) | |
| Frozen copies of sources without their own history | DOORS, Jira, Confluence themselves |
| The review ledger | |
| All baselines | |

Every source is outside the trace repository and is pinned from there, the
code repositories as well as DOORS or a Word file. There is no special case
for "our own repository".

![Code repositories, DOORS and Jira are pinned from one trace repository that auditors can read](images/baseline-trace-repository.svg)

Why a separate repository:

- **Products span repositories.** Firmware, app and backend often live in
  different repositories. The trace repository is the neutral place that ties
  them together.
- **One writer.** Only Tracewerk writes, commits and pushes, usually in CI.
  Nobody edits or merges generated files by hand. See
  [database synchronization](database-synchronization.md).
- **Access.** An auditor, QA or a customer can read the evidence without
  access to the source code.
- **Retention.** Evidence must be kept for 10 to 25 years. Code repositories
  move, get renamed or archived. The trace repository stays.
- **No self-reference.** Tracewerk never reads its own output as a source.

`tracewerk init` creates the structure. Developers still run `tracewerk check`
at any time: it computes the chain in memory from the current working copies
and writes nothing.

## How it works at a glance

![The baseline manifest points to items, pins, frozen copies, locators, results and the report, each with its hash](images/baseline-overview.svg)

Three ideas carry the design:

1. **Separate meaning from location.** What a requirement says and how it links
   is stored apart from where it happens to sit in a file.
2. **Identify content by its hash.** Equal content always has the same
   fingerprint, so unchanged data never produces a change.
3. **Pin every source.** Each source is referenced by an exact state. Every
   source that is not a Git repository is also frozen, so a baseline never
   depends on another system staying available.

## Meaning, location and observations

Tracewerk converts every source into its [intermediate format](intermediate-format.md).
That format keeps three kinds of data apart:

| Kind | Example | Changes | In the trace repository |
|---|---|---|---|
| Meaning | Requirement text, attributes, links | Rarely, only by real edits | Committed in `trace/` and `id-data/`, shared between baselines |
| Location | File, line, DOORS object, Jira key | With almost every edit | Frozen once per baseline |
| Observation | Test outcomes | With every test run | Frozen once per baseline |

Every item carries two fingerprints: `text_hash` for what it says and
`link_hash` for how it links. Normalization strips formatting before hashing,
and the `TW:` token, not the line number, anchors each item in its source. So
imports can run as often as you like: if nothing in the meaning changed, no
file changes. The [intermediate format](intermediate-format.md) page defines
records, fingerprints, normalization and canonical serialization in detail.

```console
$ tracewerk import
git/shop             unchanged
doors/pickup-spec    unchanged
jira/BAK             1 item text changed (BAK-142), 2 links now suspect
word/customer-spec   unchanged
```

### Keeping imported data current

Imported data is only useful if it matches the sources. Two rules make sure
of that:

- `tracewerk import --check` imports into memory and compares with the
  committed files. It fails if they differ. Run it in CI of the trace
  repository, so stale data cannot be committed unnoticed.
- Imported files are never edited or merged by hand. When two colleagues
  import the same source at the same time, the newer state of the source wins
  as a whole ([details](database-synchronization.md#imported-data-the-newer-state-wins)).

## Sources and pins

A baseline must name, for each source, the exact state it was built from. That
reference is the pin. Every source that is not a Git repository is frozen as
well: Tracewerk stores the raw export or file byte for byte under
`frozen/<system>/<name>/`, named by its SHA-256. The pin of the origin system stays
in the baseline as provenance.

| Source | Pin | Frozen copy |
|---|---|---|
| Git repository | Commit hash | Not needed, Git keeps it |
| Test results | Tested commit, CI run, report hash | The report |
| IBM DOORS Next | Baseline or global configuration URI (OSLC) | ReqIF or OSLC export |
| IBM DOORS classic | Module and baseline number | Export |
| Jama, Polarion, codebeamer | Project and baseline or revision ID | Export |
| Confluence | Page ID and version number | Page export |
| Jira | Query and fetch time | Export, Jira has no baselines |
| Word file sent by e-mail | None | The file, it is its only version |

Freezing every external source has two reasons. First, origin systems forget:
Confluence and SharePoint retention deletes old versions, Jira has no history
of its own, and a DOORS server may be gone in ten years. Second, Tracewerk
works offline. [Importers](importers.md) fetch from DOORS or Jira before Tracewerk runs and
hand it files. Tracewerk itself never opens a network connection, so verify
must work from frozen data alone.

The same content is stored once, no matter how many baselines use it.

### Test results belong to one code state

A baseline that says "all tests passed" must mean: passed on exactly the code
it pins. So each results file records the commit that was tested, and whether
the working tree was clean. `tracewerk baseline create` fails if the tested
commit differs from the pinned commit of that repository or if the tree was
dirty.

![Only the clean CI run on the pinned commit is accepted](images/baseline-test-results.svg)

### The worst case: a Word file sent around by e-mail

No system remembers its versions, and several copies may circulate. Tracewerk
takes over the job:

- On import, the file is frozen. Its version is its hash, not its file name or
  date.
- The document has a stable logical ID, set in `tracewerk.toml` or as a
  `TW:DOC:<id>` token inside the document (`tracewerk id --role DOC`). The
  chain refers to "document X in version `sha256:...`".
- The import records who imported it, when and from which file name. For
  e-mailed documents this is the only provenance there is.
- Two different files with the same document ID and no clear order are
  reported as a conflict. That is the typical accident with e-mailed documents,
  and you want to know about it before a release.
- `tracewerk check` lists every source that has no pin. In release mode that is
  an error.

## The baseline manifest

A baseline is one small file in the trace repository. It names, per source,
the items file, the pin, the frozen copy, the locators and the test results,
each with its hash. It also names the Git tree of `id-data/`, which covers title
and description of every ID byte for byte, and the computed report of the
whole chain:

```json
{
  "format": "tracewerk-baseline/1",
  "name": "release-2.4",
  "created_by": "tracewerk 1.6.0",
  "workspace_hash": "sha256:5d1c...",
  "report": { "path": "baselines/release-2.4/report.json", "sha256": "4e2a..." },
  "id_data": { "path": "id-data/", "git_tree": "8e1f..." },
  "sources": [
    {
      "source": "git/shop",
      "producers": ["tracewerk-markdown 1.6.0", "tracewerk-text 1.6.0"],
      "items": { "path": "trace/git/shop/items.jsonl", "sha256": "9f3a..." },
      "pin": { "kind": "git", "url": "https://git.example.com/bakery/shop.git", "commit": "3bf9736..." },
      "locators": { "path": "baselines/release-2.4/git/shop/loc.jsonl", "sha256": "c21e..." }
    },
    {
      "source": "doors/pickup-spec",
      "producers": ["doors-reqif-export 4.2"],
      "items": { "path": "trace/doors/pickup-spec/items.jsonl", "sha256": "77b0..." },
      "pin": { "kind": "doors-next", "configuration": "https://doors.example/rm/cm/baseline/_8fQ..." },
      "frozen": { "path": "frozen/doors/pickup-spec/2c9d...", "sha256": "2c9d..." },
      "locators": { "path": "baselines/release-2.4/doors/pickup-spec/loc.jsonl", "sha256": "e04a..." }
    },
    {
      "source": "jira/BAK",
      "producers": ["jira-export 2.0"],
      "items": { "path": "trace/jira/BAK/items.jsonl", "sha256": "a4c9..." },
      "pin": { "kind": "jira", "query": "project = BAK", "fetched_at": "2026-12-15T21:04:11Z" },
      "frozen": { "path": "frozen/jira/BAK/e81d...", "sha256": "e81d..." },
      "locators": { "path": "baselines/release-2.4/jira/BAK/loc.jsonl", "sha256": "1b77..." }
    },
    {
      "source": "word/customer-spec",
      "producers": ["tracewerk-docx 0.3.1"],
      "items": { "path": "trace/word/customer-spec/items.jsonl", "sha256": "51ff..." },
      "pin": { "kind": "file", "document_id": "CUST-SPEC-PICKUP", "original_name": "customer-spec-pickup.docx", "imported_by": "j.doe" },
      "frozen": { "path": "frozen/word/customer-spec/0b7c...", "sha256": "0b7c..." },
      "locators": { "path": "baselines/release-2.4/word/customer-spec/loc.jsonl", "sha256": "90d2..." }
    },
    {
      "source": "ci/shop",
      "producers": ["tracewerk-junit 1.6.0"],
      "pin": { "kind": "test-run", "tests": "git/shop", "tested_commit": "3bf9736...", "clean": true, "run": "https://ci.example/shop/runs/8812" },
      "results": { "path": "baselines/release-2.4/ci/shop/results.jsonl", "sha256": "d83f..." }
    }
  ]
}
```

The producers and their versions are recorded here, once per baseline, and not in
the committed items files. A Tracewerk update therefore does not touch any
committed file unless the meaning really changes. Because files are
identified by content, two baselines of an unchanged product point to the
same items files. A new baseline then costs only its manifest, its locators,
its results and its report.

## Working with baselines

### Create

```console
$ tracewerk baseline create release-2.4
Resolving pins
  git/shop             commit 3bf9736
  doors/pickup-spec    doors-next baseline _8fQ...      frozen sha256:2c9d...
  jira/BAK             jira project = BAK               frozen sha256:e81d...
  word/customer-spec   file CUST-SPEC-PICKUP            frozen sha256:0b7c...
  ci/shop              run 8812 on git/shop@3bf9736     clean, matches pin
Writing baselines/release-2.4.json, 4 locator files, 1 results file, report.json
Workspace hash sha256:5d1c...
```

Creating a baseline is a deliberate act, usually as part of a release. It is
the only moment when locations, test results and the computed report are
written to the trace repository. Tracewerk commits the result, tags the commit
with the name of the baseline and pushes both.

### Verify

```console
$ tracewerk baseline verify release-2.4
manifest                       ok
items files (4)                ok, hashes match
id-data tree                   ok, git tree matches
frozen copies (3)              ok, hashes match
locator files (4)              ok, hashes match
results files (1)              ok, hashes match
pins                           5 of 5 resolved
re-derived items               identical to baseline
recomputed report              identical to baseline
anchors                        212 of 212 found
```

Verify works offline. It converts the pinned Git states and the frozen copies
again, recomputes the chain and expects the same hashes for the items and the
same report. If they match, the chain provably came from exactly these
sources, and the computed result is the one that was released. Git sources
need a local clone of the pinned repositories. If a pinned commit is missing
there, verify says so per source.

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
release-2.4   2026-12-15   44 of 50 verified
release-2.3   2026-09-02   41 of 48 verified
```

## Suspect links and reviews

A link is suspect when something on it changed since someone last confirmed
that the link is still correct. Tracewerk detects this with the
[`text_hash`](intermediate-format.md#fingerprints-and-normalization) of the
requirements involved:

| Link | Becomes suspect when | Review key |
|---|---|---|
| `REF` between two requirements | The text of either requirement changes | `(REF, text_hash of child, text_hash of parent)` |
| `ARCH`, `IMPL`, `VER` from a file to a requirement | The text of the requirement changes | `(role, file, text_hash of requirement)` |

![Link states and an example where only the links of the changed requirement become suspect](images/baseline-suspect-links.svg)

A code change alone does not make an `IMPL` or `VER` link suspect. Tests check
code on every run. A changed requirement, however, means that someone must
look again at whether the code and the tests still fit it.

The confirmation itself is a human decision, not derived data. It is stored in
`reviews.jsonl` in the trace repository, keyed by content:

```console
$ tracewerk suspect
REF   0EE29B129ADF18AC -> 0EE29784957072DA   parent text changed
IMPL  src/orders.py -> 0EE29B129ADF18AC       requirement text changed
$ tracewerk review 0EE29B129ADF18AC --by j.doe
2 links confirmed
```

Tracewerk computes the state of every link from the ledger and the current
items alone, without any extra bookkeeping:

| State | Meaning |
|---|---|
| reviewed | A review exists for exactly the current hashes |
| suspect | Reviews exist for this link, but only for older hashes |
| unreviewed | No review exists for this link yet, for example a new link |

In release mode, suspect and unreviewed links are errors. The ledger only
grows: an old review is never removed, so it also shows who confirmed what
and when. Because reviews are only appended, the reviews of several
colleagues always merge without a conflict.

Because the key is the content and not a version number, a review stays valid
in every baseline that contains the same texts, and it comes back by itself
when a change is reverted. Tracewerk can always recompute derived data. It can
never recompute a review, so the ledger is part of every baseline.

## Integrity

- All hashes are SHA-256. Where the data lives in Git, the Git blob ID (SHA-256
  object format) can be used directly, so the content can still be fetched with
  `git cat-file` after a file was moved.
- The manifest is written in canonical form and has its own hash.
- The Git tag of the baseline names the commit that adds the manifest: the
  commit covers the manifest, and the manifest covers every file, the
  `id-data/` tree and every pin.
- The baseline records the Tracewerk version and the producer of every source.
  Tool qualification under DO-330 or ISO 26262 is tied to a tool version, so
  this belongs to the evidence.

![The tag names the commit, the commit covers the manifest, the manifest every file and pin](images/baseline-integrity.svg)

## Layout of the trace repository

| Path | Content | Committed |
|---|---|---|
| `tracewerk.toml` | The sources of the product, one table per system and name | Yes |
| `trace/<system>/<name>/items.jsonl` | Meaning, one file per source ([why two levels](intermediate-format.md#one-directory-per-system)) | Yes, changes only with meaning |
| `exports/<system>/<name>/` | Latest raw export of each [importer](importers.md) | No, ignored |
| `frozen/<system>/<name>/<sha256>` | Frozen raw exports and files | Yes, through Git LFS for large binaries |
| `id-data/<first two>/<ID>.md` | Title, description and creation of every ID ([details](intermediate-format.md#id-data-one-file-per-id)) | Yes |
| `reviews.jsonl` | Review ledger for suspect links | Yes |
| `baselines/<baseline>.json` | Baseline manifest | Yes |
| `baselines/<baseline>/<system>/<name>/loc.jsonl` | Locators and diagnostics frozen for that baseline | Yes |
| `baselines/<baseline>/<system>/<name>/results.jsonl` | Test outcomes frozen for that baseline | Yes |
| `baselines/<baseline>/report.json` | Computed chain and coverage of that baseline | Yes |
| `.tracewerk/cache/` | Live locators, results and import state | No, ignored |

## When a source adapter changes

If a source adapter improves its normalization, hashes may change although no
source changed. Every items file records its normalizer version, and a
adapter update is applied as its own commit, never hidden in a normal
import. Old baselines stay valid because their files name the versions they
were built with. Details are in
[the intermediate format](intermediate-format.md#when-the-normalization-rules-change).

## Design decisions

| Question | Decision | Reason |
|---|---|---|
| Keep trace data in the product repository? | No, one trace repository per product. | Products span repositories, evidence outlives code repositories, and there is one writer. |
| Commit all derived data on every import? | No. Only the items files, and only when their meaning changes. | Locations change constantly and would bury real changes in noise. |
| Rely on the baselines of DOORS or Jama alone? | No. Pin them and freeze an export. | Systems forget versions, and verify must work offline. |
| Accept test results from any run? | No. Only from a clean run on the pinned commit. | Otherwise "all tests passed" may refer to other code. |
| Where do title and description live? | In `id-data/`, one Markdown file per ID, outside the source directories. | One place per ID that survives moves between systems, readable diffs, formatting kept. |
| Store line numbers? | Only inside a baseline, as display data in the locators. | The `TW:` token is the stable anchor. |
| SHA-1 or SHA-256? | SHA-256. | SHA-1 is no longer collision resistant; Git itself moved to SHA-256. |
| Who commits, pulls and pushes? | Tracewerk, around every command that changes something. | See [database synchronization](database-synchronization.md). |
| Name it snapshot? | No, baseline. | Auditors, standards and requirement tools all say baseline. A snapshot sounds temporary. |
