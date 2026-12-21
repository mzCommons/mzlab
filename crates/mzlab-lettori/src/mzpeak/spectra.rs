//! The spectra of the run as mzML: one `<spectrum>` per row of `spectra_metadata`, with its scans, precursors and selected ions joined by `source_index`.
//! The arrays are one placeholder per spectrum (`MS:1002841` = `data:N` or `peaks:N`) that `fill::Fill` replaces with the real arrays when the reader asks for the spectrum.
use std::collections::HashMap;
use std::fmt::Write;

use super::head::{esc, param_xml};
use super::names;
use super::table::{PVal, Param, Table};

/// A column of a metadata table that is one controlled term.
#[derive(Debug, Clone)]
pub struct Mapped {
    pub path: String,
    pub accession: String,
    pub name: String,
    pub unit: Option<String>,
    /// The value of the column is itself a term (a CURIE), or a flag that the term is present.
    pub term: bool,
}

fn std_term(path: &str, acc: &str, unit: Option<&str>, term: bool) -> Mapped {
    Mapped {
        path: path.into(),
        accession: acc.into(),
        name: names::name(acc).into(),
        unit: unit.map(String::from),
        term,
    }
}

/// The columns the specification defines for the spectrum table.
pub fn standard_meta() -> Vec<Mapped> {
    vec![
        std_term("ms_level", "MS:1000511", None, false),
        std_term("spectrum_representation", "MS:1000525", None, true),
        std_term("spectrum_type", "MS:1000559", None, true),
        std_term(
            "lowest_observed_mz",
            "MS:1000528",
            Some("MS:1000040"),
            false,
        ),
        std_term(
            "highest_observed_mz",
            "MS:1000527",
            Some("MS:1000040"),
            false,
        ),
        std_term("base_peak_mz", "MS:1000504", Some("MS:1000040"), false),
        std_term(
            "base_peak_intensity",
            "MS:1000505",
            Some("MS:1000131"),
            false,
        ),
        std_term("total_ion_current", "MS:1000285", None, false),
    ]
}

/// The columns the specification defines for the scan table.
pub fn standard_scans() -> Vec<Mapped> {
    vec![
        std_term("scan_start_time", "MS:1000016", Some("UO:0000031"), false),
        std_term("filter_string", "MS:1000512", None, false),
        std_term(
            "ion_injection_time",
            "MS:1000927",
            Some("UO:0000028"),
            false,
        ),
        std_term("preset_scan_configuration", "MS:1000616", None, false),
    ]
}

fn num(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        v.to_string()
    }
}

/// One cvParam of a column value; `None` when the row has no value.
fn term_xml(
    m: &Mapped,
    text: Option<String>,
    n: Option<f64>,
    flag: Option<bool>,
) -> Option<String> {
    let unit = m.unit.as_deref().map(String::from);
    let p = |acc: &str, name: &str, value: Option<PVal>| {
        param_xml(&Param {
            accession: Some(acc.into()),
            name: name.into(),
            value,
            unit: unit.clone(),
        })
    };
    if m.term {
        return match (text, flag) {
            (Some(c), _) if !c.is_empty() => Some(p(&c, names::name(&c), None)),
            (_, Some(true)) => Some(p(&m.accession, &m.name, None)),
            _ => None,
        };
    }
    let value = text.map(PVal::Text).or(n.map(|v| PVal::Text(num(v))))?;
    Some(p(&m.accession, &m.name, Some(value)))
}

/// For each row, the cvParams of the `cols` that have a value there.
pub fn mapped_rows(t: &Table, cols: &[Mapped]) -> Vec<String> {
    let mut rows = vec![String::new(); t.rows];
    for m in cols {
        let (texts, nums, flags) = match t.kind(&m.path) {
            't' => (t.texts(&m.path), Vec::new(), Vec::new()),
            'i' => (
                Vec::new(),
                t.ints(&m.path)
                    .into_iter()
                    .map(|v| v.map(|x| x as f64))
                    .collect(),
                Vec::new(),
            ),
            'f' => (Vec::new(), t.f64s(&m.path), Vec::new()),
            'b' => (Vec::new(), Vec::new(), t.bools(&m.path)),
            _ => continue,
        };
        for (i, row) in rows.iter_mut().enumerate() {
            let x = term_xml(
                m,
                texts.get(i).cloned().flatten(),
                nums.get(i).copied().flatten(),
                flags.get(i).copied().flatten(),
            );
            row.push_str(&x.unwrap_or_default());
        }
    }
    rows
}

/// The rows of a child table by `source_index`.
fn by_source(t: Option<&Table>) -> HashMap<i64, Vec<usize>> {
    let mut m: HashMap<i64, Vec<usize>> = HashMap::new();
    if let Some(t) = t {
        for (i, s) in t.ints("source_index").into_iter().enumerate() {
            if let Some(s) = s {
                m.entry(s).or_default().push(i);
            }
        }
    }
    m
}

