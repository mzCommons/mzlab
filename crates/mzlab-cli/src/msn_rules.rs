//! `mzlab-cli msn rules RECORD...`: the rules of `fragrules/1` judged on public library spectra (MassBank records, MSP) with a known SMILES. One line of
//! numbers per record (`msn_rules_prova`); `msn rules sum` adds the lines up (`msn_rules_somma`). The protocol is in `docs/agenti/msn-manual.md`.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;

use mzlab_core::json::Out;
use mzlab_lib::parse::{detect, Format, Parser};
use mzlab_lib::spec::Spectrum;

use self::trial::{decoy, groups, measure, registry_expectations, Registry};
use crate::msn_graph::value;
use crate::Outcome;

mod sum;
#[cfg(test)]
mod tests;
mod trial;

pub const HELP: &str = "mzlab-cli msn rules: the fragmentation rules judged on library spectra with a known structure.

usage: mzlab-cli msn rules RECORD... [--list FILE] [--smiles S] [--activation A] [--rules] [--groups] [--decoy SEED] [--out PATH]
       mzlab-cli msn rules sum DOC... [--out PATH]

  RECORD...         MassBank records or MSP files, every spectrum of each judged (`NAME#N` without an accession); --list: one path per line
  --smiles S        the structure of the record, instead of the one it holds; one record only
  --activation A    cid (trap type) or hcd (beam type), for a file that does not say (MSP)
  --rules           also the peaks explained with the rules of the formula and of the structure, and the peaks per rule id
  --groups          per loss of the precursor that a cited rule names: the rules with what the structure of the record says of each, and per group
                    whether the structure has it and how many other ions of the spectrum point to it (the numbers behind `msn graph --loss-groups`)
  --decoy SEED      the same numbers on three decoys: the structure rewired (same formula), the spectrum of another record with the same nominal
                    precursor, the losses shifted by 0.0137 Da; SEED fixes the choice, the same seed gives the same lines
  sum               the msn-rules/1 documents of one or more runs added up per stratum (trap CID, HCD, Q-TOF, other beam) and polarity: coverage of (c) against the decoys,
                    peaks per rule, decoy rate per rule and the thresholds of the protocol (a rule with fewer than 20 applications is not measured)

Peaks above 2 % of the base peak, 10 ppm (20 below m/z 150) for a fragment, 3 mDa for a loss. Output: one JSON document (msn-rules/1) with a record per input, numbers only; `sum` reads such documents and prints msn-rules-sum/1.";

/// Adducts the graph reads for the ion of the precursor.
const ADDOTTI: [&str; 8] = [
    "[M+H]+",
    "[M-H]-",
    "[M+Na]+",
    "[M+NH4]+",
    "[M+K]+",
    "[M+Cl]-",
    "[M+HCOO]-",
    "[M+CH3COO]-",
];

struct Args {
    file: Vec<PathBuf>,
    list: Option<PathBuf>,
    smiles: Option<String>,
    att: Option<String>,
    rules: bool,
    groups: bool,
    decoy: Option<u64>,
    out: Option<PathBuf>,
}

fn parse_args(mut a: impl Iterator<Item = String>) -> Result<Option<Args>, String> {
    let mut r = Args {
        file: vec![],
        list: None,
        smiles: None,
        att: None,
        rules: false,
        groups: false,
        decoy: None,
        out: None,
    };
    while let Some(x) = a.next() {
        match x.as_str() {
            "--help" | "-h" => return Ok(None),
            "--list" => r.list = Some(PathBuf::from(value(a.next(), &x)?)),
            "--smiles" => r.smiles = Some(value(a.next(), &x)?),
            "--activation" => {
                let v = value(a.next(), &x)?;
                if !v.eq_ignore_ascii_case("cid") && !v.eq_ignore_ascii_case("hcd") {
                    return Err(format!("--activation needs cid or hcd, not {v:?}"));
                }
                r.att = Some(v);
            }
            "--rules" => r.rules = true,
            "--groups" => r.groups = true,
            "--decoy" => {
                let s = a.next().and_then(|v| v.parse().ok());
                r.decoy = Some(s.ok_or("--decoy needs a number")?);
            }
            "--out" => r.out = Some(PathBuf::from(value(a.next(), &x)?)),
            f if !f.starts_with("--") => r.file.push(PathBuf::from(f)),
            f => return Err(format!("unknown argument {f}")),
        }
    }
    Ok(Some(r))
}

