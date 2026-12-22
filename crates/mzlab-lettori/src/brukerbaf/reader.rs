//! A Bruker `.d` folder with `analysis.baf` as a `Reader`: the index from the spectrum records, the summary table and the segments; the points from the profile block, or from the
//! line block when there is no profile (as msconvert does).

use super::blocks;
use super::calib::{self, Masses};
use super::header::BafHeader;
use super::offsets::{Ids, Offsets};
use super::records::{self as rec, Acquisition, Source};
use super::row::Row;
use super::{broken, f32_at};
use mzlab_core::error::{Error, Result};
use mzlab_core::method::SrcFile;
use mzlab_core::mzml::{ChromKind, Chromatogram, Spectrum};
use mzlab_core::mzmlwrite::{Header, SpectrumExtra};
use mzlab_core::readers::{
    ChromatogramEntry, Fiducia, Field, FileSet, Format, Limits, Losses, Member, Reader,
    ReaderEntry, Sample, ScanEntry, CONTRATTO, SPECTRUM_DAMAGED, TRUNCATED,
};

const UNITS: &str = "Arbitrary Intensity Units";
const ID: &str = "bruker-baf";
/// The largest `Calibrator.ami` read.
const MAX_AMI: u64 = 64 << 20;

pub const ENTRY: ReaderEntry = ReaderEntry {
    id: ID,
    contratto: CONTRATTO,
    estensioni: &[".d"],
    riconosci: recognize,
    open,
};

/// A folder with `analysis.baf` and no timsTOF data; one that does not start as a BAF is `Forse`, and `open` says what is wrong.
fn recognize(fs: &mut FileSet) -> Fiducia {
    let tims = [
        "analysis.tdf",
        "analysis.tsf",
        "analysis.tdf_bin",
        "analysis.tsf_bin",
    ];
    match fs.find("analysis.baf") {
        Some(i) if tims.iter().all(|n| fs.find(n).is_none()) => {
            let first = fs
                .testa(i, 8)
                .get(4..)
                .map(|t| t == rec::POINTERS.to_le_bytes());
            if first == Some(true) {
                Fiducia::Si
            } else {
                Fiducia::Forse
            }
        }
        _ => Fiducia::No,
    }
}

fn open(fs: FileSet, limits: &Limits) -> Result<Box<dyn Reader>> {
    BafReader::open(fs, limits).map(|r| Box::new(r) as Box<dyn Reader>)
}

fn take(fs: &mut FileSet, name: &str) -> Option<Member> {
    fs.find(name).map(|i| fs.members.remove(i))
}

/// The `.d` folder of a member (`\` in a folder picked on Windows).
fn folder(name: &str) -> &str {
    name.rsplit_once(['/', '\\']).map_or(name, |x| x.0)
}

struct BafReader {
    name: String,
    source: Source,
    ami: Option<(String, Vec<u8>)>,
    limits: Limits,
    acquisition: Acquisition,
    masses: Masses,
    header: BafHeader,
    rows: Vec<Row>,
    index: Vec<ScanEntry>,
    samples: Vec<Sample>,
    /// Spectra the file declares and that cannot be read, and why.
    missing: usize,
    cause: &'static str,
    sha1: Option<Option<String>>,
}

