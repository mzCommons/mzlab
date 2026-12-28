# Instrument parameters and events in the channel selector

What the Data view calls what a Thermo `.raw` recorded besides the scans, and how the TIC rows are named. Selector code: `canali.js`; log code: `registro-serie.js`; `registro-eventi.js` and `metodo-registro.js` (the table of timed entries) load on first use (start-up weight, `tests/test_peso_avvio.py`). Test: `tests_e2e/e2e_canali_selettore.py`, `tests_e2e/e2e_registro.py`.

## Names
- The page composes the names. The ids and the engine `label` of `file channels` and `api/channels` do not change (`tic`, `bpc`, `ms:…`, `dd:N`; `TIC`, `MS¹`, `MS² DDA`), so CLI and MCP keep their words.
- A row draws the scans it names. A panel with no list (`p.channels` empty) plots the MS¹ scans, so its tick is on the MS¹ row; with several MS¹ rows (two polarities, functions, FAIMS voltages) that trace has a row of its own, «TIC, all MS¹ full scans» (`@ms1`, never saved). The sum of the levels is `p.channels = ["tic"]`. «Base Peak, MS¹» is the MS¹ base peak, alone or beside other traces.
- «TIC, MS¹ + MS²» when level rows sit beside it («MS¹–MS⁴» from three levels, «all scans» with one level that is not the whole of TIC). Hover text: every scan added, all MS levels together.
- Order: MS¹, the other levels, then the sums. With more than six level rows (DIA windows, precursors) the sums follow MS¹.
- One level that is the whole of TIC (same points and same time span) gives one plain «TIC» row (and «Base Peak»), with that scan mode in its column. The level row is listed only while a saved choice holds it, so a saved panel still shows its tick.
- A level row says what its scans are: «TIC, MS¹ full scans (+)», «TIC, MS² fragment scans (+)» (mode DDA in its own column). A row with a precursor keeps the engine's name («TIC, MS² 125 (+)»); precursor ion, neutral loss and lock-mass scans get no such words. Different polarities stay separate rows.

## Parameters and events
- «Instrument parameters» (kind `reg`, series `status:<section>/<label>` and `trailer:<label>`): values the instrument SAMPLED over time, drawn as traces. The group is «Status and events»; the °C ones are also rows under «Instrument» (detail «Parameter · group · unit»); two or more sit behind one closed row, «Temperatures», which opens by itself when one of them is plotted.
- Pump pressure: the first pressure of each file is the one row «Pump pressure» (value `press`), so files with one pump share it. Files with several pumps list each as «Pump pressure, <name>». A panel saved as `an:<id>` on a file's first pressure becomes `press` (`pressKind` in `canali.js`).
- The curve of a parameter is the value in the file, not scaled or smoothed (`method_raw/series.rs`, `decimate` keeps min and max per bucket above 4,000 points). Spray current follows the gradient (high in water, near zero in organic, back up when the run ends): a real reading, not an artefact.
- «Instrument events» (value `events`, never a kind of a panel) is the error log of the `.raw` (`method/1.log`: `t_min`, `text`, `level`). Its row shows «N entries» and opens a table per file in the big dialog; a time moves the cursor of the first chromatogram, as in the Method window. Files without timed entries have no row (a `.wiff` lists its entries without times in the Method window only).

## `raw events` (CLI and MCP)
`mzlab-cli raw events FILE [--sample ID]` prints `raw-events/1` (`docs/schemi/raw-events-1.json`): the entries of `method/1.log`, with the bytes of the site and of the app. `raw log` is the sampled series, `raw events` the messages. A file with no log answers `n` 0, exit 0. Code: `crates/mzlab-cli/src/raw_events_cmd.rs`. Parity: `crates/mzlab-desktop/tests/natevents.rs`, `tests/test_raw_log_wasm.py`.

Three times exist, and only the first is a retention time: `t_min`, `clock_min` (the clock of the log), `at` (date and time of the computer). An entry without one keeps its text. The «Instrument events» row lists entries with `t_min`; the Method window lists all.

| Files | Entries | Time | Code |
|---|---|---|---|
| Thermo `.raw` | error log: `text`, `level` | `t_min` | `method_raw/registry.rs` |
| SCIEX `.wiff` | stream `SampleN/Log`: states at the start and end of the run (`when`, `source`) and plain messages (an aborted acquisition). The other records are the settings of the modules: they stay in `raw` | `clock_min` | `method_wiff/log.rs` |
| Bruker `.d` (TDF, TSF) | table `ErrorLog` | `t_min` of the frame it names | `mzlab-lettori/src/bruker/tables.rs` |
| Agilent GC/MS `.D` | `AcqData-CumulativeAuditTrail.xml`: comments | `at` | `agilent/audit.rs` |
| Agilent LC/MS `.d` | none: the audit files are about edits of the method, the converter log about the data file | | |
| Waters `.raw` | none: `_HISTORY.INF` is processing after the run | | |
| Shimadzu `.lcd`, `.qgd` | `Error Log` and `Operation Log` hold times and numeric codes with no published meaning: not decoded | | |

- SCIEX log layout: 36 bytes, u32 number of records, then per record u32 sequence number, u32 milliseconds, u32 8, u16 byte length, UTF-16LE text; a text of 2,048 bytes goes on in the next record. The clock starts before the scans, by a time that changes per file and that no record states: never call it a retention time. Milliseconds 0 = a record added afterwards, without a time. A stream with another layout gives the texts without times.
- Bruker: a message whose frame is not in `Frames` has no time. A missing or damaged table gives no entries and never stops the opening.
