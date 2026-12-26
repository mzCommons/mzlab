//! A file of chromatograms without mass spectra (HyStar, Empower, Chromeleon) as a `Reader`: each injection is a sample without scans, with the traces of
//! its detectors and the matrix of a diode array. A format gives a `Source`; the reader keeps the last injection read, since a sequence can hold hundreds.
use mzlab_core::error::{Error, Result};
use mzlab_core::method::{self, obj, text, SrcFile, V};
use mzlab_core::method_fields::Field as MethodField;
use mzlab_core::mzml::{Chromatogram, Spectrum};
use mzlab_core::mzmlwrite::Header;
use mzlab_core::readers::{
    ChromatogramEntry, Field, Format, Losses, Reader, Sample, ScanEntry,
};
use mzlab_core::wiff::dad::DadData;

/// What the detectors of an injection measured.
#[derive(Default)]
pub struct Run {
    pub traces: Vec<Chromatogram>,
    pub dad: Option<DadData>,
    /// Traces and detectors not read whole.
    pub lost: usize,
}

/// What the file says of an injection beside its data.
#[derive(Default, Clone)]
pub struct About {
    pub manufacturer: &'static str,
    /// The PSI-MS term of the instruments of the maker.
    pub term: (&'static str, &'static str),
    pub model: Option<String>,
    pub sample: Option<String>,
    pub operator: Option<String>,
    /// ISO 8601.
    pub acquired: Option<String>,
    /// (origin, name, value, unit).
    pub fields: Vec<(&'static str, String, String, String)>,
}

pub trait Source {
    /// The names of the injections.
    fn names(&self) -> Vec<String>;
    /// Reads injection `c`.
    fn run(&mut self, c: usize) -> Result<Run>;
    fn about(&self, c: usize) -> About;
}

pub struct TraceReader {
    id: &'static str,
    source: Box<dyn Source>,
    samples: Vec<Sample>,
    /// The last injection read.
    held: Option<(usize, Run)>,
    files: Vec<SrcFile>,
}

impl TraceReader {
    /// The reader of `source`, the format `id`; `files` are the ones it was read from.
    pub fn new(id: &'static str, source: Box<dyn Source>, files: Vec<SrcFile>) -> TraceReader {
        let sample = |(k, name): (usize, String)| Sample {
            id: k as u32,
            name,
            scansioni: 0,
            size: None,
        };
        TraceReader {
            id,
            samples: source.names().into_iter().enumerate().map(sample).collect(),
            source,
            held: None,
            files,
        }
    }

    fn one(&self, c: usize) -> Result<()> {
        (c < self.samples.len())
            .then_some(())
            .ok_or_else(|| Error::new("error.badIndex").with("c", c))
    }

    fn held(&mut self, c: usize) -> Result<&Run> {
        self.one(c)?;
        if self.held.as_ref().is_none_or(|(k, _)| *k != c) {
            self.held = None; // before the next one is read: two would take twice the memory
            let mut run = self.source.run(c)?;
            named_once(&mut run.traces);
            let total = run.dad.as_ref().map(|d| d.twc_chromatogram(0));
            run.traces.extend(total);
            for (k, t) in run.traces.iter_mut().enumerate() {
                t.index = k;
            }
            self.held = Some((c, run));
        }
        let held = self.held.as_ref().map(|(_, r)| r);
        held.ok_or_else(|| Error::new("error.badIndex").with("c", c))
    }

    fn document(&self, c: usize) -> String {
        let a = self.source.about(c);
        let src = method::Source {
            format: self.id,
            files: self.files.clone(),
            sample: None,
        };
        let s = |t: &Option<String>| t.as_deref().and_then(text);
        let fields = a.fields.iter().map(|(origin, name, value, unit)| {
            MethodField::new(origin, name, value).unit(unit)
        });
        let doc = obj(vec![
            ("schema", Some(V::s(method::SCHEMA))),
            ("origin", method::origin(&src, a.acquired.as_deref())),
            ("sample", obj(vec![("name", s(&a.sample))])),
            (
                "instrument",
                obj(vec![
                    ("manufacturer", text(a.manufacturer)),
                    ("model", s(&a.model)),
                ]),
            ),
            ("operator", obj(vec![("user", s(&a.operator))])),
            (
                "fields",
                Some(V::Arr(fields.filter_map(|f| f.json()).collect())),
            ),
        ]);
        doc.map_or_else(String::new, |d| d.json())
    }
}

/// Two detectors can give the same name: the second one gets its number.
fn named_once(traces: &mut [Chromatogram]) {
    for k in 1..traces.len() {
        let (before, rest) = traces.split_at_mut(k);
        if before.iter().any(|t| t.id == rest[0].id) {
            rest[0].id = format!("{} #{}", rest[0].id, k + 1);
        }
    }
}

impl Reader for TraceReader {
    fn format(&self) -> Format {
        Format::Altro(self.id)
    }