pub struct Inputs<'a> {
    pub meta: &'a Table,
    pub scans: Option<&'a Table>,
    pub prec: Option<&'a Table>,
    pub ions: Option<&'a Table>,
    pub meta_cols: Vec<Mapped>,
    pub scan_cols: Vec<Mapped>,
    /// A signal file exists for profile data / for peaks, and how many arrays each gives per spectrum.
    pub data_arrays: Option<usize>,
    pub peak_arrays: Option<usize>,
}

pub struct Spectra {
    pub xml: String,
    /// The spacing model of each spectrum (`polynomial_delta_coordinate_interpolation_parameters`), for null marking.
    pub models: Vec<Vec<f64>>,
}

pub fn build(i: &Inputs) -> Spectra {
    let m = i.meta;
    let (ids, pol, repr) = (
        m.texts("id"),
        m.ints("scan_polarity"),
        m.texts("spectrum_representation"),
    );
    let (n_data, n_peaks, dp) = (
        m.ints("number_of_data_points"),
        m.ints("number_of_peaks"),
        m.texts("data_processing_id"),
    );
    let (own, scan_own) = (
        mapped_rows(m, &i.meta_cols),
        i.scans.map(|s| mapped_rows(s, &i.scan_cols)),
    );
    let extra = m.params("parameters");
    let scan_rows = by_source(i.scans);
    let (prec_rows, ion_rows) = (by_source(i.prec), prec_ions(i.ions));
    let mut xml = format!("<spectrumList count=\"{}\">", m.rows);
    for k in 0..m.rows {
        let (pts, pk) = (
            n_data[k].unwrap_or(0).max(0),
            n_peaks[k].unwrap_or(0).max(0),
        );
        let profile = repr[k].as_deref() == Some("MS:1000128");
        let source = match (profile, pts > 0, pk > 0) {
            (true, true, _) | (false, true, false) => ("data", pts, i.data_arrays),
            (_, _, true) => ("peaks", pk, i.peak_arrays),
            _ => ("", 0, None),
        };
        let id = ids[k].clone().unwrap_or_else(|| format!("index={k}"));
        let _ = write!(
            xml,
            "<spectrum index=\"{k}\" id=\"{}\" defaultArrayLength=\"{}\"",
            esc(&id),
            source.1
        );
        if let Some(d) = &dp[k] {
            let _ = write!(xml, " dataProcessingRef=\"{}\"", esc(d));
        }
        xml.push('>');
        xml.push_str(&own[k]);
        match pol[k] {
            Some(1) => xml.push_str(&param_xml(&Param {
                accession: Some("MS:1000130".into()),
                name: "positive scan".into(),
                value: None,
                unit: None,
            })),
            Some(-1) => xml.push_str(&param_xml(&Param {
                accession: Some("MS:1000129".into()),
                name: "negative scan".into(),
                value: None,
                unit: None,
            })),
            _ => {}
        }
        extra[k].iter().for_each(|p| xml.push_str(&param_xml(p)));
        scans_xml(
            &mut xml,
            i,
            scan_rows.get(&(k as i64)),
            scan_own.as_deref(),
            &id,
        );
        precursors_xml(&mut xml, i, prec_rows.get(&(k as i64)), &ion_rows);
        match source.2 {
            Some(n) if !source.0.is_empty() => {
                let _ = write!(
                    xml,
                    "<binaryDataArrayList count=\"{n}\">{}</binaryDataArrayList>",
                    placeholder(source.0, k)
                );
            }
            _ => xml.push_str("<binaryDataArrayList count=\"0\"/>"),
        }
        xml.push_str("</spectrum>");
    }
    xml.push_str("</spectrumList>");
    let models = if m.has("polynomial_delta_coordinate_interpolation_parameters.list.item") {
        m.list_f64("polynomial_delta_coordinate_interpolation_parameters.list.item")
    } else {
        vec![Vec::new(); m.rows]
    };
    Spectra { xml, models }
}

/// The array placeholder that `fill::Fill` replaces.
pub fn placeholder(kind: &str, k: usize) -> String {
    format!("<binaryDataArray encodedLength=\"0\"><cvParam cvRef=\"MS\" accession=\"MS:1002841\" name=\"external HDF5 dataset\" value=\"{kind}:{k}\"/><binary/></binaryDataArray>")
}

fn prec_ions(t: Option<&Table>) -> HashMap<(i64, i64), Vec<usize>> {
    let mut m: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    if let Some(t) = t {
        let (s, p) = (t.ints("source_index"), t.ints("precursor_index"));
        for i in 0..t.rows {
            if let (Some(s), Some(p)) = (s[i], p[i]) {
                m.entry((s, p)).or_default().push(i);
            }
        }
    }
    m
}

