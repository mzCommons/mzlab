//! The text files of an archive and its answer: `README.txt` (what each file is, which open standard it follows, how to check the hashes with
//! common tools), `MANIFEST.sha256` (the `sha256sum` format) and the `archive/1` document. Same members, same bytes: nothing here reads a clock.

use mzlab_core::json::Out;

use super::gather::{Left, Member};

/// What a member is, in one line of the README.
fn what(m: &Member) -> String {
    let lower = m.path.to_ascii_lowercase();
    let ext = lower.rsplit('.').next().unwrap_or("");
    let run_json = |n: &str| {
        match n {
        "run/plan.json" => "the plan that was run (mzflow/2, JSON; schemas/mzflow-2.json); run again with mzLab it gives the same files".into(),
        "run/prov.json" => "provenance: program, version, parameters, SHA-256 of every input and output (prov/1, JSON; schemas/prov-1.json)".into(),
        "run/report.json" => "the run's report: steps, warnings, times (run-report/2, JSON; schemas/run-report-2.json)".into(),
        _ if n.ends_with(".mzrun.json") => "the record of the analysis (mzrun/2, JSON; schemas/mzrun-2.json)".into(),
        _ => "a JSON output of the run; its \"schema\" or \"format\" key names its schema in schemas/".to_string(),
    }
    };
    match (m.kind, ext) {
        ("input", "mzml") => format!(
            "input {} as indexed mzML 1.1 (HUPO-PSI, XML): {}",
            m.from.as_deref().unwrap_or(""),
            m.note.unwrap_or("")
        ),
        ("vendor", _) => format!(
            "original file of input {}, the bytes the instrument software wrote: {}",
            m.from.as_deref().unwrap_or(""),
            m.note.unwrap_or("")
        ),
        ("input", _) => format!("input {} as the run read it", m.from.as_deref().unwrap_or("")),
        ("table", "csv") => format!("feature table of {} as CSV (RFC 4180, comma, UTF-8)", m.from.as_deref().unwrap_or("")),
        ("table", _) => format!("feature table of {} as mzTab-M 2.0 (HUPO-PSI, tab-separated text)", m.from.as_deref().unwrap_or("")),
        ("schema", _) => "JSON Schema 2020-12 of one mzLab format".into(),
        ("run", "json") => run_json(&m.path),
        ("run", "csv") => "a table written by the run (CSV text)".into(),
        ("run", "mztab") => "a table written by the run (mzTab-M 2.0)".into(),
        ("run", "svg") => "a figure written by the run (SVG 1.1)".into(),
        ("run", "mzml") => "an mzML written by the run (mzML 1.1)".into(),
        ("run", "txt" | "tsv") => "a text file written by the run".into(),
        ("run", "mzfeat") if m.note.is_some() => format!("{} (binary; needs mzLab to read)", m.note.unwrap_or("")),
        ("run", _) => "a working file of mzLab (binary; needs mzLab to read; what it holds is also in tables/ and the JSON files)".into(),
        _ => String::new(),
    }
}

