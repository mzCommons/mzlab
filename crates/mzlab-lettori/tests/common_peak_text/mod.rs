//! Spectra saved as plain text, with invented numbers (docs/agenti/peak-text.md).
#![allow(dead_code)]

/// Every file, under the name it opens with.
pub fn files() -> Vec<(&'static str, Vec<u8>)> {
    let all = [
        ("list.mgf", MGF),
        ("run.ms2", MS2),
        ("run.ms1", MS1),
        ("one.dta", DTA),
        ("joined.txt", JOINED),
        ("list.pkl", PKL),
        ("columns.xy", COLUMNS),
    ];
    all.map(|(name, t)| (name, t.as_bytes().to_vec())).into()
}

/// Two spectra with their parameters and one of an MS1, with a comment, an empty line and a peak with its charge.
pub const MGF: &str = "# made up\nCOM=Invented run\nCHARGE=2+ and 3+\n\nBEGIN IONS\nTITLE=first, scan=12\nPEPMASS=300.25 5000\nCHARGE=2+\nRTINSECONDS=90\nSCANS=12\n\
    101.5 10\n150.25 40 1+\n\n210.75 5\nEND IONS\n\nBEGIN IONS\nTITLE=second\nPEPMASS=410.5\nCHARGE=1-\nRTINSECONDS=120.6-126\nINSTRUMENT=Imagined\n\
    99.5,3\n88.25,7\nEND IONS\nBEGIN IONS\nMSLEVEL=1\nRTINSECONDS=150\n300.25 100\n410.5 60\nEND IONS\n";

pub const MS2: &str = "H\tCreationDate\t2020\nH\tExtractor\tInvented 1.0\nS\t5\t5\t450.75\nI\tRTime\t1.5\nI\tActivationType\tCID\nZ\t2\t900.492724\n101.5 10.5\n202.25 20\n\
    S\t6\t6\t500.5\nI\tRTime\t1.75\nZ\t2\t999.99\nZ\t3\t1499.48\n120.5 3\n130.5 4\n";

pub const MS1: &str =
    "H\tExtractor\tInvented 1.0\nS\t1\t1\nI\tRetTime\t0.5\n300.25 10\n301.25 4\nS\t2\t2\nI\tRetTime\t0.6\n300.25 12\n";

/// The mass of the ion with one proton is 1000.5: with charge 2 its m/z is half of the sum with a proton.
pub const DTA: &str = "1000.5 2\n101.5 10\n202.25 20.5\n303.75 3\n";

pub const JOINED: &str = "=================================== \"day.5.5.2.dta\" ==================================\n1000.5 2\n101.5 10\n202.25 20\n\n\
    =================================== \"day.9.9.1.dta\" ==================================\n700.25 1\n150.5 7\n";

pub const PKL: &str = "300.25 5000 2\n101.5 10\n150.25 40\n\n410.5 700.5 3\n99.5 3\n\n\n";

/// A line of title and the kind, as Data Explorer writes them, then the points.
pub const COLUMNS: &str = "TITLE \"<<Spot 1>> Invented Spec #1\" \r\nTYPE MASSSPEC\r\n500.1\t7\r\n500.2\t30\r\n500.3\t100\r\n500.4\t31\r\n500.5\t6\r\n612.75\t12.5\r\n";
