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
- Two workers ask for the reader at the same moment and each downloads it. The times below have a service worker that shares one download (WASM-ONE-DOWNLOAD, a change of its own).
- Open of one Thermo file of about 10 MB on a first visit, Chromium, median of 9 (5 on the slowest line), before -> after: 100 Mbps 1,021 -> 1,020 ms, 20 Mbps 1,552 -> 1,453 ms, 4 Mbps 5,445 -> 5,048 ms. The runs spread by up to 45 % around the median, so read it as "not slower". On the slow line, without the shared download, the joined module was slower (4,139 -> 4,940 ms, median of 4).

## Reads of a raw file (WASM-JOIN-RAW)
Eleven modules opened the same `.mzidx` with the same code, one route each. Now `raw` (`mzlab-raw-wasm`) holds the twelve routes, the profile of a series with its figure and the ion scale of the integrations table.
- Size: 2,487,280 -> 720,870 B, gzip 1,216,456 -> 333,284 B. Two codegen units take 5 % off the joined module, `mzlab-core` at `s` 9 % more.
- Same answers on 48 private files, 12,528 requests over ten routes and three polarities, the refusals too.
- Same time per request, each route alone within 5 % (one process, Node). Routes called in turn share one held index: `raw info`, `raw ms2`, the checks and the ions of a spectrum take 25-45 % less, `raw xic` and `raw isotopes` 20 % more.
- The first use downloads 333 kB instead of 54 to 164 kB: about 0.4 s more at 4 Mbps, 20 ms at 100 Mbps. From the third or fourth function on, the total is lower.

## Open formats (WASM-JOIN-OPEN)
Five modules repeated the mzML reader and the writer of the indexed mzML. Now `aperti` reads mzML with numpress or zstd, gzip mzML, mzXML, mzData, netCDF, mzMLb, mz5 and mzPeak. The zstd decoder stays apart: few files need it.
- Size: 2,663,133 -> 887,018 B, gzip 1,238,424 -> 405,840 B (`mzlab-core` at `s` takes 4 % off).
- Same answers on 45 files (33 of the open formats, private and synthetic, and 12 plain mzML), whole and cut at 60 %: 1,948 answers, 615 of them refusals. Open and conversion to mzML take the same time, within the spread of the runs.
- The first file downloads 400 kB instead of 162 to 326 kB: at most 0.5 s more at 4 Mbps, 20 ms at 100 Mbps. A second format downloads nothing.

## Bruker readers (WASM-JOIN-BRUKER)
One module reads every Bruker run: timsTOF, the older Q-TOF and FT-ICR (`analysis.baf`), the ion traps (`analysis.yep`) and the flex series. It reads the `.uimf` runs of PNNL too: they need the same SQLite reader, so they add 65,034 B (24,020 gzip) instead of a module of 385,953 B (177,548). The `.t2d` spectra of the SCIEX TOF/TOFs are here for the same reason: they need the inflate and the precursor writer, which `sciex` does not have (+49,448 B there, +11,651 B here).
- Size of the five modules: 2,035,757 -> 787,047 B, gzip 939,623 -> 338,121 B. `mzlab-core` at `s` takes 4 % off but converts timsTOF runs about 5 % slower, so it stays as it was.
- Same answers on 12 runs and 11 synthetic ones (UIMF only synthetic), whole and cut at 60 %: 1,240 answers, 523 of them refusals. Same time, within the spread of the runs.
- A timsTOF run downloads 101 kB more (gzip) at its first open: about 0.2 s at 4 Mbps.

