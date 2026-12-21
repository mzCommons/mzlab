//! The Agilent `.D` folder as a `Lettore` (`readers.rs`): the scans by position, one at a time. The index (`MSScan.bin`) and the small side files are read
//! whole when the folder is opened, bounded by `Limiti`; `MSPeak.bin` is never read whole, a scan reads only its own bytes. The members of the `FileSet` are
//! named as in the folder (`AcqData/MSScan.bin`, `acqmeth.txt`, …); a folder with only `data.ms` is read from that.

use std::collections::BTreeMap;

use super::run::sha1_of;
use super::scan::ScanRec;
use super::{AgilentD, Files, SCAN_SIM};
use crate::error::{Error, Result};
use crate::idxread::ReadAt;
use crate::method::{Source, SrcFile};
use crate::mzml::{ChromKind, Chromatogram, Spectrum};
use crate::mzmlwrite::{Header, SpectrumExtra};
use crate::readers::{
    ChromatogramEntry, Fiducia, Field, FileSet, Format, Limits, Position, Reader, ReaderEntry,
    Sample, ScanEntry, CONTRATTO,
};
use crate::window::Windowed;

#[path = "reader_lc.rs"]
mod lc;
pub use lc::variant;
use lc::PROFILE;

impl AgilentReader {
    fn new(d: AgilentD, peak: Option<Box<dyn ReadAt>>, peak_member: u16, peak_len: u64) -> Self {
        let scans: Vec<usize> = (0..d.records.len())
            .filter(|&i| d.listed(&d.records[i]))
            .collect();
        let index = build_index(&d, &scans, peak_member);
        let name = d
            .sample_name()
            .map_or_else(|| d.name.clone(), str::to_string);
        let samples = vec![Sample {
            id: 1,
            name,
            scansioni: scans.len(),
            size: None,
        }];
        AgilentReader {
            d,
            peak,
            peak_len,
            scans,
            campioni: samples,
            indice: index,
            srm: None,
            sic: None,
        }
    }

    /// The SRM chromatograms of the run, numbered after the TIC, the BPC and the SIC ones.
    fn srm(&mut self) -> Result<&[Chromatogram]> {
        if self.srm.is_none() {
            let first = 2 + self.sim_ions().len();
            let (found, left_out) = match self.peak.as_mut() {
                Some(p) => self.d.srm_chromatograms(p, first)?,
                None => self.d.srm_chromatograms(&mut Vec::<u8>::new(), first)?,
            };
            if left_out > 0 {
                let n = self.d.data_file;
                self.d.notes.push(format!("{n}: {left_out} MRM visits whose points do not decode, left out of the SRM chromatograms"));
            }
            self.srm = Some(found);
        }
        Ok(self.srm.as_deref().unwrap_or(&[]))
    }

    fn one(&self, c: usize) -> Result<()> {
        (c == 0)
            .then_some(())
            .ok_or_else(|| Error::new("error.badIndex").with("c", c))
    }

    fn record(&self, k: usize) -> Result<(usize, &ScanRec)> {
        let i = *self
            .scans
            .get(k)
            .ok_or_else(|| Error::new("error.badIndex").with("k", k))?;
        Ok((i, &self.d.records[i]))
    }

    fn points(&mut self, r: &ScanRec) -> Result<(Vec<f64>, Vec<f64>)> {
        match self.peak.as_mut() {
            Some(p) => self.d.points_of(p, r),
            None => self.d.points_of(&mut Vec::<u8>::new(), r),
        }
    }

    /// The ions of the SIM groups of the method, one per 0.01 m/z, ascending.
    fn sim_ions(&self) -> Vec<i64> {
        let mut keys: Vec<i64> = self
            .d
            .method
            .iter()
            .filter(|m| m.mode == "SIM")
            .flat_map(|m| m.groups.iter().flat_map(|g| g.ions.iter()))
            .map(|(mz, _)| (mz * 100.0).round() as i64)
            .collect();
        crate::sortc::slice_ord(&mut keys);
        keys.dedup();
        keys
    }
}

