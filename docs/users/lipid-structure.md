# Reading reported lipid shorthand

MZmine import keeps each matched lipid in `table.lipidAnnotations` in
`import.json`. The original name, reported level, columns, values, file digest,
row and feature link remain the source of record. A missing feature link does
not remove the annotation. The [import check on main](https://github.com/mzCommons/mzlab/issues/8888#issuecomment-8137377740)
covers source retention. The extra fields below describe the text. They do
not verify fragments, change identities, assign confidence or select an isomer.

## The standard name

`shorthand` is the reported name in the [LIPID MAPS notation](https://doi.org/10.1194/jlr.S120001025),
cut to the level its source supports. The original stays in `name`.

| Reported name | Reported level | `structureLevel` | `shorthand` |
| --- | --- | --- | --- |
| `PC 16:0/18:1(9Z)` | none | sn | `PC 16:0/18:1(9Z)` |
| `PC 16:0/18:1(9Z)` | molecular species | molecular | `PC 16:0_18:1` |
| `PC 16:0/18:1(9Z)` | species | species | `PC 34:1` |
| `PC 18:1_16:0` | none | molecular | `PC 16:0_18:1` |
| `PE P-16:0_18:1` | none | molecular | `PE P-16:0_18:1` |
| `PE P-16:0_18:1` | species | species | `PE O-34:2` |
| `Cer d18:1/16:0` | none | molecular | `Cer 18:1;O2/16:0` |
| `Cer 18:1/16:0` | none | molecular | null |
| `LPC 0:0/16:0` | none | sn | `LPC 0:0/16:0` |
| `DG 18:1/16:0` | none | molecular | `DG 16:0_18:1` |
| `PC 34:1 &#124; PE 34:1` | none | ambiguous | null |

- Chains with unknown positions are joined by `_` and sorted: ethers first,
  then by carbons and double bonds. Two reports of the same lipid give one name.
- A slash gives glycerol positions, or the base and the amide chain of a
  sphingolipid. A slash that leaves out a vacant position, as in `DG 18:1/16:0`,
  does not say which one is vacant, so the positions stay unknown.
- At the species level the mass cannot tell a vinyl ether (`P-`) from an alkyl
  ether (`O-`) with one more double bond. A source that claims only the species
  gets the `O-` name. A `P-` sum with no reported level keeps its `P-`.
- A sphingoid base without its oxygen count has no standard name.

`shorthand` is null when the text is ambiguous or not read. Null never means
that the lipid is wrong. Read the original name.

## The other fields

Read `structureFormat` before using the derived fields. It is now
`lipid-structure/2`. `structureLevel` is class, species, molecular, sn,
ambiguous or unsupported. `lipidClass`, `totalCarbons` and `totalDoubleBonds`
are null where unknown. The totals leave out oxygens. Never group by them
alone, use `shorthand`.

`chains` follows source order and source text. Only `chainOrder` equal to `sn`
gives sn positions, with `0:0` for a vacant one. Other values are `unknown`,
`single` and `roles` (sphingolipids). `linkages` gives free, acyl, O-, P-,
base, amide or vacant per chain. Without chains it records only the ether
bonds. `bondPositions` parallels chains, with an empty string for no reported
positions. Unspecified geometry stays unspecified.

Changes from version 1: `shorthand`, vacant positions, more classes, oxygens on
every chain, `;2O` read as `;O2`, and `P-` turned into `O-` at a reported
species level.

## Scope and limits

The reader takes these case-sensitive classes: FA, CAR, CE, NAE, MG, DG, TG,
PC, PE, PA, PG, PI, PS, their lyso forms starting with L, BMP, LCL, CL, SPB,
Cer, CerP, HexCer, Hex2Cer, Hex3Cer, SHexCer and SM. A space comes before the
composition. Base prefixes m, d and t mean one, two and three oxygens. Oxygens
are counts, `;O` or `;O2` to `;O9`. The form `;2O` is read as a count too.
Numbers have one to three digits. Double bond positions must increase and cover
every double bond. This checks syntax and bounds, not chemical feasibility.

An explicit class or species level limits the result to that detail. Molecular
species removes sn and double bond positions. An sn level still removes double
bond positions. A blank level or a structure-defined, full-structure or
complete-structure label allows only detail written in the name. The MZmine
identifiers `species_level` and `molec_species_level` are recognized.

Unknown levels, extra text, invalid counts, positions of hydroxyl groups,
isotope labels, `TG 16:0_36:2` (one chain known) and other classes leave the
name unread. Question marks, vertical bars or mixed separators flag ambiguity.
Nothing is guessed from scores or adducts.

The synthetic panel in `crates/mzlab-feat/tests/lipid_structure.rs` requires
exact agreement with names written by hand, a stable second reading and no
invented positions. Run `cargo test -p mzlab-feat --test lipid_structure` and
`python3 -m pytest tests/test_flow_import_wasm.py`, which compares the browser
package with the CLI. Instrument performance and external validation remain
untested by this panel.