## Routes that read a short text or names (WASM-JOIN-TEXT)
`search`, `calc`, `ion`, `cmdfuzzy`, `textread`, `reflist`, `rolewords`, `samplepair` and `sequence` are one module, `search`. No caller of the page changed its requests.
- The search box had three builds of the same route: a light one that handed a calculation to `calc` and a SMILES to `ion`. Now there is one route, the one of the CLI and the app, and no hand-over.
- Sizes (local builds of one commit): 1,648,171 -> 576,888 B, gzip 817,269 -> 260,031 B.
- Same answers on 13,861 requests: every text of the tests of the search box, the reader and the commands, in six contexts, the lists, the sample names and invented `.sld` bytes.
- Fetch, SHA-256 and compile, Chromium with a limited line, median of 9, ms:

  | Network | `search` alone, before | then `calc` | all nine, one after the other | joined |
  |---|---|---|---|---|
  | 100 Mbps, 20 ms | 41 | 81 | 325 | 60 |
  | 20 Mbps, 40 ms | 100 | 200 | 771 | 164 |
  | 4 Mbps, 100 ms | 357 | 705 | 2,596 | 631 |

  The first search waits longer (64 ms at 20 Mbps, 274 ms at 4 Mbps). Everything after it waits for nothing.
- Levels of `mzlab-core`, two codegen units, bytes / gzip: `3` 576,888 / 260,031, `s` 525,394 / 241,277, `z` 440,942 / 211,343. In Node 1,000 sample names take 30 ms at `3`, 38 at `s`, 68 at `z` (one unit); 3,000 reference ions 9, 12 and 21 ms. `3` is kept. One codegen unit at `3` gives 607,499 B.

## Routes on the method of a file (WASM-JOIN-METHOD)
`filemethod`, `methodview`, `ionfacts`, `agilentm`, `functions` and `estimate` are one module, `filemethod`. `file_method` gives the whole document; before, `methodview` added its views with a second call.
- Sizes (local builds of one commit): 634,140 -> 302,345 B, gzip 322,731 -> 136,110 B.
- Same answers as `mzlab-cli` in the tests of each route (`test_file_method_wasm.py`, `test_ion_facts_wasm.py`, `test_agilent_m_wasm.py`, `test_functions_wasm.py`; `parity_estimate.rs`).
- Fetch, SHA-256 and compile, Chromium with a limited line, median of 9, ms:

  | Network | Method window, before | one Agilent `.m`, before | all six, one after the other | joined |
  |---|---|---|---|---|
  | 100 Mbps, 20 ms | 60 | 34 | 183 | 42 |
  | 20 Mbps, 40 ms | 128 | 79 | 404 | 105 |
  | 4 Mbps, 100 ms | 400 | 269 | 1,269 | 381 |
- Levels of `mzlab-core`: `3` 318,422 B with one codegen unit and 302,345 B with two; `s` 279,088 and `z` 249,116 B with one. `3` with two units is kept, as in `search`.

### The loaded methods out of the engine (WASM-ENGINE-CAP, #7783, 24 Dec 2026)
- The engine on main was 2,309,038 B, over its tolerance (2,305,800). No single change did it: it grew in small steps.
- What moved: the readers of `.dam` (OLE2, Analyst streams), Waters `.EXP` and Shimadzu `.lcm`, the check of a method against a run, the gradients. Only a session with a loaded method needs them. They are now in `filemethod` (`Labs`, `gradient_make`).
- Engine 2,309,038 -> 2,122,101 B (gzip 1,014,356 -> 937,986), 74 kB under its cap. `filemethod` 302,345 -> 477,244 B (gzip 136,110 -> 209,299).
- `Engine.item_method` gives the whole `/api/method` answer of a session without methods, so the module is asked for these routes only when a method is loaded. The name check of the scan list (`/api/filemethod`) fetches the same module after a file opens: the total bytes of such a visit do not change (-76 kB gzip before the first file, +73 kB after).
- Next candidates, by retained size before `wasm-opt`: `engine_origin` (107 kB), `engine_map_route` (66 kB), `engine_prepare_upload` (40 kB).

