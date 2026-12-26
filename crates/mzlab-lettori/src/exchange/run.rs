//! A run of one sample from one file, whatever the format: the reader of the format finds the scans, the traces and the diode array, `Run` answers for them as a `Reader`.

use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::ReadAt;
use mzlab_core::method::{self, obj, text, Source, SrcFile, V};
use mzlab_core::method_fields::Field as MethodField;
use mzlab_core::mzml::{ChromKind, Chromatogram, Spectrum};
use mzlab_core::mzmlwrite::{Header, SpectrumExtra};
use mzlab_core::readers::{
    ChromatogramEntry, Field, Format, Losses, Member, Reader, Sample, ScanEntry, TRUNCATED,
};
use mzlab_core::wiff::dad::DadData;

pub(crate) const COUNTS: &str = "number of detector counts";

/// The m/z values and the intensities of a scan.
pub(crate) type Points = (Vec<f64>, Vec<f32>);

/// The part of a format that reads the points of scan `k`, in the order of m/z.
pub(crate) trait Layout {
    fn points(&mut self, data: &mut dyn ReadAt, k: usize) -> Result<Points>;
}

/// One spectrum of the run as the index shows it.
#[derive(Debug, Clone, Default)]
pub(crate) struct Scan {
    /// Minutes; `None` when the file does not say it.
    pub(crate) time: Option<f64>,
    pub(crate) level: u8,
    pub(crate) polarity: i8,
    pub(crate) precursor: Option<f64>,
    pub(crate) profile: bool,
    pub(crate) total: f64,
    pub(crate) top: f64,
    /// Some of its points are missing from the file.
    pub(crate) partial: bool,
    /// What the file says of this spectrum alone: (name, value).
    pub(crate) fields: Vec<(String, String)>,
}

impl Scan {
    /// The total, the highest point and the kind of a spectrum with these points.
    pub(crate) fn of(points: &Points) -> Scan {
        Scan {
            level: 1,
            total: points.1.iter().map(|v| f64::from(*v)).sum(),
            top: f64::from(points.1.iter().copied().fold(0.0, f32::max)),
            profile: super::looks_profile(&points.0, &points.1),
            ..Scan::default()
        }
    }
}

/// What the file says of the whole run.
#[derive(Debug, Clone, Default)]
pub(crate) struct About {
    /// ISO 8601.
    pub(crate) acquired: Option<String>,
    pub(crate) maker: Option<String>,
    pub(crate) model: Option<String>,
    pub(crate) sample: Option<String>,
    /// ("source" | "analyzer" | "detector", accession, name).
    pub(crate) components: Vec<(String, String, String)>,
    /// (name in the file, value, does it name a person or a place).
    pub(crate) fields: Vec<(String, String, bool)>,
}

pub(crate) struct Run {
    pub(crate) id: &'static str,
    pub(crate) not_carried: &'static [(&'static str, &'static str)],
    pub(crate) file: Member,
    pub(crate) scans: Vec<Scan>,
    /// Traces of the file itself; without one of its own, a run with scans gets their total and highest point.
    pub(crate) traces: Vec<Chromatogram>,
    pub(crate) dad: Option<DadData>,
    /// Scans, rows of the diode array or traces the file declares and does not hold.
    pub(crate) lost: usize,
    pub(crate) about: About,
    pub(crate) layout: Box<dyn Layout>,
}

/// The name of a member without its folders.
pub(crate) fn base(name: &str) -> &str {
    name.rsplit(['/', '\\']).next().unwrap_or(name)
}

impl Run {
    pub(crate) fn boxed(mut self) -> Box<dyn Reader> {
        if !self.scans.is_empty() && !self.traces.iter().any(|t| t.kind == ChromKind::Tic) {
            let made = |(id, kind, y): (&str, ChromKind, fn(&Scan) -> f64)| Chromatogram {
                index: 0,
                id: id.into(),
                kind,
                q1: None,
                q3: None,
                unit: COUNTS.into(),
                time: self.scans.iter().map(|s| s.time.unwrap_or(0.0)).collect(),
                intensity: self.scans.iter().map(y).collect(),
            };
            let mut own: Vec<Chromatogram> = vec![
                made(("TIC", ChromKind::Tic, |s| s.total)),
                made(("BPC", ChromKind::Bpc, |s| s.top)),
            ];
            own.append(&mut self.traces);
            self.traces = own;
        }
        for (k, t) in self.traces.iter_mut().enumerate() {
            t.index = k;
        }
        let index = self.scans.iter().enumerate();
        let index = index.map(|(k, s)| ScanEntry {
            id: format!("scan={}", k + 1),
            rt: s.time.unwrap_or(0.0),
            livello: s.level,
            polarita: s.polarity,
            tic: s.total,
            base_peak: Some(s.top),
            filtro: String::new(),
            precursore: s.precursor,
            position: None,
        });
        Box::new(Open {
            index: index.collect(),
            samples: vec![Sample {
                id: 0,
                name: base(&self.file.name).to_string(),
                scansioni: self.scans.len(),
                size: None,
            }],
            untimed: !self.scans.is_empty() && self.scans.iter().all(|s| s.time.is_none()),
            sha1: None,
            run: self,
        })
    }
}

struct Open {
    run: Run,
    index: Vec<ScanEntry>,
    samples: Vec<Sample>,
    untimed: bool,
    sha1: Option<Option<String>>,
}

impl Open {
    fn one(&self, c: usize) -> Result<()> {
        (c == 0)
            .then_some(())
            .ok_or_else(|| Error::new("error.badIndex").with("c", c))
    }

