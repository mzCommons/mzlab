//! A Bruker miniTDF folder (the spectra ProteoScape exports, docs/agenti/bruker-minitdf.md): `*.ms2spectrum.parquet` with its `.bin`, and the
//! survey frames of `*.msframe.parquet` with their `.bin` and the m/z axis of `*.mzcalib.parquet`. Spectra in order of retention time.
use super::header::BrukerHeader;
use super::minitdf_tables::{broken, msms, survey, Table};
use super::tdf_helpers::{absent, bad_index, cartella};
use mzlab_core::error::Result;
use mzlab_core::method::SrcFile;
use mzlab_core::mzml::{ChromKind, Chromatogram, Spectrum};
use mzlab_core::mzmlwrite::{CvPar, Frame, Header, Precursore, SpectrumExtra};
use mzlab_core::readers::{
    ChromatogramEntry, Fiducia, Field, FileSet, Format, Limits, Losses, Member, Reader,
    ReaderEntry, Sample, ScanEntry, CONTRATTO, SPECTRUM_DAMAGED,
};
use std::collections::HashMap;

const MS2: &str = ".ms2spectrum";
const MS1: &str = ".msframe";
const UNITS: &str = "Arbitrary Intensity Units";

pub const ENTRY_MINITDF: ReaderEntry = ReaderEntry {
    id: "bruker-minitdf",
    contratto: CONTRATTO,
    estensioni: &[".d"],
    riconosci: recognize,
    open,
};

fn recognize(fs: &mut FileSet) -> Fiducia {
    let mut best = Fiducia::No;
    for kind in [MS2, MS1] {
        if fs.find(&format!("{kind}.parquet")).is_some() {
            if fs.find(&format!("{kind}.bin")).is_some() {
                return Fiducia::Si;
            }
            best = Fiducia::Forse;
        }
    }
    best
}

fn open(fs: FileSet, limits: &Limits) -> Result<Box<dyn Reader>> {
    MiniTdf::open(fs, limits).map(|r| Box::new(r) as Box<dyn Reader>)
}

/// What a row of the two tables says of a spectrum.
#[derive(Clone, Default)]
struct Row {
    ms2: bool,
    id: u64,
    /// Seconds.
    time: f64,
    polarity: i8,
    peaks: usize,
    offset: u64,
    tic: f64,
    mz: Option<f64>,
    charge: Option<i32>,
    intensity: Option<f64>,
    ce: Option<f64>,
    k0: Option<f64>,
    /// Mobility scans of a survey frame, as the table says.
    scans: usize,
}

struct MiniTdf {
    rows: Vec<Row>,
    bins: [Option<Member>; 2],
    /// Every member read, for the sources of the mzML.
    others: Vec<Member>,
    axis: Vec<f64>,
    /// 1/K0 of each mobility scan (`.timscalib.parquet`).
    ramp: Vec<f64>,
    limits: Limits,
    testata: BrukerHeader,
    campioni: Vec<Sample>,
    indice: Vec<ScanEntry>,
    known_tic: bool,
    lost: usize,
}

/// The member whose name ends with `suffix`.
fn take(fs: &mut FileSet, suffix: &str) -> Option<Member> {
    fs.find(suffix).map(|i| fs.members.remove(i))
}

fn positive(x: f64) -> Option<f64> {
    (x > 0.0).then_some(x)
}

/// The rows of `*.msframe.parquet`.
fn frames(t: &mut Table) -> Vec<Row> {
    let (id, time, n) = (
        t.nums("FrameId"),
        t.nums("RetentionTime"),
        t.nums("NumPeaks"),
    );
    let scans = t.nums("NumScans");
    let (at, sum, pol) = (
        t.nums("BinaryOffset"),
        t.nums("SummedIntensities"),
        t.texts("Polarity"),
    );
    (0..t.rows)
        .map(|i| Row {
            id: id[i] as u64,
            time: time[i],
            peaks: n[i] as usize,
            scans: scans[i] as usize,
            offset: at[i] as u64,
            tic: positive(sum[i]).unwrap_or(0.0),
            polarity: match pol[i].as_str() {
                "+" => 1,
                "-" => -1,
                _ => 0,
            },
            ..Row::default()
        })
        .collect()
}

