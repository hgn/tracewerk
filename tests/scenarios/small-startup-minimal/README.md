# Market Bell

Market Bell is a five-person startup that makes a web app for bakeries that
offer prepaid pickup. Two developers build the app. A designer, a product lead,
and a support lead also review changes that affect the counter staff.

The product lead keeps the main pickup requirement in
`workspace/requirements/pickup.yaml`. The developers use
`workspace/requirements/counter.md` to record what the app must do at the
counter. When the team changes a requirement, it reviews the design in
`workspace/architecture/pickup.md` and updates the Python source file in
`workspace/src/` and the tests in `workspace/tests/`.

The team runs pytest before review. The JUnit report in
`workspace/reports/junit.xml` records the results. The scenario check report
shows three covered requirements out of five. It shows two deliberate gaps.

- **Show a pickup deadline.** The app calculates a deadline, but there is no
  linked test. The requirement is `unverified`.
- **Print a pickup label.** The test is linked, but it is skipped while the team
  waits for the label printer. The requirement has verification state `skipped`.

The manifest sets a strict coverage threshold of 60 percent for the pilot.
The passing pickup test covers one leaf requirement. The counter requirement
uses the `any` coverage rule, so it and the main pickup requirement are also
covered. The impact report shows what the counter requirement refines, which
requirements refine it, and where the linked files and testcase results live.

To reproduce the testcase results, run this command from `workspace/` with
pytest installed.

```sh
python3 -m pytest tests --junitxml=reports/reproduced-junit.xml
```

The checked-in JUnit report uses line breaks for readability and omits timing
and host data. It uses a workspace-relative path in the skip detail. Its
testcase identities and results come from pytest.
