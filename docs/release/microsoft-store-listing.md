# Microsoft Store: what to write in Partner Center

Every field of the first submission, in the order of the Partner Center pages. Copy the text from the blocks. The steps around it (account, package, settings of the repository) are in [`docs/agenti/microsoft-store.md`](../agenti/microsoft-store.md). `tests/test_store_msix.py` checks the length limits. When a function changes, change the text here first, then in Partner Center.

## 1. Pricing and availability

| Field | Answer |
|---|---|
| Markets | All markets, future ones included |
| Audience | Public |
| Discoverability | Available in the Store and discoverable |
| Schedule | As soon as it passes certification, no end date |
| Base price | Free |
| Free trial, sale prices | None |
| Organizational licensing | Leave both options as they are: schools and laboratories can install it for many computers |

## 2. Properties

| Field | Answer |
|---|---|
| Category | Productivity (Microsoft gives «data viewing and sorting» as an example of it). No subcategory |
| Does this product access, collect or transmit personal information? | Yes. A desktop program can read files that hold it, and a report sent by the user leaves the computer |
| Privacy policy URL | `https://github.com/mzCommons/mzlab/blob/main/docs/users/privacy.md` |
| Website | `https://mzcommons.github.io/mzlab/about/` |
| Support contact | `https://github.com/mzCommons/mzlab/issues/new/choose` |
| System requirements | Keyboard and mouse: minimum. Touch: recommended. The others: not specified |

Product declarations:

| Declaration | Answer | Why |
|---|---|---|
| Purchases outside the Microsoft Store commerce system | No | Nothing is sold |
| Tested to meet accessibility guidelines | No | The keyboard and the contrast are tested, Narrator and Magnifier on Windows are not. Microsoft asks for both |
| Can be installed to alternate drives or removable storage | Yes | |
| Windows can include the data in automatic backups to OneDrive | No | The app keeps indexes and recent results of laboratory files |
| Record and broadcast clips of this game | No | Not a game |
| Supports pen and ink input | No | A pen works as a mouse, there is no ink |
| Incorporates generative AI features | **Yes** | The optional assistant (Settings, off by default). Store policy 11.16 asks for this answer and for a sentence in the description |

## 3. Age ratings

Product type: utility, productivity, communication or other. The questionnaire can change its words. These facts answer it:

- No violence, fear, sexual content, nudity, gambling, bad language, drugs, alcohol or tobacco. Chemical names and structures appear only as the user's own data.
- Users cannot talk to each other or share content inside the app.
- The app does not read or share the position of the computer.
- Nothing is bought in the app, and there are no rewards, coins or tokens.
- It is not a web browser, a search engine or a news app.
- Generative AI: only the optional assistant, text only, about the user's own data and analysis plan. It is off until the user turns it on.

## 4. Packages

Upload `mzLab-X.Y.Z-x64.msix` from the artifact `mzlab-store-msix-X.Y.Z` of the `store` workflow. Device family: Windows Desktop only.

## 5. Store listing, English (United States)

### Product name

The name reserved in Partner Center: `mzLab` alone was taken. The package carries the same name (`STORE_NAME` in `tools/store_msix.py`). In the Start menu the app is called mzLab.

```text
mzLab Mass Spec
```

### Short description

```text
Free, open-source software for LC-MS and GC-MS data. Opens mzML and vendor raw files, draws chromatograms and spectra, integrates MRM peaks and screens high-resolution data. Your files stay on your computer.
```

### Description

```text
mzLab opens mass spectrometry data and lets you work on it without the software of the instrument. It is made for research and teaching, it is free, and its source code is public (MIT license).

FILES
It reads mzML and the raw LC-MS and GC-MS files of Thermo, SCIEX, Agilent, Waters, Shimadzu and Bruker instruments. No vendor software or library is needed. The list of the instruments tried for each format is in the documentation. If yours has not been compared with another program yet, check a few masses and areas first.

LOOK AT THE DATA
Chromatograms (TIC, BPC, extracted ions, MRM), spectra, UV traces and maps of retention time against m/z. Files can be drawn one over the other or one below the other. A right click on an ion draws its chromatogram or looks for its formula, and a right click on a chromatographic peak integrates it.

QUANTIFY
mzLab integrates MRM peaks in every file at once. It builds the calibration line from your standards and gives the concentration in each sample. The tables open in Excel.

SCREEN HIGH-RESOLUTION DATA
From Orbitrap and Q-TOF files it builds a table of features across the samples, removes what is also in the blank and proposes formulas from exact mass and isotopes. MS/MS spectra are searched in free public libraries or in your own.

RUN A WHOLE ANALYSIS
In the Flow page you join the steps of an analysis and run them on all your files. A saved plan gives the same result when you run it again. With the structure of a compound, Flow looks for its transformation products and draws how each one can form.

DRAW
A chemical editor draws molecules and transformation pathways, with formula and mass under each structure.

CHECK EVERY RESULT
Each result shows its parameters, scores and errors. Each automatic choice is written in a log. The decision stays with you.

PRIVACY
There is no account and no tracking. Your files are read on your computer and are not uploaded. The app works without internet.

OPTIONAL AI ASSISTANT
An assistant for the Flow page uses live generative AI. It is off by default. To use it, turn it on in Settings and give your consent. It works with a model on your computer, or with a provider for which you have a key. You can read what will be sent before it leaves, and you can withdraw the consent at any time. Its answers can be wrong. Report a wrong or unsuitable answer with "Report bug" under the "i" button. Everything else in mzLab works without it.

Example files are included, with a guided story that goes from the first chromatogram to a concentration.

The interface is in English. mzLab is an independent project. It is not made or approved by the instrument makers named here, and their names belong to them.
```

