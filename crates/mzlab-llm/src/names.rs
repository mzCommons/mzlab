//! «Hide file names»: the one place where a name leaves the text of a request. The page says which names it holds (open files, inputs of the plan, samples,
//! name patterns written in the parameters, groups and series that mzLab reads in the names); every text that enters the conversation or the input of a subagent goes through `Names::hide`, and the
//! arguments of a call that carry a plan come back through `Names::show_args` before the page (or the plan checker) sees them. `f1`, `f2`, ... are the aliases
//! of `context/1` and `inspection/1`. A folder of this computer becomes `dir1`, `dir2`, ...: a path often holds the name of its owner. Used by `agent`,
//! `context` and the `.wasm` of the site.

use mzlab_core::json::Value;

use crate::inspect::clean;

/// Words that name no file by themselves: a stem or a sample called so stays as it is, else the word would vanish from every sentence and role.
const PLAIN: &[&str] = &[
    "area",
    "batch",
    "blank",
    "blanks",
    "control",
    "data",
    "design",
    "features",
    "file",
    "files",
    "group",
    "level",
    "library",
    "matrix",
    "metadata",
    "mix",
    "mzml",
    "neg",
    "negative",
    "parent",
    "plan",
    "pool",
    "pos",
    "positive",
    "qc",
    "raw",
    "reference",
    "sample",
    "samples",
    "scan",
    "series",
    "solvent",
    "standard",
    "std",
    "table",
    "test",
    "time",
    "wash",
];

/// The fields of a sample list that mzLab fills from the names of the files (`samples::propose`), besides the free columns.
const ROW_LABELS: &[&str] = &["group", "series", "matrix", "batch", "sub_sample"];
/// The free text parameters that name files, samples or groups of them.
const PARAM_LABELS: &[&str] = &["blank", "ref", "rt_ref", "campaign", "condition"];

/// What stands for what, longest name first. Nothing is ever taken out: the aliases are those of the whole conversation.
#[derive(Debug, Clone, Default)]
pub struct Names {
    pairs: Vec<(String, String)>,
    files: Vec<String>,
    folders: Vec<String>,
    /// How many inputs, samples, patterns and groups have an alias.
    given: [usize; 4],
}

/// The alias of file `k` of a list: the one the page gives it (`fN`), so that it stays when another file opens, else its place in the list.
pub(crate) fn file_alias(file: &Value, k: usize) -> String {
    match file.get("alias").and_then(Value::str) {
        Some(a)
            if a.strip_prefix('f')
                .is_some_and(|n| n.parse::<u32>().is_ok()) =>
        {
            a.to_string()
        }
        _ => format!("f{}", k + 1),
    }
}

fn plain(name: &str) -> bool {
    let digits = name.chars().all(|c| !c.is_alphabetic());
    name.chars().count() < if digits { 5 } else { 3 }
        || PLAIN.iter().any(|p| p.eq_ignore_ascii_case(name))
}

/// The last part of a path.
fn base(name: &str) -> &str {
    name.rsplit(['/', '\\']).next().unwrap_or(name)
}

/// A file name without its extension (`x.mzML.gz` has two).
fn stem(name: &str) -> Option<&str> {
    let s = name.rsplit_once('.')?.0;
    match s.rsplit_once('.') {
        Some((inner, ext)) if ext.eq_ignore_ascii_case("mzml") => Some(inner),
        _ => Some(s),
    }
}

/// `name` is one part of a file already in the list: `X.wiff@2`, `X.wiff#ms2`.
fn part_of(name: &str, file: &str) -> bool {
    let rest = name.strip_prefix(file).unwrap_or("");
    rest.strip_prefix(['@', '#'])
        .is_some_and(|r| r.chars().all(|c| c.is_ascii_digit()) || r.starts_with("ms"))
}

/// A case-insensitive glob (`*` and `?`) over the bytes of a name.
fn glob(p: &[u8], n: &[u8]) -> bool {
    match (p.first(), n.first()) {
        (None, None) => true,
        (Some(b'*'), _) => glob(&p[1..], n) || (!n.is_empty() && glob(p, &n[1..])),
        (Some(a), Some(b)) => (*a == b'?' || a.eq_ignore_ascii_case(b)) && glob(&p[1..], &n[1..]),
        _ => false,
    }
}

fn strings<'a>(v: &'a Value, key: &str) -> Vec<&'a str> {
    let list = v.get(key).map_or(&[][..], Value::arr);
    list.iter().filter_map(Value::str).collect()
}

