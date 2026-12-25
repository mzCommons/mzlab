//! `commands` and `schema` (the self-describing catalog) and `help-md`, the command list of the docs (hidden: it has no line in `--help`).

use super::Entry;
use crate::Outcome;

const HELP: &str = "mzlab-cli help-md: the command list in Markdown

usage: mzlab-cli help-md [json|exits|renames]

";

fn run(args: Vec<String>) -> Outcome {
    let text = match args.as_slice() {
        [a] if a == "--help" => HELP.to_string() + &crate::citation::reminder() + "\n",
        [] => super::list_md(),
        [a] if a == "json" => super::json_md(),
        [a] if a == "exits" => super::exits_md(),
        [a] if a == "renames" => crate::renamed::list_md(),
        [a, ..] => return Outcome::fail(&format!("unknown argument {a}")),
    };
    Outcome::ok(text.into_bytes())
}

pub(crate) static TABLE: &[Entry] = &[
    Entry::new(
        "commands",
        "mzlab-cli commands [--json] [PATH... | --find WORDS...]   every command; --find by task",
        crate::catalog::run,
    )
    .schema("commands/2")
    .exits(&[0, 2, 5])
    .examples(&["mzlab-cli commands --find sim snr"]),
    Entry::new(
        "schema",
        "mzlab-cli schema [--list | NAME]   JSON Schema NAME or the list",
        crate::schema_cmd::run,
    )
    .schema("schemas/1")
    .exits(&[0, 2, 5])
    .examples(&["mzlab-cli schema mzflow/2"]),
    Entry::new(
        "licenses",
        "mzlab-cli licenses   crate licenses",
        super::licenses::run,
    )
    .schema("licenses/1")
    .exits(&[0, 2]),
    Entry::new(
        "report",
        "mzlab-cli report [--note TEXT]   anonymous error report",
        super::report::run,
    )
    .schema("report/1")
    .exits(&[0, 2]),
    Entry::new("mcp", "", super::mcp::run),
    Entry::new(
        "serve",
        "mzlab-cli serve SITE_FOLDER [--port N] [--open] [--check]   mzLab site on this PC",
        super::serve::run,
    )
    .schema("serve/1")
    .exits(&[0, 2, 4, 6]),
    Entry::new("help-md", "", run).exits(&[0, 2]),
];
