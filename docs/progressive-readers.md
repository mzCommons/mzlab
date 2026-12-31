# First view while a measurement loads

This table shows which data can reach the screen before the index of a new file is ready. A cached index can bypass preview entirely. For tested datasets see [reader coverage](reader-coverage.md).

## Which data can reach the first view?

Each code covers the TIC and an individual scan **before the final index is ready**. On the Thermo **H** route, a warm reader can answer a physical parent request with the verified adjacent dependent MS² in `early_scan/1`. On **T** the parent column of the scan table answers it, in a file whose MS² are all tied to a survey (DDA, or DIA windows under each survey). The response includes `parent`, `parentSource` and `prec`. Older modules and ambiguous cases must wait for the full index. A scan number, level, polarity, time and ID alone do not establish parentage. Keep automatic MS² empty until the engine supplies the parent link. Final DDA panels use the indexed acquisition data.

- **H** — Thermo scan head. TIC first, then a scan when available. The browser fast path uses sample zero without centroid conversion. A head miss can fall back to a reader. Desktop reads the head for sample zero and serves scans through the native reader.
- **T** — mzML scan table. Both platforms can show the TIC, then any MS¹ of it and its MS², read from the byte range the table names. In the browser the worker preparing its own table reads the MS¹ at the apex and its first MS² with the TIC. A supplied table, an older engine or an unsupported scan leaves the TIC alone.
- **R** — desktop native sample. TIC from the opened reader's scan index. A requested scan can follow through `natscan` if the sample is still available. Opening the reader itself can dominate latency.
- **N** — browser native index builder. A reader that exposes valid MS¹ totals can supply a TIC and later one survey during the scan pass. Otherwise wait for the index.
- **–** — no scan preview on this route. Includes methods and unsupported containers.

Ordinary mzML takes **T** on both platforms outside the modular registry. A SCIEX .dam is a method and takes **–**. The table covers the union of build features in `crates/mzlab-lettori/src/lib.rs`. Desktop **R** describes the native sample route only. Any reader that hands over plain mzML instead uses **T**. The codes apply after a format has been recognised and its reader has opened. MGF is a spectral library input (`ident-catalogo.js`), outside the acquisition registry.

Fixture names refer to `crates/mzlab-lettori/tests`. The `core/` prefix denotes `crates/mzlab-core/src`. A fixture tests the reader or its rejection path; early delivery is tested separately. For ordinary mzML see `tests/test_mzml_first.py`.

