# What mzLab keeps in your browser

mzLab has no account and no server for your data. What it needs to remember stays in your browser, on this computer. This page lists every stored item, the reason for it and how long it lasts. mzLab does not send these items anywhere and does not use them to count visits. There are two exceptions, both your choice: the diagnostic fields you select in a report, and the key of an assistant provider, which goes to that provider. mzLab sets no cookies.

**How to remove it**

- **Settings** (the gear), then **Forget everything**: removes everything on this page, after a question.
- Choose **New session**, then **Close the files** to remove the loaded samples and their indexes. Your drawings, lists, libraries and settings stay.
- **New session**, then **Restart app**: removes what Close the files removes, and loads mzLab again from scratch.
- The site data in your browser settings: same effect as Forget everything.

"Until reset" below means until you use Forget everything or clear the site data. There is no expiry date. A browser can also delete site data by itself, for example when the disk is full. Safari does it after seven days of use without a visit to the site. After your first sample or saved work, mzLab asks the browser to keep the data. Firefox shows you the question; the other browsers decide alone and can refuse. So this is not a backup: export the results you need. Files you exported, your originals and your browser history are outside mzLab and are not removed.

On a shared computer, use Forget everything when you finish. The next person who opens mzLab in the same browser profile can see what is stored.

## Samples and results

Kept in the browser's private file storage (OPFS). They hold your data.

| Item | What it holds | Why | How long |
|---|---|---|---|
| `mzlab/files` | Copies of the samples you loaded, with their file names | A reload opens them again without asking | Until you remove the sample, or until reset |
| `mzlab/idx`, `mzlab/tiles` | Index and map of each sample | Large samples open quickly | Removed with the sample. An index left without its sample goes after a week |
| `mzlab/warm` | Notes on samples prepared in advance | They open quickly when you choose them | Until you open or remove the sample, or until reset |
| `mzlab/conv` | mzML made from a vendor file or a zip | Reading works on this copy | Leftovers older than a day are removed at the next conversion |
| `mzlab/feat`, `mzlab/flow` | Feature tables and Flow results | You can reopen a result without a new calculation | Until reset |
| `mzlab/export` | A large export while it downloads | The export does not have to fit in memory | 10 minutes. Leftovers go after an hour, at the next large export |
| `librerie` | Spectral libraries you added | You add a library once | Until you remove the library, or until reset |
| `normative-imported` | Regulatory lists you imported | You import a list once | Until reset |

## Your work

| Item | Where | What it holds | Why | How long |
|---|---|---|---|---|
| `mzlab_lab` | IndexedDB | Notebook with drawing, integrations, notes and open panels, your lists, your molecules, the names of the stored files, the folder you pointed to | Your work is there after a reload | Until reset. "Files" removes only the part about files |
| `mzlab.nbpending` | localStorage | A copy of the last notebook changes | Changes made while the page closes are not lost | Until the notebook is saved |
| `mzlab-libs`, `mzlab-libdir` | IndexedDB | Libraries when the file storage is missing, and the library folder you chose | You choose them once | Until reset |
| `mzlab.contaminants`, `mzlab.qaqc`, `mzlab.reference`, `mzlab.mylab.spectra` | localStorage | Contaminant rows, control ions, reference values and spectra you saved | You enter them once | Until reset |
| `mzlab.library.review.v1.*`, `mzlab.target.review.v1.*`, `mzlab.tabui.decisions`, `mzlab.tags.*`, `mzlab.infg.frag` | localStorage | Your decisions, notes, tags and fragment drawings. They can include file and compound names | A review can stop and continue later | Until reset |
| `mzlab.attributio.reviewer`, `mzlab.fair` | localStorage | The names and details you typed in the review and open-data forms | The form is filled in next time | Until reset |
| `mzlab.filekind` | localStorage | File names with the experiment type you set by hand | The choice stays with the file | Until reset |
| `mzlab.combo.*`, `mzlab.pal.pins` | localStorage | The last 10 texts typed in some fields, such as names and formulas, and the searches you pinned | You can pick them again | Until reset |
| `mzlab.last.choices` | localStorage, desktop app | View choices of the last session | "Reopen last session" | Until the next session replaces it |

## Settings

All in localStorage, until reset. They hold choices, not measurements.

