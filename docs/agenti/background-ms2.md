# Spectrum evidence for the background tag (`table.background`, #6141)
Engine `crates/mzlab-feat/src/background/ms2.rs`; the rest of the step is in `background-ions.md`. Site `.wasm` `flowstat` (`flow_background`, arguments `hits` and `keys`, `flow-web-stat.js`); native `flow_background.rs`.

## What it does
- Optional ports `hits` (`candidates/1` of `table.match`, scored by entropy, query = row id) and `keys` (`contaminants/1`, the site's `chiavi.json`; built in CI, never in git, CC BY 4.0, attribution kept). Wire both or neither: one alone is `err.flow.port.missing` (`Ms2::of`).
- A row matched by mass reads the best hit of its MS2 (highest score, the first of the file on a tie). The hit is in the set with an entropy of at least `ms2_entropy` (0.75) and `ms2_peaks` (3) shared peaks: level `mass+spectrum`, `bg_ms2: matches`.
- In the set but under the cut: `differs`, the level of the mass stays and the reason shows «spectrum differs: entropy 0.41, 2 peaks». Hits not scored by entropy (cosine): `unrated`, no level. No hit for the row: `none`.
- A hit that is not in the set: `identity`. The reason names the identity first and the mass match beside it. With the entropy and the peaks over the cut, a level from a series or a constant area goes back to the one of the m/z (`background-ions.md`).
- Rows only the spectrum marks (no listed ion) are not listed. Without the two ports the text is byte for byte the one of before.

## Tests
`crates/mzlab-feat/tests/background_ms2.rs` (invented hits and set), `flow_background_tests.rs` (plan = engine), `tests/test_background_wasm.py` (`.wasm` = plan bytes).
