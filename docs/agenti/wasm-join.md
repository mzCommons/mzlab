# Fewer, larger `.wasm` modules (WASM-JOIN, #7454, 23 Dec 2026)
The question: 89 lazy modules beside the engine, or fewer that hold more functions each. Measured on the published site of the day and on trial unions of one commit. The caps and the rules are in `wasm-caps.md`.

## What was measured
- **Parallel or one file.** Chromium, HTTP/2, a proxy with a shared rate; 29 light modules, fetch + SHA-256 + compile, ms:

  | Network | 29 files in parallel | one file of the same bytes | 29 files in a row | the joined module |
  |---|---|---|---|---|
  | 100 Mbps, 20 ms | 332 | 334 | 996 | 122 |
  | 20 Mbps, 40 ms | 1,054 | 1,066 | 2,299 | 351 |
  | 4 Mbps, 100 ms | 5,148 | 5,161 | 8,086 | 1,596 |

  Parallel files are not faster than one file: they share the same line. A joined module wins because the common code (serde, the mzML index, the readers' types) is in it once, not 29 times.
- **Compile** does not decide: 1 to 5 ms for a small module, 7 ms for the joined one of 1.7 MB (19 ms with the CPU slowed 6 times).
- **Trial unions**, raw / gzip -9 B, separate -> joined:

  | Group | Modules | Separate | Joined |
  |---|---|---|---|
  | reading of a scan or trace (`raw*`, `specpeak`, `manions`) | 10 | 2,247,316 / 1,101,092 | 916,015 / 403,729 |
  | short text (`textread`, `search`, `calc`, `ion`, `cmdfuzzy`, `reflist`, `rolewords`, `samplepair`, `sequence`) | 9 | 1,649,891 / 822,216 | 638,057 / 276,296 |
  | method and file (`filemethod`, `methodview`, `ionfacts`, `agilentm`, `functions`, `estimate`) | 6 | 626,610 / 321,167 | 322,939 / 140,489 |
  | MSn (`msngrafo`, `msnfigura`, `msnregole`) | 3 | 1,192,679 / 541,690 | 972,938 / 418,961 |
  | molecule (`molkit`, `parentcard`, `grafo`, `msnregole`) | 4 | 1,465,452 / 705,375 | 848,134 / 383,417 |
  | steps of Flow on tables | 10 | 2,953,875 / 1,411,852 | 1,461,152 / 645,746 |
  | Bruker readers (`bruker`, `brukerbaf`, `brukerflex`, `brukeryep`; separate without `brukeryep`) | 4 | 1,276,967 / 589,362 | 722,786 / 314,911 |
  | open formats (`aperti`, `mzxml`, `andi`, `hdf5`, `mzpeak`) | 5 | 2,656,042 / 1,240,648 | 908,342 / 410,104 |
  | `flowcal`, `flowkin` | 2 | 375,042 / 183,559 | 281,152 / 132,212 |
- **All the modules** beside the engine: 89 -> 52 with the readers of Thermo and SCIEX, the scan and trace, short text, method, MSn and Flow groups joined. Raw 31.5 -> 25.7 MB, gzip 14.8 -> 11.8 MB, zstd packs of the offline copy 7.9 -> 6.9 MB.

## Thermo and SCIEX readers (WASM-JOIN-READERS)
`thermo-cold`, `sciex-cold` and `sciexmetodo` repeated the reader to keep the conversion to mzML and the method text out of the first download. Now each maker has one module.
- Sizes: `lettori-thermo` 734,553 + 856,470 -> 857,945 B (gzip 327,218 + 383,943 -> 384,428 B); 876,892 B (393,239) with the device logs of RAW-MULTI-DETECTOR. `lettori-sciex` 531,747 + 581,002 + 190,474 -> 610,359 B (gzip 250,584 + 275,500 + 97,653 -> 288,550 B); 614,478 B (288,776) with it. Packs of the whole site 9.65 -> 9.44 MB.
- Same answers on 31 private Thermo files and 51 SCIEX files: index, scans, traces, method, header, mzML in profile and centroid.
- The first open downloads 57 kB more (Thermo) or 38 kB more (SCIEX), and nothing at the first conversion or Method view.
- Two workers asked for the reader at the same moment and each downloaded it. `sw.js` now shares one download (`unaVez`).
- Open of one Thermo file of about 10 MB on a first visit, Chromium, median of 9 (5 on the slowest line), before -> after: 100 Mbps 1,021 -> 1,020 ms, 20 Mbps 1,552 -> 1,453 ms, 4 Mbps 5,445 -> 5,048 ms. The runs spread by up to 45 % around the median, so read it as "not slower". On the slow line, without the shared download, the joined module was slower (4,139 -> 4,940 ms, median of 4).

## Reads of a raw file (WASM-JOIN-RAW)
Eleven modules opened the same `.mzidx` with the same code, one route each. Now `raw` (`mzlab-raw-wasm`) holds the twelve routes, the profile of a series with its figure and the ion scale of the integrations table.
- Size: 2,402,750 -> 704,420 B, gzip 1,174,106 -> 325,476 B. By step: joined 814,865 B, two codegen units 776,310 B, `mzlab-core` at `s` too 704,420 B.
- Same answers on 48 private files, 12,528 requests over ten routes and three polarities, the refusals too.
- Same time per request, each route alone within 5 % (one process, Node). Routes called in turn share one held index: `raw info`, `raw ms2`, the checks and the ions of a spectrum take 25-45 % less, `raw xic` and `raw isotopes` 20 % more.
- The first use downloads 325 kB instead of 54 to 156 kB: about 0.4 s more at 4 Mbps, 20 ms at 100 Mbps. From the third or fourth function on, the total is lower.

## Flow steps on tables (WASM-JOIN-FLOW)
Eleven modules of `mzlab-feat-wasm` repeated the same table, statistics and serde code, one step or report each. Now `flowtab` holds them all: `flowtab`, `flowstat`, `flowcompare`, `flowkinclass`, `flowpillars`, `flowtrend`, `flowpkg`, `flowreports`, `flowemerging`, `quanttargets` and `quantions`. The ion scale of the quant targets is no longer a build feature (`ions` is gone, and with it the error `err.quant.targets.noIonBuild`). `flowkin` moved into `flowcal`.
- Size: 3,088,021 -> 1,489,196 B, gzip 1,465,224 -> 656,966 B. `flowcal` + `flowkin`: 379 kB -> 281,097 B, gzip 132,192 B. Tried: two codegen units 1,479,689 B (same gzip), `mzlab-core` at `s` (bigger), `@estesi` 1,468,157 B (bigger gzip). One unit and `@motore` stay.
- The JS keeps its old keys: `feat-worker.js` loads one instance per file (`alias` of the keys that name the same `wasmUrl`), so the callers did not change.
- Same answers: the parity tests of every joined step (wasm = native, 139 tests) and four Flow end-to-end tests (`e2e_flow_web_stat`, `_web_quant`, `_quant_targets`, `_button_reports`) pass on the joined module. Not run: the old-against-new comparison on private files.
- First use, timed (Chromium, fetch + SHA-256 + compile, gzip -9, median of 9, modules built the same way before and after), ms, before -> after:

  | First use | 100 Mbps | 20 Mbps | 4 Mbps |
  |---|---|---|---|
  | one table step (`flowtab` alone) | 67 -> 124 | 182 -> 373 | 675 -> 1,447 |
  | one report (`flowreports` alone) | 47 -> 124 | 113 -> 372 | 390 -> 1,445 |
  | a run of five steps (tab, stat, compare, trend, targets) | 252 -> 125 | 635 -> 372 | 2,243 -> 1,444 |

  A single step is 0.2 s slower at 20 Mbps and 0.8 to 1.1 s at 4 Mbps; from the third step on the joined module is faster, and a Flow batch asks for several steps and reports. The module is lazy: nothing changes at start-up or when a file opens. Kept as one module, not split into a common and a rare half, because the steps used together are the common case.
