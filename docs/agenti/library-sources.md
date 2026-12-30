# Library sources: what is left out and what is completed (#6251)

Measured on MassBank 2026.03 (SHA-256 pinned), MSnLib v8 (MD5 of the record) and the GNPS files of 23 December 2026. GNPS has no version: the SHA-256 of its files are in `provenance.json` of the build. The default packages before this change, rebuilt from these files, have the same SHA-256 as the published ones.

## Where records and peaks go
- MSnLib: 560,084 records, 90,666 `ALL_ENERGIES` kept. The others are different measurements (individual scans, best scans, same-energy, pseudo-MS2), not rejects: `tools/librerie_ampliate.py` builds them as separate packages.
- MassBank: 42,061 records have a non-commercial licence and stay out.
- GNPS: 17,408 records in the two CC0 libraries, 17,257 kept, 151 filtered out by quality, spectrum type, precursor or peaks.
- `cargo run --release -p mzlab-lib --example audit_losses -- FILE` counts spectra and peaks after each cleaning stage. Precursor removal and the noise threshold remove most of the peaks. The m/z grid removes none. The peak cap removes some only in GNPS.

## What comes back from a package
`cargo run --release -p mzlab-lib --example round_trip -- PACKAGE.mzlib RECORDS.txt RECORDS.mgf@30` finds the original of each spectrum by its identifier and compares the two. It reads the originals itself, not with the library parser. `@30` is the peak cap the package used for that file. Tests on invented records: `crates/mzlab-lib/tests/round_trip.rs`.

Result on `mzlab-pos` and `mzlab-neg` (153,913 spectra, 153,225 of them lead to exactly one original):
- **The same as the original**: name, adduct, collision energy, instrument type, formula, InChIKey, SMILES, licence, precursor m/z, authors, copyright notice, publication, and the group leader and operator of GNPS and MSnLib (in `authors`). No text is cut.
- **Peaks**: a package holds the cleaned spectrum (precursor − 1.6 Da, 1 % noise, 0.05 Da merge, 30 peaks for GNPS), not the raw one. Every stored spectrum is the cleaned original: m/z within 5e-6 Da, intensity within 1/131,070 of the highest peak. One spectrum in eight keeps every original peak. The raw peaks come from the source, through the identifier.
- **Not in a package**: further names, chromatography other than the retention time, fragmentation mode, resolution, data processing, comments, links to other databases (CAS, PubChem, …), peak annotations, SPLASH, MSnLib purity and quality values.
- **Identifiers shared by several spectra** (330): MSnLib gives one scan to more than one compound, and the package keeps both.
- **No identifier**: the 10,516 MS-DIAL spectra of `mzlab-ei`. Their file states none, and no contributor either.

What this check corrected (23 December 2026):
- The parser did not read the `COPYRIGHT` and `PUBLICATION` lines of MassBank, nor the `PI` and `DATACOLLECTOR` of GNPS and MSnLib. The licences ask for them. They are now in `authors`: `A B [Copyright (C) …] [Publication: …]`.
- MSnLib numbers the spectra of each file from 1. The same number stood for several spectra. Such a number gives way to the USI of the record.
- MassBank records with an InChI and no InChIKey get the first block of the key, and `ION_TYPE` gives the adduct where `PRECURSOR_TYPE` is missing.
- GNPS writes some InChI between quotes or without `InChI=`. Those records had no key, so one compound could stand twice in a result. The key is now read (ESI+ held-out queries: 82 more compounds first, "unknown" best candidates 203 to 140). `SMILES=N/A` is no longer kept as a structure.
- MassBank keeps 230 withdrawn records with a free licence (`DEPRECATED:` with the reason: wrong measurement, wrong annotation, noise, mixture, duplicate). They stay out of every package (`withdrawn` in `librerie_pacchetti.py`).
- Slim packages before and after: ESI+ 23.39 to 24.11 MB, ESI− 10.93 to 11.18 MB, GC-EI 3.00 to 3.01 MB.

## Expanded packages on the four routes
`librerie_pacchetti.py --expanded` makes eight more packages (`mzlab-expanded-*`, `msnlib-single-*`, `msnlib-same-*`, `msnlib-best-*`). No workflow publishes them. Checked on 23 December 2026 with six of them (438,527 spectra) in one search: 50 spectra, exact and analogue mode.
- Two builds from the originals give the same bytes. The site and the app download the packages in the compressed form and install a file with the SHA-256 of the catalog.
- Site, app, `spectrum match` and MCP give the same `libmatch/1` bytes for the 100 searches, with and without a network, and on the site also after a reload without a network.
- Before this check 64 of the 100 answers of the site had a different last digit: the library `.wasm` read the numbers of the request without `float_roundtrip`. The compounds and their order were the same. Test: `numbers_of_seventeen_digits_are_read_the_same_everywhere` (`parity_libmatch.rs`).
- The offline release zip leaves these packages out on purpose (`install_zip`).

## Other collections, reviewed on 23 December 2026
"New" is the number of structures (first InChIKey block, from the record or calculated from its InChI or SMILES) that no source of today's packages has: 57,884 structures now.

