//! The table of commands: each family file lists its commands as `Entry` values; `find` looks a command up and `help` prints `--help` from the same rows.
//! A command with an empty `help` is listed on the line of another one.

mod campaign;
mod completions;
mod db;
mod docs;
pub(crate) mod features;
pub(crate) use features::card_docs_of;
mod figure;
mod file;
mod file_zip;
pub(crate) mod flow;
mod ion;
mod layout;
mod licenses;
mod mapview;
pub(crate) mod mcp;
mod method;
mod msn;
mod peak;
mod quant;
mod report;
pub(crate) mod serve;
#[cfg(test)]
mod serve_tests;
pub(crate) mod verb_help;

use crate::Outcome;

/// Commands that read `--json` themselves (a JSON form beside their text or CSV).
const JSON_FLAG: &[&str] = &[
    "mcp",
    "mol sites",
    "serve",
    "licenses",
    "report",
    "spectrum export",
    "flow run",
    "flow auto",
    "flow batch",
    "flow check",
    "flow verify",
    "flow bp4nta",
    "flow archive",
    "flow save",
    "flow open",
    "flow import",
    "flow command",
    "flow recipe",
    "flow steps",
    "flow defaults",
    "flow tables",
    "flow missing",
    "flow signals",
    "table card",
    "table compare",
    "table pfas",
    "table spectra",
    "table pair",
    "table diff",
    "quant targets",
    "quant union",
    "quant carryover",
    "quant semi",
    "quant ion-ratio",
    "estimate",
    "commands",
    "file validate",
    "file convert",
    "file figure",
    "file pair",
    "file pack",
    "file unzip",
    "file unpack",
    "file check-pack",
    "file list",
    "ion elements",
    "mol draw",
    "mol parent",
    "mol parent-ms2",
    "mol biot",
    "peak table",
    "msn lib export",
    "db normative build",
    "db insilico pack",
];

/// Commands whose stdout is JSON anyway: `--json` changes nothing, except that a failure is an `error/1` as well.
const JSON_DEFAULT: &[&str] = &[
    "mcp",
    "ion formula",
    "ms2 annotate",
    "ms2 checks",
    "file method",
    "file sequence",
    "file functions",
    "method check",
    "layout check",
    "table polpair",
    "table diff",
    "campaign decide",
    "table row",
    "table slots",
    "table tag",
    "table mobility",
    "table attrib",
    "table kinetics",
    "table products",
    "table uv",
    "flow report",
    "flow record",
    "flow signals",
    "lib default",
    "lib find",
    "lib manifest",
    "msn lib add",
    "msn lib build",
    "msn lib search",
    "msn rules",
    "msn rules sum",
    "msn graph",
    "msn complete",
    "msn compare",
    "msn figure",
    "mol label",
    "mol anal",
    "mol check",
    "mol cip",
    "mol fukui",
    "mol measure",
    "mol open",
    "mol hilite",
    "mol frag-atoms",
    "mol sel",
    "mol link",
    "mol cut",
    "mol mech",
    "mol find",
    "search",
    "search commands",
    "mol search",
    "file channels",
    "file items",
    "file info",
    "file index",
    "raw info",
    "raw cache",
    "raw masscal",
    "raw log",
    "raw events",
    "raw xic",
    "raw scan",
    "raw ms2",
    "raw isotopes",
    "raw companions",
    "raw profile",
    "file inventory",
    "trace chrom",
    "trace xic",
    "trace mobility",
    "spectrum get",
    "spectrum list",
    "spectrum header",
    "spectrum ions",
    "spectrum compare",
    "spectrum residual",
    "spectrum match",
    "file verify",
    "spectrum dda-window",
    "spectrum link",
    "ion pattern",
    "ion fit",
    "ion mz",
    "ion match",
    "ion read",
    "trace background",
    "trace cascade",
    "db ref-list",
    "peak edges",
    "peak auto",
    "peak auto-lr",
    "peak noise",
    "peak qc",
    "peak candidates",
    "peak area",
    "peak window",
    "schema",
    "llm tools",
    "llm inspect",
    "llm params",
    "llm context",
    "llm replay",
    "llm eval",
];

pub(crate) struct Entry {
    /// The path of command words (`flow run`, `msn lib add`): one to three words.
    pub name: &'static str,
    /// The usage line after `mzlab-cli `, as printed by `--help`; empty for a hidden command.
    pub help: &'static str,
    pub run: fn(Vec<String>) -> Outcome,
    /// The `schema` of the JSON document the command prints, `""` when it has none or several (`mzlab-cli schema NAME` prints it).
    pub schema: &'static str,
    /// The exit codes the command can give (`exit.rs`); empty: the catalog reads them from the usage line (`catalog::exits_of`).
    pub exits: &'static [u8],
    /// Command lines for the catalog (`commands --json`).
    pub examples: &'static [&'static str],
}

