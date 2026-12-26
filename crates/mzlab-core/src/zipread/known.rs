//! Which files of an archive are kept, by their names (`zipread.rs`, `known`).

/// Suffixes of the files the readers open (the page's table `formati-noti.js`, the readers' `estensioni`).
pub(super) const KNOWN: &[&str] = &[
    ".mzml",
    ".mzxml",
    ".mzml.gz",
    ".mzxml.gz",
    ".mzdata",
    ".mzdata.xml",
    ".mzmlb",
    ".mz5",
    ".imzml",
    ".ibd",
    ".mzpeak",
    ".raw",
    ".meth",
    ".wiff",
    ".wiff.scan",
    ".cdf",
    ".nc",
    ".lcd",
    ".qgd",
    ".uimf",
    ".mbi",
    ".t2d",
    ".jpf",
    ".jdx",
    ".jcamp",
    ".spc",
    ".gaml",
    ".animl",
    ".mea",
    ".mzdb",
    ".run",
    ".cal",
    ".xms",
    ".sms",
    ".gcd",
    ".unt",
    ".u2",
    ".arw",
    ".cmbx",
    ".ch",
    ".uv",
    ".dx",
    ".prm",
    ".dat",
    ".asc",
    ".res",
    ".result",
    ".dxf",
    ".cf",
    ".did",
    ".caf",
    ".scn",
    ".msscan.bin",
    ".mspeak.bin",
    ".msprofile.bin",
    ".dam",
    ".exp",
    ".lcm",
    "data.ms",
    "msd1.ms",
];

/// A text of spectra by its name. A `.dta` holds one spectrum and a `.txt` anything: those are opened only when they are picked themselves.
pub fn peak_list(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    let own = !l.split('/').any(|c| c == "__macosx" || c.starts_with("._"));
    own && [".mgf", ".ms1", ".ms2", ".pkl"]
        .iter()
        .any(|e| l.ends_with(e))
}