## Molecules and MSn (WASM-JOIN-MOLECULE)
Six modules on `mzlab_feat::chem` are now two: `molkit` (with `grafo` and `parentcard`) and `msngrafo` (with `msnregole` and `msnfigura`).
- Sizes, raw / gzip -9 B: `molkit` 1,298,202 / 620,403 -> 786,489 / 363,807; `msngrafo` 1,170,039 / 532,433 -> 920,073 / 408,264. With main of 23 Dec evening they are 786,902 / 363,979 and 940,414 / 412,247.
- Trial unions that decided the groups:

  | Union | Raw | gzip -9 |
  |---|---|---|
  | `molkit`, `grafo`, `parentcard` | 787,076 | 364,096 |
  | the same and `msnregole` | 846,615 | 382,796 |
  | the same and `msnfigura` | 949,090 | 429,385 |
  | `msngrafo`, `msnfigura` | 940,561 | 405,953 |
  | the same and `msnregole` | 971,984 | 418,279 |
  | all six | 1,524,334 | 664,750 |

  `msnregole` costs 12 kB (gzip) with the graph and 19 kB with the molecules, and only a graph asks for it: it was a second download after `msngrafo`.
  `msnfigura` draws the graph that `msngrafo` has just made. With the molecules every drawing would pay 65 kB more. All six in one: 665 kB instead of 364 for who only draws.
- `mzlab-core` at `s`: -3.5 % on `msngrafo` but the graph of a real infusion takes 12 % longer, -1 % on `molkit`: not used. Two codegen units: -5 % on `msngrafo` (kept), nothing on `molkit`.
- Same answers, old modules against the joined ones: 13,351 requests over 27 functions of `molkit` (300 structures and the fixtures), 443 over the graph, its exports, library, rules and figure (one real infusion, four synthetic runs), the refusals too. Same time for each function.
- Download, SHA-256 and compile, median of 9, ms:

  | Network | Draw: `grafo` + `molkit` | joined | graph with rules: `msngrafo`, then `msnregole` | joined | parent card alone | joined |
  |---|---|---|---|---|---|---|
  | 100 Mbps | 64 | 62 | 87 | 67 | 45 | 62 |
  | 20 Mbps | 216 | 194 | 246 | 214 | 128 | 194 |
  | 4 Mbps | 944 | 834 | 984 | 931 | 512 | 834 |

  The Card button and `msn.figure` without a graph before them download 408 kB instead of 147 (0.5 s more at 4 Mbps), once.
- A trap leaves an instance broken, and now more functions share one. In the workers the supervisor already starts a new one; on the page `draw-kit.js` does (`tests/test_draw_kit.py`).

## Flow steps on tables (WASM-JOIN-FLOW)
Eleven modules of `mzlab-feat-wasm` repeated the same table, statistics and serde code, one step or report each. Now `flowtab` holds them all: `flowtab`, `flowstat`, `flowcompare`, `flowkinclass`, `flowpillars`, `flowtrend`, `flowpkg`, `flowmethods`, `flowscheme`, `flowreports`, `flowemerging`, `quanttargets` and `quantions`. The ion scale of the quant targets is no longer a build feature (`ions` is gone, and with it the error `err.quant.targets.noIonBuild`). `flowkin` moved into `flowcal`.
- Size: 3,394,495 -> 1,578,542 B, gzip 696,889 B. (`flowmethods` and `flowscheme`, new on main on 24 Dec, joined on the last merge: +79,593 B raw, +34,309 B gzip over the eleven alone, 1,498,949 / 662,580 B; separate they were 306,474 B. The first-use times below were measured with the eleven, 5 % fewer bytes.) `flowcal` + `flowkin`: 379 kB -> 286,108 B, gzip 134,196 B. Tried: two codegen units 1,479,689 B (same gzip), `mzlab-core` at `s` (bigger), `@estesi` 1,468,157 B (bigger gzip). One unit and `@motore` stay.
- The JS keeps its old keys: `feat-worker.js` loads one instance per file (`alias` of the keys that name the same `wasmUrl`), so the callers did not change.
- Same answers: the parity tests of every joined step (wasm = native, 139 tests) and four Flow end-to-end tests (`e2e_flow_web_stat`, `_web_quant`, `_quant_targets`, `_button_reports`) pass on the joined module. Not run: the old-against-new comparison on private files.
- First use, timed (Chromium, fetch + SHA-256 + compile, gzip -9, median of 9, modules built the same way before and after), ms, before -> after:

  | First use | 100 Mbps | 20 Mbps | 4 Mbps |
  |---|---|---|---|
  | one table step (`flowtab` alone) | 67 -> 124 | 182 -> 373 | 675 -> 1,447 |
  | one report (`flowreports` alone) | 47 -> 124 | 113 -> 372 | 390 -> 1,445 |
  | a run of five steps (tab, stat, compare, trend, targets) | 252 -> 125 | 635 -> 372 | 2,243 -> 1,444 |

  A single step is 0.2 s slower at 20 Mbps and 0.8 to 1.1 s at 4 Mbps; from the third step on the joined module is faster, and a Flow batch asks for several steps and reports. The module is lazy: nothing changes at start-up or when a file opens. Kept as one module, not split into a common and a rare half, because the steps used together are the common case.