### What's new in this version

Leave the field empty in the first submission. From the second on, copy the main points of the release notes in plain words. Until then this is the text to start from:

```text
This version fixes problems found by users and opens more kinds of files. The full list of changes is on the release page of the project.
```

### Product features

One line for each field, without bullets.

```text
Opens mzML and the raw files of Thermo, SCIEX, Agilent, Waters, Shimadzu and Bruker instruments, with no vendor software
TIC, BPC, extracted ion and MRM chromatograms of many files, one over the other or one below the other
Spectra of one scan or of a time range, with background subtraction
Map of retention time against m/z, in 2D and 3D
MRM quantitation: integration of all files at once, calibration line and concentrations
Feature table of high-resolution series, with blank subtraction, PCA and Kendrick mass defect
Formulas proposed from exact mass and isotope pattern
Search of MS/MS spectra in public libraries or in your own
Analysis plans that you can save and run again on new files
Editor for molecules and transformation pathways
Tables for Excel, figures as PNG and SVG
Command line and MCP server included: type "mzlab cli" in a terminal
```

### Screenshots

Take them with `python3 tools/store_shots.py OUTDIR` from the version that is sent. Desktop, PNG, 2880 x 1620. Upload them in the order of their numbers.

### Captions of the screenshots

```text
Five runs of the same experiment: the chromatograms together, and the spectrum of the peak you click
MRM quantitation: the calibration line of the standards and the concentration in each sample
The fragments of one ion in a product ion scan
Every ion over time, as a map of retention time against m/z
A high-resolution run with the exact mass and the isotopes of each ion
Flow: the transformation products of a compound, found in all the files with their trend over time
The editor for molecules, with formula and mass under the structure
```

### Store logos

Upload the 1:1 app tile icon, 300 x 300 px (`app-tile-300.png`, written by `tools/store_shots.py`). Leave the other images empty: poster and box art are for games, the 16:9 hero art is optional.

### Search terms

```text
mass spectrometry
LC-MS
GC-MS
mzML
chromatogram
MRM quantitation
chemistry
```

### Minimum hardware

```text
64-bit processor (x64)
Screen of 1280 x 720 pixels
```

### Recommended hardware

```text
8 GB of memory or more for series of high-resolution files
Screen of 1920 x 1080 pixels
```

### Copyright and trademark info

```text
Copyright mzCommons and the mzLab authors. The names of instruments and companies belong to their owners.
```

### Additional license terms

```text
mzLab is distributed under the MIT License. The text of the license and of the licenses of the components is in the app, under the "i" button.
```

### Developed by

```text
mzCommons
```

## 6. Submission options

Publishing hold: publish as soon as it passes certification.

### Why the app needs runFullTrust

```text
mzLab is a desktop program (Win32, built with Tauri). It needs full trust to read the mass spectrometry files that the user opens from any folder, disk or network drive, including instrument formats that are folders with many files and files of several gigabytes. It also runs its own native analysis engine in the same process and offers the same functions as a command line ("mzlab cli"). It does not need administrator rights and installs no service or driver.
```

### Notes for certification

```text
No account, key or instrument is needed to test the app.

1. Start the app: in the Start menu its name is mzLab. In the empty window choose "Try example files", then "Follow the story". The example files are inside the package, so this works without internet. The story opens chromatograms, spectra, an MRM quantitation and a high-resolution run.
2. Click a peak in a chromatogram: its spectrum appears below. Right click a peak for the other commands.
3. Click "Drawing" at the top for the chemical editor and "Flow" for the analysis plans.
4. Optional: in a terminal, "mzlab cli --help" runs the command line of the same program.

Updates: this copy never updates itself. The Store is the only source of new versions.

Generative AI: an optional assistant is in Settings, off by default. It needs the user's own key of a provider or a model on the same computer. It cannot be tested without one of them, and the rest of the app does not depend on it. Users report unsuitable answers with "Report bug" under the "i" button.

Network: the app works offline. It connects when the user downloads a spectral library, sends a report or uses the assistant. For the libraries already installed it looks for newer files, at most once a week.
```
