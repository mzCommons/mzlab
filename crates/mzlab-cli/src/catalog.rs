//! `mzlab-cli commands [--json] [PATH...]`: the catalog `commands/2` of every command, built from the rows of the command table. The usage line of
//! `--help` is the one source: arguments and flags are read from it, so the help and the catalog cannot drift (`catalog_tests.rs`).

use crate::cmd::entries;
mod doc;
mod find;
pub(crate) mod full;
#[cfg(test)]
mod help_flags_tests;
pub(crate) mod related;
mod related_rows;
mod usage;
pub(crate) use doc::catalog_json;
#[cfg(test)]
pub(crate) use doc::exits_of;
pub(crate) use doc::help_of;
use doc::under;
use usage::{read, tokens};
pub(crate) use usage::{usage_of, Flag, Usage};

use crate::{exit, Outcome};

/// Flags every command accepts, listed once instead of on every command.
const GLOBAL: &[(&str, &str)] = &[
    ("--json", "JSON on stdout"),
    (
        "--cache",
        "index cache dir or MZLAB_CACHE; not db normative",
    ),
    ("--max-runtime", "time limit: 90s, 20m"),
    ("--function", "Waters: 2=lock|ms1|ms2"),
    ("--help", "usage, exit 0"),
];

/// What a flag means, by name; the usage line says only its value.
const FLAG_HELP: &[(&str, &str)] = &[
    ("--out", "output file"),
    ("--data", "data file"),
    ("--pda", "run with DAD"),
    ("--delay", "minutes"),
    ("--figure", "SVG file"),
    ("--width", "width, px"),
    ("--height", "height, px"),
    ("--dpi", "dpi"),
    ("--notes", "features-notes/1"),
    ("--report", "features-report/1"),
    ("--centroid", "profile scans"),
    ("--mz-offset", "Da, or auto:MZ[@RT]"),
    ("--check", "exit 1 if changed"),
    ("--set", "NAME=VALUE"),
    ("--items", "commands JSON"),
    ("--recent", "ids, newest first"),
    ("--lib", ".mzlib or folder"),
    ("--sample", "ids: 1,3,5 or 2-4"),
    ("--no-points", "omit MS2 points"),
    ("--samples", "samples/1 file"),
    ("--isomers", "new .mzfeat"),
    ("--standards", "CSV id,conc or file names"),
    ("--unit", "conc. label"),
    ("--links", "ms2links/1 file"),
    ("--pillars", "pillars/1 file"),
    ("--estimates", "quant.semi_estimate CSV"),
    ("--ms2", "MS2 mzML"),
    ("--pfas", "pfas/1 file"),
    ("--fields", "JSON field id -> text"),
    ("--min-fragments", "fragments for PFAS 5b"),
    ("--table", "feature table"),
    ("--spectrum", "peaks file"),
    ("--request", "JSON"),
    ("--ms1", "MS1"),
    ("--read", "result file"),
    ("--reactivity", "reatt/1 of the parent"),
    ("--from", "start, min"),
    ("--to", "end, min"),
    ("--at", "RT, min"),
    ("--in", "files, folders"),
    ("--id", "step or channel id"),
    ("--budget", "size budget"),
    ("--hide-names", "neutral names"),
    ("--estimate", "quote estimate/1"),
    ("--demo", "demo subset"),
    ("--preset", "preset"),
    ("--turn", "turn"),
    ("--tables", "JSON tables"),
    ("--sub", "substructure"),
    ("--db", "catalog CSV"),
    ("--user", "molecules/1 or CSV"),
    ("--dry-run", "check only"),
    ("--catalog", "file or https"),
    ("--decision", "JSON"),
    ("--decisions", "feature-decisions/1"),
    ("--uv", "feature-uv/1"),
    ("--row", "row id"),
    ("--file", "file name"),
    ("--precursor", "m/z"),
    ("--loss", "Da or formula"),
    ("--unlink", "remove links"),
    ("--summary", "numbers only"),
    ("--strict", "check hashes"),
    ("--rules", "use the rules"),
    ("--roles", "file roles"),
    ("--role", "role words"),
    ("--names", "one a line"),
    ("--candidates", "add unvalidated"),
    ("--name", "name; convert: file/sample"),
    ("--text", "text table"),
    ("--match", "list compatible"),
    ("--full", "all parts + SHA-256"),
    ("--probe", "scans read"),
    ("--tic", "TIC"),
    ("--limit", "rows (50)"),
    ("--by", "search field"),
    ("--exact", "whole name"),
    ("--offset-ion", "ion"),
    ("--rt", "min: A,B or A"),
    ("--ms-level", "MS level (1)"),
    ("--md", "mass defect LO-HI"),
    ("--baseline", "mode"),
    ("--noise", "method"),
    ("--split", "rule"),
    ("--end", "moving end, min"),
    ("--other", "fixed end, min"),
    ("--step", "points to move"),
    ("--tr", "transition index"),
    ("--a", "start, min"),
    ("--b", "end, min"),
    ("--depth", "valley depth, fraction"),
    ("--windows", "JSON"),
    ("--auto", "engine peaks"),
    ("--with-table", "--auto: add table"),
    ("--traces", "JSON"),
    ("--background", "background SPEC"),
    ("--columns", "columns"),
    ("--max-shift", "shift, min"),
    ("--polarity", "+ or -"),
    ("--pol", "pos or neg"),
    ("--mz", "m/z"),
    ("--mass", "whole-ion m/z"),
    ("--ions", "also in ions"),
    ("--scan-type", "type"),
    ("--sweep", "--tol is STEP/2"),
    ("--ppm", "ppm"),
    ("--rt-tol", "window, min"),
    ("--inclusion", "MS2 action"),
    ("--sheet", "methods workbook"),
    ("--inspection", "inspection/1, or -"),
    ("--answers", "answers"),
    ("--da", "Da"),
    ("--side", "side width, min"),
    ("--gap", "side gap, min"),
    ("--bin", "nominal or 0.1"),
    ("--top", "by net, 0 all"),
    ("--mz-range", "m/z range"),
    ("--band", "mobility A,B"),
    ("--channel", "id"),
    ("--series", "status:, device: or trailer:..."),
    ("--tol", "10ppm or 0.2da"),
    ("--smooth", "points"),
    ("--n", "points per extreme"),
    ("--points", "every trace point"),
    ("--whole", "every point, no cap"),
    ("--with-mz", "bpc: base-peak m/z"),
    ("--scan", "scan number"),
    ("--card", "parent/1 card"),
    ("--a-rt", "A: min or A,B"),
    ("--b-rt", "B: min or A,B"),
    ("--a-scan", "A: scan no"),
    ("--b-scan", "B: scan no"),
    ("--precursor", "precursor m/z"),
    ("--resolutions", "resolution and flags of each centroid"),
    ("--product", "m/z list"),
    ("--ce", "CE, eV"),
    ("--a-precursor", "A: precursor"),
    ("--b-precursor", "B: precursor"),
    ("--a-mz-offset", "A: DA|auto:MZ"),
    ("--b-mz-offset", "B: DA|auto:MZ"),
    ("--minus", "blank file"),
    ("--minus-sample", "blank sample"),
    ("--minus-rt", "blank RT, min"),
    ("--fill-ms", "fill time, ms"),
    ("--bin", "mass bins"),
    ("--sum", "sum scans"),
    ("--deconvolve", "z to mass"),
    ("--format", "format"),
    ("--formula", "ion formula"),
    ("--decoy", "seed"),
    ("--conv", "conversation"),
    ("--cache", "sources folder"),
    ("--adduct", "adduct or shift"),
    ("--compact", "compact form"),
    ("--list", "list names"),
    ("--add", "tag word"),
    ("--remove", "tag word"),
    ("--tags", "tags/1 file"),
    ("--actor", "user, auto, agent"),
    ("--undo", "last edit"),
    ("--decide", "row id"),
    ("--reason", "why"),
    ("--date", "date to record"),
    ("--clear", "row id"),
    ("--identities", "identities JSON"),
    ("--return", "SIRIUS or GNPS2 table"),
    ("--kind", "which file"),
    ("--tsv", "tabs"),
    ("--annot", "annot.level output"),
    ("--hits", "library hits"),
    ("--template", "one-step plan"),
    ("--replay", "recordings"),
    ("--against", "sources"),
    ("--params", "numbers"),
    ("--ref", "ref columns"),
    ("--blank", "blank"),
    ("--quantity", "area or height"),
    ("--factor", "ratio threshold"),
    ("--pseudocount", "rule or number"),
    ("--force", "replace"),
    ("--parts", "folder"),
    ("--part-size", "e.g. 25MB"),
    ("--find", "task words"),
    ("--targets", "CSV or JSON"),
    ("--min-sn", "min S/N"),
    ("--min-rel", "lowest %"),
    ("--offset", "m/z offset"),
    ("--blank-pattern", "blank globs"),
    ("--rt-ref", "RT reference"),
    ("--log", "file"),
    ("--index", ".mzidx folder"),
    ("--workers", "files at once"),
    ("--threads", "threads"),
    ("--rt-warp", "RT map"),
    ("--rt-gap", "min"),
    ("--min-series", "in >=N series"),
    ("--pad", "widen, min"),
    ("--axis", "da|ppm"),
    ("--emit-set", "plan instances"),
    ("--level", "MS level"),
    ("--nm", "wavelength(s), nm"),
    ("--scale", "blank scale"),
    ("--view", "what to show"),
    ("--numpress", "MS-Numpress coding"),
    ("--zlib", "zlib level, 0-9"),
    ("--dir", "files folder"),
    ("--port", "a free one"),
    ("--open", "open browser"),
    ("--all", "every MS level"),
    ("--annotate", "annotate peaks"),
    ("--clean", "explained only"),
    ("--delta", "analogues to N Da"),
    ("--min-evidence", "least evidence"),
    ("--line", "baseline T0,Y0,T1,Y1"),
    ("--min", "left border, min"),
    ("--max", "right border, min"),
    ("--a-sample", "A: sample id"),
    ("--b-sample", "B: sample id"),
    ("--peak", "auto: window apex"),
    ("--win", "half RT window"),
    ("--ratio", "over the blanks"),
    ("--thr", "least ratio"),
    ("--note", "text"),
    ("--blank-sample", "blank's sample"),
];