impl Entry {
    pub(crate) const fn new(
        name: &'static str,
        help: &'static str,
        run: fn(Vec<String>) -> Outcome,
    ) -> Self {
        Entry {
            name,
            help,
            run,
            schema: "",
            exits: &[],
            examples: &[],
        }
    }

    pub(crate) const fn exits(mut self, exits: &'static [u8]) -> Self {
        self.exits = exits;
        self
    }

    pub(crate) const fn examples(mut self, examples: &'static [&'static str]) -> Self {
        self.examples = examples;
        self
    }

    pub(crate) const fn schema(mut self, schema: &'static str) -> Self {
        self.schema = schema;
        self
    }
}

/// `word` first among `rest`: the arguments of a subcommand whose entry sits in the table and whose code still reads its own word.
pub(crate) fn pre(word: &str, mut rest: Vec<String>) -> Vec<String> {
    rest.insert(0, word.to_string());
    rest
}

/// The families in the order of the help text.
static FAMILIES: &[&[Entry]] = &[
    features::TABLE,
    quant::TABLE,
    campaign::TABLE,
    flow::TABLE,
    file::TABLE,
    figure::TABLE,
    mapview::TABLE,
    layout::TABLE,
    method::TABLE,
    file_zip::TABLE,
    peak::TABLE,
    msn::TABLE,
    ion::TABLE,
    db::TABLE,
    completions::TABLE,
    docs::TABLE,
];

pub(crate) fn entries() -> impl Iterator<Item = &'static Entry> {
    FAMILIES.iter().flat_map(|f| f.iter())
}

/// Whether the stdout of `name` is JSON without a flag (`dad` and `sample` commands too: they take `--json` as a no-op).
pub(crate) fn json_by_default(name: &str) -> bool {
    JSON_DEFAULT.contains(&name) || name.starts_with("dad ") || name.starts_with("sample ")
}

/// Whether `name` reads `--json` itself.
pub(crate) fn reads_json(name: &str) -> bool {
    JSON_FLAG.contains(&name) || name.starts_with("dad ") || name.starts_with("sample ")
}

/// The entry of `args` and how many words of `args` its name takes: the longest name that `args` start with.
pub(crate) fn find(args: &[String]) -> Option<(&'static Entry, usize)> {
    entries()
        .filter_map(|e| {
            let words: Vec<&str> = e.name.split(' ').collect();
            (args.len() >= words.len() && words.iter().zip(args).all(|(w, a)| w == a))
                .then_some((e, words.len()))
        })
        .max_by_key(|(_, n)| *n)
}

/// The group (`flow`, `msn lib`) that `args` start with and that has subcommands: its path and the entries under it.
pub(crate) fn group_of(args: &[String]) -> Option<(String, Vec<&'static Entry>)> {
    let first = args.first()?;
    let mut path = first.clone();
    let mut inside: Vec<&Entry> = Vec::new();
    for k in 1..=2 {
        let p = format!("{path} ");
        let now: Vec<&Entry> = entries().filter(|e| e.name.starts_with(&p)).collect();
        if now.is_empty() {
            break;
        }
        inside = now;
        match args.get(k).filter(|w| !w.starts_with('-')) {
            Some(w) if entries().any(|e| e.name.starts_with(&format!("{path} {w} "))) => {
                path = format!("{path} {w}")
            }
            _ => break,
        }
    }
    (!inside.is_empty()).then_some((path, inside))
}

/// `names` as items, one per group with its subcommands (`flow run|check|...`), wrapped under 480 characters.
fn grouped<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let mut items: Vec<(&str, Vec<&str>)> = Vec::new();
    for name in names {
        let (key, last) = name.rsplit_once(' ').unwrap_or(("", name));
        match items.last_mut() {
            Some((k, v)) if *k == key && !key.is_empty() => v.push(last),
            _ => items.push((key, vec![last])),
        }
    }
    let mut out = String::new();
    let mut line = String::new();
    for (key, subs) in items {
        let item = if key.is_empty() {
            format!("`{}`", subs[0])
        } else {
            format!("`{key} {}`", subs.join("|"))
        };
        if !line.is_empty() && line.len() + item.len() + 2 > 480 {
            out += &format!("{line}\n");
            line.clear();
        }
        line += &(if line.is_empty() {
            item
        } else {
            format!(", {item}")
        });
    }
    out + &line + "\n"
}

