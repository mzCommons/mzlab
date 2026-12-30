# Known background ions in a feature table (`table.background`, `background/1`)
Engine `mzlab_feat::background` (`crates/mzlab-feat/src/background/`); Flow step `table.background@1` (descriptor `steps/background.rs`); native executor `flow_background.rs`; site `.wasm` `flowtab`, `flow_background` (`flow-web-stat.js`); schema `docs/schemi/background-1.json`. Issue #6139; the column in the table view is #6140 (done, below), spectrum evidence #6141, more negative ions #6142.

## What it does
- Input: a `.mzfeat`, an optional `samples/1` (blank files give the blank fold) and the built-in lists (`mzlab/web/contaminanti.json`: Keller 2008, additives, environment; a list marked `background: false`, like the pesticides, is never searched, even when chosen in `lists`; the choices say so).
- Roles: the blank and sample roles come from the file each table column holds (SHA-256, else name), never from its position in `samples/1`; a column the document does not know is neither, and a document that knows none is `error.badSamples`. The site fetches the same file, the CLI embeds it, so the text is the same on site, app and CLI.
- Output: `background/1`, one entry per row that matches a listed ion: `bg_class`, `bg_ion`, `bg_list`, `bg_ppm`, `bg_da`, `bg_level`, `bg_reason`, and `bg_predicted: true` when the ion is an adduct computed from the formula (the evidence still counts; the reason and the table say it is predicted). A row that matches nothing is not listed. Nothing is removed, reordered or renamed.
- Polarity: `auto` reads it from the recipe of the table, else both polarities are searched; `pos` and `neg` force it.
- Levels: `mass` (m/z only, possible), `mass+blank` (blank fold under `blank_fold`, likely), `mass+series` (the ion is one of at least `min_series` members of a homologous series that are all in the table, likely), empty (unit resolution, m/z only: no verdict; 63.6 % of random m/z hit a listed ion at 0.5 Da in positive mode, 0.5 % at 5 ppm).
- Run it: `mzlab-cli flow run PLAN` with a `table.background@1` step; `--set INSTANCE.NAME=VALUE` sets `ppm`, `da`, `polarity`, `blank_fold`, `min_series`, `lists`.

## Plastic additives and published fragments (#9299)
- The list `additives` («Plastic additives», `mzlab/chem/contaminants_more.json`): each entry has `use`, `source` (ChEBI, Reg. (EU) 10/2011 or a CC BY article) and `cas` when a source confirms it. A `family` entry generates the ethoxylated alkylamines C8 to C18 with 2 to 4 units (`contaminants.py`), the same 33 formulas as `search/antistatic.rs`.
- Optional port `spectra` (MGF of `spectra.ms2`): ions with `frags` in the list are looked up in the spectra of the row (m/z and 0.2 min). `bg_fragments` and `bg_fragments_listed`; never a higher level, and no fragment at all takes back a series or constant-area level (`background/fragments.rs`). In the automatic plans (`flow-presets-1.json`) the step gets the spectra: from `ms2` in DIA, and in HRMS/DDA from a `spectra.ms2` step (`bms`) planned only when `bkg` is asked (`when: ms2+bkg`). The tag of the table view passes them too (see below).

## No blank, and rows with a name (#6139)
- Constant across the files (`background/constant.rs`): a second reason for `mass+blank`. Judged only with no blank file, high resolution, at least 4 sample files and a series that varies (median CV of the complete rows 40 % or more over at least 10 rows). A row is constant when every file has an area and the CV is 20 % or less. Replicates of one sample say nothing. The choices say when it is not judged.
- Isobaric guard (`background/identity.rs`): the optional port `levels` (`annot/1` of `annot.level`) gives `bg_identity` and `bg_identity_level` to a row with a name at level 1, 2 or 3, beside `bg_ion`. At level 1 or 2 a series or a constant area does not raise the row: it keeps the level of the m/z alone. The same holds for a library hit over the MS2 cut that is not in the set. The blank fold and the spectrum are measures of the row, so they still count.

## Tests
`crates/mzlab-feat/tests/background.rs` (levels, unit resolution, refused values, reversed `samples/1` order, a chosen non-background list), `background_guard.rs` (constant area, identities), `flow_background_tests.rs` (plan = engine called by hand, same bytes twice, optional `samples`). Invented rows only, placed on ions of the lists.

## In the feature table (#6140)
- `FLOW.bgTag(session)` (`flow/lazy/flow-bg-tag.js`) asks the verdict once when the table view opens: `flow_background` of the `flowtab` `.wasm` in the page, `feat/table` `background` (`feat_background.rs`) in the app. No worker: a search per row.
- With MS2 the tag asks twice: the verdict from the table first, then, when a row matched, again with `spectra` = the MGF of the best MS2 of each row (`ms2File`, the bytes of `mzlab-cli table spectra --format mgf`; CLI and MCP: that file into the `spectra` port of `table.background`). No MS2 or no index: the first verdict stays. Test `tests/test_flow_bg_tag.py`.
- `PIPEBG` (`TP_Mine/js/37_feature_bg.js`) draws it: column «Background» (possible, likely, spectrum matches; class, list, error and reason in the tooltip, lines of 60 characters) and a tab «Background» in the open row.
- Chip «Known background ions»: hides likely and spectrum, keeps possible; the count stays under the table. Grey with its reason while the call runs or after an error. The switch is `featF.kbg` of the map options, shared.
- Test `e2e_tabui_background` (stub verdict, 5,000 rows, four sizes).
