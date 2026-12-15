<img src="specs/design/logo/tracewerk-logo.svg" width="96" alt="Tracewerk logo">

# Tracewerk

Software project managed by [Leitwerk](https://github.com/hgn/leitwerk) (`0.7.0`).

![A requirement chain from a high-level requirement down to code and tests, with each link stored in a different tool](doc/images/trace-chain.svg)

## Documentation
- [Baselines](doc/baseline.md): freeze the complete trace chain of a release, prove it
  later and compare it with any other state, even when sources live in Word, DOORS or Jira.
- [Intermediate format](doc/intermediate-format.md): the data contract between converters,
  the Tracewerk core and baselines, and how it stays stable while it grows.
- [Minimal example](doc/example/minimal.md): one product from `gh repo create` to its
  first baseline, with every file of its trace repository.

## Quick Start
```bash
leitwerk doctor
leitwerk selftest
leitwerk status
```

## Layout
- `specs/`: Product contract (high-level requirements, derived requirements, glossary, ADRs, spec).
- `implementation/`: Application source code and unit tests.
- `tests/component/`: Independent black-box component tests.
- `tests/scenarios/<name>/`: Fictive company workspaces (for example `small-startup-minimal`) run end to end against the `tracewerk` binary. They are regression tests and showcase examples at once.
- `.leitwerk/`: Project configuration (`implementation.toml`, `roles.toml`, `budgets.toml`, `ratchet.json`, registries).
- `.agents/`: Rules, role cards, and core plus project-specific skills.
- Branch `holdout/main`: Isolated end-to-end acceptance tests.
