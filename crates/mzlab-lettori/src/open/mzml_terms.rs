//! The PSI-MS terms of a spectrum that go from an mzML we read to the one we write as cvParams, with the name and the units of the vocabulary the writer declares
//! (a file may carry an older name, which the check of a conversion refuses), and the header terms whose name changed. The accessions and names are tested against
//! the table of the validator (`mzml_validate`). The tables are texts, one term per line (the digits of the accession, one character, the name): a table of
//! `&str` costs 24 bytes more per term in the `.wasm` module, which is at its size limit.

type Unit = (&'static str, &'static str);

const MINUTE: Unit = ("UO:0000031", "minute");
const SECOND: Unit = ("UO:0000010", "second");

/// The terms of `<scan>` and `<spectrum>` and the dissociation methods. The character is the unit the term takes (`units`), `-` for a number or a text with
/// no unit, `a` for a dissociation method, whose place is `<activation>`.
pub(super) const TERMS: &str = "\
1000927mion injection time
1000616-preset scan configuration
1000800-mass resolving power
1000011-mass resolution
1000803zanalyzer scan offset
1000826telution time
1001581vFAIMS compensation voltage
1002476mion mobility drift time
1002815kinverse reduced ion mobility
1003371vSelexION compensation voltage
1000875vdeclustering potential
1000502tdwell time
1000880sinterchannel delay
1000876vcone voltage
1000877vtube lens voltage
1000015rscan rate
1003057-scan number
1000092-decreasing m/z scan
1000093-increasing m/z scan
1000497-zoom scan
1000747-completion time
1000796-spectrum title
1000797-peak list scans
1000798-peak list raw scans
1000341-precursor ion spectrum
1000326-constant neutral loss spectrum
1000325-constant neutral gain spectrum
1000322-charge inversion mass spectrum
1000583-SRM spectrum
1000581-CRM spectrum
1000789-enhanced multiply charged spectrum
1000790-time-delayed fragmentation spectrum
1000133acollision-induced dissociation
1000422abeam-type collision-induced dissociation
1000598aelectron transfer dissociation
1000250aelectron capture dissociation
1000599apulsed q dissociation
1000262ainfrared multiphoton dissociation
1003246aultraviolet photodissociation
1000435aphotodissociation
1000136asurface-induced dissociation
1002631aelectron-transfer/higher-energy collision dissociation
1002678asupplemental beam-type collision-induced dissociation
1002679asupplemental collision-induced dissociation
1003294aelectron activated dissociation
1001880ain-source collision-induced dissociation
1002472atrap-type collision-induced dissociation
1002481ahigher energy beam-type collision-induced dissociation
1000242ablackbody infrared radiative dissociation
1000282asustained off-resonance irradiation
1000433alow-energy collision-induced dissociation
1003247anegative electron transfer dissociation
1000134aplasma desorption
1000135apost-source decay
1002000aLIFT
1000044adissociation method
1003181acombined dissociation method";

