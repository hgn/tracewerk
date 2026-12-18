# Minimal example: from an empty repository to the first baseline

This example follows a small, fictive product, `shop`, from the first commit
to its first release. It has two requirements, two source files and two
tests, all in one code repository. Next to it lives the trace repository,
`shop-trace`, which holds the evidence.

All files of the trace repository at the end of this walk are in
[`minimal/`](minimal/), with real hashes.

```text
shop/                      code repository (fictive)
├── spec/requirements.md
├── src/pickup.py
├── src/orders.py
├── tests/test_pickup.py
└── tests/test_orders.py

shop-trace/                trace repository, see minimal/
├── tracewerk.toml
├── id-data/0E/
├── trace/git/shop/
├── reviews.jsonl
└── baselines/
```

## 1. Create the code repository

```console
$ gh repo create shop --private --clone
$ cd shop
```

## 2. Create the trace repository

```console
$ cd ..
$ gh repo create shop-trace --private --clone
$ cd shop-trace
$ tracewerk init --product shop
created tracewerk.toml, .gitignore, id-data/, trace/, baselines/, reviews.jsonl
committed  init: product shop
pushed     origin/main
```

From here on Tracewerk commits and pushes every change itself. Nobody runs
Git in the trace repository ([how it works](../database-synchronization.md)).

