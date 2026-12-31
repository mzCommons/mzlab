//! The `--help` text of `mzlab-cli file convert`.

pub(crate) const HELP: &str = "mzlab-cli file convert: vendor files to indexed mzML, the step convert.mzml of the Flow page.

usage: mzlab-cli file convert INPUT... --out FOLDER [--sample LIST] [--name file|sample] [--compression KIND] [--zlib N] [--numpress] [--keep-origin] [--peaks WHICH] [--spectrum TYPE] [--dad-delay D] [--workers N] [--report FILE.json] [--json] [--dry-run] [--fresh] [--msconvert PATH] [--set conv.NAME=VALUE...]

  INPUT...             a file, a maker's folder (.D, .d, .raw) or a folder to look through; a .wiff is taken with its .wiff.scan, an .imzML
                       with its .ibd, a .dx with its .MSScan.bin and .MSPeak.bin, and a dataset with several samples gives one mzML per sample
  --msconvert PATH     for a .wiff2 without .wiff and .wiff.scan: the msconvert of ProteoWizard you installed, which converts it (default:
                       MZLAB_MSCONVERT, the PATH, the Windows install folders, else on Mac and Linux a ProteoWizard Docker image already pulled); mzLab does
                       not read .wiff2 and ships no converter
  --out FOLDER         where the mzML files are written: NAME.mzML (NAME-ID.mzML for the sample ID of a dataset with several); the cache is in
                       FOLDER/.convert. A name that ends in .mzML is a file, not a folder: exit 2, unless that folder exists
  --sample LIST        only these samples of a dataset with several (.wiff): ids and ranges, 1,3,5 or 2-4; the others are not read. The mzML of a
                       sample is the same bytes as in a run without it. An id the dataset does not have stops the run (exit 5); a dataset with one
                       sample is converted as it is. `mzlab-cli sample select FILE --sample LIST` checks a list without converting
  --name WHICH         how the mzML is called: file (default: the name of the file, NAME-ID for the sample of a dataset with several; two
                       inputs of equal name, case aside, get a K- prefix) or sample (the sample name, cleaned to a safe file name: SAMPLE.mzML;
                       equal names, case aside, become SAMPLE-ID.mzML, a dataset with one sample SAMPLE-N.mzML; a name with nothing usable keeps
                       the default). Each change is a `note:` line on stderr; a file already in --out not written for the same input is exit 2
                       unless --fresh; the bytes of the mzML do not depend on its name
  --compression KIND   standard (zlib level 2, default), smallest (zlib and MS-Numpress) or none (uncompressed): the short form of the two options below
  --zlib N, --numpress zlib level of the arrays, 0 (none) to 9 (smallest), default 2; MS-Numpress coding of m/z and intensities
  --keep-origin        keep the folder, computer and user names of the file in the mzML; default: the file name only
  --peaks WHICH        the peaks written: file (those of the file, default; a profile file keeps its points and the run warns), profile (the
                       points of the profile) or mzlab (centroids of mzLab)
  --spectrum TYPE      the spectrum-type term of the mzML, the points do not change: auto (default: what the reader says, but sparse data, isolated
                       ion counts with no continuous trace, are written as centroid MS:1000127), centroid or profile (every spectrum as asked).
                       The decision is told on stderr (`spectrum type: INPUT: ...`) and kept as `spectrum_type` in the provenance and in the --report;
                       when you asked or auto changed the reader's flag it is also in the run of the mzML (userParam `mzLab spectrum type`)
  --dad-delay D        moves the UV (DAD/PDA) traces onto the MS clock, MS time = UV time + D: auto (the `dad delay` estimate; 0 and a warning when
                       no UV peak matches the TIC) or signed minutes. Off by default (times as acquired, same bytes). Logged on stderr, as `dad_delay`
                       {min, source, peaks, corr, warnings} in the --report and in the run of the mzML (userParam `mzLab dad delay`)
  --workers N          files converted at once (default: the cores but one, 1 to 4, fewer when the memory budget of the computer does not give
                       each its share, with a note; the bytes written do not depend on it)
  --report FILE.json   the convert/1 document in a file: {schema, dry_run, out, items}, one item per input: input, output, sha256, spectra, seconds, skipped,
                       conversion, warnings, spectrum_type (centroids with --peaks mzlab); or input, error, cause, label
  --json               the same convert/1 document on stdout instead of the list of mzML files; a non-zero exit gives one error/1 that carries it as `report`
  --dry-run            checks the inputs, the samples and the settings and says what would be converted (input, output, sample_id, reader, input_bytes)
                       without writing anything
  --fresh              converts every file again; without it a file already converted from the same bytes, with the same parameters and the same
                       program is not converted again
  --set conv.NAME=V    a parameter of the step convert.mzml (zlib_level, numpress, peaks, spectrum, dad, dad_delay); the options above are the short forms
  --help               this text

progress goes to stderr (one line per file), stdout lists the mzML files; exit codes: 0 done, 1 a file failed (the others are written), 2 usage, 3 a file was written with scans missing (conversion/1 partial; a
warning line names it), 4 an input is missing or holds nothing to convert, 5 a --sample id the dataset does not have; an input that is an mzML already is exit 4";
