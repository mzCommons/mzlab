# Lipid amounts by class

mzLab turns the areas of a lipid table into amounts, class by class, with the
internal standards you added to the samples. Each result says if it is
absolute or relative.

This has been tried on an invented mixture only. No real sample has confirmed
it yet.

## What you need

1. The feature table of another program with its lipid names. mzMine writes
   them in the annotations CSV and in the full feature table.
2. A CSV with your internal standards, one line for each standard.

| Column | Needed | Meaning |
| --- | --- | --- |
| `id` | yes | the row of the table that is the standard, or several rows with a vertical bar |
| `class` | yes | its class, for example `PC` or `TG` |
| `conc` | yes | its concentration in the sample |
| `unit` | yes | for example `nM`, `µmol/L` or `ng/mL` |
| `used_for` | no | other classes it stands for, separated by a vertical bar |
| `response_factor` | no | response of the class divided by that of the standard (1 if empty) |
| `dilution` | no | dilution of the sample (1 if empty) |
| `sample` | no | the sample the line is for (all if empty) |
| `rsd` | no | uncertainty of the concentration and response factor you know, as a relative standard deviation in percent |
| `composition` | no | sum composition of the standard, for example `PC 33:1` (if empty, the name of its row) |

Use one line for each sample when the standard was not the same in all of them,
for example in two batches.

```
id,class,conc,unit,sample
1,PC,10,nM,
2,TG,2,nM,batch1_sample1.mzML
2,TG,4,nM,batch2_sample1.mzML
```

A standard measured as two peaks, or as two transitions, takes both rows in one
line: `3|4` as the id. mzLab adds their areas. A sample that lacks one of the
rows has no value, because a part of the standard would read as more lipid.

## How to run it

On the Flow page, open the table and its names together. When the table has
lipid names, the window shows "Lipid amounts by class". Choose your CSV there.
"Save amounts (CSV)" writes each class and each lipid.

From the command line:

```
mzlab-cli quant lipids table.csv names.csv --standards standards.csv
```

## How the amount is calculated

amount = area ÷ area of the standard in the same sample × concentration ×
dilution ÷ response factor

A class is the sum of its lipids. mzLab applies these rules to the sum:

- A signal is counted once, even when it has several names. If all the names
  have the same sum composition, the line shows that composition and lists them.
- A class is summed on one adduct: that of the standard when it is known,
  otherwise the one with the largest area. The other adducts are left out,
  because they are the same molecules.
- Two signals with the same lipid name at different times are added. They are
  taken as isomers. When they also have the same m/z and time (two transitions of
  one compound in a targeted export, for example), mzLab warns: keep one row if
  they are the same signal.
- DG and TG measured by neutral loss give one row for each chain. All the rows
  are added, so the class sum can count a molecule more than once.
- A signal with names of two classes is left out. So is a name that mzLab
  cannot read. The result lists each signal left out, with the reason.

## Absolute or relative

| Result | When |
| --- | --- |
| absolute | the standard has the same class and a unit of concentration |
| relative, ratio to the standard | the standard is of another class, or its unit is not a concentration |
| relative, area | the class has no standard, or its standard is not in the table |

Relative results compare the samples of one class. Do not compare one class
with another by them, and do not report them as concentrations.

A sample has no value when its standard has no peak. mzLab does not replace it
with another sample's standard.

A mass unit such as ng/mL is a mass of the standard, not of each lipid. Use a
molar unit to add lipids of different mass.

## Isotope overlap

The second isotope peak (M+2) of a lipid lies 0.009 Da from the lipid with one
double bond less. When both elute within 0.1 min, mzLab gives the largest share
of the second area that can come from the first, in percent, and warns from 5 %.
It does not correct the value: with enough resolving power the feature table
already keeps the two apart, and the table does not say if it did.

## Monoisotopic share

A peak measures the molecules with no heavy isotope. Their share is smaller for
a larger lipid. mzLab computes it from the class and the sum composition, for the
lipid and for the standard, and gives a second value:

corrected = value × share of the standard ÷ share of the lipid

The value stays as it is, and the corrected one stands beside it. It holds for
the area of the monoisotopic precursor. For a fragment transition it is only an
approximation. A class total is corrected only when all its lipids are. There is
no corrected value for an area alone, or when the composition of the standard is
not known.

## Acyl chains

When names declare the chains (`PC 16:0_18:1`), each class also has the amount
of every chain. A lipid with the same chain twice counts twice. Lipids known
only by their sum are given apart as unresolved. There are no chain amounts in a
mass unit.

## Uncertainty

The `rsd` of the standard is repeated on each result that used that standard. It
is a lower bound: alone, it does not include the noise of the peak areas.

When the table says which samples are injections of one sample (mzTab-M,
`assay[n]-sample_ref`), mzLab gives the spread of the values over those
injections, as a relative standard deviation. It also gives that spread and the
`rsd` of the standard combined. mzLab does not guess repeats from file names.
mzMine and MS-DIAL tables do not say them.

## What is not checked

- The evidence for the names: mzLab takes those of the other program.
- The uncertainty of the peak areas, with no repeated injection.
- Differences of response between lipids of one class.