    fn at(&self, k: usize) -> Result<&Scan> {
        let s = self.run.scans.get(k);
        s.ok_or_else(|| Error::new("error.badIndex").with("k", k))
    }

    fn sum(&mut self) -> Option<String> {
        let m = &mut self.run.file;
        let sum = self.sha1.get_or_insert_with(|| {
            let known = m.sha1.clone();
            known.or_else(|| method::sha1_dyn(&mut *m.data, m.dim).ok())
        });
        sum.clone()
    }

    fn short(&self) -> usize {
        self.run.scans.iter().filter(|s| s.partial).count() + self.run.lost
    }

    fn document(&mut self) -> String {
        let files = vec![SrcFile {
            sha1: self.sum(),
            name: self.run.file.name.clone(),
            bytes: self.run.file.dim,
        }];
        let (format, a) = (self.run.id, &self.run.about);
        let src = Source {
            format,
            files,
            sample: None,
        };
        let fields = a.fields.iter().filter_map(|(name, value, personal)| {
            let f = MethodField::new(&format!("{format}:field"), name, value);
            if *personal { f.id() } else { f }.json()
        });
        let of = |t: &Option<String>| t.as_deref().and_then(text);
        let doc = obj(vec![
            ("schema", Some(V::s(method::SCHEMA))),
            ("origin", method::origin(&src, a.acquired.as_deref())),
            ("sample", obj(vec![("name", of(&a.sample))])),
            (
                "instrument",
                obj(vec![
                    ("manufacturer", of(&a.maker)),
                    ("model", of(&a.model)),
                ]),
            ),
            ("fields", Some(V::Arr(fields.collect()))),
        ]);
        doc.map_or_else(String::new, |d| d.json())
    }
}

impl Reader for Open {
    fn format(&self) -> Format {
        Format::Altro(self.run.id)
    }

    fn not_carried(&self) -> &'static [(&'static str, &'static str)] {
        self.run.not_carried
    }

    fn samples(&self) -> &[Sample] {
        &self.samples
    }

    fn missing(&mut self, _c: usize) -> usize {
        self.short()
    }

    /// A spectrum cut inside its points keeps those before: it counts as declared and not read.
    fn losses(&mut self, c: usize) -> Result<Losses> {
        self.one(c)?;
        let all = self.run.scans.len() + self.run.lost;
        Ok(Losses::of(all, all - self.short(), TRUNCATED).with_no_times(self.untimed))
    }

    fn index(&mut self, c: usize) -> Result<&[ScanEntry]> {
        self.one(c)?;
        Ok(&self.index)
    }

    fn scan(&mut self, c: usize, k: usize) -> Result<Spectrum> {
        self.one(c)?;
        let s = self.at(k)?.clone();
        let (mz, intensity) = self.run.layout.points(&mut *self.run.file.data, k)?;
        Ok(Spectrum {
            index: k,
            id: self.index[k].id.clone(),
            level: s.level,
            rt: s.time.unwrap_or(0.0),
            polarity: s.polarity,
            profile: s.profile,
            filter: String::new(),
            precursor: s.precursor,
            mz,
            intensity,
            wide: None,
        })
    }

    fn scan_header(&mut self, c: usize, k: usize) -> Result<Vec<Field>> {
        self.one(c)?;
        let fields = self.at(k)?.fields.iter();
        Ok(fields
            .map(|(name, value)| Field {
                name: name.clone(),
                valore: value.clone(),
                unita: None,
                cv: None,
            })
            .collect())
    }

    fn chromatograms(&mut self, c: usize) -> Result<Vec<ChromatogramEntry>> {
        self.one(c)?;
        let traces = self.run.traces.iter();
        Ok(traces
            .map(|t| ChromatogramEntry {
                id: t.id.clone(),
                tipo: t.kind,
                unita: t.unit.clone(),
                terms: Default::default(),
            })
            .collect())
    }

    fn chromatogram(&mut self, c: usize, id: &str) -> Result<Chromatogram> {
        self.one(c)?;
        let found = self.run.traces.iter().find(|t| t.id == id);
        found
            .cloned()
            .ok_or_else(|| Error::new("err.channel.unknown").with("id", id))
    }

    fn dad_data(&mut self, c: usize) -> Result<Option<DadData>> {
        self.one(c)?;
        Ok(self.run.dad.clone())
    }

    fn method(&mut self, c: usize) -> Result<String> {
        self.one(c)?;
        Ok(self.document())
    }

    fn mzml_header(&mut self, c: usize) -> Result<Option<Header>> {
        self.one(c)?;
        let (sum, document) = (self.sum(), self.document());
        let (name, a) = (&self.samples[0].name, &self.run.about);
        let model = a.model.as_ref();
        Ok(Some(Header {
            run: name
                .rsplit_once('.')
                .map_or(name.as_str(), |(s, _)| s)
                .into(),
            software: ("mzLab".into(), env!("CARGO_PKG_VERSION").into()),
            instrument: model.map(|m| ("MS:1000031".to_string(), m.clone())),
            acquired: a.acquired.clone(),
            components: a.components.clone(),
            sources: vec![name.clone()],
            source_sha1: sum.into_iter().collect(),
            run_params: vec![(method::USERPARAM.to_string(), document)],
            ..Header::default()
        }))
    }

    fn extra_mzml(&self, s: &Spectrum) -> SpectrumExtra {
        let own = self.run.scans.get(s.index);
        SpectrumExtra {
            params: own.map_or_else(Vec::new, |s| s.fields.clone()),
            untimed: self.untimed,
            ..SpectrumExtra::default()
        }
    }
}
