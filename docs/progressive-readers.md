# First view while a measurement loads

This is a routing matrix for a fresh import. It describes **possible early data**, not a measured latency or a claim that every instrument variant opens. A cached index can bypass preview entirely. For tested datasets see [reader coverage](reader-coverage.md).

## Which data can reach the first view?

Each code covers the TIC and an individual scan **before the final index is ready**. On the Thermo **H** route, a warm reader can answer a physical parent request with the verified adjacent dependent MS² in `early_scan/1`. The response includes `parent`, `parentSource` and `prec`. Older modules and ambiguous cases must wait for the full index. A scan number, level, polarity, time and ID alone do not establish parentage. Keep automatic MS² empty until the engine supplies the parent link. Final DDA panels use the indexed acquisition data.

- **H** — Thermo scan head. TIC first, then a scan when available. The browser fast path uses sample zero without centroid conversion. A head miss can fall back to a reader. Desktop reads the head for sample zero and serves scans through the native reader.
- **T** — mzML scan table. TIC only. A scan table cannot supply the spectrum arrays through the native sample request.
- **R** — desktop native sample. TIC from the opened reader's scan index. A requested scan can follow through `natscan` if the sample is still available. Opening the reader itself can dominate latency.
- **I** — wait for indexing. No dedicated early TIC or scan for this browser reader. If an import is converted to ordinary mzML first, **T** applies to the converted file only.
- **–** — no scan preview on this route. Includes methods and unsupported containers.

Ordinary mzML takes **T** on both platforms outside the modular registry. A SCIEX .dam is a method and takes **–**. The table covers the union of build features in `crates/mzlab-lettori/src/lib.rs`. Desktop **R** describes the native sample route only. Any reader that hands over plain mzML instead uses **T**.

| Reader ID | Family | Web | Desktop | Input and limits |
|---|---|---|---|---|
| thermo-raw | thermo | H | H | Thermo .raw file. Do not select this route from a Waters folder name. |
| thermo-meth | thermo | – | – | .meth instrument method, no spectra. |
| sciex-wiff | sciex | I | R | .wiff with its matching .wiff.scan when required. Keep sample indices distinct. |
| agilent-d | agilent | I | R | Agilent .d. Check acquisition members and available scans. |
| bruker-tdf | bruker | I | R | .d with analysis.tdf and analysis.tdf_bin. Frame time alone cannot identify a child. |
| bruker-tsf | bruker | I | R | .d with analysis.tsf and analysis.tsf_bin. Preserve the frame identity. |
| waters-raw | waters | I | R | MassLynx .raw folder. Separate functions, lock mass and MSE windows. |
| shimadzu | shimadzu | I | R | .qgd or supported .lcd scans. MRM chromatograms have no survey spectrum. Q-TOF QTFL is refused. |
| andi-ms | andi | I | R | .cdf or .nc. ANDI chromatography can contain only an analog trace. |
| mzml-numpress | aperti | I | R | MS-Numpress arrays need decoding. |
| mzml-xml | aperti | I | R | .xml with mzML root. Identify by content. |
| mzml-enc | aperti | I | R | Transcode supported UTF-16 or Latin encodings before reading. |
| mzml-gz | aperti | T | R | .mzML.gz streamed to plain mzML in browser storage. The in-memory module fallback uses I. |
| mzxml-gz | aperti | I | R | .mzXML.gz streamed to mzXML on web. The gzip reader entry itself is native. |
| mzml-wrapped | native | – | R | .mzML.bz2, single-entry .mzML.zip or .mzML.gz.gz with native wrapped support. |
| mzxml | aperti | I | R | .mzXML scanning data. Preserve SRM channels separately. |
| mzdata | aperti | I | R | .mzData or .xml with an mzData root. |
| mzmlb | hdf5 | I | R | .mzMLb with external arrays in HDF5. |
| mz5 | hdf5 | I | R | .mz5 HDF5 tables. |
| mzpeak | mzpeak | I | R | .mzPeak archive or folder with its index. |

Recognised names without a reader in `mzlab/web/formati-noti.js` include .wiff2, .baf, .yep, .lcdx, .peg and .smp. Keep the refusal rather than attempting a partial chart. The Zstandard decoder is a codec, not a separate acquisition.

## Routing evidence

- Browser **H** starts at `mzlab/web/rust-nativo.js` and `tic-nativo.js` on a matching member. `idx-worker.js` serves warm, first and fallback requests. `rust-worker.js` sends `natscan` to that live native job. A reader's ability to decode spectra after opening does not imply a browser preview.
- Browser **T** uses `idx-aiuti.js` from `idx-worker.js` or `una-passata.js`. See also `rust-worker.js` for precomputed tables and `gz-flusso.js` for gzip routing. Without MS¹ the table retains other levels. Do not label those traces MS¹. The existing preview requires more than one time point. Check for missing declared intensities before choosing an apex. A zero placeholder cannot establish a maximum.
- Desktop **T** uses `crates/mzlab-desktop/src/idxbuild.rs`. **R** uses `idxbuild_nat.rs` and `early.rs`. Check the payload in `crates/mzlab-core/src/early_scan.rs` before enabling any new child association.

## Acceptance checks for each new early route

Run `python3 tests/test_progressive_readers.py` for registry parity and the browser scan-table contract. This checks source coverage and synthetic inputs only. For file-level evidence use the reader fixtures in `crates/mzlab-lettori/tests` and the paused-index pattern in `tests_e2e/e2e_tic_provvisorio.py` and `tests_e2e/e2e_scan_provvisorio.py`.

1. Hold the final index. Record reader ID, platform, sample, polarity, acquisition, first real trace and first readable scan. Verify time, intensity, scan identity and points against the released index. Include missing TIC, tied times, mixed polarity, single scan and MS²-only cases.
2. Require an explicit parent reference for automatic DDA children. Keep DIA, PRM, transition-only and analog views distinct. A match by time or precursor mass is insufficient.
3. Select a different scan, zoom, switch files and cancel during the hold. Release delayed responses in reverse order. No stale panel may reappear. Preserve the user's selection, axes and panel identities across adoption.
4. Distinguish an unknown total from zero progress. Preserve the last measured value across queue changes and verify that an empty import is never presented as a successful read.
5. Record cold and warm timings separately, alongside bytes read, peak memory and time to the complete index. A second full read is a regression to investigate even when the first chart appears sooner.
