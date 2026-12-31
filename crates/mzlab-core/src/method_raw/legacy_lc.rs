//! The column of an LC that the Xcalibur method describes as text (an Accela or Surveyor pump: `Pump 1 settings:`, `Comment:`, `Pump 1 gradient table:`).
//! The operator types the comment, so it is passed on as it stands: the Flow dialog shows it and Auto reads the phase from it only when the name is clear.

use crate::method::{obj, text, V};

/// The longest column text taken (a comment can hold a paragraph; the name of a column never does).
const MAX: usize = 400;

/// Where the text comes from, as the `sources` of the LC view say it.
const AT: &str = "Xcalibur LC method: the Comment of the pump settings";

/// The first non-empty `Comment:` of a `Pump N settings:` section, in the text blocks of the method.
pub(super) fn column(blocks: &[String]) -> Option<String> {
    blocks.iter().find_map(|b| column_of(b))
}

fn column_of(block: &str) -> Option<String> {
    let mut in_pump = false;
    for line in block.lines() {
        let l = line.trim();
        if l.ends_with(" settings:") {
            in_pump = l.starts_with("Pump");
        } else if in_pump && let Some(v) = l.strip_prefix("Comment:") {
            let v = written(v);
            if !v.is_empty() {
                return Some(v);
            }
        }
    }
    None
}

/// The text with its blanks collapsed and no control characters, cut at `MAX`.
fn written(v: &str) -> String {
    let one: Vec<&str> = v
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|w| !w.is_empty())
        .collect();
    one.join(" ").chars().take(MAX).collect()
}

/// The LC section `lc` (`None`: the method has no pump program) with the column text and where it was read; without a column, `lc` as it is.
pub(super) fn with_column(lc: Option<V>, column: Option<String>) -> Option<V> {
    let Some(c) = column else {
        return lc;
    };
    let at = obj(vec![("kind", text("read")), ("at", text(AT))]);
    match lc {
        Some(V::Obj(mut f)) => {
            f.push(("column", V::s(c)));
            match f.iter_mut().find(|(k, _)| *k == "sources") {
                Some((_, V::Obj(s))) => s.extend(at.map(|a| ("column", a))),
                _ => f.extend(
                    obj(vec![("sources", obj(vec![("column", at)]))]).map(|s| ("sources", s)),
                ),
            }
            Some(V::Obj(f))
        }
        other => other.or_else(|| {
            obj(vec![
                ("column", Some(V::s(c))),
                ("sources", obj(vec![("column", at)])),
            ])
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "Instrument:                   Accela 1250 Pump\r\n\r\nPump 1 settings:\r\n\r\nName:                         Pump 1\r\nComment:                      Example C18 column,  2.1x100 mm, 1.8 um \r\nSolvent A:                    \r\n\r\nPump 1 gradient table:\r\n";

    /// The comment of the pump is the column text, with its blanks collapsed.
    #[test]
    fn the_comment_of_the_pump_is_the_column_text() {
        assert_eq!(
            column(&[TEXT.to_string()]).as_deref(),
            Some("Example C18 column, 2.1x100 mm, 1.8 um")
        );
    }

    /// An empty comment, a comment of another device and a text without pump settings give nothing.
    #[test]
    fn an_empty_comment_or_another_device_gives_none() {
        let empty = TEXT.replace("Example C18 column,  2.1x100 mm, 1.8 um ", "");
        assert_eq!(column(&[empty]), None);
        let other = TEXT.replace("Pump 1 settings:", "Autosampler settings:");
        assert_eq!(column(&[other]), None);
        assert_eq!(column(&["Comment: x".to_string()]), None);
    }

    /// The column text and its source join an LC section that exists, and make one when the method has none.
    #[test]
    fn the_column_joins_the_lc_section_or_makes_one() {
        let lc = obj(vec![
            ("flow_mL_min", Some(V::Num(0.3))),
            (
                "sources",
                obj(vec![("flow", obj(vec![("kind", text("read"))]))]),
            ),
        ]);
        let json = with_column(lc, Some("A column".into())).unwrap().json();
        assert!(json.contains(r#""column":"A column""#), "{json}");
        assert!(json.contains(r#""flow":{"kind":"read"}"#), "{json}");
        assert!(
            json.contains(r#""column":{"kind":"read","at":"Xcalibur LC method"#),
            "{json}"
        );
        let made = with_column(None, Some("A column".into())).unwrap().json();
        assert!(made.contains(r#""column":"A column""#) && made.contains(r#""sources""#));
        assert!(with_column(None, None).is_none());
    }
}