const SCAN: &str = "AcqData/MSScan.bin";
const XSD: &str = "AcqData/MSScan.xsd";
const PEAK: &str = "AcqData/MSPeak.bin";
const TS: &str = "AcqData/MSTS.xml";
const DEVICES: &str = "AcqData/Devices.xml";
const CONTENTS: &str = "AcqData/Contents.xml";
const TREE: &str = "AcqData/MSTree2.bin";
const ACQMETH: &str = "acqmeth.txt";
const DATA_MS: &str = "data.ms";
/// ChemStation files: the SIM half of a Scan/SIM run, and the file of an LC/MSD run («MSD Spectral File»), read as `data.ms` when that is missing.
const DATA_SIM: &str = "dataSim.ms";
const MSD: &str = "MSD1.MS";
/// The members read whole as the run, before `OTHERS`.
const RUN: [&str; 10] = [
    SCAN, XSD, TS, DEVICES, CONTENTS, TREE, ACQMETH, DATA_MS, DATA_SIM, MSD,
];
/// The other small files of the folder that the metadata keep (`AgilentD::metadata`).
const OTHERS: [&str; 8] = [
    "AcqData/sample_info.xml",
    "AcqData/sequence.xml",
    "AcqData-CumulativeAuditTrail.xml",
    "checksum.xml",
    "GC.ini",
    "PRE_POST.INI",
    "runstart.txt",
    "IndexedDataConverter.log",
];

/// The index of the member named `name` (a path inside the folder, any case, with or without a folder in front).
fn find(fs: &FileSet, name: &str) -> Option<usize> {
    let low = name.to_lowercase();
    fs.members.iter().position(|m| {
        let n = m.name.to_lowercase().replace('\\', "/");
        n == low || n.ends_with(&format!("/{low}"))
    })
}

/// The name of the `.D` folder as the members say it (`run.D/AcqData/…`), else a neutral one.
fn folder_name(fs: &FileSet) -> String {
    fs.members
        .iter()
        .flat_map(|m| m.name.split(['/', '\\']))
        .find(|p| p.to_lowercase().ends_with(".d") && p.len() > 2)
        .unwrap_or("run.D")
        .to_string()
}

fn riconosci(fs: &mut FileSet) -> Fiducia {
    if let Some(i) = find(fs, SCAN) {
        let head = fs.testa(i, super::scan::HEADER_LEN);
        let start = head
            .get(88..92)
            .map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as i64);
        let dim = fs.members[i].dim as i64;
        let fits =
            head.len() == super::scan::HEADER_LEN && start.is_some_and(|s| (92..=dim).contains(&s));
        return match (fits, find(fs, PEAK).is_some()) {
            (true, true) => Fiducia::Si,
            (true, false) => Fiducia::Forse,
            _ => Fiducia::No,
        };
    }
    match find(fs, DATA_MS).or_else(|| find(fs, MSD)) {
        Some(i) if fs.testa(i, 2) == [0x01, 0x32] => Fiducia::Si,
        _ => Fiducia::No,
    }
}

fn field(name: &str, value: impl ToString, unit: Option<&str>, cv: Option<&str>) -> Field {
    Field {
        name: name.into(),
        valore: value.to_string(),
        unita: unit.map(str::to_string),
        cv: cv.map(str::to_string),
    }
}

