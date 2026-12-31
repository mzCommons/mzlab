//! `mzlab-cli table parent-msn`: the MSn spectra of the parent from its infusion files (`parentmsn/1`), read from the meta of the `.mzfeat` that `tp.link`
//! wrote. Nothing is computed here: `mzlab_feat::interp::parent_msn::doc_of` gives the list the page of the parent shows, the same bytes on the site and in the app.

use crate::emit::{over_input, usage};
use crate::Outcome;

pub const HELP: &str = "mzlab-cli table parent-msn: the MSn spectra of the parent from its infusion files, as the page of the parent shows them (parentmsn/1).

usage: mzlab-cli table parent-msn TABLE.mzfeat [--level N] [--json] [--out PATH]

  TABLE.mzfeat  the table that `flow run` or `tp.link` wrote with the infusion files of the parent (role `infusion`)
  --level N     only the spectra of this MS level (2, 3, ...)
  --json        accepted: the answer is always JSON
  --out PATH    write there instead of the standard output

stdout is {schema, infusions, spectra}: one spectrum for each path of the filter string and each collision energy, with its id (`306@cid30`), level, activation,
collision_energy, precursor_mz, formula, scans, peaks ([m/z, percent of the base peak]) and the formula of each peak. It is shown, never a score.
A table without an infusion file (or never interpreted) gives infusions 0 and no spectrum. Stderr: the number of spectra.
Exit codes: 0 ok (also with no spectrum); 2 usage (no table, a bad --level); 4 the table is missing or unreadable; 6 --out cannot be written.";

pub(crate) fn run(args: Vec<String>) -> Outcome {
    let p = match crate::extract::parse(args, &["--level", "--out"], &[]) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    if p.pos.len() != 1 {
        return usage("table parent-msn needs one .mzfeat: mzlab-cli table parent-msn --help");
    }
    let level = match p
        .get("--level")
        .map(|v| v.parse::<i64>().ok().filter(|l| *l >= 2))
    {
        Some(None) => return usage("--level needs 2, 3, ..."),
        Some(l) => l,
        None => None,
    };
    let out = p.out();
    if let Some(o) = over_input(&out, [p.pos[0].as_str()]) {
        return o;
    }
    let bytes = match std::fs::read(&p.pos[0]) {
        Ok(b) => b,
        Err(e) => return Outcome::fail_error(&crate::error_text::file_error(&p.pos[0], &e)),
    };
    let meta = match mzlab_feat::store::read_meta_mz_rt(&bytes) {
        Ok((m, _, _)) => m,
        Err(e) => return Outcome::fail_error(&e),
    };
    let doc = mzlab_feat::interp::parent_msn::doc_of(&meta, level);
    let n = doc.matches("\"precursor_mz\"").count();
    let mut done = crate::emit(format!("{doc}\n"), &out);
    done.stderr = format!("{n} spectra\n");
    done
}

#[cfg(test)]
#[path = "table_parent_msn_cmd_tests.rs"]
mod tests;
