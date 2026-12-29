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
| `id` | yes | the row of the table that is the standard |
| `class` | yes | its class, for example `PC` or `TG` |
| `conc` | yes | its concentration in the sample |
| `unit` | yes | for example `nM`, `µmol/L` or `ng/mL` |
| `used_for` | no | other classes it stands for, separated by a vertical bar |
| `response_factor` | no | response of the class divided by that of the standard (1 if empty) |
| `dilution` | no | dilution of the sample (1 if empty) |
| `sample` | no | the sample the line is for (all if empty) |

Use one line for each sample when the standard was not the same in all of them,
for example in two batches.

```
id,class,conc,unit,sample
1,PC,10,nM,
2,TG,2,nM,batch1_sample1.mzML
2,TG,4,nM,batch2_sample1.mzML
```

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
  taken as isomers.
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

## What is not checked

- Overlap of isotopes between lipids that differ by one double bond.
- The evidence for the names: mzLab takes those of the other program.
- The uncertainty of the amounts.
- Differences of response between lipids of one class.
