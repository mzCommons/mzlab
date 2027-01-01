//! Whether a run is electron ionisation (GC-MS): the one rule, for `api/fileinfo` and `mzlab-cli lib default`; the page reads the filters by the same word (amdis-azione.js). A scan filter with the word EI says it
//! (`EI Scan`, `EI SIM 91.0`, Thermo `+ c EI Full ms`), or the source of the mzML header, for a file whose scans carry no filter (MSConvert of a GC run).

/// A scan filter names electron ionisation: EI as a word of its own (not `EIC`, not `ESI`).
pub fn in_filter(filter: &str) -> bool {
    filter
        .split_ascii_whitespace()
        .any(|w| w.eq_ignore_ascii_case("ei"))
}

/// The ion source the header of a run names among its components: "EI", "CI", "ESI", "APCI", "APPI", "MALDI" or "FAB"; `None` when it names none
/// or more than one. The page labels the polarity with it, so nothing says ESI about a file that does not.
pub fn source_of(components: &[String]) -> Option<&'static str> {
    // the longer names first: "chemical ionization" is part of "atmospheric pressure chemical ionization"
    const NAMES: [(&str, &str); 8] = [
        ("atmospheric pressure chemical ionization", "APCI"),
        ("chemical ionization", "CI"),
        ("electrospray", "ESI"),
        ("photoionization", "APPI"),
        ("electron ionization", "EI"),
        ("electron impact", "EI"),
        ("matrix-assisted laser desorption", "MALDI"),
        ("fast atom bombardment", "FAB"),
    ];
    let mut named = components.iter().filter_map(|c| {
        let c = c.to_ascii_lowercase();
        NAMES.iter().find(|n| c.contains(n.0)).map(|n| n.1)
    });
    let first = named.next()?;
    named.all(|s| s == first).then_some(first)
}

/// The names of the instrument components (`Metadata::components`) hold an electron ionisation source: cvParam MS:1000389, or the older wording of ANDI.
pub fn in_components(components: &[String]) -> bool {
    components.iter().any(|c| {
        let c = c.to_ascii_lowercase();
        c.contains("electron ionization") || c.contains("electron impact")
    })
}

#[cfg(test)]
mod tests {
    use super::{in_components, in_filter, source_of};

    #[test]
    fn the_source_is_the_one_the_components_name() {
        let s = |l: &[&str]| source_of(&l.iter().map(|x| x.to_string()).collect::<Vec<_>>());
        assert_eq!(
            s(&["atmospheric pressure chemical ionization", "quadrupole"]),
            Some("APCI")
        );
        assert_eq!(s(&["Chemical Ionization"]), Some("CI"));
        assert_eq!(
            s(&["nanoelectrospray", "electrospray ionization"]),
            Some("ESI")
        );
        assert_eq!(s(&["electron ionization", "electron impact"]), Some("EI"));
        assert_eq!(
            s(&[
                "electrospray ionization",
                "atmospheric pressure chemical ionization"
            ]),
            None
        );
        assert_eq!(s(&["orbitrap"]), None);
    }

    #[test]
    fn ei_is_a_word_of_the_filter() {
        for f in [
            "EI Scan",
            "EI SIM 91.0,120.0",
            "+ c EI Full ms [50.00-450.00]",
            "ei",
        ] {
            assert!(in_filter(f), "{f}");
        }
        for f in [
            "",
            "Scan",
            "EIC 91.0",
            "+ p ESI Full ms [50.00-450.00]",
            "+ c APCI Q1MS",
            "SIM",
        ] {
            assert!(!in_filter(f), "{f}");
        }
    }

    #[test]
    fn the_source_of_the_header_is_read() {
        let c = |l: &[&str]| in_components(&l.iter().map(|x| x.to_string()).collect::<Vec<_>>());
        assert!(c(&[
            "electron ionization",
            "quadrupole",
            "electron multiplier"
        ]));
        assert!(
            !c(&[
                "electrospray ionization",
                "quadrupole",
                "electron multiplier"
            ]) && !c(&[])
        );
    }
}
