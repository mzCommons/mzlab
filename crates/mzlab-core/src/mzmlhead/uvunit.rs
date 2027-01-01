//! Detector numbers that a converter wrote in another scale than its label. UV in micro-AU: msconvert (Thermo, Waters) labels it "detector
//! counts", ThermoRawFileParser (Thermo) "absorbance unit"; mzLab shows mAU. msconvert writes mAU as "detector counts" (Agilent) or "absorbance
//! unit" (SCIEX TWC), and multiplies the picoamperes of a Thermo CAD and the mL/min of an Agilent pump by 1e-6 without changing the label (the
//! pump one says µL/min). Who wrote the file comes from its header, never from the size of the values.
use super::{Chrom, Mzml};
use crate::error::Result;
use crate::idxread::ReadAt;
use crate::spechead::tags::{self, Item, Kind};
use crate::spechead::{self, Head};

const COUNTS: &str = "MS:1000131";
const ABSORBANCE: &str = "UO:0000269";
const PICOAMPERE: &str = "UO:0010054";
const MICROLITRE_PER_MINUTE: &str = "UO:0000271";

/// Whether `id` is how the converters name a single channel of a Thermo detector: "UV 2", "PDA 1" (msconvert), "UV#1_...", "PDA#1_..." (ThermoRawFileParser).
pub(crate) fn numbered_channel(id: &str) -> bool {
    ["UV ", "PDA ", "UV#", "PDA#"].iter().any(|p| {
        id.strip_prefix(p)
            .is_some_and(|r| r.starts_with(|d: char| d.is_ascii_digit()))
    })
}

/// Whether `id` is how msconvert names a charged aerosol channel of a Thermo file: "CAD 1".
pub(crate) fn cad_channel(id: &str) -> bool {
    id.strip_prefix("CAD ")
        .is_some_and(|r| r.starts_with(|d: char| d.is_ascii_digit()))
}

/// Said with a UV answer whose scale the file does not give.
pub const UV_COUNTS_WARNING: &str = "warning: the file does not give the scale of its UV intensities: they are detector counts, not mAU";

/// The JSON of a UV answer with its unit named "counts".
pub fn in_counts(json: String) -> String {
    if json.contains("\"unit\":\"mAU\"") {
        return json.replace("\"unit\":\"mAU\"", "\"unit\":\"counts\"");
    }
    match json.rfind('}') {
        Some(end) => format!(
            "{},\"unit\":\"counts\"}}",
            json.get(..end).unwrap_or_default()
        ),
        None => json,
    }
}

/// What the header says about the program that wrote the file and the vendor of the raw data.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Writer {
    pwiz: bool,
    trfp: bool,
    thermo: bool,
    waters: bool,
    agilent: bool,
    sciex: bool,
}

impl Writer {
    /// The writer is the software of `softwareList` and the vendor the format of a `sourceFile`, each from its `cvParam` (`softwareParam` in mzML 1.0) or
    /// param group, whose list may come after the reference: a term in a comment or anywhere else says nothing.
    pub fn of(head: &str) -> Writer {
        let mut w = Writer::default();
        let mut groups: Vec<(String, Vec<String>)> = Vec::new();
        // the param groups an element refers to, resolved once every group has been read
        let mut refs: Vec<(&str, String)> = Vec::new();
        // the element whose terms are read now: "software", "sourceFile" or "referenceableParamGroup"
        let mut inside = "";
        for item in tags::items(head) {
            let Item::Tag(t) = item else { continue };
            match (t.name, t.kind) {
                ("run", _) => break,
                ("software" | "sourceFile" | "referenceableParamGroup", Kind::Open) => {
                    inside = t.name;
                    if t.name == "referenceableParamGroup" {
                        groups.push((t.get("id").unwrap_or_default().to_string(), Vec::new()));
                    }
                }
                ("software" | "sourceFile" | "referenceableParamGroup", Kind::Close) => inside = "",
                ("cvParam" | "softwareParam", _) => {
                    let Some(acc) = t.get("accession") else {
                        continue;
                    };
                    match groups.last_mut() {
                        Some((_, terms)) if inside == "referenceableParamGroup" => {
                            terms.push(acc.to_string());
                        }
                        _ => w.term(inside, acc),
                    }
                }
                ("referenceableParamGroupRef", _) => {
                    refs.push((inside, t.get("ref").unwrap_or_default().to_string()));
                }
                _ => {}
            }
        }
        for (element, id) in refs {
            for (_, terms) in groups.iter().filter(|(g, _)| *g == id) {
                terms.iter().for_each(|acc| w.term(element, acc));
            }
        }
        w
    }

    fn term(&mut self, element: &str, accession: &str) {
        match (element, accession) {
            ("software", "MS:1000615") => self.pwiz = true,
            ("software", "MS:1003145") => self.trfp = true,
            ("sourceFile", "MS:1000563") => self.thermo = true,
            ("sourceFile", "MS:1000526") => self.waters = true,
            ("sourceFile", "MS:1001509") => self.agilent = true,
            ("sourceFile", "MS:1000562") => self.sciex = true,
            _ => {}
        }
    }