/// The rows of `*.ms2spectrum.parquet`.
fn products(t: &mut Table) -> Vec<Row> {
    let (id, time, n) = (t.nums("Id"), t.nums("RetentionTime"), t.nums("NumPeaks"));
    let at = t.nums("BinaryOffset");
    let (mono, top) = (t.nums("MonoisotopicMz"), t.nums("LargestPeakMz"));
    let (z, sum) = (t.nums("Charge"), t.nums("Intensity"));
    let (ce, k0) = (t.nums("CollisionEnergy"), t.nums("ooK0"));
    (0..t.rows)
        .map(|i| Row {
            ms2: true,
            id: id[i] as u64,
            time: time[i],
            peaks: n[i] as usize,
            offset: at[i] as u64,
            mz: positive(mono[i]).or(positive(top[i])),
            charge: positive(z[i]).map(|x| x as i32),
            intensity: positive(sum[i]),
            ce: positive(ce[i]),
            k0: positive(k0[i]),
            ..Row::default()
        })
        .collect()
}

/// `GlobalMetadata`: the `Key` and `Value` columns.
fn metadata(m: &mut Member, limits: &Limits, out: &mut HashMap<String, String>) {
    // a damaged side table leaves the run without its description, not without its spectra
    let Ok(mut t) = Table::open(&mut *m.data, m.dim, limits) else {
        return;
    };
    let (k, v) = (t.texts("Key"), t.texts("Value"));
    for (k, v) in k.into_iter().zip(v) {
        out.entry(k).or_insert(v);
    }
}

fn testata(meta: &HashMap<String, String>) -> BrukerHeader {
    let get = |k: &str| meta.get(k).filter(|v| !v.is_empty()).cloned();
    BrukerHeader {
        model: get("InstrumentName"),
        series: get("InstrumentSerialNumber"),
        maker: get("InstrumentVendor"),
        software: get("AcquisitionSoftware").map(|n| (n, get("AcquisitionSoftwareVersion"))),
        created: get("AcquisitionDateTime"),
        sample: get("SampleName"),
        ..BrukerHeader::default()
    }
}

impl MiniTdf {
    fn open(mut fs: FileSet, limits: &Limits) -> Result<MiniTdf> {
        let first = fs
            .members
            .first()
            .map(|m| m.name.clone())
            .unwrap_or_default();
        let mut rows = Vec::new();
        let mut bins = [None, None];
        let mut others = Vec::new();
        for (k, kind) in [MS1, MS2].into_iter().enumerate() {
            let table = take(&mut fs, &format!("{kind}.parquet"));
            let bin = take(&mut fs, &format!("{kind}.bin"));
            let Some(mut table) = table else {
                continue;
            };
            let Some(bin) = bin else {
                let base = table.name.rsplit(['/', '\\']).next().unwrap_or_default();
                return Err(absent(&table.name, &base.replace(".parquet", ".bin")));
            };
            let mut t = Table::open(&mut *table.data, table.dim, limits)?;
            rows.extend(if k == 0 {
                frames(&mut t)
            } else {
                products(&mut t)
            });
            drop(t);
            bins[k] = Some(bin);
            others.push(table);
        }
        if others.is_empty() {
            return Err(absent(&first, "*.ms2spectrum.parquet"));
        }
        let mut meta = HashMap::new();
        for kind in ["mswriter", "ms2writer"] {
            if let Some(mut m) = take(&mut fs, &format!("{kind}.globalmetadata.parquet")) {
                metadata(&mut m, limits, &mut meta);
                others.push(m);
            }
        }
        let mut axis = Vec::new();
        if let Some(mut m) = take(&mut fs, ".mzcalib.parquet") {
            axis = Table::open(&mut *m.data, m.dim, limits)?.doubles("Axis");
            others.push(m);
        }
        let mut ramp = Vec::new();
        if let Some(mut m) = take(&mut fs, ".timscalib.parquet") {
            ramp = Table::open(&mut *m.data, m.dim, limits)?.doubles("Axis");
            others.push(m);
        }
        // as for a .tdf run: the tables are named with their SHA-1, the blocks without
        for m in &mut others {
            if m.sha1.is_none() {
                m.sha1 = mzlab_core::method::sha1_dyn(&mut *m.data, m.dim).ok();
            }
        }
        let mut r = MiniTdf {
            rows,
            bins,
            others,
            axis,
            ramp,
            limits: *limits,
            testata: testata(&meta),
            campioni: Vec::new(),
            indice: Vec::new(),
            known_tic: false,
            lost: 0,
        };
        r.order(&first)?;
        Ok(r)
    }