/// Every field of the record of a scan, the extra ones of the xsd included.
fn header_fields(d: &AgilentD, r: &ScanRec) -> Vec<Field> {
    let mut v = vec![
        field("ScanID", r.id, None, None),
        field("ScanMethodID", r.method_id, None, None),
        field("TimeSegmentID", r.segment, None, None),
        field("MSLevel", r.level, None, Some("MS:1000511")),
        field("ScanType", r.scan_type, None, None),
        field("TIC", r.tic, None, Some("MS:1000285")),
        field("BasePeakMZ", r.base_mz, None, Some("MS:1000504")),
        field("BasePeakValue", r.base_value, None, Some("MS:1000505")),
        field("CycleNumber", r.cycle, None, None),
        field("IonMode", r.ion_mode, None, None),
        field("IonPolarity", r.polarity, None, None),
        field("Fragmentor", r.fragmentor, None, None),
        field(
            "CollisionEnergy",
            r.collision_energy.unwrap_or(0.0),
            Some("electron volt"),
            Some("MS:1000045"),
        ),
        field("MzOfInterest", r.mz_of_interest, Some("m/z"), None),
        field("SpectrumFormatID", r.format, None, None),
        field("SpectrumOffset", r.offset, None, None),
        field("ByteCount", r.bytes, None, None),
        field("PointCount", r.points, None, None),
        field("MaxY", r.max_y, None, None),
    ];
    if r.collision_energy.is_none() {
        // a layout without the field: no energy was decoded, none is shown
        v.retain(|f| f.name != "CollisionEnergy");
    }
    if let Some(u) = r.uncompressed {
        v.push(field("UncompressedByteCount", u, None, None));
    }
    let extra = d.extra_names.iter().zip(&r.extra);
    v.extend(extra.map(|(n, x)| field(n, x, None, None)));
    v
}

/// The index of the scans that have points: what is known of each before its peaks are read.
fn build_index(d: &AgilentD, scans: &[usize], peak_member: u16) -> Vec<ScanEntry> {
    scans
        .iter()
        .map(|&i| {
            let r = &d.records[i];
            ScanEntry {
                id: format!("scan={}", r.id),
                rt: r.time_min,
                livello: r.level.clamp(1, 255) as u8,
                polarita: d.polarity_of(r),
                tic: r.tic,
                base_peak: Some(r.base_mz).filter(|m| *m > 0.0),
                // a SIM scan says its ions only in its spectrum
                filtro: d.filter_of(r.scan_type, &[]).trim_end().to_string(),
                precursore: (r.level >= 2 && r.mz_of_interest > 0.0).then_some(r.mz_of_interest),
                position: d.inline.is_none().then_some(Position {
                    membro: peak_member,
                    offset: r.offset,
                    length: r.bytes,
                }),
            }
        })
        .collect()
}

/// The `method/1` document; `MSPeak.bin` is listed without a SHA-1 (hashing it would read the whole file).
fn document(l: &AgilentReader) -> String {
    let mut files: Vec<SrcFile> =
        l.d.file_sha1
            .iter()
            .map(|(name, sha1)| SrcFile {
                name: name.clone(),
                sha1: Some(sha1.clone()),
                bytes: 0,
            })
            .collect();
    if l.d.inline.is_none() {
        let member = l.d.data_file;
        files.push(SrcFile {
            name: member.into(),
            sha1: None,
            bytes: l.peak_len,
        });
    }
    l.d.method(&Source {
        format: "agilent-d",
        files,
        sample: None,
    })
}

/// The chromatogram `id`: the TIC and the BPC from the records, a SIC by reading the SIM scans.
fn trace(l: &mut AgilentReader, id: &str) -> Result<Chromatogram> {
    let bad = || Error::new("err.channel.unknown").with("id", id);
    if let Some(h) = l.d.survey_chromatograms().into_iter().find(|h| h.id == id) {
        return Ok(h);
    }
    if id.starts_with("SRM SIC ") {
        return l
            .srm()?
            .iter()
            .find(|c| c.id == id)
            .cloned()
            .ok_or_else(bad);
    }
    let mz: f64 = id
        .strip_prefix("SIC ")
        .and_then(|t| t.parse().ok())
        .ok_or_else(bad)?;
    let key = (mz * 100.0).round() as i64;
    let index = 2 + l
        .sim_ions()
        .iter()
        .position(|&k| k == key)
        .ok_or_else(bad)?;
    if l.sic.is_none() {
        let mut sic = SicTraces::new();
        for i in l.scans.clone() {
            let r = l.d.records[i].clone();
            // a SIM scan whose points do not decode adds nothing: its spectrum is counted where it is read (`readers::Skips`)
            match (r.scan_type == SCAN_SIM).then(|| l.points(&r)) {
                Some(Ok((m, y))) => super::run::add_sic(&mut sic, r.time_min, &m, &y),
                Some(Err(e)) if !crate::readers::damages_one(&e) => return Err(e),
                _ => {}
            }
        }
        l.sic = Some(sic);
    }
    // an ion of the method that no scan carries (truncated run) is an empty trace
    let (time, intensity) = l
        .sic
        .as_ref()
        .and_then(|s| s.get(&key))
        .cloned()
        .unwrap_or_default();
    Ok(super::run::sic_chromatogram(index, key, time, intensity))
}

