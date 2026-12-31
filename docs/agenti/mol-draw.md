# `mol draw`: own 2D layout, the `draw/1` scene, KET/CDXML files, SVG/PNG pictures and the edit patch (`mzlab-mol::layout`, `mzlab-feat::chem::draw*`, `draw_file`, `chem::edit`)

A structure written as text (SMILES, molfile, a name or InChIKey of the molecule database) becomes a drawing: coordinates in angstrom, bond length 1.5, the same on the site (molkit `.wasm`), in the app (`feat/grafo`, `kind:"draw"`) and in the CLI (`mzlab-cli mol draw`). No code of other toolkits; RDKit is only the yardstick of the tests (`tools/draw_quality.py`, never a dependency).

## Layout (`crates/mzlab-mol/src/layout/`)
- `Mol::layout_2d()` and `layout_2d_fixed(&[Option<[f64;2]>])` (atoms given are kept, the rest is placed around them); `layout_2d_checked()` and `layout_2d_fixed_checked(..)` also return `cut` (cleanup stopped at its budget). Deterministic: no random numbers, no libm (`trig.rs` has its own `sincos`/`angle`), coordinates rounded to 4 decimals, so native and `.wasm` bytes are equal.
- `rings.rs`: SSSR and ring systems. `place.rs`: a ring system as regular polygons fused along shared bonds; bridges on arcs; a spiro ring hung on its atom; a ring of 8 or more atoms as one large polygon (a defined trans double bond in it gets a kink, `G::kink_at`).
  `grow.rs`: substituents and chains (120-degree zigzag, linear atoms straight, a crowded centre spread evenly).
  `clean.rs`: `fix_ez` redraws a defined double bond with the written cis/trans, `ring_ez.rs` does the same inside a ring of 8 or more atoms (it reflects an arc of up to 6 atoms, with everything hanging off it, across the chord between the two atoms that hold it: bond lengths and the closure of the ring survive, the turn at each end changes side), then `tidy` pushes apart overlaps with a penalty search (atom pairs, atom on bond, crossings).
- `orient.rs` (last step of each piece laid out from scratch, never one with fixed atoms): principal axis horizontal, then the turn (at most 15 degrees) that puts most bonds on multiples of 30 degrees (horizontal/vertical count double), then mirrors: rings above their substituents and left of them (acyclic: heavier end right). Mirrors do not change stereo (wedges come from the record).
  Test `crates/mzlab-mol/tests/layout_orient.rs` (8 public drugs).
  Quick draw of the Drawing page draws a plain SMILES through this layout (`draw` of the molkit `.wasm`, `feat/grafo` kind `draw` in the app), not Ketcher's, and falls back to Ketcher's on any failure.
- Fragments (salts, mixtures): laid out one by one, left to right, largest first, 2 bond lengths between bounding boxes (the gate asks 1.5).
- Coordinates never decide tetrahedral stereo: `mol/1` keeps `par` and `refs`; `to_molfile` chooses the wedges from the reader's own parity (`Mol::written_bonds()` lists the bonds as written). E/Z is as written: for double bonds in rings of 8 or more atoms or outside rings the layout draws the `cis`/`trans` of the record. What it still cannot draw (a trans bond in a ring of seven atoms) is named in `warnings` as `ez_not_drawn` with the bonds (1-based), never drawn as the other isomer in silence; `Mol::ez_mismatches()` lists them.
- Reader rule that shapes the tests: a double bond in a ring of up to 7 atoms has no stereo element; elsewhere an unmarked double bond with substituents reads back as defined from the coordinates, so a round trip through a molfile is the same record only when the SMILES marks it. The sets avoid unmarked ones.

## The request and the scene (`chem/draw.rs`)
`draw_json(request)`, request `{"spec", "format":"molfile"|"scene"|"ket"|"cdxml", "file":"ket"|"cdxml" (scene only), "layout":"keep"|"new", "db": CSV text, "name": title}`; answer: the scene (`draw/1`, `docs/schemi/draw-1.json`), the molfile, the KET or the CDXML text.

