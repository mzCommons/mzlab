# Instrument parameters and events in the channel selector

What the Data view calls what a Thermo `.raw` recorded besides the scans, and how the TIC rows are named. Selector code: `canali.js`; log code: `registro-serie.js`; `registro-eventi.js` and `metodo-registro.js` (the table of timed entries) load on first use (start-up weight, `tests/test_peso_avvio.py`). Test: `tests_e2e/e2e_canali_selettore.py`, `tests_e2e/e2e_registro.py`.

## Names
- The page composes the names. The ids and the engine `label` of `file channels` and `api/channels` do not change (`tic`, `bpc`, `ms:…`, `dd:N`; `TIC`, `MS¹`, `MS² DDA`), so CLI and MCP keep their words.
- «TIC · all scans» and «Base Peak · all scans» when level rows sit beside them. Hover text: every scan added, all MS levels together.
- One level that is the whole of TIC (same points and same time span) gives one plain «TIC» row (and «Base Peak»), with that scan mode in its column. The level row is listed only while a saved choice holds it, so a saved panel still shows its tick.
- A level row says it covers that level alone: «TIC · MS¹ (+) only», «TIC · MS² (+) only» (mode DDA in its own column). Different polarities stay separate rows.

## Parameters and events
- «Instrument parameters» (kind `reg`, series `status:<section>/<label>` and `trailer:<label>`): values the instrument SAMPLED over time, drawn as traces. The group is «Status and events»; the °C ones are also rows under «Instrument» (detail «Parameter · group · unit»).
- The curve of a parameter is the value in the file, not scaled or smoothed (`method_raw/series.rs`, `decimate` keeps min and max per bucket above 4,000 points). Spray current follows the gradient (high in water, near zero in organic, back up when the run ends): a real reading, not an artefact.
- «Instrument events» (value `events`, never a kind of a panel) is the error log of the `.raw` (`method/1.log`: `t_min`, `text`, `level`). Its row shows «N entries» and opens a table per file in the big dialog; a time moves the cursor of the first chromatogram, as in the Method window. Files without timed entries have no row (a `.wiff` lists its entries without times in the Method window only).
- No CLI or MCP route returns the events yet: `commands --json` is at its cap (`cli-catalog.md`). A route and the logs of the other makers are open work in issue #6169.