    /// Spectra in order of time, a survey frame before the spectra of its precursors; those that cannot be read are left out and counted.
    fn order(&mut self, first: &str) -> Result<()> {
        let all = self.rows.len();
        let axis = self.axis.len() > 1;
        let dims = [0, 1].map(|k| self.bins[k].as_ref().map_or(0, |m| m.dim));
        self.rows.retain(|r| {
            let within = r.offset.saturating_add(8) <= dims[usize::from(r.ms2)];
            within && (r.ms2 || axis)
        });
        self.lost = all - self.rows.len();
        if self.rows.is_empty() {
            return Err(broken("no spectrum can be read"));
        }
        // the spectra of the precursors have no polarity of their own: that of the frame at their time, else of the run
        let parents: HashMap<u64, i8> = self
            .rows
            .iter()
            .filter(|r| !r.ms2)
            .map(|r| (r.time.to_bits(), r.polarity))
            .collect();
        let run = parents.values().copied().next().unwrap_or(0);
        for r in self.rows.iter_mut().filter(|r| r.ms2) {
            r.polarity = parents.get(&r.time.to_bits()).copied().unwrap_or(run);
        }
        self.rows
            .sort_by(|a, b| a.time.total_cmp(&b.time).then(a.ms2.cmp(&b.ms2)));
        self.indice = self.rows.iter().map(entry).collect();
        let name = cartella(first).unwrap_or(first);
        self.campioni = vec![Sample {
            id: 1,
            name: self.testata.sample.clone().unwrap_or_else(|| name.into()),
            scansioni: self.rows.len(),
            size: None,
        }];
        Ok(())
    }

    fn one(&self, c: usize) -> Result<()> {
        if c > 0 {
            return Err(bad_index(c));
        }
        Ok(())
    }

    fn spectrum(&mut self, k: usize) -> Result<Spectrum> {
        let r = self.rows.get(k).cloned().ok_or_else(|| bad_index(k))?;
        let bin = self.bins[usize::from(r.ms2)]
            .as_mut()
            .ok_or_else(|| broken("no data file"))?;
        let (mz, intensity, wide) = if r.ms2 {
            let (mz, y) = msms(&mut *bin.data, bin.dim, r.offset, r.peaks, &self.limits)?;
            (mz, y, None)
        } else {
            let (mut p, _) = survey(&mut *bin.data, bin.dim, r.offset, r.peaks, &self.limits)?;
            // the spectrum is the sum over the mobility scans
            p.dedup_by(|b, a| {
                let same = a.0 == b.0;
                if same {
                    a.2 += b.2;
                }
                same
            });
            let mz = p
                .iter()
                .map(|x| self.axis.get(x.0 as usize).copied())
                .collect::<Option<Vec<f64>>>()
                .ok_or_else(|| broken("a peak past the m/z axis"))?;
            let y: Vec<f64> = p.iter().map(|x| x.2 as f64).collect();
            let narrow = y.iter().map(|&x| x as f32).collect();
            let broad = y.iter().any(|&x| x > 16_777_216.0);
            (mz, narrow, broad.then_some(y))
        };
        let e = &self.indice[k];
        Ok(Spectrum {
            index: k,
            id: e.id.clone(),
            level: e.livello,
            rt: e.rt,
            polarity: e.polarita,
            profile: false,
            filter: e.filtro.clone(),
            precursor: r.mz,
            mz,
            intensity,
            wide,
        })
    }

