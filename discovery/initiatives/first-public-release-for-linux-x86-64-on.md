---
proposal: 354
created: 2026-12-21
---

# Initiative: First public release for Linux x86_64 only. Each GitHub release provides a pr...

## Source

Proposal: #354

Tracewerk gets its first public release, version `0.1.0`, for Linux x86_64 only. Slice 1 is a
GitHub release with one `tar.gz` release archive and a SHA256 file. The archive holds `tracewerk`,
`tracewerk-gui`, `LICENSE`, `README.md`, the OFL texts of the embedded Inter and JetBrains Mono
fonts and a third-party licence notice. Later slices publish `tracewerk-core`, `tracewerk`
(renamed from `tracewerk-cli`) and `tracewerk-gui` on crates.io. A human starts every publication.

The owner decided Q3, Q4, Q7 and Q8 on 2026-12-21. The operator accepted the recommended answers
to Q1, Q2, Q5, Q6 and Q9. The owner can still change those five in the review.

## Frame

### Problem and users

There is no published version. To use Tracewerk, a person must check out the project and build it
with a Rust toolchain. They have no fixed version to name in a report and no licence texts for the
executables. This affects every user group in the vision, first the CI operators, who need a fixed
version, and the reviewers and release leads, who must check integrity and licences.

### Outcome

A user on a supported host downloads the release archive and the SHA256 file, verifies the
archive, unpacks it and runs both executables. They need no project checkout and no Rust
toolchain. We know it worked when a person does this on a clean installation of every supported
host, using only the README, and every README command works.

Supported hosts for both executables are the current and previous Ubuntu LTS and current Debian
stable. On 2026-12-21 these are Ubuntu 26.04, Ubuntu 24.04 and Debian 13.

### Must, should, won't

Must:
- One release archive with exactly the content listed under Source, and one SHA256 file.
- Both executables run on all supported hosts.
- The licence notice covers all third-party code and assets in both executables.
- The README describes only what the release can do and marks planned features as planned. Every
  README command works in the released version.
- One version for all three packages, starting at `0.1.0`.
- A human starts every publication. An agent never publishes by itself.
- `tracewerk-core` and `tracewerk` on crates.io, in a later slice.

Should:
- `tracewerk-gui` on crates.io. It cannot block the CLI and the core.