/// Why a record is left out (written in its line, counted by `somma`).
type Skip = &'static str;

/// The first number of a text («35 (nominal)», «20 eV»); 0 when there is none.
fn first_number(t: &str) -> f64 {
    let s: String = t
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    s.parse().unwrap_or(0.0)
}

/// The value after `KEY` in a line of the text (`AC$MASS_SPECTROMETRY: FRAGMENTATION_MODE HCD` → `HCD`).
fn field(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let (_, v) = l.split_once(key)?;
        Some(v.trim().to_string())
    })
}

/// The stratum and the activation (`CID` trap type, `HCD` beam type) from the instrument and the fragmentation mode.
fn layer(instrument: &str, mode: &str) -> Option<(&'static str, &'static str)> {
    let s = instrument.to_ascii_uppercase();
    let kind = s.rsplit('-').next().unwrap_or("");
    match mode.to_ascii_uppercase().as_str() {
        "HCD" => Some(("hcd", "HCD")),
        "CID" if kind.starts_with("IT") || kind.starts_with("QIT") => Some(("cid_trappola", "CID")),
        "CID" if kind.contains("TOF") => Some(("qtof", "HCD")),
        "CID" => Some(("fascio", "HCD")),
        _ => None,
    }
}

/// The pieces of a library file, one record each: a MassBank record ends with `//`, an MSP one with a blank line or where the next `Name:` starts.
fn pieces(fmt: Format, data: &[u8]) -> Vec<&[u8]> {
    let (mut out, mut start, mut end, mut named) = (vec![], 0, 0, false);
    for line in data.split_inclusive(|&b| b == b'\n') {
        let t = line.trim_ascii();
        let name =
            fmt == Format::Msp && t.get(..5).is_some_and(|k| k.eq_ignore_ascii_case(b"name:"));
        if name && named {
            out.push(data.get(start..end).unwrap_or_default());
            start = end;
        }
        named |= name;
        end += line.len();
        let closes = match fmt {
            Format::Msp => t.is_empty(),
            Format::MassBank => t.starts_with(b"//"),
            _ => false,
        };
        if closes {
            out.push(data.get(start..end).unwrap_or_default());
            (start, named) = (end, false);
        }
    }
    out.push(data.get(start..end).unwrap_or_default());
    out.retain(|p| !p.trim_ascii().is_empty());
    out
}

/// A piece that states a record: one the parser gives no spectrum for is listed as skipped, not dropped.
fn states_a_record(piece: &[u8]) -> bool {
    let t = String::from_utf8_lossy(piece).to_ascii_lowercase();
    t.lines().any(|l| {
        let l = l.trim_start();
        ["name:", "num peaks", "accession:", "pk$"]
            .iter()
            .any(|k| l.starts_with(k))
    })
}

/// Every record of a file with the text it came from (`None`: the text states a record the parser cannot read).
fn records(fmt: Format, data: &[u8]) -> Vec<(Option<Spectrum>, String)> {
    let found = RefCell::new(vec![]);
    let mut parser = Parser::new(fmt, |s| found.borrow_mut().push(s));
    // one comma convention for the whole file, as when it is read in one go
    parser.scan_chunk(data);
    parser.finish_scan();
    let mut out = vec![];
    let all = pieces(fmt, data);
    for (k, piece) in all.iter().enumerate() {
        parser.push(piece);
        // closes the last line and, in MSP, the record
        parser.push(b"\n\n");
        if k + 1 == all.len() {
            parser.end();
        }
        let text = String::from_utf8_lossy(piece).into_owned();
        let spectra: Vec<Spectrum> = found.borrow_mut().drain(..).collect();
        if spectra.is_empty() && states_a_record(piece) {
            out.push((None, text.clone()));
        }
        out.extend(spectra.into_iter().map(|s| (Some(s), text.clone())));
    }
    out
}

