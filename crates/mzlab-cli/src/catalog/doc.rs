//! The `commands/2` document: one object per command from the usage line. The whole listing is compact (what is shared or derivable is said once
//! at the top, stdout and the exit codes are strings); `commands PATH...` gives every command in full, so the 34,000 B budget holds.

use std::collections::BTreeMap;

use mzlab_core::json::Value;
use mzlab_core::jsonb::{text, write, Obj};

use super::{tokens, usage_of, Flag, Usage, CSV, EXIT_MEANING, FLAG_HELP, GLOBAL};
use crate::cmd::{entries, Entry};
use crate::exit;

/// Even for a single command the synopsis already names the flag. Index its
/// help by that name instead of repeating it in a separate flag object.
/// Command-specific help with no table entry stays with the flag.
fn shared_help() -> BTreeMap<String, &'static str> {
    let mut help = BTreeMap::new();
    for e in entries() {
        for f in usage_of(e).flags {
            let h = help_of(&f.name);
            if !h.is_empty() && !is_name(&f.name, h) {
                help.insert(f.name, h);
            }
        }
    }
    help
}

/// Whether the help says no more than the name (`--dpi`: `dpi`): `flag_help` leaves it out and `flag_help_note` says so.
fn is_name(flag: &str, help: &str) -> bool {
    flag.strip_prefix("--") == Some(help)
}

/// The type of each flag whose placeholder does not give it (`FLAG_TYPE`) when every command that carries it gives the same type: said once at the top of the compact listing (`flag_type`).
fn shared_types() -> BTreeMap<String, &'static str> {
    let mut seen: BTreeMap<String, Option<&'static str>> = BTreeMap::new();
    for e in entries() {
        for f in usage_of(e)
            .flags
            .into_iter()
            .filter(|f| f.kind != f.value_kind)
        {
            let s = seen.entry(f.name).or_insert(Some(f.kind));
            if *s != Some(f.kind) {
                *s = None;
            }
        }
    }
    seen.into_iter()
        .filter_map(|(n, k)| k.map(|k| (n, k)))
        .collect()
}

/// The one-line help of a flag by its name (empty when the table has none).
pub(crate) fn help_of(name: &str) -> &'static str {
    FLAG_HELP
        .iter()
        .chain(GLOBAL)
        .find(|(n, _)| *n == name)
        .map_or("", |(_, h)| *h)
}

/// A global flag's help comes from GLOBAL first: a command's own flag of the same name (`db normative build --cache`) has other help.
fn global_help(name: &str) -> &'static str {
    GLOBAL
        .iter()
        .find(|(n, _)| *n == name)
        .map_or("", |(_, h)| *h)
}

/// What a flag object shows. The compact listing sets `help` false for a flag described once at the top (`flag_help`), `kind` false for one typed in
/// `flag_type`, and `derived` false: `required`, `repeat` and an enum's values are then read from the synopsis (`flag_help_note`).
#[derive(Clone, Copy)]
struct Show {
    help: bool,
    kind: bool,
    derived: bool,
    global: bool,
    /// false for a unit that `flag_unit` gives once for every command (`SHARED_UNITS`)
    unit: bool,
    /// the command's own `--help` line wins over the table by flag name (`OWN_HELP_FIRST`)
    own_first: bool,
}

/// Commands whose flags `--tol`, `--max`, `--ref`, `--series` and the like mean something else than the shared table says: the detail form takes their own help.
const OWN_HELP_FIRST: &[&str] = &[
    "flow report",
    "lib edit",
    "ms2 annotate",
    "msn graph",
    "table qc",
];

/// Flags whose unit is the same in every command that has it: the compact listing says it once at the top (`flag_unit`).
const SHARED_UNITS: &[(&str, &str)] = &[
    ("--at", "min"),
    ("--from", "min"),
    ("--max-shift", "min"),
    ("--to", "min"),
];

fn shared_unit(f: &Flag) -> bool {
    SHARED_UNITS
        .iter()
        .any(|(n, u)| *n == f.name && Some(*u) == f.unit)
}

