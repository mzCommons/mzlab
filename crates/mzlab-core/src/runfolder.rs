//! The files that make their folder one run whatever its name: a run whose `.d` or `.raw` was lost when the folder was renamed or packed. One list for the entries of
//! an archive (`zipread.rs`) and the folders on the disk (`folder.rs` of mzlab-lettori); the page has its own in `agilent-d.js` and `waters-raw.js`.

/// The main file of a ChemStation, Bruker or Waters run. A MassHunter run is known by its `AcqData`.
pub const RUN_FILES: [&str; 7] = [
    "data.ms",
    "msd1.ms",
    "analysis.tdf",
    "analysis.tsf",
    "analysis.baf",
    "analysis.yep",
    "_func001.dat",
];

/// The other files of a Bruker run that its readers take.
const COMPANIONS: [&str; 7] = [
    "analysis.tdf_bin",
    "analysis.tdf-wal",
    "analysis.tsf_bin",
    "analysis.tsf-wal",
    "calibrator.ami",
    "calibration.sqlite",
    "chromatography-data.sqlite",
];

/// How the names of the files of a Waters run start.
const WATERS: [&str; 6] = [
    "_func",
    "_chro",
    "_extern.inf",
    "_header.txt",
    "_inlet.inf",
    "_history.inf",
];

/// Where in the path of a file (its `parts`, in lower case) the folder of its run is, when the name of the folder does not say it: the one that holds `AcqData`, or
/// the one a file of a Bruker, Waters or ChemStation run lies in.
pub fn run_folder(parts: &[&str]) -> Option<usize> {
    let (file, dirs) = parts.split_last()?;
    let of_a_run = RUN_FILES.contains(file)
        || COMPANIONS.contains(file)
        || WATERS.iter().any(|w| file.starts_with(w));
    let holds = dirs.iter().position(|d| *d == "acqdata");
    holds
        .or(of_a_run.then_some(dirs.len()))
        .and_then(|i| i.checked_sub(1))
}
