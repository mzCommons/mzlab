# Known background ions in a feature table (`table.background`, `background/1`)
Engine `mzlab_feat::background` (`crates/mzlab-feat/src/background/`); Flow step `table.background@1` (descriptor `steps/background.rs`); native executor `flow_background.rs`; site `.wasm` `flowstat`, `flow_background` (`flow-web-stat.js`); schema `docs/schemi/background-1.json`. Issue #6139; the column in the table view is #6140, spectrum evidence #6141, more negative ions #6142.

## What it does
- Input: a `.mzfeat`, an optional `samples/1` (blank files give the blank fold) and the built-in lists (`mzlab/web/contaminanti.json`: Keller 2008, additives, environment; a list marked `background: false`, like the pesticides, is never searched, even when chosen in `lists`; the choices say so).
- Roles: the blank and sample roles come from the file each table column holds (name, else SHA-256), never from its position in `samples/1`; a column the document does not know is neither, and a document that knows none is `error.badSamples`. The site fetches the same file, the CLI embeds it, so the text is the same on site, app and CLI.
- Output: `background/1`, one entry per row that matches a listed ion: `bg_class`, `bg_ion`, `bg_list`, `bg_ppm`, `bg_da`, `bg_level`, `bg_reason`. A row that matches nothing is not listed. Nothing is removed, reordered or renamed.
- Polarity: `auto` reads it from the recipe of the table, else both polarities are searched; `pos` and `neg` force it.
- Levels: `mass` (m/z only, possible), `mass+blank` (blank fold under `blank_fold`, likely), `mass+series` (the ion is one of at least `min_series` members of a homologous series that are all in the table, likely), empty (unit resolution, m/z only: no verdict; 63.6 % of random m/z hit a listed ion at 0.5 Da in positive mode, 0.5 % at 5 ppm).
- Run it: `mzlab-cli flow run PLAN` with a `table.background@1` step; `--set INSTANCE.NAME=VALUE` sets `ppm`, `da`, `polarity`, `blank_fold`, `min_series`, `lists`.

## Not done yet (#6139 stays open for these)
- The isobaric guard: a row that also matches a target list or a Level 1-2 identity is shown with both names. The step does not read identities.
- "Constant across files" as a third reason for `mass+blank`.
- `mass+spectrum` (#6141).

## Tests
`crates/mzlab-feat/tests/background.rs` (levels, unit resolution, refused values, reversed `samples/1` order, a chosen non-background list), `flow_background_tests.rs` (plan = engine called by hand, same bytes twice, optional `samples`). Invented rows only, placed on ions of the lists.