## The small modules (WASM-JOIN-2 = #8310)
45 files become 30. The old manifest keys stay and name the joined file; `feat-manifesto.js` and `36_feature_qc.js` start one instance per file, so the callers did not change. Sizes, raw / gzip -9 B; apart = the site published from main of 25 December (5036f438), joined = local builds on the next commit:

| Joined | Apart (gzip sum) | Joined | Most used one alone (gzip) |
|---|---|---|---|
| `hr` + `untargeted` + `formula` | 1,289,375 | 1,908,856 / 876,289 | 822,313 |
| `table` + `slots` + `import` | 721,227 | 1,059,225 / 477,053 | 389,576 |
| `raw` + `mobility` + `ticfondo` + `dad` | 640,287 | 1,019,805 / 469,853 | 351,780 |
| `isofit` + `specdeconv` + `ms2annot` + `querychk` = `spectrum` | 284,786 | 274,193 / 134,315 | 101,696 |
| `attributio-all` + `normative` | 768,495 | 1,539,818 / 688,993 | 666,711 |
| `flowplan` + `flowtp` | 327,018 | 361,649 / 175,843 | 151,196 |
| `lettori-sciex` + `lettori-wiffwrite` | 427,604 | 700,039 / 328,307 | 312,570 |
| `pack` + `zip` | 98,972 | 158,680 / 79,639 | 62,698 |
| `figure` + `cascadefig` | 92,330 | 123,682 / 62,400 | 54,461 |

- Modules of the first visit (packs, engine and the ones fetched by themselves): 7,131,854 -> 6,619,307 B. Whole first visit with the offline copy, 20 Mbit/s and 40 ms, two runs each with the same bytes: 15.0 -> 14.3 MB, complete after 12.0 -> 11.3 s. The page is ready after 1.38 -> 1.32 s (median of 5). The page fetched `flowplan` and `flowtp` at every first visit; now one file.
- Levels: `mzlab-core` at `s` in all of `raw`, as before for `raw` and `mobility`; two codegen units for `raw`, `spectrum` and `pack`. `table` and `figure` stay at one: two save under 1 %.
- Tried and left apart:
  - `flowcal` into `flowtab`: 1,733,648 / 764,634 B; a curve would wait for the whole table engine.
  - `finder-lr` into `hr`: 2,335,512 / 1,066,892 B, 191 kB more gzip for every high-resolution user.
  - `spectrum` into `librerie`: 909,249 / 412,686 B for one isotope fit.
  - `lettori-waters` + `lettori-shimadzu` (558,041 / 259,415 B), and `agilent` with them (895,125 / 412,333 B): each laboratory would pay for the files of other makers.
  - `lettori-aperti` + `zstd`: 16 kB saved. `normative` into `table`: 35 kB more than into `attributio-all`.
  - zstd level 22 instead of 19: 6 kB on the packs. The parts of each `.wasm` in streams of their own: 3 %.
- The regulatory lists are published once, as pieces, and the offline fill leaves them to `prepare()` (`normative.md`).
