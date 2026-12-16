# Intermediate format

Requirements, code and tests live in many places: Markdown files, source
code, test reports, Word, DOORS, Jira. An [importer](importers.md) reads each source and
writes what it found into one common form, the intermediate format. Tracewerk
computes the trace chain only from this format, and [baselines](baseline.md)
keep it for years.

The [minimal example](example/minimal.md) shows the format in a real workflow.

## One directory per system

A source is one instance of one technical system: a Git repository, a DOORS
module, a Jira project, a Word document, the test results of a CI pipeline.
Its data lives in a directory with exactly two levels, `<system>/<name>`:

| Source | Directory |
|---|---|
| Git repository `shop` with requirements, code and tests | `git/shop/` |
| Git repository `firmware` of a subproject | `git/firmware/` |
| CI test results of `shop` | `ci/shop/` |
| DOORS module with the pickup specification | `doors/pickup-spec/` |
| Jira project `BAK` | `jira/BAK/` |
| Word document of the customer | `word/customer-spec/` |

- **`<system>`** comes from a fixed list: `git`, `ci`, `doors`, `jama`,
  `polarion`, `codebeamer`, `jira`, `confluence`, `word`. A new
  [importer](importers.md) adds a new entry.
- **`<name>`** is the key of the source in `tracewerk.toml`. Keys are unique per
  system, so two sources can never collide. A duplicate is a configuration
  error.
- **Never deeper.** Groups and subgroups on a Git server change. The key in
  `tracewerk.toml` stays.
- **The kind of system, not the provider.** A repository on GitHub and one on
  GitLab are both `git`. Tracewerk reads a checkout, and repositories move
  between providers. With `github/shop/`, such a move would rename the
  directory and change every hash of future baselines.
- **Test results are their own system.** They come from a CI run with its own
  pin, the tested commit and the run, not from the repository itself.
  `ci/shop/` names the repository it tests in `tracewerk.toml`.
- **One source, several adapters.** A repository often holds Markdown
  requirements and `TW:` tokens in code. Both adapters write into the same
  `git/shop/` directory, because both describe the same commit.

## Three files per source