| Item | What it holds |
|---|---|
| `mzlab.prefs`, `mzlab.a11y`, `mzlab-theme`, `mzlab-labels`, `mzlab.set.*` | Colors, font, contrast, labels, open groups of the settings |
| `mzlab.bar.lr`, `mzlab.bar.hr`, `mzlab.bar.side`, `mzlab.bench.info`, `mzlab.flgrp`, `mzlab.layout.recent`, `mzlab.manint.open` | Side bar, information bar, groups of the file list, recent layouts with the names you gave them |
| `mzlab.peaks`, `mzlab.int.split.depth`, `mzlab.map`, `mzlab.tunit`, `mzlab.kmd`, `mzlab.masscal`, `mzlab.pca`, `mzlab.pfas`, `mzlab.profile`, `mzlab.blank`, `mzlab.comp` | Parameters of the charts and tables |
| `mzlab.calc`, `mzlab.calc.inline`, `mzlab.addloss.calc` | Options of the mass calculator |
| `mzlab.tabui.chips.*`, `mzlab.tabui.cols.*` | Filters and columns of the result tables |
| `mzlab.contaminants.on`, `mzlab.contaminants.excluded`, `mzlab.lists.active`, `mzlab.normative.sel` | Contaminant and regulatory lists in use |
| `mzlab.lib.defaults`, `mzlab.lib.folder`, `mzlab.lib.thresholds`, `mzlab.libwhat.dock`, `mzlab.libwhat.size` | Library choices, match thresholds, size of the library window |
| `mzlab.draw.boxes`, `mzlab.draw.font`, `mzlab.draw.tabs`, `mzlab.draw.tools` | Layout of the drawing page |
| `mzlab.pal.recent` | The last commands you used from the command palette |
| `mzlab.llm`, `mzlab.llm.consensus` | Assistant: settings and consent. Written only if you turn it on |

## Notices already shown

All in localStorage, until reset. Without them the same notice would come back at every visit.

| Item | What it holds |
|---|---|
| `mzlab.tour.lr`, `mzlab.opening.imported`, `mzlab.browserNotice`, `mzlab.newfile.asked` | Guided tour, start page and browser notice already seen, file versions already asked about |
| `mzlab.rel.last`, `mzlab.rel.seen`, `mzlab.rel.box.seen`, `mzlab.rel.box.at`, `mzlab.rel.pending`, `mzlab.rolled.seen`, `mzlab.upd.bad`, `mzlab.upd.reopen` | Date of the last update check, the versions already announced, and whether the session reopens after an update |
| `mzlab.logo.gold` | A color of the logo |

## How the program runs

| Item | Where | What it holds | Why | How long |
|---|---|---|---|---|
| `mzlab.session`, `mzlab.session.row` | localStorage | A mark that samples are open, and the layout of the toolbar with the label of the selected file | The page opens at its final size | Until the last sample is removed |
| `mzlab.spectrumPrefs.*`, `mzlab.spectrumEpoch` | localStorage | View of each spectrum panel under a random number | Two tabs do not overwrite each other | Until "Files" or reset |
| `mzlab.migrated`, `mzlab.launches` | localStorage | A mark, and the number of starts on this browser | At the third start mzLab deletes the items saved under its old name (`qqq.*`). The number is not sent | Until reset |
| `mzlab.memBudget.log` | localStorage | The last 40 choices of the memory limit, with the memory and processor count the browser reports | To explain a memory problem | Until reset |
| `mzlab.memBudget` | localStorage | A memory limit set by hand in old versions | mzLab only deletes it | Removed at start |
| `mzlab.admin`, `mzlab.dev.*` | localStorage | Switches for developers | Not present in normal use | Until reset |
| `mzlab.run`, `mzlab.coiReload`, `mzlab.engineRecover`, `mzlab.memProbe`, `mzlab.memLevel`, `mzlab.phone`, `mzlab.unopen`, `mzlab.home.season.*` | sessionStorage | Marks of this visit: restart already tried, memory test, phone view, groups of files already asked about, order of the pictures on the start page | The page does not repeat a step after a reload | Until you close the tab |
| `mzlab.bg.off`, `mzlab.build.on`, `mzlab.build.last`, `mzlab.build.seen`, `mzlab.light` | localStorage | Settings of old versions | mzLab only deletes them | Removed at start |
| `mzlab-app-*`, `mzlab-big-*`, `mzlab-opz` | Cache storage | A copy of the program. No data of yours | mzLab opens quickly and works offline | Replaced by the next version, or until reset |
| `mzlab-libs` | Cache storage | Public compound and regulatory packages you downloaded | You download them once | Until reset |
| `mzlab_llm` | IndexedDB | The key of an assistant provider, encrypted. Written only if you choose to keep it | You type it once | Until you press "Forget key", or until reset |

## Desktop app

The app window uses the same settings. Samples are read from your disk. The notebook is kept in the data folder of the app. A new start begins without samples and offers "Reopen last session".

If the app ends by an error, it leaves a short note in the same folder (`crash.txt`, the last 5): time, versions, kind of the running job and place in the program. No file names, paths or data. "Report a bug" shows the notes of the last 30 days. You can untick them, and nothing is sent by itself. The file `running` only says that the app is open.
