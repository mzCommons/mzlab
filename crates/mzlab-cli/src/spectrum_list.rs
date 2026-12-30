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

struct Row<'a> {
    level: u8,
    rt: f64,
    cols: [&'a str; 7],
}

fn fetch_texts(s: &mut Sample, level: Option<u8>, filters: &Filters) -> Result<Vec<(u8, String)>> {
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
    let mut texts = Vec::with_capacity(levels.len());
    for l in levels {
        let mut q = vec![("level", l.to_string())];
        q.extend_from_slice(filters);
        let text = s
            .routes
            .handle("/api/scanlist", &query(&q))?
            .ok_or_else(|| Error::new("err.scan.none"))?;
        texts.push((l, text));
    }
    Ok(texts)
}

/// Borrowed scan rows from `api/scanlist` answers, sorted by retention time (parsed once per row).
fn borrow_rows<'a>(texts: &'a [(u8, String)]) -> Vec<Row<'a>> {
    let mut rows = Vec::new();
    for (l, text) in texts {
        let cols: Vec<Vec<&'a str>> = COLS
            .iter()
            .map(|(k, _)| extract::tokens(text, k).unwrap_or_default())
            .collect();
        let n = cols[0].len();
        rows.reserve(n);
        for i in 0..n {
            let get = |c: usize| cols[c].get(i).copied().unwrap_or("null");
            let c = [get(0), get(1), get(2), get(3), get(4), get(5), get(6)];
            let rt = c[2].parse::<f64>().unwrap_or(0.0);
            rows.push(Row {
                level: *l,
                rt,
                cols: c,
            });
        }
    }
    rows.sort_by(|a, b| a.rt.total_cmp(&b.rt));
    rows
}

fn push_cell(o: &mut String, t: &str) {
    if t != "null" {
        o.push_str(t);
    }
}

fn write_csv(rows: &[Row<'_>]) -> String {
    let mut o = String::with_capacity(80 + rows.len() * 56);
    o.push_str(
        "scan_id,scan_no,ms_level,rt_min,tic,precursor_mz,base_peak_mz,base_peak_intensity\n",
    );
    let mut lvl_buf = [0u8; 3];
    for r in rows {
        push_cell(&mut o, r.cols[0]);
        o.push(',');
        push_cell(&mut o, r.cols[1]);
        o.push(',');
        o.push_str(fmt_u8(r.level, &mut lvl_buf));
        o.push(',');
        push_cell(&mut o, r.cols[2]);
        o.push(',');
        push_cell(&mut o, r.cols[3]);
        o.push(',');
        push_cell(&mut o, r.cols[4]);
        o.push(',');
        push_cell(&mut o, r.cols[5]);
        o.push(',');
        push_cell(&mut o, r.cols[6]);
        o.push('\n');
    }
    o
}

#[inline]
fn fmt_u8(mut v: u8, buf: &mut [u8; 3]) -> &str {
    let mut i = 3;
    loop {
        i -= 1;
        buf[i] = b'0' + (v % 10);
        v /= 10;
        if v == 0 {
            break;
        }
    }
    std::str::from_utf8(&buf[i..]).unwrap_or("0")
}

fn list_doc(s: &mut Sample, level: Option<u8>, filters: &Filters, csv: bool) -> Result<String> {
    let texts = fetch_texts(s, level, filters)?;
    let rows = borrow_rows(&texts);
    if csv {
        return Ok(write_csv(&rows));
    }
    let mut o = Out(String::with_capacity(rows.len() * 140 + 256));
    o.raw("{\"schema\":\"scanlist/1\",\"file\":").str(&s.name);
    o.raw(",\"sample\":");
    match s.sample {
        Some(i) => {
            o.int(i64::from(i));
        }
        None => {
            o.raw("null");
        }
    };
    o.raw(",\"x_unit\":\"min\",\"n_scans\":")
        .int(rows.len() as i64)
        .raw(",\"scans\":[");
    let mut lvl_buf = [0u8; 3];
    for (i, r) in rows.iter().enumerate() {
        o.raw(if i > 0 {
            ",{\"scan_id\":"
        } else {
            "{\"scan_id\":"
        })
        .raw(r.cols[0])
        .raw(",\"scan_no\":")
        .raw(r.cols[1])
        .raw(",\"ms_level\":")
        .raw(fmt_u8(r.level, &mut lvl_buf))
        .raw(",\"rt_min\":")
        .raw(r.cols[2])
        .raw(",\"tic\":")
        .raw(r.cols[3])
        .raw(",\"precursor_mz\":")
        .raw(r.cols[4])
        .raw(",\"base_peak_mz\":")
        .raw(r.cols[5])
        .raw(",\"base_peak_intensity\":")
        .raw(r.cols[6])
        .raw("}");
    }
    o.raw("],\"evidence\":{\"route\":\"/api/scanlist\",\"levels\":[");
    let mut prev: Option<u8> = None;
    let mut first = true;
    for r in &rows {
        if prev != Some(r.level) {
            if !first {
                o.raw(",");
            }
            o.raw(fmt_u8(r.level, &mut lvl_buf));
            first = false;
            prev = Some(r.level);
        }
    }
    o.raw("]}}");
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
