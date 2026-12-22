//! What a command said beside its answer (`said.rs`): the `warning:`, `note:` and `hint:` lines, sent as a second text block. An answer without them
//! has one block, and so has a failure, whose `error/1` holds its hint.

use super::Share;

const LINES: usize = 20;
const LINE_CAP: usize = 600;

/// The lines at the sharing level. They name files and carry their numbers, so `none` gets only how many there are; the other levels get them
/// capped, the first `LINES`.
pub(crate) fn shown(share: Share, lines: &[String]) -> Option<String> {
    if lines.is_empty() {
        return None;
    }
    if share == Share::None {
        return Some(format!(
            "{} warnings, notes or hints not shown at this sharing level",
            lines.len()
        ));
    }
    let mut out: Vec<String> = lines
        .iter()
        .take(LINES)
        .map(|l| match l.char_indices().nth(LINE_CAP) {
            Some((end, _)) => format!("{}…", &l[..end]),
            None => l.clone(),
        })
        .collect();
    if lines.len() > LINES {
        out.push(format!("… and {} more", lines.len() - LINES));
    }
    Some(out.join("\n"))
}
