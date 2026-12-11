# Tracewerk Traceability Report

## Summary

| Total | Active | Waived | Deprecated | Covered | Uncovered | Coverage | Threshold | Gate Mode | Status |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 3 | 3 | 0 | 0 | 2 | 1 | 66.67% | 100.00% | advisory | pass |

## Requirements

| ID | Title | Status | Coverage | ARCH | IMPL | VER (Pass/Fail/Skip/Static) | Note | Attributes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `A000000000000001` | Parent | active | yes (transitive) | 0 | 0 | 0/0/0/0 |  |  |
| `A000000000000002` | Child | active | yes (verified) | 1 | 1 | 1/0/0/1 | See CI evidence | owner=operations |
| `A000000000000003` | Other | active | no (unverified) | 0 | 0 | 0/0/0/0 |  |  |

## Warnings

| Code | File | Message |
| --- | --- | --- |
| W_COVERAGE_ADVISORY |  | coverage 66.67% is below coverage_threshold 100.00% (gate_mode advisory) |