/// The command list of `docs/agenti/cli.md` (between its marker lines), written by `mzlab-cli help-md` and `tools/cli_doc.py`.
pub(crate) fn list_md() -> String {
    grouped(entries().filter(|e| e.name != "help-md").map(|e| e.name))
}

/// The `--json` list of `docs/agenti/cli-agenti.md` (`help-md json`): what each command does with `--json`, from the same tables the contract reads.
pub(crate) fn json_md() -> String {
    let names = || entries().filter(|e| e.name != "help-md").map(|e| e.name);
    let section = |title: &str, keep: &dyn Fn(&str) -> bool| {
        format!("- {title}:\n{}", grouped(names().filter(|n| keep(n))))
    };
    [
        section(
            "JSON already (`--json` only makes a failure an `error/1`)",
            &json_by_default,
        ),
        section("text or CSV, `--json` gives the document", &|n| {
            reads_json(n) && !json_by_default(n)
        }),
        section(
            "no JSON form (`--json` is exit 2, `err.cli.json.unsupported`)",
            &|n| !reads_json(n) && !json_by_default(n),
        ),
    ]
    .join("")
}

/// The exit-code table of `docs/agenti/cli-agenti.md` (`help-md exits`), from the table the catalog prints.
pub(crate) fn exits_md() -> String {
    let mut out = String::from("| code | meaning |\n|---|---|\n");
    for (code, meaning) in crate::catalog::EXIT_MEANING {
        out += &format!("| {code} | {meaning} |\n");
    }
    out
}

const TOP: &str = "mzlab-cli: LC-MS analysis from the command line, the engine of the mzLab app; the files never leave this computer.

Start here:
  mzlab-cli flow steps --json                  the catalog of the Flow steps: ids, parameters, ports (what an analysis can be made of)
  mzlab-cli flow check PLAN.json --json   is a plan valid, with every problem named
  mzlab-cli flow run PLAN.json --in FILE... --out FOLDER   run a whole plan
  mzlab-cli COMMAND --help                the help of one command: on stdout, exit 0

For scripts and agents: --json is accepted by every command (the data as JSON on stdout; a failure is one error/1 document on stdout, the
text on stderr); progress goes to stderr. Exit codes: 0 ok; 1 data or domain error (partial outputs written); 2 usage; 3 plan, schema or
integrity; 4 input missing or unreadable; 5 selector not found (sample, channel, node, step instance); 6 output write or external source failure; 7 internal error (a bug); 8 input still being written (retry when it ends).";