| Collection | Terms | Spectra read | New structures | Verdict |
|---|---|---|---|---|
| 60 more libraries deposited in GNPS (drugs, natural products, lichens, food toxicants, pesticides, bile acids, lipids) | CC0 by default for what is deposited in GNPS; no record states other terms | 207,000 | 23,914 | 47 of them in two optional packages, see below |
| MultiMS2 (Zenodo 17250693 raw CC0, 17417089 MGF under MIT) | free | 43,728 | 1,797, of which 112 are not in GNPS either | link; little is new after GNPS |
| MS-DIAL LC ESI+ and ESI− (Zenodo 10951913) | no record states a licence; it holds MassBank, GNPS, RIKEN, Fiehn and others together | 368,860 | 4,410 and 2,176 | stays external |
| BMDMS-NP (natural products, in the MS-DIAL kit; an import in GNPS) | none found | 227,307 | 1,172 | stays external |
| RIKEN oxidised phospholipids (MS-DIAL kit) | no record states a licence | 386 | 0 | stays external |
| ISDB-LOTUS, LipidBlast | predicted spectra | not read | - | link; never in an experimental search |
| NIST DIMSpec PFAS 1.1.0 (doi:10.18434/mds2-2905) | NIST open licence: free to change and redistribute, with NIST named and the change stated | 351 | 88 (29 confirmed with a standard) | in the default packages, confirmed ESI spectra only (next sections) |
| EMBL-MCF 2.0 (MoNA) | no record states a licence | 533 | 16 | link |
| NIST glycans (MoNA) | no record states a licence; the set comes from the NIST 17 tandem library | 4,358 MS2 (and 947 MS3 and MS4) | 73 | link |

The GNPS libraries are not equal:
- About 40 % of the new structures are products of combinatorial synthesis measured in mixtures (alkylamines, acyl amides and esters). `GNPS-ION-MOBILITY-LIBRARY` was measured in mixtures too, and `MCE-DRUG` holds pseudo-MS2.
- The two PNNL lipid libraries (46,724 spectra) have names and no structure. `GNPS-NIST14-MATCHES` comes from NIST: never.
- About 50,000 of the 207,000 records have a SMILES and no InChI: they need a key made at build time (next section).

Effect on the search. Held out: Athens Univ., LCSB, RIKEN and BGC Munich (9,188 positive and 3,828 negative queries). Keys calculated from the SMILES in every build. "Right" and "wrong": best candidate with a score of 0.7 or more, compound in the library.

| Library (ESI+ / ESI−) | Compound first | Right | Wrong | Search time |
|---|---|---|---|---|
| Today | 6,757 / 2,348 | 4,989 / 1,832 | 237 / 124 | 1 |
| With the GNPS libraries, without mixtures and lipids | 6,707 / 2,384 | 5,114 / 1,865 | 436 / 157 | 1.6 / 1.2 |
| With all 60 | 6,688 / 2,384 | 5,136 / 1,865 | 453 / 157 | 2.5 / 1.3 |