/// A value placeholder that gives its flag a type the placeholder alone cannot (`N` is a number or a name).
const FLAG_TYPE: &[(&str, &str, Option<&str>)] = &[
    ("--budget", "int", None),
    ("--threads", "int", None),
    ("--turn", "int", None),
    ("--port", "int", None),
    ("--decoy", "int", None),
    ("--from", "number", Some("min")),
    ("--to", "number", Some("min")),
    ("--at", "number", Some("min")),
    ("--max-shift", "number", Some("min")),
];

/// Defaults the commands apply when the flag is absent (only those the code states).
const FLAG_DEFAULT: &[(&str, &str, &str)] = &[
    ("features", "--preset", "auto"),
    ("llm context", "--budget", "8000"),
    ("llm inspect", "--budget", "30000"),
    ("llm params", "--budget", "30000"),
];

/// Commands whose stdout is a CSV table.
const CSV: &[&str] = &["features", "peak table", "quant carryover", "quant semi"];
/// What the exit codes mean (`exit.rs`).
pub(crate) const EXIT_MEANING: &[(u8, &str)] = &[
    (exit::OK, "ok"),
    (exit::DATA, "data error; partial output"),
    (exit::USAGE, "usage"),
    (exit::INTEGRITY, "plan, schema or integrity"),
    (exit::INPUT, "input missing or unreadable"),
    (exit::SELECTOR, "selector not found"),
    (exit::OUTPUT, "output write or external source failure"),
    (exit::INTERNAL, "internal error (a bug)"),
    (exit::GROWING, "input still being written"),
    (exit::TIMEOUT, "time limit"),
];

