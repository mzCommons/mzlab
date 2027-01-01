//! Whether a call gets `--json`. The server adds it to shape its own answer: a file or a format that the call names keeps the bytes
//! of the same command without it (#10359).

/// Commands whose `--out` file is a table, a text or a picture without `--json`, and a JSON document with it.
const OWN_FORM: &[&str] = &[
    "estimate",
    "flow missing",
    "mol biot",
    "mol draw",
    "mol parent",
    "mol parent-ms2",
    "mol sites",
    "quant carryover",
    "quant ion-ratio",
    "quant lipids",
    "quant semi",
    "quant targets",
    "quant union",
    "study join",
    "table pair",
];

/// Forms that `--json` refuses or silently replaces.
const NOT_WITH_JSON: &[&str] = &["csv", "molfile"];

/// `true` when the server adds `--json` to the command line `argv` of the command `name`. An `out` whose name ends in `.json`
/// asks for the JSON form.
pub(super) fn adds_json(name: &str, argv: &[String]) -> bool {
    // the last value wins, as in the CLI
    let value = |flag: &str| {
        let pair = argv.windows(2).rev().find(|w| w[0] == flag);
        pair.map(|w| w[1].to_ascii_lowercase())
    };
    if value("--format").is_some_and(|f| NOT_WITH_JSON.contains(&f.as_str())) {
        return false;
    }
    match value("--out") {
        Some(out) if OWN_FORM.contains(&name) => out.ends_with(".json"),
        _ => true,
    }
}
