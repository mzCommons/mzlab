//! The child tables of the spectra (scans, precursors, selected ions) as mzML text. The columns are decoded once for the whole table,
//! never per spectrum: a run has as many spectra as the tables have rows.
use std::collections::HashMap;
use std::fmt::Write;

use super::head::{esc, param_xml};
use super::names;
use super::spectra::num;
use super::table::{PVal, Param, Table};

/// The mobility of each row (`ion_mobility_value` with the term `ion_mobility_type`), left out where `given` says the row has that term already.
fn mobilities(t: &Table, given: impl Fn(usize, &str) -> bool) -> Vec<String> {
    let kinds = t.texts("ion_mobility_type");
    let one = |(r, (v, kind)): (usize, (Option<f64>, Option<String>))| {
        let (v, kind) = v.zip(kind)?;
        let unit = match kind.as_str() {
            "MS:1002815" => Some("MS:1002814"),
            "MS:1002476" => Some("UO:0000028"),
            "MS:1001581" => Some("UO:0000218"),
            _ => None,
        };
        let p = Param {
            name: names::name(&kind).into(),
            value: Some(PVal::Text(num(v))),
            unit: unit.map(String::from),
            accession: Some(kind),
        };
        let new = !given(r, p.accession.as_deref()?);
        new.then(|| param_xml(&p))
    };
    let values = t.f64s("ion_mobility_value").into_iter().zip(kinds);
    values
        .enumerate()
        .map(|x| one(x).unwrap_or_default())
        .collect()
}

/// Whether the parameters `p` have the term `acc`.
fn has(p: &[Param], acc: &str) -> bool {
    p.iter().any(|p| p.accession.as_deref() == Some(acc))
}

/// The rows of a child table by `source_index`.
fn by_source(source: &[Option<i64>]) -> HashMap<i64, Vec<usize>> {
    let mut m: HashMap<i64, Vec<usize>> = HashMap::new();
    for (i, s) in source.iter().enumerate() {
        if let Some(s) = s {
            m.entry(*s).or_default().push(i);
        }
    }
    m
}

/// The scans of the spectra.
pub struct Scans {
    rows: HashMap<i64, Vec<usize>>,
    /// The cvParams of the mapped columns, per row.
    own: Vec<String>,
    config: Vec<Option<i64>>,
    low: Vec<Vec<f64>>,
    high: Vec<Vec<f64>>,
    params: Vec<Vec<Param>>,
    mobility: Vec<String>,
}

impl Scans {
    pub fn new(t: &Table, own: Vec<String>) -> Scans {
        let params = t.params("parameters");
        let mobility = mobilities(t, |r, acc| {
            has(&params[r], acc) || own[r].contains(&format!("\"{acc}\""))
        });
        Scans {
            mobility,
            rows: by_source(&t.ints("source_index")),
            own,
            config: t.ints("instrument_configuration_id"),
            low: t.list_f64("scan_windows.list.item.scan_window_lower_limit"),
            high: t.list_f64("scan_windows.list.item.scan_window_upper_limit"),
            params,
        }
    }

    /// The `<scanList>` of spectrum `k`, whose id is `id`.
    pub fn write(&self, xml: &mut String, k: usize, id: &str) {
        let Some(rows) = self.rows.get(&(k as i64)) else {
            return;
        };
        let _ = write!(xml, "<scanList count=\"{}\"><cvParam cvRef=\"MS\" accession=\"MS:1000795\" name=\"no combination\" value=\"\"/>", rows.len());
        for &r in rows {
            xml.push_str("<scan");
            if let Some(c) = self.config[r] {
                let _ = write!(xml, " instrumentConfigurationRef=\"{c}\"");
            }
            let _ = write!(xml, " spectrumRef=\"{}\">", esc(id));
            xml.push_str(&self.own[r]);
            xml.push_str(&self.mobility[r]);
            self.params[r]
                .iter()
                .for_each(|p| xml.push_str(&param_xml(p)));
            if let Some((l, h)) = self
                .low
                .get(r)
                .zip(self.high.get(r))
                .filter(|(l, h)| !l.is_empty() && l.len() == h.len())
            {
                let _ = write!(xml, "<scanWindowList count=\"{}\">", l.len());
                for (a, b) in l.iter().zip(h) {
                    let w = |acc: &str, name: &str, v: f64| {
                        param_xml(&Param {
                            accession: Some(acc.into()),
                            name: name.into(),
                            value: Some(PVal::Text(num(v))),
                            unit: Some("MS:1000040".into()),
                        })
                    };
                    let _ = write!(
                        xml,
                        "<scanWindow>{}{}</scanWindow>",
                        w("MS:1000501", "scan window lower limit", *a),
                        w("MS:1000500", "scan window upper limit", *b)
                    );
                }
                xml.push_str("</scanWindowList>");
            }
            xml.push_str("</scan>");
        }
        xml.push_str("</scanList>");
    }
}

/// The target and the offsets of an isolation window (m/z), each when the file gives it.
fn isolation_terms(v: [Option<f64>; 3]) -> String {
    let terms = [
        ("MS:1000827", "isolation window target m/z"),
        ("MS:1000828", "isolation window lower offset"),
        ("MS:1000829", "isolation window upper offset"),
    ];
    let one = |(acc, name): (&str, &str), v: Option<f64>| {
        v.map(|v| {
            param_xml(&Param {
                accession: Some(acc.into()),
                name: name.into(),
                value: Some(PVal::Text(num(v))),
                unit: Some("MS:1000040".into()),
            })
        })
        .unwrap_or_default()
    };
    terms.iter().zip(v).map(|(t, v)| one(*t, v)).collect()
}

