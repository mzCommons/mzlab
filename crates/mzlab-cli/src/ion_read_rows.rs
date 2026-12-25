//! `ion read TEXT --rows FILE`: the text as a filter of a table (`rowfilter/1`), the rule of every filter field of the page (`mzlab_core::textread`).
//! The numeric columns come from the table itself: m/z first, then RT, then every other column whose filled cells are all numbers.

use mzlab_core::error::{Error, Result};
use mzlab_core::json::Value;
use mzlab_core::jsonb::{num, text, write, Obj};

/// Header names read as the m/z and the RT column when `--set mz=` and `--set rt=` do not name them.
const MZ: [&str; 5] = ["mz", "m/z", "row m/z", "precursor_mz", "average mz"];
const RT: [&str; 5] = [
    "rt",
    "rt_min",
    "rt (min)",
    "row retention time",
    "retention time",
];

/// A table read from text: the lines as typed, the header names and the cells.
struct Sheet<'a> {
    lines: Vec<&'a str>,
    head: Vec<String>,
    rows: Vec<Vec<String>>,
    /// Another character cuts the cells, so a comma in a number is its decimal mark.
    comma: bool,
}

/// The cells of one line (a quoted cell may hold the separator and doubled quotes).
fn cells(line: &str, sep: char) -> Vec<String> {
    let (mut out, mut cur, mut quoted) = (Vec::new(), String::new(), false);
    let mut ch = line.chars().peekable();
    while let Some(c) = ch.next() {
        match c {
            '"' if quoted && ch.peek() == Some(&'"') => {
                cur.push('"');
                ch.next();
            }
            '"' => quoted = !quoted,
            c if c == sep && !quoted => out.push(std::mem::take(&mut cur)),
            c => cur.push(c),
        }
    }
    out.push(cur);
    out
}

fn sheet(csv: &str) -> Option<Sheet<'_>> {
    let mut lines = csv
        .trim_start_matches('\u{feff}')
        .lines()
        .filter(|l| {
            !l.trim_matches(|c: char| c.is_whitespace() || ",;".contains(c))
                .is_empty()
        })
        .skip_while(|l| l.trim_start().starts_with("sep="));
    let first = lines.next()?;
    let count = |c: char| first.matches(c).count();
    let sep = if count('\t') > 0 {
        '\t'
    } else if count(';') > count(',') {
        ';'
    } else {
        ','
    };
    let head = cells(first, sep)
        .iter()
        .map(|h| h.trim().to_string())
        .collect();
    let mut all = vec![first];
    all.extend(lines);
    let rows = all[1..].iter().map(|l| cells(l, sep)).collect();
    Some(Sheet {
        lines: all,
        head,
        rows,
        comma: sep != ',',
    })
}

impl Sheet<'_> {
    fn value(&self, cell: &str) -> Option<f64> {
        let cell = cell.trim();
        let v = match cell.parse::<f64>() {
            Err(_) if self.comma => cell.replacen(',', ".", 1).parse(),
            v => v,
        };
        v.ok().filter(|v| v.is_finite())
    }
    fn cell(&self, row: &[String], k: usize) -> String {
        row.get(k).map_or(String::new(), |c| c.trim().to_string())
    }
    /// The column of a name given with `--set`, or the first known header.
    fn find(&self, given: Option<&str>, known: &[&str], what: &str) -> Result<Option<usize>> {
        let at = |w: &str| self.head.iter().position(|h| h.eq_ignore_ascii_case(w));
        match given {
            Some(g) => at(g).map(Some).ok_or_else(|| {
                Error::new("err.cli.usage").with(
                    "message",
                    format!(
                        "--set {what}={g}: the table has no such column (columns: {})",
                        self.head.join(", ")
                    ),
                )
            }),
            None => Ok(known.iter().find_map(|w| at(w))),
        }
    }
    /// Every filled cell of the column is a number, and there is at least one.
    fn numeric(&self, k: usize) -> bool {
        let filled = self.rows.iter().map(|r| self.cell(r, k));
        let mut seen = false;
        for c in filled.filter(|c| !c.is_empty()) {
            if self.value(&c).is_none() {
                return false;
            }
            seen = true;
        }
        seen
    }
}

/// The request of the route for the text and the table: `cols` = `mz`, `rt`, the other numeric columns under their header; `rows` = the other cells joined.
fn request(typed: &str, s: &Sheet, mz: Option<&str>, rt: Option<&str>) -> Result<String> {
    let mut cols = Obj::new();
    let mut used = Vec::new();
    for (name, given, known) in [("mz", mz, &MZ), ("rt", rt, &RT)] {
        if let Some(k) = s.find(given, known, name)? {
            used.push((name.to_string(), k));
        }
    }
    for (k, h) in s.head.iter().enumerate() {
        let taken = used
            .iter()
            .any(|(n, u)| *u == k || n.eq_ignore_ascii_case(h));
        if !taken && !h.is_empty() && !h.contains(char::is_whitespace) && s.numeric(k) {
            used.push((h.clone(), k));
        }
    }
    for (name, k) in &used {
        let col = s
            .rows
            .iter()
            .map(|r| s.value(&s.cell(r, *k)).map_or(Value::Null, num));
        cols.set(name, Value::Arr(col.collect()));
    }
    let words = s.rows.iter().map(|r| {
        let rest = (0..r.len()).filter(|k| !used.iter().any(|(_, u)| u == k));
        text(&rest.map(|k| s.cell(r, k)).collect::<Vec<_>>().join(" "))
    });
    let body = Obj::new()
        .put("text", text(typed))
        .put("rows", Value::Arr(words.collect()))
        .put("cols", cols.done());
    Ok(write(&body.done()))
}

/// What `--rows` was asked for.
pub(super) struct Ask {
    pub file: String,
    pub mz: Option<String>,
    pub rt: Option<String>,
    pub csv: bool,
}

/// The `rowfilter/1` answer for the table, or its header and the kept lines as they are in the file (`--format csv`); the bool says that a condition was not finished.
pub(super) fn answer(typed: &str, ask: &Ask) -> Result<(String, bool)> {
    let bad = |why: String| {
        Error::new("err.cli.file")
            .with("path", &ask.file)
            .with("message", why)
    };
    let raw = crate::argv::read_input(&ask.file).map_err(|e| bad(e.to_string()))?;
    let raw = String::from_utf8(raw).map_err(|e| bad(e.to_string()))?;
    let s = sheet(&raw).ok_or_else(|| bad("the table is empty".to_string()))?;
    let doc =
        mzlab_core::textread::route(&request(typed, &s, ask.mz.as_deref(), ask.rt.as_deref())?)?;
    let v = mzlab_core::json::parse(doc.as_bytes())?;
    let unfinished = v.get("error").is_some();
    if !ask.csv {
        return Ok((format!("{doc}\n"), unfinished));
    }
    let keep = v.get("keep").map_or(&[][..], Value::arr);
    let mut out = format!("{}\n", s.lines[0]);
    for l in keep
        .iter()
        .filter_map(|k| s.lines.get(k.f64()? as usize + 1))
    {
        out += l;
        out.push('\n');
    }
    Ok((out, unfinished))
}