impl BafReader {
    fn open(mut fs: FileSet, limits: &Limits) -> Result<BafReader> {
        let baf = take(&mut fs, "analysis.baf").ok_or_else(|| fs.not_accepted())?;
        let ami = take(&mut fs, "Calibrator.ami").filter(|m| m.dim <= MAX_AMI);
        let mut src = Source::new(baf.data, baf.dim);
        let first = src.record(0, rec::POINTERS, limits)?;
        let (summary_at, trailer_at) = rec::pointers(&first);
        // the leading records, up to the first segment
        let (mut writer, mut serial, mut header) = (None, None, None);
        let mut at = first.len() as u64;
        while at < src.dim {
            let (len, tag) = src.head(at, limits)?;
            match tag {
                rec::WRITER => writer = rec::texts(&src.bytes(at, len, limits)?, 8, 1).pop(),
                rec::INSTRUMENT => serial = blocks::serial(&src.bytes(at, len, limits)?),
                rec::ACQUISITION => header = Some(rec::acquisition(&src.bytes(at, len, limits)?)?),
                rec::SEGMENT | rec::SPECTRUM => break,
                _ => {}
            }
            at += len;
        }
        let acquisition = header.ok_or_else(|| broken("no acquisition header"))?;
        let mut offsets = Offsets::indexed(&mut src, trailer_at, limits)?;
        // an acquisition that did not finish, or a copy cut short, has no index at its end
        let mut cut = false;
        if offsets.spectra.is_empty() {
            (offsets, cut) = Offsets::walked(&mut src, at, limits)?;
        }
        let sums = src
            .record(summary_at, rec::SUMMARY, limits)
            .map(|r| rec::summary(&r))
            .unwrap_or_default();
        let mut segments = Vec::new();
        for &at in &offsets.segments {
            segments.push(rec::segment(&src.record(at, rec::SEGMENT, limits)?)?);
        }
        let ids = Ids::of(&acquisition);
        let (mut list, mut firsts) = (Vec::new(), (None, rec::Values::new()));
        let (mut damaged, mut calibrated) = (0, false);
        for &at in &offsets.spectra {
            let Ok(s) = src
                .record(at, rec::SPECTRUM, limits)
                .and_then(|r| rec::spectrum(&r))
            else {
                damaged += 1;
                continue;
            };
            let calibration = calib::parse(&s.calibration);
            calibrated |= calibration.is_some();
            let (profile, lines) = (
                offsets.profiles.get(&s.id).copied(),
                offsets.lines.get(&s.id).copied(),
            );
            // the sums of the summary table, else those the line block itself keeps
            let (tic, base) = sums.get(&s.id).copied().unwrap_or_else(|| {
                let b = lines
                    .and_then(|l| src.bytes(l + 44, 8, limits).ok())
                    .unwrap_or_default();
                let v = |i: usize| f32_at(&b, i).map_or(0.0, f64::from);
                (v(4), v(0))
            });
            let number = |id| acquisition.number(&s.values, id);
            let mut row = Row {
                at,
                profile,
                lines,
                id: s.id,
                blocks: s.blocks,
                mode: s.kind[2],
                width: number(ids.width).filter(|w| *w > 0.0).unwrap_or(0.0),
                energy: number(ids.energy).unwrap_or(0.0).abs(),
                charge: number(ids.charge).map_or(0, |z| z as i32).max(0),
                fragmentation: ids
                    .fragmentation
                    .and_then(|id| Some(acquisition.definitions.get(&id)?.word(number(Some(id))?))),
                window: ids.window(&acquisition, &segments, &s),
                precursors: s.precursors,
                base,
            };
            let ft = calibration.as_ref().is_some_and(calib::Calibration::is_ft);
            if firsts.0.is_none() {
                firsts = (calibration, s.values);
            }
            let entry = row.entry(ft, s.rt_ms, s.kind[0], tic);
            list.push((s.rt_ms, row, entry));
        }
        if !calibrated {
            return Err(broken(if list.is_empty() {
                "no spectrum"
            } else {
                "no m/z calibration this program knows"
            }));
        }
        list.sort_by_key(|(t, r, _)| (*t, r.id));
        let missing = sums
            .len()
            .saturating_sub(list.len())
            .max(damaged + usize::from(cut));
        let ami = match ami {
            Some(mut m) => {
                limits.fits(m.dim)?;
                let mut b = vec![0u8; m.dim as usize];
                m.data.read_at(0, &mut b)?;
                Some((m.name, b))
            }
            None => None,
        };
        let last = list
            .iter()
            .map(|(_, r, _)| r.id as usize)
            .max()
            .unwrap_or(0)
            .max(sums.len());
        let masses = Masses::new(
            &acquisition,
            &segments,
            firsts.0.as_ref(),
            ami.as_ref().map_or(&[], |a| &a.1),
            last,
        );
        let ft = firsts.0.is_some_and(|c| c.is_ft());
        let header = BafHeader::new(
            &acquisition,
            &segments,
            &firsts.1,
            (writer, serial),
            &masses,
            ft,
        );
        let (rows, index): (Vec<Row>, Vec<ScanEntry>) =
            list.into_iter().map(|(_, r, e)| (r, e)).unzip();
        Ok(BafReader {
            samples: vec![Sample {
                id: 0,
                name: folder(&baf.name).to_string(),
                scansioni: rows.len(),
                size: None,
            }],
            name: baf.name,
            source: src,
            ami,
            limits: *limits,
            acquisition,
            masses,
            header,
            rows,
            index,
            missing,
            cause: if cut { TRUNCATED } else { SPECTRUM_DAMAGED },
            sha1: None,
        })
    }

