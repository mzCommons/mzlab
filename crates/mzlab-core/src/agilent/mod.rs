//! Reader of Agilent MassHunter `.D` folders (GC/MS single quadrupole 5977, scan and SIM): `AcqData/MSScan.bin` is the index with one record per
//! scan, `AcqData/MSPeak.bin` the points. What was decoded from real files, how it was checked and what is NOT known (other detectors, LC/MS, MS/MS,
//! mobility, negative polarity) is written in `docs/agenti/agilent.md`. The folder is given as bytes of the small files and a reader of `MSPeak.bin`,
//! so the same code serves the browser (files picked from a folder) and the desktop.

mod audit;
mod datams;
mod doc;
pub mod info;
pub mod meta;
pub mod method;
mod peak;
pub mod quant;
pub mod reader;
mod run;
pub mod scan;

use crate::error::{Error, Result};
use info::{Contents, Device, Segment, Tree};
use method::AcqMethod;
pub use scan::ScanRec;

/// `ScanType` values seen: 1 full scan, 2 selected ions.
pub const SCAN_FULL: i32 = 1;
pub const SCAN_SIM: i32 = 2;

/// The files of the folder that are read whole (all small); `MSPeak.bin` is read by offset and only its size is needed here.
#[derive(Debug, Clone, Copy, Default)]
pub struct Files<'a> {
    pub ms_scan: &'a [u8],
    /// `data.ms`, the ChemStation file: the data of an older `.D` that has no `AcqData` (`ms_scan` empty); with `AcqData` it only adds its header to the metadata.
    pub data_ms: Option<&'a [u8]>,
    /// The member name of `data_ms` when it is not `data.ms`; `dataSim.ms`, the SIM half of a Scan/SIM run. Read by `agilent_ext` only: the engine refuses
    /// those runs (`reader::open`), so here they stay empty.
    pub data_name: &'a str,
    pub data_sim: Option<&'a [u8]>,
    /// `AcqData/MSScan.xsd`: the record layout of this file (the built-in layout of the GC/MS runs when it is missing).
    pub ms_scan_xsd: Option<&'a [u8]>,
    pub ms_peak_len: u64,
    pub ms_ts: Option<&'a [u8]>,
    pub devices: Option<&'a [u8]>,
    pub contents: Option<&'a [u8]>,
    pub ms_tree: Option<&'a [u8]>,
    pub acqmeth: Option<&'a [u8]>,
    /// Other small files of the folder, (path relative to the `.D`, bytes): `sample_info.xml`, `sequence.xml`, audit trail, `GC.ini`, `runstart.txt`... kept in `AgilentD::metadata`.
    pub others: &'a [(&'a str, &'a [u8])],
}

/// One run (one `.D` folder).
pub struct AgilentD {
    pub name: String,
    pub records: Vec<ScanRec>,
    pub segments: Vec<Segment>,
    pub device: Option<Device>,
    pub contents: Option<Contents>,
    pub tree: Option<Tree>,
    pub method: Option<AcqMethod>,
    /// Every name/value of the side files, with its origin (`meta::collect`), `Devices.xml`, `Contents.xml`, `MSTS.xml` and the method report included.
    pub metadata: Vec<meta::Item>,
    /// Names of `ScanRec::extra`.
    pub extra_names: Vec<String>,
    /// SHA-1 (hex) of each file given to `open`, by its path in the folder (`MSPeak.bin` is hashed while converting).
    pub file_sha1: Vec<(String, String)>,
    /// The points of every scan when the run comes from `data.ms` (m/z and abundances; `MSPeak.bin` does not exist then).
    pub(crate) inline: Option<Vec<(Vec<f64>, Vec<f64>)>>,
    /// Scans of a copy cut short that are left out (`scan::parse`): announced or begun in `MSScan.bin` but not whole in it or in `MSPeak.bin`.
    pub missing: usize,
    /// Scans whose index record is damaged, left out (`scan::parse`, `datams::parse`): the others are read.
    pub damaged: usize,
    /// Side members left out because they could not be read: `meta.damaged` in `warnings`.
    pub(crate) notes: Vec<String>,
}

/// `ScanType` of a QqQ MRM visit (the twin of `agilent_ext::lcms::SCAN_MRM`).
const SCAN_MRM: i32 = 256;