/// `mzlab-cli commands [--json] [PATH...]`.
pub(crate) fn run(args: Vec<String>) -> Outcome {
    let mut json = false;
    let mut path = Vec::new();
    let mut find: Option<Vec<String>> = None;
    for a in args {
        match a.as_str() {
            "--json" => json = true,
            // a second --find adds its words to the first
            "--find" => {
                find.get_or_insert_with(Vec::new);
            }
            s if s.starts_with('-') => {
                return Outcome::fail(&format!("unknown option {s}"));
            }
            // after --find every word is a task word
            _ => match find.as_mut() {
                Some(q) => q.push(a),
                None => path.push(a),
            },
        }
    }
    if let Some(q) = find {
        if !path.is_empty() {
            return Outcome::fail("commands takes PATH... or --find WORDS..., not both");
        }
        return find::run(&q, json);
    }
    if !entries().any(|e| under(e, &path)) {
        let err = mzlab_core::Error::new("err.cli.command.unknown").with("path", path.join(" "));
        let first: Vec<String> = path.first().map(|w| w.to_string()).into_iter().collect();
        let hint = match crate::renamed::fate(&first) {
            Some((old, crate::renamed::Fate::Now(now))) => {
                format!("{old} is now {now}: mzlab-cli commands --json {now}")
            }
            _ => "mzlab-cli commands lists every command".to_string(),
        };
        return Outcome::fail_error(&err).with_hint(&hint);
    }
    if json {
        return Outcome::ok(catalog_json(&path).into_bytes());
    }
    let lines: String = entries()
        .filter(|e| under(e, &path) && !e.help.is_empty())
        .map(|e| format!("{}  {}\n", e.name, usage_of(e).summary))
        .collect();
    Outcome::ok(lines.into_bytes())
}
