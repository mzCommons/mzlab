//! The Agilent `.D` folder as a `Lettore` (`readers.rs`): the scans by position, one at a time. The index (`MSScan.bin`) and the small side files are read
//! whole when the folder is opened, bounded by `Limiti`; `MSPeak.bin` is never read whole, a scan reads only its own bytes. The members of the `FileSet` are
//! named as in the folder (`AcqData/MSScan.bin`, `acqmeth.txt`, …); a folder with only `data.ms` is read from that.

use std::collections::BTreeMap;

use super::ims::Ims;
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
pub(crate) use lc::PROFILE;
#[path = "reader_ims.rs"]
mod mobility;
#[path = "reader_small.rs"]
mod small;
use mobility::{take_ims, FRAMES, FRAMES_XSD, FRAME_METHODS};
use small::{has_index, read_small};
#[path = "reader_index.rs"]
mod scans;
use scans::{build_index, document, header_fields, Second};

/// The points of the scan `r`, from the file that holds them: as they are stored when `stored`, else checked and in order of m/z.
fn points(
    d: &AgilentD,
    peak: &mut Option<Box<dyn ReadAt>>,
    profile: &mut Option<Second>,
    r: &ScanRec,
    stored: bool,
) -> Result<(Vec<f64>, Vec<f64>)> {
    let mut none = Vec::<u8>::new();
    let mut data: &mut dyn ReadAt = match (profile.as_mut(), peak.as_mut()) {
        (Some(p), _) if AgilentD::is_profile(r) => &mut p.data,
        (_, Some(p)) => p,
        _ => &mut none,
    };
    match (stored, &d.inline) {
        (true, None) => d.stored_points(&mut data, r),
        _ => d.points_of(&mut data, r),
    }
}