/// A name without its separators and its case: `QF-uv` and `qf_UV` are the same.
fn squeeze(s: &str) -> String {
    let letters = s.chars().filter(|c| c.is_alphanumeric());
    letters.flat_map(char::to_lowercase).collect()
}

/// The start of an absolute path at `i` (`/a/b`, `~/a`, `C:\a`, `\\host\a`), as the place of its first character.
fn starts_path(s: &str, i: usize, prev: Option<char>) -> bool {
    let (b, rest) = (&s.as_bytes()[i..], &s[i..]);
    let name = |k: usize| {
        b.get(k)
            .is_some_and(|c| !c.is_ascii_whitespace() && !b"/\\*|<>".contains(c))
    };
    let free = prev
        .is_none_or(|c| !c.is_alphanumeric() && !matches!(c, '/' | '\\' | '.' | '~' | ')' | ']'));
    let after_url = s[..i].ends_with("file://");
    match b[0] {
        b'/' if free || after_url => {
            name(1) && rest[1..].contains('/') && !rest[1..].starts_with(' ')
        }
        b'~' if free => b.get(1) == Some(&b'/') && name(2),
        b'\\' if free => b.get(1) == Some(&b'\\') && name(2),
        c if c.is_ascii_alphabetic() && (free || prev == Some('/')) => {
            b.get(1) == Some(&b':')
                && matches!(b.get(2), Some(b'\\' | b'/'))
                && b.get(3) != Some(&b'/')
        }
        _ => false,
    }
}

impl Names {
    /// The names of `{"files": [...], "inputs": [...], "samples": [...], "rows": [...], "params": [...]}`: a file is its name or `{"name", "alias"}`,
    /// `rows` are those of the sample lists (`samples/1`), `params` the parameters of each step of the plan.
    pub fn new(v: &Value) -> Names {
        let mut n = Names::default();
        n.update(v);
        n
    }

    /// The names that the sources of a `context/1` hold: its files, and the patterns over them in the parameters of the plan.
    pub(crate) fn of_sources(src: &Value) -> Names {
        let names = |k: &str| {
            src.get(k)
                .map_or(&[][..], Value::arr)
                .iter()
                .filter_map(|f| f.get("name").cloned())
        };
        let steps = src
            .get("plan")
            .and_then(|p| p.get("instances"))
            .map_or(&[][..], Value::arr);
        let params = steps.iter().filter_map(|s| s.get("params").cloned());
        Names::new(&Value::Obj(vec![
            ("files".into(), Value::Arr(names("files").collect())),
            ("params".into(), Value::Arr(params.collect())),
        ]))
    }

    /// The names the page holds now, added to those of before: an alias never changes in a conversation, and a file closed since is still in the last table.
    pub fn update(&mut self, v: &Value) {
        for (k, f) in v
            .get("files")
            .map_or(&[][..], Value::arr)
            .iter()
            .enumerate()
        {
            let Some(name) = f.str().or_else(|| f.get("name")?.str()).map(base) else {
                continue;
            };
            let alias = file_alias(f, k);
            if !self.files.iter().any(|o| o == name) {
                self.files.push(name.to_string());
            }
            self.add(name, &alias);
            if let Some(s) = stem(name) {
                self.add(s, &format!("{alias}_stem"));
            }
        }
        for f in strings(v, "inputs") {
            if !self.files.iter().any(|o| part_of(base(f), o)) {
                self.add_new(base(f), 0);
            }
        }
        for s in strings(v, "samples") {
            self.add_new(s, 1);
        }
        let list = |k: &str| v.get(k).map_or(&[][..], Value::arr);
        let mut labels = Vec::new();
        for r in list("rows") {
            for k in ["file", "sample_id"] {
                if let Some(s) = r.get(k).and_then(Value::str) {
                    self.add_new(s, 1);
                }
            }
            labels.extend(ROW_LABELS.iter().filter_map(|k| r.get(k)?.str()));
            let extra = r.get("extra").map_or(&[][..], Value::entries);
            labels.extend(extra.iter().filter_map(|(_, x)| x.str()));
        }
        let params = || list("params").iter().flat_map(|p| p.entries());
        let words = params().filter_map(|(_, x)| x.str());
        for p in words.flat_map(|t| t.split(',')).map(str::trim) {
            let said = p
                .split(['*', '?'])
                .any(|w| !plain(w.trim_matches(['-', '_', ' ', '.'])));
            let hit = |f: &String| {
                glob(p.as_bytes(), f.as_bytes())
                    || stem(f).is_some_and(|s| glob(p.as_bytes(), s.as_bytes()))
            };
            if said && p.contains(['*', '?']) && self.files.iter().any(hit) {
                self.add_new(p, 2);
            }
        }
        let named = params().filter(|(k, _)| PARAM_LABELS.contains(&k.as_str()));
        labels.extend(
            named
                .filter_map(|(_, x)| x.str())
                .flat_map(|t| t.split(',')),
        );
        for l in labels.into_iter().map(str::trim) {
            if self.in_a_name(l) {
                self.add_new(l, 3);
            }
        }
        // a stable sort: of two aliases of one name the first given is the one that leaves
        self.pairs.sort_by_key(|p| std::cmp::Reverse(p.0.len()));
    }