    /// The TIC of the product spectra, summed from their points; one that cannot be read keeps 0 and says its error when asked for.
    fn complete(&mut self) {
        if std::mem::replace(&mut self.known_tic, true) {
            return;
        }
        for k in 0..self.rows.len() {
            if self.rows[k].ms2
                && let Ok(s) = self.spectrum(k)
            {
                self.indice[k].tic = s.intensity.iter().map(|&x| f64::from(x)).sum();
            }
        }
    }

    fn files(&self) -> Vec<SrcFile> {
        let file = |m: &Member, sha1: Option<String>| SrcFile {
            name: m.name.clone(),
            sha1,
            bytes: m.dim,
        };
        let tables = self.others.iter().map(|m| file(m, m.sha1.clone()));
        let blocks = self.bins.iter().flatten().map(|m| file(m, None));
        tables.chain(blocks).collect()
    }

    /// The points of survey frame `k` before the sum, each with its 1/K0. `None` for a product spectrum, without a calibration that
    /// covers the scans and for a block that does not decode.
    fn unadded(&mut self, k: usize) -> Option<Frame> {
        let r = self.rows.get(k).filter(|r| !r.ms2)?.clone();
        let bin = self.bins[0].as_mut()?;
        let (p, scans) = survey(&mut *bin.data, bin.dim, r.offset, r.peaks, &self.limits).ok()?;
        let ramp = self.ramp.get(..scans)?;
        let mz = |x: &(u64, u32, u64)| self.axis.get(x.0 as usize).copied();
        Some(Frame {
            mz: p.iter().map(mz).collect::<Option<_>>()?,
            intensity: p.iter().map(|x| x.2 as f32).collect::<Vec<_>>().into(),
            mobility: p
                .iter()
                .map(|x| ramp[x.1 as usize] as f32)
                .collect::<Vec<_>>()
                .into(),
            array: 0,
            curve: None,
        })
    }
}

fn entry(r: &Row) -> ScanEntry {
    let id = match r.ms2 {
        true => format!("precursor={}", r.id),
        false => format!("frame={}", r.id),
    };
    ScanEntry {
        filtro: id.clone(),
        id,
        rt: r.time / 60.0,
        livello: if r.ms2 { 2 } else { 1 },
        polarita: r.polarity,
        tic: r.tic,
        base_peak: None,
        precursore: r.mz,
        position: None,
    }
}

impl Reader for MiniTdf {
    fn format(&self) -> Format {
        Format::Altro("bruker-minitdf")
    }

