# Text reader `read/1`

One reader for every typed text: `mzlab_core::textread` (`crates/mzlab-core/src/textread.rs`, parts in `textread/`). A text and a context give EVERY valid reading, ranked, never one silent choice.

- **Route**: POST `api/read` -> op `lr_read` -> lazy `.wasm` `textread` (`crates/mzlab-textread-wasm`, `rust-textread.js`; a module of its own because in `motore` it went over the cap); the app answers in `rpc_lr.rs`; schema `docs/schemi/read-1.json` (`mzlab-cli schema read/1`).
- **Parity**: `crates/mzlab-desktop/tests/parity_read.rs` (app = core on every body of the list, and the fixture `tests/dati/text_read.json`, `MZLAB_BLESS_READ=1` rewrites it) and `tests/test_text_read_wasm.py` (the `.wasm` against that fixture); the table of kinds is `textread/tests.rs`.
- **CLI**: `ion read TEXT [--set res=hr pol=+ want=K,.. ans=N]` (exit 0 a reading, 2 nothing valid or wrong usage, 6 file not written); with `--rows FILE|-` the same command filters a table (below).
- **Used by**: the header calculator (`calcRead` of `calcola.js` asks `want` = `expr`, `number`, `formula`; `calc-qui.js` keeps the answer per text for `arg`).
  The Ion formula field (`isoFormIon` of `iso-form.js`) asks `want` = `formula` after the names and takes the adduct or the charge from the reading.
  The names of the ion fields (`liste-nomi.js`, for Ion formula and Extract ions) are readings of kind `name`.
  Quick draw and the paste guard of Draw (`structureIn` of `disegno-cerca.js`) ask `smiles`, `inchi`.
  The filter of the lists (`filterOf` of `liste.js`) asks `number`, `mz`: an m/z ranks by distance (a typed tolerance wins), any other text filters by words.
  «Build a formula» (`ptRead` of `tables.js`) asks `want` = `formula` with `pol` 1 and takes the adduct or `default_adduct`.
- **Only signs**: `(`, `+`, `)` have no digit, so no reading; the error is the one of the expression grammar (`err.read.exprUnfinished` or `err.read.exprSign`), and the calculator keeps its keypad.
- **Structure on a line**: a SMILES may be a reaction (`a>b>c`, `reaction: true`) and be followed by a title (`CCO ethanol`, key `title`) or a CXSMILES block (key `cxsmiles`); an InChI too. The atoms in brackets do not count as aromatic letters (`[Cs+].[Cl-]`). `Co`, `CO2`, `C1CC` are not SMILES (aromatic atom without a ring, ring left open).
- **Request** `{text, hr?, pol? (1|-1|0), want? [kinds], ans?}`. **Answer** `{schema, text, context, readings:[{kind, score, ...}], not_wanted:[kinds], error?}`. `error` (key, params, `from`/`to` = character span) only when `readings` is empty; an empty answer is still an answer.
- **Kinds**: `number`, `mz` (`305.12 5 ppm`, `305.12 ±0.01`, `m/z 305.1`, `288.2+16`), `rt` (`rt 4.2`, `4.2 min`), `range` (`250.8-251.5`, `rt 4-5`), `expr` (the grammar the calculator had in `calcola.js`, now `textread/expr.rs`; `Ans` from `ans`), `formula` (adduct of the 20 of `adduct_table.rs`, charge sign, signed shift; read by `formula_any`, no second parser), `smiles`, `inchi`. `name` (`name`, `formula`, `adduct`, `offset_da`, `source`, `exact`) is answered by the molecules engine (`api/molecules/read`, `molecules.md`), CLI `want=name`. `command` is a reserved slot (COMMANDS-FUZZY).
- **Range or shift**: after a base, `-b` with `b` larger than the base is a range (the rule of `split_offset`); any other `+b`/`-b` is a literal shift of the m/z. The text is then also an `expr`, ranked below.
- **Ranking rule**: `score` descending, ties by the order `mz, rt, range, expr, number, formula, smiles, inchi, name, command`. Scores:
  - 100: the text says what it is (`m/z`, `rt`, `min`, `InChI=`).
  - 90: a formula with an adduct; a tolerance without a prefix.
  - 85: a range or a shift without a prefix; a formula with a charge sign.
  - 80: an expression alone; a SMILES with a bond, ring, branch or aromatic atom.
  - 70: a bare number; a formula as typed.
  - 60: second readings (a number as m/z, an expression that is also a shift).
  - 50, minus 5 per reading: a formula read from lower-case letters. 40: a SMILES of plain capitals (`CCO`); 75 and 20 with a title after it (`CO poisoning` may be a name). 30: a number as RT.
