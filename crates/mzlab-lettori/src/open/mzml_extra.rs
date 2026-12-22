//! The parameters of an mzML spectrum for `mzml_numpress.rs`: the header fields the app shows (`param_list`) and what the converted spectrum carries besides
//! the fields of `Spectrum` (`extra_di`): the precursors with their ion, window and activation, and the terms of the scan and of the spectrum.

use mzlab_core::mzmlwrite::{CvPar, Precursore, SpectrumExtra};
use mzlab_core::readers::ScanEntry;

use super::mzml_header::{tag_di, Tag};
use super::mzml_terms::{known, Known};

/// The most cvParams of a spectrum kept as header fields, and the most free parameters its converted form carries.
const FIELDS_MAX: usize = 64;

/// The cvParams of a spectrum header (everything before `<binaryDataArrayList`) and what the writer cannot say with its own fields.
pub(super) struct Parameter {
    pub(super) acc: String,
    pub(super) name: String,
    pub(super) value: String,
    pub(super) units: Option<String>,
}

pub(super) fn param_list(spectrum: &[u8]) -> Vec<Parameter> {
    let t = String::from_utf8_lossy(spectrum);
    let fine = t.find("<binaryDataArrayList").unwrap_or(t.len());
    tag_di(&t[..fine])
        .into_iter()
        .filter(|g| !g.closing && g.name == "cvParam")
        .take(FIELDS_MAX)
        .map(|g| Parameter {
            acc: g.get("accession").to_string(),
            name: g.get("name").to_string(),
            value: g.get("value").to_string(),
            units: Some(g.get("unitName").to_string()).filter(|u| !u.is_empty()),
        })
        .collect()
}

/// The combination term of a spectrum (571 sum, 573 median, 575 mean of spectra) and, when it has several scans, the start time (minutes) of the
/// last one. `None` for the time unless every scan has a usable time: the end is the last scan's own, never an earlier one's. Not capped like `param_list`.
fn combined(spectrum: &[u8]) -> (Option<u16>, Option<f64>) {
    let t = String::from_utf8_lossy(spectrum);
    let fine = t.find("<binaryDataArrayList").unwrap_or(t.len());
    let mut combination = None;
    let mut scans: Vec<Option<f64>> = Vec::new();
    for g in tag_di(&t[..fine]).into_iter().filter(|g| !g.closing) {
        match (g.name.as_str(), g.get("accession")) {
            ("scan", _) => scans.push(None),
            ("cvParam", a @ ("MS:1000571" | "MS:1000573" | "MS:1000575")) => {
                combination = a.strip_prefix("MS:1000").and_then(|n| n.parse().ok());
            }
            ("cvParam", "MS:1000016") => {
                let per_unit = match (g.get("unitAccession"), g.get("unitName")) {
                    ("UO:0000010", _) | (_, "second") => 1.0 / 60.0,
                    ("UO:0000028", _) | (_, "millisecond") => 1.0 / 60_000.0,
                    ("UO:0000032", _) | (_, "hour") => 60.0,
                    _ => 1.0,
                };
                let v = g
                    .get("value")
                    .trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite());
                if let Some(last) = scans.last_mut() {
                    last.get_or_insert_with(|| v.map_or(f64::NAN, |v| v * per_unit));
                }
            }
            _ => {}
        }
    }
    let end = scans
        .last()
        .copied()
        .flatten()
        .filter(|v| !v.is_nan() && combination.is_some() && scans.len() > 1);
    (combination, end)
}

/// The cvParams that `mzmlwrite` writes itself, from the fields of the `Spectrum` or of the extra. The combination and the scan times are read by `combined`.
const WRITTEN: [&str; 14] = [
    "MS:1000511",
    "MS:1000579",
    "MS:1000580",
    "MS:1000130",
    "MS:1000129",
    "MS:1000128",
    "MS:1000127",
    "MS:1000512",
    "MS:1000016",
    "MS:1000795",
    "MS:1000571",
    "MS:1000573",
    "MS:1000575",
    "MS:1000294",
];

/// The energies of an activation, the one wanted most first.
const ENERGIES: [&str; 3] = ["MS:1000045", "MS:1000138", "MS:1000509"];

/// The element of the spectrum a parameter sits in.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    Spectrum,
    Scan,
    /// A `<precursor>` outside its three parts.
    Precursor,
    Window,
    Ion,
    Activation,
    Product,
}

/// The walk over the header of a spectrum.
#[derive(Default)]
struct Walk {
    e: SpectrumExtra,
    /// `<scan>` and, in the current precursor, `<selectedIon>` elements seen.
    scans: usize,
    ions: usize,
    products: usize,
    /// The offsets of the product window: written only when they are the same.
    product_offsets: [Option<f64>; 2],
    base: [Option<f64>; 2],
    range: [Option<f64>; 2],
}

