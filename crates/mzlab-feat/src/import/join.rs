//! Recognition of the files by their columns and `build`: from the files of one table (the main table + MS2 + annotations + network) to ONE `Table`.

use super::delim::txt;
use super::model::{key_of, Table, V};
use super::{gnps, mgf, msdial, mzmine, mztab, ImportError};

/// A file of the table: its name, its text and the SHA-256 the page computed (kept in the table).
pub struct InFile {
    pub name: String,
    pub text: String,
    pub sha256: String,
}

/// `(^|sep)"?a"?sep"?b"?sep` on a lower-case line: the names in a row, each optionally quoted; `end_ok` lets the last one end the line.
fn fields(l: &str, sep: char, names: &[&str], quoted: bool, end_ok: bool) -> bool {
    let b: Vec<char> = l.chars().collect();
    let name_at = |mut p: usize| -> Option<usize> {
        for (k, n) in names.iter().enumerate() {
            if quoted && b.get(p) == Some(&'"') {
                p += 1;
            }
            let nc: Vec<char> = n.chars().collect();
            if b.get(p..p + nc.len())? != nc.as_slice() {
                return None;
            }
            p += nc.len();
            if quoted && b.get(p) == Some(&'"') {
                p += 1;
            }
            if b.get(p) == Some(&sep) {
                p += 1;
            } else if !(end_ok && k + 1 == names.len() && p == b.len()) {
                return None;
            }
        }
        Some(p)
    };
    (0..=b.len()).any(|p| (p == 0 || b[p - 1] == sep) && name_at(p).is_some())
}

/// `^"?#scan#"?[\t,]` on a lower-case line.
fn scan_header(l: &str) -> bool {
    let r = l.strip_prefix('"').unwrap_or(l);
    r.strip_prefix("#scan#")
        .is_some_and(|r| r.strip_prefix('"').unwrap_or(r).starts_with(['\t', ',']))
}

pub(super) const NO_POLARITY: &str = "Polarity not found in the files: choose it before matching.";

/// The kind of a file from its name and the beginning of its text: «mgf», «msdial», «gnps-library», «gnps-network», «mzmine-edges», «mzmine-quant», «mzmine-annotations»,
/// «mzmine-full», «mztab» or «» (not recognised).
pub fn detect(name: &str, head: &str) -> &'static str {
    let head = head.strip_prefix('\u{feff}').unwrap_or(head);
    let first: Vec<&str> = head
        .split('\n')
        .take(40)
        .map(|l| l.strip_suffix('\r').unwrap_or(l))
        .collect();
    if mztab::is_mztab(head) {
        return "mztab";
    }
    if head.to_lowercase().contains("begin ions") || name.to_lowercase().ends_with(".mgf") {
        return "mgf";
    }
    let line = first
        .iter()
        .find(|l| !txt(l).is_empty())
        .copied()
        .unwrap_or("");
    let l = line.to_lowercase();
    if first
        .iter()
        .any(|x| fields(&x.to_lowercase(), '\t', &["alignment id"], false, true))
    {
        return "msdial";
    }
    if scan_header(&l) && l.contains("mqscore") {
        "gnps-library"
    } else if l.contains("cluster index") && l.contains("component") {
        "gnps-network"
    } else if fields(&l, ',', &["id1", "id2"], true, false) && l.contains("edgetype") {
        "mzmine-edges"
    } else if l.contains("row id") && l.contains("row m/z") {
        "mzmine-quant"
    } else if fields(&l, ',', &["id"], true, false)
        && l.contains("compound_name")
        && fields(&l, ',', &["method"], true, true)
    {
        "mzmine-annotations"
    } else if ["id", "mz", "rt"]
        .iter()
        .all(|n| fields(&l, ',', &[n], true, false))
    {
        "mzmine-full"
    } else {
        ""
    }
}

fn side(t: &mut Table, kind: &str, f: &InFile) -> Result<bool, ImportError> {
    let text = f.text.as_str();
    match kind {
        "mgf" => {
            let m = mgf::read_mgf(text);
            mgf::attach_ms2(t, &m);
            if m.partial > 0 {
                t.warn(format!("{}: {} spectra not read whole", f.name, m.partial));
            }
        }
        "mzmine-annotations" => mzmine::merge_source(t, text, (&f.name, &f.sha256))?,
        "mzmine-edges" => drop(mzmine::read_edges(t, text)?),
        "gnps-library" => gnps::read_gnps_library(t, text)?,
        "gnps-network" => drop(gnps::read_gnps_network(t, text)?),
        _ => return Ok(false),
    }
    Ok(true)
}

/// Puts the name of the file just read on the columns it left out.
fn name_left(t: &mut Table, file: &str) {
    for c in t.left.columns.iter_mut().filter(|c| c.0.is_empty()) {
        c.0 = file.to_string();
    }
}

/// ONE table from a list of files; `pol` is 1, -1 or 0 (not known), `max_features` > 0 limits the main table.
pub fn build(files: &[InFile], pol: i32, max_features: usize) -> Result<Table, ImportError> {
    let kinds: Vec<&'static str> = files
        .iter()
        .map(|f| detect(&f.name, &f.text.chars().take(20000).collect::<String>()))
        .collect();
    let find = |k: &str| kinds.iter().position(|x| *x == k);
    let Some(mi) = find("mzmine-full")
        .or_else(|| find("mzmine-quant"))
        .or_else(|| find("msdial"))
        .or_else(|| find("mztab"))
    else {
        return Err(ImportError::new("noTable", "No feature table found: expected an mzMine table (id, mz, rt), an FBMN quant table, an MS-DIAL alignment or an mzTab-M file"));
    };
    let main = &files[mi];
    let mut t = match kinds[mi] {
        "msdial" => msdial::read_msdial(&main.text, &main.name, pol)?,
        "mztab" => mztab::read_mztab(&main.text, &main.name, pol)?,
        "mzmine-quant" => mzmine::read_quant(&main.text, &main.name, pol)?,
        // A saved sparse table cannot distinguish a discarded detection from absence.
        _ => mzmine::read_rows(&main.text, &main.name, pol, max_features, true)?,
    };
    t.sha256 = main.sha256.clone();
    for r in t.lipid_annotations.iter_mut() {
        r.set("sha256", V::s(&main.sha256));
    }
    name_left(&mut t, &main.name);
    t.used.push(main.name.clone());
    for (i, f) in files.iter().enumerate().filter(|(i, _)| *i != mi) {
        match side(&mut t, kinds[i], f) {
            Ok(true) => t.used.push(f.name.clone()),
            Ok(false) => t.ignored.push(f.name.clone()),
            Err(e) => {
                t.warn(format!("{}: {}", f.name, e.msg));
                t.ignored.push(f.name.clone());
            }
        }
        name_left(&mut t, &f.name);
    }
    if kinds[mi] == "mzmine-full" {
        mzmine::check_structures(&mut t);
    }
    if t.pol == 0 {
        t.warn(NO_POLARITY.into());
    }
    for f in t.features.iter_mut() {
        f.key = key_of(t.pol, &f.id);
    }
    Ok(t)
}