impl AgilentD {
    /// `name`: the folder name (`xxx.D`). A folder without `AcqData/MSScan.bin` is `err.file.notAgilentD`, an index that is not understood is `err.file.agilent`.
    pub fn open(name: &str, f: &Files) -> Result<AgilentD> {
        if f.ms_scan.is_empty() {
            return match f.data_ms {
                Some(d) => Self::open_data_ms(name, f, d),
                None => Err(Error::new("err.file.notAgilentD").with("name", name)),
            };
        }
        let segments = f.ms_ts.map(info::segments).unwrap_or_default();
        let scans = segments.iter().map(|s| s.scans).sum::<usize>();
        let announced = Some(scans);
        let file_len = scan::file_record_len(f.ms_scan, scans);
        let layout = match f.ms_scan_xsd {
            Some(x) => scan::Layout::from_xsd_sized(&String::from_utf8_lossy(x), file_len)?
                .with_spectra(f.ms_scan, f.ms_peak_len, file_len),
            None => scan::Layout::builtin(),
        };
        let (records, missing, damaged) =
            scan::parse(f.ms_scan, &layout, |_| f.ms_peak_len, announced)?;
        if records.is_empty() {
            // An index with no spectrum file behind it is not a cut copy: name the empty file.
            return Err(if missing > 0 && f.ms_peak_len == 0 {
                Error::new("err.file.agilentNoPeaks").with("name", name)
            } else if missing > 0 {
                Error::new("err.file.agilentCut").with("name", name)
            } else {
                Error::new("err.file.agilent").with("detail", "no scans")
            });
        }
        // QqQ MRM visits make the SRM chromatograms that only the `agilent` module builds: refused here, the site hands the run to it, as the CLI reads it.
        if let Some(r) = records.iter().find(|r| r.scan_type == SCAN_MRM) {
            return Err(Error::new("err.file.agilent").with(
                "detail",
                format!("scan {}: ScanType {SCAN_MRM} (MRM)", r.id),
            ));
        }
        Ok(AgilentD {
            name: name.to_string(),
            records,
            segments,
            device: f.devices.and_then(|d| info::devices(d).into_iter().next()),
            contents: f.contents.and_then(info::contents),
            tree: f.ms_tree.and_then(info::tree),
            method: f.acqmeth.map(method::parse),
            metadata: metadata(f),
            extra_names: layout.extra_names(),
            file_sha1: hashes(f),
            inline: None,
            missing,
            damaged,
            notes: layout.skipped.clone(),
        })
    }

    /// The scans of sample `c` declared and read, with `n` rows in the index: damaged records name their cause, a cut copy alone is a file that ends early.
    pub fn losses(&self, c: usize, n: usize) -> crate::readers::Losses {
        use crate::readers::{Losses, AGILENT_DAMAGED, TRUNCATED};
        let (cut, bad) = if c == 0 {
            (self.missing, self.damaged)
        } else {
            (0, 0)
        };
        let cause = if bad > 0 { AGILENT_DAMAGED } else { TRUNCATED };
        Losses::of(n + cut + bad, n, cause)
    }

    /// +1 / -1 / 0 (not said). Code 0 is "positive" in the three runs (the tree says "Positive" for it); code 1 as negative is the vendor convention
    /// and has NOT been seen in a file; any other code is "not said".
    pub fn polarity_of(&self, r: &ScanRec) -> i8 {
        match r.polarity {
            0 => 1,
            1 => -1,
            _ => 0,
        }
    }

    /// A GC/MS run: `SeparationTechnique` 2 of `Contents.xml`, or without that file the type text of `data.ms` (an LC/MSD writes another one).
    pub fn is_gc(&self) -> bool {
        match &self.contents {
            Some(c) => c.separation == 2,
            None => self
                .field("data.ms", "file type")
                .is_some_and(info::gc_file_type),
        }
    }
}

