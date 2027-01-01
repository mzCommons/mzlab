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
use usage::read;
pub(crate) use usage::{tokens, usage_of, Flag, Usage};

use crate::{exit, Outcome};

/// Flags every command accepts, listed once instead of on every command.
const GLOBAL: &[(&str, &str)] = &[
    ("--json", "JSON on stdout"),
    ("--cache", "index cache (MZLAB_CACHE); not db normative"),
    ("--max-runtime", "limit: 90s, 20m"),
    ("--function", "Waters: 2=lock|ms1|ms2"),
    ("--lock-mass", "off: measured m/z"),
    ("--help", "usage"),
];

/// What a flag means, by name; the usage line says only its value.
const FLAG_HELP: &[(&str, &str)] = &[
    ("--out", "output"),
    ("--tp-only", "TPs only"),
    ("--data", "data"),
    ("--pda", "pda"),
    ("--delay", "minutes"),
    ("--figure", "SVG file"),
    ("--width", "px"),
    ("--height", "px"),
    ("--dpi", "dpi"),
    ("--notes", "features-notes/1"),
    ("--report", "features-report/1"),
    ("--centroid", "profile scans"),
    ("--mz-offset", "Da|auto:MZ[@RT]"),
    ("--check", "exit 1 if changed"),
    ("--set", "NAME=VALUE"),
    ("--vary", "values to try"),
    ("--items", "commands JSON"),
    ("--recent", "recent"),
    ("--lib", ".mzlib or folder"),
    ("--sample", "ids: 1,3 or 2-4"),
    ("--peaks", "vendor"),
    ("--no-points", "no-points"),
    ("--samples", "samples/1 file"),
    ("--adjust", "batch,group,subject"),
    ("--alpha", "false discovery rate"),
    ("--min-samples", "shared"),
    ("--permutations", "shuffles"),
    ("--seed", "seed"),
    ("--isomers", "new .mzfeat"),
    ("--standards", "id,conc CSV or names"),
    ("--unit", "conc. label"),
    ("--links", "ms2links/1 file"),
    ("--pillars", "pillars/1 file"),
    ("--estimates", "semi_estimate CSV"),
    ("--ms2", "ms2"),
    ("--pfas", "pfas/1 file"),
    ("--fields", "JSON id -> text"),
    ("--min-fragments", "for PFAS 5b"),
    ("--table", "table"),
    ("--spectrum", "peaks file"),
    ("--request", "request"),
    ("--ms1", "ms1"),
    ("--read", "read"),
    ("--reactivity", "parent reatt/1"),
    ("--from", "start"),
    ("--to", "end"),
    ("--at", "RT"),
    ("--in", "files, folders"),
    ("--job", "{name, args}"),
    ("--id", "step/channel id"),
    ("--node", "full MSn path"),
    ("--budget", "budget"),
    ("--hide-names", "neutral names"),
    ("--estimate", "quote estimate/1"),
    ("--preset", "preset"),
    ("--turn", "turn"),
    ("--tables", "tables"),
    ("--sub", "sub"),
    ("--db", "db"),
    ("--user", "molecules/1 or CSV"),
    ("--dry-run", "check only"),
    ("--default", "chooser ticks"),
    ("--catalog", "file or https"),
    ("--decision", "decision"),
    ("--decisions", "feature-decisions/1"),
    ("--uv", "feature-uv/1"),
    ("--row", "row"),
    ("--file", "file"),
    ("--precursor", "precursor"),
    ("--loss", "Da or formula"),
    ("--unlink", "unlink"),
    ("--precursor-tol", "nom|Da|Nppm"),
    ("--merge-energies", "join energies"),
    ("--summary", "numbers only"),
    ("--strict", "check hashes"),
    ("--rules", "rules"),
    ("--rows", "rows"),
    ("--shortlist", "shortlist"),
    ("--roles", "roles"),
    ("--role", "role"),
    ("--names", "one a line"),
    ("--candidates", "add unvalidated"),
    ("--name", "name or sample"),
    ("--text", "text table"),
    ("--match", "list compatible"),
    ("--full", "parts, SHA-256"),
    ("--probe", "scans read"),
    ("--tic", "tic"),
    ("--fasta", "fasta"),
    ("--label", "tmt6, itraq8, silac:K8+R10, name"),
    ("--design", "channel/sample CSV"),
    ("--impurities", "reagent CSV"),
    ("--glycans", "human|mammal|FILE"),
    ("--library", "transitions"),
    ("--mzid", "mzIdentML"),
    ("--mztab", "mzTab"),
    ("--limit", "rows (50)"),
    ("--by", "search field"),
    ("--exact", "whole name"),
    ("--offset-ion", "ion"),
    ("--rt", "min: A,B or A"),
    ("--ms-level", "MS level (1)"),
    ("--md", "mass defect LO-HI"),
    ("--baseline", "baseline"),
    ("--noise", "noise"),
    ("--split", "split"),
    ("--end", "moving end, min"),
    ("--other", "fixed end, min"),
    ("--step", "points"),
    ("--tr", "tr"),
    ("--a", "start, min"),
    ("--b", "end, min"),
    ("--depth", "depth, fraction"),
    ("--windows", "windows"),
    ("--auto", "engine peaks"),
    ("--with-table", "--auto: add table"),
    ("--traces", "traces"),
    ("--background", "SPEC"),
    ("--columns", "columns"),
    ("--max-shift", "shift"),
    ("--polarity", "polarity"),
    ("--pol", "pos or neg"),
    ("--mz", "m/z"),
    ("--mass", "whole-ion m/z"),
    ("--ions", "also in ions"),
    ("--scan-type", "scan-type"),
    ("--sweep", "--tol is STEP/2"),
    ("--ppm", "ppm"),
    ("--rt-tol", "window, min"),
    ("--inclusion", "MS2 action"),
    ("--sheet", "methods XLSX"),
    ("--inspection", "inspection/1"),
    ("--answers", "answers"),
    ("--da", "Da"),
    ("--side", "side width, min"),
    ("--gap", "side gap, min"),
    ("--bin", "bin"),
    ("--top", "by net, 0 all"),
    ("--mz-range", "mz-range"),
    ("--band", "mobility A,B"),
    ("--channel", "channel"),
    ("--series", "status:|device:|trailer:"),
    ("--tol", "10ppm or 0.2da"),
    ("--smooth", "smooth"),
    ("--n", "points/extreme"),
    ("--points", "all points"),
    ("--whole", "no point cap"),
    ("--with-mz", "bpc: base m/z"),
    ("--scan", "scan"),
    ("--card", "parent/1 card"),
    ("--a-rt", "A: min or A,B"),
    ("--b-rt", "B: min or A,B"),
    ("--a-scan", "a-scan"),
    ("--b-scan", "b-scan"),
    ("--precursor", "precursor m/z"),
    ("--resolutions", "resolutions"),
    ("--product", "m/z list"),
    ("--ce", "CE, eV"),
    ("--a-precursor", "a-precursor"),
    ("--b-precursor", "b-precursor"),
    ("--a-mz-offset", "A: DA|auto:MZ"),
    ("--b-mz-offset", "B: DA|auto:MZ"),
    ("--minus", "blank file"),
    ("--minus-sample", "blank"),
    ("--minus-rt", "blank RT, min"),
    ("--injection", "plug number"),
    ("--fill-ms", "time, ms"),
    ("--bin", "mass bins"),
    ("--sum", "sum"),
    ("--deconvolve", "z to mass"),
    ("--format", "format"),
    ("--formula", "formula"),
    ("--decoy", "decoy"),
    ("--conv", "conv"),
    ("--cache", "sources folder"),
    ("--adduct", "adduct/shift"),
    ("--compact", "compact"),
    ("--list", "list"),
    ("--add", "tag word"),
    ("--remove", "remove"),
    ("--tags", "tags/1 file"),
    ("--actor", "user, auto, agent"),
    ("--undo", "last edit"),
    ("--decide", "row id"),
    ("--reason", "why"),
    ("--date", "date to record"),
    ("--clear", "row id"),
    ("--identities", "JSON"),
    ("--return", "SIRIUS or GNPS2 table"),
    ("--from-sirius", "ask the open SIRIUS"),
    ("--kind", "which file"),
    ("--tsv", "tsv"),
    ("--csv", "CSV, not TSV"),
    ("--annot", "annot.level output"),
    ("--hits", "library hits"),
    ("--template", "one-step plan"),
    ("--replay", "recordings"),
    ("--against", "against"),
    ("--params", "params"),
    ("--ref", "ref columns"),
    ("--blank", "blank"),
    ("--quantity", "quantity"),
    ("--factor", "min ratio"),
    ("--pseudocount", "rule or number"),
    ("--force", "force"),
    ("--parts", "parts"),
    ("--part-size", "25MB"),
    ("--find", "task words"),
    ("--targets", "CSV or JSON"),
    ("--min-sn", "min S/N"),
    ("--min-rel", "lowest %"),
    ("--parent", "parent m/z"),
    ("--reference", "run to subtract"),
    ("--offset", "m/z offset"),
    ("--blank-pattern", "blank globs"),
    ("--rt-ref", "rt-ref"),
    ("--log", "log"),
    ("--index", ".mzidx folder"),
    ("--workers", "files at once"),
    ("--threads", "threads"),
    ("--rt-warp", "RT map"),
    ("--rt-gap", "min"),
    ("--min-series", "in >=N series"),
    ("--pad", "widen, min"),
    ("--axis", "axis"),
    ("--emit-set", "plan instances"),
    ("--level", "level"),
    ("--nm", "wavelength(s), nm"),
    ("--scale", "blank scale"),
    ("--view", "what to show"),
    ("--numpress", "MS-Numpress"),
    ("--zlib", "zlib level, 0-9"),
    ("--dir", "files folder"),
    ("--port", "local port"),
    ("--open", "open"),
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
    ("--note", "note"),
    ("--blank-sample", "blank's sample"),
    ("--first", "first carbon"),
    ("--method", "index formula"),
    ("--t0", "dead time, min"),
    ("--alkanes", "series or run"),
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
    ("--t0", "number", Some("min")),
    ("--first", "int", None),
];

/// Defaults the commands apply when the flag is absent (only those the code states).
const FLAG_DEFAULT: &[(&str, &str, &str)] = &[
    ("features", "--preset", "auto"),
    ("llm context", "--budget", "8000"),
    ("llm inspect", "--budget", "30000"),
    ("llm params", "--budget", "30000"),
];

/// Commands whose stdout is a CSV table.
const CSV: &[&str] = &[
    "features",
    "peak table",
    "quant carryover",
    "quant lipids",
    "quant semi",
    "study sheet",
    "study join",
];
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
