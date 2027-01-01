# First-order rate of a time series (`quant.kinetics@1`)
Files: `crates/mzlab-ops/src/run/table/kinetics.rs` (joins, UV factors, fits, choices, the `kinetics-series/1` text), `kinetics_read.rs` (parameters and the two CSVs), `kinetics_fits.rs` (the fits in shares), `kinetics_write.rs` (the `uv` object and the document), `crates/mzlab-cli/src/flow_kinetics.rs` (step descriptor and files), `crates/mzlab-flowcal-wasm/src/lib.rs` (`flow_kinetics_needed`, `flow_kinetics_fit` and `flow_kinetics` in the browser), `flow/lazy/flow-web-quant.js` (site executor).
The fit is `mzlab_core::kinetics::fit_decay` (first-order decay, AICc, residual bootstrap); nothing of it is duplicated.

## What it does
One step for the three manual jobs of a kinetic campaign: the areas of fixed RT windows for an ion list, the injection check on a UV reference peak, and k with its uncertainty.
- **areas** (CSV; `file` or `sample`, `id` or `analyte`/`label`/`name`, `area`, optional `state`; `absent`, or `origin` = `no_peak`, is no peak, which `missing=zero` reads as 0; `na`, the file does not cover the window, is `not_measured` and never 0): the table of `quant.targets` (fixed RT windows per ion) or any table of that shape.
- **samples** (`samples/1`): role in `kind` (`sample` or `t0`), series in `group`, time in `time_min`. A `t0` file joins every series at its time (0 when it has none, logged); `use_t0=false` turns that off.
- **uv** (optional, `chrom.uv_peaks`): the UV peak of a reference, one per file. Factor of a file = its UV area / the median UV area; `uv_mode=normalise` divides the areas by it, `check` reports the factors and leaves the areas alone. No `uv` wired = no division.
- **UV caveat**: the reference must not react. In a photolysis series the parent decays, so its UV peak is not an injection check; use an internal reference or the parent of a dark control (`uv_rt` picks the apex). A reference that itself trends (|Spearman rho| of its UV area against time >= 0.8, reported as `uv.time_spearman`) gives `warn.flow.kinetics.uvTrend`.

- **Rate grid**: `kinetics::rate_grid` searches k from 0.001/span to 50/span, and on to 5/(shortest interval) when the times are uneven (minutes, then a day). Then `kinetics::solve` takes the zero of the slope of the sse beside the best point, for the fit and every resample: a grid alone gives k in steps. The intervals add 1e-9 of k, the precision of the solve. The fit runs on times counted from the first one, `A` is given at time 0.
- **Too fast**: a `k` (or `k2`) at the fast end of its grid (`kinetics::at_fastest`, as `quant.competition` refuses it) means the decay is over before the second time: note `too_fast`, warning `tooFast`, the number is only a lower limit.
- **Late start** (`kinetics::zero_of`): when k x first time is above ln(1e10) = 23, time 0 is not the start of the reaction. The fit and the product fit (with its k1) then count from the first time: key `t_zero` (absent otherwise), `A` is the value there, `t_max` stays on the axis of the times, warning `lateStart`.

- **ids and products**: separated by `;` or `,`. A piece that is an id of the areas stays whole, so `2,4-D` is one ion (`Set::resolve`). An id no row has is logged (`id_not_in_areas`) and is a fit with `error` `not_in_areas` (warning `notFitted`).

## Formation-decay of a product (opt-in)
A product forms from the parent and then decays, so a first-order fit is the wrong model. With `products` empty (default) the document is byte-identical to before: no new keys, also none in `params`.
- `products`: ids, `;`-separated. Fitted by `mzlab_core::kinetics::fit_consecutive` (`kinetics_formation.rs`): `y = s k1/(k2-k1) (e^{-k1 t} - e^{-k2 t})`, `k2` and `s` free.
- `parent`: id whose first-order k, in the same series, is `k1`. `k1`: a number (1/min, above 0) that wins over `parent`. Neither: `err.flow.kinetics.param`.
- A product or parent that `ids` leaves out is still read.
- Fit keys: `model` (`formation_decay`), `k1`, `k1_source` (`given` or `parent:ID`), `s`, `k2`, `k2_ci`, `t_max`, `sse`, `n`, `r2`, `spearman_time`, `reliable`; `error` is `no_parent_k` when the parent has no decay in that series.
- `choices` logs `model` per product and series with the source of k1.