/// The README: plain English text, the same for the same members.
pub(crate) fn readme(members: &[Member], left: &[Left], citation: &str) -> Vec<u8> {
    let mut s = [
        "This archive holds one analysis made with mzLab: its inputs, its results and the record of how they were made.",
        "It is meant to be read without mzLab: every file is either an open standard or plain text, listed below.",
        "",
        "FOLDERS",
        "  inputs/   every input of the run; mass spectra as indexed mzML 1.1 (HUPO-PSI), https://www.psidev.info/mzML",
        "  tables/   every feature table as CSV (RFC 4180) and as mzTab-M 2.0 (HUPO-PSI), https://github.com/HUPO-PSI/mzTab",
        "  run/      the run folder as mzLab wrote it: plan.json (the plan), prov.json (provenance), report.json and the outputs",
        "  schemas/  JSON Schema (2020-12, https://json-schema.org) of every JSON format of mzLab; JSON is RFC 8259",
        "",
        "CHECKING THE FILES",
        "MANIFEST.sha256 lists the SHA-256 (FIPS 180-4) of every other file, one line each: 64 hex digits, two spaces, the path.",
        "  Linux:    sha256sum -c MANIFEST.sha256",
        "  macOS:    shasum -a 256 -c MANIFEST.sha256",
        "  Windows:  Get-FileHash -Algorithm SHA256 PATH   (PowerShell; compare with the line of PATH)",
        "run/prov.json gives the SHA-256 of every input the run read: an mzML here that was converted or given an index differs from it,",
        "and the line of that file below says so. The archive is a ZIP (PKWARE APPNOTE) with stored entries, opened by any unzip tool.",
        "",
        "FILES",
        "",
    ]
    .join("\n");
    if members.iter().any(|m| m.kind == "vendor") {
        // only with `--vendor`: an archive without originals keeps the bytes it had
        let at = s.find("  tables/").unwrap_or(s.len());
        s.insert_str(at, "  inputs/vendor/  the original files of the converted inputs, as the instrument software wrote them\n");
    }
    for m in members {
        s += &format!("{}\n    {}\n", m.path, what(m));
    }
    if !left.is_empty() {
        s += "\nLEFT OUT\n";
        for l in left {
            s += &format!("{}: {} ({})\n", l.path, l.reason, l.detail);
        }
    }
    s += &format!("\nIf you use these results, please cite mzLab: {citation}\n");
    s.into_bytes()
}

/// `MANIFEST.sha256`: `HASH  PATH` per member, in archive order.
pub(crate) fn manifest(rows: &[(String, String)]) -> Vec<u8> {
    rows.iter()
        .map(|(p, h)| format!("{h}  {p}\n"))
        .collect::<String>()
        .into_bytes()
}

fn opt_str(o: &mut Out, v: Option<&str>) {
    match v {
        Some(t) => o.str(t),
        None => o.raw("null"),
    };
}

/// The `archive/1` document: the archive (file name, size, SHA-256), every member in archive order and every thing left out.
pub(crate) fn doc(
    dry: bool,
    name: &str,
    whole: Option<(u64, &str)>,
    members: &[Member],
    hashes: &[Option<String>],
    left: &[Left],
) -> String {
    let mut o = Out::default();
    o.raw("{\"schema\":\"archive/1\",\"dry_run\":")
        .raw(if dry { "true" } else { "false" });
    o.raw(",\"archive\":").str(name).raw(",\"bytes\":");
    match whole {
        Some((n, _)) => o.int(n as i64),
        None => o.raw("null"),
    };
    o.raw(",\"sha256\":");
    opt_str(&mut o, whole.map(|w| w.1));
    o.raw(",\"files\":[");
    for (k, (m, h)) in members.iter().zip(hashes).enumerate() {
        o.raw(if k > 0 { ",{\"path\":" } else { "{\"path\":" })
            .str(&m.path);
        o.raw(",\"kind\":").str(m.kind).raw(",\"bytes\":");
        match m.size {
            Some(n) => o.int(n as i64),
            None => o.raw("null"),
        };
        o.raw(",\"sha256\":");
        opt_str(&mut o, h.as_deref());
        o.raw(",\"from\":");
        opt_str(&mut o, m.from.as_deref());
        o.raw(",\"note\":");
        opt_str(&mut o, m.note);
        o.raw("}");
    }
    o.raw("],\"left_out\":[");
    for (k, l) in left.iter().enumerate() {
        o.raw(if k > 0 { ",{\"path\":" } else { "{\"path\":" })
            .str(&l.path);
        o.raw(",\"reason\":")
            .str(l.reason)
            .raw(",\"detail\":")
            .str(&l.detail)
            .raw("}");
    }
    o.raw("]}\n");
    o.0
}
