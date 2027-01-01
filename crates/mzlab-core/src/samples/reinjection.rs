//! What each injection is to its sample: a re-injection of a vial is not a replicate, but it stands for the sample when the first injection is not
//! among the files (left out of the table, damaged). One rule for the design, the comparisons and the PCA.

/// An injection of a list of files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Injection {
    /// The one injection that counts for its sample.
    Own,
    /// Another injection of the sample of this file.
    Again(usize),
    /// Flagged as a re-injection, with no sample ID to say of what.
    Untied,
}

/// The sample ID that says of what a file is an injection: a re-injection read from a name keeps its `-R` in the ID (`sample_id::read`), so it is
/// taken off; any other ID is as written.
pub fn vial(id: &str, reinjection: bool) -> &str {
    let mark = id.len().checked_sub(2).and_then(|at| id.get(at..));
    match mark {
        Some("-R" | "_R" | "-r" | "_r") if reinjection && id.len() > 2 => &id[..id.len() - 2],
        _ => id,
    }
}

/// The injections of files given as `(re-injection flag, sample)`; the sample is `None` without a sample ID. The first injection counts for the
/// sample; without it the first re-injection does.
pub fn injections<K: PartialEq>(files: &[(bool, Option<K>)]) -> Vec<Injection> {
    files
        .iter()
        .enumerate()
        .map(|(i, (again, key))| {
            if !again {
                return Injection::Own;
            }
            if key.is_none() {
                return Injection::Untied;
            }
            let at = |flag: bool| files.iter().position(|(a, k)| *a == flag && k == key);
            match at(false).or_else(|| at(true)) {
                Some(b) if b != i => Injection::Again(b),
                _ => Injection::Own,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reinjection_counts_only_without_its_first_injection() {
        let files = [
            (true, Some("a")),
            (false, Some("a")),
            (true, Some("b")),
            (true, Some("b")),
            (true, None),
            (false, None),
        ];
        assert_eq!(
            injections(&files),
            [
                Injection::Again(1),
                Injection::Own,
                Injection::Own,
                Injection::Again(2),
                Injection::Untied,
                Injection::Own,
            ]
        );
    }

    #[test]
    fn the_mark_of_a_name_is_not_part_of_the_vial() {
        assert_eq!(vial("S1-R", true), "S1");
        assert_eq!(vial("S1_r", true), "S1");
        // only a file flagged as a re-injection; any other ID is as written
        assert_eq!(vial("S1-R", false), "S1-R");
        assert_eq!(vial("S1", true), "S1");
        assert_eq!(vial("-R", true), "-R");
    }
}