## Time of the maximum over the half-life of the parent
- `mzlab_core::kinetics::tmax` (one place for both documents): `ratio` = t_max / half-life of the parent in the same series, `summary` = median, min and max over the series. No classes of generation: the number and its inputs are shown.
- Here t_max is the one of the fitted curve. In `tptab/1` (`tp/tmax.rs`) it is the time of the largest mean of the replicates, over the half-life of `groups/1`, so the two can differ a little: each document agrees with the numbers beside it.
- **Still rising**: the maximum is at or after the last time (or k2 is at the slow end of its grid). The ratio is then last time / half-life, a lower bound; `at_least` names the statistics that would grow if those series went on.

## Output
`kinetics-series/1` JSON, keys in this order:
- `params`: what was used. `uv`: wired, mode, reference RT and tolerances, reference area, `time_spearman`.
- `files`: file, kind, series, `time_min`, `uv_rt_min`, `uv_area`, `factor`, `uv_off`, `used`, `reason`.
- `points`: every ion and series point with `area`, `factor`, normalised `value`, `state`, `used`, `reason`.
- `fits`: `k`, `k_ci`, `half_life`, `A`, `r2`, `n`, `times`, `spearman_time`, `reliable`, `note`.
  A formation-decay fit also has `t_max`, `parent_half_life`, `tmax_over_half_life` and `still_rising`.
- `products` (only when some series are products): per product `id`, `n_series` and `tmax_over_half_life` (`n`, `n_still_rising`, `median`, `min`, `max`, `at_least`; `null` when no fit has it).
- `choices`: every automatic decision with its reason. `warnings`: keys `warn.flow.kinetics.*` (`fewPoints`, `forced`, `lateStart`, `missing`, `noDecay`, `notFitted`, `unmatched`, `uvMissing`, `uvOff`, `uvTrend`).

A file whose factor is off by more than `uv_tol` % is flagged and warned, never dropped. Errors: `err.flow.kinetics.{areas,uv,row,param,samples}`, each with its line.

## View
- `flow/lazy/flow-views-kinetics.js` (texts `flow.kin.*`, `lang/en/flow-kin.js`): the run report view hands a `kinetics-series/1` to `F.openKinetics`; the node offers `<id>.json` kept in OPFS by a web run.
- One chart per fit: the points, the curve from `A`, `k` (formation-decay: `s`, `k1`, `k2`), the band at the two ends of `k_ci` (`k2_ci`), k, interval and half-life in the caption, the UV factor of each file as a strip.
- Marks: used, `forced`, no peak taken as zero, UV off, and not used (on the time axis, reason on hover). Each chart has its data table; files and choices are tables. Test `tests_e2e/e2e_flow_kinetics_view.py`.

## Where it runs
- CLI/app: `quant.kinetics` in `EXECUTORS` of `flow.rs` (through `flow_curve.rs`), descriptor in `docs/schemi/steps-cli-1.json` (regenerated with `MZLAB_UPDATE_STEPS=1 cargo test -p mzlab-cli --lib flow_ms2`); parameters with `--set INSTANCE.NAME=VALUE`.
- **Shares** (`kinetics_fits.rs`): `Job::needed` lists the points of every first-order fit, equal ones once; threads (`flow_kinetics.rs`) or jobs of the page's pool fit them, `Job::finish` writes the text.
  Each fit starts its random numbers from `seed`: the bytes do not depend on the shares. The products are fitted in `finish`, after the k of the parent.
- Site: `flow_kinetics_needed`, `flow_kinetics_fit` (one share) and `flow_kinetics` of the `flowcal` module (`mzlab-flowcal-wasm`), ops of the same names in `feat-worker.js`,
  executor `F.webQuant.kinetics` (`flow-live-jobs.js`).
- Tests: `kinetics_tests.rs` (synthetic series with known k: Fe 0.04, Cu 0.015, shared t0, injection factors), `flow_kinetics_tests.rs` (13 synthetic files through `quant.targets` and `quant.kinetics`, k within 3 %, golden file `crates/mzlab-cli/tests/data/kinetics/golden.json`, `MZLAB_UPDATE_GOLDEN=1` rewrites it), `tests/test_flowkin_wasm.py` (wasm in Node = `flow run`, five parameter groups), `tests_e2e/e2e_flow_web_quant.py` (site = native, `kn` step on the committed series).
