//! `mzlab-cli quant semi`: a semi-quantitative concentration with an interval for every feature of a table, anchored on the standards the user measured
//! (`mzlab_feat::flow_semi`, the same bytes as the step `quant.semi_estimate` and the site's `.wasm`). The estimate is never a calibrated value.

use mzlab_core::error::Error;
use mzlab_feat::flow_semi;

use crate::Outcome;

pub const HELP: &str = "mzlab-cli quant semi: a semi-quantitative concentration with a 90 % interval for every feature, from the standards you measured.

usage: mzlab-cli quant semi TABLE.mzfeat --standards FILE [--unit TEXT] [--json] [--dry-run] [--out PATH]

  TABLE.mzfeat     the aligned feature table; the area of a row is the mean of its measured files
  --standards FILE CSV with the columns id (the row of the table that is the standard) and conc (its concentration, > 0); 2 or more standards
  --unit TEXT      a label for the concentration, written in every row (default ng/mL); it converts nothing
  --json           semiquant-run/1 on stdout: model, warnings and the CSV text, with the citation
  --dry-run        the model only (semiquant/1: model, standards, intercept, slope per min, sigma, retention range, leave-one-out check); no row is written
  --out PATH       write the output there instead of the standard output

Model: ln(area / conc) of each standard against the retention time: a line from 5 standards on, the median below. A feature gets area / factor and a 90 %
prediction interval (Student t; the factor of the interval is conc_estimate_factor). conc_estimate_domain is outside when the retention time is out of the
range of the standards. Standards rows get no estimate (their model is `standard`). No data of other people is inside: the model learns only from your file.
Output: CSV id,mz,rt_min,area,conc_estimate,conc_estimate_low,conc_estimate_high,conc_estimate_factor,conc_estimate_model,conc_estimate_domain,conc_estimate_unit.
Warnings go to stderr as `warning: KEY`. Exit codes: 0 ok; 2 usage; 3 a table or standards file that cannot be used; 4 a file missing; 6 --out cannot be written.";

fn usage(msg: &str) -> Outcome {
    Outcome::fail_error(&Error::new("err.cli.usage").with("message", msg))
}

fn read(path: &str) -> Result<Vec<u8>, Outcome> {
    std::fs::read(path).map_err(|e| Outcome::fail_error(&crate::error_text::unread(path, &e)))
}

pub(crate) fn run(args: Vec<String>) -> Outcome {
    let json = args.iter().any(|a| a == "--json");
    let p = match crate::extract::parse(args, &["--standards", "--unit", "--out"], &["--dry-run"]) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let (Some(s), [t]) = (p.get("--standards"), p.pos.as_slice()) else {
        return usage("quant semi needs one table and --standards FILE: mzlab-cli quant semi TABLE.mzfeat --standards FILE");
    };
    let (table, stds) = match (read(t), read(s)) {
        (Ok(x), Ok(y)) => (x, y),
        (Err(o), _) | (_, Err(o)) => return o,
    };
    let params = match p.get("--unit") {
        Some(u) => {
            let mut o = mzlab_core::json::Out::default();
            o.raw("{\"unit\":").str(u).raw("}");
            o.0
        }
        None => String::new(),
    };
    let m = match flow_semi::estimate(&table, &stds, &params) {
        Ok(m) => m,
        Err(e) => {
            let mut o = Outcome::fail_error(&e);
            o.code = if e.key == flow_semi::ERR_PARAMS { 2 } else { 3 };
            return o;
        }
    };
    let body = if p.flag("--dry-run") {
        format!("{}\n", m.model)
    } else if json {
        let mut o = mzlab_core::json::Out::default();
        o.raw("{\"schema\":\"semiquant-run/1\",\"model\":")
            .raw(&m.model)
            .raw(",\"warnings\":[");
        for (k, w) in m.warnings.iter().enumerate() {
            o.raw(if k > 0 { "," } else { "" }).str(w);
        }
        o.raw("],\"csv\":").str(&m.csv);
        o.raw(",").raw(&crate::citation::member()).raw("}\n");
        o.0
    } else {
        m.csv.clone()
    };
    let mut done = crate::emit(body, &p.out());
    for w in &m.warnings {
        done.stderr += &format!(
            "warning: {}\n",
            crate::error_text::notice_text(w, Vec::new())
        );
    }
    done
}

#[cfg(test)]
#[path = "quant_semi_cmd_tests.rs"]
mod tests;
