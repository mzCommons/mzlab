//! `mzlab-cli spectrum list`: the scans of a file as `scanlist/1` or CSV, the answer of the page's `api/scanlist` (the number tokens are the route's own).

use mzlab_core::error::{Error, Result};
use mzlab_core::json::Out;

use super::{finish, one_file, query};
use crate::extract::{self, Sample};
use crate::Outcome;

pub const HELP_LIST: &str = "mzlab-cli spectrum list: the scans of a file as JSON (scanlist/1) or CSV, the answer of the page's api/scanlist.

usage: mzlab-cli spectrum list FILE [--ms-level N] [--id CHANNEL] [--node ID] [--precursor-tol T] [--merge-energies] [--sample ID] [--format json|csv] [--out PATH]

  --ms-level N one level; default every level, in time order
  --id CHANNEL only the scans of an ms:<key> or dd:<level> channel
  --node ID   quote the full precursor tree path (including >), incompatible with --id
  --precursor-tol T  node grouping: nom (default), positive Da or a value ending in ppm
  --merge-energies   group node scans across collision energies
  --sample ID the sample of a file with several (.wiff); default the first
  --format F  json (default) or csv: scan_id,scan_no,ms_level,rt_min,tic,precursor_mz,base_peak_mz,base_peak_intensity
  --out PATH  write there instead of the standard output";

const COLS: [(&str, &str); 7] = [
    ("sid", "scan_id"),
    ("no", "scan_no"),
    ("rt", "rt_min"),
    ("tic", "tic"),
    ("prec", "precursor_mz"),
    ("bpmz", "base_peak_mz"),
    ("bpint", "base_peak_intensity"),
];

