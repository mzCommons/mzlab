//! Infusion and pooled/QC files made with another LC method than the series (issue #10312): they must not stop Start with «No treated file».

use std::collections::BTreeMap;

use super::{in_order, roles, skip, Facts, Skipped};

/// An infusion of the parent or a pooled/QC file made with another LC method (or instrument) than the series has a group of its own, with no treated file: Start stops.
/// With one group of the same polarity that holds the series, the infusion moves into it, only as a source of MSn for the parent (said in the notes of the group), and a
/// pooled or QC file is left out with its reason, so no area of it is compared with the series. None or several such groups: the files stay as they are.
pub(super) fn fold_apart(
    keyed: &mut BTreeMap<String, Vec<&Facts>>,
    skipped: &mut Vec<Skipped>,
    notes: &mut BTreeMap<String, Vec<String>>,
) {
    let kind = |f: &&Facts, of: &[&str]| of.contains(&roles(&[*f]).1[0].role.as_str());
    let apart: Vec<String> = keyed
        .iter()
        .filter(|(_, v)| v.iter().all(|f| kind(f, &["infusion", "qc"])))
        .map(|(k, _)| k.clone())
        .collect();
    for key in apart {
        let sign = key.split('|').nth(1).unwrap_or_default().to_string();
        let hosts: Vec<String> = keyed
            .iter()
            .filter(|(k, v)| {
                **k != key
                    && k.split('|').nth(1) == Some(&sign)
                    && v.iter().any(|f| !kind(f, &["infusion", "qc"]))
            })
            .map(|(k, _)| k.clone())
            .collect();
        let [host] = hosts.as_slice() else { continue };
        let Some(files) = keyed.remove(&key) else {
            continue;
        };
        for f in files {
            let method = if f.lc.is_empty() {
                "another LC method".to_string()
            } else {
                format!("{} (not the one of the series)", f.lc)
            };
            if kind(&f, &["qc"]) {
                skipped.push(skip(&f.name, "other_method", &method));
            } else {
                notes.entry(host.clone()).or_default().push(format!(
                    "{}: acquired with {method}; used only for the MSn spectra of the parent",
                    f.name
                ));
                if let Some(v) = keyed.get_mut(host) {
                    v.push(f);
                }
            }
        }
        if let Some(v) = keyed.get_mut(host) {
            in_order(v);
        }
    }
}