| spec | meaning |
|---|---|
| `smiles:...` | a SMILES |
| `molfile:...`, a path or `-` whose text has `M  END` | a V2000/V3000 molfile; its 2D coordinates are kept (`layout=keep`, default); `layout=new` lays it out again; 3D coordinates or all atoms at the origin are laid out |
| `name:...`, `inchikey:...` | looked up in the `molecules/1` CSV of `--set db=PATH` (e.g. `mzlab/web/molecules/catalogue.csv`); an InChI followed by its InChIKey is looked up by the key |
| `InChI=1S/...` alone | read in Rust (`chem/inchi.rs`), no db: main layer only (formula, `/c`, `/h` with mobile H, `/q`, `/p`); bond orders are inferred from the hydrogens and valences and logged (`inchi_read`, `inchi_bond_orders`, `inchi_mobile_h`, `inchi_charge`, `inchi_smiles`); `warnings` `inchi_layers_not_read` lists stereo, isotope, fixed-H and reconnected layers; a non-standard or malformed text is `err.mol.draw.inchi` |
| no prefix | SMILES characters only: a SMILES; `InChI=` or 27 characters `XXXXXXXXXXXXXX-XXXXXXXXXX-X`: a key; anything else: a name |

Scene: `{schema, spec_kind, title, atoms:[{i,el,chg,iso,h,label?,stg?,x_a,y_a}], bonds:[{a,b,o,wedge}], fragments, choices, warnings}`. `wedge`: 0 none, 1 up, -1 down, 2 either, on the first atom of the bond; bond orders are Kekule. `choices` logs every automatic decision (`spec_kind`, `layout`, `molfile_version`, `name_hit`/`key_hit` with its score); `warnings`: `name_approximate` (the name matched only as part of another), `name_ambiguous` (several names hold the text; a text that is the whole name or short name of several compounds draws none: `err.name.several` lists them), `key_ambiguous`
(an InChIKey with several rows in the db; the first is drawn, the names are listed). In molfile mode the CLI prints them on stderr as `choice: key = value` and `warning: ...`.
Scene atom `stg` (only on an atom in an enhanced stereo group): `abs`, `and<n>`, `or<n>`, numbered per kind in the order of the record's groups, as the CXSMILES (`&n`, `on`) and V3000 (`STERACn`, `STERELn`) writers.

## CLI (`crates/mzlab-cli/src/mol_draw_cmd.rs`)
`mzlab-cli mol draw SPEC [--format molfile|scene|ket|cdxml|svg|png] [--set layout=keep|new] [--set db=PATH] [--set name=TITLE] [--set scale=PX] [--set cip=on|off] [--set highlight=LIST] [--set edit=JSON|@PATH] [--out PATH] [--json]` (`--format F` is `--set format=F`). Plain output is the molfile, the KET, the CDXML, the SVG text or the PNG bytes; `--json` is the scene, with the KET or CDXML text in its `file` key when `--format` names one, or with svg/png the `draw-image/1` wrapper (`--json` with `--format molfile` is a usage error). SPEC is `-` for stdin; a path that exists is read.

| exit | meaning |
|---|---|
| 0 | ok |
| 1 | over 2000 atoms (`err.mol.draw.tooBig`, data, as every `*.tooBig`), an atom that is no element in KET or CDXML (`err.mol.draw.element`, data, like `error.grafo.element`) |
| 2 | unparseable SMILES, bad `--set`, a name/key without `--set db` (the hint names the flag), an InChI that cannot be read, an edit patch that is not JSON or whose operation fails |
| 4 | missing or unreadable file, db or `edit=@PATH`, a molfile or request that cannot be read (`err.mol.draw.molfile\|request`), a file with no `M  END` |
| 5 | not in the db (`err.mol.draw.not_found` with the nearest names in the hint, or `err.mol.draw.not_found_bare` when none is near) |
| 6 | unwritable `--out` |

Under `--json` a failure is one `error/1`. Error keys: `err.mol.draw.request|set|binary|smiles|molfile|needDb|inchi|db|not_found|not_found_bare|tooBig|element|edit|editJson` (limit 2000 atoms), texts in `lang/en/errors-a-m.js`.