fn open(mut fs: FileSet, limits: &Limits) -> Result<Box<dyn Reader>> {
    let name = folder_name(&fs);
    limits.ok_entries(fs.members.len() as u64)?;
    let mut left = limits.byte;
    let mut small: Vec<(&str, Vec<u8>)> = Vec::new();
    let mut unread = Vec::new();
    for n in RUN.into_iter().chain(OTHERS) {
        // the index, its layout and data.ms are the run; any other member that cannot be read is left out and named
        if let (Some(i), true) = (find(&fs, n), [SCAN, XSD, DATA_MS, MSD].contains(&n)) {
            small.push((n, lc::read_all(&mut fs, i, &mut left, limits)?));
        } else if let Some(b) = lc::side(&mut fs, n, &mut left, &mut unread, limits) {
            small.push((n, b));
        }
    }
    let get = |n: &str| {
        small
            .iter()
            .find(|(k, _)| *k == n)
            .map(|(_, b)| b.as_slice())
    };
    let peak_at = find(&fs, PEAK);
    let peak_at = peak_at
        .filter(|&i| fs.members[i].dim > 0)
        .or_else(|| find(&fs, PROFILE))
        .or(peak_at);
    let mut lc = lc::read_lc(&mut fs, &mut left, limits);
    lc.unread.splice(0..0, unread);
    let data_file = match peak_at {
        Some(i) if find(&fs, PROFILE) == Some(i) => PROFILE,
        _ => PEAK,
    };
    let peak_len = peak_at.map_or(0, |i| fs.members[i].dim);
    let others: Vec<(&str, &[u8])> = small
        .iter()
        .filter(|(k, _)| OTHERS.contains(k))
        .map(|(k, b)| (*k, b.as_slice()))
        .collect();
    let files = Files {
        ms_scan: get(SCAN).unwrap_or(&[]),
        data_ms: get(DATA_MS).or(get(MSD)),
        data_name: if get(DATA_MS).is_none() { MSD } else { "" },
        data_sim: get(DATA_SIM),
        ms_scan_xsd: get(XSD),
        ms_peak_len: peak_len,
        ms_ts: get(TS),
        devices: get(DEVICES),
        contents: get(CONTENTS),
        ms_tree: get(TREE),
        acqmeth: get(ACQMETH),
        others: &others,
    };
    limits.ok_entries((files.ms_scan.len() / 8) as u64)?;
    let d = AgilentD::open(&name, &files)?;
    let d = lc.apply(d, get(DEVICES), data_file);
    limits.ok_entries(d.records.len() as u64)?;
    let peak =
        peak_at.map(|i| std::mem::replace(&mut fs.members[i].data, Box::new(Vec::<u8>::new())));
    Ok(Box::new(AgilentReader::new(
        d,
        peak,
        peak_at.unwrap_or(0) as u16,
        peak_len,
    )))
}

pub const ENTRY: ReaderEntry = ReaderEntry {
    id: "agilent-d",
    contratto: CONTRATTO,
    estensioni: &[".d"],
    riconosci,
    open,
};

