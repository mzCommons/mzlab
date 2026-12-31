# Competition kinetics (`quant.competition@1`)
Files: `crates/mzlab-core/src/kinetics/probe.rs` and `probe/` (`chain.rs` table and rates, `curve.rs` saturation fit, `contrast.rs` blank and sample), `crates/mzlab-ops/src/run/table/competition.rs` and `competition_write.rs` (parameters, `competition/1`), `crates/mzlab-cli/src/flow_competition.rs` (step), `flow_competition` in `crates/mzlab-flowcal-wasm/src/lib.rs`, `flow/lazy/flow-web-quant.js` (site executor).

## Inputs
- **runs** (CSV): `run`, `matrix` (`blank` or `sample`), `concentration` (probe at the start), `time`, `area`; one row per point. A table from HPLC-UV can be used as it is.
- **areas** (optional CSV, the table of `quant.targets`): then `runs` has `file` instead of `area`; `ion` names the probe when the table has more than one id.
- `probe_k` is in 1/(M s) and needs `probe_source`; `conc_unit` and `time_unit` label the two columns.

## What it does
- Rate of a run = k of its decay fit times the concentration (at least five points). The standard error uses the scatter pooled over all runs.
- Each matrix: `rate = Rmax C / (C + K)`. `K` only when the curve is told apart from a straight line (then `slope`) and from a constant (`plateau`); at least three concentrations, else `unresolved`.
- Scavenging rate = `probe_k` x K (mol/L). Difference sample minus blank with a 95 % interval carrying both uncertainties; `maximum=shared` fits one Rmax in the difference.

## Tests
`probe/*/tests.rs` (known values and noise, coverage of the intervals), `competition_tests.rs`, `tests/test_flowcompetition_wasm.py` (wasm = CLI), `e2e_flow_web_quant.py` (site = native).
Flow view: `flow/lazy/flow-views-competition.js` opens `competition/1` (chart of rate against probe concentration, fits, difference, equations, choices); it draws only what the document holds (`tests_e2e/e2e_flow_competition_view.py`).
