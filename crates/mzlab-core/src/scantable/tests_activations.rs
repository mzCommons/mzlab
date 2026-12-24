//! The dissociation methods the writer can write are the ones the scan table reads back.

use crate::activations::ACTIVATIONS;

/// The dissociation method of the first precursor of a spectrum header.
fn act(xml: &str) -> Option<&'static str> {
    crate::spechead::parse(xml, &Default::default())?
        .precursors
        .first()?
        .method()
}

fn wrapped(activation: &str) -> String {
    format!("<spectrum id=\"s\"><precursorList><precursor>{activation}</precursor></precursorList>")
}

#[cfg(feature = "precursori")]
#[test]
fn every_activation_the_writer_writes_is_named_back_by_the_reader() {
    use crate::mzml::Spectrum;
    use crate::mzmlwrite::{activation_from_name, spectrum_head, Precursore, SpectrumExtra};
    for (name, acc, term) in ACTIVATIONS {
        let p = Precursore {
            selected_mz: Some(300.25),
            activation: vec![(acc.into(), term.into())],
            ..Default::default()
        };
        assert_eq!(activation_from_name(name), Some((acc, term)));
        assert_eq!(
            activation_from_name(&name.to_lowercase()),
            Some((acc, term))
        );
        let sp = Spectrum {
            level: 2,
            mz: vec![100.0],
            intensity: vec![1.0],
            ..Default::default()
        };
        let xml = spectrum_head(
            0,
            &sp,
            &SpectrumExtra {
                precursors: vec![p],
                ..Default::default()
            },
        );
        assert_eq!(act(&xml), Some(name), "{name}");
    }
}

#[test]
fn an_accession_that_only_starts_like_a_term_is_not_that_term() {
    let e = "<activation><cvParam cvRef=\"MS\" accession=\"MS:10001360\" name=\"x\" value=\"\"/><cvParam cvRef=\"MS\" accession=\"MS:1000598\" name=\"electron transfer dissociation\" value=\"\"/></activation>";
    assert_eq!(act(&wrapped(e)), Some("ETD"));
    assert_eq!(
        act(&wrapped(
            "<activation><cvParam accession=\"MS:1000136\" value=\"\"/></activation>"
        )),
        Some("SID")
    );
    assert_eq!(act(&wrapped("<activation></activation>")), None);
}

/// OpenMS writes the collision energy of a precursor as a userParam; the term of the CV wins over it.
#[test]
fn a_collision_energy_in_a_user_param_is_read() {
    let user = "<userParam name=\"collision energy\" type=\"xsd:string\" value=\"31\"/>";
    let term = "<cvParam accession=\"MS:1000045\" name=\"collision energy\" value=\"27\"/>";
    let energy = |inner: &str| {
        let xml = wrapped(&format!("<activation>{inner}</activation>"));
        crate::spechead::parse(&xml, &Default::default())
            .unwrap_or_default()
            .precursors
            .first()
            .and_then(crate::spechead::Stage::energy)
    };
    assert_eq!(energy(user), Some(31.0));
    assert_eq!(energy(&format!("{user}{term}")), Some(27.0));
    assert_eq!(energy(&user.replace("31", "high")), None);
}
