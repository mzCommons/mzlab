# Library sources: what is left out and what can be recovered (#6251)

Measured on MassBank 2026.03 and MSnLib v8, both with their pinned checksums. The rebuilt default packages hold the same number of spectra per source as the published ones. GNPS was not reachable, so its part is not measured here.

## Where records and peaks go
- MSnLib: 560,084 records, 90,666 `ALL_ENERGIES` kept. The others are different measurements (individual scans, best scans, same-energy, pseudo-MS2), not rejects: `tools/librerie_ampliate.py` builds them as separate packages.
- MassBank: 42,061 records have a non-commercial licence and stay out.
- `cargo run --release -p mzlab-lib --example audit_losses -- FILE` counts spectra and peaks after each cleaning stage. Precursor removal and the noise threshold remove most of the peaks. The peak cap and the m/z grid remove none in these sources.

## Completed MassBank records
`tools/librerie_recupero.py` adds 5,320 ESI MS2 records (2,993 positive, 2,327 negative) to `mzlab-expanded-pos` and `-neg` only.
- 4,430 free records have no `IONIZATION` line, but their instrument type says ESI.
- 2,770 free records have no precursor m/z (some have both gaps). It is calculated from the exact mass and the adduct. Records that state both agree within 0.005 Da in about 99 % of the cases. A record with a fragment more than 3 Da above the ion stays out.
- The default packages do not change. The catalog attribution of the expanded package says what mzLab changed.

## Search comparison
`cargo run --release -p mzlab-lib --example compare_builds -- LIB.mzlib QUERIES` searches the spectra of laboratories that are not in the library. Four laboratories were held out: 9,413 positive and 3,449 negative queries, 10 ppm and 0.01 Da, no analogues. "Right" and "wrong" count best candidates with a score of 0.7 or more. "Unknown" candidates have no InChIKey.

| Library (ESI+ / ESI−) | Spectra | MB | Compound first | Right | Wrong | Unknown |
|---|---|---|---|---|---|---|
| Default | 76,775 / 49,243 | 51.8 / 21.6 | 6,812 / 2,013 | 4,975 / 1,541 | 327 / 168 | 5 / 37 |
| Default + completed | 78,743 / 50,998 | 54.4 / 22.7 | 6,804 / 2,022 | 4,982 / 1,545 | 318 / 159 | 27 / 87 |
| Replicates kept | 101,813 / 57,796 | 64.9 / 24.0 | 6,821 / 2,033 | 5,063 / 1,577 | 332 / 163 | 5 / 24 |
| Replicates kept + completed | 104,385 / 60,078 | 67.9 / 25.3 | 6,818 / 2,044 | 5,075 / 1,583 | 324 / 154 | 21 / 72 |
| Default + MSnLib individual scans | 112,584 / 69,059 | 64.1 / 26.0 | 6,802 / 1,998 | 4,979 / 1,534 | 335 / 177 | 5 / 37 |

- Completed records do not add wrong candidates. Most new "unknown" ones come from one contributor that gives names but no InChIKey.
- Kept replicates raise the scores a little. They made the ESI+ search about twice as slow.
- MSnLib individual scans add size and no better result with these queries.
- Among queries whose compound is in the library (7,328 / 2,255, and 2,268 with the completed records), 0.4 % to 1.7 % tie for the best score.
