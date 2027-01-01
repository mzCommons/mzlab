//! The `--help` of `file mzpeak`, `file mgf` and `file mzml`. Split from `mzpeak_cmd.rs` for the size limit.

pub(super) const MZPEAK: &str = "mzlab-cli file mzpeak: mzML and vendor files to mzPeak, the archive format of HUPO-PSI (draft 0.9).

usage: mzlab-cli file mzpeak INPUT... --out FOLDER [--sample LIST] [--name file|sample] [--peaks WHICH] [--spectrum TYPE] [--dad-delay D] [--workers N] [--keep-origin] [--force] [--json] [--dry-run]

  INPUT...       mzML files (also .mzML.gz), vendor files, makers' folders, or folders of them
  --out FOLDER   where NAME.mzpeak is written, one for each mzML or sample
  --force        replaces the .mzpeak files that are in FOLDER already; without it the run stops before it writes anything (exit 6)
  --json         the mzpeak-write/1 document on stdout: {schema, dry_run, version, out, items}; one item for each archive: input, output, sha256, bytes,
                 spectra, wavelength_spectra, chromatograms, points; or input, error, cause
  --dry-run      says which archives would be written, without writing anything
  --help         this text

For the inputs that are not mzML yet, the options of `file convert`: they become mzML first, in a work folder of --out that is removed at the end
  --sample LIST  which samples: 1,3,5 or 2-4
  --name WHICH   the archive is called after the file (default) or after the sample
  --peaks WHICH  the peaks written: file (default), profile or mzlab (centroids of mzLab)
  --spectrum TYPE
                 the type of the spectra: auto (default), profile or centroid
  --dad-delay D  moves the UV traces onto the MS clock: auto or signed minutes
  --workers N    files converted at once
  --keep-origin  keeps the folder, computer and user names of the file

The format is a draft: an archive says its version (0.9.0), and a reader of a later version may refuse it. Keep the original file. Every m/z, time and
intensity is kept with its number type. `mzlab-cli file convert` turns an .mzpeak back into mzML.

progress goes to stderr (one line per file), stdout lists the archives; exit codes: 0 done, 1 a file failed (the others are written), 2 usage, 3 written, but a vendor file was read in part
(a warning names it), 4 an input is missing or holds nothing to convert, 5 a --sample id the dataset does not have, 6 an archive exists (no --force) or cannot be written";

pub(super) const MGF: &str = "mzlab-cli file mgf: the MS/MS spectra of mzML and vendor files as MGF, as msconvert --mgf writes them.

usage: mzlab-cli file mgf INPUT... --out FOLDER [--sample LIST] [--name file|sample] [--peaks WHICH] [--spectrum TYPE] [--dad-delay D] [--workers N] [--keep-origin] [--force] [--json] [--dry-run]

  INPUT...       mzML files (also .mzML.gz), vendor files, makers' folders, or folders of them
  --out FOLDER   where NAME.mgf is written, one for each mzML or sample
  --force        replaces the .mgf files that are in FOLDER already; without it the run stops before it writes anything (exit 6)
  --json         the mgf-write/1 document on stdout: {schema, dry_run, out, items}; one item for each file: input, output, sha256, bytes, spectra,
                 skipped, points; or input, error, cause
  --dry-run      says which files would be written, without writing anything
  --help         this text

For the inputs that are not mzML yet, the options of `file convert`: they become mzML first, in a work folder of --out that is removed at the end
  --sample LIST  which samples: 1,3,5 or 2-4
  --name WHICH   the MGF is called after the file (default) or after the sample
  --peaks WHICH  the peaks written: file (default), profile or mzlab (centroids of mzLab)
  --spectrum TYPE
                 the type of the spectra: auto (default), profile or centroid
  --dad-delay D  moves the UV traces onto the MS clock: auto or signed minutes (MGF holds no UV)
  --workers N    files converted at once
  --keep-origin  keeps the folder, computer and user names of the file

One block BEGIN IONS ... END IONS for every spectrum of MS level 2 or more with a precursor: TITLE (the title or the id), SCANS, RTINSECONDS, PEPMASS
(m/z and intensity), CHARGE, IONMODE, then the peaks as the mzML has them (profile stays profile: --peaks mzlab picks them). `skipped` counts the MS/MS
spectra with no precursor. A file with no MS/MS spectrum fails.

progress goes to stderr (one line per file), stdout lists the files; exit codes: 0 done, 1 a file failed (the others are written), 2 usage, 3 written, but a vendor file was read in part
(a warning names it), 4 an input is missing or holds nothing to convert, 5 a --sample id the dataset does not have, 6 a file exists (no --force) or cannot be written";

pub(super) const MZML: &str = "mzlab-cli file mzml: an mzML written again with a new index and the names of the vocabulary of today.

usage: mzlab-cli file mzml INPUT... --out FOLDER [--force] [--json] [--dry-run]

  INPUT...       mzML files (also .mzML.gz), or folders of them; a vendor file is for `mzlab-cli file convert`
  --out FOLDER   where NAME.mzML is written, one for each input; the originals stay as they are
  --force        replaces the .mzML files that are in FOLDER already; without it the run stops before it writes anything (exit 6). Never replaces an input
  --json         the mzml-write/1 document on stdout: {schema, dry_run, out, items}; one item for each file: input, output, sha256, bytes, spectra,
                 chromatograms, lost, cut, counts, ids, terms; or input, error, cause
  --dry-run      says which files would be written, without writing anything
  --help         this text

The elements are copied, not read and written back: every spectrum, chromatogram, array, parameter and instrument stays as it is. New are the index and its
checksum, the wrong `count` values (`counts`), the repeated or missing ids (`ids`), the old names of terms (`terms`), the encoding (UTF-8) and one
processingMethod that records the rewrite. A file cut short or damaged keeps every whole spectrum and chromatogram: `lost` counts the others, `cut` says that
the file ended before its end. One whose arrays cannot be decoded (broken base64 or zlib, m/z and intensity of two lengths) is left out and counted too.
`mzlab-cli file validate` checks the result.

progress goes to stderr (one line per file), stdout lists the files; exit codes: 0 done, 1 a file failed (the others are written), 2 usage, 3 written, but an input was damaged
(a warning says what is missing), 4 an input is missing or is not an mzML, 6 a file exists (no --force) or cannot be written";
