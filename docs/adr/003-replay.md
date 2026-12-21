# 003 · Replaying a result

**Decision.** Retain the exact inputs, plan, engine version and effective settings alongside a run report. Record partial reads and exclusions. Keep the originals under the user's control.

**Reason.** A matching filename does not establish that the same bytes were read. Reproducing a calculation also requires knowing which operations ran and what they omitted.

**Implementation.** The [CLI report](../../crates/mzlab-cli/src/flow_report.rs) describes a run using the [run-report/2 schema](../schemi/run-report-2.json). Compare input hashes and the plan hash separately. Inspect step status and partial-read notes before comparing numbers. Keep external library versions and manual decisions with the analysis when the report does not capture them.

**Exceptions.** A report cannot reconstruct missing inputs. A table's [provenance header](../../crates/mzlab-core/src/provenance.rs) gives export context only. A matching report does not validate scientific accuracy. Check units, tolerances and independent standards separately. Review names and other metadata before sharing reports.

**Checks.** With Rust and the Python test extras, run the [synthetic report tests](../../tests/test_run_report_schema.py). They check schema validity, repeated report bytes, a changed input with an unchanged plan, and partial reads.

```sh
python3 -m pytest -q -rs tests/test_run_report_schema.py
```

**Replacement.** A [successor](README.md) changing the report contract must specify how to read historical results and demonstrate the change with versioned examples.
