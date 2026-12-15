# Intermediate format

The intermediate format is the one data contract between everything that
produces trace data and everything that uses it. Converters write it,
Tracewerk computes the trace chain from it, and [baselines](baseline.md)
freeze it for years. This page defines it.

> Status: design. This page describes the target format.

## What the intermediate format is for

Requirements and evidence live in many places: Markdown and YAML files, source
code, JUnit reports, Word documents, DOORS modules, Jira projects, Confluence
pages. Tracewerk does not want to know the details of each of them when it
computes coverage. So every source is first converted into one common form:

```text
Markdown, YAML, code ----\
JUnit reports -----------+--> converter --> intermediate format --> Tracewerk core
Word, DOORS, Jira, ... --/                        |                  (chain, coverage,
                                                  |                   reports, GUI)
                                                  '--> baselines (frozen for years)
```

| Who | Role |
|---|---|
| Built-in converters | Read workspace files and test reports |
| Third-party converters | Export from DOORS, Jama, Jira, Confluence, Word, or any in-house tool |
| CI pipelines | Gather remote data and hand Tracewerk local files |
| Tracewerk core | Reads the format, never the original sources directly |
| Baselines | Freeze the format together with pins to the sources |

Because baselines keep these files for ten years or longer, the format is a
long-lived contract. It must stay stable, and it must still be able to grow.

## Design rules

| Rule | Why |
|---|---|
| **Meaning is separate from location and from observations** | Location and test outcomes change all the time. Meaning changes rarely. Mixing them makes every import look like a change. |
| **Canonical** | Equal content always gives equal bytes, so hashes and Git diffs show only real change. |
| **One file set per source** | Each source can be converted, hashed and compared on its own, in parallel. |
| **Line based** | One record per line, so Git diffs and merges work per requirement and large files stream. |
| **Self-describing** | Every file says which format version, which producer and which normalizer wrote it. |
| **Extensible without breaking** | New fields and record types can be added without invalidating any file written before. |
| **Readable without Tracewerk** | Plain UTF-8 JSON. An auditor can open it in any text editor. |

## Files and layout

