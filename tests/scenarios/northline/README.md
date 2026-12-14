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

Exit code 1 is intentional because the sample includes failed tests. Expect
4,760 covered requirements and 240 uncovered. Parent coverage depends on
the children. Of the 4,999 JUnit testcases, 4,849 pass, 100 skip, and 50 fail.
OPS-000412 has no testcase.
