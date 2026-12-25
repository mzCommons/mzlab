//! Cells and the `.xlsx` workbook they make: numbers stay numbers, texts are inline strings and a header row can be bold. The parts are the
//! ones `mzlab/web/xlsx.js` writes for the page's tables, stored (not compressed) by `zip::zip_stored` with a fixed date, so the site, the app
//! and the CLI write the same bytes. `isofit_xlsx` and the methods workbook of a Flow run both call `workbook`.

use crate::json::{round, Out};

/// One cell. `Word` is a fixed text written as it is (a stick name, `yes`); `Text` comes from the caller (formula, adduct, label) and is
/// always quoted in the CSV (it may hold a comma or a quote; one rule is less code than a test).
#[derive(Clone, Debug)]
pub enum Cell {
    Empty,
    Num(f64),
    Word(String),
    Text(String),
}

/// A number rounded to `dec` decimals, empty when there is none. Out of line: one copy in the `.wasm`.
#[inline(never)]
pub fn num(v: Option<f64>, dec: usize) -> Cell {
    match v {
        Some(x) if dec == usize::MAX => Cell::Num(x),
        Some(x) => Cell::Num(round(x, dec)),
        None => Cell::Empty,
    }
}

pub fn word(s: &str) -> Cell {
    Cell::Word(s.to_string())
}

pub fn text(s: &str) -> Cell {
    Cell::Text(s.to_string())
}

/// One sheet of a workbook: its name, its rows and whether the first row is the bold header.
#[derive(Debug, Clone)]
pub struct Sheet {
    pub name: String,
    pub rows: Vec<Vec<Cell>>,
    pub bold_first: bool,
}

impl Sheet {
    /// A sheet with a bold header row.
    pub fn new(name: &str, rows: Vec<Vec<Cell>>) -> Sheet {
        Sheet {
            name: name.to_string(),
            rows,
            bold_first: true,
        }
    }

    /// A sheet whose first row is a row like the others.
    pub fn plain(name: &str, rows: Vec<Vec<Cell>>) -> Sheet {
        Sheet {
            name: name.to_string(),
            rows,
            bold_first: false,
        }
    }
}

const H: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const SM: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const PR: &str = "http://schemas.openxmlformats.org/package/2006/relationships";

/// The most UTF-16 units Excel reads in a cell: with one more it calls the whole file damaged.
const CELL_MAX: usize = 32_767;
/// The end of a text that was longer: a reader sees that the cell is not all of it.
const CUT: &str = "... (cut)";

/// A text as XML: without the control characters XML 1.0 has no way to write, and cut at `CELL_MAX`.
#[inline(never)]
fn esc(s: &str) -> String {
    let long = s.encode_utf16().count() > CELL_MAX;
    let (mut o, mut room) = (String::new(), CELL_MAX - CUT.len());
    for c in s.chars() {
        if long {
            match room.checked_sub(c.len_utf16()) {
                Some(left) => room = left,
                None => break,
            }
        }
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\t' | '\n' | '\r' => o.push(c),
            '\0'..='\x1f' | '\u{fffe}' | '\u{ffff}' => {}
            _ => o.push(c),
        }
    }
    if long {
        o.push_str(CUT);
    }
    o
}

/// The column letters of a 0-based index (A..Z, AA..).
fn col(mut i: usize) -> String {
    let mut s = Vec::new();
    loop {
        s.push(b'A' + (i % 26) as u8);
        if i < 26 {
            break;
        }
        i = i / 26 - 1;
    }
    s.reverse();
    String::from_utf8(s).unwrap_or_default()
}

#[inline(never)]
fn sheet_xml(rows: &[Vec<Cell>], bold_first: bool) -> String {
    let mut o = [H, "<worksheet xmlns=\"", SM, "\"><sheetData>"].concat();
    for (r, row) in rows.iter().enumerate() {
        let n = (r + 1).to_string();
        o += &["<row r=\"", &n, "\">"].concat();
        let style = if bold_first && r == 0 { " s=\"1\"" } else { "" };
        for (c, cell) in row.iter().enumerate() {
            let at = [col(c), n.clone()].concat();
            match cell {
                Cell::Empty => {}
                Cell::Num(x) => {
                    let mut t = Out::default();
                    t.num(*x);
                    o += &["<c r=\"", &at, "\"", style, "><v>", &t.0, "</v></c>"].concat();
                }
                Cell::Word(s) | Cell::Text(s) => {
                    let v = esc(s);
                    o += &[
                        "<c r=\"",
                        &at,
                        "\"",
                        style,
                        " t=\"inlineStr\"><is><t xml:space=\"preserve\">",
                        &v,
                        "</t></is></c>",
                    ]
                    .concat();
                }
            }
        }
        o += "</row>";
    }
    o + "</sheetData></worksheet>"
}