| Reader ID | Family | Web | Desktop | Input and limits | Fixture |
|---|---|---|---|---|---|
| thermo-raw | thermo | H | H | Thermo .raw file. Do not select this route from a Waters folder name. | `thermo_parent_lookup.rs` |
| thermo-meth | thermo | – | – | .meth instrument method, no spectra. | `core/methreader_tests.rs` |
| thermo-isodat | traces | N | R | .dxf, .cf, .did, .caf or .scn of an isotope-ratio instrument. Traces of the collectors, no spectra. | `isodat.rs` |
| thermo-element | thermo | N | R | .dat of an ELEMENT ICP-MS. One trace for each mass and detector, no spectra. | `element.rs` |
| sciex-wiff | sciex | N | R | .wiff with its matching .wiff.scan when required. Keep sample indices distinct. | `sciex_isolation.rs` |
| sciex-t2d | bruker | N | R | .t2d spectrum of a TOF/TOF. One file is one spectrum, with no time. | `t2d.rs` |
| agilent-d | agilent | N | R | Agilent .d. Check acquisition members and available scans. | `external_parity_agilent.rs` |
| bruker-tdf | bruker | N | R | .d with analysis.tdf and analysis.tdf_bin. Frame time alone cannot identify a child. | `bruker_without_tic.rs` |
| bruker-tsf | bruker | N | R | .d with analysis.tsf and analysis.tsf_bin. Preserve the frame identity. | `robustness_bruker_keys.rs` |
| bruker-minitdf | bruker | N | R | Folder with `.ms2spectrum.parquet` or `.msframe.parquet` and its `.bin`. Ids name the frame or the precursor. | `bruker_minitdf.rs` |
| bruker-baf | bruker | N | R | .d with analysis.baf (Q-TOF before timsTOF, FT-ICR). | `bruker_baf.rs` |
| bruker-flex | bruker | N | R | Folder of MALDI spots, fid with acqus. The spots are not one run in time. | `bruker_flex.rs` |
| bruker-mcf | bruker | N | R | .d of an FT-ICR image with .mcf containers and no analysis.baf. The index has the totals. | `bruker_mcf.rs` |
| bruker-yep | bruker | N | R | .d folder with analysis.yep (ion traps). | `bruker_yep.rs` |
| waters-uep | misc | N | R | Waters UNIFI .uep package, one sample for each injection. The rows of the scans hold the totals, so the trace needs no spectrum. | `uep.rs` |
| leco | misc | N | R | LECO .peg and .smp. The older ones are a matrix kept by mass: the trace needs one pass over it; the newer ones have a table with the totals. | `leco.rs` |
| varian-xms | bruker | N | R | .xms run of a triple quadrupole. Transitions are chromatograms, not scans. | `xms.rs` |
| varian-sms | bruker | N | R | .sms run of an ion trap: every scan is a centroid MS1 spectrum. | `sms.rs` |
| iontof | misc | N | R | .itm, .ita, .itmx, .itax of SIMS instruments. One scan over the surface is one spectrum. | `iontof.rs` |
| leap-rhit | misc | N | R | .RHIT hits of an atom probe: the mass spectrum its program left in the file. | `rare.rs` |
| atomprobe | misc | N | R | .epos, .pos ions of an atom probe, no time. A spectrum is a histogram of a group of ions. | `rare.rs` |
| trift | misc | N | R | .raw of a TRIFT (TOF-SIMS). One pass over the surface is one spectrum. | `rare.rs` |
| mibi | misc | N | R | .bin of a MIBIscope. One row of the image is one spectrum. | `rare.rs` |
| imc-mcd | misc | N | R | .mcd of an imaging mass cytometer. A region is a sample, a pixel a spectrum. | `rare.rs` |
| cameca | misc | N | R | .im of a NanoSIMS, no time. One plane is one spectrum. | `rare.rs` |
| quadstar | misc | N | R | .sac scans of a gas analyser. | `rare.rs` |
| advion-datx | misc | N | R | .datx of the expression CMS. The packed profiles are unpacked one at a time. | `advion.rs` |
| agilent-icp | misc | N | R | .icp of the ICP-MS ChemStation, alone or in its .d. A trace for each mass, or a few spectra. | `icpchem.rs` |
| nu-tof | misc | N | R | Folder with integrated.index. Peak areas, one spectrum for some acquisitions. | `rare.rs` |
| shrimp | misc | N | R | .op or .xml. A spot is a sample with traces alone, no spectra. | `rare.rs` |
| bruker-lc | bruker | N | R | .unt or .u2 of HyStar without mass data. Traces and UV matrix, no scans. | `traces_only.rs` |
| agilent-dx | agilent | N | R | .dx of OpenLab, with the .MSScan.bin and .MSPeak.bin beside it when it has mass spectra. | `traces_only.rs` |
| empower-arw | traces | N | R | .arw text of Empower. One trace or a UV matrix, no scans. | `traces_only.rs` |
| chromeleon-cmbx | thermo | N | R | .cmbx backup. One sample for each injection, with the scans of its Thermo .raw when it holds one. | `chromeleon.rs` |
| clarity-prm | traces | N | R | .prm of Clarity. Traces and a UV matrix, no scans. | `traces_only.rs` |
| ezchrom | thermo | N | R | .dat of EZChrom Elite and its .asc text. Traces, no scans. | `traces_only.rs` |
| unicorn | traces | N | R | .res and exported .zip of UNICORN. One sample for each chromatogram, no scans. | `traces_only.rs` |
| uimf | bruker | N | R | .uimf ion mobility run. One frame is one spectrum. | `uimf.rs` |
| waters-raw | waters | N | R | MassLynx .raw folder. Separate functions, lock mass and MSE windows. | `waters_synthetic.rs` |
| shimadzu | shimadzu | N | R | .qgd or .lcd scans, Q-TOF included (QTFL). MRM chromatograms have no survey spectrum. | `shimadzu_synthetic.rs` |
| andi-ms | aperti | N | R | .cdf or .nc. ANDI chromatography can contain only an analog trace. | `andi_ms.rs` |
| jcamp | misc | N | R | .jpf or .jsp of JEOL, .jdx or .dx of JCAMP-DX. Single spectra and libraries often have no time. | `jcamp.rs` |
| grams-spc | misc | N | R | .spc of GRAMS. Mass spectra, a trace or a diode array; other techniques are refused. | `exchange.rs` |
| gaml | misc | N | R | .gaml document. One sample for each experiment. | `exchange.rs` |
| animl | misc | N | R | .animl document. A spectrum takes its time from the parent step. | `exchange.rs` |
| gas-mea | misc | N | R | .mea of a GC-IMS. Traces only, no mass. | `exchange.rs` |
| gas-mea-gz | misc | N | R | .mea.gz streamed to .mea in browser storage, then read as a plain .mea. The gzip reader entry itself is native. | `mea_gz.rs` |
| totalchrom | traces | N | R | .raw of a PerkinElmer gas chromatograph. One trace, no mass. | `exchange.rs` |
| peak-text | misc | N | R | Text of spectra: MGF, MS1, MS2, DTA, PKL, two columns. The index keeps the place of the points. | `peak_text.rs` |
| pfeiffer-qmp | misc | N | R | Quadera mass currents and analog traces with independent clocks. | `qmp.rs` |
| mzdb | misc | N | R | .mzdb database. The points of a spectrum lie in several blocks. | `exchange.rs` |
| jeol-fastflight | misc | N | R | .FFC of a JEOL AccuTOF with its .FFT. Every spectrum is read once at opening. Without a .mzcal, traces only. | `fastflight.rs` |
| hiden-massoft | misc | N | R | Hiden MASsoft .dat with its .scn, .exp and .env. Traces with independent clocks, or a spectrum for each mass sweep. | `hiden.rs` |
| axima-run | misc | N | R | .run of an Axima (MALDI) with its .raw and .cal. One spectrum, no time. | `axima.rs` |
| bruker-ftms | misc | N | R | .d of an FT-ICR with ser or fid and no analysis.baf. Each spectrum is computed from its signal. | `bruker_ftms.rs` |
| mzml-numpress | aperti | N | R | MS-Numpress arrays need decoding. | `open_numpress.rs` |
| mzml-xml | aperti | N | R | .xml with mzML root. Identify by content. | `open_mzdata.rs` |
| mzml-enc | aperti | N | R | Transcode supported UTF-16 or Latin encodings before reading. | `open_enc.rs` |
| mzml-gz | aperti | T | R | .mzML.gz streamed to plain mzML in browser storage. The in-memory and Numpress module routes use N when indexed natively. | `open_gz.rs` |
| mzxml-gz | aperti | N | R | .mzXML.gz streamed to mzXML in browser storage, then read as a plain mzXML. The gzip reader entry itself is native. | `open_gz.rs` |
| mzml-wrapped | native | – | R | .mzML.bz2, single-entry .mzML.zip or .mzML.gz.gz with native wrapped support. | `open_wrapped.rs` |
| mzxml | aperti | N | R | .mzXML scanning data. Preserve SRM channels separately. | `open_mzxml_reads.rs` |
| mzdata | aperti | N | R | .mzData or .xml with an mzData root. | `open_mzdata.rs` |
| imzml | aperti | N | R | .imzML with its .ibd. | `open_imzml.rs` |
| mzmlb | aperti | N | R | .mzMLb with external arrays in HDF5. | `hdf5_mzmlb.rs` |
| mz5 | aperti | N | R | .mz5 HDF5 tables. | `hdf5_mz5.rs` |
| mbi | aperti | N | R | .mbi ion mobility run on HDF5. One frame is one spectrum. | `mbi.rs` |
| tofwerk-h5 | aperti | N | R | .h5 run of TofDaq. One measured buffer is one spectrum. | `tofwerk.rs` |
| elementar-iarc | aperti | N | R | .iarc archive of an isotope-ratio instrument. One sample for each line of the sequence, traces alone, no spectra. | `iarc.rs` |
| mzpeak | aperti | N | R | .mzPeak archive or folder with its index. | `mzpeak_read.rs` |

