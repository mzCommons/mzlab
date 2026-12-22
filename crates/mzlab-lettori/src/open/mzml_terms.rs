//! The PSI-MS terms of a spectrum that go from an mzML we read to the one we write as cvParams, with the name and the units of the vocabulary the writer declares
//! (a file may carry an older name, which the check of a conversion refuses), and the header terms whose name changed. The accessions and names are tested against
//! the table of the validator (`mzml_validate`).

type Unit = (&'static str, &'static str);

const MZ: Unit = ("MS:1000040", "m/z");
const TH_PER_SECOND: Unit = ("MS:1000807", "Th/s");
const VOLT_SECOND: Unit = ("MS:1002814", "volt-second per square centimeter");
const SECOND: Unit = ("UO:0000010", "second");
const MILLISECOND: Unit = ("UO:0000028", "millisecond");
const MINUTE: Unit = ("UO:0000031", "minute");
const VOLT: Unit = ("UO:0000218", "volt");

/// The terms of `<scan>` and `<spectrum>`: accession, name, units the term takes (none: a number or a text with no unit).
pub(super) const TERMS: &[(&str, &str, &[Unit])] = &[
    ("MS:1000927", "ion injection time", &[MILLISECOND]),
    ("MS:1000616", "preset scan configuration", &[]),
    ("MS:1000800", "mass resolving power", &[]),
    ("MS:1000011", "mass resolution", &[]),
    ("MS:1000803", "analyzer scan offset", &[MZ]),
    ("MS:1000826", "elution time", &[SECOND, MINUTE]),
    ("MS:1001581", "FAIMS compensation voltage", &[VOLT]),
    ("MS:1002476", "ion mobility drift time", &[MILLISECOND]),
    ("MS:1002815", "inverse reduced ion mobility", &[VOLT_SECOND]),
    ("MS:1003371", "SelexION compensation voltage", &[VOLT]),
    ("MS:1000875", "declustering potential", &[VOLT]),
    ("MS:1000502", "dwell time", &[SECOND, MINUTE]),
    ("MS:1000880", "interchannel delay", &[SECOND]),
    ("MS:1000876", "cone voltage", &[VOLT]),
    ("MS:1000877", "tube lens voltage", &[VOLT]),
    ("MS:1000015", "scan rate", &[TH_PER_SECOND]),
    ("MS:1003057", "scan number", &[]),
    ("MS:1000092", "decreasing m/z scan", &[]),
    ("MS:1000093", "increasing m/z scan", &[]),
    ("MS:1000497", "zoom scan", &[]),
    ("MS:1000747", "completion time", &[]),
    ("MS:1000796", "spectrum title", &[]),
    ("MS:1000797", "peak list scans", &[]),
    ("MS:1000798", "peak list raw scans", &[]),
    ("MS:1000341", "precursor ion spectrum", &[]),
    ("MS:1000326", "constant neutral loss spectrum", &[]),
    ("MS:1000325", "constant neutral gain spectrum", &[]),
    ("MS:1000322", "charge inversion mass spectrum", &[]),
    ("MS:1000583", "SRM spectrum", &[]),
    ("MS:1000581", "CRM spectrum", &[]),
    ("MS:1000789", "enhanced multiply charged spectrum", &[]),
    ("MS:1000790", "time-delayed fragmentation spectrum", &[]),
];

/// The dissociation methods.
pub(super) const METHODS: &[(&str, &str)] = &[
    ("MS:1000133", "collision-induced dissociation"),
    ("MS:1000422", "beam-type collision-induced dissociation"),
    ("MS:1000598", "electron transfer dissociation"),
    ("MS:1000250", "electron capture dissociation"),
    ("MS:1000599", "pulsed q dissociation"),
    ("MS:1000262", "infrared multiphoton dissociation"),
    ("MS:1003246", "ultraviolet photodissociation"),
    ("MS:1000435", "photodissociation"),
    ("MS:1000136", "surface-induced dissociation"),
    (
        "MS:1002631",
        "electron-transfer/higher-energy collision dissociation",
    ),
    (
        "MS:1002678",
        "supplemental beam-type collision-induced dissociation",
    ),
    ("MS:1002679", "supplemental collision-induced dissociation"),
    ("MS:1003294", "electron activated dissociation"),
    ("MS:1001880", "in-source collision-induced dissociation"),
    ("MS:1002472", "trap-type collision-induced dissociation"),
    (
        "MS:1002481",
        "higher energy beam-type collision-induced dissociation",
    ),
    ("MS:1000242", "blackbody infrared radiative dissociation"),
    ("MS:1000282", "sustained off-resonance irradiation"),
    ("MS:1000433", "low-energy collision-induced dissociation"),
    ("MS:1003247", "negative electron transfer dissociation"),
    ("MS:1000134", "plasma desorption"),
    ("MS:1000135", "post-source decay"),
    ("MS:1002000", "LIFT"),
    ("MS:1000044", "dissociation method"),
    ("MS:1003181", "combined dissociation method"),
];