    /// True when the label `l`, or one of its words, is written in the name of a file, an input or a sample: mzLab reads the groups and the series there.
    /// A label that is in no name was typed by the user and stays.
    fn in_a_name(&self, l: &str) -> bool {
        let words = l
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !plain(w));
        let looked: Vec<String> = std::iter::once(l).chain(words).map(squeeze).collect();
        let real = self.pairs.iter().filter(|p| !p.1.starts_with("group"));
        real.map(|p| squeeze(&p.0))
            .any(|n| looked.iter().any(|w| !plain(w) && n.contains(w.as_str())))
    }

    /// A name that is not known yet gets the next alias of its kind (an input, a sample, a pattern, a group).
    fn add_new(&mut self, name: &str, kind: usize) {
        if !plain(name) && !self.pairs.iter().any(|p| p.0 == name) {
            self.given[kind] += 1;
            self.add(
                name,
                &format!(
                    "{}{}",
                    ["in", "sample", "pattern", "group"][kind],
                    self.given[kind]
                ),
            );
        }
    }

    fn add(&mut self, name: &str, alias: &str) {
        // the inspection shows a name without its long runs of digits: that form is a name too
        for real in [name.to_string(), clean(name)] {
            if !plain(&real) && !self.pairs.iter().any(|p| p.0 == real && p.1 == alias) {
                self.pairs.push((real, alias.to_string()));
            }
        }
    }

    /// The pair whose real name starts at `i`, as a whole word.
    fn at(&self, s: &str, i: usize, prev: Option<char>) -> Option<&(String, String)> {
        let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
        self.pairs.iter().find(|(real, _)| {
            let end = i + real.len();
            s.as_bytes()
                .get(i..end)
                .is_some_and(|b| b.eq_ignore_ascii_case(real.as_bytes()))
                && (edge(prev) || edge(real.chars().next()))
                && (edge(s[end..].chars().next()) || edge(real.chars().last()))
        })
    }

    /// The alias of the folder of the path at `i`, and where the text goes on: at the separator before a known name, else after the whole path.
    fn folder(&mut self, s: &str, i: usize) -> (String, usize) {
        let end = s[i..].find(['"', '\n', '\r']).map_or(s.len(), |k| i + k);
        let cut = s[i..end]
            .char_indices()
            .map(|(k, c)| (i + k, c))
            .find(|&(k, c)| {
                matches!(c, '/' | '\\')
                    && k > i
                    && self
                        .at(s, k + 1, Some(c))
                        .is_some_and(|p| p.0.contains('.'))
            });
        let stop = cut.map_or(end, |c| c.0);
        let path = &s[i..stop];
        let k = self
            .folders
            .iter()
            .position(|f| f == path)
            .unwrap_or_else(|| {
                self.folders.push(path.to_string());
                self.folders.len() - 1
            });
        (format!("dir{}", k + 1), stop)
    }

    /// `s` with every known name replaced by its alias and every folder of this computer by `dirN`.
    pub fn hide_text(&mut self, s: &str) -> String {
        let mut out = String::with_capacity(s.len());
        let (mut i, mut prev) = (0, None);
        while let Some(c) = s[i..].chars().next() {
            let mut next = i + c.len_utf8();
            if starts_path(s, i, prev) {
                let (alias, to) = self.folder(s, i);
                out.push_str(&alias);
                next = to;
            } else if let Some((real, alias)) = self.at(s, i, prev) {
                out.push_str(alias);
                next = i + real.len();
            } else {
                out.push(c);
            }
            prev = s[i..next].chars().last();
            i = next;
        }
        out
    }

    /// `hide_text` on every string and every key of `v`.
    pub fn hide(&mut self, v: &Value) -> Value {
        match v {
            Value::Str(s) => Value::Str(self.hide_text(s)),
            Value::Arr(a) => Value::Arr(a.iter().map(|x| self.hide(x)).collect()),
            Value::Obj(o) => Value::Obj(
                o.iter()
                    .map(|(k, x)| (self.hide_text(k), self.hide(x)))
                    .collect(),
            ),
            other => other.clone(),
        }
    }

    /// The real name of an alias; a stem has the alias of its file and `_stem`.
    fn real(&self, word: &str) -> Option<&str> {
        let folder = word
            .strip_prefix("dir")
            .and_then(|n| n.parse::<usize>().ok());
        folder
            .and_then(|n| self.folders.get(n.wrapping_sub(1)).map(String::as_str))
            .or_else(|| {
                self.pairs
                    .iter()
                    .find(|p| p.1 == word && !p.0.contains("######"))
                    .map(|p| p.0.as_str())
            })
    }

    /// `s` with the aliases replaced by the real names.
    pub fn show_text(&self, s: &str) -> String {
        let word = |c: char| c.is_alphanumeric() || c == '_';
        let mut out = String::with_capacity(s.len());
        let mut rest = s;
        while let Some(c) = rest.chars().next() {
            let end = rest
                .find(|x: char| word(x) != word(c))
                .unwrap_or(rest.len());
            let (w, tail) = rest.split_at(end);
            out.push_str(self.real(w).unwrap_or(w));
            rest = tail;
        }
        out
    }

    fn show(&self, v: &Value) -> Value {
        match v {
            Value::Str(s) => Value::Str(self.show_text(s)),
            Value::Arr(a) => Value::Arr(a.iter().map(|x| self.show(x)).collect()),
            Value::Obj(o) => Value::Obj(
                o.iter()
                    .map(|(k, x)| (self.show_text(k), self.show(x)))
                    .collect(),
            ),
            other => other.clone(),
        }
    }

    /// The wiring of a step: only `file:NAME` holds a name, the rest are ids of steps.
    fn show_wires(&self, v: &Value) -> Value {
        match v {
            Value::Str(s) if s.starts_with("file:") => Value::Str(self.show_text(s)),
            Value::Arr(a) => Value::Arr(a.iter().map(|x| self.show_wires(x)).collect()),
            Value::Obj(o) => Value::Obj(
                o.iter()
                    .map(|(k, x)| (k.clone(), self.show_wires(x)))
                    .collect(),
            ),
            other => other.clone(),
        }
    }

    fn show_plan(&self, v: &Value) -> Value {
        let row = |x: &Value| {
            Value::Obj(
                x.entries()
                    .iter()
                    .map(|(k, x)| {
                        let shown = match k.as_str() {
                            "name" | "label" | "params" => self.show(x),
                            "in" => self.show_wires(x),
                            _ => x.clone(),
                        };
                        (k.clone(), shown)
                    })
                    .collect(),
            )
        };
        let rows = |k: &str, x: &Value| match x {
            Value::Arr(a) if k == "inputs" || k == "steps" => Value::Arr(
                a.iter()
                    .map(|r| {
                        if matches!(r, Value::Obj(_)) {
                            row(r)
                        } else {
                            r.clone()
                        }
                    })
                    .collect(),
            ),
            _ => x.clone(),
        };
        match v {
            Value::Obj(o) => Value::Obj(o.iter().map(|(k, x)| (k.clone(), rows(k, x))).collect()),
            other => other.clone(),
        }
    }

    /// The arguments of a call of `tool` with the real names where the page needs them: a plan, the value of a parameter, a label or a note. An alias that is
    /// itself the argument (`data_inspect`, `chart_make`) stays.
    pub fn show_args(&self, tool: &str, args: &Value) -> Value {
        let Value::Obj(o) = args else {
            return args.clone();
        };
        let one = |k: &str, x: &Value| match (tool, k) {
            ("flow_check" | "flow_propose_plan", "plan") => self.show_plan(x),
            ("flow_propose_plan", "note")
            | ("flow_add_step", "label")
            | ("flow_set_param", "value")
            | ("table_rows", "where")
            | ("ui_run", "id")
            | ("ask_user", "questions") => self.show(x),
            _ => x.clone(),
        };
        Value::Obj(o.iter().map(|(k, x)| (k.clone(), one(k, x))).collect())
    }
}

#[cfg(test)]
#[path = "names_tests.rs"]
mod tests;