fn metadata(f: &Files) -> Vec<meta::Item> {
    let head = f
        .ms_scan
        .get(..scan::HEADER_LEN)
        .filter(|_| !f.ms_scan.is_empty());
    let named: [(&str, Option<&[u8]>); 7] = [
        ("AcqData/MSScan.bin#header", head),
        ("AcqData/MSTree2.bin", f.ms_tree),
        ("AcqData/MSTS.xml", f.ms_ts),
        ("AcqData/Devices.xml", f.devices),
        ("AcqData/Contents.xml", f.contents),
        ("acqmeth.txt", f.acqmeth),
        ("AcqData/MSScan.xsd", f.ms_scan_xsd),
    ];
    let mut list: Vec<(&str, &[u8])> = named
        .iter()
        .filter_map(|(n, b)| b.map(|b| (*n, b)))
        .collect();
    list.extend(f.others.iter().copied());
    let mut items = meta::collect(&list);
    if let (false, Some(b)) = (f.ms_scan.is_empty(), f.data_ms) {
        if let Ok(d) = datams::parse(b) {
            items.extend(datams::items(&d, b));
        }
    }
    items
}

/// SHA-1 of the files given to `open` (path in the folder, hex).
fn hashes(f: &Files) -> Vec<(String, String)> {
    use sha1::{Digest as _, Sha1};
    let named: [(&str, Option<&[u8]>); 8] = [
        (
            "AcqData/MSScan.bin",
            Some(f.ms_scan).filter(|b| !b.is_empty()),
        ),
        ("data.ms", f.data_ms),
        ("AcqData/MSScan.xsd", f.ms_scan_xsd),
        ("AcqData/MSTS.xml", f.ms_ts),
        ("AcqData/Devices.xml", f.devices),
        ("AcqData/Contents.xml", f.contents),
        ("AcqData/MSTree2.bin", f.ms_tree),
        ("acqmeth.txt", f.acqmeth),
    ];
    let mut list: Vec<(&str, &[u8])> = named
        .iter()
        .filter_map(|(n, b)| b.map(|b| (*n, b)))
        .collect();
    list.extend(f.others.iter().copied());
    list.iter()
        .map(|(n, b)| {
            (
                n.to_string(),
                Sha1::digest(b).iter().map(|x| format!("{x:02x}")).collect(),
            )
        })
        .collect()
}

impl AgilentD {
    /// The value of a field of a side file (`metadata`), by origin and name.
    pub fn field(&self, origin: &str, name: &str) -> Option<&str> {
        self.metadata
            .iter()
            .find(|i| i.origin == origin && i.name == name)
            .map(|i| i.value.as_str())
    }

    /// Acquisition time as the instrument wrote it, with its UTC offset and without fractions of a second (`2025-05-15T16:00:45+01:00`).
    /// Without `Contents.xml` the date text of `data.ms`, which has no zone.
    pub fn acquired(&self) -> Option<String> {
        self.contents
            .as_ref()
            .and_then(|c| acquired_text(&c.acquired))
            .or_else(|| info::chemstation_date(self.field("data.ms", "date")?))
    }

    /// `Blank`, `Sample`, ... from `sequence.xml`.
    pub fn sample_type(&self) -> Option<&str> {
        self.field(
            "AcqData/sequence.xml",
            "SequenceTableDataSet/Sequence/SampleType",
        )
    }

    pub fn sample_name(&self) -> Option<&str> {
        self.field(
            "AcqData/sequence.xml",
            "SequenceTableDataSet/Sequence/SampleName",
        )
    }
}

/// Seconds-resolution head of a file-derived `AcquiredTime` plus its zone; checked slicing because
/// the text comes from the folder and byte 19 may fall inside a multi-byte character (no panic).
fn acquired_text(raw: &str) -> Option<String> {
    let t = raw.trim();
    let head = t.get(..19)?;
    let tail = t.get(19..)?;
    let zone = tail.trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
    Some(format!("{head}{zone}"))
}

#[cfg(test)]
mod acquired_tests {
    use super::acquired_text;

    #[test]
    fn acquired_text_is_checked_on_short_empty_and_multibyte_input() {
        assert_eq!(acquired_text(""), None);
        assert_eq!(acquired_text("2025-05-15"), None);
        assert_eq!(acquired_text("2025-05-15T16:00:4\u{e9}"), None);
        assert_eq!(
            acquired_text("\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}"),
            None
        );
        assert_eq!(
            acquired_text(" 2025-05-15T16:00:45.123+01:00 ").as_deref(),
            Some("2025-05-15T16:00:45+01:00")
        );
        assert_eq!(
            acquired_text("2025-05-15T16:00:45").as_deref(),
            Some("2025-05-15T16:00:45")
        );
    }
}