type Filters = Vec<(&'static str, String)>;

fn filters(p: &extract::Parsed) -> std::result::Result<Filters, String> {
    let merged = p.flag("--merge-energies");
    let Some(node) = p.get("--node") else {
        if merged || p.get("--precursor-tol").is_some() {
            return Err("--precursor-tol and --merge-energies require --node".into());
        }
        return Ok(p
            .get("--id")
            .map(|id| ("channel", id.to_string()))
            .into_iter()
            .collect());
    };
    if node.trim().is_empty() || p.get("--id").is_some() {
        return Err("--node requires a full path and cannot be combined with --id".into());
    }
    let tol = p.get("--precursor-tol").unwrap_or("nom");
    if tol.trim().is_empty()
        || mzlab_core::msngraph::from_request(&|k| (k == "tol").then(|| tol.to_string())).is_err()
    {
        return Err("--precursor-tol needs nom or a positive tolerance in Da or ppm".into());
    }
    Ok(vec![
        ("filt", format!("msn:{node}")),
        ("mtol", tol.to_string()),
        ("mce", if merged { "0" } else { "1" }.into()),
    ])
}

/// The rows of `api/scanlist` for the levels asked, in time order: `(rt, [level, sid, no, rt, tic, prec, bpmz, bpint] tokens)`.
fn list_rows(s: &mut Sample, level: Option<u8>, filters: &Filters) -> Result<Vec<Vec<String>>> {
    let mut levels: Vec<u8> = match level {
        Some(l) => vec![l],
        None => s.routes.idx.sections.iter().map(|x| x.level).collect(),
    };
    levels.sort_unstable();
    levels.dedup();
    // An absent level returns before the route validates the node. Probe one
    // existing level in that case, without adding its rows to the answer.
    if let Some((_, node)) = filters.iter().find(|(name, _)| *name == "filt") {
        let available = |l| s.routes.idx.section_of(l, s.routes.pol).is_some();
        if !levels.iter().copied().any(available) {
            let l = s
                .routes
                .idx
                .sections
                .iter()
                .map(|x| x.level)
                .find(|&l| available(l))
                .ok_or_else(|| {
                    Error::new("err.msn.node").with("id", node.trim_start_matches("msn:"))
                })?;
            let mut q = query(filters);
            q.0.push(("level".into(), l.to_string()));
            s.routes.handle("/api/scanlist", &q)?;
        }
    }
    let mut rows: Vec<Vec<String>> = Vec::new();
    for l in levels {
        let mut q = vec![("level", l.to_string())];
        q.extend_from_slice(filters);
        let text = s
            .routes
            .handle("/api/scanlist", &query(&q))?
            .ok_or_else(|| Error::new("err.scan.none"))?;
        let cols: Vec<Vec<&str>> = COLS
            .iter()
            .map(|(k, _)| extract::tokens(&text, k).unwrap_or_default())
            .collect();
        for i in 0..cols[0].len() {
            let mut r = vec![l.to_string()];
            r.extend(
                cols.iter()
                    .map(|c| c.get(i).copied().unwrap_or("null").to_string()),
            );
            rows.push(r);
        }
    }
    // rt is column 3 (after the level, scan id and scan number)
    rows.sort_by(|a, b| {
        a[3].parse::<f64>()
            .unwrap_or(0.0)
            .total_cmp(&b[3].parse::<f64>().unwrap_or(0.0))
    });
    Ok(rows)
}

fn list_doc(s: &mut Sample, level: Option<u8>, filters: &Filters, csv: bool) -> Result<String> {
    let rows = list_rows(s, level, filters)?;
    let cell = |t: &str| {
        if t == "null" {
            String::new()
        } else {
            t.to_string()
        }
    };
    if csv {
        let mut o =
            "scan_id,scan_no,ms_level,rt_min,tic,precursor_mz,base_peak_mz,base_peak_intensity\n"
                .to_string();
        for r in &rows {
            let v = [&r[1], &r[2], &r[0], &r[3], &r[4], &r[5], &r[6], &r[7]];
            o += &v.iter().map(|t| cell(t)).collect::<Vec<_>>().join(",");
            o += "\n";
        }
        return Ok(o);
    }
    let mut o = Out::default();
    o.raw("{\"schema\":\"scanlist/1\",\"file\":").str(&s.name);
    o.raw(",\"sample\":")
        .raw(&s.sample.map_or("null".to_string(), |i| i.to_string()));
    o.raw(",\"x_unit\":\"min\",\"n_scans\":")
        .int(rows.len() as i64)
        .raw(",\"scans\":[");
    for (i, r) in rows.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" });
        o.raw(&format!(
            "{{\"scan_id\":{},\"scan_no\":{},\"ms_level\":{},\"rt_min\":{},\"tic\":{},\"precursor_mz\":{},\"base_peak_mz\":{},\"base_peak_intensity\":{}}}",
            r[1], r[2], r[0], r[3], r[4], r[5], r[6], r[7]
        ));
    }
    o.raw("],\"evidence\":{\"route\":\"/api/scanlist\",\"levels\":");
    let levels: Vec<String> = {
        let mut l: Vec<String> = rows.iter().map(|r| r[0].clone()).collect();
        l.dedup();
        l
    };
    o.raw(&format!("[{}]", levels.join(",")));
    o.raw("}}");
    Ok(o.0)
}

pub fn list(args: Vec<String>) -> Outcome {
    let go = || -> std::result::Result<_, String> {
        let Some(p) = extract::parse(
            args,
            &[
                "--ms-level",
                "--id",
                "--sample",
                "--format",
                "--out",
                "--node",
                "--precursor-tol",
            ],
            &["--merge-energies"],
        )?
        else {
            return Ok(Err(HELP_LIST));
        };
        let file = one_file(&p, "spectrum list")?;
        let level = p.get("--ms-level").map(|_| p.level()).transpose()?;
        Ok(Ok((
            p.sample(&file)?,
            p.csv()?,
            p.out(),
            file,
            level,
            filters(&p)?,
        )))
    };
    let (sample, csv, out, file, level, filters) = match go() {
        Ok(Ok(a)) => a,
        Ok(Err(h)) => return Outcome::ok(format!("{h}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    finish(
        extract::with_tmp("scanlist", |tmp| {
            let mut s = extract::open_sample(&file, sample, tmp)?;
            Ok((list_doc(&mut s, level, &filters, csv)?, s.note.clone()))
        }),
        &out,
    )
}

#[cfg(test)]
#[path = "spectrum_node_tests.rs"]
mod node_tests;
