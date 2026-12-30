# How the mzLab libraries are built

The window "Spectral libraries" offers these libraries made by mzLab: **mzLab ESI+ MS²**, **mzLab ESI− MS²**, **mzLab GC-EI**, **mzLab MoNA LC-MS/MS**, **mzLab GNPS extra ESI+** and **mzLab GNPS extra ESI−**. Only the first two are the default choice. They are copies of free public libraries and a few lab standards, filtered, merged and packed in one format. This page gives the sources, the licenses and the commands to build them again.

## Sources and licenses

The numbers come from the packages on the site on 21 December 2026 (the file `static/librerie/catalogo.json`). A release can hold an older set. A spectrum is counted once, after the repeats were removed (see below).

| Library | Source | Spectra | License of the source |
|---|---|---|---|
| ESI+ | Lab standards (Cristaudo, Fabbri, Calza) | 42 | CC BY 4.0 |
| ESI+ | MassBank Europe, release 2026.03 | 35,273 | per record: CC0, CC BY, CC BY-SA, DL-DE-BY-2.0 |
| ESI+ | MSnLib v8 | 47,565 | CC BY 4.0 |
| ESI+ | GNPS (GNPS-LIBRARY, GNPS-NIH-NATURALPRODUCTSLIBRARY) | 14,151 | CC0 1.0 |
| ESI− | Lab standards | 17 | CC BY 4.0 |
| ESI− | MassBank Europe, release 2026.03 | 14,703 | per record, as above |
| ESI− | MSnLib v8 | 36,513 | CC BY 4.0 |
| ESI− | GNPS | 2,077 | CC0 1.0 |
| GC-EI | MassBank Europe, release 2026.03 | 1,504 | per record, free licenses only |
| GC-EI | MS-DIAL public GC-MS library VS3 (Kovats RI) | 10,479 | CC BY-SA, per record |
| MoNA LC-MS/MS | MassBank of North America (MoNA), both polarities | 17,242 | per record: CC0, CC BY, CC BY-SA |
| GNPS extra ESI+ | 47 more libraries deposited in GNPS (24 December 2026) | 55,522 | CC0 1.0 |
| GNPS extra ESI− | the same 47 libraries | 16,655 | CC0 1.0 |

NIST DIMSpec (PFAS, NIST open licence) was added on 24 December 2026, after these counts: 16 spectra in ESI+ and 107 in ESI−.

Totals: ESI+ 97,031 spectra (22.5 MB to download), ESI− 53,310 spectra (10.4 MB), GC-EI 11,983 spectra (3.0 MB), MoNA LC-MS/MS 17,242 spectra (2.5 MB), GNPS extra 55,522 spectra in ESI+ (11.9 MB) and 16,655 in ESI− (3.2 MB). The GC-MS records of MoNA are read too, but none is left in GC-EI after the repeats are removed. Many MoNA LC-MS/MS spectra are also in ESI+ and ESI−.

Sources and their release or version:

