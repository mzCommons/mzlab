//! An IONTOF file as a `Reader`: one profile spectrum for each scan over the surface, or the total alone where the file has only that.

use super::header::IontofHeader;
use super::run::{Decoded, Run};
use super::tree::{Tree, MAGIC};
use super::{broken, find};
use crate::tof_frames;
use mzlab_core::error::{Error, Result};
use mzlab_core::method::SrcFile;
use mzlab_core::mzml::{ChromKind, Chromatogram, Spectrum};
use mzlab_core::mzmlwrite::{Header, Precursore, SpectrumExtra};
use mzlab_core::readers::{
    damages_one, ChromatogramEntry, Fiducia, Field, FileSet, Format, Limits, Reader, ReaderEntry,
    Sample, ScanEntry, CONTRATTO,
};

const UNITS: &str = "number of detector counts";
const EXTENSIONS: [&str; 4] = [".itm", ".ita", ".itmx", ".itax"];

pub const ENTRY: ReaderEntry = ReaderEntry {
    id: "iontof",
    contratto: CONTRATTO,
    estensioni: &EXTENSIONS,
    riconosci: recognize,
    open,
};

fn member(fs: &FileSet) -> Option<usize> {
    EXTENSIONS.iter().find_map(|e| fs.find(e))
}

fn recognize(fs: &mut FileSet) -> Fiducia {
    match member(fs) {
        Some(i) if fs.testa(i, MAGIC.len()) == MAGIC => Fiducia::Si,
        _ => Fiducia::No,
    }
}

fn open(fs: FileSet, limits: &Limits) -> Result<Box<dyn Reader>> {
    IontofReader::open(fs, limits).map(|r| Box::new(r) as Box<dyn Reader>)
}

struct IontofReader {
    name: String,
    dim: u64,
    sha1: Option<Option<String>>,
    tree: Tree,
    header: IontofHeader,
    run: Run,
    index: Vec<ScanEntry>,
    samples: Vec<Sample>,
    /// The base peak of each spectrum, once the totals are known.
    tops: Option<Vec<f64>>,
}

impl IontofReader {
    fn open(mut fs: FileSet, limits: &Limits) -> Result<IontofReader> {
        let i = member(&fs).ok_or_else(|| fs.not_accepted())?;
        let m = fs.members.remove(i);
        let mut tree = Tree::new(m.data, m.dim, limits);
        let stem = m.name.rsplit(['/', '\\']).next().unwrap_or(&m.name);
        let run = find::read(&mut tree, limits)?;
        let run = run.filter(|r| r.spectra > 0).ok_or_else(|| {
            // the analysis of an Orbitrap run, or a file of settings: the raw run beside it has the spectra
            Error::new("err.file.iontofNoSpectra").with("name", stem)
        })?;
        limits.ok_entries(run.spectra as u64)?;
        let index = index(&run);
        Ok(IontofReader {
            samples: vec![Sample {
                id: 0,
                name: stem.to_string(),
                scansioni: index.len(),
                size: None,
            }],
            header: IontofHeader::new(&run, ENTRY.id),
            name: m.name,
            dim: m.dim,
            sha1: m.sha1.map(Some),
            tree,
            run,
            index,
            tops: None,
        })
    }

    fn one(&self, c: usize) -> Result<()> {
        (c == 0)
            .then_some(())
            .ok_or_else(|| Error::new("error.badIndex").with("c", c))
    }

    fn decode(&mut self, k: usize) -> Result<Decoded> {
        if k >= self.index.len() {
            return Err(Error::new("error.badIndex").with("k", k));
        }
        self.run.decode(&mut self.tree, k)
    }

    /// Reads every spectrum once for its total and its base peak: no version of the file has both.
    fn totals(&mut self) -> Result<&[f64]> {
        if self.tops.is_none() {
            let mut tops = Vec::with_capacity(self.index.len());
            for k in 0..self.index.len() {
                let y: Vec<f64> = match self.decode(k) {
                    Ok(Decoded::Bins(p)) => p.iter().map(|p| f64::from(p.2)).collect(),
                    Ok(Decoded::Lines(_, y)) => y,
                    // the spectrum itself says that it is damaged
                    Err(e) if damages_one(&e) => Vec::new(),
                    Err(e) => return Err(e),
                };
                self.index[k].tic = y.iter().sum();
                tops.push(y.iter().copied().fold(0.0, f64::max));
            }
            self.tops = Some(tops);
        }
        Ok(self.tops.as_deref().unwrap_or_default())
    }

    fn files(&mut self) -> Vec<SrcFile> {
        let tree = &mut self.tree;
        vec![SrcFile {
            name: self.name.clone(),
            sha1: self.sha1.get_or_insert_with(|| tree.sha1()).clone(),
            bytes: self.dim,
        }]
    }
}