    fn not_carried(&self) -> &'static [(&'static str, &'static str)] {
        // without a calibration that covers the scans, the points of the survey frames have no 1/K0
        match self
            .rows
            .iter()
            .any(|r| !r.ms2 && r.scans > self.ramp.len())
        {
            false => &crate::not_carried::BRUKER_MINITDF[1..],
            true => crate::not_carried::BRUKER_MINITDF,
        }
    }

    fn samples(&self) -> &[Sample] {
        &self.campioni
    }

    fn missing(&mut self, _c: usize) -> usize {
        self.lost
    }

    fn losses(&mut self, c: usize) -> Result<Losses> {
        self.one(c)?;
        let n = self.rows.len();
        Ok(Losses::of(n + self.lost, n, SPECTRUM_DAMAGED))
    }

    fn index(&mut self, c: usize) -> Result<&[ScanEntry]> {
        self.one(c)?;
        self.complete();
        Ok(&self.indice)
    }

    fn index_without_tic(&mut self, c: usize) -> Result<&[ScanEntry]> {
        self.one(c)?;
        Ok(&self.indice)
    }

    fn scan(&mut self, c: usize, k: usize) -> Result<Spectrum> {
        self.one(c)?;
        self.spectrum(k)
    }

    fn scan_header(&mut self, c: usize, k: usize) -> Result<Vec<Field>> {
        self.one(c)?;
        let r = self.rows.get(k).ok_or_else(|| bad_index(k))?;
        let field = |name: &str, value: String, cv: &str| Field {
            name: name.into(),
            valore: value,
            unita: None,
            cv: Some(cv.into()),
        };
        Ok([
            r.charge
                .map(|z| field("charge state", z.to_string(), "MS:1000041")),
            r.ce.map(|e| field("collision energy", e.to_string(), "MS:1000045")),
            r.k0.map(|k| field("inverse reduced ion mobility", k.to_string(), "MS:1002815")),
        ]
        .into_iter()
        .flatten()
        .collect())
    }

    fn chromatograms(&mut self, c: usize) -> Result<Vec<ChromatogramEntry>> {
        self.one(c)?;
        Ok([("TIC", ChromKind::Tic), ("BPC", ChromKind::Bpc)]
            .into_iter()
            .map(|(id, tipo)| ChromatogramEntry {
                id: id.into(),
                tipo,
                unita: UNITS.into(),
                terms: Default::default(),
            })
            .collect())
    }

    fn chromatogram(&mut self, c: usize, id: &str) -> Result<Chromatogram> {
        self.one(c)?;
        let (tic, kind, index) = match id {
            "TIC" => (true, ChromKind::Tic, 0),
            "BPC" => (false, ChromKind::Bpc, 1),
            _ => return Err(bad_index(0)),
        };
        // over the survey frames; an export without them, over every spectrum
        let ms1 = self.rows.iter().any(|r| !r.ms2);
        if tic && !ms1 {
            self.complete();
        }
        let ks: Vec<usize> = (0..self.rows.len())
            .filter(|&k| !ms1 || !self.rows[k].ms2)
            .collect();
        let mut intensity = Vec::with_capacity(ks.len());
        for &k in &ks {
            intensity.push(if tic {
                self.indice[k].tic
            } else {
                let y = self.spectrum(k).map(|s| s.intensity).unwrap_or_default();
                f64::from(y.into_iter().fold(0.0f32, f32::max))
            });
        }
        Ok(Chromatogram {
            index,
            id: id.into(),
            kind,
            q1: None,
            q3: None,
            unit: UNITS.into(),
            time: ks.iter().map(|&k| self.indice[k].rt).collect(),
            intensity,
        })
    }

    fn method(&mut self, c: usize) -> Result<String> {
        self.one(c)?;
        let files = self.files();
        Ok(self.testata.document(files))
    }

    fn mzml_header(&mut self, c: usize) -> Result<Option<Header>> {
        self.one(c)?;
        let doc = self.method(c)?;
        let names: Vec<_> = self.files().into_iter().map(|f| (f.name, f.sha1)).collect();
        let first = names.first().map(|n| n.0.clone()).unwrap_or_default();
        let folder = cartella(&first).unwrap_or(&first).to_string();
        Ok(Some(self.testata.header(&folder, &names, doc)))
    }

    fn scan_extra(&mut self, _c: usize, k: usize, s: &Spectrum) -> SpectrumExtra {
        let mut e = self.extra_mzml(s);
        e.frame = self.unadded(k);
        e
    }

    // no row reads the points of the frame
    fn row_extra(&mut self, _c: usize, _k: usize, s: &Spectrum) -> SpectrumExtra {
        self.extra_mzml(s)
    }

    fn extra_mzml(&self, s: &Spectrum) -> SpectrumExtra {
        let mut e = SpectrumExtra::default();
        let Some(r) = self.rows.get(s.index).filter(|r| r.ms2) else {
            return e;
        };
        // the export holds the selected ion, not the isolation window: no window is written
        e.precursors.extend(r.mz.map(|mz| Precursore {
            selected_mz: Some(mz),
            charge: r.charge,
            intensity: r.intensity,
            energy: r.ce.map(|x| ("MS:1000045".to_string(), x)),
            ..Precursore::default()
        }));
        e.scan_params.extend(r.k0.map(|k| {
            CvPar::new("MS:1002815", "inverse reduced ion mobility", k)
                .with_unit("MS:1002814", "volt-second per square centimeter")
        }));
        e
    }
}
