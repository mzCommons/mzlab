//! `mzlab-cli mol parent SPEC [--set NAME=VALUE...] [--ms2 FILE --scan N [--sample ID]] [--out PATH] [--json]`: the card of the parent compound (`parent/1`): formula,
//! masses, adducts per polarity, isotope pattern, logP and pKa as predictions, and the link to a reference MS2. The bytes of
//! `mzlab_feat::chem::parent_card::parent_json`, which the parentcard `.wasm` and the Flow input of the site call too. A structure file is read
//! through `open/1`, as the file control of the Flow card reads it.

use mzlab_core::error::Error;
use mzlab_core::json::{self, Out, Value};

use crate::plain::mol_draw_cmd::{parse_common, read_db, resolve, MolArgs, PREFIXES};
use crate::Outcome;

pub const HELP: &str = "mzlab-cli mol parent: the card of the parent compound (parent/1) from a structure.

usage: mzlab-cli mol parent (SPEC | --card FILE) [--set NAME=VALUE...] [--ms2 FILE --scan N [--sample ID]] [--out PATH] [--json]

  SPEC           as in mol draw: smiles:TEXT (or a bare SMILES), a molfile path or - , name:TEXT, inchikey:KEY (a name or key needs --set db)
                 a .mol/.sdf path is read as mol open reads it (charset); an SDF of several records gives the card of the first (warning records)
  --card FILE    a stored card (parent/1) instead of SPEC: its structure (from its SMILES), name and source notes are kept, the settings
                 are the ones given here (a card made from a .mol/.sdf keeps input molfile, molfile_version and the warning records)
  --set db       a molecules/1 CSV for a name or an InChIKey
  --set name     the name written on the card (default: the title of the molfile or the database name)
  --set adduct   the ion the steps use: [M+H]+ (default), [M+NH4]+, [M+Na]+, [M+K]+, [M-H]-, [M+Cl]-, [M+HCOO]-
  --set rt       retention time of the parent, min
  --ms2 FILE     a reference MS2 of the parent: its file name and SHA-256 are kept (of a .D folder: its AcqData/MSScan.bin); --scan N names the scan (both or none)
                 the file is not read otherwise: mol parent-ms2 FILE --card CARD checks that the scan is in it and lists its peaks
  --sample ID    the sample of a vendor file with several samples (sample list FILE), kept as ms2.sample and read by mol parent-ms2 --card
                 (without it the card names no sample: the first is read); not for an mzML
  --out PATH     write there instead of the standard output
  --json         the card as parent/1 (without it: a short text; choices and warnings go to standard error)

The card is also a valid parent file for the steps that take one (formula, smiles, adduct, rt). logP (Wildman-Crippen) and pKa (typical value of
each ionizable group, from a table) are predictions and are marked so; every automatic choice is listed in `choices`.
Exit codes: 1 a formula the adduct table cannot read (isotopes), over 2000 atoms; 2 bad SMILES, option, adduct, ms2 or sample; 4 missing file or db; 5 not in the db; 6 --out.";

/// The options of `mol parent` besides the shared ones.
#[derive(Default)]
struct Extra {
    ms2: Option<String>,
    card: Option<String>,
    scan: Option<u64>,
    sample: Option<u32>,
    db: Option<String>,
    set: Vec<(String, String)>,
}

struct Args {
    base: MolArgs,
    x: Extra,
}

/// The options; `Err` is the outcome to return at once (the help text or a usage error).
fn parse(args: Vec<String>) -> Result<Args, Outcome> {
    let mut r = Extra::default();
    let base = parse_common(args, HELP, |o, it| {
        Some(match o {
            "--card" => it
                .next()
                .map(|p| r.card = Some(p))
                .ok_or_else(|| Outcome::fail("--card needs a file")),
            "--ms2" => it
                .next()
                .map(|p| r.ms2 = Some(p))
                .ok_or_else(|| Outcome::fail("--ms2 needs a file")),
            "--scan" => match it.next().map(|s| s.parse::<u64>()) {
                Some(Ok(n)) => {
                    r.scan = Some(n);
                    Ok(())
                }
                _ => Err(Outcome::fail("--scan needs a whole number, 0 or more")),
            },
            "--sample" => match it.next().map(|s| s.parse::<u32>()) {
                Some(Ok(n)) => {
                    r.sample = Some(n);
                    Ok(())
                }
                _ => Err(Outcome::fail(
                    "--sample needs a sample id (sample list FILE)",
                )),
            },
            "--set" => match it.next().as_deref().and_then(|kv| kv.split_once('=')) {
                Some(("db", v)) => {
                    r.db = Some(v.to_string());
                    Ok(())
                }
                Some((k @ ("name" | "adduct" | "rt"), v)) => {
                    r.set.push((k.to_string(), v.to_string()));
                    Ok(())
                }
                Some((k, _)) => Err(Outcome::fail(&format!(
                    "unknown --set name {k} (db, name, adduct, rt)"
                ))),
                None => Err(Outcome::fail("--set needs NAME=VALUE")),
            },
            _ => return None,
        })
    })?;
    if r.ms2.is_some() != r.scan.is_some() {
        return Err(Outcome::fail("--ms2 and --scan go together"));
    }
    if r.sample.is_some() && r.ms2.is_none() {
        return Err(Outcome::fail("--sample names the sample of --ms2 FILE"));
    }
    if r.sample.is_some()
        && r.ms2
            .as_deref()
            .is_some_and(|f| crate::extract::is_mzml(std::path::Path::new(f)))
    {
        return Err(Outcome::fail(
            "--sample is for a vendor file with several samples, not an mzML",
        ));
    }
    Ok(Args { base, x: r })
}