/// The time and intensity of the SIC of each ion (key: m/z x 100).
type SicTraces = BTreeMap<i64, (Vec<f64>, Vec<f64>)>;

pub struct AgilentReader {
    d: AgilentD,
    peak: Option<Box<dyn ReadAt>>,
    peak_len: u64,
    /// Indexes into `d.records` of the scans that have points (the ones the index lists).
    scans: Vec<usize>,
    campioni: Vec<Sample>,
    indice: Vec<ScanEntry>,
    /// The SRM chromatograms of an MRM run, read on first use.
    srm: Option<Vec<Chromatogram>>,
    /// The SIC of every ion found in the SIM scans, built on the first request so the data are read once.
    sic: Option<SicTraces>,
}

/// The chromatograms of the run without their points: the TIC, the BPC and one SIC per ion of the SIM groups.
fn listed(l: &mut AgilentReader) -> Result<Vec<ChromatogramEntry>> {
    let survey = l.d.survey_chromatograms().into_iter();
    let mut v: Vec<ChromatogramEntry> = survey
        .map(|h| ChromatogramEntry {
            id: h.id,
            tipo: h.kind,
            unita: h.unit,
        })
        .collect();
    v.extend(l.sim_ions().into_iter().map(|key| ChromatogramEntry {
        id: format!("SIC {:.2}", key as f64 / 100.0),
        tipo: ChromKind::Sic,
        unita: "number of detector counts".into(),
    }));
    v.extend(l.srm()?.iter().map(|h| ChromatogramEntry {
        id: h.id.clone(),
        tipo: h.kind,
        unita: h.unit.clone(),
    }));
    Ok(v)
}

impl Reader for AgilentReader {
    fn format(&self) -> Format {
        Format::AgilentD
    }

    fn not_carried(&self) -> &'static [(&'static str, &'static str)] {
        crate::conv::AGILENT_EXT
    }

    fn samples(&self) -> &[Sample] {
        &self.campioni
    }

    fn index(&mut self, c: usize) -> Result<&[ScanEntry]> {
        self.one(c)?;
        Ok(&self.indice)
    }

    fn scan(&mut self, c: usize, k: usize) -> Result<Spectrum> {
        self.one(c)?;
        let r = self.record(k)?.1.clone();
        let (mz, it) = self.points(&r)?;
        Ok(self.d.spectrum_of(k, &r, mz, it))
    }

    fn scan_header(&mut self, c: usize, k: usize) -> Result<Vec<Field>> {
        self.one(c)?;
        Ok(header_fields(&self.d, self.record(k)?.1))
    }

    fn missing(&mut self, c: usize) -> usize {
        self.d.losses(c, 0).lost()
    }
    #[rustfmt::skip]    fn losses(&mut self, c: usize) -> Result<crate::readers::Losses> { let n = self.index(c)?.len(); Ok(self.d.losses(c, n)) }
    fn chromatograms(&mut self, c: usize) -> Result<Vec<ChromatogramEntry>> {
        self.one(c)?;
        listed(self)
    }

    fn chromatogram(&mut self, c: usize, id: &str) -> Result<Chromatogram> {
        self.one(c)?;
        trace(self, id)
    }

    fn method(&mut self, c: usize) -> Result<String> {
        self.one(c)?;
        self.srm()?; // the MRM visits left out of the SRM chromatograms are counted in the document
        Ok(document(self))
    }

    fn mzml_header(&mut self, c: usize) -> Result<Option<Header>> {
        self.one(c)?;
        self.srm()?;
        let sha = match (&mut self.peak, self.d.inline.is_some()) {
            (Some(p), false) => sha1_of(&mut Windowed::new(p, self.peak_len), self.peak_len)?,
            _ => String::new(),
        };
        Ok(Some(self.d.header(&sha)))
    }

    fn extra_mzml(&self, s: &Spectrum) -> SpectrumExtra {
        self.d.extra_of(s)
    }
}