/// Header terms (analyzers, instrument models, programs) that older files name in another way, with the name of today.
const RENAMED: &str = "\
1000076-negative polarity acquisition
1000077-positive polarity acquisition
1000079-fourier transform ion cyclotron resonance
1000121-SCIEX instrument model
1000138-normalized collision energy
1000139-4000 QTRAP
1000141-apex IV
1000142-apex Q
1000148-autoflex II
1000149-autoflex TOF/TOF
1000151-BioTOF II
1000152-BioTOF-Q
1000156-esquire 4000
1000157-esquire 6000
1000161-HCTplus
1000177-microflex
1000178-microTOF LC
1000189-Q-Tof Ultima
1000192-Quattro Ultima
1000201-ultraflex
1000202-ultraflex TOF/TOF
1000325-constant neutral gain spectrum
1000326-constant neutral loss spectrum
1000469-6120A Quadrupole LC/MS
1000500-scan window upper limit
1000501-scan window lower limit
1000526-Waters raw format
1000527-highest observed m/z
1000528-lowest observed m/z
1000534-MassLynx
1000536-Data Explorer
1000538-massWolf
1000562-ABI WIFF format
1000563-Thermo RAW format
1000564-PSI mzData format
1000565-Micromass PKL format
1000566-ISB mzXML format
1000567-Bruker/Agilent YEP format
1000584-mzML format
1000590-contact affiliation
1000602-Shimadzu MALDI-TOF instrument model
1000613-DTA format
1000614-ProteinLynx Global Server mass spectrum XML format
1000615-ProteoWizard software
1000650-Proteome Discoverer
1000652-4800 Plus MALDI TOF/TOF
1000672-Cliquid
1000677-6520A Quadrupole Time-of-Flight LC/MS
1000690-SCIEX software
1000697-Bruker Daltonics HCT Series
1000742-Bioworks SRF format
1000744-selected ion m/z
1000810-ion current chromatogram
1000815-Bruker BAF format
1000816-Bruker U2 format
1000825-Bruker FID format
1000856-LTQ Velos/ETD
1000931-QTRAP 5500
1000932-TripleTOF 5600
1001062-Mascot MGF format
1001208-SEQUEST
1001245-PerSeptive PKS format
1001246-SCIEX API III format
1001247-Bruker XML format
1001369-text format
1001466-MS2 format
1001476-X\\!Tandem
1001480-SCIEX TOF/TOF nativeID format
1001481-SCIEX TOF/TOF database
1001482-5800 TOF/TOF
1001483-SCIEX TOF/TOF Series Explorer Software
1001509-Agilent MassHunter format
1001526-spectrum from database integer nativeID format
1001532-spectrum from database string nativeID format
1001557-Shimadzu Corporation software
1001559-SCIEX TOF/TOF T2D nativeID format
1001560-SCIEX TOF/TOF T2D format
1001796-UNIFY
1001881-mz5 format
1001910-Orbitrap Elite
1001984-Ascore software
1002077-impact
1002132-TOPP NoiseFilterGaussian
1002133-TOPP NoiseFilterSGolay
1002135-TOPP PeakPickerHiRes
1002136-TOPP PeakPickerWavelet
1002138-TOPP SpectraFilterBernNorm
1002139-TOPP SpectraFilterMarkerMower
1002140-TOPP SpectraFilterNLargest
1002141-TOPP SpectraFilterNormalizer
1002142-TOPP SpectraFilterParentPeakMower
1002143-TOPP SpectraFilterScaler
1002144-TOPP SpectraFilterSqrtMower
1002145-TOPP SpectraFilterThresholdMower
1002146-TOPP SpectraFilterWindowMower
1002148-TOPP MapAlignerIdentification
1002149-TOPP MapAlignerPoseClustering
1002150-TOPP MapAlignerSpectrum
1002274-SQ Detector 2
1002302-Bruker Container format
1002342-mzmine
1002385-SCiLS Lab format
1002729-Xevo G2-XS Tof
1002833-alternating polarity acquisition
1003096-Orbitrap Velos Pro
1003122-rapifleX";

/// A term as the vocabulary has it.
pub(super) struct Known {
    pub(super) name: &'static str,
    kind: u8,
}

impl Known {
    /// A dissociation method: it belongs in `<activation>`.
    pub(super) fn activation(&self) -> bool {
        self.kind == b'a'
    }

    /// The unit `acc` with its name, when the term takes it.
    pub(super) fn unit(&self, acc: &str) -> Option<Unit> {
        let one: Unit = match self.kind {
            b't' if acc == MINUTE.0 => MINUTE,
            b't' | b's' => SECOND,
            b'm' => ("UO:0000028", "millisecond"),
            b'v' => ("UO:0000218", "volt"),
            b'z' => ("MS:1000040", "m/z"),
            b'r' => ("MS:1000807", "Th/s"),
            b'k' => ("MS:1002814", "volt-second per square centimeter"),
            _ => return None,
        };
        Some(one).filter(|u| u.0 == acc)
    }
}

fn find(table: &'static str, acc: &str) -> Option<Known> {
    let digits = acc.strip_prefix("MS:").filter(|d| d.len() == 7)?;
    let line = table.lines().find(|l| l.starts_with(digits))?;
    Some(Known {
        name: line.get(8..)?,
        kind: *line.as_bytes().get(7)?,
    })
}

/// The term `acc` of a spectrum, when it is one the writer passes on.
pub(super) fn known(acc: &str) -> Option<Known> {
    find(TERMS, acc)
}

/// The name of today of a header term, or `name` when it did not change.
pub(super) fn current_name<'a>(acc: &str, name: &'a str) -> &'a str {
    find(RENAMED, acc).map_or(name, |t| t.name)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn a_renamed_term_has_the_name_the_check_wants() {
        for line in RENAMED.lines() {
            let acc = format!("MS:{}", &line[..7]);
            let one = format!(
                "<mzML xmlns=\"http://psi.hupo.org/ms/mzml\"><cvList count=\"1\"><cv id=\"MS\" URI=\"u\"/></cvList><cvParam cvRef=\"MS\" accession=\"{acc}\" name=\"{}\"/></mzML>",
                current_name(&acc, "old")
            );
            let r = mzlab_core::mzml_validate::validate(one.as_bytes()).unwrap();
            let bad = r.problems.iter().find(|p| p.path.contains("cvParam"));
            assert!(bad.is_none(), "{bad:?}");
        }
        assert_eq!(current_name("MS:1000484", "orbitrap"), "orbitrap");
    }
}
