# Sharing a file mzLab cannot read

mzLab reads instrument files without the makers' software, from what the files themselves show. Every new instrument model, method type or software version can store things a little differently, and the only way to learn is to look at a real file. A file you share makes the next version read that kind of file for everyone.

## What mzLab reads today

The full list of files tried, with the proof for each, is in [reader-coverage.md](../reader-coverage.md). In short:

| Maker | Files | Tried on |
|---|---|---|
| Thermo | `.raw` | Q Exactive family, Orbitrap XL, Velos and Eclipse, LTQ, TSQ Vantage, Quantiva and Altis |
| Thermo | `.dxf`, `.cf`, `.did`, `.caf`, `.scn` of Isodat | isotope-ratio instruments: MAT 253, Delta series, 253 Ultra |
| Thermo | `.dat` | sector field ICP-MS of the ELEMENT series |
| SCIEX | `.wiff` with its `.wiff.scan` | API 4000, QTRAP 3200, 4000, 4500, 5500, 6500 and 6500+, Triple Quad 5500, TripleTOF 5600 and 6600: MRM, Q1, EMS, EPI, precursor and neutral loss scans |
| SCIEX | `.t2d` | MALDI TOF/TOF 4700, 4800 and 5800: linear, reflector and MS/MS spectra |
| Agilent | `.D` folders | 6410 triple quad, 6520 to 6550 Q-TOF, single quad |
| Waters | `.raw` folders | Xevo TQ family, Xevo G2 Q-TOF, Synapt G2-Si |
| Waters UNIFI | `.uep` packages | Vion IMS QTof (MSe without ion mobility), UNIFI 1.9 |
| Bruker | `.d` folders with `analysis.tdf` or `.tsf` | timsTOF, timsTOF Pro, HT, Ultra and fleX |
| Bruker | `.d` folders with `analysis.baf` | micrOTOF-Q, maXis 4G, maXis impact; FT-ICR: apex-Qe and solariX XR |
| Bruker | `.d` folders with `ser` or `fid` and no `analysis.baf` | FT-ICR: solariX, spectra computed from the signal |
| Bruker | Folders of spots, each with `fid` and `acqus` | MALDI-TOF of the flex series: microflex, autoflex, ultraflex, rapifleX |
| Bruker | `.d` folders with `.mcf` files, from flexImaging | ultrafleXtreme |
| Bruker | `.d` folders with `.mcf` files and no `analysis.baf` | FT-ICR images: solariX XR |
| Bruker | `.xms`, alone or inside a `.d` folder | EVOQ LC-TQ Elite and EVOQ GC-TQ Select: MRM and Q1 scans |
| Varian | `.sms` | one GC ion trap, full scans |
| Shimadzu | `.lcd`, `.qgd` and `.gcd` | LCMS-2020, LCMS-8060NX, LCMS-9030, LCMS-IT-TOF, GCMS-QP2010, GCMS-TQ8040, GCMS-TQ8050 |
| PNNL | `.uimf` | drift tube and SLIM ion mobility instruments with a TOF |
| LECO | `.peg`, `.smp` | Pegasus GC-MS and GCxGC-MS (Pegasus HT, 4D and BT), ChromaTOF 4 and 5 |
| MOBILion | `.mbi` | SLIM ion mobility with an Agilent 6545 or 6546 |
| TOFWERK | `.h5` of TofDaq | PTR-TOF and icpTOF |
| Elementar, Isoprime | `.iarc` of ionOS and IonVantage | one isotope-ratio instrument with an elemental analyser |
| IONTOF | `.itm`, `.ita`, `.itmx`, `.itax` of SurfaceLab 6 and 7 | TOF.SIMS 5 and hybrid SIMS with an Orbitrap |
| Others | `.epos`, `.RHIT`, `.bin`, `.mcd`, `.im`, `.sac`, `.datx`, `.icp`, `.op` | atom probe, MIBIscope, Hyperion, NanoSIMS, Quadstar, Advion expression CMS, Agilent 7500 ICP-MS, SHRIMP; folders of Nu Instruments ICP-TOF: one or two files each |
| Open formats | `.mzML`, `.mzXML`, `.mzData`, netCDF/AIA `.cdf`, mzMLb, mz5, mzPeak, `.imzML` with its `.ibd` | any maker |
| JEOL | `MsData.FFC` with `MsData.FFT` | first AccuTOF, with a FastFlight digitizer |
| JEOL | `.jpf` and `.jsp`, the spectra that MassCenter exports | JMS-T100GC, JMS-T100GCV, JMS-T100LC, JMS-T100LP |
| Open formats | JCAMP-DX `.jdx`, `.dx` with mass spectra | any maker |
| Open formats | GAML `.gaml`, AnIML `.animl`, `.spc` of GRAMS, mzDB | converters of MassLynx and Xcalibur, AnIML 0.90, mzDB of a Q Exactive |
| G.A.S. | `.mea`, `.mea.gz` | FlavourSpec GC-IMS: chromatograms |
| Hiden Analytical | `.dat` of MASsoft with its `.scn`, `.exp` and `.env` | HAL RC gas analysers: traces and mass sweeps |
| Shimadzu | `.run` with its `.raw` and `.cal` | Axima Resonance (MALDI): MS, MS2 and MS3 spectra |
| Any maker | spectra saved as text: MGF, MS2, DTA, PKL, two columns | peak lists of older instruments, MALDI spectra |
| ULVAC-PHI | `.raw` of WinCadence | TRIFT TOF-SIMS: one file |
| PerkinElmer | `.raw` of TotalChrom | gas chromatographs with FID or TCD: chromatogram |