Recognised names without a reader in `mzlab/web/formati-noti.js` include .wiff2, .lcdx and .imexp. Keep the refusal rather than attempting a partial chart. The Zstandard decoder is a codec, not a separate acquisition.

## Reading a row

- Random access before completion is possible on H, R and T. On N the preview packet holds one scan. Another MS¹ asked before completion opens a second reader beside the builder (`tic-nativo.js`, op `scans`). Its linked products wait for the finished index. H and T can return a verified linked product before completion. A missing product stays missing.
- In the mzXML fixture, compare survey times and totals with the generated spectra, then request scans out of order including a repeated time and a different polarity. A second index lookup reads no bytes. Each click reads only its scan. Run `cargo test -p mzlab-lettori --no-default-features --features aperti --test open_mzxml_reads -- --nocapture` for byte counts with and without declared totals.
- These checks measure reader calls within one open session. Not measured yet: a warm restart of the program, paused delivery for each fixture in the browser and the app, cancellation latency, peak worker memory, and cold and warm times from start to end.

## Routing evidence

- Browser **H** starts at `mzlab/web/rust-nativo.js` and `tic-nativo.js` on a matching member. `idx-worker.js` serves warm, first and fallback requests. `rust-worker.js` sends `natscan` to that live native job. A reader's ability to decode spectra after opening does not imply a browser preview.
- Browser **N** uses `build_mzidx_native` in `crates/mzlab-wasm/src/natives.rs`. `first_native.rs` accepts 2 to 262,144 survey rows with finite, nondecreasing times and finite, nonnegative totals including a positive value. Thermo keeps **H**. `rust-nativo.js` skips the snapshot if a trace already exists. `counted.rs` reads the first highest MS¹ before the pass of the indexer, so its spectrum comes with the TIC. Forced centroid conversion, more than 1,000,000 points, invalid data or oversized metadata can leave only the TIC.
- Browser **T** uses `idx-aiuti.js` from `idx-worker.js` or `una-passata.js`. See also `rust-worker.js` for precomputed tables and `gz-flusso.js` for gzip routing. Without MS¹ the table retains other levels. Do not label those traces MS¹. The existing preview requires more than one time point. Check for missing declared intensities before choosing an apex. A zero placeholder cannot establish a maximum.
- For a freshly prepared **T** table, `idx-worker.js` opens the rows with `EarlyMzml` (`crates/mzlab-wasm/src/first_mzml.rs`) and reads the first highest MS¹ and its first MS². `crates/mzlab-core/src/early_scan/mzml.rs` limits the table to 32 MiB, the byte span to 4 MiB and the scan to 250,000 points. Arrays requiring file-level parameter groups wait for the index. The other scans are asked of a worker beside the builder (op `table`, started by `tic-nativo.js` at the first question with a copy of the rows).
- On both **N** and **T**, `lr.js` serves the cached packet for its exact apex time. On **N** the first click away from the apex starts a second reader of the same files (`later` in `tic-nativo.js`, op `scans`, `NativeScans` in `natives_xic.rs`), which answers the clicks until the index is ready. Linked products still wait for the index. The file's declared totals can differ from sums of indexed peaks. Compare each trace with its own source.
- Desktop **T** uses `crates/mzlab-desktop/src/idxbuild.rs`, whose progress keeps the rows for `natscan` (`early.rs`, `Unindexed`) until the build ends. **R** uses `idxbuild_nat.rs` and `early.rs`. Check the payload in `crates/mzlab-core/src/early_scan.rs` before enabling any new child association.

