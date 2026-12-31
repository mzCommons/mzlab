# Legal notes

What mzLab is for, what it sends over the network, and the terms for the files you share. The license of the code is in [`LICENSE`](LICENSE) (MIT); third-party material and its licenses are in [`THIRD-PARTY-LICENSES.md`](docs/licenses/THIRD-PARTY-LICENSES.md).

## Intended use and no warranty
- mzLab is research and teaching software. It is not a medical device and is not meant for diagnostic, clinical or forensic decisions, nor as the sole basis of a regulatory or legal compliance decision.
- It is provided "as is", without warranty of any kind, as the MIT license states. Check important results against the instrument software or another validated method; which readers have been compared with an independent converter is in [`docs/reader-coverage.md`](docs/reader-coverage.md).
- The regulatory lists in `mzlab/data/regulatory/` are copies of public texts for convenience: only the official publications are authoritative.

## Independence and trademarks
mzLab is an independent project. It is not affiliated with, endorsed by or sponsored by any instrument maker, software company or data provider named in the program or in this repository.

Thermo Fisher Scientific, Orbitrap and Xcalibur; SCIEX, QTRAP and Analyst; Agilent and MassHunter; Waters and MassLynx; Bruker and timsTOF; Shimadzu; and every other product or company name used here are trademarks or registered trademarks of their owners. They are used only to say which files, instruments or programs mzLab works with or was compared with.

## Instrument file formats
- The readers of instrument files are written for interoperability from the observation of files and of public documentation. They contain no code, library or SDK of an instrument maker, and none is distributed with mzLab.
- Reference files for comparison are made outside mzLab with the instrument makers' own conversion tools, under their licenses. No vendor code enters this repository, the site, the desktop app or the CI.
- Formats protected by encryption (for example SCIEX `.wiff2`) are not read and no protection is circumvented: such files must be exported to an open format with the instrument software. For a `.wiff2`, `mzlab-cli file convert` and the button of the desktop app can also start the ProteoWizard `msconvert` that you installed yourself, under its licenses and the vendor's; mzLab ships no part of it.

## Privacy
Your files are opened and analysed on your computer and sent nowhere; there is no account, no analytics and no tracking cookie. What stays in the browser, what GitHub Pages (the host) logs and what the desktop app connects to are in [`docs/users/privacy.md`](docs/users/privacy.md). Network functions you start yourself: library and list packages downloaded from the same site; links that open external sites (PubChem, BioTransformer and similar) with your search in the address; a bug report, which you can paste into a blank GitHub issue or publish through the project's form host (named in the privacy page) as a public issue. The optional assistant is off by default and sends a request only after you turn it on and give consent; raw files are never sent.

## Files you share
People can offer instrument files so that mzLab learns to read more instruments ([how](docs/users/send-files.md)). mzLab never uploads a file by itself: the "Donate this file" link only opens a public form on GitHub, which you read and submit yourself, and you attach the file or paste a link to it there.
- By offering a file you declare that you have the right to share it (your lab, employer or client agrees where needed), that it holds no personal data, and that no confidentiality agreement or contract forbids sharing it. The project relies on that declaration and cannot check it.
- **Offered in the form: public (CC0).** The issue is a public page, so the file is public from the moment you send it. It is released under [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/), so anyone may use it for any purpose without asking. Once published this cannot be withdrawn: a file can be taken out of the repository, but copies made in the meantime stay out there.
- **Private files are not offered in the form.** To offer a private or confidential file, write in the "Offer files" discussion without attaching it. The file then stays in the maintainer's private test collection, is used only to test the readers, and is never published. Only facts that say nothing about the samples (format, instrument model, number of scans) may appear in public test reports. You can ask for it to be deleted at any time in the same discussion.
- Names appear on the [thanks page](docs/community/thanks.md) only when the donor wrote one in the form.
- If a file turns out to hold personal or confidential data, it is removed as soon as we know.

## Spectral libraries and data
Library packages keep the license and the attribution of every record (MassBank records under CC0, CC BY, CC BY-SA or Data licence Germany – attribution – Version 2.0 (BfG records, with provider, license link, record link and the note that mzLab changed them); records with a non-commercial license are left out). Packages from PubChemLite, NORMAN SusDat and PubChem Transformations carry their CC BY 4.0 attribution. Details in [`THIRD-PARTY-LICENSES.md`](docs/licenses/THIRD-PARTY-LICENSES.md). The example files in `mzlab/web/esempi/` are laboratory example files of the project (CC0 1.0), except `GC-EI.mzML`, a cut of a public run by Évila Damasceno (University of Aveiro, Zenodo 10.5281/zenodo.8312045, 2023) under CC BY 4.0 (credit in `THIRD-PARTY-LICENSES.md`). The HRMS pair are cuts of the project author's own series (full series: Zenodo 10.5281/zenodo.22798554, CC BY 4.0); the cuts here are CC0 1.0.

## Contact
A rights holder who thinks something here is wrong, or who wants a file removed, can open an [issue](https://github.com/mzCommons/mzlab/issues/new) or write in [Discussions](https://github.com/mzCommons/mzlab/discussions). It will be looked at and corrected promptly. Security problems go through [`SECURITY.md`](.github/SECURITY.md).