fn flag_json(f: &Flag, show: Show) -> Value {
    // Members that are null or false are left out: `commands --json` stays small.
    let mut o = Obj::new().put("name", text(&f.name));
    if show.kind {
        o = o.put("type", text(f.kind));
    }
    if let Some(u) = f.unit.filter(|_| show.unit) {
        o = o.put("unit", text(u));
    }
    if let Some(d) = &f.default {
        o = o.put("default", text(d));
    }
    // an enum flag lists its values only in the full form: the compact one leaves them to the synopsis (`a|b|c`)
    if !f.values.is_empty() && (show.derived || f.kind != "enum") {
        o = o.put(
            "enum",
            Value::Arr(f.values.iter().map(|v| text(v)).collect()),
        );
    }
    if show.help {
        let h = if show.global {
            global_help(&f.name)
        } else if let Some(note) = f.duration_help {
            note
        } else {
            match (help_of(&f.name), &f.help) {
                // `--peaks` is a switch of `file method` and a choice of point source elsewhere: a command's own line says which
                (_, Some(own)) if show.own_first || f.name == "--peaks" => own.as_str(),
                ("", Some(own)) => own.as_str(),
                (h, _) => h,
            }
        };
        // the compact listing has no empty help: a flag with none is only its name, and the synopsis names it
        if show.derived || !h.is_empty() {
            o = o.put("help", text(h));
        }
    }
    // `repeat` (the value ends `...`) and `required` (written outside `[ ]` and `( )`) are read from the synopsis in the compact listing
    if show.derived && f.repeat {
        o = o.b("repeat", true);
    }
    if show.derived && f.required {
        o = o.b("required", true);
    }
    o.done()
}

/// The stdout of `name`: its format, the schema the entry names and whether it reads `--json`; an empty string in the compact listing when there is nothing to say.
fn stdout_json(e: &Entry, compact: bool) -> Value {
    let json = crate::cmd::json_by_default(e.name);
    let format = if json {
        "json"
    } else if CSV.contains(&e.name) {
        "csv"
    } else {
        "text"
    };
    let json_flag = !json && crate::cmd::reads_json(e.name);
    // the compact listing says once which format is meant when none is written (`stdout_note`): json, or text with a `--json`
    let format = (!compact || !(json || json_flag && format == "text")).then_some(format);
    // like every other member, a schema that is not there is left out
    let schema = (!e.schema.is_empty()).then_some(e.schema);
    if compact {
        // the schema that has the name of the command is only its version
        let own = e.name.replace(' ', "-");
        let schema = schema.map(|s| {
            s.strip_prefix(own.as_str())
                .filter(|v| v.starts_with('/'))
                .unwrap_or(s)
        });
        // one string of words, told apart by their form: a format has no `/`, a schema has one, `--json` stands for `json_flag`
        let words: Vec<&str> = [format, schema, json_flag.then_some("--json")]
            .into_iter()
            .flatten()
            .collect();
        return text(&words.join(" "));
    }
    let mut o = Obj::new();
    if let Some(f) = format {
        o = o.put("format", text(f));
    }
    if let Some(s) = schema {
        o = o.put("schema", text(s));
    }
    if json_flag {
        o = o.b("json_flag", true);
    }
    o.done()
}

/// The exit codes of `e`: the row's own list, else read from what the usage line shows: every command can end 0, 1 or 2; 3 for a plan or a verdict,
/// 4 when it reads a file, 5 when it selects a sample or step, 6 when it writes `--out`.
pub(crate) fn exits_of(e: &Entry, u: &Usage) -> Vec<u8> {
    if !e.exits.is_empty() {
        let mut codes = e.exits.to_vec();
        // A command-specific list still inherits the --out contract.
        if u.flags.iter().any(|f| f.name == "--out") && !codes.contains(&exit::OUTPUT) {
            codes.push(exit::OUTPUT);
            codes.sort_unstable();
        }
        return codes;
    }
    derived_exits(e, u)
}

/// The exit codes the usage line implies (what `exits_of` gives a row with no list of its own).
fn derived_exits(e: &Entry, u: &Usage) -> Vec<u8> {
    let has = |f: &str| u.flags.iter().any(|x| x.name == f);
    let reads = u.args.iter().any(|a| a.kind == "path" || a.kind == "rest")
        || u.flags
            .iter()
            .any(|f| f.kind == "path" && f.name != "--out");
    let mut v = vec![exit::OK, exit::DATA, exit::USAGE];
    let mut add = |on: bool, c: u8| {
        if on {
            v.push(c)
        }
    };
    add(
        e.name.starts_with("flow ")
            || (crate::contract::VERDICT.contains(&e.name) && !e.name.starts_with("raw "))
            || crate::partial_read::PARTIAL.contains(&e.name),
        exit::INTEGRITY,
    );
    add(reads, exit::INPUT);
    add(
        has("--sample")
            || has("--id")
            || e.name.starts_with("sample ")
            || e.name.starts_with("dad ")
            || e.name.starts_with("raw ")
            || e.name.starts_with("msn graph"),
        exit::SELECTOR,
    );
    add(has("--out"), exit::OUTPUT);
    v.sort_unstable();
    v
}

/// The exit codes `exit_codes_note` gives a command of the compact listing: the derived ones, and 6 for the groups whose commands nearly all write a file
/// with a flag that their short usage line does not show.
fn noted_exits(e: &Entry, u: &Usage) -> Vec<u8> {
    let mut v = derived_exits(e, u);
    let writes = ["mol ", "msn ", "raw ", "table "]
        .iter()
        .any(|g| e.name.starts_with(g));
    if writes && !v.contains(&exit::OUTPUT) {
        v.push(exit::OUTPUT);
    }
    v
}

