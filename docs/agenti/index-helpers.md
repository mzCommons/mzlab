# Helper workers of an index build (site)

The builder of a `.mzidx` (`idx-worker.js`) is synchronous and never yields. With cross-origin isolation it starts helper workers (`creaAiuti` in `idx-aiuti.js`, each an `idx-aiuto.js` with its own instance of the engine) and shares memory with them. Without isolation the same code runs alone. The bytes of the index are always the same.

## What the helpers do
- **Arrays of an mzML**: `idx-worker.js` passes `aiuti` `{send, take, window}` to `build_mzidx` (`courier.rs`); the parser (`mzml::parse_corriere`, `help/courier.rs`, trait `Corriere`) sends the arrays of every spectrum as a job on a `SharedArrayBuffer` slot, an `idx-aiuto.js` worker decodes it with `decode_job` (`Decodificatore`, the same `decode_peaks` as the parser) and the answers are put back in file order. Window of 4 jobs per helper; a lost or refused answer = the spectrum is decoded on the parser.
- **Rounds of peaks** (every format that uses the scratch file): `mzidx/rounds.rs`. With `Spill::rounds()` the builder packs a round of the scratch file as a job (at most 16 MB, one out per helper), `round_job` orders it with the serial code in an `idx-aiuto.js` worker, and `Lent::lent` writes the columns in order. A refused, lost or cut answer = the round is done by the builder. Same bytes: `tests/mzidx_rounds.rs`.
- **Scans of a Thermo `.raw` and of a Waters folder**: `idx-scansioni.js`. Each helper opens the copies on its own readers module (same lock mass choice) and decodes runs of 16 scans into a ring of shared memory (24 MB); the builder's `scan_parts` and `row_extra` take them from there. What does not decode, does not fit or changes the losses is left to the builder. Only files of 64 MB or more and not on iPad/phone (`aiutiNat`), with all helpers but two (two cores hash the members). Agilent `.d`: the first pass takes about 1 s, nothing to gain. Test: `e2e_raw_index_helpers`.
- **Scans of a timsTOF TDF run**: the same ring, on the `bruker` module, with all helpers but one. The decoders are workers of their own, ended when the scans are read, so their modules are not held while the index is put together. The builder's module does not decode the scans it is given: `decoded_elsewhere` tells it their intensities (base peaks, BPC). Test: `e2e_bruker_index_helpers`.

A helper that does not answer in 20 s is given up, and the builder does the rest alone.

## How many
- Before its first run the builder may read one scan out of order (the apex of the early TIC): the decoders wait for the first run, and stop only on a later jump.
- `aiutiPer` (`idxpool.js`): alone `poolSize` (= min(4, cores − 1)), with other files the free slots, never just one (it costs more than it yields), 0 without isolation (same code with window 0). Same bytes at every N and as native (`courier_tests.rs`, `tests_e2e/e2e_indice_parallelo.py`).
- A maker's file: `aiutiNat` (`idxpool.js`), only from 64 MB and only in a pool larger than 2.
- Memory: a ring of 24 MB for each helper that decodes scans, and up to 16 MB of peaks with their answer for each round out. The slots go away with the builder.

## Measured
Public files, headless Chromium with a persistent profile, 4 vCPU cloud, drop to file ready, medians of 2-4 openings, the two sites in turn. Before is `main` 845327c.

| File | Before | After |
|---|---|---|
| dense Astral DDA `.raw`, about 0.9 GB | 13.1 s | 9.2 s |
| HR mzML, about 0.4 GB | 7.8 s | 6.6 s |
| Orbitrap `.raw`, about 0.2 GB | 2.5 s | 2.2 s |
| sparse Exploris `.raw`, about 1.6 GB | 8.5 s | 8.2 s (noise) |

The sparse Exploris file gains nothing: its index is ready about 2 s before the SHA-256 of the whole file, which is one stream, and waits for it (#8115). Three helpers on its scans instead of one made it slower, because they took a core from the two workers that hash the file. On the Astral one helper is as fast as three.

timsTOF dia-PASEF `.d` of 1.1 GB (public, PRIDE PXD050063), same machine, medians of 2-3 openings: index ready 69 s before, 51 s after; first chromatogram 2.5 s in both; same bytes and same peak memory. One decoder instead of two gains about half as much.

Waters MSe folder of about 1.1 GB (public, MetaboLights MTBLS13388), same machine, 1 January 2027, medians of 3 openings: index ready 23.5 s before, 19.6 s after; first chromatogram about 5 s in both; the same bytes; peak memory about 80 MB higher.