    fn samples(&self) -> &[Sample] {
        &self.samples
    }

    fn losses(&mut self, c: usize) -> Result<Losses> {
        let lost = self.held(c)?.lost;
        Ok(Losses::complete(0).with_detectors(lost))
    }

    fn index(&mut self, c: usize) -> Result<&[ScanEntry]> {
        self.one(c)?;
        Ok(&[])
    }

    fn scan(&mut self, _c: usize, k: usize) -> Result<Spectrum> {
        Err(Error::new("error.badIndex").with("k", k))
    }

    fn scan_header(&mut self, _c: usize, k: usize) -> Result<Vec<Field>> {
        Err(Error::new("error.badIndex").with("k", k))
    }

    fn chromatograms(&mut self, c: usize) -> Result<Vec<ChromatogramEntry>> {
        let one = |t: &Chromatogram| ChromatogramEntry {
            id: t.id.clone(),
            tipo: t.kind,
            unita: t.unit.clone(),
            terms: Default::default(),
        };
        Ok(self.held(c)?.traces.iter().map(one).collect())
    }

    fn chromatogram(&mut self, c: usize, id: &str) -> Result<Chromatogram> {
        let found = self.held(c)?.traces.iter().find(|t| t.id == id);
        found
            .cloned()
            .ok_or_else(|| Error::new("err.channel.unknown").with("id", id))
    }

    fn dad_data(&mut self, c: usize) -> Result<Option<DadData>> {
        Ok(self.held(c)?.dad.clone())
    }

    fn method(&mut self, c: usize) -> Result<String> {
        self.one(c)?;
        Ok(self.document(c))
    }

    fn mzml_header(&mut self, c: usize) -> Result<Option<Header>> {
        self.one(c)?;
        let a = self.source.about(c);
        let (term, name) = a.term;
        let mut h = Header {
            run: self.samples[c].name.clone(),
            software: ("mzLab".into(), env!("CARGO_PKG_VERSION").into()),
            instrument: Some((
                term.into(),
                match &a.model {
                    Some(m) => format!("{name}: {m}"),
                    None => name.into(),
                },
            )),
            acquired: a.acquired,
            sources: self.files.iter().map(|f| f.name.clone()).collect(),
            source_sha1: self.files.iter().filter_map(|f| f.sha1.clone()).collect(),
            ..Header::default()
        };
        h.run_params
            .push((method::USERPARAM.to_string(), self.document(c)));
        Ok(Some(h))
    }
}

/// The matrix of the spectra `rows` (time in minutes, mAU at the wavelengths `nm`, at least one).
pub fn matrix(nm: Vec<f64>, mut rows: Vec<(f64, Vec<f32>)>) -> DadData {
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows.dedup();
    let (start, stop) = (nm[0], nm[nm.len() - 1]);
    let time_min: Vec<f64> = rows.iter().map(|r| r.0).collect();
    let sum = |r: &(f64, Vec<f32>)| r.1.iter().map(|&y| f64::from(y)).sum();
    DadData {
        twc_mau: rows.iter().map(sum).collect(),
        wl_start_nm: start,
        wl_stop_nm: stop,
        wl_step_nm: (stop - start) / (nm.len() - 1).max(1) as f64,
        duration_min: time_min.last().copied().unwrap_or(0.0),
        wavelengths_nm: nm,
        time_min,
        matrix_mau: rows.into_iter().flat_map(|r| r.1).collect(),
    }
}