const STYLES: &str = "<styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><fonts count=\"2\"><font><sz val=\"11\"/><name val=\"Calibri\"/></font><font><b/><sz val=\"11\"/><name val=\"Calibri\"/></font></fonts><fills count=\"2\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill></fills><borders count=\"1\"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs><cellXfs count=\"2\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/><xf numFmtId=\"0\" fontId=\"1\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyFont=\"1\"/></cellXfs><cellStyles count=\"1\"><cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/></cellStyles></styleSheet>";

/// The three parts that name the sheets: `[Content_Types].xml`, `xl/workbook.xml` and the relationships of the workbook, in this order.
fn named_parts(sheets: &[Sheet]) -> (String, String, String) {
    let mut types = [
        H,
        "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/><Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/>",
    ]
    .concat();
    let mut book = [
        H,
        "<workbook xmlns=\"",
        SM,
        "\" xmlns:r=\"",
        R,
        "\"><sheets>",
    ]
    .concat();
    let mut brels = [H, "<Relationships xmlns=\"", PR, "\">"].concat();
    for (i, s) in sheets.iter().enumerate() {
        let k = (i + 1).to_string();
        types += &[
            "<Override PartName=\"/xl/worksheets/sheet",
            &k,
            ".xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>",
        ]
        .concat();
        book += &[
            "<sheet name=\"",
            &esc(&s.name),
            "\" sheetId=\"",
            &k,
            "\" r:id=\"rId",
            &k,
            "\"/>",
        ]
        .concat();
        brels += &[
            "<Relationship Id=\"rId",
            &k,
            "\" Type=\"",
            R,
            "/worksheet\" Target=\"worksheets/sheet",
            &k,
            ".xml\"/>",
        ]
        .concat();
    }
    types += "</Types>";
    book += "</sheets></workbook>";
    brels += &[
        "<Relationship Id=\"rId",
        &(sheets.len() + 1).to_string(),
        "\" Type=\"",
        R,
        "/styles\" Target=\"styles.xml\"/></Relationships>",
    ]
    .concat();
    (types, book, brels)
}

/// The workbook of `sheets`, in their order. An empty list gives no bytes.
pub fn workbook(sheets: &[Sheet]) -> Vec<u8> {
    if sheets.is_empty() {
        return Vec::new();
    }
    let (types, book, brels) = named_parts(sheets);
    let rels = [
        H,
        "<Relationships xmlns=\"",
        PR,
        "\"><Relationship Id=\"rId1\" Type=\"",
        R,
        "/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>",
    ]
    .concat();
    let styles = [H, STYLES].concat();
    let pages: Vec<(String, String)> = sheets
        .iter()
        .enumerate()
        .map(|(i, s)| {
            (
                format!("xl/worksheets/sheet{}.xml", i + 1),
                sheet_xml(&s.rows, s.bold_first),
            )
        })
        .collect();
    let mut files: Vec<(&str, &[u8])> = vec![
        ("[Content_Types].xml", types.as_bytes()),
        ("_rels/.rels", rels.as_bytes()),
        ("xl/workbook.xml", book.as_bytes()),
        ("xl/_rels/workbook.xml.rels", brels.as_bytes()),
        ("xl/styles.xml", styles.as_bytes()),
    ];
    files.extend(pages.iter().map(|(n, x)| (n.as_str(), x.as_bytes())));
    // small text parts never reach the limits of the plain zip format
    crate::zip::zip_stored(&files).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_always_valid_xml() {
        assert_eq!(
            esc("a\u{b}b\u{1}<\"&\">\tc\nd\u{ffff}é"),
            "ab&lt;&quot;&amp;&quot;&gt;\tc\ndé"
        );
    }

    #[test]
    fn a_text_longer_than_a_cell_is_cut_and_says_so() {
        let full = "b".repeat(CELL_MAX);
        assert_eq!(esc(&full), full);
        let cut = esc(&(full + "b"));
        assert_eq!(cut.len(), CELL_MAX);
        assert!(cut.ends_with("b... (cut)"));
        // two UTF-16 units each: never a half of one
        let wide = esc(&"\u{1f9ea}".repeat(CELL_MAX));
        assert_eq!(wide.encode_utf16().count(), CELL_MAX);
    }
}
