//! Two kinds of input of `flow archive` beyond plain mzML: with `--vendor` the original files of each converted input under `inputs/vendor/`
//! (their bytes as they are, the format and its maker in the note), and an `.mzML.gz` unzipped and then kept or given an index like any mzML.
//! The vendor file is the true original, the mzML the readable copy (docs/agenti/archive.md).

use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

use super::gather::{Body, Gather, Member};

/// The format of an original and its maker, for the README; a `.d` folder is told by what it holds, a `.raw` by being a folder (Waters) or a file (Thermo).
fn starts(p: &Path, with: &[u8; 4]) -> bool {
    let mut head = [0; 4];
    let read =
        std::fs::File::open(p).and_then(|mut f| std::io::Read::read_exact(&mut f, &mut head));
    read.is_ok() && head == *with
}

pub(crate) fn format(p: &Path) -> &'static str {
    let name = p
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    let has = |f: &str| p.join(f).is_file();
    match name.rsplit('.').next().unwrap_or("") {
        "wiff" | "scan" => "SCIEX WIFF with its .wiff.scan (SCIEX)",
        "imzml" | "ibd" => "imzML with its .ibd (imaging mass spectrometry, open standard)",
        "wiff2" => "SCIEX WIFF2 (SCIEX)",
        "d" if has("analysis.tdf") || has("analysis.tsf") => "Bruker timsTOF .d folder (Bruker)",
        "d" if has("analysis.baf") => "Bruker BAF .d folder (Bruker)",
        "d" if has("analysis.yep") || has("Analysis.yep") => "Bruker YEP .d folder (Bruker)",
        "d" if has("ser") || has("fid") => "Bruker FT-ICR .d folder (Bruker)",
        "d" if has("Storage.mcf_idx") => "Bruker flexImaging .d folder (Bruker)",
        "d" if has("integrated.index") => "ICP-TOF run folder (Nu Instruments)",
        "d" => "Agilent MassHunter .d folder (Agilent Technologies)",
        "raw" if p.is_dir() => "Waters MassLynx .raw folder (Waters)",
        "raw" if starts(p, b"PENX") => "TotalChrom run (PerkinElmer)",
        "raw" if starts(p, b"SOFH") => "TOF-SIMS run (ULVAC-PHI)",
        "raw" => "Thermo RAW (Thermo Fisher Scientific)",
        _ if has("integrated.index") => "ICP-TOF run folder (Nu Instruments)",
        _ if mzlab_lettori::folder::is_flex(p) => "Bruker flex sample folder (Bruker)",
        "lcd" | "qgd" | "gcd" => "Shimadzu LabSolutions (Shimadzu)",
        "ffc" | "fft" => "AccuTOF FastFlight run (JEOL)",
        "qmp" => "Quadera run (Pfeiffer Vacuum)",
        "icp" => "ICP-MS ChemStation run (Agilent Technologies)",
        "jpf" | "jsp" => "JEOL MassCenter spectrum (JEOL)",
        "jdx" | "jcamp" => "JCAMP-DX spectrum (IUPAC, open format)",
        "spc" => "GRAMS spectrum (Thermo Galactic)",
        "gaml" => "GAML run (Thermo, open format)",
        "animl" => "AnIML run (ASTM, open format)",
        "mea" => "GC-IMS run (G.A.S.)",
        "gz" if name.ends_with(".mea.gz") => "GC-IMS run (G.A.S.)",
        "mzdb" => "mzDB run (open format)",
        "run" | "cal" => "Shimadzu Axima run (MALDI)",
        "t2d" => "SCIEX TOF/TOF T2D spectrum (SCIEX)",
        "uimf" => "UIMF ion mobility run (Pacific Northwest National Laboratory)",
        "unt" | "u2" => "HyStar detector traces or diode array spectra (Bruker)",
        "arw" => "Empower text export of a chromatogram (Waters)",
        "dx" if text_of(p) => "JCAMP-DX spectrum (IUPAC, open format)",
        "dx" => "OpenLab CDS injection (Agilent Technologies)",
        "prm" => "Clarity chromatogram (DataApex)",
        "dat" => "EZChrom Elite run (Agilent Technologies), ELEMENT ICP-MS run (Thermo Fisher Scientific) or MASsoft run (Hiden Analytical)",
        "asc" => "EZChrom Elite run as text (Agilent Technologies)",
        "res" | "result" => "UNICORN result of an ÄKTA system (Cytiva)",
        "cmbx" => "Chromeleon sequence backup (Thermo Fisher Scientific)",
        "ch" | "uv" => "ChemStation detector file (Agilent Technologies)",
        "peg" => "LECO PEG run (Pegasus GC time-of-flight, ChromaTOF)",
        "uep" => "Waters UNIFI package (UEP)",
        "smp" => "LECO SMP run (Pegasus GC time-of-flight, ChromaTOF)",
        "xms" => "MS Workstation XMS run of a triple quadrupole (Varian, Bruker)",
        "sms" => "MS Workstation SMS run of an ion trap (Varian)",
        "dxf" | "cf" | "did" | "caf" | "scn" => {
            "Isodat run of an isotope-ratio mass spectrometer (Thermo Fisher Scientific)"
        }
        "iarc" => "ionOS or IonVantage sequence of an isotope-ratio mass spectrometer (Elementar, Isoprime)",
        "mbi" => "MOBILion MBI ion mobility run (MOBILion Systems)",
        "itm" | "ita" | "itmx" | "itax" => "SurfaceLab SIMS file (IONTOF)",
        "epos" | "pos" => "atom probe ions",
        "mcd" => "imaging mass cytometry (Hyperion)",
        "im" => "NanoSIMS image (CAMECA)",
        "sac" => "Quadstar gas analysis (Pfeiffer)",
        "datx" => "Advion expression CMS run",
        "op" => "SHRIMP analysis",
        "h5" => "TofDaq HDF5 run (TOFWERK)",
        "cdf" | "nc" => "ANDI-MS netCDF (ASTM E2077, open standard)",
        "mzxml" | "gz" => "mzXML (open format, Institute for Systems Biology)",
        _ => "a mass spectrometry file read by mzLab",
    }
}