/// The records of one file, each judged or left out with its reason; `Err`: the file gives none.
fn read_file(p: &PathBuf, a: &Args) -> Result<Vec<Result<Registry, Skip>>, Skip> {
    let raw = std::fs::read(p).map_err(|_| "file")?;
    let name = p
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into());
    let fmt = detect(&name, &raw).map_err(|_| "schema")?;
    // a UTF-16 file is split into records once it is UTF-8
    let wide = raw.starts_with(&[0xff, 0xfe]) || raw.starts_with(&[0xfe, 0xff]);
    let decoded = wide.then(|| mzlab_core::csv_safe::decoded(&raw));
    let found = records(fmt, decoded.as_deref().map_or(&raw[..], str::as_bytes));
    if found.is_empty() {
        return Err("spectrum");
    }
    let many = found.len() > 1;
    Ok(found
        .into_iter()
        .enumerate()
        .map(|(k, (s, text))| {
            let numbered = if many {
                format!("{name}#{}", k + 1)
            } else {
                name.clone()
            };
            registry(s.ok_or("spectrum")?, &text, numbered, a)
        })
        .collect())
}

/// One spectrum with the fields of its own text; `name` is its id when it has no accession.
fn registry(s: Spectrum, text: &str, name: String, a: &Args) -> Result<Registry, Skip> {
    if field(text, "MS_TYPE").is_some_and(|t| t != "MS2") {
        return Err("ms_type");
    }
    let mode = field(text, "FRAGMENTATION_MODE")
        .or(a.att.clone())
        .ok_or("activation")?;
    let (layer_name, att) = layer(&s.meta.instrument, &mode).ok_or("activation")?;
    let smiles = a.smiles.clone().unwrap_or(s.meta.smiles.clone());
    if smiles.is_empty() || smiles == "N/A" {
        return Err("smiles");
    }
    if s.pol == 0
        || s.prec <= 0.0
        || s.meta.formula.is_empty()
        || !ADDOTTI.contains(&&s.meta.adduct[..])
    {
        return Err("ion");
    }
    Ok(Registry {
        id: if s.meta.accession.is_empty() {
            name
        } else {
            s.meta.accession.clone()
        },
        layer_name,
        pol: s.pol,
        prec: s.prec,
        ce: first_number(&s.meta.ce),
        att,
        ione: format!("{} {}", s.meta.formula, s.meta.adduct),
        smiles,
        peaks: s.mz.iter().copied().zip(s.it.iter().copied()).collect(),
    })
}

/// The neutral formula of a record (the first word of its ion): the same compound at another energy, or an isomer, is not a decoy.
fn neutra(r: &Registry) -> &str {
    r.ione.split(' ').next().unwrap_or("")
}

/// The spectrum of another record of the batch with the same nominal precursor and polarity (the next one, in the order of the ids, with another
/// neutral formula and structure); `None` when there is none.
fn other_spectrum<'a>(r: &Registry, all: &'a [Registry]) -> Option<&'a [(f64, f64)]> {
    let group: Vec<&Registry> = all
        .iter()
        .filter(|x| {
            x.pol == r.pol
                && x.prec.round() == r.prec.round()
                && (x.id == r.id || neutra(x) != neutra(r))
        })
        .collect();
    let i = group.iter().position(|x| x.id == r.id)?;
    (1..group.len())
        .map(|k| group[(i + k) % group.len()])
        .find(|x| x.smiles != r.smiles)
        .map(|x| &x.peaks[..])
}