Won't, in this initiative:
- Desktop entry, icons or install script in the archive.
- Distribution packages, auto-update or signed archives.
- A stable `tracewerk-core` API during `0.x`.
- Windows (#353) or macOS.

### Non-goals

- This does not become an installer or an update service. The user unpacks the archive and
  replaces it by hand.
- The SHA256 file shows that the download is complete and unchanged. It does not prove who built
  the archive.

### Fit with the vision

It changes the vision. No goal from VIS-G1 to VIS-G5 covers getting the product. The owner
approved the new goal VIS-G6 (Q3): users can install a published version and verify its integrity
and licences without a project checkout. The offline constraint stays: a user downloads the
archive outside Tracewerk, and the executables still open no network connection.

## Placement

**Chosen:** a project-owned release workflow next to the Leitwerk release workflow. Leitwerk
creates the release and attaches evidence assets, but builds no Tracewerk executables (#261). The
project workflow builds both executables, assembles the archive and attaches it with its SHA256
file. The order of the two workflows, and how a human starts the project one, is unknown. The
slice 1 workflow ticket settles it.

- **Components:** `tracewerk-cli` becomes the package `tracewerk`. Its executable already has that
  name. The directory `implementation/crates/tracewerk-cli/` can stay, so configured paths do not
  change. `tracewerk-core` and `tracewerk-gui` get publication metadata only.
- **Decisions:** a new ADR covers the distribution channels and package names. It supersedes only
  the name `tracewerk-cli` in `ADR-0006` decision 1. No accepted ADR is edited.
- **Events:** none. The event model describes work inside a workspace, not getting the product.
- **Terms:** two new glossary terms, to add with the contract change:
  - *release archive*: the file with the executables and licence texts of one published version.
  - *third-party licence notice*: the list of all third-party parts in the executables with their
    licence texts.

**Alternative A: crates.io first.** It needs no archive. But each user then needs a Rust toolchain
and the desktop build libraries, a published version is permanent, and the rename blocks the first
release. Rejected by the owner (Q4).

**Alternative B: build the archive inside the Leitwerk release workflow.** One workflow and no
ordering question. But Leitwerk manages that workflow for every project, so the change belongs in
the Leitwerk repository and Tracewerk waits for it.

Confidence: high for the channel order, medium for the workflow split.

## Impact

| Dimension | Change | Build new | Evidence |
|---|---|---|---|
| Domain | None: no event or trace rule changes | 2 glossary terms | `discovery/events.yaml` |
| Code | Slice 2: package rename, metadata in 3 manifests | None in slice 1, unless a README command fails | `ADR-0006`, proposal |
| Interfaces | None: executable names stay | GitHub release, 3 crates.io packages | #252, Q4 |
| Data | None: no file format changes | Release archive, SHA256 file, licence notice | Proposal |
| Rules | Spec sections in the change package, `ADR-0006` partly superseded | 1 HLR, 6 REQs, 1 ADR, `VIS-G6` | Change package |
| Tests | Run `REQ-0033` and `REQ-0038` on the released executables | Archive content, SHA256, notice, README and host checks | `specs/requirements.yaml` |
| Ops | README revised for the release | Project release workflow, human publication steps | #261 |

## Slices

### Slice 1: Install Tracewerk from a GitHub release

- **Outcome:** a user on a supported host installs `0.1.0` from the release archive, verifies it
  with the SHA256 file, reads the licences and runs both executables.
- **Touches:** project release workflow, README, licence notice, release checks, contract change.
  No crates.io step and no package rename.
- **Depends on:** the accepted proposal and a baseline with the contract change.
- **Size:** M. **Confidence:** medium.
- **Tasks that resolve unknowns:**
  1. *Host libraries:* measure the glibc version and the shared libraries that both executables
     need. Start both on every supported host. Record the minimum glibc and the system packages
     in the README, and choose the build image from the result.
  2. *Licence notice:* try `cargo-about`, then compare its result with `Cargo.lock`. Add the
     embedded assets by hand if the tool sees only packages. Check the fonts and Lucide icons.
  3. *README:* run each command on every supported host with the unpacked archive. Mention
     crates.io only as planned.

### Slice 2: Install the CLI and use the core from crates.io

- **Outcome:** a Rust user installs the CLI with `cargo install tracewerk` or uses
  `tracewerk-core` as a dependency.
- **Touches:** package rename, manifests, package licence files, README, publication steps.
- **Depends on:** slice 1 and a crates.io account of the owner. `tracewerk-core` goes first,
  because `tracewerk` depends on it.
- **Size:** S to M. **Confidence:** medium. The names looked free on 2026-12-21 but are not
  reserved.
- **Version:** unknown. A version must mean the same source in both channels, and the rename comes
  after `0.1.0`. The slice 2 publication ticket settles it. Proposed: publish the next common
  version to both channels, not a different `0.1.0`.

### Slice 3: Install the desktop app from crates.io (should)

- **Outcome:** a Rust user installs the desktop app with `cargo install tracewerk-gui`.
- **Touches:** `tracewerk-gui` manifest, fonts and OFL texts in the package, README.
- **Depends on:** slice 2. It blocks nothing and can be dropped.
- **Size:** S to M. **Confidence:** low. Unknown: whether the package with its fonts stays below
  the 10 MB limit of crates.io, and which build libraries a user needs. A
  `cargo publish --dry-run` and a clean-host build at the start of the slice settle both.

## Cost

- Scope: slices 1 to 3, with the contract change. Windows (#353) is not included.
- Range: 8 to 15 tickets. Slice 1: 4 to 7. Slice 2: 3 to 5. Slice 3: 1 to 3. This is a count of
  work, not a duration.
- Risk: medium. The largest risk is the desktop app on a clean host, because its system libraries
  are unknown. A crates.io version is permanent: it can be yanked, but not replaced.
- Confidence: medium for slices 1 and 2, low for slice 3.
- Basis: 0 new events, 1 HLR, 6 REQs, 1 ADR, 2 glossary terms, 2 new public channels (GitHub
  release and crates.io), 1 new workflow. The ticket counts are a judgement from these numbers,
  not a measurement.
- Would raise confidence: the results of slice 1 tasks 1 and 2, and a dry run of all three
  packages.

## Evidence

No `discovery/research/` file exists for this topic. The external facts were checked on
2026-12-21:

- crates.io returned 404 for all three package names (operator check).
- A crates.io version is permanent and a package can have at most 10 MB:
  <https://doc.rust-lang.org/cargo/reference/publishing.html>
- Debian 13 is current stable: <https://www.debian.org/releases/>
- Ubuntu 26.04 and 24.04 are the two newest LTS releases:
  <https://ubuntu.com/about/release-cycle>

Project facts from the operator: `implementation/Cargo.lock` has no git dependency, `LICENSE`
(MIT) is in the repository root, and #261 describes the Leitwerk release workflow.

Project file: `.leitwerk/containers/Containerfile.toolchain` installs the Fontconfig and XKB
development libraries for the desktop app. This suggests that a clean host needs both at run time.
Slice 1 task 1 confirms the full list.

## Recommendation

go with slice 1

- Slice 1 alone gives users an installable, verifiable version and delivers VIS-G6.
- It avoids the permanent step. Nothing is published on crates.io until the archive has worked.
- Its two unknowns, host libraries and licence notice, are small tasks inside the slice. They need
  no separate spike, but they must finish before a human publishes the release.
- Decide on slices 2 and 3 after the first release. Slice 3 can be dropped without loss to the CLI
  or the core.

## Change package

```yaml
# leitwerk:change-package
proposal: 354
levels: [vision, hlr, req, spec, adr, glossary]
touches:
  vision: {add: [VIS-G6], change: []}
  hlr: {add: [Install a published Linux release], change: []}
  req: {add: [Release archive content, SHA256 file for the release archive, Third-party licence notice completeness, crates.io packages with matching versions, Supported Linux hosts, README commands work in the released version], change: []}
  spec: {add: [Public release and distribution section], change: [Architecture References, Test Seams and Verification Plan, Non-Goals]}
  adr: {add: [Public distribution channels and crates.io package names], change: [ADR-0006]}
  glossary: {add: [release archive, third-party licence notice], change: []}
route: shape
overlaps: [PROP-271, PROP-276]
hlr_drafts:
- title: Install a published Linux release
  statement: Let a user on a supported Linux x86_64 host install a published Tracewerk
    version and verify its integrity and licences without a checkout of the project
    repository. Provide each GitHub release with a prebuilt tar.gz archive that contains
    the CLI, the desktop app, LICENSE, README.md, the OFL texts of the embedded fonts
    and a third-party licence notice, and with a SHA256 file to verify the archive.
    Publish the CLI and the core library on crates.io as tracewerk and tracewerk-core
    in a later slice. The desktop app should follow as tracewerk-gui and does not
    block them.
non_goals:
- No Windows or macOS builds, archives or release verification in the first public
  release.
- No desktop entry, icons or install script in the release archive.
- No distribution packages, auto-update or signed archives.
- No stable tracewerk-core API during 0.x.
```