    fn one(&self, c: usize) -> Result<()> {
        (c == 0)
            .then_some(())
            .ok_or_else(|| Error::new("error.badIndex").with("c", c))
    }

    fn row(&self, k: usize) -> Result<&Row> {
        self.rows
            .get(k)
            .ok_or_else(|| Error::new("error.badIndex").with("k", k))
    }

    /// The points of spectrum `k` as sample indices and intensities, and whether they are a profile.
    fn points(&mut self, k: usize) -> Result<(Vec<f64>, Vec<f64>, bool)> {
        let r = self.row(k)?;
        let (id, profile, lines, has) = (r.id, r.profile, r.lines, r.blocks);
        if (has & 1 != 0 && profile.is_none()) || (has & 2 != 0 && lines.is_none()) {
            return Err(broken(format!("the data of spectrum {id} are missing")));
        }
        if let Some(at) = profile {
            let b = self.source.record(at, rec::PROFILE, &self.limits)?;
            let y = blocks::profile(&b, id, &self.limits)?;
            let (x, y) = blocks::without_gaps(&y);
            if !y.is_empty() {
                return Ok((x, y, true));
            }
        }
        match lines {
            Some(at) => {
                let b = self.source.record(at, rec::LINES, &self.limits)?;
                blocks::lines(&b, id).map(|(x, y)| (x, y, false))
            }
            None => Ok(Default::default()),
        }
    }

    fn files(&mut self) -> Vec<SrcFile> {
        let sha1 = self
            .sha1
            .get_or_insert_with(|| {
                mzlab_core::method::sha1_dyn(&mut *self.source.data, self.source.dim).ok()
            })
            .clone();
        let mut out = vec![SrcFile {
            name: self.name.clone(),
            sha1,
            bytes: self.source.dim,
        }];
        if let Some((name, b)) = &mut self.ami {
            let n = b.len() as u64;
            out.push(SrcFile {
                name: name.clone(),
                sha1: mzlab_core::method::sha1_dyn(b, n).ok(),
                bytes: n,
            });
        }
        out
    }
}

impl Reader for BafReader {
    fn format(&self) -> Format {
        Format::Altro(ID)
    }