    /// A Thermo run through msconvert or ThermoRawFileParser: its numbered UV and PDA chromatograms are single channels in micro-AU.
    pub(crate) fn thermo_converter(self) -> bool {
        self.thermo && (self.pwiz || self.trfp)
    }

    /// Whether `c` is one of those channels, which the sum of the spectra goes before.
    pub fn single_channel(self, c: &Chrom) -> bool {
        self.thermo_converter() && numbered_channel(&c.id)
    }

    fn micro_counts(self) -> bool {
        self.pwiz && (self.thermo || self.waters)
    }

    /// The factor that turns the intensities of an optical spectrum with header `h` into mAU (1 or 1/1000), and whether they are counts of an
    /// unknown scale.
    pub(crate) fn uv_of(self, h: &Head) -> (f64, bool) {
        // mzLab writes mAU and says so, whatever other program the header lists
        if h.terms.user("intensity unit") == Some("mAU") {
            return (1.0, false);
        }
        let unit = h
            .arrays
            .iter()
            .find_map(|a| a.terms.get("MS:1000515"))
            .map_or("", |t| t.unit_acc.as_str());
        let micro = (unit == COUNTS && self.micro_counts())
            || (unit == ABSORBANCE && self.trfp && self.thermo);
        // the DAD values of a MassHunter run that msconvert labels "detector counts" are the mAU of the raw file
        let unknown = unit == COUNTS && !self.micro_counts() && !(self.pwiz && self.agilent);
        (if micro { 0.001 } else { 1.0 }, unknown)
    }

    /// `uv_of` of a spectrum given as text, with the param groups of its file.
    pub fn uv_scale(self, xml: &str, groups: &str) -> f64 {
        spechead::parse(xml, &spechead::groups(groups)).map_or(1.0, |h| self.uv_of(&h).0)
    }
}

/// `name`, the unit of the chromatogram `chunk` as `mzml::unit_of` gives it; when that is empty, the accession of the unit of its intensities.
pub(super) fn unit_or_accession(chunk: &[u8], groups: &spechead::Groups, name: String) -> String {
    if !name.is_empty() {
        return name;
    }
    let head = spechead::parse(&super::text(chunk), groups).unwrap_or_default();
    head.arrays
        .iter()
        .find_map(|a| a.terms.get("MS:1000515"))
        .map_or(name, |t| t.unit_acc.clone())
}

impl Chrom {
    /// The total UV trace among `list`: the sum of the spectra, else a trace that is not a numbered single channel, else the first UV trace.
    pub(crate) fn first_pda(list: &[Chrom]) -> Option<&Chrom> {
        let uv = || list.iter().filter(|c| c.kind == "pda");
        uv().find(|c| c.sums_spectra())
            .or_else(|| uv().find(|c| !numbered_channel(&c.id)))
            .or_else(|| uv().next())
    }
}

impl<R: ReadAt> Mzml<R> {
    /// The writer of the file, read from its header once.
    pub fn writer(&mut self) -> Result<Writer> {
        if let Some(w) = self.writer {
            return Ok(w);
        }
        let w = Writer::of(&self.head()?);
        self.writer = Some(w);
        Ok(w)
    }

    /// For a piece of a file read on its own: the writer of the whole file.
    pub fn set_writer(&mut self, w: Writer) {
        self.writer = Some(w);
    }

    /// For a chromatogram `c` that a converter wrote in another scale than mzLab's, whose unit its header gives as `unit`: the factor of
    /// its points and the unit they are in after it. `None` for every other trace.
    pub(crate) fn rescale(&mut self, c: &Chrom, unit: &str) -> Result<Option<(f64, &'static str)>> {
        // a read of mzPeak gives the accession for the name
        if (unit == "absorbance unit" || unit == ABSORBANCE)
            && numbered_channel(&c.id)
            && self.writer()?.thermo_converter()
        {
            return Ok(Some((0.001, "mAU")));
        }
        // msconvert writes the mAU of the SCIEX TWC and of every Agilent MassHunter optical signal as "absorbance unit"
        if unit == "absorbance unit" || unit == ABSORBANCE {
            let w = self.writer()?;
            if w.pwiz && (w.agilent || w.sciex && c.id == "TWC") {
                return Ok(Some((1.0, "mAU")));
            }
        }
        if (unit == "microliters per minute" || unit == MICROLITRE_PER_MINUTE) && c.kind == "analog"
        {
            let w = self.writer()?;
            if w.pwiz && w.agilent {
                return Ok(Some((1e6, "mL/min")));
            }
        }
        if (unit == "picoampere" || unit == PICOAMPERE) && cad_channel(&c.id) {
            let w = self.writer()?;
            if w.pwiz && w.thermo {
                return Ok(Some((1e6, "pA")));
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
#[path = "uvunit_tests.rs"]
mod tests;