/// The usage line without its optional parts: a command line that runs as it stands once the names are replaced.
pub(super) fn skeleton(u: &Usage) -> String {
    let toks = tokens(&u.synopsis);
    let kept: Vec<&str> = toks
        .iter()
        .map(String::as_str)
        .filter(|t| !t.starts_with('[') && *t != "...")
        .collect();
    format!("mzlab-cli {}", kept.join(" "))
}

/// The arguments of the usage line; the whole listing marks the exception, an argument in brackets (`optional`), the path listing says `required`.
fn args_json(u: &Usage) -> Vec<Value> {
    u.args
        .iter()
        .map(|a| {
            let mut o = Obj::new().put("name", text(&a.name));
            o = o.put("kind", text(a.kind));
            if a.required {
                o = o.b("required", true);
            }
            if a.repeat {
                o = o.b("repeat", true);
            }
            o.done()
        })
        .collect()
}

/// The flags the compact listing leaves out of `flags` (`flag_help_note`): `--json` (global, and `stdout.json_flag` says the command reads it) and an
/// optional `--out`; the synopsis shows both, `flag_help` and `flag_type` describe them. A flag with nothing to say beyond its name goes the same way.
pub(super) fn implied(f: &Flag) -> bool {
    f.name == "--json" || f.name == "--out" && !f.required
}

/// The command path the compact listing leaves to the synopsis (`flag_help_note`): its leading words made only of `a-z`, `0-9` and `-`.
/// A command whose synopsis does not start that way (a lowercase literal operand after the path) keeps its `path`.
pub(super) fn path_in_synopsis(synopsis: &str) -> String {
    let lower = |w: &&str| {
        w.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
            && w.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    };
    let words: Vec<&str> = synopsis.split(' ').take_while(lower).collect();
    words.join(" ")
}

/// The flag objects of `e` (`command_json`).
fn flags_json(
    e: &Entry,
    u: &Usage,
    compact: bool,
    help: &BTreeMap<String, &'static str>,
    types: &BTreeMap<String, &'static str>,
) -> Vec<Value> {
    // the detail form adds the flags the command's own `--help` names beyond its table line (`full.rs`); the exit codes stay those of the table line
    let all = if compact {
        u.flags.clone()
    } else {
        super::full::flags(e, u)
    };
    all.iter()
        .filter(|f| !(compact && implied(f)))
        .map(|f| {
            let shared =
                compact && (help.contains_key(&f.name) || is_name(&f.name, help_of(&f.name)));
            // the type is the flag's own, else its `flag_type`, else the one its value placeholder gives (`flag_help_note`)
            let typed = compact
                && match types.get(&f.name) {
                    Some(k) => *k == f.kind,
                    None => f.kind == f.value_kind,
                };
            flag_json(
                f,
                Show {
                    help: !shared,
                    kind: !typed,
                    derived: !compact,
                    global: false,
                    unit: !(compact && shared_unit(f)),
                    own_first: !compact && OWN_HELP_FIRST.contains(&e.name),
                },
            )
        })
        // a flag that is only its name is left out of the compact listing too: the synopsis names it (`flag_help_note`)
        .filter(|v| !compact || !matches!(v, Value::Obj(m) if m.len() == 1))
        .collect()
}

/// `compact`: leave out what the top of the listing or the usage line already says (`flag_help`, `flag_type`, an argument of kind `path`,
/// the derived exit codes, a skeleton example, a stdout of JSON without a schema).
fn command_json(
    e: &Entry,
    compact: bool,
    help: &BTreeMap<String, &'static str>,
    types: &BTreeMap<String, &'static str>,
) -> Value {
    let u = usage_of(e);
    let exits = exits_of(e, &u);
    let examples: Vec<String> = if e.examples.is_empty() {
        vec![skeleton(&u)]
    } else {
        e.examples.iter().map(|x| x.to_string()).collect()
    };
    let mut o = Obj::new();
    if !(compact && path_in_synopsis(&u.synopsis) == e.name) {
        o = o.put("path", text(e.name));
    }
    let mut o = o.put("synopsis", text(&u.synopsis)).put(
        "summary",
        text(&super::find::summary_of(e, u.summary.clone())),
    );
    let flags = flags_json(e, &u, compact, help, types);
    // the whole listing leaves the arguments to the synopsis: its operand words, the kind from the name (`flag_help_note`)
    if !compact {
        o = o.put("args", Value::Arr(args_json(&u)));
    }
    if !(compact && flags.is_empty()) {
        o = o.put("flags", Value::Arr(flags));
    }
    // the most common format, JSON, is said once at the top (`stdout_note`): no format, and no stdout when nothing else is left
    if !(compact && crate::cmd::json_by_default(e.name) && e.schema.is_empty()) {
        o = o.put("stdout", stdout_json(e, compact));
    }
    if u.stdin && !compact {
        o = o.b("stdin", true);
    }
    if !compact || exits != noted_exits(e, &u) {
        // the compact listing writes the codes as one string of digits (`exit_codes_note`): every code is 0-9
        let v = if compact {
            text(&exits.iter().map(|c| c.to_string()).collect::<String>())
        } else {
            Value::Arr(exits.iter().map(|c| Value::Num(f64::from(*c))).collect())
        };
        o = o.put("exit_codes", v);
    }
    if !compact {
        o = related(o, e.name);
    }
    if !compact || examples != [skeleton(&u)] {
        o = o.put(
            "examples",
            Value::Arr(examples.iter().map(|x| text(x)).collect()),
        );
    }
    o.done()
}