impl AgilentReader {
    fn new(
        mut d: AgilentD,
        mut peak: Option<Box<dyn ReadAt>>,
        peak_member: u16,
        peak_len: u64,
        mut profile: Option<Second>,
        ims: Option<Ims>,
    ) -> Self {
        // the records of a frame are checked while its bins are read (`ims.rs`)
        if ims.is_none() {
            d.learn(|d, r| points(d, &mut peak, &mut profile, r, true));
        }
        let scans: Vec<usize> = (0..d.records.len())
            .filter(|&i| d.listed(&d.records[i]))
            .collect();
        let index = build_index(&d, &scans, peak_member, profile.as_ref().map(|p| p.member));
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
            profile,
            ims,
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
            let mut none = Vec::<u8>::new();
            // one type for both, so the decoder is in the program once
            let mut data: &mut dyn ReadAt = match self.peak.as_mut() {
                Some(p) => p,
                None => &mut none,
            };
            let (found, left_out) = self.d.srm_chromatograms(&mut data, first)?;
            if left_out > 0 {
                self.d.visits_lost = left_out;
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
        points(&self.d, &mut self.peak, &mut self.profile, r, false)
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
pub const PEAK: &str = "AcqData/MSPeak.bin";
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
const RUN: [&str; 13] = [
    SCAN,
    XSD,
    TS,
    DEVICES,
    CONTENTS,
    TREE,
    ACQMETH,
    DATA_MS,
    DATA_SIM,
    MSD,
    FRAMES,
    FRAMES_XSD,
    FRAME_METHODS,
];
/// The frames of an ion-mobility run (`ims.rs`).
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

/// The index of the member named `name` (a path inside the folder, any case, with or without a folder in front). Of two with that name the one nearest to the
/// root: `AcqData/X.M/acqmeth.txt` is the saved method, `acqmeth.txt` beside it the one of the run (#7519).
fn find(fs: &FileSet, name: &str) -> Option<usize> {
    let tail = format!("/{}", name.to_lowercase());
    let path = |n: &str| format!("/{}", n.to_lowercase().replace('\\', "/"));
    let all = fs.members.iter().map(|m| path(&m.name)).enumerate();
    let named = all.filter(|(_, n)| n.ends_with(&tail));
    Some(named.min_by_key(|(_, n)| n.matches('/').count())?.0)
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
        let dim = fs.members[i].dim as i64;
        if dim == 0 {
            return if find(fs, PEAK).is_some()
                || find(fs, CONTENTS).is_some()
                || find(fs, TS).is_some()
            {
                Fiducia::Si
            } else {
                Fiducia::Forse
            };
        }
        let head = fs.testa(i, super::scan::HEADER_LEN);
        let start = head
            .get(88..92)
            .map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as i64);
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
        // the points without their index: `open` names the missing file
        None if find(fs, PEAK).or_else(|| find(fs, PROFILE)).is_some() => Fiducia::Forse,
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

/// The chromatogram `id`: the TIC and the BPC from the records, a trace of an LC module as read, a SIC by reading the SIM scans.
fn trace(l: &mut AgilentReader, id: &str) -> Result<Chromatogram> {
    let bad = || Error::new("err.channel.unknown").with("id", id);
    if let Some(h) = l.d.survey_chromatograms().into_iter().find(|h| h.id == id) {
        return Ok(h);
    }
    if let Some(k) = l.d.traces.iter().position(|h| h.id == id) {
        let index = 2 + l.sim_ions().len() + l.srm()?.len() + k;
        return l.d.module_trace(k, index).ok_or_else(bad);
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
    has_index(&fs, &name)?;
    let mut left = limits.byte;
    let frames = take_ims(&mut fs);
    let (small, unread) = read_small(&mut fs, &mut left, limits, frames.is_none())?;
    let get = |n: &str| {
        small
            .iter()
            .find(|(k, _)| *k == n)
            .map(|(_, b)| b.as_slice())
    };
    let peak_at = find(&fs, PEAK);
    let peak_at = peak_at
        .filter(|&i| fs.members[i].dim > 0 && frames.is_none())
        .or_else(|| find(&fs, PROFILE))
        .or(peak_at);
    let mut lc = lc::read_lc(&mut fs, &mut left, limits)?;
    lc.unread.splice(0..0, unread);
    let data_file = match peak_at {
        Some(i) if find(&fs, PROFILE) == Some(i) => PROFILE,
        _ => PEAK,
    };
    let [on_peak, on_profile] = [PEAK, PROFILE].map(|n| find(&fs, n).map(|i| fs.members[i].dim));
    let peak_len = peak_at.map_or(0, |i| fs.members[i].dim);
    let profile = Second::take(&mut fs, data_file);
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
        ms_peak_len: on_peak.unwrap_or(0),
        ms_profile_len: on_profile.unwrap_or(0),
        ms_empty: on_peak.is_some() && on_profile.is_some(),
        ms_ts: get(TS),
        devices: get(DEVICES),
        contents: get(CONTENTS),
        ms_tree: get(TREE),
        acqmeth: get(ACQMETH),
        others: &others,
    };
    limits.ok_entries((files.ms_scan.len() / 8) as u64)?;
    let (d, ims) = match frames {
        Some(scan) => {
            let (d, i) = mobility::open_run(&name, scan, &fs, get, &files)?;
            (d, Some(i))
        }
        None => (AgilentD::open(&name, &files)?, None),
    };
    let mut d = lc.apply(d, get(DEVICES), data_file);
    if ims.is_some() {
        d.calibration.average();
        mobility::note_peaks(&mut d, &fs);
    }
    limits.ok_entries(d.records.len() as u64)?;
    let peak =
        peak_at.map(|i| std::mem::replace(&mut fs.members[i].data, Box::new(Vec::<u8>::new())));
    Ok(Box::new(AgilentReader::new(
        d,
        peak,
        peak_at.unwrap_or(0) as u16,
        peak_len,
        profile,
        ims,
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
    /// The file of the profile scans when `peak` holds only the others.
    profile: Option<Second>,
    /// The frames of an ion-mobility run: `peak` holds their points.
    ims: Option<Ims>,
    /// Indexes into `d.records` of the scans that have points (the ones the index lists).
    scans: Vec<usize>,
    campioni: Vec<Sample>,
    indice: Vec<ScanEntry>,
    /// The SRM chromatograms of an MRM run, read on first use.
    srm: Option<Vec<Chromatogram>>,
    /// The SIC of every ion found in the SIM scans, built on the first request so the data are read once.
    sic: Option<SicTraces>,
}

#[inline(never)] // called three times: once in the module
fn entries(to: &mut Vec<ChromatogramEntry>, of: &[Chromatogram]) {
    to.extend(of.iter().map(|h| ChromatogramEntry {
        id: h.id.clone(),
        tipo: h.kind,
        unita: h.unit.clone(),
    }));
}

/// The chromatograms of the run without their points: the TIC, the BPC one SIC per ion of the SIM groups, the SRM ones and the traces of the LC modules.
fn listed(l: &mut AgilentReader) -> Result<Vec<ChromatogramEntry>> {
    let mut v = Vec::new();
    entries(&mut v, &l.d.survey_chromatograms());
    v.extend(l.sim_ions().into_iter().map(|key| ChromatogramEntry {
        id: format!("SIC {:.2}", key as f64 / 100.0),
        tipo: ChromKind::Sic,
        unita: "number of detector counts".into(),
    }));
    entries(&mut v, l.srm()?);
    entries(&mut v, &l.d.traces);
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
        let (i, r) = self.record(k)?;
        let r = r.clone();
        let (mz, it) = match (&mut self.ims, &mut self.peak) {
            (Some(ims), Some(p)) => ims.sum(&self.d, i, p)?,
            _ => self.points(&r)?,
        };
        Ok(self.d.spectrum_of(k, &r, mz, it))
    }

    fn scan_header(&mut self, c: usize, k: usize) -> Result<Vec<Field>> {
        self.one(c)?;
        Ok(header_fields(&self.d, self.record(k)?.1))
    }

    fn missing(&mut self, c: usize) -> usize {
        self.d.losses(c, 0).lost()
    }
    fn losses(&mut self, c: usize) -> Result<crate::readers::Losses> {
        let n = self.index(c)?.len();
        self.srm()?; // the MRM visits whose points do not decode are counted there
        Ok(mobility::losses(&self.ims, self.d.losses(c, n)))
    }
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
        let profile = match &mut self.profile {
            Some(p) => sha1_of(&mut Windowed::new(&mut p.data, p.len), p.len)?,
            None => String::new(),
        };
        Ok(Some(self.d.header(&sha, &profile)))
    }

    fn extra_mzml(&self, s: &Spectrum) -> SpectrumExtra {
        self.d.extra_of(s)
    }

    fn scan_extra(&mut self, c: usize, k: usize, s: &Spectrum) -> SpectrumExtra {
        #[cfg_attr(not(feature = "mobility"), allow(unused_mut))]
        let mut e = self.row_extra(c, k, s);
        #[cfg(feature = "mobility")]
        if let (Some(ims), Some(p), Some(&i)) = (&mut self.ims, &mut self.peak, self.scans.get(k)) {
            e.frame = mobility::frame(ims, &self.d, i, p, s);
        }
        e
    }

    // no row reads the points of the bins
    fn row_extra(&mut self, _c: usize, k: usize, s: &Spectrum) -> SpectrumExtra {
        let mut e = self.d.extra_of(s);
        if let (Some(ims), Some(&i), Some(_)) = (&self.ims, self.scans.get(k), s.precursor) {
            e.iso_half = ims.half(i);
        }
        e
    }
}
