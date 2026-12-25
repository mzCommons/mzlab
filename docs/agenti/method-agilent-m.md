# Agilent MassHunter method folders (`.m`)

The general rules of the `method/1` document and of loaded methods are in `method.md`.

- Read (only `DaMethod/Quant/quantitative.xml`): `agilent::quant::metodo_m` (op `lr_metodo_m`, lazy .wasm `filemethod`, `metodoM` in `rust-convert.js`, UI `metodo-m.js`) gives a `method/1` with the `quantification` section (compounds, RT, ions, levels: processing settings, not results).
- Check against the open run (`agilent::quant::check`, same rows on site, app and CLI): a `.m` holds no acquisition settings, so the link is the method file name the run records (`sample.method_file`, stem only, case ignored). Row 1 compares the two names: `ok`, or `na` when they differ or the run has none (nothing else is compared).
- Same name: one row per compound compares its ions (target m/z if set, qualifier ions) with the SIM ions of the run (any group, ±0.5 m/z) or its mass range (`ok`, or `diff` with the ions outside); a run with neither gives one `na` row. Path: op `lr_metodo_m_check` (`metodoMCheck`, `agilentm`, `rpc_metodo.rs`); CLI `mzlab-cli method check X.m FILE` (`method_check/1`, `kind` `agilent-m`; `status` `not_compared`: every row is `na`).
- The Method window draws the rows under each held folder (`metodo-m.js`). «Load a .m folder» there (`METODO_M.bind`, `METODO_M.add`) holds the `.m` folders of the picked folder like a dropped one; the same folder again replaces it.
- Tests: `crates/mzlab-core/tests/agilent_method_m.rs`, `tests_e2e/e2e_metodo_m.py`.
