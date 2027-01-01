# MS2 peak formulas (`ms2-annot/1`)

Engine: `crates/mzlab-core/src/composition/annot.rs` (search) and `composition/annot_route.rs` (request, JSON). CLI `mzlab-cli ms2 annotate` (`ms2_annotate_cmd.rs`), site `.wasm` `spectrum` (`crates/mzlab-spectrum-wasm`, manifest key `ms2annot`, lazy, loaded by `rust-ms2annot.js`), app op `lr_ms2annot`. One function (`composition::annot_route::route`) answers all three: same bytes. Everything is candidates and evidence; nothing here identifies a compound.

## What it computes
- Every fragment is a sub-formula of the precursor ion (its elements and counts: a fragment never uses an atom the precursor lacks). The ion is the neutral formula plus the adduct (`[M+H]+`, `[M-H]-`, `[M+zH]z+`, ...); a fragment keeps 1 to all of the precursor's charges.
- Charges: read at the full charge alone, `F+` would pass for `(2F)2+`, the same m/z. With |z| of 2 or more each candidate says its signed `charge`, `F+` and `(2F)2+` have the same error and both stay listed, `loss` is given only for a candidate with the charge of the reference, and `delta`/`hint` only when every candidate of the peak has it (none for an unassigned peak).
- Search per peak: bounded enumeration over the heavy elements, hydrogens solved by division; no full grid and no combination limit. At most 5000 candidates per peak are collected, then `truncated: true`.
- Constraints that keep noise and nonsense out: `elements` (`C:1-20,N:0-2`), `dbe` window, `ee` electron parity (even-electron ions have a half-integer DBE for an odd charge), `sn` (under N x the median intensity = `noise`), `minrel` (under P % of the base peak = `noise`). A peak with no sub-formula inside the limits is `unassigned` and gets no label.
- Candidates are sorted by absolute mass error, then even-electron first, then the lower charge, then the formula text. `max` per peak (default 5, at most 20).
- Tolerance: `tol` + `unit` (`ppm` or `mda`), else the `res` preset (`hr` 5 ppm, `lr` 300 mDa), else the one of `analyzer` (`annot_route.rs`: FTMS 5 ppm, TOFMS and ASTMS 10 ppm, ITMS, TQMS, SQMS and QQQ 300 mDa), else 5 ppm. `settings.analyzer` is written only when the analyzer chose. The CLI reads the analyzer from `evidence.scan.analyzer` of a `spectrum/1` document; the page dialog starts at the file's product-ion tolerance for a TOF and sends `tol`.
- Losses are neutral formulas, taken against a reference: the precursor (default), a peak by `{"index": i}` or `{"mz": x}` (nearest peak within 0.5 Da), with `ref_formula` to give the ion formula of that peak yourself (asserted by the caller; without it the best candidate of the peak is used, and a peak without candidates has no loss).
- `cands[].loss` exists only when the candidate is an exact sub-formula of the reference formula; `known` marks the short table of common losses (H2O, CO2, NH3, CH2O2, ...), `radical` an odd-electron loss.
- For a peak with no formula, `delta` (neutral mass between reference and peak) and `hint` (a common loss within tolerance) are only hints, never a chemical loss.
- DBE uses the valences of C, Si, N, P, B, O, S, Se, H, D, halogens, Na and K; an ion with another element has no DBE and skips the DBE and parity filters. Sulfur is counted as divalent, so the ions of the SF5 group (only one S, five F and at most one O: SF5-, OSF5-) may fall 2 under the `dbe` window.

## Request and answer
One flat JSON object: `formula`, `adduct`, `peaks` `[[mz, intensity], ...]` (at most 5000; the answer keeps their order), `tol`, `unit`, `res`, `analyzer`, `max`, `elements`, `dbe`, `ee`, `sn`, `minrel`, `ref`, `ref_formula`, `tag` (returned untouched). Answer: `{schema, tag, key, precursor, ref, settings, counts, peaks: [{i, mz, y, status ok|noise|unassigned, truncated, delta, hint, cands: [{formula, mz, err_ppm, err_mda, dbe, ee, loss}]}]}`.
- `key` is a hash of the canonical request: same scan, precursor, constraints and reference give the same `key`. Errors: `err.ms2annot.query` (a request that does not parse), `err.ms2annot.ref` (a reference that is not a peak), plus the engine's own formula and adduct errors.

## Routes
- Site: `POST /api/ms2annot` with the request as body, worker op `lr_ms2annot` (no leased file: `READ_FREE`).
- CLI: `ms2 annotate FORMULA --spectrum FILE|- [options]` or `--request FILE|-`; schema `ms2-annot/1`; exits 0, 2 (bad option or request), 4 (unreadable file), 6 (`--out`).
- App: op `lr_ms2annot`, body = the request text.

## Measures (native tests, wasm in Node)
200 peaks: 4 to 10 ms for a 5 ppm window (C9 to C40), 20 to 40 ms for a 300 mDa window. 1000 peaks, 300 mDa, 20 candidates each: about 450 ms and 3 MB of JSON. Run it in the worker, never on the UI thread.

## Tests
`crates/mzlab-cli/tests/ms2annot_core.rs` (invented spectra; in mzlab-cli because that crate turns the `ms2annot` feature on and the core job does not), `ms2_annotate_cmd.rs` tests (CLI = core, exits), `crates/mzlab-desktop/tests/parity_ms2annot.rs` (app = core, writes `tests/dati/ms2_annot.json`; `MZLAB_BLESS_MS2ANNOT=1` after an intended change), `tests/test_ms2annot_wasm.py` (wasm = fixture, CLI = fixture).
