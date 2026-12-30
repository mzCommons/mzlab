# Known limits

- MRM areas, library searches and feature tables (Flow included) have not been compared with other programs on public data yet. [What is validated](https://github.com/mzCommons/mzlab/blob/main/docs/users/validation.md) gives the check of each function. Before you publish, compare a few areas, m/z and RT with the software of your instrument.
- Some instrument files open but have not been compared with an independent converter. The [reader coverage](https://github.com/mzCommons/mzlab/blob/main/docs/reader-coverage.md) table says which.
- **Library names are less reliable in negative mode.** On public mixtures of standards (MetaboLights MTBLS2207 on an Orbitrap, MTBLS14343 on a Q-TOF) with the MassBank library, Flow put the right compound first for only 11% to 36% of the [M-H]- standards it could have named. Most of the others got no name. Of the names it gave, 67% to 100% were right. On the Orbitrap series every wrong negative name was an isomer with the same formula, some at level 2a. Positive mode ranged from 22% to 86% right first across these and other public series, so check every name that matters against a standard.
- At unit resolution, different compounds can have the same m/z. At any resolution, isomers have the same formula and the same m/z. Confirm a name with the retention time and the MS² spectrum of a standard.
- Chromium-based browsers are tested thoroughly; Firefox and Safari pass the essential automated tests.
- On a phone, use a computer or a tablet for Data, Drawing and Flow.
- The interface is in English only.

## Support

Report problems and ideas through the [issues](https://github.com/mzCommons/mzlab/issues/new/choose) or with "Report bug" and "Suggest" under the "i" button of the program. A reply can take a few weeks.
