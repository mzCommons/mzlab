//! `mzlab-cli quant carryover`: the carry-over of each ion in the blanks after a loaded injection, from a `samples/1` and an area table (the CSV of
//! `quant targets` or of `peak manual-table`), by `mzlab_core::samples::carryover`: the same bytes as `api/samples/carryover` of the site and the app.

use mzlab_core::error::Error;
use mzlab_core::json::Out;
use mzlab_core::samples::carryover::{carryover, plan as pairs, Report};

use crate::Outcome;

pub const HELP: &str = "mzlab-cli quant carryover: how much of each ion is left in the blanks injected after a loaded sample (a measure; nothing is removed).

usage: mzlab-cli quant carryover AREAS.csv --samples FILE [--set threshold_pct=N] [--json] [--dry-run] [--out PATH]

  AREAS.csv        the areas per file and ion: the CSV of `quant targets` (file, id, area, state) or of `peak table` (sample or file, channel and
                   label, area); `,`, `;` or tab; the rows of a file the samples do not name are not read (listed in unmatched_files)
  --samples FILE   the samples/1 of the sequence (`mzlab-cli sample table`): role `kind` (blank = a blank, with `blank_kind` solvent, procedure or wash;
                   any other role is a loaded injection) and `injection_order` (the order of the run)
  --set threshold_pct=N  a flag column: true when the carry-over is at or over N % (0 to 1000; default off: no flag column, no flag key)
  --json           carryover/1 on stdout (order_source, params, ids, rows, unmatched_files, duplicates, skipped) with the citation
  --dry-run        what would be paired: carryover-plan/1 (order_source, ids, every blank with its position and the injection before it); no area is read
  --out PATH       write the output there instead of the standard output

Output: CSV id,blank,blank_kind,position,previous,previous_area,previous_state,blank_area,blank_state,carryover_pct,reason,flag; one row per ion and blank in
injection order. carryover_pct = blank area / area of the previous injection x 100 (2 decimals); position 1 is the first blank after it, 2 the next...
A row without a number says why in reason: no_previous (no injection before the blank), not_in_table, previous_absent, previous_zero, blank_absent.
Exit codes: 0 ok; 2 usage or a parameter out of range; 3 a samples file or table that cannot be used; 4 a file missing; 6 --out cannot be written.";

fn usage(msg: &str) -> Outcome {
    Outcome::fail_error(&Error::new("err.cli.usage").with("message", msg))
}

fn read(path: &str) -> Result<String, Outcome> {
    crate::samples_import::table_text::read_text(path)
        .map_err(|e| Outcome::fail_error(&crate::error_text::unread(path, &e)))
}

/// The engine refusals: a samples file or a table that cannot be used is exit 3, a parameter out of range exit 2.
fn refused(e: &Error) -> Outcome {
    let mut o = Outcome::fail_error(e);
    o.code = if e.key == "err.carryover.param" { 2 } else { 3 };
    o
}

fn threshold(sets: Vec<&str>) -> Result<Option<f64>, Outcome> {
    let mut t = None;
    for s in sets {
        match s.split_once('=') {
            Some(("threshold_pct", "off")) => t = None,
            Some(("threshold_pct", v)) => match v.trim().parse::<f64>() {
                Ok(x) if (0.0..=1000.0).contains(&x) => t = Some(x),
                _ => {
                    return Err(refused(
                        &Error::new("err.carryover.param").with("name", "threshold_pct"),
                    ))
                }
            },
            _ => return Err(usage(&format!("--set takes threshold_pct=N, not {s}"))),
        }
    }
    Ok(t)
}

/// `carryover-plan/1`: the pairs of the report without the areas.
fn plan(r: &Report) -> String {
    let mut o = Out::default();
    o.raw("{\"schema\":\"carryover-plan/1\",\"order_source\":")
        .str(r.order_source)
        .raw(",\"ids\":[");
    for (i, id) in r.ids.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" }).str(id);
    }
    o.raw("],\"blanks\":[");
    for (i, (blank, position, previous)) in r.blanks.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" })
            .raw("{\"blank\":")
            .str(blank)
            .raw(",\"position\":")
            .int(i64::from(*position));
        o.raw(",\"previous\":");
        match previous {
            Some(p) => o.str(p),
            None => o.raw("null"),
        };
        o.raw("}");
    }
    o.raw("]}\n");
    o.0
}

pub(crate) fn run(args: Vec<String>) -> Outcome {
    let json = args.iter().any(|a| a == "--json");
    let p = match crate::extract::parse(args, &["--samples", "--set", "--out"], &["--dry-run"]) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let (Some(s), [a]) = (p.get("--samples"), p.pos.as_slice()) else {
        return usage("quant carryover needs one area table and --samples FILE: mzlab-cli quant carryover AREAS.csv --samples FILE");
    };
    let th = match threshold(p.all("--set")) {
        Ok(t) => t,
        Err(o) => return o,
    };
    let (st, at) = match (read(s), read(a)) {
        (Ok(x), Ok(y)) => (x, y),
        (Err(o), _) | (_, Err(o)) => return o,
    };
    let r = match mzlab_core::samples::from_json(st.as_bytes())
        .map_err(|_| Error::new("error.badSamples").with("file", s))
        .and_then(|v| {
            if p.flag("--dry-run") {
                pairs(&v, &at)
            } else {
                carryover(&v, &at, th)
            }
        }) {
        Ok(r) => r,
        Err(e) => return refused(&e),
    };
    let body = if p.flag("--dry-run") {
        plan(&r)
    } else if json {
        let j = r.json();
        format!(
            "{},{}}}\n",
            j.trim_end().strip_suffix('}').unwrap_or(&j),
            crate::citation::member()
        )
    } else {
        r.csv()
    };
    let mut done = crate::emit(body, &p.out());
    if !r.unmatched.is_empty() {
        done.stderr += &format!(
            "unmatched: {} file(s) of the table that no sample names: {}\n",
            r.unmatched.len(),
            r.unmatched.join(", ")
        );
    }
    done
}

#[cfg(test)]
#[path = "quant_carryover_cmd_tests.rs"]
mod tests;