fn finite(v: &str) -> Option<f64> {
    v.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

impl Walk {
    /// A parameter the mzML we write has no place for, or whose term is not in `mzml_terms`: a userParam named by the accession and the name.
    fn free(&mut self, g: &Tag) {
        if self.e.params.len() < FIELDS_MAX {
            let name = format!("{} {}", g.get("accession"), g.get("name"));
            self.e
                .params
                .push((name.trim().to_string(), g.get("value").to_string()));
        }
    }

    /// The term as the vocabulary names it, with its unit; `None` when the term is not in the table or its unit is not one the term allows.
    fn term(g: &Tag) -> Option<(CvPar, Known)> {
        let k = known(g.get("accession"))?;
        let p = CvPar::new(g.get("accession"), k.name, g.get("value"));
        match (g.get("unitAccession"), k.units) {
            ("", _) => Some((p, k)),
            (u, units) => {
                let (a, n) = units.iter().find(|(a, _)| *a == u)?;
                Some((p.with_unit(a, n), k))
            }
        }
    }

    /// The term in `<spectrum>` or `<scan>`, else a free parameter.
    fn keep(&mut self, g: &Tag, scan: bool) {
        match Self::term(g) {
            Some((p, k)) if !k.activation => {
                let to = if scan {
                    &mut self.e.scan_params
                } else {
                    &mut self.e.cv_params
                };
                // one value per term: a repeated one is not lost
                if to.len() < FIELDS_MAX && to.iter().all(|x| x.accession != p.accession) {
                    to.push(p);
                } else {
                    self.free(g);
                }
            }
            _ => self.free(g),
        }
    }

    fn spectrum(&mut self, g: &Tag, acc: &str) {
        match acc {
            "MS:1000582" => self.e.sim = true,
            "MS:1000528" | "MS:1000527" => self.e.observed = true,
            "MS:1000504" => self.base[0] = finite(g.get("value")),
            "MS:1000505" => self.base[1] = finite(g.get("value")),
            "MS:1000285" => self.e.tic = finite(g.get("value")).filter(|v| *v > 0.0),
            _ => self.keep(g, false),
        }
    }

    fn scan(&mut self, g: &Tag, acc: &str) {
        let v = finite(g.get("value"));
        // several windows: the range they cover
        let widen = |to: &mut Option<f64>, f: fn(f64, f64) -> f64| {
            *to = v.map(|v| to.map_or(v, |t| f(t, v))).or(*to);
        };
        match acc {
            "MS:1000501" => widen(&mut self.range[0], f64::min),
            "MS:1000500" => widen(&mut self.range[1], f64::max),
            _ if self.scans > 1 => self.free(g),
            _ => self.keep(g, true),
        }
    }

    /// A parameter of the last precursor.
    fn precursor(&mut self, g: &Tag, acc: &str, place: Place) {
        let mut v = finite(g.get("value"));
        // the offsets are distances: some writers give the lower one a minus
        if place == Place::Window {
            v = v.map(f64::abs);
        }
        let first_ion = self.ions <= 1;
        let Some(p) = self.e.precursors.last_mut() else {
            return self.free(g);
        };
        let slot = match (place, acc) {
            (Place::Window, "MS:1000827") => &mut p.iso_target,
            (Place::Window, "MS:1000828") => &mut p.iso_lower,
            (Place::Window, "MS:1000829") => &mut p.iso_upper,
            // `m/z` is the term of the ion in the oldest files
            (Place::Ion, "MS:1000744" | "MS:1000040") if first_ion => &mut p.selected_mz,
            (Place::Ion, "MS:1000042")
                if first_ion && matches!(g.get("unitAccession"), "" | "MS:1000131") =>
            {
                &mut p.intensity
            }
            (Place::Ion, "MS:1000041") if first_ion && p.charge.is_none() => {
                match v {
                    Some(z) if z != 0.0 => p.charge = Some(z as i32),
                    _ => self.free(g),
                }
                return;
            }
            (Place::Activation, _) if ENERGIES.contains(&acc) && v.is_some() => {
                let new = v.map(|v| (acc.to_string(), v));
                let rank = |e: &str| ENERGIES.iter().position(|x| *x == e);
                // the writer holds one energy: the other one is a free parameter
                let left = match &p.energy {
                    Some((old, _)) if rank(old) <= rank(acc) => new,
                    _ => std::mem::replace(&mut p.energy, new),
                };
                if let Some((acc, v)) = left {
                    let name = match acc.as_str() {
                        "MS:1000045" => "collision energy",
                        "MS:1000138" => "normalized collision energy",
                        _ => "activation energy",
                    };
                    self.e.params.push((format!("{acc} {name}"), v.to_string()));
                }
                return;
            }
            (Place::Activation, _) => {
                match known(acc).filter(|k| k.activation) {
                    Some(k) => p.activation.push((acc.to_string(), k.name.to_string())),
                    None => self.free(g),
                }
                return;
            }
            _ => return self.free(g),
        };
        match v {
            Some(_) if slot.is_none() => *slot = v,
            _ => self.free(g),
        }
    }

    fn product(&mut self, g: &Tag, acc: &str) {
        let v = finite(g.get("value"));
        match acc {
            _ if self.products > 1 => self.free(g),
            "MS:1000827" => self.e.product = self.e.product.or(v),
            "MS:1000828" => self.product_offsets[0] = v,
            "MS:1000829" => self.product_offsets[1] = v,
            _ => self.free(g),
        }
    }

    fn user(&mut self, g: &Tag, place: Place) {
        let (n, v) = (g.get("name"), g.get("value"));
        if n == LEVEL_UNKNOWN {
            return;
        }
        if place == Place::Window
            && n == "ms level"
            && let (Some(p), Ok(l)) = (self.e.precursors.last_mut(), v.trim().parse())
        {
            p.ms_level = Some(l);
            return;
        }
        if self.e.params.len() < FIELDS_MAX {
            self.e.params.push((n.to_string(), v.to_string()));
        }
    }

    /// The fields that need the whole header.
    fn end(mut self) -> SpectrumExtra {
        self.e.window = self.range[0].zip(self.range[1]);
        self.e.base_peak = self.base[0].zip(self.base[1]).filter(|b| b.1 > 0.0);
        match self.product_offsets {
            [Some(a), Some(b)] if a == b && self.e.product.is_some() => {
                self.e.product_half = Some(a)
            }
            [a, b] => {
                let names = [
                    "MS:1000828 isolation window lower offset",
                    "MS:1000829 isolation window upper offset",
                ];
                for (n, v) in names.into_iter().zip([a, b]) {
                    if let Some(v) = v {
                        self.e.params.push((format!("product {n}"), v.to_string()));
                    }
                }
            }
        }
        self.e
    }
}

/// The userParam that says the level of a spectrum is unknown: the writer writes it itself.
const LEVEL_UNKNOWN: &str = "mzlab.ms_level_unknown";

/// What goes into the converted spectrum besides the fields of `Spectrum`: the precursors, the window, the terms of the scan and of the spectrum in the element they
/// come from. A term the table does not know (`mzml_terms`) and the free parameters of the file are userParams of the spectrum.
pub(super) fn extra_di(spectrum: &[u8]) -> SpectrumExtra {
    let t = String::from_utf8_lossy(spectrum);
    let end = t.find("<binaryDataArrayList").unwrap_or(t.len());
    let mut w = Walk::default();
    let mut stack: Vec<Place> = vec![Place::Spectrum];
    for g in tag_di(&t[..end]) {
        let place = stack.last().copied().unwrap_or(Place::Spectrum);
        let acc = g.get("accession");
        match g.name.as_str() {
            "cvParam" | "userParam" if g.closing => continue,
            "cvParam" if WRITTEN.contains(&acc) => continue,
            "cvParam" => {
                match place {
                    Place::Spectrum => w.spectrum(&g, acc),
                    Place::Scan => w.scan(&g, acc),
                    Place::Product => w.product(&g, acc),
                    p => w.precursor(&g, acc, p),
                }
                continue;
            }
            "userParam" => {
                w.user(&g, place);
                continue;
            }
            _ => {}
        }
        if g.closing {
            if stack.len() > 1 {
                stack.pop();
            }
            continue;
        }
        let inside = match g.name.as_str() {
            "scan" => {
                w.scans += 1;
                Place::Scan
            }
            "precursor" => {
                w.ions = 0;
                w.e.precursors.push(Precursore {
                    spectrum_ref: Some(g.get("spectrumRef").to_string()).filter(|r| !r.is_empty()),
                    ..Precursore::default()
                });
                Place::Precursor
            }
            "product" => {
                w.products += 1;
                Place::Product
            }
            "isolationWindow" if place != Place::Product => Place::Window,
            // the 0.99 draft names the ion `<ionSelection>`
            "selectedIon" | "ionSelection" => {
                w.ions += 1;
                Place::Ion
            }
            "activation" => Place::Activation,
            _ => place,
        };
        if !g.empty {
            stack.push(inside);
        }
    }
    let mut e = w.end();
    (e.combination, e.rt_end) = combined(spectrum);
    e
}

/// The positions of the scans sorted by id, to look a parent scan up.
pub(super) fn by_id(index: &[ScanEntry]) -> Vec<u32> {
    let mut v: Vec<u32> = (0..index.len() as u32).collect();
    v.sort_by(|a, b| index[*a as usize].id.cmp(&index[*b as usize].id));
    v
}

/// Drops a parent scan the file does not have (a filter took it out).
pub(super) fn known_parents(list: &mut [Precursore], index: &[ScanEntry], by_id: &[u32]) {
    for p in list {
        p.spectrum_ref = p.spectrum_ref.take().filter(|r| {
            by_id
                .binary_search_by(|k| index[*k as usize].id.as_str().cmp(r))
                .is_ok()
        });
    }
}

#[cfg(test)]
#[path = "mzml_extra_tests.rs"]
mod tests;