/// The full form names the related commands and steps and the one call that replaces a loop of this one (`related.rs`).
fn related(mut o: Obj, name: &str) -> Obj {
    if let Some(r) = super::related::of(name) {
        o = o.put(
            "see_also",
            Value::Arr(r.also.iter().map(|a| text(a)).collect()),
        );
        if !r.bulk.is_empty() {
            o = o.put("bulk", text(r.bulk));
        }
    }
    o
}

/// Whether the words `path` are the start of the name of `e`.
pub(super) fn under(e: &Entry, path: &[String]) -> bool {
    let words: Vec<&str> = e.name.split(' ').collect();
    path.len() <= words.len() && path.iter().zip(&words).all(|(p, w)| p == w)
}

/// The `commands/2` document for the entries under `path`: all of them, compact, when `path` is empty; else each one in full.
pub(crate) fn catalog_json(path: &[String]) -> String {
    let compact = path.is_empty();
    let meaning = EXIT_MEANING
        .iter()
        .fold(Obj::new(), |o, (c, m)| o.put(&c.to_string(), text(m)))
        .done();
    let global: Vec<Value> = GLOBAL
        .iter()
        .map(|(n, _)| {
            let f = Flag {
                name: n.to_string(),
                kind: match *n {
                    "--cache" => "path",
                    "--max-runtime" | "--function" | "--lock-mass" => "string",
                    _ => "bool",
                },
                ..Flag::default()
            };
            flag_json(
                &f,
                Show {
                    help: true,
                    kind: true,
                    derived: false,
                    global: true,
                    unit: true,
                    own_first: false,
                },
            )
        })
        .collect();
    let help = if compact {
        shared_help()
    } else {
        BTreeMap::new()
    };
    let types = shared_types();
    let commands: Vec<Value> = entries()
        .filter(|e| under(e, path))
        .map(|e| command_json(e, compact, &help, &types))
        .collect();
    let mut doc = Obj::new()
        .put("schema", text("commands/2"))
        .put("citation", text(&mzlab_core::cite::text()))
        .put("exit_code_meaning", meaning)
        .put("global_flags", Value::Arr(global));
    if compact {
        let shared = help
            .iter()
            .fold(Obj::new(), |o, (name, h)| o.put(name, text(h)))
            .done();
        let types_json = types
            .iter()
            .fold(Obj::new(), |o, (name, k)| o.put(name, text(k)))
            .done();
        doc = doc
            .b("compact", true)
            .put("detail", text("commands --json PATH..."))
            .put("flag_help", shared)
            .put("flag_type", types_json)
            .put(
                "flag_unit",
                SHARED_UNITS
                    .iter()
                    .fold(Obj::new(), |o, (n, u)| o.put(n, text(u)))
                    .done(),
            )
            .put("flag_help_note", text("path:leading a-z0-9-; help:flag_help|name; type:flag_type|value (none bool,a|b enum,LIST list,= set,FILE PATH DIR FOLDER .json .wiff path,else string); required outside [](); ... repeats; unit:flag_unit; args:path if has FILE PATH DIR RECORD CSV INPUT OUT TABLE .json .csv .mzML .wiff,else value,... rest; stdin:NAME|-; bare flags:synopsis"))
            .put("exit_codes_note", text("012 +3 flow/VERDICT(!raw)/partial +4 path/rest arg or path flag but --out +5 --sample/--id/sample/dad/raw/msn graph +6 --out/mol/msn/raw/table"))
            .put("examples_note", text("mzlab-cli + synopsis without [...] or ..."))
            .put("stdout_note", text("format,schema(/; bare /N:path with -),--json if read; no format:json, text if --json; absent:json"));
    }
    write(&doc.put("commands", Value::Arr(commands)).done()) + "\n"
}
