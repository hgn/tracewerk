<div align="center">

<img src="specs/design/logo/tracewerk-logo.svg" width="120" alt="Tracewerk logo">

# Tracewerk

**Trace every requirement to the code and the test that proves it, wherever it lives:
Word, DOORS, Jira, Git or any other tool.**

Git-native and offline, with an open data format, a CLI and a desktop app.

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

- **One chain across your files.** Tracewerk reads requirements from Markdown and YAML, trace
  tokens from any text file and test results from JUnit reports. Other tools can join through
  the intermediate file.
- **An open format, not a black box.** Everything Tracewerk knows fits into one plain,
  versioned JSON file. No lock-in: any tool can read or write it, and you can audit it with a
  text editor.
- **Git-native and offline.** No server, no database, no license daemon. Tracewerk runs on
  your machine and in any CI and opens no network connection.
- **CLI and desktop app on one core.** The same core powers the CLI for CI gates and a fast
  desktop app for reviews, so both always show the same result.
- **Open source and free.** Tracewerk is open source under the MIT license. There is no paid
  edition and no license fee. You can use it in commercial projects.

### Planned

These parts are designed but not in the current release:

- **Importers** for Word, DOORS, Jira, Confluence and other systems.
  → [Importers](doc/importers.md)
- **A trace repository in JSON Lines** that collects the data of all systems.
  → [Intermediate format](doc/intermediate-format.md)
- **Baselines** that freeze the complete chain of a release and prove years later that nothing
  changed. → [Baselines](doc/baseline.md)
- **An MCP server** so that AI agents can ask the chain.
- **Packages on crates.io**, and executables for Windows and macOS.

## Quick Start

### Install

Tracewerk runs on Linux x86_64. Ubuntu 24.04, Ubuntu 26.04 and Debian 13 are supported.
Download the archive and its `.sha256` file from the
[releases page](https://github.com/hgn/tracewerk/releases) into one directory, then verify and
unpack it:

```console
$ sha256sum -c tracewerk-v0.1.0-x86_64-unknown-linux-gnu.tar.gz.sha256
$ tar xf tracewerk-v0.1.0-x86_64-unknown-linux-gnu.tar.gz
$ export PATH="$PWD/tracewerk-v0.1.0-x86_64-unknown-linux-gnu:$PATH"
$ tracewerk --version
```

The CLI needs nothing else. The desktop app needs three system packages. A desktop
installation usually has them already. The names are the same on all three systems:

```console
$ sudo apt install libxkbcommon-x11-0 libvulkan1 mesa-vulkan-drivers
```

### Check your first chain

Every requirement gets an ID. This command prints a new one as a token that you can paste in
front of a requirement:

```console
$ tracewerk id --role DEF --title "Support prepaid pickup"
```

Now create a small workspace with one requirement, the code that implements it and the report
of the test that verifies it. The example uses a fixed ID, so you can copy it as it is:

```sh
mkdir -p pickup/requirements pickup/src pickup/reports && cd pickup

cat > tracewerk.toml <<'END'
[[sources]]
name = "requirements"
kind = "markdown"
root = "requirements"
include = ["*.md"]

[[sources]]
name = "code"
kind = "text"
root = "src"
include = ["*.py"]

[[sources]]
name = "tests"
kind = "junit"
root = "reports"
include = ["*.xml"]
END

cat > requirements/pickup.md <<'END'
## TW:DEF:0EE29784957072DA Support prepaid pickup

A customer pays online and picks the order up at the counter.
END

cat > src/pickup.py <<'END'
# TW:IMPL:0EE29784957072DA
def is_ready(order):
    return order["paid"]
END

cat > reports/junit.xml <<'END'
<testsuite name="pickup">
  <testcase classname="tests" name="test_paid_order_TW_VER_0EE29784957072DA"/>
</testsuite>
END
```

Check the chain, ask what a change of the requirement affects, and look at it in the desktop
app:

```console
$ tracewerk check
$ tracewerk impact 0EE29784957072DA
$ tracewerk-gui tracewerk.toml
```

`tracewerk check` reports a coverage of 100 percent and exits with 0. Remove the `TW:IMPL:`
line or let the test fail, and it exits with 1. That makes it a gate for any CI.

## How it works

A manifest, `tracewerk.toml`, names the files that belong to the chain. Three kinds of tokens
connect them: `TW:DEF:` in front of a requirement, `TW:IMPL:` in the code that implements it,
and `TW_VER_` in the name of the test that verifies it. `TW:REF:` links a requirement to the
one it refines, and `TW:ARCH:` marks the architecture that covers it.

Tracewerk extracts all of this into one intermediate file and computes the chain from it:
coverage, gaps, broken references and impact. `tracewerk extract` writes the file, and
`tracewerk check --intermediate` reads one or more of them, so a team can gather data from
other systems with a script of its own.

The planned importers and the trace repository build on the same idea:

![Planned architecture. Systems such as Word, DOORS, Jira, Confluence, Git and CI feed one importer each. Importers write the intermediate format into the trace repository. tracewerk-core computes the chain for CLI, GUI and MCP server. Baselines freeze the chain of a release.](doc/images/architecture.svg)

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

> The desktop app and the CLI are available for Linux today. Windows and macOS are planned: we
> chose Rust and GPUI because they support all major platforms.

## How Tracewerk compares

Tracewerk does not replace your requirement tools. It connects them. This is how it differs
from the usual alternatives.

| | Tracewerk | Reqtify | ALM suites (DOORS, Polarion, Jama, codebeamer) | Docs-as-code (OpenFastTrace, sphinx-needs, StrictDoc) |
|---|---|---|---|---|
| Where requirements live | Where they are today | Where they are today | In the suite's database | In text files in Git |
| How links are made | A `TW:` token in any text | Parsing rules per document type | Links inside the suite | Tags or directives in the files |
| Other systems | Through the open intermediate file, importers planned | Many connectors, mature | Integrations to other tools | Few or none |
| Data format | Open JSON, published schema | Tool project and snapshot files | Database, export through ReqIF or API | Open text, tool-specific |
| Release baselines | Git tags today, verifiable baselines planned | Snapshot of the analysis result | Strong inside the suite | Git tags |
| Runs | Offline, from Git, in any CI | Desktop, batch mode | Server | Offline, from Git |
| License | MIT, free | Commercial | Commercial | Open source |

*Reqtify, DOORS, Polarion, Jama Connect and codebeamer are trademarks of their owners.*

## Documentation

`tracewerk help` and `tracewerk <command> --help` describe the current release. A complete
example workspace is in
[small-startup-minimal](tests/scenarios/small-startup-minimal/README.md).

The following documents describe the planned design. Their commands do not work yet:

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

To build from source you need a current stable Rust toolchain and the development packages of
Fontconfig and xkbcommon. On Debian and Ubuntu, in a checkout of this repository:

```console
$ sudo apt install gcc g++ pkg-config libfontconfig1-dev libxkbcommon-dev libxkbcommon-x11-dev
$ cd implementation
$ cargo build --release
```

The executables are then in `implementation/target/release/`.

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
