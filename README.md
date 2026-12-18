<div align="center">

<img src="specs/design/logo/tracewerk-logo.svg" width="120" alt="Tracewerk logo">

# Tracewerk

**Trace every requirement to the code and the test that proves it, wherever it lives:
Word, DOORS, Jira, Git or any other tool.**

Git-native and offline, with an open data format, a CLI, a desktop app and an MCP server for
AI agents.

[Quick Start](#quick-start) · [How it works](#how-it-works) ·
[How it compares](#how-tracewerk-compares) · [Documentation](#documentation)

</div>

![A requirement chain from a high-level requirement down to code and tests, with each link stored in a different tool](doc/images/trace-chain.svg)

## What is Tracewerk?

Tracewerk connects the tools your team uses across the engineering lifecycle, from high-level
requirements and customer specifications to implementation and verification evidence in
dedicated test systems. Requirements and test cases stay in the systems where they are
written, reviewed, and maintained. Their full text, illustrations, and attachments live
exclusively in those systems. Tracewerk records links and verification outcomes, giving
teams a shared view of how their artifacts relate and where links or evidence are missing.

## Highlights

- **Connect every tool to the chain.** One importer per system brings requirements,
  architecture, code and test results from Word, DOORS, Jira, Confluence, Git or CI into one
  trace chain. → [Importers](doc/importers.md)
- **An open format, not a black box.** Everything Tracewerk knows lives in plain, versioned
  JSON Lines with a published schema. No lock-in: any tool can read it, and you can audit it
  with a text editor. → [Intermediate format](doc/intermediate-format.md)
- **Baselines that hold up in an audit.** Freeze the complete chain of a release, pin every
  source, and prove years later with one command that nothing changed.
  → [Baselines](doc/baseline.md)
- **Git-native and offline.** No server, no database, no license daemon. Tracewerk runs on
  your machine and in any CI, and only importers talk to other systems.
- **CLI, desktop app and AI agents on one core.** The same core powers the CLI for CI gates,
  a fast desktop app for reviews, and an MCP server so AI agents can ask the chain.
- **Open source and free.** Tracewerk is open source under the MIT license. There is no paid
  edition and no license fee. You can use it in commercial projects.

## Quick Start

Install a release binary from the
[releases page](https://github.com/hgn/tracewerk/releases), or build it with Cargo:

```console
$ cargo install tracewerk
```

Set up the trace repository, give a requirement an ID and check the chain:

```console
$ tracewerk init --product shop
$ tracewerk id --role DEF --title "Support prepaid pickup"
TW:DEF:0EE29784957072DA # Support prepaid pickup
created    id-data/0E/0EE29784957072DA.md
$ tracewerk import
$ tracewerk check
```

Put the `TW:DEF:` token in front of the requirement, `TW:IMPL:` in the code that implements
it, and `TW_VER_` in the name of the test that verifies it. Walk through a complete product in
the [minimal example](doc/example/minimal.md).

## How it works

![Systems such as Word, DOORS, Jira, Confluence, Git and CI feed one importer each. Importers write the intermediate format into the trace repository. tracewerk-core computes the chain for CLI, GUI and MCP server. Baselines freeze the chain of a release.](doc/images/architecture.svg)

Each system has one importer. Its connector fetches the data, for example a ReqIF export from
DOORS or a Word file from SharePoint. Its source adapter converts the data into the
intermediate format. This is the only step that talks to other systems.

The intermediate format lives in a trace repository, a plain Git repository with one
directory per system and name, such as `git/shop/` or `doors/pickup-spec/`. The Tracewerk core reads only this format and computes the chain:
coverage, gaps, suspect links and impact. The CLI, the desktop app and the MCP server all
show the same result.

A baseline freezes the chain of a release. It pins the exact version of every source and
keeps a copy of every source that has no history of its own.

## Desktop app

Tracewerk runs completely from the command line, in CI and in scripts. Not everyone dreams in
JSON, though. So there is also a desktop app, and we think it looks rather good. It shows the
same chain the CLI computes. Click an image to enlarge it.

| | |
|---|---|
| [<img src="doc/images/gui-specify.png" alt="Specify mode: requirement tree, refinement graph and inspector" width="420">](doc/images/gui-specify.png) | **Specify.** The requirement tree on the left, the refinement graph in the middle: from the top requirement down to the one in focus, with the code and tests that back it. The inspector on the right shows coverage and sources of the selected requirement. |
| [<img src="doc/images/gui-trace.png" alt="Trace mode: lanes from parent requirements to implementation and tests" width="420">](doc/images/gui-trace.png) | **Trace.** One requirement as a path through lanes: parent requirements, the requirement itself, architecture, implementation and verification. Each card opens its source in the editor. |
| [<img src="doc/images/gui-repair.png" alt="Repair mode: queue of failed tests and missing evidence with a fix hint" width="420">](doc/images/gui-repair.png) | **Repair.** Everything that needs work in one queue: failed tests, missing evidence, broken references. Each item explains what it means for the requirement, how to fix it, and opens the right file. |
| [<img src="doc/images/gui-release.png" alt="Release mode: coverage matrix of requirements against ARCH, IMPL, VER and JUnit" width="420">](doc/images/gui-release.png) | **Release.** The coverage matrix before a release: every requirement against architecture, implementation, verification links and test runs, with readiness per row and an audit export as CSV. |

> Desktop/GUI application, as well as CLI application, is currently available for Linux. Microsoft Windows/MacOS version are on his way (Rust/GPUI base was intentionally selected to support all major platform).

## How Tracewerk compares

Tracewerk does not replace your requirement tools. It connects them. This is how it differs
from the usual alternatives.

| | Tracewerk | Reqtify | ALM suites (DOORS, Polarion, Jama, codebeamer) | Docs-as-code (OpenFastTrace, sphinx-needs, StrictDoc) |
|---|---|---|---|---|
| Where requirements live | Where they are today | Where they are today | In the suite's database | In text files in Git |
| How links are made | A `TW:` token in any text | Parsing rules per document type | Links inside the suite | Tags or directives in the files |
| Other systems | One importer per system | Many connectors, mature | Integrations to other tools | Few or none |
| Data format | Open JSON Lines, published schema | Tool project and snapshot files | Database, export through ReqIF or API | Open text, tool-specific |
| Release baselines | Pins every source, verifiable offline | Snapshot of the analysis result | Strong inside the suite | Git tags |
| Runs | Offline, from Git, in any CI | Desktop, batch mode | Server | Offline, from Git |
| License | MIT, free | Commercial | Commercial | Open source |

*Reqtify, DOORS, Polarion, Jama Connect and codebeamer are trademarks of their owners.*

## Documentation

- [Baselines](doc/baseline.md): freeze the complete trace chain of a release, prove it later
  and compare it with any other state, even when sources live in Word, DOORS or Jira.
- [Importers](doc/importers.md): how data from DOORS, Jira, Word and other systems reaches
  the intermediate format, one importer per system.
- [Intermediate format](doc/intermediate-format.md): the data contract between importers,
  the Tracewerk core and baselines, and how it stays stable while it grows.
- [Database synchronization](doc/database-synchronization.md): how Tracewerk commits, pulls
  and pushes the trace repository itself and merges the work of colleagues without
  conflicts.
- [Minimal example](doc/example/minimal.md): one product from `gh repo create` to its first
  baseline, with every file of its trace repository.

## Development

Tracewerk is built by [Leitwerk](https://github.com/hgn/leitwerk), an agent factory: AI agents
do the engineering work, from tests to code to review, while people set the goals and make the
decisions. Leitwerk runs the agents in separate roles and keeps them to the rules of the
project.

Layout of this repository:

- `specs/`: Product contract (high-level requirements, derived requirements, glossary, ADRs,
  spec, GUI design) and the lock of the frozen baseline.
- `implementation/`: Application source code and unit tests.
- `tests/component/`: Independent black-box component tests.
- `tests/scenarios/<name>/`: Fictive company workspaces (for example `small-startup-minimal`)
  run end to end against the `tracewerk` binary. They are regression tests and showcase
  examples at once.
- `.leitwerk/`: Project configuration (`implementation.toml`, `roles.toml`, `budgets.toml`,
  `ratchet.json`, registries).
- `.agents/`: Rules, role cards, and core plus project-specific skills.
- `doc/`: User documentation and its figures.
- `tools/`: Helper scripts for CI.
- Branch `holdout/main`: Isolated end-to-end acceptance tests.

## License

Tracewerk is open source under the [MIT license](LICENSE).