const HEAD: &str = "mzlab-cli features: the feature table of one or more LC-MS files as CSV, from the engine of the mzLab app.";
const TAIL: &str = "  FILE...            mzML, or any single file the app reads (.raw, mzXML, .cdf, ...); several files form one series, in the order given
  --sample LIST      of a file with several samples (.wiff) only these, by id: 1,3,5 or 2-4, each one a member of the series (the others are
                     not read; an id the file does not have: exit 5); without it the first sample of such a file. A column is the sample name plus
                     the file's extension (NAME.wiff); two equal names become NAME (FILESTEM #ID).wiff; stderr logs every column.
                     A file whose name an earlier FILE has takes its folder: NAME (FOLDER).mzML
  --centroid MODE    auto (default) centroids a file that is mostly profile scans before detecting, at unit and at high resolution; on does it
                     for every file with profile scans, off detects the profile points as they are (and warns)
  --mz-offset SPEC   the instrument's m/z offset (observed - true, |DA| <= 0.6) or auto:MZ[@RT], measured per file on that known ion: m/z is corrected before the
                     grouping (the report names each file's offset); default 0, nothing changes. +:SPEC,-:SPEC: one per polarity, the side
                     of --preset pos|neg or of each file's own scans (both polarities and no preset: exit 2)
  --rt-ref MZ@RT[:S] an internal reference ion: the apex of its tallest peak within S min (default 0.6) of RT gives each file's RT shift, taken off
                     before the grouping (rows in the reference frame, cells in their file's RT); weak, clipped or ambiguous: shift 0. The report and
                     stderr give each file's shift and evidence; off by default. Flow step features.align: rt_ref
  --report PATH      features-report/1: per file the profile share, the centroiding, the m/z shift and the rows, the merged duplicate rows and every
                     automatic choice with its reason; the CSV is the same with or without it
  --dry-run          print features-plan/1 (members, unit/profile/centroid decision of each, recipe) and write nothing
  --out PATH         a .csv file, or a folder (then features.csv is written in it; NAME/ makes the folder); default: standard output
  --preset NAME      auto (default: both polarities as the panel does), pos or neg
  --params FILE.json the numbers of the panel Pipeline: {\"polarity\", \"mode\", \"floor\", \"min_height\", \"min_points\", \"ppm\", \"rt_tol\", \"fill\", \"dedup_overlap\", \"preset\"}
  --help             this text

one peak split in two rows (a shoulder, a broad top)? unit resolution merges them when their peaks overlap by 0.5 of the narrower one; each merge is in the --report
(merged: rule, overlap, r, heights) and rows left close are in near. To change it: {\"dedup_overlap\": 0.3} in --params (0 = no overlap merge, as before);
in a Flow plan --set gapfill1.dedup_overlap=0.3

low-mass products lost or one ion in two rows at nominal resolution (triple quadrupole, QTRAP)? {\"preset\": \"nominal\"} in --params lowers the floor and the minimum height and widens the
merge of the two grids; the --report names the profile it ran with and its numbers (choices: profile). In a Flow plan --set detect.preset=nominal; `flow defaults features.detect` lists every value";

/// `mzlab-cli`, `--help`/`-h` and `--version`/`-V`: the answers that name no command.
pub(crate) fn top_level(args: &[String]) -> Option<Outcome> {
    match args.first().map(String::as_str) {
        None | Some("--help" | "-h") => Some(help()),
        // `--version` among flags only, in any position (`--json --version`); after a command name it is that command's own argument
        _ if args.iter().all(|a| a.starts_with('-'))
            && args.iter().any(|a| a == "--version" || a == "-V") =>
        {
            Some(version(args.iter().any(|a| a == "--json")))
        }
        _ => None,
    }
}

fn version(json: bool) -> Outcome {
    if json {
        return Outcome::ok(crate::citation::version_json().into_bytes());
    }
    Outcome::ok(
        format!(
            "{}\n{}\n{}\n",
            crate::citation::version_line(),
            crate::citation::reminder_build(),
            crate::citation::legal_line()
        )
        .into_bytes(),
    )
}

/// The text of `mzlab-cli --help`: where to start, the exit codes and the usage line of every command.
pub(crate) fn help() -> Outcome {
    let lines: Vec<&str> = entries()
        .map(|e| e.help)
        .filter(|h| !h.is_empty())
        .collect();
    let text = format!(
        "{TOP}\n\nusage: {}\n\n{}\n",
        lines.join("\n       "),
        crate::citation::reminder()
    );
    Outcome::ok(text.into_bytes())
}

/// The text of `mzlab-cli features --help`.
pub(crate) fn features_help() -> Outcome {
    let line = entries()
        .find(|e| e.name == "features")
        .map_or("", |e| e.help.split("   ").next().unwrap_or(e.help));
    let text = format!(
        "{HEAD}\n\nusage: {line}\n\n{TAIL}\n\n{}\n",
        crate::citation::reminder()
    );
    Outcome::ok(text.into_bytes())
}

/// `--help` or `-h` among the arguments of a command (before a bare `--`).
pub(crate) fn wants_help(rest: &[String]) -> bool {
    rest.iter()
        .take_while(|a| *a != "--")
        .any(|a| a == "--help" || a == "-h")
}

/// The help of `e` for `--help`/`-h` anywhere in its arguments: nothing but `--help` is given to the command, so no file named before the flag is ever
/// read; a command that has no text of its own for it prints its usage line from the table. Always exit 0, on stdout.
pub(crate) fn help_of(e: &Entry, _rest: &[String]) -> Outcome {
    if let Some(own) = own_help(e) {
        return Outcome::ok(own.into_bytes());
    }
    let text = if e.help.is_empty() {
        format!("usage: mzlab-cli {} ...\n", e.name)
    } else {
        format!("usage: {}\n", e.help)
    };
    Outcome::ok(format!("{text}\n{}\n", crate::citation::reminder()).into_bytes())
}

/// The text a command prints for `--help` itself, when it has one (else `help_of` prints its usage line from the table).
pub(crate) fn own_help(e: &Entry) -> Option<String> {
    let own = (e.run)(vec!["--help".to_string()]);
    (own.code == 0
        && !own.stdout.is_empty()
        && own.stderr.is_empty()
        && !own.stdout.starts_with(b"{"))
    .then(|| String::from_utf8_lossy(&own.stdout).into_owned())
}

/// `mzlab-cli GROUP --help`, or a group word with no subcommand: the usage lines of the group.
pub(crate) fn group_help(inside: &[&Entry]) -> String {
    let lines: Vec<&str> = inside
        .iter()
        .map(|e| e.help)
        .filter(|h| !h.is_empty())
        .collect();
    format!(
        "usage: {}\n\n{}\n",
        lines.join("\n       "),
        crate::citation::reminder()
    )
}

#[cfg(test)]
mod tests;
