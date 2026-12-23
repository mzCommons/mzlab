//! Which transitions belong to one compound, from the names the acquisition method gives them. Two compounds can share a Q1 (isomers, or two ions of
//! close mass at unit resolution): a ratio between their transitions is not an ion ratio.

/// The word that ends a transition's name when it says which transition it is, not which compound: `quant`, `qual`, `light`, `heavy`, or a short one
/// (`q`, `t2`, `conf`, `174.1`, `+2y10`).
fn is_mark(w: &str) -> bool {
    w.len() <= 3
        || (w.len() <= 7 && w.bytes().any(|b| b.is_ascii_digit()))
        || ["quant", "qual", "conf", "light", "heavy"]
            .iter()
            .any(|m| w.starts_with(m))
}

/// `name` in lower case without the marks at its end; the first word always stays.
fn stem(name: &str) -> String {
    let mut s = name.trim().to_lowercase();
    // a mark typed with no blank before it (`acid d7confirm`)
    if let Some(head) = s.strip_suffix("confirm").filter(|h| !h.is_empty()) {
        s.truncate(head.len());
    }
    while let Some((head, w)) = s.rsplit_once([' ', '.', '_', '-', '/', '@', '#', ':', '(', ')']) {
        if head.is_empty() || !is_mark(w) {
            break;
        }
        s.truncate(head.len());
    }
    // the blanks inside a name are typed as they come (`acetone phosphate`, `acetonephosphate`)
    s.retain(|c| !c.is_whitespace());
    s
}

/// Whether a name says no compound: empty, only numbers (`253>180`), `quant...`, `qual...`, or a count (`T1`, `MRM 3`).
pub(super) fn unsaid(name: &str) -> bool {
    let n = name.trim().to_lowercase();
    let word = n.trim_end_matches(|c: char| !c.is_alphabetic());
    !n.contains(char::is_alphabetic)
        || n.starts_with("quant")
        || n.starts_with("qual")
        || ["t", "q", "tr", "ch", "ion", "mrm", "srm", "transition"].contains(&word)
}

/// Whether two transitions of one Q1 can be of one compound: `true` unless both names say a compound and the two differ. The names decide only when they
/// are clear; a doubt keeps the pair.
pub fn same_compound(a: &str, b: &str) -> bool {
    unsaid(a) || unsaid(b) || stem(a) == stem(b)
}

#[cfg(test)]
mod tests {
    use super::same_compound;

    #[test]
    fn marks_of_a_transition_do_not_make_a_second_compound() {
        for (a, b) in [
            ("Quant", "Qual"),
            ("quant 1", "Alphazine"),
            ("", "Alphazine"),
            ("253>180", "253>152"),
            ("T1", "T2"),
            ("Alphazine", "alphazine"),
            ("Alphazine 1", "Alphazine 2"),
            ("Alphazine_Q", "Alphazine_q"),
            ("Alphazine quantifier", "Alphazine qualifier"),
            ("Alphazine", "Alphazine confirm"),
            ("Alphazine acid d7", "Alphazine acid d7confirm"),
            ("alpha zine", "alphazine confirm"),
            ("Alphazine 174.1", "Alphazine 104"),
            ("100-20-3 q", "100-20-3 Q"),
            ("prot1.PEPTIDEK.+2y5.light", "prot1.PEPTIDEK.+2y10.light"),
        ] {
            assert!(same_compound(a, b) && same_compound(b, a), "{a} {b}");
        }
    }

    #[test]
    fn two_names_are_two_compounds() {
        for (a, b) in [
            ("Leu", "Ile"),
            ("Alphazine", "Betazine"),
            ("Alphazine q", "Betazine q"),
            ("8-HETE", "9-HETE"),
        ] {
            assert!(!same_compound(a, b) && !same_compound(b, a), "{a} {b}");
        }
    }
}