- More compounds are found, but in ESI+ the wrong best candidates almost double. These libraries do not belong in the default packages.
- The owner chose optional packages (#7390): `mzlab-gnps-pos` (55,522 spectra, 11.9 MB) and `mzlab-gnps-neg` (16,655 spectra, 3.2 MB), built by `tools/librerie_gnps.py` from its pinned list of 47 libraries, 30 peaks per spectrum. Mixtures, pseudo-MS2, names without structure and NIST stay out.
- They are `optional`, so no default pick, no «Choose experimental MS² packages» and no «Install from file…» takes them. `caution: "wrong_names"` in the catalogue puts the badge «Higher error rate» on the row, before the download and as long as the package is installed. `LICENSE.txt` names every library with the SHA-256 of its file.
- A library that does not download leaves both packages out of that build; the next build tries again. The default packages do not depend on them.

## NIST DIMSpec, EMBL-MCF and NIST glycans, measured on 24 December 2026 (#7415)
Method and held-out laboratories of the section above. Structures and spectra by polarity ("new" as above; no new structure of DIMSpec or of the glycans is in the MoNA package either):

| Collection | Spectra ESI+ / ESI− | Structures | New | Without a structure |
|---|---|---|---|---|
| DIMSpec, all | 67 / 283 | 32 / 101 | 31 / 57 | 0 |
| DIMSpec, confirmed (levels 1a and 1b) | 16 / 145 | 8 / 63 | 7 / 22 | 0 |
| EMBL-MCF 2.0 | 231 / 302 | 166 / 231 | 4 / 14 | 3 spectra |
| NIST glycans, MS2 | 3,827 / 531 | 87 / 21 | 72 / 21 | 514 spectra |

| Library (ESI+ / ESI−) | Spectra kept of the collection | Compound first | Right | Wrong | Unknown |
|---|---|---|---|---|---|
| Today | - | 6,740 / 2,349 | 4,981 / 1,832 | 236 / 124 | 21 / 6 |
| With DIMSpec, all | 45 / 218 | 6,740 / 2,357 | 4,981 / 1,847 | 236 / 124 | 21 / 6 |
| With DIMSpec, confirmed | 16 / 113 | 6,740 / 2,357 | 4,981 / 1,846 | 236 / 124 | 21 / 6 |
| With EMBL-MCF 2.0 | 142 / 206 | 6,748 / 2,359 | 4,988 / 1,847 | 239 / 129 | 21 / 6 |
| With NIST glycans | 2,195 / 390 | 6,740 / 2,349 | 4,981 / 1,832 | 236 / 124 | 21 / 6 |
| With the three | 2,382 / 814 | 6,748 / 2,367 | 4,988 / 1,862 | 239 / 129 | 21 / 6 |

- "Today" is a new build of the same files: a few queries differ from the table above, because withdrawn records are no longer queries and the packages have changed since.
- **DIMSpec** is a SQLite file of scans, not of library spectra. One spectrum per chromatographic peak: the MS2 scans with at least 10 % of the strongest scan, m/z joined within 0.01 Da, a fragment kept when half of the scans have it. One peak gives nothing. 190 of the 351 spectra are candidates that NIST assigned from fragments or formula (levels 3b and 4), so they are not references. Five confirmed spectra are APCI. The confirmed ones alone give nearly all the gain (1,846 of 1,847).
- **EMBL-MCF 2.0** gives 211 of 533 spectra no InChIKey; for 208 the SMILES gives one. Without these keys the "unknown" best candidates grow to 38 / 31. The wrong ones grow by 3 / 5 because 23 queries now have their compound in the library. The site of MoNA says CC BY 4.0 by default, but the packages take only MoNA records that state their own licence.
- **NIST glycans**: the held-out queries hold no such glycans, so this test says only that they do no harm. The page of NIST on this set (`chemdata.nist.gov`) was not reachable and its terms were not read.
- Files: DIMSpec has the SHA-256 of the catalog. MoNA exports have no version; SHA-256 of the MSP zips read: EMBL-MCF `54aa317a…7b1ae9`, glycans `46be7e58…1323a7`.

## NIST DIMSpec in the default packages
`tools/librerie_dimspec.py` reads the SQLite file (address and SHA-256 of `dimspec-pfas` in `tools/librerie_catalogo.json`) and adds 156 spectra (16 positive, 140 negative) after all the other sources. The builder keeps 16 and 107.
- Only ESI peaks of identification level 1a or 1b. The rule that joins the scans is `consensus`, the one of the measurement above.
- The authors line of each record names NIST and says what mzLab changed and when. The licence asks for both. The same text is in the attribution and in `LICENSE.txt`.
- Held-out queries with these spectra: the row "With DIMSpec, confirmed" above, with the same numbers. Two builds give the same bytes. Download: ESI+ 0.007 MB more, ESI− 0.014 MB more.
- When NIST is not reachable the packages are built without it, with a warning. `ci_pages_lib.py` does not reuse such a bundle.

## Keys from the SMILES
`tools/library_smiles_keys.py` gives an InChIKey to the GNPS records that have a SMILES and no usable key or InChI (6,314 of 14,911 in ESI+, 335 of 2,346 in ESI−). The reader of mzLab makes a key from an InChI only.
- RDKit does it when the packages are built. It is not part of the program. The version is pinned with hashes in `tools/requirements-libraries.txt` and named in the attribution of the package. A new version renews the packages.
- What the source says is never changed. Where a record has both a SMILES and a key or an InChI, the two keys have the same first block in 6,761 of 6,791 records.
- The filtered downloads in the cache are not touched. Without RDKit a local build works and warns. The build stops when RDKit gives another key for a few known structures.
- MassBank has 74 records with only a SMILES. They stay without a key.

Effect, one query at a time (same held-out laboratories, 8,733 positive and 3,497 negative queries with a key, best candidate with a score of 0.7 or more):

| Best candidate before and after | ESI+ | ESI− |
|---|---|---|
| right, still right | 4,888 | 1,830 |
| without a key but right, now right | 104 | 2 |
| without a key but wrong, now wrong with its key | 22 | 0 |
| without a key but right, now below the limit or behind another compound | 3 | 0 |
| wrong, still wrong | 300 | 240 |

- Wrong candidates do not grow: the counter goes from 300 to 323 because 22 candidates that were wrong before can now be recognised, and one is new. With a key the builder sees the near-repeats of one compound (1,084 spectra fewer in `mzlab-pos`, 2 in `mzlab-neg`), and the spectrum that stays can be a little less similar to a query. That explains the three losses.
- The download does not grow: ESI+ 23.98 to 23.91 MB before compression, ESI− 11.15 to 11.16 MB.

## Completed MassBank records
`tools/librerie_recupero.py` adds 5,319 ESI MS2 records (2,993 positive, 2,326 negative) to `mzlab-pos` and `mzlab-neg`, after the other sources. The builder keeps 3,623 of them (1,893 and 1,730): the others repeat spectra that are already there.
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
