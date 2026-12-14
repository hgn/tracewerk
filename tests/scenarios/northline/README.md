# Northline Distribution

Northline Distribution is the second fictional company in the scenario collection.
Its checked-in workspace contains 5,000 requirements for depot and warehouse operations.

From the repository root, launch the release GUI with the sample manifest:

```sh
./implementation/target/release/tracewerk-gui tests/scenarios/northline/workspace/tracewerk.toml
```

In a running GUI, choose **Open** and select the same manifest.

## Try the tree

1. The tree is already open. Search for `parcel pickup` to find matching titles.
2. Replace the search with `OPS-000031`, select it, and follow its parent
   `OPS-000006` in the graph. The search clears. Choose **Back** to return
   to `OPS-000031` with its search restored.
3. Search for `OPS-004998` and select it. In the Inspector, look under **Tests**
   to see the skipped test. Search for `OPS-005000` and select it. Its failed
   test appears under **Tests** in the Inspector.

## Check from the CLI

Run the check independently from the repository root:

```sh
./implementation/target/release/tracewerk check --manifest tests/scenarios/northline/workspace/tracewerk.toml
```

Expect exit code 1. The check reports 50 `E_TEST_FAILED` violations and one
`E_UNRESOLVED_REF`. The repair location is `requirements.md:19482` in OPS-005000.
Remove the extra REF to undefined ID `D391D017DBD4A86E` there and keep the valid REF above it.

Expect 4,760 covered requirements and 240 uncovered. Parent coverage depends on
the children. Of the 4,999 JUnit testcases, 4,849 pass, 100 skip, and 50 fail.

## Expected rows

Paths start at the workspace root. Lines start at one.

| Row | Tracewerk ID | Definition | Expected case |
| --- | --- | --- | --- |
| OPS-000006 | `CE4A2BBDC241330B` | `requirements.md:16` | Parent of OPS-000031 |
| OPS-000008 | `6142EA7D17BE3111` | `requirements.md:24` | Missing IMPL |
| OPS-000031 | `A013AC6EDEDA4E16` | `requirements.md:113` | REF at `requirements.md:115` |
| OPS-000098 | `E645F129629C2AE3` | `requirements.md:377` | Skipped testcase |
| OPS-000100 | `6E6981A35D3D9E56` | `requirements.md:385` | Failed testcase |
| OPS-000120 | `3F4B1A70C074718E` | `requirements.md:467` | HLR |
| OPS-000412 | `1FC905F8D4D60735` | `requirements.md:1606` | Missing static VER and testcase |
| OPS-000602 | `E53F9644B39E4DF2` | `requirements.md:2345` | REF to HLR at `requirements.md:2348` |
| OPS-003012 | `E2F2CF57B850B440` | `requirements.md:11728` | Sibling of OPS-003013 |
| OPS-003013 | `002072C6FE034A0E` | `requirements.md:11732` | Passing testcase |
| OPS-004998 | `C40586BCFF2C37DC` | `requirements.md:19471` | Skipped at `results.xml:5293` |
| OPS-005000 | `150B8146856FFC5C` | `requirements.md:19479` | Failed at `results.xml:5299` |

OPS-003012 and OPS-003013 refine OPS-000602 at `requirements.md:11730` and
`requirements.md:11737`, respectively. OPS-003013 links to the scheduler design at
`architecture/scheduler.md:3` and its implementation at `src/dispatch.py:1`.
OPS-000100 links to the cutoff decision at `adr/dispatch-cutoff.md:3` and its
implementation at `src/delivery.py:1`.

| Row | Static VER | Editable test function | Generated testcase |
| --- | --- | --- | --- |
| OPS-003013 | `tests/test_dispatch.py:3` | `tests/test_dispatch.py:4` | `results.xml:3194` |
| OPS-000100 | `tests/test_dispatch.py:7` | `tests/test_dispatch.py:8` | `results.xml:106` |
| OPS-000098 | `tests/test_dispatch.py:11` | `tests/test_dispatch.py:13` | `results.xml:100` |