impl Gather<'_> {
    /// The original files of the input `name` (a `.wiff` brings its `.wiff.scan`, an `.imzML` its `.ibd`, a folder every file in it) under `inputs/vendor/`.
    pub(crate) fn originals(&mut self, name: &str, p: &Path) {
        let note = Some(format(p));
        match crate::flow_set::originals(p) {
            Ok(list) => {
                for (leaf, q) in list {
                    self.members.push(Member {
                        path: format!("inputs/vendor/{leaf}"),
                        kind: "vendor",
                        size: std::fs::metadata(&q).ok().map(|m| m.len()),
                        body: Body::File(q),
                        from: Some(name.to_string()),
                        note,
                    });
                }
            }
            Err(e) => self.leave(format!("inputs/vendor/{name}"), "input.unreadable", e.key),
        }
    }

    /// An `.mzML.gz` input: unzipped (every gzip member, as the readers do), then kept or given an index as a plain mzML is.
    pub(crate) fn gz(&mut self, name: &str, p: PathBuf) {
        let path = format!("inputs/{}", &name[..name.len() - 3]);
        if self.dry {
            self.members.push(Member {
                path,
                kind: "input",
                body: Body::Mem(Vec::new()),
                size: None,
                from: Some(name.to_string()),
                note: Some("unzipped from gzip by mzLab, then indexed as any mzML"),
            });
            return;
        }
        let to = self.work.join(format!("gz-{}.mzML", self.members.len()));
        let unzipped = std::fs::File::open(&p).and_then(|f| {
            let cap = mzlab_core::gunzip::most(f.metadata()?.len());
            let r = mzlab_core::gunzip::Members::new(BufReader::new(f));
            let mut w = BufWriter::new(std::fs::File::create(&to)?);
            if std::io::copy(&mut r.take(cap.saturating_add(1)), &mut w)? > cap {
                drop(w);
                let _ = std::fs::remove_file(&to);
                let gb = cap / 1_000_000_000;
                return Err(std::io::Error::other(format!(
                    "it unpacks to more than {gb} GB"
                )));
            }
            w.flush()
        });
        if let Err(e) = unzipped {
            return self.leave(
                path,
                "input.convert",
                format!("the gzip cannot be read: {e}"),
            );
        }
        let at = self.members.len();
        self.mzml(name, path, to);
        // the notes of `mzml` speak of the file it was given; this one was unzipped first
        if let Some(m) = self.members.get_mut(at) {
            m.note = Some(match m.note {
                Some("indexed mzML, kept as it is") => "unzipped from gzip; its index was right",
                Some("index added by mzLab, the mzML element unchanged") => {
                    "unzipped from gzip; index added by mzLab, the mzML element unchanged"
                }
                _ => "unzipped from gzip; no index could be added",
            });
        }
    }
}

/// A `.dx` of JCAMP-DX starts with a label, the one of OpenLab is a zip.
fn text_of(p: &Path) -> bool {
    let mut head = [0u8; 2];
    let read =
        std::fs::File::open(p).and_then(|mut f| std::io::Read::read_exact(&mut f, &mut head));
    read.is_ok() && head != *b"PK"
}
