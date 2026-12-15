# Importers

An importer brings the data of one system into Tracewerk. It reads
requirements, links and test results from Word, DOORS, Jira, Git or any other
system and writes them in the [intermediate format](intermediate-format.md).
There is one importer per system.

> Status: design. This page describes the target mechanism.

## Two parts: connector and source adapter

| Part | Job | Network | Written by |
|---|---|---|---|
| **Connector** | Fetches a raw export from the system, for example ReqIF from DOORS or JSON from Jira | Yes | Anyone, in any language. Runs in CI, before Tracewerk. |
| **Source adapter** | Converts the raw export or the files into the intermediate format | No | Part of Tracewerk, versioned, with golden tests |

A connector is the transport: it decides how the data gets here. The source
adapter decides how the data is read. Both combine freely:

| Connector | Source adapter | Example |
|---|---|---|
| SharePoint | `docx` | Customer specification stored in SharePoint |
| S3 | `docx` | The same document in a bucket |
| S3 | `reqif` | ReqIF export another team drops into a bucket |
| Jira REST | `jira` | For API systems, transport and system are the same |

Systems that are plain files need no connector. A Git repository is checked
out, a Word file is dropped into place, a JUnit report comes from CI.

Why two parts: the raw export is the evidence. A [baseline](baseline.md)
freezes it, and `tracewerk baseline verify` converts it again years later to
prove the result. That only works if the conversion is done by Tracewerk,
offline and deterministic. Tracewerk itself never opens a network connection.

## Every importer owns one directory

```text
exports/<source>/          written by the connector, nothing else writes here
├── export.json            where the export came from
└── ...                    the raw export: module.reqif, issues.json, spec.docx

trace/<source>/            written by the source adapter
└── items.jsonl
```

The rules:

- A connector writes only into its own `exports/<source>/`. A Jira export can
  never touch the DOORS export.
- A new export replaces the whole directory at once. The connector writes into
  a temporary directory and renames it at the end. An aborted export leaves the
  old one untouched, and no stale file survives.
- `exports/` is not committed. A raw export changes on every fetch, even when
  its content does not. Only what follows from it, `trace/<source>/`, is
  committed. A baseline freezes the raw export into `frozen/<source>/`.

`<source>` is the source name in `tracewerk.toml`, so every directory is
unique.

## `export.json`: what the connector reports

```json
{
  "connector": "doors-reqif-export 4.2",
  "system": "doors-next",
  "fetched_at": "2026-12-15T21:04:11Z",
  "account": "ci-bot",
  "pin": { "configuration": "https://doors.example/rm/cm/baseline/_8fQ..." },
  "files": ["module.reqif"]
}
```

| Field | Meaning |
|---|---|
| `connector` | Name and version of the connector |
| `system` | The system it talked to |
| `fetched_at`, `account` | When and as whom |
| `query` | For systems without baselines, such as Jira: what was fetched |
| `pin` | The system's own stable reference, if it has one: DOORS baseline, Confluence page version. `null` for Jira. |
| `files` | The files of the export |

The baseline takes its pin and its provenance from this file.

## Configuration

```toml
[[sources]]
name = "pickup-spec"
adapter = "reqif"
system = "doors-next"
```

The connector itself is started by CI, not by Tracewerk:

```console
$ doors-reqif-export --baseline "Release 2.4" --out exports/pickup-spec
$ tracewerk import
pickup-spec   12 items changed
```

## Importers per system

| System | Connector | Source adapter | Pin |
|---|---|---|---|
| Git repository | Checkout | `markdown`, `yaml`, `text` | Commit |
| CI test run | Download the JUnit artifact | `junit` | Tested commit and run |
| Word | SharePoint, S3, file share, or none when the file is dropped into place | `docx` | The file's hash |
| IBM DOORS Next | ReqIF or OSLC export | `reqif` | Baseline URI |
| Polarion, Jama, codebeamer | ReqIF export | `reqif` | Baseline or revision ID |
| Jira | REST export | `jira` | Query and fetch time |
| Confluence | REST export of the page | `confluence` | Page ID and version |

ReqIF is the common exchange format of requirement tools, so one source
adapter covers many systems.

## Writing a connector

A connector is a small program. It must:

1. Fetch from the system and write the raw export, unchanged.
2. Write `export.json`.
3. Replace `exports/<source>/` as a whole, never in parts.
4. Never write anywhere else.

Source adapters are part of Tracewerk. Their rules are in
[the intermediate format](intermediate-format.md#writing-a-source-adapter).
