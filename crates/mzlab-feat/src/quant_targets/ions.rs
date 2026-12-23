//! The opt-in ion scale of `quant.targets` (`ions`): per row the area, height and Poisson S/N in ions and the factor of its file and polarity with
//! its source, written after every other column; per file and polarity the factor and the log of its choice. The cps columns never change.

#[cfg(not(feature = "ions"))]
use mzlab_core::error::Error;
use mzlab_core::error::Result;
use mzlab_core::ionscale::ScanKind;
#[cfg(feature = "ions")]
use mzlab_core::ionscale::Source;
use mzlab_core::json::Out;
#[cfg(feature = "ions")]
use mzlab_core::quant_ions::peak_ions;
use mzlab_core::quant_ions::{FileScale, PeakIons};

use super::params::Params;
use super::run::Hit;

/// The header cells added with `ions`, after every other column.
pub const HEADER_IONS: &str = "area_ions,height_ions,sn_ions,ions_per_cps,ion_source,ion_scan_type";

/// The ion scale of one row: the factor of its file and polarity and, where a peak was found, the peak in ions.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RowIons {
    pub kind: ScanKind,
    /// `method`, `data`, or empty when the file gave no factor.
    pub source: &'static str,
    /// The factor of the scan of the apex (the one of the file unless the fill time changes from scan to scan).
    pub seconds: Option<f64>,
    pub peak: Option<PeakIons>,
}

/// What a build without the feature `ions` (the `.wasm` `quanttargets`, which the page loads when `ions` is off) answers to `ions` on: the page
/// loads `quantions` for those runs, so this is a guard, never a path of the product.
#[cfg(not(feature = "ions"))]
pub(crate) fn refuse(p: &Params) -> Result<()> {
    if p.ions {
        return Err(Error::new("err.quant.targets.noIonBuild"));
    }
    Ok(())
}

#[cfg(feature = "ions")]
pub(crate) fn refuse(_: &Params) -> Result<()> {
    Ok(())
}

/// The ion factor of the scans the polarity group of `routes` sweeps, `None` without the opt-in.
#[cfg(feature = "ions")]
pub(crate) fn scale_of<R: mzlab_core::idxread::ReadAt>(
    routes: &mut mzlab_core::routes::Routes<R>,
    p: &Params,
) -> Result<Option<FileScale>> {
    p.ions_ask()
        .map(|a| routes.file_ion_scale(&a, p.ms_level))
        .transpose()
}

#[cfg(not(feature = "ions"))]
pub(crate) fn scale_of<R: mzlab_core::idxread::ReadAt>(
    _: &mut mzlab_core::routes::Routes<R>,
    p: &Params,
) -> Result<Option<FileScale>> {
    refuse(p).map(|_| None)
}

/// The members of one polarity group of `files[].ion_scale`: the factor, its evidence and the log of its choice.
#[cfg(feature = "ions")]
pub(crate) fn members(s: &FileScale) -> String {
    s.members()
}

#[cfg(not(feature = "ions"))]
pub(crate) fn members(_: &FileScale) -> String {
    String::new()
}

/// The ion scale of the peak `hit` of the trace (`rt` min, `y` cps) at the factor of `scale`.
#[cfg(feature = "ions")]
pub(crate) fn of_hit(scale: &FileScale, hit: Option<&Hit>, rt: &[f64], y: &[f64]) -> RowIons {
    let f = scale.factor.as_ref();
    let mut seconds = f.map(|f| f.seconds);
    let peak = f.zip(hit).map(|(f, h)| {
        let span = (h.start_rt, h.end_rt);
        let (over, apex) = (scale.exposure.as_ref()).map_or((1.0, 1.0), |e| e.of_peak(rt, y, span));
        let s = (f.seconds * over, f.seconds * apex);
        seconds = Some(s.1);
        peak_ions(rt, y, span, h.area, h.height, s)
    });
    RowIons {
        kind: scale.kind,
        source: match f.map(|f| f.source) {
            Some(Source::Method) => "method",
            Some(Source::Data) => "data",
            None => "",
        },
        seconds,
        peak,
    }
}

/// Without the feature no scale is ever made (`scale_of` gives `None`): the row of a scale that exists carries no peak.
#[cfg(not(feature = "ions"))]
pub(crate) fn of_hit(scale: &FileScale, _: Option<&Hit>, _: &[f64], _: &[f64]) -> RowIons {
    RowIons {
        kind: scale.kind,
        source: "",
        seconds: None,
        peak: None,
    }
}

impl RowIons {
    fn cells(&self) -> [Option<String>; 6] {
        let p = self.peak.as_ref();
        [
            p.and_then(|p| p.area).map(|v| format!("{v}")),
            p.map(|p| format!("{}", p.height)),
            p.and_then(|p| p.sn).map(|v| format!("{v}")),
            self.seconds
                .map(|s| format!("{}", mzlab_core::json::round(s, 9))),
            Some(self.source.to_string()).filter(|s| !s.is_empty()),
            Some(self.kind.name().to_string()),
        ]
    }

    /// The cells after the other columns of the CSV: a comma then each value, empty when there is none.
    pub fn csv(&self) -> String {
        self.cells()
            .iter()
            .map(|c| format!(",{}", c.as_deref().unwrap_or("")))
            .collect()
    }

    /// The members after the others of a JSON row: numbers as in the table, text quoted, no value `null`.
    pub fn json(&self, o: &mut Out) {
        let names = HEADER_IONS.split(',');
        for (k, (name, v)) in names.zip(self.cells()).enumerate() {
            o.raw(",").str(name).raw(":");
            match v {
                None => o.raw("null"),
                Some(v) if k >= 4 => o.str(&v),
                Some(v) => o.raw(&v),
            };
        }
    }
}