/// The dissociation method and the collision energy of an activation.
fn activation_terms(method: Option<&str>, energy: Option<f64>) -> String {
    let mut o = String::new();
    if let Some(d) = method {
        o.push_str(&param_xml(&Param {
            accession: Some(d.into()),
            name: names::name(d).into(),
            value: None,
            unit: None,
        }));
    }
    if let Some(e) = energy {
        o.push_str(&param_xml(&Param {
            accession: Some("MS:1000045".into()),
            name: "collision energy".into(),
            value: Some(PVal::Text(num(e))),
            unit: Some("UO:0000266".into()),
        }));
    }
    o
}

/// The ions selected by the precursors.
struct Ions {
    /// The rows by `(source_index, precursor_index)`.
    rows: HashMap<(i64, i64), Vec<usize>>,
    mz: Vec<Option<f64>>,
    charge: Vec<Option<i64>>,
    intensity: Vec<Option<f64>>,
    params: Vec<Vec<Param>>,
    mobility: Vec<String>,
}

impl Ions {
    fn new(t: &Table) -> Ions {
        let (s, p) = (t.ints("source_index"), t.ints("precursor_index"));
        let mut rows: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        for (i, key) in s.into_iter().zip(p).enumerate() {
            if let (Some(s), Some(p)) = key {
                rows.entry((s, p)).or_default().push(i);
            }
        }
        let params = t.params("parameters");
        Ions {
            rows,
            mobility: mobilities(t, |r, acc| has(&params[r], acc)),
            mz: t.f64s("selected_ion_mz"),
            charge: t.ints("charge_state"),
            intensity: t.f64s("peak_intensity"),
            params,
        }
    }

    fn write(&self, xml: &mut String, key: (i64, i64)) {
        let Some(rows) = self.rows.get(&key) else {
            return;
        };
        let _ = write!(xml, "<selectedIonList count=\"{}\">", rows.len());
        for &r in rows {
            xml.push_str("<selectedIon>");
            let put = |acc: &str, name: &str, v: Option<f64>, unit: Option<&str>| {
                v.map(|v| {
                    param_xml(&Param {
                        accession: Some(acc.into()),
                        name: name.into(),
                        value: Some(PVal::Text(num(v))),
                        unit: unit.map(String::from),
                    })
                })
                .unwrap_or_default()
            };
            xml.push_str(&put(
                "MS:1000744",
                "selected ion m/z",
                self.mz[r],
                Some("MS:1000040"),
            ));
            xml.push_str(&put(
                "MS:1000041",
                "charge state",
                self.charge[r].map(|v| v as f64),
                None,
            ));
            xml.push_str(&put(
                "MS:1000042",
                "peak intensity",
                self.intensity[r],
                Some("MS:1000131"),
            ));
            xml.push_str(&self.mobility[r]);
            self.params[r]
                .iter()
                .for_each(|p| xml.push_str(&param_xml(p)));
            xml.push_str("</selectedIon>");
        }
        xml.push_str("</selectedIonList>");
    }
}

/// The precursors of the spectra, with their ions.
pub struct Precursors {
    rows: HashMap<i64, Vec<usize>>,
    source: Vec<Option<i64>>,
    index: Vec<Option<i64>>,
    id: Vec<Option<String>>,
    /// Target, lower and upper offset of the isolation window.
    window: [Vec<Option<f64>>; 3],
    window_params: Vec<Vec<Param>>,
    method: Vec<Option<String>>,
    energy: Vec<Option<f64>>,
    activation_params: Vec<Vec<Param>>,
    ions: Option<Ions>,
}

impl Precursors {
    pub fn new(t: &Table, ions: Option<&Table>) -> Precursors {
        let source = t.ints("source_index");
        Precursors {
            rows: by_source(&source),
            source,
            index: t.ints("precursor_index"),
            id: t.texts("precursor_id"),
            window: [
                t.f64s("isolation_window.isolation_window_target"),
                t.f64s("isolation_window.isolation_window_lower_offset"),
                t.f64s("isolation_window.isolation_window_upper_offset"),
            ],
            window_params: t.params("isolation_window.parameters"),
            method: t.texts("activation.dissociation_method"),
            energy: t.f64s("activation.collision_energy"),
            activation_params: t.params("activation.parameters"),
            ions: ions.map(Ions::new),
        }
    }

    /// The `<precursorList>` of spectrum `k`.
    pub fn write(&self, xml: &mut String, k: usize) {
        let Some(rows) = self.rows.get(&(k as i64)) else {
            return;
        };
        let _ = write!(xml, "<precursorList count=\"{}\">", rows.len());
        for &r in rows {
            xml.push_str("<precursor");
            if let Some(p) = &self.id[r] {
                let _ = write!(xml, " spectrumRef=\"{}\"", esc(p));
            }
            xml.push_str("><isolationWindow>");
            let iso_r = [self.window[0][r], self.window[1][r], self.window[2][r]];
            xml.push_str(&isolation_terms(iso_r));
            self.window_params[r]
                .iter()
                .for_each(|p| xml.push_str(&param_xml(p)));
            xml.push_str("</isolationWindow>");
            if let (Some(s), Some(p), Some(ions)) = (self.source[r], self.index[r], &self.ions) {
                ions.write(xml, (s, p));
            }
            xml.push_str("<activation>");
            xml.push_str(&activation_terms(self.method[r].as_deref(), self.energy[r]));
            self.activation_params[r]
                .iter()
                .for_each(|p| xml.push_str(&param_xml(p)));
            xml.push_str("</activation></precursor>");
        }
        xml.push_str("</precursorList>");
    }
}