/// Header terms (analyzers, instrument models, programs) that older files name in another way, with the name of today.
const RENAMED: &[(&str, &str)] = &[
    ("MS:1000079", "fourier transform ion cyclotron resonance"),
    ("MS:1000189", "Q-Tof Ultima"),
    ("MS:1000192", "Quattro Ultima"),
    ("MS:1000469", "6120A Quadrupole LC/MS"),
    ("MS:1000677", "6520A Quadrupole Time-of-Flight LC/MS"),
    ("MS:1000856", "LTQ Velos/ETD"),
    ("MS:1001796", "UNIFY"),
    ("MS:1001910", "Orbitrap Elite"),
    ("MS:1002274", "SQ Detector 2"),
    ("MS:1002342", "mzmine"),
    ("MS:1002729", "Xevo G2-XS Tof"),
    ("MS:1003096", "Orbitrap Velos Pro"),
    ("MS:1003122", "rapifleX"),
    ("MS:1000076", "negative polarity acquisition"),
    ("MS:1000077", "positive polarity acquisition"),
    ("MS:1002833", "alternating polarity acquisition"),
    ("MS:1000526", "Waters raw format"),
    ("MS:1000562", "ABI WIFF format"),
    ("MS:1000563", "Thermo RAW format"),
    ("MS:1000564", "PSI mzData format"),
    ("MS:1000566", "ISB mzXML format"),
    ("MS:1000567", "Bruker/Agilent YEP format"),
    ("MS:1000584", "mzML format"),
    ("MS:1000615", "ProteoWizard software"),
    ("MS:1000815", "Bruker BAF format"),
    ("MS:1000825", "Bruker FID format"),
];

/// A term as the vocabulary has it.
pub(super) struct Known {
    pub(super) name: &'static str,
    pub(super) units: &'static [Unit],
    /// A dissociation method: it belongs in `<activation>`.
    pub(super) activation: bool,
}

/// The term `acc` of a spectrum, when it is one the writer passes on.
pub(super) fn known(acc: &str) -> Option<Known> {
    let term = |name, units, activation| Known {
        name,
        units,
        activation,
    };
    TERMS
        .iter()
        .find(|t| t.0 == acc)
        .map(|t| term(t.1, t.2, false))
        .or_else(|| {
            METHODS
                .iter()
                .find(|t| t.0 == acc)
                .map(|t| term(t.1, &[], true))
        })
}

/// The name of today of a header term, or `name` when it did not change.
pub(super) fn current_name<'a>(acc: &str, name: &'a str) -> &'a str {
    RENAMED.iter().find(|t| t.0 == acc).map_or(name, |t| t.1)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn a_renamed_term_has_the_name_the_check_wants() {
        for (acc, _) in RENAMED {
            let one = format!(
                "<mzML xmlns=\"http://psi.hupo.org/ms/mzml\"><cvList count=\"1\"><cv id=\"MS\" URI=\"u\"/></cvList><cvParam cvRef=\"MS\" accession=\"{acc}\" name=\"{}\"/></mzML>",
                current_name(acc, "old")
            );
            let r = mzlab_core::mzml_validate::validate(one.as_bytes()).unwrap();
            let bad = r.problems.iter().find(|p| p.path.contains("cvParam"));
            assert!(bad.is_none(), "{bad:?}");
        }
        assert_eq!(current_name("MS:1000484", "orbitrap"), "orbitrap");
    }
}
