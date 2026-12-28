# Reading reported lipid shorthand

MZmine import keeps each matched lipid in `table.lipidAnnotations` in
`import.json`. The original name, reported level, columns, values, file digest,
row and feature link remain the source of record. A missing feature link does
not remove the annotation. The [import check on main](https://github.com/mzCommons/mzlab/issues/8888#issuecomment-8137377740)
covers source retention. The extra fields below describe the text. They do
not verify fragments, change identities, assign confidence or select an isomer.

## Synthetic examples for lipid-structure/1

| Reported name | Interpretation |
| --- | --- |
| `PC` | Class only |
| `PC O-34:1` | Species with an ether prefix and no chain allocation |
| `PE P-16:0_18:1` | Molecular species with unknown chain order. The vinyl bond is excluded from the reported count |
| `PC 16:0/18:2(9Z,12Z)` | Reported sn order with both locants and geometries on the second chain |
| `Cer d18:1/16:0` | Base followed by amide-linked chain |
| `SM 18:1;O2/16:0` | Base oxygen notation retained in the chain |
| `PC 34:1 &#124; PE 34:1` | Unresolved alternatives. No candidate selected |

Read `structureFormat` before using the derived fields. In version 1,
`structureLevel` is class, species, molecular, sn, ambiguous or unsupported.
`lipidClass`, `totalCarbons` and `totalDoubleBonds` are null where unknown.
Totals sum the written counts without chemistry corrections. For sum notation,
oxygen detail remains in the source name. Never group by these totals alone.

`chains` follows source order. Only `chainOrder` equal to `sn` gives sn
positions. Other values are `unknown`, `single` and `roles` (sphingolipids).
`linkages` gives free, acyl, O-, P-, base or amide per chain. Without chains
it records only explicit ether prefixes. `bondPositions` parallels chains,
with an empty string for no reported locants. Unspecified geometry stays
unspecified. Read the original name for a lossless round trip.

## Scope and limits

The parser implements a subset of [Liebisch et al. (2020)](https://doi.org/10.1194/jlr.S120001025).
Use case-sensitive FA, MG, DG, TG, PC, PE, PA, PG, PI, PS, their lyso
phospholipid forms starting with L, Cer, HexCer or SM. Use a space before
the composition. Use underscores for unordered chains and slashes for
ordered chains. DG lacks an explicit vacant site here and keeps unknown
order. Sphingolipid chains require a slash. Base prefixes m, d and t or
oxygen suffixes ;O, ;O2 and ;O3 are supported. Use one to three digits
per count and strictly increasing locants for every indicated double bond
when giving positions. This checks syntax and bounds, not chemical feasibility.

An explicit class or species level limits the result to that detail.
Molecular species suppresses sn and bond positions. An sn level still
suppresses bond positions. A blank level or structure-defined, full-structure
or complete-structure label allows only detail written in the name.
Unknown levels, extra text, invalid counts and unsupported modifications
leave the name unparsed. Question marks, vertical bars or mixed order
separators flag ambiguity. No fallback guesses from scores or adducts.

The synthetic v1 panel in `crates/mzlab-feat/tests/lipid_structure.rs`
requires exact agreement with manually specified examples, preservation of
all source names and zero invented positions in negative controls. Run
`cargo test -p mzlab-feat --test lipid_structure` and
`python3 -m pytest tests/test_flow_import_wasm.py` to compare the shared
reader with expected fields and the browser package with the CLI.
Instrument performance and external validation remain untested by this panel.
