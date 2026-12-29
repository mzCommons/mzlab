# Glycan compositions (`glycan/1`)

Engine: `crates/mzlab-core/src/glycan.rs` and `glycan/` (`request.rs` the JSON in, `residues.rs` atoms and masses, `search.rs` compositions, `fragments.rs`
MS2 evidence, `wurcs.rs` text form, `answer.rs` order, confidence and JSON out), core feature `ms2annot`. One function, `glycan::route`, answers the CLI
(`ion glycan`), MCP, the app op `lr_glycan` and the site (`/api/glycan`, key `glycan` of the lazy `.wasm` `spectrum`): same bytes. The dialog is `mzlab/web/glycan.js`
("Glycan compositions…" in the spectrum menu, group Formulas on MS2).

## What it answers
- The question is a composition: how many residues of each mass class fit the m/z. Hex can be glucose, galactose or mannose; HexNAc can be GlcNAc or GalNAc.
- `composition.confidence` and `structure.confidence` are separate. The second is always `unresolved`, with the list of what stays open.
- `composition.confidence`: `mass_only` (no residue class shown by a peak), `partial` (some shown, or MS2 at nominal mass), `fragments` (three peaks or more,
  every class shown, a fifth of the intensity explained), `contradicted` (two different marker ions of a class that the composition lacks).
- `status`: `none`, `single` (one candidate leads), `ambiguous` (several lead), `contradicted` (none is left). `among: residues_searched` says beside it that
  the verdict covers only the residues named in the request. A candidate leads when it explains at least 0.9 of the
  best explained share, or is within 0.03 of it.
- `same_formula` names the other compositions with the same atoms. Hex + NeuAc and dHex + NeuGc are one example: no mass accuracy separates them, only fragments.
- `class_hints` (N-glycan core, high mannose, core fucose, sialylated) say `composition` or `fragments` as their basis. They are possible classes, not proof.

## Inputs and exclusions
- Residues: Hex, HexNAc, dHex, NeuAc, NeuGc, Pent, HexA, Kdn, HexN, Sulf, Phos, each with a range. Only the residues named are looked for, and the answer repeats the
  ranges in `settings` and `residues_inside_limits` in `assumptions`: a composition with a residue left out is absent and nothing in the answer can show it.
- Derivatization: native, permethylated, peracetylated, always taken as complete. Reducing end: free, reduced, or a label (2-AB, 2-AA, PA, procainamide, RFMS) on native
  glycans only. HexN and Phos are refused on derivatized glycans, because they have no single product.
- Adducts: any adduct of one molecule that `ion mz` reads; several in one request must have the same polarity.
- Fragments: B, C, Y and Z ions with losses of water, and marker ions. Cross-ring ions (A, X) and internal ions of derivatized glycans are not calculated.
- With a free native end, B and Z have the same mass, and so have C and Y: the answer writes `B/Z` and `C/Y`.
- Glycopeptides are in [glycopeptide-search.md](glycopeptide-search.md). Not covered: multimers, partial derivatization, lactones and other modified sialic acids.
- Search limit: 4,000,000 steps and 400 candidates judged, then `truncated: true`.

## Text forms
`name` (`Hex5HexNAc4NeuAc2`), `byonic` (`Hex(5)HexNAc(4)NeuAc(2)`) and `wurcs`, the WURCS 2.0 of a composition with every bond open. The Hex and HexNAc form was compared with
one public GlyTouCan composition entry. The codes of dHex, NeuAc and NeuGc follow the WURCS grammar and were not compared with an entry; the order of the residues is not
claimed to be the registered one. `wurcs` is null for labelled or reduced ends and for the other residues. GlycoCT is not written: it needs the bonds between residues.

## Reference and checks
- Masses: `tests/data/glycan/masses.json`, from the Python package glypy (`tools/glycan_reference.py`). Peracetylated acids and derivatized NeuGc are not in it: glypy counts
  them in another way. The permethylated sialic acid markers are checked against published nominal masses in the test.
- Spectra (27 to 28 Dec 2026), default settings, true label and adduct given. Tuning set: NIST Glycan Reference Library in MoNA, 3,698 spectra with a composition in the name.
  The contradiction, lead and fifth-of-intensity rules were chosen on it, so its numbers are not a blind test.

| Set | Data | One candidate, right | Several, the right one among them | Right one contradicted | Not found |
|---|---|---|---|---|---|
| NIST in MoNA, 3,698 | mass only | 2,603 | 1,081 | 0 | 14 |
| NIST in MoNA, 3,698 | with MS2 | 3,355 | 322 | 7 | 14 |
| Other MoNA libraries, 309 (rules frozen) | with MS2 | 302 | 0 | 3 | 4 |

- The second set is other laboratories and instruments, precursor 10 ppm and MS2 20 ppm. It is almost all sugars of one to three residues, so it says little about large
  glycans: no independent set of those was found. The 14 not found have one label
  whose composition is 2.016 Da (H2) above the precursor recorded in the library.
- Negative control: 2,259 spectra of the first set searched without the acid or the fucose that they contain. No candidate in 1,284, contradicted in 235, a wrong single
  candidate in 740 (254 `mass_only`, 463 `partial`, 23 `fragments`). All 23 have the same atoms as the true composition. This is the reason to widen the ranges before you trust a `single`.
- Cost (native): 3,698 spectra in 0.2 s, 14 MB at most. A search made to hit the limits (seven residues, two adducts, 5,000 peaks) takes 0.9 s and 28 MB. The site runs it in the worker.

## Tests
`crates/mzlab-core/tests/glycan.rs` (masses, isomers, absent and ambiguous cases, markers), `ion_glycan_cmd_tests.rs` (CLI), `crates/mzlab-desktop/tests/parity_glycan.rs` (app = core,
writes `tests/data/glycan/answers.json` with `MZLAB_BLESS_GLYCAN=1`), `tests/test_glycan_wasm.py` (`.wasm` = the same file), `tests_e2e/e2e_glycan.py` (dialog).
