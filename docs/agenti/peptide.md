# Peptides (`peptide-model/1`)

Engine: `crates/mzlab-core/src/peptide.rs` and `peptide/`. It reads one linear peptide written in PSI ProForma 2.1 (final, 9 June 2026), writes it back, and gives its forms, composition, masses, isotopes and expected fragments. No command, page or `.wasm` module uses it yet: the CLI command, the MCP tool, the site and the app are the next part of #8899.

| File | What |
|---|---|
| `read.rs`, `bracket.rs`, `write.rs` | text to model and back. Reading what was written gives the same model |
| `mods.rs` | 41 modifications (Unimod number, name, formula, usual sites, neutral losses) and the text between brackets |
| `residues.rs`, `atoms.rs` | residue formulas, signed element counts, mass, m/z, isotope pattern |
| `forms.rs` | every form an ambiguous text stands for |
| `fragments.rs` | a, b, c, x, y, z and z. ions |

`MODEL` names the tables and the rules below. Change it when a mass, a site or a rule changes, and save it with each result.

## What it reads
- Residues: the 20 usual ones, U, O and J (leucine or isoleucine, same formula). B and Z become each of their two residues. X is a gap and needs a mass or a formula right after it.
- A modification: a name of the table (any capitals), `U:name`, `UNIMOD:n`, a mass (`+15.9949`, `U:+15.9949`, `Obs:+15.99`) or `Formula:`. With several descriptors the formula wins over the mass. Two that differ by more than 0.02 Da are an error. A name of another list (`MOD:00046`) is kept, and needs a mass or a known name beside it.
- Places: residue, `[Acetyl]-`, `-[Amidated]`, labile `{Hex}`, anywhere `[Phospho]^2?`, group `#g1(0.9)`, range `(ESFR)[+19.05]`, part with no order `(?DQ)`, `Position:`.
- Whole peptide: `<13C>`, `<[Carbamidomethyl]@C>`, charge `/2`.

## What it refuses (`err.peptide.unsupported`, `feature`)
`crosslink` (also branches), `chimeric`, `adduct` (`/[Na:z+1]`), `negativeCharge`, `chargedFormula`, `name` (`(>name)`), `placement` (`Limit`, `CoMKP`, `CoMUP`), `labileSites`, `rangeScore`, `labelNote` (a comment beside a bare label), `length` (over 2000 residues). Glycan compositions and names outside the table are `err.peptide.modification`.

`/-1` is refused because the standard reads it as an added electron and most programs as a lost proton. `Atoms::mz(-1)` is the lost proton.

## Rules we chose
- Mass = most abundant isotope of each element (80Se for U). The isotope pattern starts at the lightest one, so for U its first peak is not that mass.
- Forms: an open modification goes to its `Position:` sites, else to its usual sites, else to every free site when the usual ones are too few. Two open modifications never share a site, and none goes where another one is written. Copies of one modification count once for each set of sites. More than 5000 forms is an error. The mass (`molecules`) does not need the forms.
- A rule (`<[...]@C>`) adds once for each site, and not where the same modification is already written.
- `<13C>` changes every atom without a written isotope, in the modifications too. It cannot change a mass written as a number.
- Fragments: one broken bond. `forms` lists the forms that give the ion: an ion of some forms only is what tells them apart. No c or z before proline. No cut inside a part with no order. What is labile is in the molecule and in no fragment.
- An a or x ion shares the CO carbon with the residue before the bond, a c or z ion the nitrogen of the residue after it. When that residue has only heavy atoms of the element (`K[Label:13C(6)15N(2)]`), the shared atom is heavy.
- Losses, one for each ion: H2O from S, T, E, D and NH3 from R, K, N, Q without a modification (a, b and y only), and the losses of the table (H3PO4 from phosphoserine and phosphothreonine, CH4OS from oxidised methionine, SO3).
- Charges are from 1 to the one asked. Whether the fragment can hold them is not checked. There are no intensities.

## How it was checked
`tools/peptide_reference.py` (Pyteomics and a Unimod file, no mzLab code) compares the 41 rows with Unimod and writes `tests/data/peptide/reference.json`: masses and all seven series at charge 1 and 2. The test asks for 2 µDa: the two tables of atomic masses differ by less. Pyteomics has no rule for the heavy atom at the bond, so the script adds it: that rule has no outside check. The losses are checked only against Unimod formulas.

In section 11.3.1 the standard counts 75 carbons in `ATPEILTVNSIGQLK`. The residues have 70, by hand and by Pyteomics.