For many of these models we have only one or two files, often with no independent check. A second file from the same model is useful too.

## What we are missing

These are the files we would most like to see:

- **SCIEX**: `.wiff` from X500 instruments (with their `.wiff.scan`), methods with more than one period that record spectra, MS3, and any SCIEX 7500 file.
- **Thermo**: Orbitrap Astral and Ascend; TSQ Quantis and Fortis; ISQ single quads; very old `.raw` files.
- **Varian**: `.sms` files with MS/MS or selected ion scans, and any file from a 4000 series ion trap.
- **Shimadzu**: the `.lcd` files that mzLab still refuses (some LabSolutions versions).
- **Agilent**: 6470 and 6495 triple quads, 6546 and 6560 Q-TOF.
- **Waters**: Xevo TQ files together with the values MassLynx or TargetLynx shows for them, ion mobility runs, and `.uep` packages of UNIFI with ion mobility, MRM or a UV detector.
- **Any maker**: a file that mzLab opens with an error, opens in part, or opens with values that differ from the instrument software.

Two kinds of file cannot be read whatever we receive, because they are encrypted: SCIEX `.wiff2` and Thermo Qtegra `.imexp`. Export the first to mzML and the LabBook of Qtegra to CSV, with the instrument software. For a `.wiff2`, if ProteoWizard is installed, the desktop app has a button in the notice that converts it and opens the result, or you can run `mzlab-cli file convert FILE.wiff2 --out FOLDER`.

## How to offer a file

When you open a file of a version mzLab has never met, a small window asks what you want to share: "Info" (version and instrument), "Header" (how the file is built, with the text blanked) or "Whole file", which opens the form below. You can read the exact text before you send it. [Privacy](privacy.md) lists what each choice sends.

1. Open the ["Offer a file" form](https://github.com/mzCommons/mzlab/issues/new?template=file-offer.yml). In mzLab, the "Donate this file" link next to a read error opens it with the format, size, version and error already filled in. It never puts in the file name or a path.
2. Give the file in the box "The file, or a link to download it". The file is required.
   - **Attach it.** Drag it into the box. GitHub takes files up to 25 MB and only some types (for example `.zip`, `.gz`, `.csv`, `.txt`, `.pdf`). Put an instrument file, or a folder (`.D`, `.d`, Waters `.raw`), in a `.zip` first. Keep the `.wiff` together with its `.wiff.scan`.
   - **Or paste a link.** For a bigger file, upload the `.zip` to your cloud drive, WeTransfer or your institute server and paste the link, for example `https://example.org/my-file.zip`. Keep it online until we say we have the file.
3. Tick the declaration and send the form.

The most useful package is the raw file plus, if you can, the mzML that the instrument software or MSConvert wrote from it. With both we can compare every spectrum.

**The file becomes public.** The issue is a public page: anyone can download an attached file or the file behind a link. A file offered in the form is released under CC0, and this cannot be undone. If the file is private or under a confidentiality agreement, do not use the form. Write in the [Offer files](https://github.com/mzCommons/mzlab/discussions/new?category=offer-files) discussion and do not attach it: we reply with another way to send it, and the file stays in a private collection.

## Before you send it

- **You must have the right to share it.** If the data belong to your lab, your employer or a client, ask them first. Do not send files covered by a confidentiality agreement.
- **No personal data.** No patient or donor data. Rename samples that carry a person's name (`blank`, `std 1`, `sample 3` is enough), and check the comment fields of the method and the sequence. A blank, a standard or a test mix is ideal.

The form has one box. It says you may share the file, that it holds no personal data, and that it becomes public under CC0. The [legal notes](../../LEGAL.md#files-you-share) say what we promise in return.

## What happens to the file

- It is kept unchanged, with its SHA-256 fingerprint, in a private collection that the tests read (`tools/library.py`). The original is never edited.
- A small cut of a file from the form may become a public test file. Nothing from a private file (offered in the discussion) appears in public: at most its format, instrument model and scan count.
- We say on the issue what we found, and when a release reads the file. This is a volunteer project, so there is no deadline.
- If you wrote a name in the form, it goes on the [thanks page](../community/thanks.md).
