//! V2000 molfile text for the Draw editor: the lines of one property (`M  CHG`, `M  ISO`, `M  RAD`...) joined into one. The V2000 format allows
//! 8 entries on a line, so a molecule with nine charged atoms, or a fully labelled standard (13C16 palmitic acid, a d31 fatty acid) writes several
//! lines of the same tag. Ketcher reads only the first line of each tag and drops the rest without a word, so the formula, the mass and the
//! exported file lose labels and charges. One longer line is read whole by Ketcher; every other reader takes the several lines and the one
//! long line alike, but the joined text is for the editor only: it is never saved. Part of `structure_file.rs` (`open/1`).

/// The tags whose lines Ketcher reads once only: charge, isotope, radical, ring bond count, unsaturation, attachment point.
const TAGS: [&str; 6] = ["CHG", "ISO", "RAD", "RBC", "UNS", "APO"];
/// Characters of one entry after the count: a space and three digits, twice.
const ENTRY: usize = 8;

/// One line of a property: where it is, its entries and the end of the line.
struct Piece<'a> {
    index: usize,
    count: usize,
    entries: &'a str,
}

/// The text with every property that has several lines in a V2000 record written on one. Records are told apart by their counts line (the fourth
/// line, with `V2000`), so a V3000 record, a CDXML text and anything else come back as they are; an SDF is done record by record. A line whose
/// entries do not add up to its count is left alone, with its tag. Line ends are kept.
pub(super) fn join_property_lines(text: &str) -> String {
    if !text.contains("V2000") || !text.contains("\nM  ") {
        return text.to_string();
    }
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let mut drop = vec![false; lines.len()];
    let mut put: Vec<Option<String>> = vec![None; lines.len()];
    let mut start = 0;
    while start < lines.len() {
        let mut end = start;
        while end < lines.len() && !lines[end].trim_end().starts_with("$$$$") {
            end += 1;
        }
        if lines.get(start + 3).is_some_and(|l| l.contains("V2000")) {
            join_record(&lines, start + 4, end, &mut drop, &mut put);
        }
        start = end + 1;
    }
    if !drop.iter().any(|d| *d) {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    for (i, l) in lines.iter().enumerate() {
        match (&put[i], drop[i]) {
            (Some(p), _) => out.push_str(p),
            (None, false) => out.push_str(l),
            (None, true) => {}
        }
    }
    out
}

/// The joining inside one record: the property block runs from the line after the bonds to `M  END`.
fn join_record(
    lines: &[&str],
    from: usize,
    end: usize,
    drop: &mut [bool],
    put: &mut [Option<String>],
) {
    let stop = (from..end)
        .find(|&i| lines[i].starts_with("M  END"))
        .unwrap_or(end);
    for tag in TAGS {
        let head = format!("M  {tag}");
        let pieces: Vec<Piece> = (from..stop)
            .filter(|&i| lines[i].starts_with(&head))
            .map(|i| piece(i, lines[i]))
            .collect::<Option<_>>()
            .unwrap_or_default();
        let total: usize = pieces.iter().map(|p| p.count).sum();
        if pieces.len() < 2 || total > 999 {
            continue;
        }
        let ending = if lines[pieces[0].index].ends_with("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        let mut line = format!("{head}{total:>3}");
        for p in &pieces {
            line.push_str(p.entries);
        }
        line.push_str(ending);
        put[pieces[0].index] = Some(line);
        for p in &pieces[1..] {
            drop[p.index] = true;
        }
    }
}

/// The count and the entries of a property line; `None` when the line does not say what it holds.
fn piece(index: usize, line: &str) -> Option<Piece<'_>> {
    let body = line.trim_end_matches(['\r', '\n']);
    let count: usize = body.get(6..9)?.trim().parse().ok()?;
    let entries = body.get(9..)?.trim_end();
    (count > 0 && entries.len() == count * ENTRY).then_some(Piece {
        index,
        count,
        entries,
    })
}
