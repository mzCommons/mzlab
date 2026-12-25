//! The native executor of `export.inclusion`: the expected products (a JSON array of `{formula, rt, priority?}`, or the `.mzfeat` of `tp.link`) become the inclusion list
//! of `mzlab_feat::export_inclusion`, in the columns of the list of mzFinder.

use mzlab_core::error::Result;
use mzlab_core::flow::{Artifact, Job};
use mzlab_core::step::DataType;
use mzlab_feat::export_inclusion_tp::{inclusion_csv_of, BlankArgs};

use crate::flow::{read_one, FileRunner};

/// The CSV of the list from the products (a JSON list or the `.mzfeat` of `tp.link`), the adducts (comma separated names, or a list of the user as CSV;
/// empty = the default of the polarity of the products) and the half window of RT in minutes.
#[cfg(test)]
pub(crate) fn inclusion_text(products: &[u8], adducts: &str, half_window: f64) -> Result<String> {
    inclusion_csv_of(products, Some(adducts), half_window, None)
}

/// The executor: the adducts and the half window come from the parameters, the products from the port `tp`.
pub(crate) fn inclusion_job(r: &FileRunner, job: &Job) -> Result<Artifact> {
    let find = |name: &str| job.param(name).map(|v| v);
    let adducts = find("adducts")
        .and_then(|v| v.str())
        .unwrap_or_default()
        .to_string();
    let half = find("rt_window").and_then(|v| v.f64()).unwrap_or(0.5);
    let products = read_one(r, job, "tp")?;
    let has = |port: &str| job.inputs.iter().any(|(n, v)| n == port && !v.is_empty());
    let num = |name: &str, d: f64| find(name).and_then(|v| v.f64()).unwrap_or(d);
    // The contaminant columns need the table and its samples together: one without the other is a missing port, never a silent plain list.
    let blank = if has("table") || has("samples") {
        Some((read_one(r, job, "table")?, read_one(r, job, "samples")?))
    } else {
        None
    };
    let args = blank.as_ref().map(|(t, s)| BlankArgs {
        table: &t.1,
        samples: &s.1,
        fold: num("blank_fold", mzlab_feat::contaminant::DEFAULT_FOLD),
        tol: num("blank_tol", 0.0),
    });
    let text = inclusion_csv_of(&products.1, Some(&adducts), half, args)?;
    let out = r.work.join(format!("{}.csv", job.instance.id));
    crate::flow_out::lock::put(&out, text)?;
    r.keep(out, DataType::Report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn products_become_the_list() {
        let j = br#"[{"formula":"C13H24N4O3S","rt":6.0,"priority":1}]"#;
        let t = inclusion_text(j, "[M+H]+", 0.5).unwrap();
        assert_eq!(t, "m/z,charge,RT_start_min,RT_end_min,note\n317.1642,1,5.5,6.5,\"C13H24N4O3S priority 1.0\"");
        assert!(inclusion_text(br#"[{"rt":1}]"#, "[M+H]+", 0.5).is_err());
    }

    #[test]
    fn a_list_of_the_user_gives_the_rows_of_the_table_adduct_it_equals() {
        let j = br#"[{"formula":"C13H24N4O3S","rt":6.0,"priority":1}]"#;
        let list = "name;delta;charge;comment\nmine;H1;1;the proton";
        assert_eq!(
            inclusion_text(j, list, 0.5).unwrap(),
            inclusion_text(j, "[M+H]+", 0.5).unwrap()
        );
        let e = inclusion_text(j, "name;delta;charge\nbad;H1;2", 0.5).unwrap_err();
        assert_eq!(e.key, "error.export.adduct");
        assert!(inclusion_text(j, "name;delta\nx;", 0.5).is_err());
    }
}