Add the two sources of `shop`: the repository itself, which holds the
requirements, the code and the tests, and the test results of its CI. Each is a
table `[<system>.<name>]`, and its data lands in `trace/<system>/<name>/`
([why](../intermediate-format.md#one-directory-per-system)). The result is
[`tracewerk.toml`](minimal/tracewerk.toml):

```toml
# One table per system and name. The directory in trace/ is git/shop/.
[git.shop]
url = "https://git.example.com/bakery/shop.git"
path = "../shop"

[[git.shop.read]]
adapter = "markdown"
include = ["spec/requirements.md"]

[[git.shop.read]]
adapter = "text"
include = ["src/*.py", "tests/*.py"]

# Test results are their own system: they come from a CI run, not from the repository.
[ci.shop]
tests = "git/shop"
path = "../shop/reports"

[[ci.shop.read]]
adapter = "junit"
include = ["junit.xml"]
```

Both repositories are checked out side by side. Tracewerk never fetches
anything itself.

## 3. Get two IDs

Every requirement needs a Tracewerk ID. `tracewerk id` makes one and creates
its entry in [`id-data/`](../intermediate-format.md#id-data-one-file-per-id) of
the trace repository. Title and description are optional here. The import fills
them in from the source later. Run it inside the trace repository, or anywhere
else with `--root`:

```console
$ cd ../shop
$ tracewerk id --root ../shop-trace --role DEF --title "Support prepaid pickup"
TW:DEF:0EE29784957072DA # Support prepaid pickup
created    id-data/0E/0EE29784957072DA.md
committed  id: 0EE29784957072DA
pushed     origin/main
$ tracewerk id --root ../shop-trace --role DEF --title "Mark paid orders ready"
TW:DEF:0EE29B129ADF18AC # Mark paid orders ready
created    id-data/0E/0EE29B129ADF18AC.md
committed  id: 0EE29B129ADF18AC
pushed     origin/main
```

## 4. Write requirements, code and tests

`spec/requirements.md`. The second requirement refines the first with
`TW:REF`:

```markdown
# Pickup

## TW:DEF:0EE29784957072DA Support prepaid pickup
Customers collect orders   they have **paid** for before arrival.

## TW:DEF:0EE29B129ADF18AC Mark paid orders ready
TW:REF:0EE29784957072DA
An order is ready for pickup once payment clears.
```

`src/pickup.py` and `src/orders.py` name the requirement they implement:

```python
# TW:IMPL:0EE29784957072DA
def pickup_code(order_number: int) -> str:
    return f"P-{order_number:05d}"
```

```python
# TW:IMPL:0EE29B129ADF18AC
def ready_for_pickup(paid: bool, collected: bool) -> bool:
    return paid and not collected
```

`tests/test_pickup.py` and `tests/test_orders.py` carry the ID in the test
name, so it also reaches the test report:

```python
from src.pickup import pickup_code


def test_pickup_code_is_padded_TW_VER_0EE29784957072DA():
    assert pickup_code(42) == "P-00042"
```

```python
from src.orders import ready_for_pickup


def test_paid_order_is_ready_TW_VER_0EE29B129ADF18AC():
    assert ready_for_pickup(paid=True, collected=False)
```

```console
$ echo reports/ > .gitignore
$ git add -A && git commit -m "Add pickup requirements, code and tests"
$ git push
```

## 5. Check the chain

```console
$ cd ../shop-trace
$ tracewerk check
2 requirements, 0 verified, 2 unverified (no test results)
FAIL
```

`check` computes everything in memory and writes nothing. It is the quick
look during development.

## 6. Run the tests and import

```console
$ (cd ../shop && pytest --junitxml=reports/junit.xml)
2 passed
$ tracewerk import
git/shop   new, 2 items, 5 edges
id-data    2 entries filled from git/shop
ci/shop    2 passed, tested git/shop@0557294, clean
committed  import(git/shop)
pushed     origin/main
$ tracewerk check
2 requirements, 2 verified
5 links unreviewed
FAIL
```

New links are unreviewed. Someone confirms them once:

```console
$ tracewerk review --all --by j.doe
5 links confirmed
committed  review: 5 links
pushed     origin/main
```

Only `trace/git/shop/items.jsonl`, the two `id-data/` entries and `reviews.jsonl`
are committed. Lines and test
outcomes stay in `.tracewerk/cache/`.

## 7. Change a requirement

In `shop`, the second requirement gets more precise:

```markdown
An order is ready for pickup once payment clears and it is not collected yet.
```

After the next import, Tracewerk sees that the meaning changed and marks every
link on that requirement as suspect:

```console
$ tracewerk import
git/shop   1 item text changed (0EE29B129ADF18AC)
id-data    1 entry updated
committed  import(git/shop)
pushed     origin/main
$ tracewerk suspect
REF   0EE29B129ADF18AC -> 0EE29784957072DA   requirement text changed
IMPL  src/orders.py -> 0EE29B129ADF18AC       requirement text changed
VER   tests/test_orders.py -> 0EE29B129ADF18AC requirement text changed
```

The reviewer looks at the code and the test, sees that both already fit the
new wording, and confirms:

```console
$ tracewerk review 0EE29B129ADF18AC --by j.doe
3 links confirmed
committed  review: 3 links
pushed     origin/main
```

[`reviews.jsonl`](minimal/reviews.jsonl) now holds both rounds of review.

## 8. Release: create the baseline

The tests run on the commit that is released, with a clean working tree.
Then:

```console
$ tracewerk import
$ tracewerk baseline create release-1.0
Resolving pins
  git/shop   commit 0557294
  ci/shop    run 1042 on git/shop@0557294   clean, matches pin
Writing baselines/release-1.0.json, 1 locator file, 1 results file, report.json
Workspace hash sha256:0917...
committed  baseline: release-1.0
tagged     release-1.0
pushed     origin/main, release-1.0
```

The baseline consists of these files:

| File | Content |
|---|---|
| [`baselines/release-1.0.json`](minimal/baselines/release-1.0.json) | The manifest: pins and the hash of every file below |
| [`trace/git/shop/items.jsonl`](minimal/trace/git/shop/items.jsonl) | Both requirements with their hashes, the `REF` edge and the `IMPL` and `VER` edges |
| [`id-data/0E/0EE29784957072DA.md`](minimal/id-data/0E/0EE29784957072DA.md), [`id-data/0E/0EE29B129ADF18AC.md`](minimal/id-data/0E/0EE29B129ADF18AC.md) | Title and description of each requirement, who created the ID and when |
| [`reviews.jsonl`](minimal/reviews.jsonl) | Who confirmed which link |
| [`baselines/release-1.0/git/shop/loc.jsonl`](minimal/baselines/release-1.0/git/shop/loc.jsonl) | Lines of requirements, code and tests |
| [`baselines/release-1.0/ci/shop/results.jsonl`](minimal/baselines/release-1.0/ci/shop/results.jsonl) | The two passed tests and the tested commit |
| [`baselines/release-1.0/report.json`](minimal/baselines/release-1.0/report.json) | The computed chain: 2 of 2 requirements verified |

Every file hash in the manifest can be checked with plain tools:

```console
$ sha256sum trace/git/shop/items.jsonl
853c...  trace/git/shop/items.jsonl
```

## 9. Years later

```console
$ tracewerk baseline verify release-1.0
manifest                       ok
items files (1)                ok, hashes match
id-data tree                   ok, git tree matches
locator files (1)              ok, hashes match
results files (1)              ok, hashes match
pins                           2 of 2 resolved
re-derived items               identical to baseline
recomputed report              identical to baseline
anchors                        8 of 8 found
```

The auditor's question "which tests verified 'Mark paid orders ready' in
release 1.0, and did they pass?" is answered by `report.json`, and `verify`
proves that this answer came from exactly the pinned code.

## 10. Keep it honest in CI

The trace repository runs one check on every push. It fails if someone
committed imported data that does not match the sources:

```yaml
# .github/workflows/trace.yml in shop-trace
on: [push, pull_request]
jobs:
  trace:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with: { path: shop-trace }
      - uses: actions/checkout@v4
        with: { repository: bakery/shop, path: shop }
      - run: cd shop-trace && tracewerk import --check && tracewerk check
```
