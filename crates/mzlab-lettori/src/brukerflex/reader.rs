//! A Bruker flex sample folder as a `Reader`: one spectrum for each `fid` below it, whatever the number of spots.

use super::broken;
use super::header::FlexHeader;
use super::listing::{self, Row};
use super::params::{Params, MAX_SIZE};
use mzlab_core::error::{Error, Result};
use mzlab_core::method::{sha1_dyn, SrcFile};
use mzlab_core::mzml::{ChromKind, Chromatogram, Spectrum};
use mzlab_core::mzmlwrite::{Header, Precursore, SpectrumExtra};
use mzlab_core::readers::{
    ChromatogramEntry, Fiducia, Field, FileSet, Format, Limits, Losses, Member, Reader,
    ReaderEntry, Sample, ScanEntry, CONTRATTO, SPECTRUM_DAMAGED,
};

const UNITS: &str = "number of detector counts";
/// The `id` of `ENTRY`.
const ID: &str = ENTRY.id;

pub const ENTRY: ReaderEntry = ReaderEntry {
    id: "bruker-flex",
    contratto: CONTRATTO,
    // a folder with a name of its own: no extension
    estensioni: &[],
    riconosci: recognize,
    open,
};

/// Parameters that name the flex series. The same two names are an FT-ICR run in a `.d` folder, and an NMR experiment.
fn recognize(fs: &mut FileSet) -> Fiducia {
    // any of them: the parameters of the first spectrum may be the damaged ones
    let found = listing::pairs(&fs.members).iter().any(|(_, acqu)| {
        let head = acqu.map(|a| Params::new(&fs.testa(a, 2048)));
        let system = head
            .as_ref()
            .and_then(|h| h.text("SPECTROMETER/DATASYSTEM"));
        system.is_some_and(|s| s.to_ascii_lowercase().contains("flex"))
    });
    match found {
        true => Fiducia::Si,
        false => Fiducia::No,
    }
}

fn open(mut fs: FileSet, limits: &Limits) -> Result<Box<dyn Reader>> {
    if recognize(&mut fs) != Fiducia::Si {
        return Err(Error::new("err.file.brukerFlex"));
    }
    FlexReader::open(fs, limits).map(|r| Box::new(r) as Box<dyn Reader>)
}

struct FlexReader {
    members: Vec<Member>,
    limits: Limits,
    /// In the order of the index: spectrum `k` is source file `k + 1` of the mzML.
    rows: Vec<Row>,
    index: Vec<ScanEntry>,
    samples: Vec<Sample>,
    header: FlexHeader,
    /// Spectra that cannot be read.
    missing: usize,
    sha1: Option<Vec<Option<String>>>,
}