fn scans_xml(
    xml: &mut String,
    i: &Inputs,
    rows: Option<&Vec<usize>>,
    own: Option<&[String]>,
    id: &str,
) {
    let (Some(rows), Some(t)) = (rows, i.scans) else {
        return;
    };
    let (cfg, lo, hi) = (
        t.ints("instrument_configuration_id"),
        t.list_f64("scan_windows.list.item.scan_window_lower_limit"),
        t.list_f64("scan_windows.list.item.scan_window_upper_limit"),
    );
    let params = t.params("parameters");
    let _ = write!(xml, "<scanList count=\"{}\"><cvParam cvRef=\"MS\" accession=\"MS:1000795\" name=\"no combination\" value=\"\"/>", rows.len());
    for &r in rows {
        xml.push_str("<scan");
        if let Some(c) = cfg[r] {
            let _ = write!(xml, " instrumentConfigurationRef=\"{c}\"");
        }
        let _ = write!(xml, " spectrumRef=\"{}\">", esc(id));
        xml.push_str(&own.map(|o| o[r].clone()).unwrap_or_default());
        params[r].iter().for_each(|p| xml.push_str(&param_xml(p)));
        if let Some((l, h)) = lo
            .get(r)
            .zip(hi.get(r))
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

fn precursors_xml(
    xml: &mut String,
    i: &Inputs,
    rows: Option<&Vec<usize>>,
    ions: &HashMap<(i64, i64), Vec<usize>>,
) {
    let (Some(rows), Some(t)) = (rows, i.prec) else {
        return;
    };
    let (src, pidx, pid) = (
        t.ints("source_index"),
        t.ints("precursor_index"),
        t.texts("precursor_id"),
    );
    let iso = [
        t.f64s("isolation_window.isolation_window_target"),
        t.f64s("isolation_window.isolation_window_lower_offset"),
        t.f64s("isolation_window.isolation_window_upper_offset"),
    ];
    let (dm, ce) = (
        t.texts("activation.dissociation_method"),
        t.f64s("activation.collision_energy"),
    );
    let (iso_params, act_params) = (
        t.params("isolation_window.parameters"),
        t.params("activation.parameters"),
    );
    let _ = write!(xml, "<precursorList count=\"{}\">", rows.len());
    for &r in rows {
        xml.push_str("<precursor");
        if let Some(p) = &pid[r] {
            let _ = write!(xml, " spectrumRef=\"{}\"", esc(p));
        }
        xml.push_str("><isolationWindow>");
        let iw = |acc: &str, name: &str, v: Option<f64>| {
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
        xml.push_str(&iw("MS:1000827", "isolation window target m/z", iso[0][r]));
        xml.push_str(&iw(
            "MS:1000828",
            "isolation window lower offset",
            iso[1][r],
        ));
        xml.push_str(&iw(
            "MS:1000829",
            "isolation window upper offset",
            iso[2][r],
        ));
        iso_params[r]
            .iter()
            .for_each(|p| xml.push_str(&param_xml(p)));
        xml.push_str("</isolationWindow>");
        if let (Some(s), Some(p)) = (src[r], pidx[r]) {
            selected_ions(xml, i.ions, ions.get(&(s, p)));
        }
        xml.push_str("<activation>");
        if let Some(d) = &dm[r] {
            xml.push_str(&param_xml(&Param {
                accession: Some(d.clone()),
                name: names::name(d).into(),
                value: None,
                unit: None,
            }));
        }
        if let Some(e) = ce[r] {
            xml.push_str(&param_xml(&Param {
                accession: Some("MS:1000045".into()),
                name: "collision energy".into(),
                value: Some(PVal::Text(num(e))),
                unit: Some("UO:0000266".into()),
            }));
        }
        act_params[r]
            .iter()
            .for_each(|p| xml.push_str(&param_xml(p)));
        xml.push_str("</activation></precursor>");
    }
    xml.push_str("</precursorList>");
}

fn selected_ions(xml: &mut String, t: Option<&Table>, rows: Option<&Vec<usize>>) {
    let (Some(t), Some(rows)) = (t, rows) else {
        return;
    };
    let (mz, z, inten) = (
        t.f64s("selected_ion_mz"),
        t.ints("charge_state"),
        t.f64s("peak_intensity"),
    );
    let params = t.params("parameters");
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
            mz[r],
            Some("MS:1000040"),
        ));
        xml.push_str(&put(
            "MS:1000041",
            "charge state",
            z[r].map(|v| v as f64),
            None,
        ));
        xml.push_str(&put(
            "MS:1000042",
            "peak intensity",
            inten[r],
            Some("MS:1000131"),
        ));
        params[r].iter().for_each(|p| xml.push_str(&param_xml(p)));
        xml.push_str("</selectedIon>");
    }
    xml.push_str("</selectedIonList>");
}
