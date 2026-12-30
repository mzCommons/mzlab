# Peptides (`peptide-model/1`)

Engine: `crates/mzlab-core/src/peptide.rs` and `peptide/`. It reads one linear peptide written in PSI ProForma 2.1 (final, 9 June 2026), writes it back, and gives its forms, composition, masses, isotopes and expected fragments.

`route.rs` answers with `peptide/1` (`docs/schemi/peptide-1.json`) or the CSV of the fragments, the same bytes in `mzlab-cli ion peptide`, the MCP tool made from it, the site (POST `api/peptide`, op `lr_peptide`, `.wasm` `peptide` of `mzlab-peptide-wasm`) and the app (`rpc_lr.rs`). The window is `mzlab/web/peptide.js`, in the reference dialog of `tables.js` (`QQQRef.open("pep")`).

| File | What |
|---|---|
| `read.rs`, `bracket.rs`, `write.rs` | text to model and back. Reading what was written gives the same model |
| `mods.rs` | 41 modifications (Unimod number, name, formula, usual sites, neutral losses) and the text between brackets |
| `residues.rs`, `atoms.rs` | residue formulas, signed element counts, mass, m/z, isotope pattern |
| `forms.rs` | every form an ambiguous text stands for |
| `fragments.rs` | a, b, c, x, y, z, z. and z' ions |
| `route.rs` | the request, `peptide/1`, the CSV |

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
- Losses, one for each ion: H2O from S, T, E, D, and from every y ion with a free acid; NH3 from R, K, N, Q without a modification (a, b and y only), and the losses of the table (H3PO4 from phosphoserine and phosphothreonine, CH4OS from oxidised methionine, SO3).
- Charges are from 1 to the one asked. Whether the fragment can hold them is not checked. There are no intensities.
- z' is z. with one hydrogen more. MaxQuant uses the same name.
- Forms times residues over 400,000: `err.peptide.forms`, or the fragments would take minutes.

## How it was checked
`tools/peptide_reference.py` (Pyteomics and a Unimod file, no mzLab code) compares the 41 rows with Unimod and writes `tests/data/peptide/reference.json`: masses and all eight series at charge 1 and 2. The test asks for 2 µDa: the two tables of atomic masses differ by less. Pyteomics has no rule for the heavy atom at the bond, so the script adds it: that rule has no outside check. The losses are checked only against Unimod formulas.

In section 11.3.1 the standard counts 75 carbons in `ATPEILTVNSIGQLK`. The residues have 70, by hand and by Pyteomics.

### On measured spectra (28 December 2026)
Public spectra, read outside the repository. The masses of the other program come from its annotation of each peak.

| Spectra | Compared with | Result |
|---|---|---|
| 41 Orbitrap HCD (NIST and SpectraST, examples of HUPO-PSI/mzSpecLib) | 1,279 annotated a, b, y ions and their losses | same mass within the rounding of the file (0.06 ppm, 0.0001 Da) |
| 725 ion trap CID (NIST BSA library) | 39,700 annotated ions | same within the two decimals of the file |
| 4,771 Orbitrap ETD, EThcD and ETciD identifications (ProteomeTools, PXD004732, one pool, MaxQuant) | 19,073 c, 24,731 y, 30,600 z. and 12,315 z' ions | same mass (0.0001 Da) |

Control with shuffled sequences, b and y without losses: median explained intensity 0.42 against 0.03 (NIST HCD), 0.32 against 0.02 (SpectraST), 0.40 against 0.04 (BSA), 0.60 against 0.03 (6,000 spectra of a PRIDE library of the fruit fly).

These spectra changed two rules. The first version had no z', 14 % of the matched intensity in EThcD. It gave the water loss of a y ion only with S, T, E or D; in the HCD spectra the loss is as frequent without them, and y1 shows it in 40 to 80 % of the cases against 0 to 3 % by chance.

What MaxQuant writes as `b` in those files is y minus two hydrogens, not a b ion: 1,010 of 1,010.

Not measured: x and plain z (rare in these spectra), labelled peptides, the losses of phosphorylated peptides.