impl FlexReader {
    fn open(fs: FileSet, limits: &Limits) -> Result<FlexReader> {
        let mut members = fs.members;
        let pairs = listing::pairs(&members);
        let first = pairs.first().and_then(|p| p.0.or(p.1));
        let sample = first.map(|i| members[i].name.clone());
        let sample = listing::sample_folder(&sample.unwrap_or_default());
        limits.ok_entries(pairs.len() as u64)?;
        let mut rows = Vec::new();
        let mut first_error = None;
        for &pair in &pairs {
            match Row::read(&mut members, pair, &sample, limits) {
                Ok(r) => rows.push(r),
                Err(e) => {
                    first_error.get_or_insert(e);
                }
            }
        }
        // a sample with nothing to read says why; one with some spectra counts the others
        if rows.is_empty() {
            return Err(first_error.unwrap_or_else(|| broken("no spectrum")));
        }
        let start = listing::in_order(&mut rows);
        let head = Params::new(&listing::content(&mut members[rows[0].acqu], MAX_SIZE)?);
        let index: Vec<ScanEntry> = (1..).zip(&rows).map(|(n, r)| r.entry(n, start)).collect();
        Ok(FlexReader {
            samples: vec![Sample {
                id: 0,
                name: sample,
                scansioni: rows.len(),
                size: None,
            }],
            header: FlexHeader::new(&head, &rows),
            missing: pairs.len() - rows.len(),
            limits: *limits,
            members,
            rows,
            index,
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

    /// The files of the spectra, first every `fid` in the order of the index, then their parameters.
    fn files(&mut self) -> Vec<SrcFile> {
        let fids = self.rows.iter().map(|r| r.fid);
        let order: Vec<usize> = fids.chain(self.rows.iter().map(|r| r.acqu)).collect();
        let members = &mut self.members;
        let sums = self.sha1.get_or_insert_with(|| {
            let mut one = |i: &usize| {
                let m = &mut members[*i];
                let known = m.sha1.clone();
                known.or_else(|| sha1_dyn(&mut *m.data, m.dim).ok())
            };
            order.iter().map(&mut one).collect()
        });
        let file = |(i, sha1): (&usize, &Option<String>)| SrcFile {
            name: self.members[*i].name.clone(),
            sha1: sha1.clone(),
            bytes: self.members[*i].dim,
        };
        order.iter().zip(sums.iter()).map(file).collect()
    }

    fn sample(&self) -> String {
        let name = &self.samples[0].name;
        name.rsplit('/').next().unwrap_or(name).to_string()
    }
}

impl Reader for FlexReader {
    fn format(&self) -> Format {
        Format::Altro(ID)
    }

    fn not_carried(&self) -> &'static [(&'static str, &'static str)] {
        crate::not_carried::BRUKER_FLEX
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
        Ok(Losses::of(n + self.missing, n, SPECTRUM_DAMAGED))
    }

    fn index(&mut self, c: usize) -> Result<&[ScanEntry]> {
        self.one(c)?;
        Ok(&self.index)
    }

    /// Every sample of the digitizer from time zero on, zeros included, as the maker's software exports it.
    fn scan(&mut self, c: usize, k: usize) -> Result<Spectrum> {
        self.one(c)?;
        self.row(k)?;
        let row = &self.rows[k];
        let counts = row.counts(&mut self.members, &self.limits)?;
        let point = |(i, y): (usize, &i32)| Some((row.calibration.mz(i)?, *y));
        let (mz, y): (Vec<f64>, Vec<i32>) = counts.iter().enumerate().filter_map(point).unzip();
        if !mz.is_sorted() {
            return Err(broken(format!("the m/z of {} do not rise", row.place)));
        }
        let e = &self.index[k];
        let exact = y.iter().all(|&v| f64::from(v as f32) == f64::from(v));
        Ok(Spectrum {
            index: k,
            id: e.id.clone(),
            level: e.livello,
            rt: e.rt,
            polarity: e.polarita,
            profile: true,
            filter: e.filtro.clone(),
            precursor: e.precursore,
            mz,
            intensity: y.iter().map(|&v| v as f32).collect(),
            wide: (!exact).then(|| y.iter().map(|&v| f64::from(v)).collect()),
        })
    }

    /// Every parameter of the spectrum with one value.
    fn scan_header(&mut self, c: usize, k: usize) -> Result<Vec<Field>> {
        self.one(c)?;
        let acqu = self.row(k)?.acqu;
        let p = Params::new(&listing::content(&mut self.members[acqu], MAX_SIZE)?);
        let field = |(name, value): (&str, &str)| Field {
            name: name.to_string(),
            valore: value.to_string(),
            unita: None,
            cv: None,
        };
        Ok(p.scalars().map(field).collect())
    }

    fn chromatograms(&mut self, c: usize) -> Result<Vec<ChromatogramEntry>> {
        self.one(c)?;
        let one = |(id, tipo): (&str, ChromKind)| ChromatogramEntry {
            id: id.into(),
            tipo,
            unita: UNITS.into(),
            terms: Default::default(),
        };
        Ok([("TIC", ChromKind::Tic), ("BPC", ChromKind::Bpc)]
            .map(one)
            .into())
    }

    /// The total and the largest count of the MS spectra (of every spectrum in a sample with none) against the time they were acquired.
    fn chromatogram(&mut self, c: usize, id: &str) -> Result<Chromatogram> {
        self.one(c)?;
        let (index, kind) = match id {
            "TIC" => (0, ChromKind::Tic),
            "BPC" => (1, ChromKind::Bpc),
            _ => return Err(Error::new("err.channel.unknown").with("id", id)),
        };
        let ms1 = self.index.iter().any(|e| e.livello == 1);
        let rows = || self.index.iter().filter(|e| !ms1 || e.livello == 1);
        let y = |e: &ScanEntry| match index {
            0 => e.tic,
            _ => e.base_peak.unwrap_or(0.0),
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
        Ok(self.header.document(&self.sample(), f))
    }

    fn mzml_header(&mut self, c: usize) -> Result<Option<Header>> {
        self.one(c)?;
        let f = self.files();
        Ok(Some(self.header.mzml(&self.sample(), f)))
    }

    fn extra_mzml(&self, s: &Spectrum) -> SpectrumExtra {
        let Some(r) = self.rows.get(s.index) else {
            return SpectrumExtra::default();
        };
        let ion = |mz: f64| Precursore {
            selected_mz: Some(mz),
            iso_target: Some(mz),
            activation: vec![("MS:1002000".into(), "LIFT".into())],
            ..Precursore::default()
        };
        let params = [("spot", &r.spot), ("laser shots", &r.shots)];
        SpectrumExtra {
            precursors: s.precursor.map(ion).into_iter().collect(),
            params: params
                .into_iter()
                .filter_map(|(n, v)| Some((n.to_string(), v.clone()?)))
                .collect(),
            ..SpectrumExtra::default()
        }
    }
}
