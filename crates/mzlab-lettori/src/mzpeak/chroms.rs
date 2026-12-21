//! The chromatograms of the run as mzML (`chromatograms_metadata` and its precursor table); their arrays are placeholders like those of the spectra.
use std::fmt::Write;

use super::head::{esc, param_xml};
use super::names;
use super::spectra::placeholder;
use super::table::{PVal, Param, Table};

/// `<chromatogramList>`: `arrays` is the number of arrays per chromatogram of `chromatograms_data` (`None`: no data file).
pub fn build(meta: &Table, prec: Option<&Table>, arrays: Option<usize>) -> String {
    let (ids, pol, kind) = (
        meta.texts("id"),
        meta.ints("scan_polarity"),
        meta.texts("chromatogram_type"),
    );
    let (n, dp, params) = (
        meta.ints("number_of_data_points"),
        meta.texts("data_processing_id"),
        meta.params("parameters"),
    );
    let (src, target) = prec.map_or((Vec::new(), Vec::new()), |p| {
        (
            p.ints("source_index"),
            p.f64s("isolation_window.isolation_window_target"),
        )
    });
    let mut xml = format!("<chromatogramList count=\"{}\">", meta.rows);
    for k in 0..meta.rows {
        let id = ids[k]
            .clone()
            .unwrap_or_else(|| format!("chromatogram={k}"));
        let _ = write!(
            xml,
            "<chromatogram index=\"{k}\" id=\"{}\" defaultArrayLength=\"{}\"",
            esc(&id),
            n[k].unwrap_or(0).max(0)
        );
        if let Some(d) = &dp[k] {
            let _ = write!(xml, " dataProcessingRef=\"{}\"", esc(d));
        }
        xml.push('>');
        if let Some(c) = &kind[k] {
            xml.push_str(&param_xml(&Param {
                accession: Some(c.clone()),
                name: names::name(c).into(),
                value: None,
                unit: None,
            }));
        }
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
        params[k].iter().for_each(|p| xml.push_str(&param_xml(p)));
        if let Some(q1) = src
            .iter()
            .position(|s| *s == Some(k as i64))
            .and_then(|r| target[r])
        {
            let p = Param {
                accession: Some("MS:1000827".into()),
                name: "isolation window target m/z".into(),
                value: Some(PVal::Text(q1.to_string())),
                unit: Some("MS:1000040".into()),
            };
            let _ = write!(
                xml,
                "<precursor><isolationWindow>{}</isolationWindow></precursor>",
                param_xml(&p)
            );
        }
        match arrays {
            Some(a) => {
                let _ = write!(
                    xml,
                    "<binaryDataArrayList count=\"{a}\">{}</binaryDataArrayList>",
                    placeholder("chrom", k)
                );
            }
            None => xml.push_str("<binaryDataArrayList count=\"0\"/>"),
        }
        xml.push_str("</chromatogram>");
    }
    xml.push_str("</chromatogramList>");
    xml
}
