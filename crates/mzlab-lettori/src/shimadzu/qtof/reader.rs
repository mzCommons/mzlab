//! `impl Reader` of the Q-TOF `.lcd` (the struct is in `mod.rs`).

use mzlab_core::error::{Error, Result};
use mzlab_core::mzml::{ChromKind, Chromatogram, Spectrum};
use mzlab_core::mzmlwrite::{Header, SpectrumExtra};
use mzlab_core::readers::{
    ChromatogramEntry, Field, Format, Losses, Reader, Sample, ScanEntry, SPECTRUM_DAMAGED,
    TRUNCATED,
};
use mzlab_core::wiff::dad::DadData;

use super::points;
use super::{QtofReader, Row};
use crate::shimadzu::load::{Fam, UNITS};
use crate::shimadzu::{meta, pda, refusal};

impl QtofReader {
    fn one(&self, c: usize) -> Result<()> {
        (c == 0)
            .then_some(())
            .ok_or_else(|| Error::new("error.badIndex").with("c", c))
    }

    fn row(&self, k: usize) -> Result<(&Row, &ScanEntry)> {
        self.rows
            .get(k)
            .zip(self.index.get(k))
            .ok_or_else(|| Error::new("error.badIndex").with("k", k))
    }

    /// The points of a scan and whether they are a profile. A profile starts and ends at the scan range with no ions, as msconvert writes it.
    fn points(&self, r: &Row) -> Option<(Vec<f64>, Vec<u64>, bool)> {
        let cal = self.calibration[usize::from(r.event.negative)]?;
        let (mut mz, mut y) = (Vec::new(), Vec::new());
        let mut add = |m: f64, i: u64| {
            mz.push(m);
            y.push(i);
        };
        if self.profile.is_empty() {
            let (h, b) = points::record(&self.centroid, r.centroid)?;
            for (t, i) in points::centroids(&h, b)? {
                add(cal.mz(t as f64), r.event.scale(i));
            }
            return Some((mz, y, false));
        }
        let (h, b) = points::record(&self.profile, r.profile)?;
        let (points, sum) = points::profile(&h, b)?;
        if sum != r.sum {
            return None;
        }
        add(r.event.window.0, 0);
        for (bin, i) in points {
            add(cal.bin(bin), r.event.scale(i));
        }
        add(r.event.window.1, 0);
        Some((mz, y, true))
    }

    fn id(&self) -> (&str, u64, &str) {
        (&self.name, self.dim, &self.sha1)
    }
}

impl Reader for QtofReader {
    fn format(&self) -> Format {
        Format::Altro("shimadzu")
    }

    fn losses(&mut self, c: usize) -> Result<Losses> {
        self.one(c)?;
        let (n, cause) = (self.rows.len(), [SPECTRUM_DAMAGED, TRUNCATED]);
        let l = Losses::of(n + self.missing, n, cause[usize::from(self.cut)]);
        Ok(pda::told(l, self.uv.as_ref(), self.cut))
    }

    fn missing(&mut self, _c: usize) -> usize {
        if self.cut {
            self.missing
        } else {
            0
        }
    }

    fn not_carried(&self) -> &'static [(&'static str, &'static str)] {
        crate::not_carried::SHIMADZU_QTOF
    }

    fn samples(&self) -> &[Sample] {
        &self.samples
    }

    fn index(&mut self, c: usize) -> Result<&[ScanEntry]> {
        self.one(c)?;
        Ok(&self.index)
    }

    fn scan(&mut self, c: usize, k: usize) -> Result<Spectrum> {
        self.one(c)?;
        let (r, v) = self.row(k)?;
        let (mz, y, profile) = self
            .points(r)
            .ok_or_else(|| refusal(&format!("the data of scan {} are damaged", r.number)))?;
        let wide = y
            .iter()
            .any(|&y| y > crate::shimadzu::F32_EXACT)
            .then(|| y.iter().map(|&y| y as f64).collect());
        Ok(Spectrum {
            index: k,
            id: v.id.clone(),
            level: v.livello,
            rt: v.rt,
            polarity: v.polarita,
            profile,
            filter: v.filtro.clone(),
            precursor: v.precursore,
            mz,
            intensity: y.iter().map(|&y| y as f32).collect(),
            wide,
        })
    }

    fn scan_header(&mut self, c: usize, k: usize) -> Result<Vec<Field>> {
        self.one(c)?;
        let (r, v) = self.row(k)?;
        let field = |name: &str, value: String| Field {
            name: name.into(),
            valore: value,
            unita: None,
            cv: None,
        };
        Ok(vec![
            field("record", r.number.to_string()),
            field("event", r.event.number.to_string()),
            field("TIC", v.tic.to_string()),
        ])
    }

    fn chromatograms(&mut self, c: usize) -> Result<Vec<ChromatogramEntry>> {
        self.one(c)?;
        let entry = |c: Chromatogram| ChromatogramEntry {
            id: c.id,
            tipo: c.kind,
            unita: c.unit,
            terms: Default::default(),
        };
        let tic = ChromatogramEntry {
            id: "TIC".into(),
            tipo: ChromKind::Tic,
            unita: UNITS.into(),
            terms: Default::default(),
        };
        let uv = self.uv.as_ref().map(|p| entry(p.trace(1)));
        Ok([Some(tic), uv].into_iter().flatten().collect())
    }

    /// The TIC of the survey scans (of every scan in a run with none).
    fn chromatogram(&mut self, c: usize, id: &str) -> Result<Chromatogram> {
        self.one(c)?;
        if id != "TIC" {
            let uv = self.uv.as_ref().map(|p| p.trace(1));
            if let Some(t) = uv.filter(|t| t.id == id) {
                return Ok(t);
            }
            return Err(Error::new("err.channel.unknown").with("id", id));
        }
        let survey = self.index.iter().any(|e| e.livello == 1);
        let rows = || self.index.iter().filter(|e| !survey || e.livello == 1);
        Ok(Chromatogram {
            index: 0,
            id: id.into(),
            kind: ChromKind::Tic,
            q1: None,
            q3: None,
            unit: UNITS.into(),
            time: rows().map(|e| e.rt).collect(),
            intensity: rows().map(|e| e.tic).collect(),
        })
    }

    fn dad_data(&mut self, c: usize) -> Result<Option<DadData>> {
        self.one(c)?;
        Ok(self.uv.as_ref().map(|p| p.data.clone()))
    }

    fn method(&mut self, c: usize) -> Result<String> {
        self.one(c)?;
        Ok(meta::document(
            self.id(),
            Fam::QTof,
            &self.seen,
            &self.meta,
            true,
        ))
    }

    fn mzml_header(&mut self, c: usize) -> Result<Option<Header>> {
        self.one(c)?;
        Ok(Some(meta::header(
            self.id(),
            Fam::QTof,
            &self.seen,
            &self.meta,
        )))
    }

    fn extra_mzml(&self, s: &Spectrum) -> SpectrumExtra {
        let Ok((r, v)) = self.row(s.index) else {
            return SpectrumExtra::default();
        };
        SpectrumExtra {
            window: Some(r.event.window),
            tic: Some(v.tic),
            base_peak: Some(r.base),
            ..SpectrumExtra::default()
        }
    }
}
