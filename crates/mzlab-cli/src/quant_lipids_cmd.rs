//! `mzlab-cli quant lipids`: amounts of lipids by class from the internal standards the user added (`mzlab_feat::import::flow::lipids`, the same bytes as the
//! import window of the site and the app). Every line says if it is absolute or relative.

use std::path::Path;

use mzlab_core::json::{parse, Value};
use mzlab_feat::import::flow::lipids;
use mzlab_feat::import::ERR_STANDARDS;

use crate::emit::usage;
use crate::Outcome;

pub const HELP: &str = "mzlab-cli quant lipids: amounts of lipids by class, from the internal standards you added.

usage: mzlab-cli quant lipids FILE... --standards FILE [--polarity P] [--json] [--out PATH]

  FILE...          the feature table of another program with its lipid names, as `flow import` takes them (mzMine, MS-DIAL, GNPS2, mzTab-M)
  --standards FILE CSV with id (the row of the table that is the standard), class (PC, TG...), conc and unit of the sample. Optional: used_for (other classes,
                   with | between), response_factor and dilution (1), sample (empty = all; a line per sample or batch), rsd (percent),
                   composition of the standard (PC 33:1; else the name of its row). id can name several rows with | between (two peaks or
                   transitions of one standard): their areas are summed, and a sample that lacks one of them has no value
  --polarity P     positive or negative, when the files do not say it
  --json           lipid-amounts/1 on stdout: the standards, the classes, their lipids, the rows left out with the reason, the warnings and the citation
  --out PATH       write the output there instead of the standard output

value = area / area of the standard in that sample * conc * dilution / response_factor. result is `absolute` only with a standard of the same class and a
unit of concentration; otherwise it is `relative`: a ratio to the standard of another class, or the area alone. `why` says it. A class is the sum of its
lipids on one adduct, each signal counted once. No value means no standard peak in that sample.
Tried on an invented mixture only. Beside the value, never in place of it: value_isotope_corrected (value * m0_share of the standard / of the lipid, m0_share
= share with no heavy isotope from class and sum composition), overlap of M+2, amounts by acyl chain. repeat_rsd_percent is the spread over the injections
of one sample, only when the table says which they are (mzTab-M, assay[n]-sample_ref); uncertainty_rsd_percent adds it to the rsd of the standard.
DG and TG measured by neutral loss give one row for each chain: all rows are summed, so a molecule can count more than once.
Not checked: evidence for the names; noise of the areas with no repeated injection.
Output: CSV line,class,lipid,sample,result,value,unit,area,standard_id,why,m2_overlap_percent,standard_rsd_percent,value_isotope_corrected,m0_share,
repeat_rsd_percent,uncertainty_rsd_percent,validation. Warnings go to stderr.
Exit codes: 0 ok; 2 usage; 3 a standards file that cannot be used, or two files with one name; 4 a file missing or no table; 6 --out cannot be written.";

fn read(path: &str) -> Result<Vec<u8>, Outcome> {
    std::fs::read(path).map_err(|e| Outcome::fail_error(&crate::error_text::unread(path, &e)))
}

pub(crate) fn run(args: Vec<String>) -> Outcome {
    let json = args.iter().any(|a| a == "--json");
    let p = match crate::extract::parse(args, &["--standards", "--polarity", "--out"], &[]) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let Some(standards) = p.get("--standards").filter(|_| !p.pos.is_empty()) else {
        return usage("quant lipids needs a table and --standards FILE: mzlab-cli quant lipids FILE... --standards FILE");
    };
    let polarity = p.get("--polarity").unwrap_or("");
    if !matches!(polarity, "" | "positive" | "negative") {
        return usage("--polarity is positive or negative");
    }
    let mut files = Vec::with_capacity(p.pos.len());
    for path in &p.pos {
        let name = Path::new(path).file_name().unwrap_or(path.as_ref());
        match read(path) {
            Ok(b) => files.push((name.to_string_lossy().into_owned(), b)),
            Err(o) => return o,
        }
    }
    let standards = match read(standards) {
        Ok(b) => b,
        Err(o) => return o,
    };
    let files: Vec<(&str, &[u8])> = files.iter().map(|f| (&f.0[..], &f.1[..])).collect();
    let (doc, csv) = match lipids(&files, polarity, &standards) {
        Ok(x) => x,
        Err(e) => {
            let mut o = Outcome::fail_error(&e);
            if e.key == ERR_STANDARDS {
                o.code = crate::exit::INTEGRITY;
            }
            return o;
        }
    };
    let body = if json {
        let open = doc.trim_end().strip_suffix('}').unwrap_or(&doc);
        format!("{open},{}}}\n", crate::citation::member())
    } else {
        csv
    };
    let mut done = crate::emit(body, &p.out());
    let doc = parse(doc.as_bytes()).unwrap_or(Value::Null);
    let warnings = doc.get("warnings").map_or(&[][..], Value::arr);
    for w in warnings.iter().filter_map(Value::str) {
        done.stderr += &format!(
            "warning: {}\n",
            crate::error_text::notice_text(w, Vec::new())
        );
    }
    done
}

#[cfg(test)]
#[path = "quant_lipids_cmd_tests.rs"]
mod tests;
