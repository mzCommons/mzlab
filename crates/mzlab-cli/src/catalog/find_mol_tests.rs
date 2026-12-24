//! `commands --find` for the compound list (`mol find`): the words of a person who looks for a pesticide or a drug by name reach the command; the same for the
//! BioTransformer files (`mol biot`).

use super::{search, words};

#[test]
fn a_compound_lookup_is_found_from_the_task() {
    for q in [
        "is this pesticide in the built-in compound list",
        "look up a compound by name or synonym",
        "which formula and exact mass has a herbicide",
    ] {
        let got: Vec<String> = search(&words(q))
            .into_iter()
            .take(3)
            .map(|(it, _, _)| it.name)
            .collect();
        assert!(
            got.iter().any(|g| g == "mol find"),
            "{q:?}: mol find not in {got:?}"
        );
    }
}

#[test]
fn the_compounds_a_lab_added_are_found_from_the_task() {
    for q in [
        "search my own compounds together with the built-in list",
        "find a molecule the user added and see its origin level",
    ] {
        let got: Vec<String> = search(&words(q))
            .into_iter()
            .take(3)
            .map(|(it, _, _)| it.name)
            .collect();
        assert!(
            got.iter().any(|g| g == "mol find"),
            "{q:?}: mol find not in {got:?}"
        );
    }
}

#[test]
fn the_biotransformer_files_are_found_from_the_task() {
    for q in [
        "write the input file of BioTransformer for the parent",
        "read the BioTransformer output as hypotheses with provenance",
        "import predicted metabolites with enzyme and reaction",
    ] {
        let got: Vec<String> = search(&words(q))
            .into_iter()
            .take(3)
            .map(|(it, _, _)| it.name)
            .collect();
        assert!(
            got.iter().any(|g| g == "mol biot"),
            "{q:?}: mol biot not in {got:?}"
        );
    }
}

#[test]
fn a_pasted_inchi_text_is_found_from_the_task() {
    for (q, want) in [
        ("draw the structure of a pasted inchi string", "mol draw"),
        ("parent compound card from an inchi text", "mol parent"),
        (
            "parent compound card from a .sdf structure file",
            "mol parent",
        ),
    ] {
        let got: Vec<String> = search(&words(q))
            .into_iter()
            .take(3)
            .map(|(it, _, _)| it.name)
            .collect();
        assert!(
            got.iter().any(|g| g == want),
            "{q:?}: {want} not in {got:?}"
        );
    }
}

#[test]
fn a_reference_ms2_in_a_vendor_file_is_found_from_the_task() {
    for q in [
        "check the reference ms2 scan of the parent card in a wiff file",
        "parent reference spectrum recorded in a thermo raw file",
    ] {
        let got: Vec<String> = search(&words(q))
            .into_iter()
            .take(3)
            .map(|(it, _, _)| it.name)
            .collect();
        assert!(
            got.iter().any(|g| g == "mol parent-ms2"),
            "{q:?}: mol parent-ms2 not in {got:?}"
        );
    }
}