## Acceptance checks for each new early route

Run `python3 tests/test_progressive_readers.py` for registry parity and the browser scan-table contract. Run `python3 -m pytest tests/test_mzml_first.py tests/test_native_first.py` for worker delivery. These checks cover source and synthetic inputs only. For file-level evidence use the reader fixtures in `crates/mzlab-lettori/tests` and the paused-index pattern in `tests_e2e/e2e_tic_provvisorio.py` and `tests_e2e/e2e_scan_provvisorio.py`.

1. Hold the final index. Record reader ID, platform, sample, polarity, acquisition, first real trace and first readable scan. Verify time, intensity, scan identity and points against the released index. Include missing TIC, tied times, mixed polarity, single scan and MS²-only cases.
2. Require an explicit parent reference for automatic DDA children. Keep DIA, PRM, transition-only and analog views distinct. A match by time or precursor mass is insufficient.
3. Select a different scan, zoom, switch files and cancel during the hold. Release delayed responses in reverse order. No stale panel may reappear. Preserve the user's selection, axes and panel identities across adoption.
4. Distinguish an unknown total from zero progress. Preserve the last measured value across queue changes and verify that an empty import is never presented as a successful read.
5. Record cold and warm timings separately, alongside bytes read, peak memory and time to the complete index. A second full read is a regression to investigate even when the first chart appears sooner.