/// The request of `parent_json`: the spec, the database, the settings and the reference MS2 (file name, SHA-256 of its bytes, scan, sample if given).
fn request(a: &Args, spec: &Source) -> Result<String, Outcome> {
    let mut req = Out::default();
    match spec {
        Source::Spec(s) => req.raw("{\"spec\":").str(s),
        Source::Card(c) => {
            req.raw("{\"card\":");
            json::write_value(&mut req, c);
            &mut req
        }
    };
    if let Some(d) = a.x.db.as_deref().map(read_db).transpose()? {
        req.raw(",\"db\":").str(&d);
    }
    for (k, v) in &a.x.set {
        req.raw(",").str(k).raw(":");
        match (k.as_str(), v.parse::<f64>()) {
            ("rt", Ok(n)) => req.num(n),
            _ => req.str(v),
        };
    }
    if let (Some(file), Some(scan)) = (&a.x.ms2, a.x.scan) {
        let missing =
            || Outcome::fail_error(&Error::new("err.cli.file").with("path", file.as_str()));
        let sha = if std::path::Path::new(file).is_dir() {
            // a folder dataset (.D): the member mol parent-ms2 hashes (`parentms2_set::hashed_member`)
            let mut fs =
                crate::flow_set::file_set(std::path::Path::new(file)).map_err(|_| missing())?;
            let i = mzlab_core::parentms2_set::hashed_member(&fs);
            let m = fs.members.get_mut(i).ok_or_else(missing)?;
            mzlab_core::parentms2_set::hash_member(m)
                .map_err(|_| missing())?
                .0
        } else {
            std::fs::File::open(file)
                .and_then(mzlab_core::budget::sha256_hex_read)
                .map_err(|_| missing())?
        };
        let name = std::path::Path::new(file)
            .file_name()
            .map_or(file.clone(), |n| n.to_string_lossy().into_owned());
        req.raw(",\"ms2\":{\"file\":")
            .str(&name)
            .raw(",\"sha256\":")
            .str(&sha);
        req.raw(",\"scan\":").int(scan as i64);
        if let Some(id) = a.x.sample {
            req.raw(",\"sample\":").int(i64::from(id));
        }
        req.raw("}");
    }
    req.raw("}");
    Ok(req.0)
}

/// What the card is made of: a spec as in `mol draw`, or a stored card.
enum Source {
    Spec(String),
    Card(Value),
}

/// A stored card read from its path (`-`: standard input); a file that is no JSON is a request error of the engine.
fn card_of(path: &str) -> Result<Source, Outcome> {
    let bytes = if path == "-" {
        let mut b = Vec::new();
        std::io::Read::read_to_end(&mut crate::argv::stdin(), &mut b).map(|_| b)
    } else {
        std::fs::read(path)
    }
    .map_err(|_| Outcome::fail_error(&Error::new("err.cli.file").with("path", path)))?;
    json::parse(&bytes).map(Source::Card).map_err(|_| {
        Outcome::fail_error(
            &Error::new("err.parent.request").with("why", "card: the file is not JSON"),
        )
    })
}

pub fn run(args: Vec<String>) -> Outcome {
    let a = match parse(args) {
        Ok(a) => a,
        Err(o) => return o,
    };
    let (spec, opened) = match (a.base.pos.as_slice(), &a.x.card) {
        ([], Some(c)) => (card_of(c), String::new()),
        ([spec], None) => match opened(spec) {
            Some((text, notes)) => (Ok(Source::Spec(text)), notes),
            None => (resolve(spec).map(Source::Spec), String::new()),
        },
        _ => {
            return Outcome::fail(
                "mol parent needs one SPEC (smiles:..., a molfile path, name:..., inchikey:...) or --card FILE",
            )
        }
    };
    let req = match spec.and_then(|s| request(&a, &s)) {
        Ok(r) => r,
        Err(o) => return o,
    };
    match mzlab_feat::chem::parent_card::parent_json(&req) {
        Ok(card) => {
            let mut o = if a.base.json {
                crate::emit(format!("{card}\n"), &a.base.out)
            } else {
                crate::emit(text(&card), &a.base.out)
            };
            if o.code == 0 {
                o.stderr = opened + &o.stderr;
                if !a.base.json {
                    o.stderr += &lines(&card);
                }
            }
            o
        }
        Err(e) => Outcome::fail_error(&e),
    }
}