fn row(r: &Registry, all: &[Registry], a: &Args) -> String {
    let Some(expected) = registry_expectations(r) else {
        return format!("{{\"id\":{:?},\"skipped\":\"smiles\"}}", r.id);
    };
    let mut o = Out::default();
    o.raw("{\"id\":")
        .str(&r.id)
        .raw(",\"layer\":")
        .str(r.layer_name);
    o.raw(",\"pol\":").int(r.pol as i64).raw(",\"v\":");
    measure(r, &r.peaks, &expected, a.rules).json(&mut o, a.rules);
    if a.groups {
        o.raw(",\"groups\":").raw(&groups(r));
    }
    if let Some(seed) = a.decoy {
        let d = decoy(r, seed, other_spectrum(r, all), &expected);
        for (k, m) in [
            ("ds", &d.structure),
            ("dp", &d.spectrum),
            ("dl", &Some(d.losses)),
        ] {
            if let Some(m) = m {
                o.raw(",").str(k).raw(":");
                m.json(&mut o, true);
            }
        }
    }
    o.raw("}");
    o.0
}

/// `NAME#N` sorts by its number, so that `#2` comes before `#10`; any other id sorts as it is written.
fn order(id: &str) -> (&str, usize) {
    id.rsplit_once('#')
        .and_then(|(file, n)| Some((file, n.parse().ok()?)))
        .unwrap_or((id, 0))
}

fn rows(a: &Args) -> Result<String, Outcome> {
    let mut files = a.file.clone();
    if let Some(l) = &a.list {
        let t = std::fs::read_to_string(l)
            .map_err(|e| Outcome::fail_error(&crate::error_text::file_error(l.display(), e)))?;
        files.extend(
            t.lines()
                .filter(|x| !x.trim().is_empty())
                .map(PathBuf::from),
        );
    }
    if files.is_empty() {
        return Err(Outcome::fail("a record is needed"));
    }
    let (mut read_items, mut skipped): (Vec<Registry>, BTreeMap<(String, usize), Skip>) =
        (vec![], BTreeMap::new());
    for f in &files {
        let path = f.display().to_string();
        let found = read_file(f, a).unwrap_or_else(|s| vec![Err(s)]);
        let many = found.len() > 1;
        for (k, r) in found.into_iter().enumerate() {
            match r {
                Ok(r) => read_items.push(r),
                Err(s) => {
                    skipped.insert((path.clone(), if many { k + 1 } else { 0 }), s);
                }
            }
        }
    }
    // a file that cannot be read is an input error (4) like everywhere else; the other skips (format, content) stay in the listing
    if let Some(((f, _), _)) = skipped.iter().find(|(_, s)| **s == "file") {
        return Err(Outcome::fail_error(&crate::error_text::file_error(
            f,
            "cannot be opened",
        )));
    }
    // one structure would be judged against every record of the run, in place of its own
    let total = read_items.len() + skipped.len();
    if a.smiles.is_some() && total > 1 {
        let m = format!("--smiles is for one record, this run has {total}");
        return Err(Outcome::fail(&m));
    }
    read_items.sort_by(|x, y| order(&x.id).cmp(&order(&y.id)));
    let mut out: Vec<String> = read_items.iter().map(|r| row(r, &read_items, a)).collect();
    out.extend(skipped.iter().map(|((f, k), s)| {
        let id = if *k == 0 {
            f.clone()
        } else {
            format!("{f}#{k}")
        };
        format!("{{\"id\":{id:?},\"skipped\":\"{s}\"}}")
    }));
    Ok(format!(
        "{{\"schema\":\"msn-rules/1\",\"records\":[{}]}}\n",
        out.join(",")
    ))
}

pub fn run(args: Vec<String>) -> Outcome {
    let failed = |m: String| Outcome::fail(&m);
    if args.first().map(String::as_str) == Some("sum") {
        return sum::run(args[1..].to_vec());
    }
    let a = match parse_args(args.into_iter()) {
        Ok(Some(a)) => a,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return failed(e),
    };
    match rows(&a) {
        Err(e) => e,
        Ok(t) => sum::emit(t, &a.out),
    }
}