## KET and CDXML (`chem/draw_file.rs`)
Open formats written by our own code from their public documentation (the KET JSON schema, the CDX SDK object pages; field mapping as in the public mzDraw writers); not tested against ChemDraw or Ketcher, and nothing claims their fidelity. One molecule holds every atom and bond (a salt is one KET molecule or one CDXML fragment), `written_bonds()` gives the wedges (narrow end first), the title is one plain text label under the structure.
- KET: `{"root":{"nodes":[{"$ref":"mol0"}, text?]},"mol0":{"type":"molecule","atoms":[{label, alias?, charge, isotope, radical, implicitHCount, location:[x,y,0]}],"bonds":[{type, atoms:[a,b], stereo}]}}`, bond length 1, y up; `stereo` 1 up, 6 down, 4 either (3 on a double bond); `implicitHCount` only where the reader of molfiles would add another count.
- CDXML: `fragment` with `n` (`p`, `Element`, `NumHydrogens`, `Charge`, `Isotope`, `Radical`, a label for every atom but a bare, unlabelled carbon; `Radical` is the CDXML enumeration `Doublet` (one unpaired electron) or `Triplet` (two), never a number: the numeric codes belong to binary CDX, and RDKit's reader ignores them; KET keeps the molfile codes 2 and 3) and `b` (`B`, `E`, `Order`, `Display` `WedgeBegin|WedgedHashBegin|Wavy`), points, y down, 30 to the bond, one bond of margin; object ids are unique (font 1, page 2, fragment 3, atoms from 4, then bonds and the text).
- `choices` log `file_format`, `file_scale` and, when the title has more lines than the one written, `file_title`; an atom that is no element is refused with `err.mol.draw.element` by both writers (KET could carry the label, CDXML cannot, so they agree; never written as carbon); the molfile and SMILES readers do not produce one today; the bytes are fixed (integer-arithmetic numbers, ids in order).
- Tests: `draw_file_tests.rs` (test-only KET and CDXML readers into `mzlab-mol`: the 200 molecules of set A read back with the same core hash, stereo included); `tests/test_mol_draw_file.py` (JSON and XML well-formed; RDKit, only where installed, reads the CDXML as the same molecules); `tests/dati/draw_d1.json` carries `ket` and `cdxml` for every spec (CLI = `.wasm` = app route).

## Edit patch (`chem/edit.rs`, schema `draw_edit/1`)
`--set edit=JSON` (or `@PATH`; the request member `edit` is the text or the list itself) applies a patch to the drawing after it is laid out: a list of operations, or `{"schema":"draw_edit/1","ops":[...]}`, in order, all or none. Atoms keep their id while the patch runs: the index in the drawing it starts from, a new atom takes the next free id (or the `id` given); bonds are named by their two atoms. The final record renumbers the atoms in order. A misspelt key is an error, never ignored.

| op | fields |
|---|---|
| `atom.add` | `el`, optional `id`, `chg`, `iso`, `rad`, `h`, `label`, a position `x`,`y` (bond lengths) or `x_a`,`y_a` (angstrom); without a position the atom is placed once at the end, around the fixed atoms |
| `atom.set` | `id`, or `ids` (a list, at least one; not both) for several atoms with the same fields, and any of `el`, `chg`, `iso`, `rad`, `h`, `label` (an empty label clears it) |
| `bond.add`, `bond.set` | `a`, `b` (`bond.set` also takes `bonds`, a list of `[a,b]` pairs with the same fields, instead of `a`,`b`), `o` (1-3, single by default), `wedge` (0, 1, -1, 2: on the first atom `a`); `bond.set` needs `o` or `wedge` |
| `remove` | `atoms` (their bonds go too) and/or `bonds` as `[a,b]` pairs |
| `move` | `atoms` and the shift `dx`,`dy` (bond lengths) or `dx_a`,`dy_a` (angstrom) |
| `merge` | `from`, `into`: `from` is fused into `into`, which keeps its element and charge; two pieces are first moved so that the atoms coincide |
| `stereo.group` | `atoms` (at least one) and `g`: `abs`, `and<n>`, `or<n>` (n 1-2000, no leading zero) or `none` (out of any group); atoms may be in different pieces |
| `atoms.xy` | `atoms` (at least one) and one of `xy` (bond lengths, as every bare key) or `xy_a` (angstrom, the scene's `x_a`,`y_a`): `[[x,y],...]`, one point per atom; sets the 2D position of those atoms in one operation, in angstrom rounded to 4 decimals; both keys are `units_mixed`; lists of different length are `xy_length`, a number that is not finite `xy_not_finite`, a missing atom `unknown_atom`. The exact inverse: the same operation in `xy_a` carrying the scene positions the atoms had before |
| `sprout` | `atom` (an existing atom), `el`, optional `o` (1-3, single by default) and a position `x`,`y` (bond lengths) or `x_a`,`y_a` (angstrom): a new atom bonded to `atom`, with the next free id (as `atom.add` without `id`); without a position it goes into the free direction (rule below). The exact inverse: `remove` of the new id (its bond goes with it) |

- `sprout` without a position: the new atom goes one bond length (1.5 angstrom) from `atom` in the free direction, decided from the placed neighbours of `atom` only: none, east; one, 120 degrees counter-clockwise from it (the chain zigzag); two or more, the middle of the largest empty angle (`mzlab_mol::free_xy`, `layout/free.rs`); if `atom` is itself not placed, the new atom is laid out at the end as an `atom.add` without a position.

- Lists on `atom.set` (`ids`) and `bond.set` (`bonds`) apply the same fields to every target; the first target that does not exist fails the operation with the single form's reason (`unknown_atom`, `unknown_bond`), an empty list is `missing_field`, `id` with `ids` (or `a`,`b` with `bonds`) is `bad_field`. The exact inverse is one single operation per target, each carrying that target's earlier values.
- Units are in the key: a bare `x`, `y`, `dx`, `dy` is in bond lengths (1.0 = 1.5 angstrom, as the mzDraw editor), a name ending in `_a` is angstrom; one operation never mixes them (`units_mixed`).
- Coordinates not touched by the patch stay byte-identical (the layout runs only when an atom has no position, and only the free atoms are taken from it). Hydrogens of an atom whose element, charge, radical or bonds changed are counted again from the lowest allowed valence unless the patch gives `h`.
- Stereo: elements of atoms whose bonds changed are dropped and logged (`choices`: `edit_stereo_dropped`). A `wedge` is applied as a mark on a V2000 molfile and read back by the reader, so the stereo follows its own rule (up and down give the two enantiomers); another mark starting at the same atom goes (`edit_wedge_dropped`). The molfile then shows the writer's choice of wedges (at most 999 atoms and bonds: `wedge_size`); stereo groups go back on after the read-back. The hydrogen counts of the record survive the read-back.
- Stereo groups (`edit_group.rs`) follow their atoms; group numbers are literal while the patch runs. Checked at the end, on the final record (so a wedge of the same patch can make the centre first): a `g` other than `none` on an atom that is not a `defined` tetrahedral centre fails (`not_stereocentre`, detail its id, index the last `stereo.group` naming it, the lowest such index when several fail); `none` never fails on an existing atom.
- An atom that kept its group from the drawing and is no longer a centre leaves it (`edit_group_dropped`). The groups keep the drawing's order (new ones after it, by kind and number) and are numbered 1, 2, ... per kind (`edit_group_renumbered`). The exact inverse: each atom whose scene `stg` changed goes back to its earlier value (`none` when it had none), in any order.
- A `label` is a `label` of the scene atom, an alias line of a V2000 molfile (a V3000 one warns `label_not_in_molfile`, value: the number of labelled atoms) and is drawn everywhere else:
  - SVG and PNG show the text instead of the symbol and the hydrogens; a labelled carbon is written too; charge and isotope stay beside it; the text runs away from the bonds with the character next to the bonds on the atom (the first one, or the last one when the bonds come from the right).
  - KET writes it as `alias` beside the element `label` (KET's own place for a shown text, as the molfile alias line); the element is kept, so the file reads back as the same molecule.
  - CDXML writes it as the text of the node, whose `Element` and `NumHydrogens` stay.
  - The PNG stroke font has no glyphs for characters such as `[ ] = ' _ # :` or non-ASCII ones: they are blank in the PNG and real text in the SVG, KET and CDXML. A label on an atom with bonds on both sides runs to the right and may cross a bond. XML 1.0 forbids U+FFFE and U+FFFF: both writers drop them.
- Limits: 1000 operations (`too_many_ops`, `index` 1000), a patch of up to 65536 bytes (`err.mol.draw.editJson`): as text (the `edit=@PATH` file too) or as a list, which is counted as its compact JSON text with a number as 8 bytes, 2500 bonds (`too_many_bonds`), 2000 ids in a list (`bad_field`), 2000 atoms (`err.mol.draw.tooBig`). The same on the site, in the app and in the CLI.
- `choices` (values are data, lists of scene atom indices `i` of the answer, ascending, atoms removed by the patch left out): `edit` (the number of operations), `edit_added`, `edit_placed` (laid out around the fixed atoms), `edit_h_recounted` (hydrogens counted again from the lowest allowed valence), `edit_stereo_dropped` (`i` or `i-j` of a double bond), `edit_wedge_dropped` (bonds `i-j` whose own mark went), `edit_group_dropped`, `edit_group_renumbered` (atoms whose group number differs from the one the drawing or the patch gave).
- `warnings`: `edit_valence` (changed atoms whose bonds, radical and hydrogens go over every allowed valence: accepted, named).
- Failure: `err.mol.draw.edit` with `index` (0-based), `op`, `reason` and `detail` (echoes cut at 64 bytes); reasons `bad_op`, `unknown_op`, `unknown_field`, `missing_field`, `bad_field`, `units_mixed`, `unknown_atom`, `xy_length`, `xy_not_finite`, `atom_exists`, `unknown_bond`, `bond_exists`, `self_bond`, `unplaced` (a move of an atom not yet placed; a merge leaves such atoms to the layout), `too_many_ops`, `too_many_bonds`, `wedge_size`, `molfile`, `not_stereocentre`; nothing is drawn.
- Text that is not a patch, or too long, is `err.mol.draw.editJson` (also an `edit=@PATH` file over the limit or not UTF-8; a missing one is `err.cli.file`, exit 4).
- Not in the language: rings, templates, undo (the mzDraw editor keeps its own inverse commands, written in this language; its command log is this patch).

## Quality gates (`tests/test_mol_draw_quality.py`, `tools/draw_quality.py`)
Set A `tests/dati/draw_set_a.tsv`: 200 invented molecules in 9 families (chain, monocycle, fused, bridged_spiro, macrocycle, charged, stereo, salt, druglike). Set B `draw_set_b.tsv`: 100 E/Z double bonds with the expected cis/trans. `draw_reference.json`: RDKit's counts on the same metrics (RDKit is needed only to rewrite the sets: `python3 tools/draw_quality.py --set-out --reference`, seed 20261120). A drawing is clean when it has no clash (atoms closer than 0.45 bond), no atom on a bond (0.3), no crossing, bond-length CV under 0.15 and a mean ring-angle error under 10 degrees.

| gate | limit | measured |
|---|---|---|
| set A clean | at least 90 % and, per family, at least RDKit | 184/200 (RDKit 184); bridged_spiro 4 = RDKit 4, macrocycle 20 = 20 |
| set B E/Z wrong | 0/100 | 0/100 |
| molfile read back, same `mol/1` core (stereo included) | 300/300 | 300/300 |
| fragments apart | at least 1.5 bonds | 0 under |
| atom on a bond | at most 9 | 4 |
| native release p95 per molecule | at most 1 ms (best of 3 runs) | 0.18 ms |

What stays unclean: bridged and spiro cage molecules (cubane and adamantane types: ring-angle error 13-20 degrees, some crossings); RDKit draws the same ones unclean. A third bridge between the same two bridgeheads (bicyclo[2.2.2]octane) would land on the ring drawn first, so only then it is pulled toward its chord across the ring (`place.rs` `FLAT`). `python3 tools/draw_quality.py --report` prints the table.

## Pictures (`chem/draw_build.rs` figure, `draw_label.rs`, `draw_cip.rs`, `draw_hl.rs`, `draw_svg.rs`, `draw_png.rs`, `draw_font.rs`)
One display list (lines, polygons, discs, stroked text) in pixels, built once from the layout and written twice: as SVG text and as PNG pixels, so both show the same figure. Only `+ - * /` and `sqrt` are used (angles from `mzlab_mol::trig`, numbers written with `mzlab_mol::fixed`), so site, app and CLI give the same bytes. No font file: the text is drawn with an own stroke font (small capitals for lowercase); the PNG is 4x4 supersampled RGB with stored zlib blocks.
- Request keys: `format` (`svg`, `png`), `scale` (pixels per angstrom, 8 to 80, default 24), `cip` (`on`/`off`: R/S marks of stereocentres, E/Z of double bonds, both from the record), `highlight` (`0,1,0-1@red;5@blue`, or a JSON list: atoms, bonds `a-b`, a colour name: red orange yellow green cyan blue purple pink gray), `json` (wrap as `draw-image/1`).
- Labels: carbon is a vertex unless charged, isotopic, alone or labelled by an edit patch; every other atom shows its symbol with its hydrogens (`OH`, `H2N`, `NH3+`), the hydrogens on the side without bonds; bonds stop at the label; wedges are solid, hashed or wavy; CIP marks (R/S/r/s, E/Z) go into the free angle beside their atom or bond; highlights are pale halos under the structure.
- `draw-image/1` (`docs/schemi/draw-image-1.json`) lists every label box in image pixels, the place of every atom (`atoms_px`) and the bonds, so a caller can check overlaps; `tests/test_mol_draw_quality.py` does it on the 200 molecules of set A (no overlap, all inside the image).
- Bounded input: a molfile whose coordinates are not finite or pass 1000 angstrom is laid out again (`choices`: `layout`); a highlight list may hold as many items (atoms and bonds, duplicates counted) as the structure has atoms plus bonds, and a bond must exist in the structure (`err.mol.draw.set`); text of the title is cleaned of characters XML forbids; the PNG needs about twice its pixels in memory (50 MB of pixels at 4096 px a side).
- A picture over 4096 px on a side is drawn at a smaller scale instead (`choices`: `scale_reduced`, no refusal); the `images` of `draw_d1.json` include that case.

## Parity and tests
`tests/dati/draw_d1.json` (`python3 tools/draw_fixture.py`): 30 specs (SMILES, molfile keep/new/origin/3D, db name, approximate name, key, three errors) with the scene, molfile, KET, CDXML, SVG and PNG (length and CRC-32) the release CLI gives.
`images` holds picture requests with options (scale, CIP, highlights, the wrapper): the SVG text, and for a PNG its length and CRC-32. Read by `tests/test_molkit_wasm.py` (node + `.wasm` against the release CLI: bytes, the scene `file` key, and for the errors the key and exit code) and `crates/mzlab-desktop/tests/draw.rs` (route `feat/grafo`: bytes and error keys).

`tests/dati/draw_d3.json` (`python3 tools/draw_d3_fixture.py`): 75 edit patches (every operation, wedges, dropped stereo, stereo groups set, cleared, renumbered, across pieces, dropped and on a centre a wedge makes, a molfile spec, 24 keyed errors, among them the limits) with the scene and the molfile; 15 of them (labels, charge, element, bond order, added atoms, merged and joined fragments, a wedge, a removed atom) also carry the `ket`, `cdxml`, `svg` and `png` of the edited drawing.
Read by the same two tests (`check_draw_fixture` in the first, the route test `draw_route_applies_the_edit_patches_of_the_shared_fixture` in the second); `draw_file_tests.rs` reads edited KET and CDXML back with the test-only readers (same molecule).

The unit tests of `chem/draw_tests.rs`, `chem/edit_tests.rs`, `mol_draw_tests.rs` and `mzlab-mol/tests/layout.rs` use their own inputs.

## Large molecules
The size limit (2000 atoms) is checked before any layout work. The cleaning step counts its own steps and stops at a fixed budget (never a clock, so the bytes stay the same everywhere); when it stops, `choices` carries `layout_budget` (also after an edit patch whose new atoms were placed that way). Native release: 650- and 1950-atom polyphenylenes and 1900-atom chains draw in 0.18 s median, 0.26 s at most (before the budget: 23 s and over 300 s).

## Sizes
molkit `.wasm` (`tools/moduli/molkit.toml`, cap 560000, recorded value 369440 on the CI toolchain): the patch language adds 32318 bytes to a build that already holds the KET and CDXML writers (+7.3 %; 440233 to 472551 bytes after wasm-opt -O3, raw 953686 to 1034960, one base commit and one local build); the writers' own share is about 8.2 KB, inside the 440233.
The patch code avoids the standard sort, BTree and float-formatting code, which cost 8 kB and 23 kB more. Catalog `mzlab-cli commands --json` is 32938 bytes (guard 34,000 in `catalog_tests.rs`).