/// A molfile or SDF path read as the card of the site reads a picked file: through `open/1` (charset by byte-order mark or declaration,
/// UTF-8 unchanged), with one `file:` line per change for standard error. `None` (any other spec, or a file `open/1` does not make a
/// molfile of) leaves the spec to `resolve`, so its errors are the ones of `mol draw`.
fn opened(spec: &str) -> Option<(String, String)> {
    let path = std::path::Path::new(spec);
    if spec == "-" || PREFIXES.iter().any(|p| spec.starts_with(p)) || !path.is_file() {
        return None;
    }
    let size = std::fs::metadata(path).ok()?.len();
    mzlab_feat::chem::structure_file::check_size(size).ok()?;
    let o = mzlab_feat::chem::structure_file::open_bytes(&std::fs::read(path).ok()?).ok()?;
    if !o.text.contains("M  END") {
        return None;
    }
    use mzlab_feat::chem::structure_file::Change;
    let notes = o
        .changes
        .iter()
        .map(|c| match c {
            Change::Charset(c) => format!("file: decoded as {c}\n"),
            Change::Replaced(n) => {
                format!("file: {n} characters not valid in that charset became U+FFFD\n")
            }
            Change::Empty(_) => String::new(),
        })
        .collect();
    Some((format!("molfile:{}", o.text), notes))
}

/// The `key: value` lines of `choices` and `warnings`, for standard error.
fn lines(card: &str) -> String {
    let Ok(v) = json::parse(card.as_bytes()) else {
        return String::new();
    };
    let mut s = String::new();
    for (key, label) in [("choices", "choice"), ("warnings", "warning")] {
        for n in v.get(key).map_or(&[][..], Value::arr) {
            let f = |k: &str| n.get(k).and_then(Value::str).unwrap_or("");
            s += &format!("{label}: {} = {}\n", f("key"), f("value"));
        }
    }
    s
}

/// The card as a few lines of text.
fn text(card: &str) -> String {
    let Ok(v) = json::parse(card.as_bytes()) else {
        return String::new();
    };
    let g = |k: &str| v.get(k);
    let s = |k: &str| g(k).and_then(Value::str).unwrap_or("");
    let n = |k: &str| {
        g(k).and_then(Value::f64)
            .map_or("-".to_string(), |x| format!("{x}"))
    };
    let mut t = format!(
        "{} {}  M = {} Da  charge {}\n",
        s("name"),
        s("formula"),
        n("mass"),
        n("charge")
    );
    for pol in ["positive", "negative"] {
        let list: Vec<String> = g("adducts")
            .and_then(|a| a.get(pol))
            .map_or(&[][..], Value::arr)
            .iter()
            .map(|r| {
                format!(
                    "{} {}",
                    r.get("adduct").and_then(Value::str).unwrap_or(""),
                    r.get("mz").and_then(Value::f64).unwrap_or(0.0)
                )
            })
            .collect();
        if !list.is_empty() {
            t += &format!("{pol}: {}\n", list.join("  "));
        }
    }
    if let Some(p) = g("predicted") {
        let logp = p
            .get("logp")
            .and_then(|l| l.get("value"))
            .and_then(Value::f64)
            .map_or("-".to_string(), |x| format!("{x}"));
        t += &format!("logP {logp} (prediction, Wildman-Crippen)\n");
        for x in p
            .get("pka")
            .and_then(|k| k.get("groups"))
            .map_or(&[][..], Value::arr)
        {
            t += &format!(
                "pKa {} {} (prediction, typical value)\n",
                x.get("pka").and_then(Value::f64).unwrap_or(0.0),
                x.get("group").and_then(Value::str).unwrap_or("")
            );
        }
    }
    if let Some(m) = g("ms2").filter(|m| !m.is_null()) {
        let f = |k: &str| m.get(k).and_then(Value::str).unwrap_or("");
        let sample = m
            .get("sample")
            .and_then(Value::f64)
            .map_or(String::new(), |s| format!(" sample {s}"));
        t += &format!(
            "MS2 {} scan {}{sample} sha256 {}\n",
            f("file"),
            m.get("scan").and_then(Value::f64).unwrap_or(0.0),
            f("sha256")
        );
    }
    t
}

#[cfg(test)]
#[path = "mol_parent_cmd_tests.rs"]
mod tests;
