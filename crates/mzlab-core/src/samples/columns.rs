//! The parts of `samples/1` that `samples/1` does not have: free typed columns (`Column`, `Cell`), the document that carries them
//! (`Table`) and what the file says about itself (`FileData`). Used by `json3`, `csv`, `model` and `validate3`.

use super::Sample;

/// The value of a free column.
#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    Text(String),
    Number(f64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnType {
    Text,
    Number,
    Category,
    /// An ISO 8601 date, or date and time.
    Date,
}

impl ColumnType {
    pub fn name(self) -> &'static str {
        match self {
            ColumnType::Text => "text",
            ColumnType::Number => "number",
            ColumnType::Category => "category",
            ColumnType::Date => "date",
        }
    }

    pub fn from_name(s: &str) -> Option<Self> {
        Some(match s {
            "text" => ColumnType::Text,
            "number" => ColumnType::Number,
            "category" => ColumnType::Category,
            "date" => ColumnType::Date,
            _ => return None,
        })
    }
}

/// A free column: name, type, the unit its values are in, the allowed values of a category and whether every file must have a value.
#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    pub name: String,
    pub kind: ColumnType,
    pub unit: Option<String>,
    pub values: Option<Vec<String>>,
    pub required: bool,
}

impl Column {
    pub fn new(name: &str, kind: ColumnType) -> Self {
        Column {
            name: name.to_string(),
            kind,
            unit: None,
            values: None,
            required: false,
        }
    }

    /// Whether `c` is a value this column accepts (a number for a number, a listed text for a category when the list is given).
    pub fn accepts(&self, c: &Cell) -> bool {
        match (self.kind, c) {
            (ColumnType::Number, Cell::Number(_)) | (ColumnType::Text, Cell::Text(_)) => true,
            (ColumnType::Date, Cell::Text(t)) => is_date(t),
            (ColumnType::Category, Cell::Text(t)) => {
                self.values.as_ref().is_none_or(|v| v.contains(t))
            }
            _ => false,
        }
    }
}

/// `YYYY-MM-DD`, optionally `THH:MM`, `:SS` and `Z` or `+HH:MM`: a date as written, never guessed from day/month order.
fn is_date(text: &str) -> bool {
    let b = text.as_bytes();
    let digits = |at: usize, max: u32, min: u32| {
        let pair = b.get(at..at + 2)?;
        let v = pair.iter().try_fold(0u32, |v, c| {
            c.is_ascii_digit().then(|| v * 10 + u32::from(c - b'0'))
        })?;
        (min..=max).contains(&v).then_some(v)
    };
    let mark = |at: usize, c: u8| b.get(at) == Some(&c);
    let day = || {
        let year = digits(0, 99, 0)? * 100 + digits(2, 99, 0)?;
        let month = digits(5, 12, 1)?;
        let leap =
            year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
        let days = match month {
            2 => 28 + u32::from(leap),
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        };
        (mark(4, b'-') && mark(7, b'-')).then_some(())?;
        digits(8, days, 1)
    };
    if day().is_none() {
        return false;
    }
    if b.len() == 10 {
        return true;
    }
    if !(mark(10, b'T')
        && digits(11, 23, 0).is_some()
        && mark(13, b':')
        && digits(14, 59, 0).is_some())
    {
        return false;
    }
    let mut at = 16;
    if mark(at, b':') {
        if digits(at + 1, 59, 0).is_none() {
            return false;
        }
        at += 3;
    }
    match b.get(at..) {
        Some([] | [b'Z']) => true,
        Some([b'+' | b'-', _, _, b':', _, _]) => {
            digits(at + 1, 23, 0).is_some() && digits(at + 4, 59, 0).is_some()
        }
        _ => false,
    }
}

/// What a file says about itself (`from_file`): the user never edits it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FileData {
    pub instrument: String,
    pub method: String,
    pub mz: Option<(f64, f64)>,
    pub rt: Option<(f64, f64)>,
    pub scans: Option<u32>,
    /// True when the scans of the file have both polarities (the polarity of the sample is then not one of them).
    pub polarity_mixed: bool,
}

/// A `samples/1` document: the files and the declared free columns.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Table {
    pub samples: Vec<Sample>,
    pub columns: Vec<Column>,
}

impl Table {
    pub fn column(&self, name: &str) -> Option<&Column> {
        self.columns.iter().find(|c| c.name == name)
    }
}

impl Sample {
    /// The free value of `name`, if the file has one.
    pub fn extra_of(&self, name: &str) -> Option<&Cell> {
        self.extra.iter().find(|(k, _)| k == name).map(|(_, v)| v)
    }

    /// Sets (or replaces) a free value, keeping `extra` sorted by name.
    pub fn set_extra(&mut self, name: &str, v: Cell) {
        super::marks::remove(&mut self.missing, name);
        match self.extra.binary_search_by(|(k, _)| k.as_str().cmp(name)) {
            Ok(i) => self.extra[i].1 = v,
            Err(i) => self.extra.insert(i, (name.to_string(), v)),
        }
    }
}

/// A free column read without a declared type: a number when every value is one written the way a number is written here.
pub(super) fn infer(values: &[Option<&str>]) -> ColumnType {
    let filled: Vec<&str> = values
        .iter()
        .flatten()
        .copied()
        .filter(|v| !v.is_empty() && !super::marks::is_missing(v))
        .collect();
    let canon = |v: &&str| {
        v.parse::<f64>()
            .is_ok_and(|x| x.is_finite() && format!("{x}") == **v)
    };
    if !filled.is_empty() && filled.iter().all(canon) {
        ColumnType::Number
    } else {
        ColumnType::Text
    }
}