- **Unfinished number**: `305.` (a decimal mark at the end of the text) is 305 and `.5` is 0.5, so a field that reads at every key does not change kind at the mark.
- **Ambiguity**: `CCO` is a formula and a SMILES; `co` is `CO` and `Co` (`case_guessed: true`, at most 4 readings, fewest two-letter elements first); a text with capitals is read as typed. A lower-case SMILES atom without a ring closure is not a SMILES.
- **Context**: `want` keeps the kinds a field accepts and names the dropped ones in `not_wanted` (all dropped = `err.read.notWanted`). `pol` gives a formula without adduct `default_adduct` (positive: `[M]+` with an element beyond H C N O F P S Cl Br I Si B Se, a metal, else `[M+H]+`; negative: `[M-H]-`) and `default_mz` next to its neutral mass; `hr` and `pol` are echoed in `context`.
- Errors: `err.read.*` (lang `errors-n-w.js`) and the `err.formula.*` of the formula parser, each with its span.
- **Name with an adduct (search box, `search/1`)**: `caffeine M+Na`, `[M+Na]+ caffeine`, `M+Na caffeine` (adduct first or last word, any case, the 7 adducts of `elements::adducts`) give the ion of each name of the lists or of the compound catalogue (name or synonym; formula, adduct, m/z), its XIC and the table rows at that m/z. Two names that tie give two rows, never a silent choice (at most 3). A name alone offers the common adducts of the polarity of the files in its XIC row. A name found in neither gives nothing. SMILES and free adducts in the search box: see data-bar.md.
- **Formula grammar (FORMULA-GRAMMAR)**: EBNF in the header of `crates/mzlab-core/src/formula_any/grammar.rs`. `parse_with` (the one reader) takes hydrates (`CuSO4·5H2O`, also `.` and `*`; each part times its count) and isotopes (`[13C]6`, `[2H]3`, `D`; `fmt` writes them back in brackets). 
  Ion readers (`ion_text_mz`, `formula_mz` with adduct `none`, `read/1`) take a charge in brackets (`[C8H11N4O2]+`, `[C8H12N4O2]2+`) and free adducts: multimers and multiple charges (`[2M+K]+`, `[M+3H]3+`, `[M+2Na-H]+`, `[M]2+`) and Skyline labels (`[M6C13+H]+`); m/z = `(k*M + shift)/|z|`. 
  They run only when the old reading fails, so every text that read before gives the same bytes. 
  Not done: the search box keeps its own adduct word list.

## One filter for lists and tables (`rowfilter/1`, `textread/rowfilter.rs`)
- **Request** on the same route: `{text, rows: [one text per row], cols?: {"mz": [number or null per row], ...}}`. The first column is the main one. **Answer** `{schema, text, terms, rows, keep: [row indexes], error?}` (`docs/schemi/rowfilter-1.json`).
- **Rule**: every term must hold. A word is found anywhere in the row, in any order, without case or accents. A condition goes to a named column: `mz > 300`, `mz 300-310`, `rt 4-5`, `mz 305.12 5 ppm`; without a name, a range or a tolerance goes to the main column. A bare number is found in the text or in the main column, where it stands for all that rounds to it. A missing value never meets a condition. A condition still being typed (`mz >`) is left out and named in `error`.
- **Page**: `row-filter.js` (`filterRows(text, rows, cols)` -> the kept indexes, or null for "all"; a failed request keeps every row). Used by the reference lists (words and ranges; an m/z still ranks by distance), the target screening hits (`mz`, `rt`), the instrument parameters (words), the MSn list (`mz`, `rt`, `z`, `ce`, `int`), the neutral losses window (`dm`; a plain number only highlights) and the points table of the map (`mz`, `rt`, `sn`, `int`). The feature table keeps its own filter bar.
- **CLI**: `ion read TEXT --rows table.csv [--set mz=COLUMN --set rt=COLUMN] [--format csv]`.
- **Tests**: `textread/rowfilter_tests.rs`, `ion_read_tests.rs`, `parity_read.rs` with its fixture, `tests/test_text_read_wasm.py`, `tests_e2e/e2e_row_filter.py`.