    fn not_carried(&self) -> &'static [(&'static str, &'static str)] {
        crate::not_carried::BRUKER_BAF
    }

    fn samples(&self) -> &[Sample] {
        &self.samples
    }

    fn missing(&mut self, _c: usize) -> usize {
        self.missing
    }

    fn losses(&mut self, c: usize) -> Result<Losses> {
        self.one(c)?;
        let n = self.rows.len();
        Ok(Losses::of(n + self.missing, n, self.cause))
    }

    fn index(&mut self, c: usize) -> Result<&[ScanEntry]> {
        self.one(c)?;
        Ok(&self.index)
    }

    fn scan(&mut self, c: usize, k: usize) -> Result<Spectrum> {
        self.one(c)?;
        let at = self.row(k)?.at;
        let own = rec::spectrum(&self.source.record(at, rec::SPECTRUM, &self.limits)?)?;
        let cal = calib::parse(&own.calibration).ok_or_else(|| {
            broken(format!(
                "the m/z calibration of spectrum {} is of an unknown kind",
                own.id
            ))
        })?;
        let cal = self.masses.of(cal, own.id);
        let (x, y, profile) = self.points(k)?;
        let mz = x.iter().map(|&i| cal.mz(i)).collect();
        let e = &self.index[k];
        Ok(Spectrum {
            index: k,
            id: e.id.clone(),
            level: e.livello,
            rt: e.rt,
            polarity: e.polarita,
            profile,
            filter: e.filtro.clone(),
            precursor: e.precursore,
            mz,
            intensity: y.iter().map(|&v| v as f32).collect(),
            wide: y.iter().any(|&v| f64::from(v as f32) != v).then_some(y),
        })
    }

    /// Every variable the instrument wrote for the spectrum.
    fn scan_header(&mut self, c: usize, k: usize) -> Result<Vec<Field>> {
        self.one(c)?;
        let at = self.row(k)?.at;
        let s = rec::spectrum(&self.source.record(at, rec::SPECTRUM, &self.limits)?)?;
        Ok(self.header.variables(&self.acquisition, &s.values))
    }

    fn chromatograms(&mut self, c: usize) -> Result<Vec<ChromatogramEntry>> {
        self.one(c)?;
        let one = |(id, tipo): (&str, ChromKind)| ChromatogramEntry {
            id: id.into(),
            tipo,
            unita: UNITS.into(),
        };
        Ok([("TIC", ChromKind::Tic), ("BPC", ChromKind::Bpc)]
            .map(one)
            .into())
    }

    /// TIC and BPC of the survey scans (of every scan in a run with none), from the sums of the file.
    fn chromatogram(&mut self, c: usize, id: &str) -> Result<Chromatogram> {
        self.one(c)?;
        let (index, kind) = match id {
            "TIC" => (0, ChromKind::Tic),
            "BPC" => (1, ChromKind::Bpc),
            _ => return Err(Error::new("err.channel.unknown").with("id", id)),
        };
        let ms1 = self.index.iter().any(|e| e.livello == 1);
        let rows = || self.index.iter().filter(|e| !ms1 || e.livello == 1);
        let y = |e: &ScanEntry| {
            if index == 0 {
                e.tic
            } else {
                e.base_peak.unwrap_or(0.0)
            }
        };
        Ok(Chromatogram {
            index,
            id: id.into(),
            kind,
            q1: None,
            q3: None,
            unit: UNITS.into(),
            time: rows().map(|e| e.rt).collect(),
            intensity: rows().map(y).collect(),
        })
    }

    fn method(&mut self, c: usize) -> Result<String> {
        self.one(c)?;
        let f = self.files();
        Ok(self.header.document(f))
    }

    fn mzml_header(&mut self, c: usize) -> Result<Option<Header>> {
        self.one(c)?;
        let f = self.files();
        let folder = folder(&self.name).to_string();
        Ok(Some(self.header.mzml(&folder, f)))
    }

    fn extra_mzml(&self, s: &Spectrum) -> SpectrumExtra {
        let Some(r) = self.rows.get(s.index) else {
            return SpectrumExtra::default();
        };
        let tic = self.index[s.index].tic;
        // the sums are the file's own (of its lines, also when the profile is written), as msconvert gives them
        let top = (0..s.mz.len())
            .max_by(|&a, &b| s.intensity[a].total_cmp(&s.intensity[b]).then(b.cmp(&a)));
        SpectrumExtra {
            window: r.window,
            precursors: r.chain(s.precursor),
            tic: (tic > 0.0).then_some(tic),
            base_peak: top.filter(|_| r.base > 0.0).map(|i| (s.mz[i], r.base)),
            ..SpectrumExtra::default()
        }
    }
}
