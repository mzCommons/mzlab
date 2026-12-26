# Library search: DIA window and precursor charge

- DIA window (`DIA-LIB-PRECURSOR`, #7119): a request with `"acquisition": "DIA"`, `window_lo` and `window_hi` and no `ms1_mz` searches the whole window. `Query::within` keeps the peaks up to its upper end
  and `Query::part` cleans them again for the precursor of each candidate, as a search at that precursor would. The centre is no precursor: `delta_ppm` and `delta_mz` are null, no level, no analogues, no charge check.
  With `ms1_mz` (an ion the user chose in the MS1) it is the usual search. `isolation` in the answer says which of the two was done. «Identify all» does the same for each scan (`half` in the query, `whole` in the row).
  The Libraries tab and the header answer (`DIA-TAB-CENTRE`, #8510) send `isolation` of `queryOf` with the message `match`; `libreria-match.js` `windowOf` turns it into these fields. In the tab `searched` leaves such a query without `prec`: no Δ, level, analogue mode, trend or isotope check.
- Charge check (`LIB-CHARGE-TIE`, #7087): `matchres/charge.rs`. The library charge is the stored one, else the one of the ion label; two that disagree leave it unknown. A mismatch stays in the list and cannot win or tie.
- **Tests**: `crates/mzlab-lib/tests/window_search.rs`, `matchres_flags.rs`, `tests_e2e/e2e_library_dia.py`, `e2e_library_charge.py`.