- MassBank Europe, release 2026.03, https://massbank.eu, doi:10.5281/zenodo.19590880.
- MSnLib, Brungs C. et al., Nature Methods 2025, Zenodo doi:10.5281/zenodo.21105617 (v8).
- GNPS, Wang M. et al., Nature Biotechnology 2016, https://external.gnps2.org/gnpslibrary.
- NIST DIMSpec for PFAS, version 1.1.0, National Institute of Standards and Technology, doi:10.18434/mds2-2905. Its license (https://www.nist.gov/open/license) allows changed copies that name NIST and state the change.
- MS-DIAL public library, Tsugawa H. et al., Nature Methods 2015, Zenodo doi:10.5281/zenodo.10951913.
- MoNA, https://mona.fiehnlab.ucdavis.edu.

## The two GNPS extra libraries

These two libraries add compounds, and they also add wrong names. In a test with 13,016 spectra of known compounds, more best candidates were right (5,114 instead of 4,989 in ESI+, 1,865 instead of 1,832 in ESI−), but the wrong ones went from 237 to 436 in ESI+ and from 124 to 157 in ESI−. The window therefore shows **Higher error rate** next to them, and mzLab never picks them for you. Use them when the default libraries give no answer, and check each name: mirror plot, retention time, a standard.

Each spectrum keeps the names of the people who deposited it. `LICENSE.txt` in the package lists the 47 libraries.

## What stays out

mzLab keeps a record only if its own license is CC0, CC BY, CC BY-SA or the German "Data licence Germany – attribution – Version 2.0". A record with no license, with a non-commercial license, or with a license text mzLab cannot read is left out. Libraries with such terms (for example NIST and Wiley) are not part of the packages. You can still load your own copy in the window; mzLab reads it on your computer and sends nothing.

Other filters:

- MassBank: ESI MS² records for ESI+ and ESI−. Positive EI records without a precursor go to GC-EI.
- MSnLib: only the MS² spectra merged over all collision energies (one spectrum for each compound ion).
- GNPS: only the libraries deposited in GNPS itself, library quality 1 to 3, known polarity. Libraries that other groups imported into GNPS are not used. GNPS spectra are cut to their 30 highest peaks.
- NIST DIMSpec: only ESI peaks confirmed with a reference standard. DIMSpec keeps the scans of each chromatographic peak; mzLab joins the MS² scans of a peak into one spectrum and says so next to the authors.
- MS-DIAL and MoNA (GC-EI): only records that carry their own free license, with no precursor and a positive ion mode, that say EI or give a retention index.

## Repeats

The same compound often appears in several sources. The builder leaves out:

1. a spectrum that is identical to an earlier one (same compound, polarity, precursor and top peaks);
2. a spectrum of the same compound ion and precursor whose entropy similarity to a kept spectrum is 0.9 or more (ESI packages).

The source with more trust stays: lab standards first, then MassBank, MSnLib, GNPS and NIST DIMSpec. Repeats left out: 29,060 in ESI+, 10,276 in ESI−, 16,638 in GC-EI, 21,718 in MoNA LC-MS/MS. Many are MassBank records of the same compound at several collision energies; mzLab keeps one of them, so the other energies are not in the package.

A compound is identified by the first block of its InChIKey. If a record has only an InChI, mzLab computes this block from it. If a record has only a SMILES, it has no key and is matched by name.

## Format and checks

The packages use the `.mzlib` format of mzLab: compressed blocks, sorted by polarity and precursor, with an index of fragments and neutral losses. To keep the download small, the file is sent without the index (two thirds of the bytes). The program builds the index after the download, in about one second, and gives the same bytes every time.

Two checks protect the download. Each 4 MiB piece has a SHA-256 hash, and the finished file is checked again after the index is built. The hashes are in `catalogo.json`.

| Library | Version | Download SHA-256 | Complete file |
|---|---|---|---|
| ESI+ | 2026.03+e9ec79d9 | `cbb12f28…ea146e46814` | 64.5 MB |
| ESI− | 2026.03+18245060 | `49e4a16d…3a0c8ace` | 23.4 MB |
| GC-EI | 2026.03+af11d7ff | `c2ff5916…56e6958d` | 8.0 MB |
| MoNA LC-MS/MS | 2026.03+02f81141 | `a3f99dc3…b991d22bc` | 7.9 MB |

Each package folder has a `LICENSE.txt` with the sources, the licenses and the note "converted and merged by mzLab". Each spectrum keeps its accession (MassBank `MSBNK-…`, GNPS `CCMSLIB…`) and its own license. The package as a whole is used under CC BY-SA 4.0, because it holds CC BY-SA records.

## Cite and give credit

If you use a hit, cite the source of the spectrum and its accession. Cite mzLab too (doi:10.5281/zenodo.24946752). The records were changed by mzLab: converted to `.mzlib`, filtered and merged.

## Build them again

You need the mzLab source, Rust and Python.

```
python tools/librerie_pacchetti.py --out OUT --extra CACHE
```

The command downloads the pinned MassBank release (its SHA-256 is checked) and, into the folder CACHE, MSnLib, GNPS, NIST DIMSpec, MS-DIAL and MoNA, and filters them. Then it builds the packages and writes `OUT/catalogo.json`. The CI of the site runs the same step at each release. `tools/library_build_audit.py` checks the license of every kept record. The version of each source is fixed in the tools, so a newer release of a source gives a new mzLab package only after a change in the repository.