For each source, its importer writes up to three files in
[JSON Lines](https://jsonlines.org/), one JSON object per line, and the
[`id-data/` entries](#id-data-one-file-per-id) of the IDs it defines.

| File | Holds | Changes | Committed |
|---|---|---|---|
| `trace/<system>/<name>/items.jsonl` | **Meaning**: requirements, their hashes and links | Only when the meaning changes | Yes |
| `id-data/<first two>/<ID>.md` | **Wording**: title and description of each ID the source defines | Only when the wording changes | Yes |
| `.tracewerk/cache/<system>/<name>/loc.jsonl` | **Location**: file and line of each record | With almost every edit | No, copied into each baseline |
| `.tracewerk/cache/<system>/<name>/results.jsonl` | **Observations**: test outcomes | With every test run | No, copied into each baseline |

![One requirement and one test result split into items, loc and results files](images/format-three-files.svg)

Why three files: if line numbers or test outcomes were part of the committed
data, every edit and every test run would look like a change. Kept apart, the
committed items file changes only when someone really changes the chain.

All files live in the product's
[trace repository](baseline.md#one-trace-repository-per-product). Tracewerk
commits them and merges the work of colleagues itself, see
[database synchronization](database-synchronization.md).

## `id-data/`: one file per ID

Title and description of every ID live in one Markdown file per ID, outside the
source directories:

```text
id-data/
└── 0E/
    ├── 0EE29784957072DA.md
    └── 0EE29B129ADF18AC.md
```

```markdown
+++
title = "Mark paid orders ready"
created_by = "J. Doe <j.doe@example.com>"
created_at = 2026-12-01T09:01:00Z
created_via = "tracewerk id"
+++
An order is ready for pickup once payment clears and it is not collected yet.
```

The head between the `+++` lines is TOML. Everything after it is the
description, in Markdown, so lists, tables and emphasis of the source survive.
The complete files are in the [minimal example](example/minimal/id-data/0E/).

Why one global file per ID:

- **One place per ID.** The desktop app, the MCP server or an auditor open
  `id-data/0E/0EE29B129ADF18AC.md` directly, without knowing which source
  defines the requirement. A search for the ID finds the file by its name.
- **Moves change nothing.** If a requirement moves from DOORS to Polarion, or
  from `git/shop` to `git/shop-v2`, its file stays where it is, and its
  `git log` tells the whole story of that requirement.
- **Readable diffs.** A changed sentence is a changed line in Markdown, not a
  changed line of JSON.
- **A file per ID** needs no escaping. A description may hold its own headings
  or code blocks.

The directory level is made of the first two characters of the ID, like the
object store of Git, so no directory grows too large. The file name keeps the
full ID.

### Fields

| Field | Written by | In `text_hash` |
|---|---|---|
| `title` | The source on every import. Before the first import, optional from `tracewerk id --title` | Yes |
| Description, the Markdown after the head | The source on every import. Before the first import, optional from `tracewerk id --description` | Yes, normalized |
| `status`, `rationale`, `coverage_rule`, `attrs` | The source, if it has them | Yes |
| `note` | The source | No |
| `ext.<domain>` | The source or another tool | Only with `semantic = true` |
| `created_by` | Git identity of whoever created the ID: `Name <email>` | No |
| `created_at` | When the ID was created, UTC | No |
| `created_via` | `tracewerk id`, or `import` for an ID first seen in a source | No |

Each field has one owner:

- `created_by`, `created_at` and `created_via` are written once, by whoever
  creates the file, and never change.
- All other fields belong to the source. Every import writes them again from
  the source and replaces the values given to `tracewerk id`.

`tracewerk id` always creates the entry, even without a title. An ID that no
source defines yet is **reserved**: `tracewerk check` lists it as information,
not as an error. If an import finds an ID that was never created with
`tracewerk id`, for example a token typed into DOORS by hand, it creates the
entry with `created_via = "import"`, the importing user and the time of the
import.

Which source defines an ID is not stored in the file. It follows from the items
files: the source whose `items.jsonl` holds an `item` with that ID. An ID that
two sources define is an error that `tracewerk check` reports with both
sources. Tracewerk never deletes an entry. An ID that disappears from its
source becomes reserved again, and its history stays.

## An items file

```jsonl
{"adapters":[{"name":"markdown","normalizer":"2"},{"name":"text","normalizer":"2"}],"format":"tracewerk-intermediate","kind":"items","source":{"name":"shop","system":"git"},"type":"header","version":"2.0"}
{"id":"0EE29784957072DA","kind":"requirement","link_hash":"sha256:4f53...","text_hash":"sha256:5927...","type":"item"}
{"id":"0EE29B129ADF18AC","kind":"requirement","link_hash":"sha256:1769...","text_hash":"sha256:082c...","type":"item"}
{"from":"0EE29B129ADF18AC","role":"REF","to":"0EE29784957072DA","type":"edge"}
{"from":"src/orders.py","role":"IMPL","to":"0EE29B129ADF18AC","type":"edge"}
```

The first line is the header. Then come the records: the two requirements
from Markdown, the `REF` edge between them and the code edges from `TW:`
tokens, all from one commit of `shop`. Title and description of each
requirement are not here, they are in its [`id-data/` entry](#id-data-one-file-per-id). The complete file is
[here](example/minimal/trace/git/shop/items.jsonl).

## Records

Every line has a `type`. There are six types.

![How items, edges, loc records, diagnostics and results relate](images/format-records.svg)

### `header`: who wrote the file

The first line of every file. It names the format version, the source as
`system` and `name`, and every source adapter that wrote to the file. Results
files also name the repository they test and the tested commit.

```jsonl
{"adapters":[{"name":"junit","normalizer":"2","version":"1.6.0"}],"format":"tracewerk-intermediate","kind":"results","run":{"clean":true,"commit":"0557...","id":"https://ci.example.com/bakery/shop/runs/1042"},"source":{"name":"shop","system":"ci","tests":"git/shop"},"type":"header","version":"2.0"}
```

Items files leave out the adapter `version`, so a Tracewerk update does not
rewrite them. A Word file without any system of its own gets a stable
`source.document_id`.

### `item`: a requirement

`id`, `kind` and the two [fingerprints](#fingerprints). Title, description and
all other fields are in the [`id-data/` entry](#id-data-one-file-per-id) of the
ID.

```jsonl
{"id":"0EE29784957072DA","kind":"requirement","link_hash":"sha256:4f53...","text_hash":"sha256:5927...","type":"item"}
```

`TW:` tokens are removed from the description. They are edges, not text.

### `edge`: a link

`role` is `REF`, `ARCH`, `IMPL` or `VER`. For `REF`, `from` is the refining
requirement. Otherwise `from` is the file that carries the token, relative to
its repository.

```jsonl
{"from":"0EE29B129ADF18AC","role":"REF","to":"0EE29784957072DA","type":"edge"}
{"from":"src/orders.py","role":"IMPL","to":"0EE29B129ADF18AC","type":"edge"}
```

The line is never part of an edge. Moving code ten lines down changes
nothing. Moving it to another file changes one edge.

### `loc`: where a record sits

`ref` names the item or edge, `anchor` is the `TW:` token as written. File and
line are only display data: for an old state, Tracewerk finds the anchor
again. Optional: `native` (DOORS object, Jira key) and `policy_file`.

```jsonl
{"anchor":"TW:DEF:0EE29784957072DA","file":"spec/requirements.md","line":3,"ref":"item:0EE29784957072DA","type":"loc"}
```

### `diagnostic`: something the importer could not use

A token with a typo, an ID that is too short, a line Tracewerk cannot parse.
It is tied to a place, so it lives in the loc file.

```jsonl
{"code":"E_MALFORMED_TOKEN","file":"src/orders.py","line":12,"message":"TW:IMPL: needs a 16-digit hex ID","raw":"TW:IMPL:0EE29B12","type":"diagnostic"}
```

### `result`: a test outcome

`test`, `outcome` (`passed`, `failed`, `errored`, `skipped`) and `targets`,
the requirement IDs named in the test.

```jsonl
{"outcome":"passed","targets":["0EE29B129ADF18AC"],"test":"tests.test_orders::test_paid_order_is_ready_TW_VER_0EE29B129ADF18AC","type":"result"}
```

## Fingerprints

Every item has two SHA-256 fingerprints:

| Fingerprint | Computed over | Changes when |
|---|---|---|
| `text_hash` | `id`, `kind`, title, normalized description and the other fields marked "in `text_hash`" in [`id-data/`](#fields) | Someone changes what the requirement says |
| `link_hash` | The sorted list of its outgoing `REF` edges | Its place in the chain changes |

Before hashing, the source adapter **normalizes** text: Unicode NFC, whitespace
collapsed, markup, fonts, smart quotes and automatic numbering removed. So
`Customers collect orders   they have **paid** for` and
`Customers collect orders they have paid for` give the same hash. Rewrapping
or reformatting a document changes nothing. Changing its wording does, and
the links to that requirement become [suspect](baseline.md#suspect-links-and-reviews).

![Three formatted versions normalize to the same hash; a new wording gives a new hash](images/format-normalization.svg)

The `normalizer` field of each adapter in the header names the version of these rules. If a
source adapter changes its rules, that update is committed on its own, never mixed
into a normal import.

## Canonical form

Equal content must always give equal bytes, so hashes and Git diffs show only
real change:

- Keys sorted, no extra whitespace ([RFC 8785](https://www.rfc-editor.org/rfc/rfc8785)),
  UTF-8, LF, one record per line.
- Records sorted: items by `id`, edges by `(role, to, from)`.
- Optional fields with their default are left out.
- No timestamps, host names, absolute paths or tool versions in items files.
- `id-data/` entries: the head keys in the order of the [field table](#fields),
  `+++` on their own lines, the description as canonical CommonMark with
  whitespace collapsed, LF, one final newline.
- A file is only written if its bytes change. An import without real change
  leaves `git status` clean.

Example: a source adapter that writes keys in another order or adds spaces

```json
{ "type": "edge", "to": "0EE29784957072DA", "role": "REF", "from": "0EE29B129ADF18AC" }
```

must write it like this instead:

```jsonl
{"from":"0EE29B129ADF18AC","role":"REF","to":"0EE29784957072DA","type":"edge"}
```

## Growing without breaking

The `version` in the header is `MAJOR.MINOR`.

| Change | Version | Effect on old readers and files |
|---|---|---|
| New optional field, new record type, new `role` or `kind` | MINOR | Old readers skip what they do not know. Old files stay valid. |
| Removed field, new required field, changed meaning | MAJOR | Old readers refuse the file with a clear error. |

![Which reader versions read which file versions](images/format-versions.svg)

A field never changes its meaning, and a removed name is never reused.
Tracewerk reads every MAJOR version that a stored baseline still uses.

Tool-specific data goes under `ext`, keyed by a domain the author controls.
`"semantic": true` puts it into `text_hash`, `false` keeps it out:

```json
"ext": {"com.acme.safety": {"asil": "B", "semantic": true}}
```

## Writing a source adapter

A source adapter can be written in any language. It must:

1. Emit one `item` per `TW:DEF:` token and one `edge` per link.
2. Write title, description and the other fields of every ID it defines into
   the `id-data/` entry of that ID, keeping the `created_*` fields.
3. Compute `text_hash` and `link_hash`.
4. Put file and line into the loc file, test outcomes into the results file.
5. Write the canonical form, and only when the bytes change.
6. Pass `tracewerk intermediate validate` and ship golden tests that pin its
   output for reference documents.

```console
$ tracewerk intermediate validate trace/git/shop/items.jsonl
format 2.0, source git/shop, adapters markdown (normalizer 2), text (normalizer 2)
2 items, 5 edges
hashes ok, order ok, canonical ok
```
