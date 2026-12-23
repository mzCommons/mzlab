# Library sources: what is left out and what is completed (#6251)

Measured on MassBank 2026.03 (SHA-256 pinned), MSnLib v8 (MD5 of the record) and the GNPS files of 23 December 2026. GNPS has no version: the SHA-256 of its files are in `provenance.json` of the build. The default packages before this change, rebuilt from these files, have the same SHA-256 as the published ones.

## Where records and peaks go
- MSnLib: 560,084 records, 90,666 `ALL_ENERGIES` kept. The others are different measurements (individual scans, best scans, same-energy, pseudo-MS2), not rejects: `tools/librerie_ampliate.py` builds them as separate packages.
- MassBank: 42,061 records have a non-commercial licence and stay out.
- GNPS: 17,408 records in the two CC0 libraries, 17,257 kept, 151 filtered out by quality, spectrum type, precursor or peaks.
- `cargo run --release -p mzlab-lib --example audit_losses -- FILE` counts spectra and peaks after each cleaning stage. Precursor removal and the noise threshold remove most of the peaks. The m/z grid removes none. The peak cap removes some only in GNPS.

## Completed MassBank records
`tools/librerie_recupero.py` adds 5,320 ESI MS2 records (2,993 positive, 2,327 negative) to `mzlab-pos` and `mzlab-neg`, after the other sources. The builder keeps 3,685 of them (1,938 and 1,747): the others repeat spectra that are already there.
- 4,430 free records have no `IONIZATION` line, but their instrument type says ESI.
- 2,770 free records have no precursor m/z (some have both gaps). It is calculated from the exact mass and the adduct. Records that state both agree within 0.005 Da in about 99 % of the cases. A record with a fragment more than 3 Da above the ion stays out.
- The licence rule is the one of the other records: CC0, CC BY, CC BY-SA or DL-DE-BY-2.0.
- The authors line of each completed record says what mzLab added (`[completed by mzLab: ...]`), so the search results and the exports show it. The catalog lists them as `MassBank Europe (completed records)`.
- Download: ESI+ 14.13 to 14.48 MB (+2.5 %), ESI− 5.91 to 6.14 MB (+3.9 %).

## Search comparison
`cargo run --release -p mzlab-lib --example compare_builds -- LIB.mzlib QUERIES` searches the spectra of laboratories that are not in the library. Four laboratories were held out: 9,413 positive and 3,449 negative queries, 10 ppm and 0.01 Da, no analogues. "Right" and "wrong" count best candidates with a score of 0.7 or more. "Unknown" candidates have no InChIKey.

| Library (ESI+ / ESI−) | Spectra | Compound first | Right | Wrong | Unknown |
|---|---|---|---|---|---|
| Before | 90,926 / 51,314 | 6,675 / 2,068 | 4,919 / 1,558 | 336 / 169 | 234 / 40 |
| With completed records (default now) | 92,891 / 53,067 | 6,675 / 2,056 | 4,927 / 1,557 | 331 / 160 | 242 / 90 |
| Replicates kept | 116,678 / 60,137 | 6,707 / 2,087 | 5,014 / 1,592 | 337 / 164 | 218 / 29 |
| Replicates kept, completed records | 119,250 / 62,419 | 6,714 / 2,077 | 5,029 / 1,593 | 333 / 155 | 218 / 77 |
| Before, with MSnLib individual scans | 126,731 / 71,130 | 6,671 / 2,053 | 4,927 / 1,551 | 343 / 178 | 230 / 40 |

- Completed records add compounds, not accuracy: the right candidates stay the same and the wrong ones do not grow. ESI− has more "unknown" ones, most from one contributor that gives names but no InChIKey, and 12 fewer known compounds come first.
- Kept replicates raise the scores a little, and the search takes about twice as long.
- MSnLib individual scans add size and no better result with these queries.
- Among queries whose compound is in the library, 0.4 % to 1.7 % tie for the best score.
