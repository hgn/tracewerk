# Market Bell showcase

This scenario extends the Market Bell story from `small-startup-minimal`. The
startup now has three product goals, a deeper requirement tree, and a test run
that is not clean. It shows every traceability state in one workspace, so it is
a good file to open in the GUI.

The product lead keeps the high-level requirements and several counter
requirements in `workspace/requirements/pickup.yaml`. The developers keep the
counter requirements in `workspace/requirements/counter.md`. The design note is
`workspace/architecture/pickup.md`, the Python modules are in `workspace/src/`,
the pytest tests are in `workspace/tests/`, and the JUnit report is
`workspace/reports/junit.xml`.

## The requirement tree

- **Support prepaid pickup** (high-level, `any` rule)
  - **Manage prepaid orders at the counter** (`any` rule)
    - **Prepare paid orders for pickup** (`any` rule)
      - **Mark paid orders ready**
      - **Show a pickup deadline**
      - **Show order status to the customer** (also refines the second goal)
  - **Print a pickup label**
- **Keep customers informed** (high-level)
  - **Show order status to the customer**
  - **Send a pickup reminder**

## Level-band view (#302)

Use these two branches as the reference example in the Specify refinement graph.

- **Print a receipt for a prepaid order** is a standalone REQ. It links directly
  to the receipt code and its passing test.
- **Handle pickup problems** is an HLR with four requirement levels below it.
  - L1: Resolve missing pickup orders
    - L2: Report orders missing from the pickup shelf
      - L3: Show a missing order notice at the counter
        - L4: Include the order number in the missing order notice

The L4 leaf links to the counter screen design, the notice code, and its passing
test. Its coverage carries up through all four parents.

## States on show

| Requirement | State | Why |
| --- | --- | --- |
| Mark paid orders ready | `verified` | Architecture, implementation, and seven passing tests. |
| Prepare paid orders for pickup | `transitive` and covered | One covered child is enough. |
| Manage prepaid orders at the counter | `transitive` and covered | The same rule, one level up. |
| Support prepaid pickup | `transitive` and covered | The same rule, at the top. |
| Keep customers informed | `transitive`, not covered | Its children are not covered. |
| Print a pickup label | `failed` | One test fails and one is skipped. |
| Show a pickup deadline | `unverified` | Implementation, but no test. |
| Show order status to the customer | `static_only` | A manual check link, no test result. It has two parents. |
| Send a pickup reminder | `unverified`, no links | No implementation and no test. |

The check exits with code 1 for two deliberate violations. The failing label
test gives `E_TEST_FAILED`. A leftover `TW:IMPL` marker in `src/reminders.py`
points to a requirement that no longer exists and gives `E_UNRESOLVED_REF`. Use
them to try Repair mode. The manifest sets a coverage threshold of 40 percent,
and ten of fifteen requirements are covered.

The impact report starts from the central requirement, Prepare paid orders for
pickup, and shows its parents, children, and the files that link to them.

To reproduce the testcase results, run this command from `workspace/` with
pytest installed. One test fails on purpose.

```sh
python3 -m pytest tests --junitxml=reports/reproduced-junit.xml
```

The checked-in JUnit report uses line breaks for readability, omits host data,
and uses a workspace-relative path in the skip detail.