Every source produces up to three files, all in [JSON Lines](https://jsonlines.org/)
(one JSON object per line):

| File | Content | Changes when | Committed |
|---|---|---|---|
| `trace/<source>.items.jsonl` | Meaning: items and edges | The meaning of the chain changes | Yes |
| `trace/<source>.loc.jsonl` | Location: where each record sits, plus diagnostics | Almost every edit | No, frozen only in a baseline |
| `trace/<source>.results.jsonl` | Observations: test outcomes | Every test run | No, frozen only in a baseline |

`<source>` is the source name from `tracewerk.toml`. The first line of every
file is a header. All further lines are records, sorted by a fixed key.

Example for a Word source, `trace/customer-spec.items.jsonl`:

```jsonl
{"type":"header","format":"tracewerk-intermediate","version":"2.0","kind":"items","producer":{"name":"tracewerk-docx","version":"0.3.1","normalizer":"2"},"source":{"name":"customer-spec","adapter":"docx","document_id":"CUST-SPEC-PICKUP"}}
{"type":"item","id":"0EE29784957072DA","kind":"requirement","title":"Support prepaid pickup","text":"Let customers collect orders they have paid for before arrival.","attrs":{"kind":"HLR"},"text_hash":"sha256:3c1f...","link_hash":"sha256:9ab0..."}
{"type":"item","id":"0EE296CE258AFAD6","kind":"requirement","title":"Print a pickup label","text":"Give counter staff a label that shows the bakery name and the order number.","attrs":{},"text_hash":"sha256:72e4...","link_hash":"sha256:1d09..."}
{"type":"edge","role":"REF","from":"0EE296CE258AFAD6","to":"0EE29784957072DA"}
```

And from a code source, `trace/source-files.items.jsonl`:

```jsonl
{"type":"header","format":"tracewerk-intermediate","version":"2.0","kind":"items","producer":{"name":"tracewerk-text","version":"1.6.0","normalizer":"2"},"source":{"name":"source-files","adapter":"text"}}
{"type":"edge","role":"ARCH","from":"architecture/pickup.md","to":"0EE29B129ADF18AC"}
{"type":"edge","role":"IMPL","from":"src/orders.py","to":"0EE29B129ADF18AC"}
{"type":"edge","role":"VER","from":"tests/test_orders.py","to":"0EE29B129ADF18AC"}
```

## Header

| Field | Required | Meaning |
|---|---|---|
| `type` | yes | Always `"header"` |
| `format` | yes | Always `"tracewerk-intermediate"` |
| `version` | yes | Format version `MAJOR.MINOR`, see [Versioning](#versioning-and-compatibility) |
| `kind` | yes | `items`, `loc` or `results` |
| `producer.name`, `producer.version` | yes | The converter that wrote the file |
| `producer.normalizer` | yes | Version of the normalization rules, see [Fingerprints](#fingerprints-and-normalization) |
| `source.name` | yes | Source name from `tracewerk.toml` |
| `source.adapter` | yes | `markdown`, `yaml`, `text`, `junit`, `docx`, `reqif`, `jira`, ... |
| `source.document_id` | no | Stable logical ID of a document that has no system of its own, such as a Word file sent by e-mail. Two files with the same `document_id` and different content are a conflict. |

The header never contains timestamps, host names or absolute paths. Import
time and provenance belong to the [baseline pin](baseline.md#sources-and-pins).

## Records

### `item`: a requirement

| Field | Required | Meaning |
|---|---|---|
| `id` | yes | 16-character uppercase hex Tracewerk ID from `TW:DEF:<id>` |
| `kind` | yes | `requirement`. Open set: readers accept unknown kinds with a warning. |
| `title` | yes | Normalized title |
| `text` | no | Normalized description. `TW:` tokens are removed from it, because they are edges. |
| `status` | no | `active`, `deprecated`, `waived`. Default `active`. |
| `rationale`, `note` | no | Normalized text |
| `coverage_rule` | no | `all` or `any`. Default from the manifest. |
| `attrs` | no | Free key-value attributes, keys sorted |
| `ext` | no | [Extensions](#extensions) |
| `text_hash` | yes | Fingerprint of the item's content |
| `link_hash` | yes | Fingerprint of the item's outgoing edges |

Sort key: `id`.

### `edge`: a link

| Field | Required | Meaning |
|---|---|---|
| `role` | yes | `REF`, `ARCH`, `IMPL`, `VER`. Open set. |
| `from` | yes | For `REF`: the refining item's ID. For `ARCH`, `IMPL`, `VER`: the workspace-relative path of the file that carries the token. |
| `to` | yes | Target item ID |
| `ext` | no | [Extensions](#extensions) |

Sort key: `(role, to, from)`. Several equal tokens in one file are one edge.
How often and where they occur is location data.

For code, the file path is part of the meaning and the line is not: moving a
function to another file is a small real change, moving it ten lines down is
none.

### `loc`: where a record sits

Lives in `<source>.loc.jsonl`.

| Field | Required | Meaning |
|---|---|---|
| `ref` | yes | `item:<id>` or `edge:<role>:<to>:<from>` |
| `anchor` | yes | The `TW:` token as written in the source. It is the stable anchor. |
| `native` | no | The origin system's own reference: DOORS object and version, Jira key, Confluence page and version, Word section |
| `file`, `line` | no | Workspace-relative path and 1-based line, for file sources |

Line, page and paragraph are display data. A reader that needs them for an old
state finds the `anchor` again in the pinned source.

### `diagnostic`: something the converter could not use

Lives in `<source>.loc.jsonl`, because it is tied to a place in the source.

| Field | Required | Meaning |
|---|---|---|
| `code` | yes | Tracewerk diagnostic code, for example `E_MALFORMED_TOKEN` |
| `raw` | no | The text that caused it |
| `file`, `line` | no | Where it was found |
| `message` | yes | Plain English explanation |

### `result`: a test outcome

Lives in `<source>.results.jsonl`.

| Field | Required | Meaning |
|---|---|---|
| `test` | yes | Test identity, for JUnit `classname` and `name` joined by `::` |
| `outcome` | yes | `passed`, `failed`, `errored`, `skipped` |
| `targets` | yes | Item IDs named by `TW_VER_<id>` in the test, sorted, deduplicated |
| `message` | no | Failure or skip message |

Sort key: `test`. When the same test appears in several reports, the worst
outcome wins: `failed` or `errored`, then `skipped`, then `passed`.

## Fingerprints and normalization

Each item carries two SHA-256 fingerprints:

| Fingerprint | Computed over | Changes when |
|---|---|---|
| `text_hash` | The canonical item record without `text_hash`, `link_hash` and non-semantic extensions | Someone changes what the item says |
| `link_hash` | The canonical, sorted list of the item's outgoing edges | The chain around the item changes |

Before hashing, converters normalize text so that presentation never counts as
meaning:

| Removed or unified | Example |
|---|---|
| Unicode variants | Composed and decomposed umlauts become NFC |
| Whitespace | Line wrapping, repeated spaces, trailing blanks collapse to single spaces |
| Markup and styling | Bold, fonts, colors, Markdown emphasis |
| Typography | Smart quotes become straight quotes, soft hyphens and non-breaking spaces go |
| Generated text | Automatic numbering such as "2.1", fields, tables of contents |
| Editing artifacts | Tracked changes and comments in Word |
| `TW:` tokens | They are edges, not text |

What an import then means:

| What changed in a source | `text_hash` | `link_hash` | Effect |
|---|---|---|---|
| Formatting, wrapping, position | same | same | Nothing. No file is written. |
| The wording of a requirement | new | same | Content changed. Links to it become suspect. |
| A `TW:REF` was added or removed | same | new | The chain changed. |
| Both | new | new | Both effects. |

Item hashes roll up into a tree: the hash of an items file is the SHA-256 over
its canonical bytes, and the workspace hash is the SHA-256 over the sorted list
of `(source name, file hash)`. An unchanged workspace is recognized with one
comparison, and a changed one only needs its changed sources visited.

### When the normalization rules change

Rules live in the converter. If a converter improves, hashes may change
although no document changed. Therefore:

- `producer.normalizer` names the rule version in every file.
- A converter update is applied as its own step and its own commit.
- Every converter ships golden tests: reference documents with their expected
  normalized output.

## Canonical serialization

Equal content must give equal bytes, on every machine:

| Rule | Detail |
|---|---|
| Encoding | UTF-8, Unicode NFC, LF line ends, one record per line, final newline |
| Object members | Serialized as defined by [RFC 8785](https://www.rfc-editor.org/rfc/rfc8785) (JSON Canonicalization Scheme): sorted keys, no insignificant whitespace, one number format |
| Record order | Header first, then by the sort key of each record type |
| Absent values | Optional fields with their default value are omitted, never written as `null` or `""` |
| Forbidden | Timestamps, host names, absolute paths, random values |

A converter writes a file only if its canonical bytes differ from the file
already on disk. An import without real change leaves `git status` clean, no
matter how often it runs.

## Versioning and compatibility

The format version has two parts, `MAJOR.MINOR`.

| Change | Version step | Old readers | Old files |
|---|---|---|---|
| New optional field | MINOR | Ignore it | Stay valid |
| New record type | MINOR | Skip it with a warning | Stay valid |
| New value in an open set (`kind`, `role`, `adapter`) | MINOR | Accept it with a warning | Stay valid |
| New extension | none | Ignore it | Stay valid |
| New required field, removed field, changed meaning or default | MAJOR | Reject the file with a clear error | Stay valid in their own version |

Rules that keep this promise:

- **Must ignore.** A reader skips unknown fields and record types. It never
  fails on them.
- **Meaning is permanent.** A field keeps its meaning forever. A removed field
  name is never used again.
- **Defaults are permanent.** A missing optional field means the same in every
  `2.x`.
- **Every version stays readable.** Tracewerk reads every MAJOR version that a
  stored baseline still references.
- **Published schemas.** Each version ships a JSON Schema under
  `doc/schemas/intermediate-<version>.json`.

## Extensions

Anyone can add data without waiting for a new format version. Extensions live
under `ext`, keyed by a reverse domain name that the author controls:

```json
{"type":"item","id":"0EE29B129ADF18AC","kind":"requirement","title":"Mark paid orders ready","attrs":{},
 "ext":{"com.acme.safety":{"asil":"B","semantic":true},"com.acme.tooling":{"exported_by":"doors-sync 4.2","semantic":false}},
 "text_hash":"sha256:...","link_hash":"sha256:..."}
```

Each extension says whether it is part of the meaning:

| `semantic` | Effect |
|---|---|
| `true` | Included in `text_hash`. A change makes linked items suspect and shows in baseline diffs. |
| `false` | Not hashed. Useful for tool metadata that must never trigger a change. |

Tracewerk keeps extensions it does not understand and writes them back
unchanged.

## Writing a converter

A converter is any program that turns a source into these files. It can be
written in any language.

1. Read the source and find every `TW:` token.
2. Emit one `item` per `TW:DEF:` and one `edge` per link, with normalized text.
3. Compute `text_hash` and `link_hash` as defined above.
4. Put file, line and native references into the `loc` file, never into items.
5. Put test outcomes into the `results` file.
6. Serialize canonically and write a file only when its bytes change.
7. Fill the header, including `producer.normalizer`.
8. Validate every file against the published JSON Schema.
9. Ship golden tests that pin the normalized output of reference sources.

```console
$ tracewerk intermediate validate trace/customer-spec.items.jsonl
format 2.0, producer tracewerk-docx 0.3.1, normalizer 2
42 items, 57 edges
hashes ok, order ok, canonical ok
```

## A complete minimal example

A small Git repository with two requirements, two source files and two tests:

```text
shop/
├── tracewerk.toml
├── spec/
│   └── requirements.md
├── src/
│   ├── pickup.py
│   └── orders.py
├── tests/
│   ├── test_pickup.py
│   └── test_orders.py
└── reports/
    └── junit.xml          written by the test run in CI
```

### The sources

`tracewerk.toml` names the three sources:

```toml
[[sources]]
name = "requirements"
kind = "markdown"
root = "spec"
include = ["requirements.md"]

[[sources]]
name = "code"
kind = "text"
root = "."
include = ["src/*.py", "tests/*.py"]

[[sources]]
name = "test-results"
kind = "junit"
root = "reports"
include = ["junit.xml"]
```

`spec/requirements.md` holds both requirements. The second one refines the
first:

```markdown
# Pickup

## TW:DEF:0EE29784957072DA Support prepaid pickup
Customers collect orders   they have **paid** for before arrival.

## TW:DEF:0EE29B129ADF18AC Mark paid orders ready
TW:REF:0EE29784957072DA
An order is ready for pickup once payment clears.
```

`src/pickup.py` and `src/orders.py` implement them:

```python
# TW:IMPL:0EE29784957072DA
def pickup_code(order_number: int) -> str:
    return f"P-{order_number:05d}"
```

```python
# TW:IMPL:0EE29B129ADF18AC
def ready_for_pickup(paid: bool, collected: bool) -> bool:
    return paid and not collected
```

`tests/test_pickup.py` and `tests/test_orders.py` verify them. The ID sits in
the test name, so it also reaches the test report:

```python
def test_pickup_code_is_padded_TW_VER_0EE29784957072DA():
    assert pickup_code(42) == "P-00042"
```

```python
def test_paid_order_is_ready_TW_VER_0EE29B129ADF18AC():
    assert ready_for_pickup(paid=True, collected=False)
```

### The intermediate files

`trace/requirements.items.jsonl`. The double space and the bold markup are
gone after normalization, and the `TW:REF` token became an edge:

```jsonl
{"type":"header","format":"tracewerk-intermediate","version":"2.0","kind":"items","producer":{"name":"tracewerk-markdown","version":"1.6.0","normalizer":"2"},"source":{"name":"requirements","adapter":"markdown"}}
{"type":"item","id":"0EE29784957072DA","kind":"requirement","title":"Support prepaid pickup","text":"Customers collect orders they have paid for before arrival.","text_hash":"sha256:3c1f...","link_hash":"sha256:e3b0..."}
{"type":"item","id":"0EE29B129ADF18AC","kind":"requirement","title":"Mark paid orders ready","text":"An order is ready for pickup once payment clears.","text_hash":"sha256:8d4e...","link_hash":"sha256:5a17..."}
{"type":"edge","role":"REF","from":"0EE29B129ADF18AC","to":"0EE29784957072DA"}
```

`trace/code.items.jsonl`. Code and tests produce only edges, with the file as
origin:

```jsonl
{"type":"header","format":"tracewerk-intermediate","version":"2.0","kind":"items","producer":{"name":"tracewerk-text","version":"1.6.0","normalizer":"2"},"source":{"name":"code","adapter":"text"}}
{"type":"edge","role":"IMPL","from":"src/pickup.py","to":"0EE29784957072DA"}
{"type":"edge","role":"IMPL","from":"src/orders.py","to":"0EE29B129ADF18AC"}
{"type":"edge","role":"VER","from":"tests/test_pickup.py","to":"0EE29784957072DA"}
{"type":"edge","role":"VER","from":"tests/test_orders.py","to":"0EE29B129ADF18AC"}
```

`trace/requirements.loc.jsonl`. Lines live here, never in the items file:

```jsonl
{"type":"header","format":"tracewerk-intermediate","version":"2.0","kind":"loc","producer":{"name":"tracewerk-markdown","version":"1.6.0","normalizer":"2"},"source":{"name":"requirements","adapter":"markdown"}}
{"type":"loc","ref":"item:0EE29784957072DA","anchor":"TW:DEF:0EE29784957072DA","file":"spec/requirements.md","line":3}
{"type":"loc","ref":"item:0EE29B129ADF18AC","anchor":"TW:DEF:0EE29B129ADF18AC","file":"spec/requirements.md","line":6}
{"type":"loc","ref":"edge:REF:0EE29784957072DA:0EE29B129ADF18AC","anchor":"TW:REF:0EE29784957072DA","file":"spec/requirements.md","line":7}
```

`trace/test-results.results.jsonl`. The outcomes of one test run:

```jsonl
{"type":"header","format":"tracewerk-intermediate","version":"2.0","kind":"results","producer":{"name":"tracewerk-junit","version":"1.6.0","normalizer":"2"},"source":{"name":"test-results","adapter":"junit"}}
{"type":"result","test":"tests.test_orders::test_paid_order_is_ready_TW_VER_0EE29B129ADF18AC","outcome":"passed","targets":["0EE29B129ADF18AC"]}
{"type":"result","test":"tests.test_pickup::test_pickup_code_is_padded_TW_VER_0EE29784957072DA","outcome":"passed","targets":["0EE29784957072DA"]}
```

### What changes when

| Edit | `requirements.items.jsonl` | `code.items.jsonl` | `*.loc.jsonl` | `*.results.jsonl` |
|---|---|---|---|---|
| Add a blank line at the top of `spec/requirements.md` | unchanged | unchanged | lines shift | unchanged |
| Rewrap the text of a requirement | unchanged | unchanged | maybe | unchanged |
| Change the wording of "Mark paid orders ready" | new `text_hash` | unchanged | maybe | unchanged |
| Move `ready_for_pickup` ten lines down | unchanged | unchanged | lines shift | unchanged |
| Move `ready_for_pickup` to `src/ready.py` | unchanged | one edge changes | yes | unchanged |
| A test fails in the next CI run | unchanged | unchanged | unchanged | one outcome changes |

Only the two `items` files are committed. Of the six edits above, just two
touch them, and both are real changes to the chain.