fn index(run: &Run) -> Vec<ScanEntry> {
    (0..run.spectra)
        .map(|k| ScanEntry {
            id: format!("scan={}", k + 1),
            rt: run.times.get(k).copied().unwrap_or(0.0),
            livello: run.level,
            polarita: run.polarity,
            tic: 0.0,
            base_peak: None,
            filtro: if run.orbitrap { "FTMS" } else { "TOF MS" }.into(),
            precursore: run.chosen.map(|c| c.mz),
            position: None,
        })
        .collect()
}

impl Reader for IontofReader {
    fn format(&self) -> Format {
        Format::Altro(ENTRY.id)
    }

    fn not_carried(&self) -> &'static [(&'static str, &'static str)] {
        crate::not_carried::IONTOF
    }

    fn samples(&self) -> &[Sample] {
        &self.samples
    }

    fn index(&mut self, c: usize) -> Result<&[ScanEntry]> {
        self.one(c)?;
        self.totals()?;
        Ok(&self.index)
    }

    fn index_without_tic(&mut self, c: usize) -> Result<&[ScanEntry]> {
        self.one(c)?;
        Ok(&self.index)
    }

    /// The counts with their masses, and a zero at the sides of each group of bins.
    fn scan(&mut self, c: usize, k: usize) -> Result<Spectrum> {
        self.one(c)?;
        match self.decode(k)? {
            Decoded::Bins(points) => {
                let law = self.run.law(k).ok_or_else(|| broken("no MassScale"))?;
                let mz = |bin| law.mz(bin);
                let bins = tof_frames::sum(&tof_frames::finished(points, mz));
                Ok(tof_frames::spectrum(k, &self.index[k], &bins, mz))
            }
            Decoded::Lines(mz, y) => {
                let e = &self.index[k];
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
                    wide: Some(y),
                })
            }
        }
    }

    /// The choice this program makes on the flight times, so that it can be seen.
    fn scan_header(&mut self, c: usize, k: usize) -> Result<Vec<Field>> {
        self.one(c)?;
        if k >= self.index.len() {
            return Err(Error::new("error.badIndex").with("k", k));
        }
        let shift = self.run.shift().map(|(a, b)| Field {
            name: "flight time correction, first to last column".into(),
            valore: format!("{a:+} to {b:+}"),
            unita: Some("channels".into()),
            cv: None,
        });
        Ok(shift.into_iter().collect())
    }

    fn chromatograms(&mut self, c: usize) -> Result<Vec<ChromatogramEntry>> {
        self.one(c)?;
        if self.run.times.is_empty() {
            return Ok(Vec::new());
        }
        let one = |id: &str, tipo: ChromKind| ChromatogramEntry {
            id: id.into(),
            tipo,
            unita: UNITS.into(),
            terms: Default::default(),
        };
        Ok(vec![one("TIC", ChromKind::Tic), one("BPC", ChromKind::Bpc)])
    }

    fn chromatogram(&mut self, c: usize, id: &str) -> Result<Chromatogram> {
        let list = self.chromatograms(c)?;
        let place = list.iter().position(|e| e.id == id);
        let index = place.ok_or_else(|| Error::new("err.channel.unknown").with("id", id))?;
        let intensity = match list[index].tipo {
            ChromKind::Tic => self.index(c)?.iter().map(|e| e.tic).collect(),
            _ => self.totals()?.to_vec(),
        };
        Ok(Chromatogram {
            index,
            id: id.into(),
            kind: list[index].tipo,
            q1: None,
            q3: None,
            unit: list[index].unita.clone(),
            time: self.index.iter().map(|e| e.rt).collect(),
            intensity,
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
        let stem = &self.samples[0].name;
        let run = stem.rsplit_once('.').map_or(stem.as_str(), |s| s.0);
        let run = run.to_string();
        Ok(Some(self.header.mzml(&run, f)))
    }

    fn scan_extra(&mut self, _c: usize, _k: usize, _s: &Spectrum) -> SpectrumExtra {
        let ion = self.run.chosen.map(|c| Precursore {
            selected_mz: Some(c.mz),
            iso_target: Some(c.mz),
            iso_lower: c.width.map(|w| w / 2.0),
            iso_upper: c.width.map(|w| w / 2.0),
            activation: vec![(
                "MS:1000422".into(),
                "beam-type collision-induced dissociation".into(),
            )],
            energy: c.energy.map(|e| ("MS:1000045".into(), e)),
            ..Precursore::default()
        });
        SpectrumExtra {
            precursors: ion.into_iter().collect(),
            untimed: self.run.times.is_empty(),
            ..SpectrumExtra::default()
        }
    }
}
