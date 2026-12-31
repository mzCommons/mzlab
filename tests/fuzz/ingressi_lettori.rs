//! Entry points of the fuzz targets of the readers modules (`fuzz_targets/lettori_<family>.rs`): arbitrary bytes dressed as the members of a dataset of the family must return, with a
//! result or an error, never panic or loop. Kept apart from `ingressi.rs` (which `mzlab-lib` includes in its tests) because it needs `mzlab-lettori`;
//! `crates/mzlab-lettori/tests/fuzz_readers.rs` runs the same functions on a few inputs in `cargo test`.

use mzlab_core::readers::{FileSet, Limits, Member};

/// The files of a dataset folder of each family, in the order their numbers have in the input of its target (`unpack`).
pub const AGILENT: &[&str] = &[
    "x.D/AcqData/MSScan.bin",
    "x.D/AcqData/MSScan.xsd",
    "x.D/AcqData/MSPeak.bin",
    "x.D/AcqData/MSProfile.bin",
    "x.D/AcqData/MSTS.xml",
    "x.D/AcqData/MSMassCal.bin",
    "x.D/AcqData/DefaultMassCal.xml",
    "x.D/AcqData/IMSFrame.bin",
    "x.D/AcqData/IMSFrame.xsd",
    "x.D/AcqData/IMSFrameMeth.xml",
    "x.D/AcqData/AcqMethod.xml",
    "x.D/AcqData/Devices.xml",
    "x.D/AcqData/Contents.xml",
    "x.D/AcqData/sample_info.xml",
    "x.D/data.ms",
    "x.D/dataSim.ms",
    "x.D/MSD1.MS",
];
pub const FASTFLIGHT: &[&str] = &["x.ffc", "x.fft", "x.mzcal"];
pub const AXIMA: &[&str] = &["x.run", "x.raw", "x.cal"];
pub const BRUKER_FTMS: &[&str] = &[
    "x.d/ser",
    "x.d/scan.xml",
    "x.d/Test.m/apexAcquisition.method",
];
pub const IMZML: &[&str] = &["x.imzML", "x.ibd"];
pub const SCIEX: &[&str] = &["x.wiff", "x.wiff.scan"];
pub const WATERS: &[&str] = &[
    "x.raw/_FUNCTNS.INF",
    "x.raw/_HEADER.TXT",
    "x.raw/_extern.inf",
    "x.raw/_INLET.INF",
    "x.raw/_FUNC001.DAT",
    "x.raw/_FUNC001.IDX",
    "x.raw/_FUNC002.DAT",
    "x.raw/_FUNC002.IDX",
    "x.raw/_FUNC003.DAT",
    "x.raw/_FUNC003.IDX",
    "x.raw/_FUNC004.DAT",
    "x.raw/_FUNC004.IDX",
    "x.raw/_CHROMS.INF",
    "x.raw/_CHRO001.DAT",
    "x.raw/_CHRO002.DAT",
];
pub const BRUKER: &[&str] = &[
    "x.d/analysis.tdf",
    "x.d/analysis.tdf_bin",
    "x.d/analysis.tsf",
    "x.d/analysis.tsf_bin",
    "x.d/chromatography-data.sqlite",
    "x.d/calibration.sqlite",
];
pub const BRUKER_BAF: &[&str] = &[
    "x.d/analysis.baf",
    "x.d/Calibrator.ami",
    "x.d/chromatography-data.sqlite",
    "x.d/calibration.sqlite",
];
pub const BRUKER_FLEX: &[&str] = &[
    "x/0_B1/1/1SRef/fid",
    "x/0_B1/1/1SRef/acqus",
    "x/0_B2/1/1SRef/fid",
    "x/0_B2/1/1SRef/acqus",
    "x/0_B2/1/650.5.LIFT/1SRef/fid",
    "x/0_B2/1/650.5.LIFT/1SRef/acqus",
];
pub const BRUKER_YEP: &[&str] = &["x.d/Analysis.yep"];

/// The files of a folder in `data`: for each one the number of its name in `names` (a byte, modulo their count), its length (u32 LE, cut to what is left) and its
/// bytes. At most 32 files; of two with the same name the first is kept.
fn unpack<'a>(names: &[&'a str], mut data: &[u8]) -> Vec<(&'a str, Vec<u8>)> {
    let mut files: Vec<(&str, Vec<u8>)> = Vec::new();
    for _ in 0..32 {
        let Some((&[k, a, b, c, d], rest)) = data.split_first_chunk::<5>() else {
            break;
        };
        let n = (u32::from_le_bytes([a, b, c, d]) as usize).min(rest.len());
        let (body, rest) = rest.split_at(n);
        let name = names[usize::from(k) % names.len()];
        if files.iter().all(|(other, _)| *other != name) {
            files.push((name, body.to_vec()));
        }
        data = rest;
    }
    files
}

/// The input that `unpack` turns back into `files`: a name that ends as one of `names` after its folder takes its number, any other file is left out.
pub fn pack(names: &[&str], files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let inner = |n: &str| n.split_once('/').map_or(n, |(_, r)| r).to_ascii_lowercase();
    let mut o = Vec::new();
    for (name, body) in files {
        let Some(k) = names.iter().position(|n| inner(n) == inner(name)) else {
            continue;
        };
        o.push(k as u8);
        o.extend((body.len() as u32).to_le_bytes());
        o.extend(body);
    }
    o
}

/// Opens `files` as one dataset through the registry of the readers module and reads what a page reads first: `method/1`, index, a few scans and their headers, the
/// chromatograms. The scans and the chromatograms of the first sample, `None` when no reader opens it.
fn read(files: &[(&str, Vec<u8>)]) -> Option<usize> {
    let set = || FileSet {
        members: files
            .iter()
            .map(|(name, b)| Member {
                name: (*name).into(),
                dim: b.len() as u64,
                data: Box::new(b.clone()),
                sha1: None,
            })
            .collect(),
    };
    let mut l = mzlab_lettori::open(set(), &Limits::sito()).ok()?;
    let _ = l.method(0);
    let ix = l.index(0).map(<[_]>::to_vec).ok()?;
    for j in [0, ix.len() / 2, ix.len().saturating_sub(1)] {
        if j < ix.len() {
            let _ = l.scan(0, j);
            let _ = l.scan_header(0, j);
        }
    }
    let traces = l.chromatograms(0).unwrap_or_default();
    for v in traces.iter().take(2) {
        let _ = l.chromatogram(0, &v.id);
    }
    Some(ix.len() + traces.len())
}

fn file(name: &str, data: &[u8]) -> Option<usize> {
    read(&[(name, data.to_vec())])
}

/// What a target found in its input: the scans and the chromatograms of the first dataset that opened.
type Found = Option<usize>;

/// The open text formats: mzML (plain, numpress, gzip) and mzXML or mzData.
pub fn lettori_aperti(data: &[u8]) -> Found {
    let names = ["x.mzML", "x.mzML.gz", "x.mzXML", "x.mzData"];
    names
        .into_iter()
        .fold(None, |found, n| file(n, data).or(found))
}

/// An imaging mzML: the XML and the `.ibd` with its arrays.
pub fn lettori_imzml(data: &[u8]) -> Found {
    read(&unpack(IMZML, data))
}

/// ANDI/netCDF.
pub fn lettori_andi(data: &[u8]) -> Found {
    file("x.cdf", data)
}

/// A Thermo run or its method.
pub fn lettori_thermo(data: &[u8]) -> Found {
    file("x.raw", data).or(file("x.meth", data))
}

/// An Agilent `.D` folder: MassHunter, ion mobility, ChemStation.
pub fn lettori_agilent(data: &[u8]) -> Found {
    read(&unpack(AGILENT, data))
}

/// A SCIEX pair.
pub fn lettori_sciex(data: &[u8]) -> Found {
    read(&unpack(SCIEX, data))
}

/// A MassLynx `.raw` folder.
pub fn lettori_waters(data: &[u8]) -> Found {
    read(&unpack(WATERS, data))
}

/// A Shimadzu GC-MS or LC-MS file.
pub fn lettori_shimadzu(data: &[u8]) -> Found {
    let gc = file("x.qgd", data);
    gc.or(file("x.lcd", data))
}

/// A timsTOF folder.
pub fn lettori_bruker(data: &[u8]) -> Found {
    read(&unpack(BRUKER, data))
}

/// A folder with `analysis.baf`.
pub fn lettori_brukerbaf(data: &[u8]) -> Found {
    read(&unpack(BRUKER_BAF, data))
}

/// A sample of a flex MALDI-TOF.
pub fn lettori_brukerflex(data: &[u8]) -> Found {
    read(&unpack(BRUKER_FLEX, data))
}

/// A folder with `Analysis.yep`.
pub fn lettori_brukeryep(data: &[u8]) -> Found {
    read(&unpack(BRUKER_YEP, data))
}

/// An ion-mobility `.UIMF`.
pub fn lettori_uimf(data: &[u8]) -> Found {
    file("x.uimf", data)
}

/// A one-spectrum `.t2d`.
pub fn lettori_t2d(data: &[u8]) -> Found {
    file("x.t2d", data)
}

/// A package of Waters UNIFI.
pub fn lettori_uep(data: &[u8]) -> Found {
    file("x.uep", data)
}

/// A run of a LECO time-of-flight: `.peg`, or `.smp` when it starts as one.
pub fn lettori_leco(data: &[u8]) -> Found {
    let smp = data.first() == Some(&0xCE);
    file(if smp { "x.smp" } else { "x.peg" }, data)
}

/// A file of an isotope-ratio instrument: the reader tells the kinds apart by what they hold.
pub fn lettori_isodat(data: &[u8]) -> Found {
    file("x.dxf", data)
}

/// A run of a sector field ICP-MS, `.dat`.
pub fn lettori_element(data: &[u8]) -> Found {
    file("x.dat", data)
}

/// A run of a Varian or Bruker triple quadrupole, `.xms`, or of a Varian ion trap, `.sms`.
pub fn lettori_xms(data: &[u8]) -> Found {
    file("x.xms", data).or(file("x.sms", data))
}

/// A file with the traces of an LC or a GC: Empower, Chromeleon, HyStar, ChemStation, LabSolutions, OpenLab, Clarity, EZChrom, UNICORN.
pub fn lettori_traces(data: &[u8]) -> Found {
    let names = [
        "x.cmbx", "x.unt", "x.u2", "x.ch", "x.uv", "x.gcd", "x.dx", "x.prm", "x.dat", "x.asc",
        "x.res", "x.result",
    ];
    let first = file("x.arw", data);
    names.iter().fold(first, |found, n| found.or(file(n, data)))
}

/// Spectra as labelled text: `.jpf` of JEOL and JCAMP-DX.
pub fn lettori_jcamp(data: &[u8]) -> Found {
    let a = file("x.jpf", data);
    let b = file("x.jdx", data);
    a.or(b)
}

/// The files of the IONTOF instruments: what they hold says which of the four it is, not the name.
pub fn lettori_iontof(data: &[u8]) -> Found {
    file("x.itm", data)
}

/// The files of rare instruments, each told by its ending.
pub fn lettori_rare(data: &[u8]) -> Found {
    [
        "x.epos", "x.pos", "x.rhit", "x.bin", "x.mcd", "x.im", "x.sac", "x.op", "x.xml", "x.datx",
        "x.icp", "x.raw",
    ]
    .iter()
    .fold(None, |found, name| found.or(file(name, data)))
}

/// The small exchange formats: `.spc`, GAML, AnIML, `.mea`, mzDB, TotalChrom, spectra saved as plain text. The bytes of one are nothing for the others.
pub fn lettori_exchange(data: &[u8]) -> Found {
    let names = [
        "x.spc", "x.gaml", "x.animl", "x.mea", "x.mzdb", "x.raw", "x.mgf", "x.ms2", "x.dta",
        "x.pkl", "x.txt",
    ];
    names
        .into_iter()
        .fold(None, |found, n| file(n, data).or(found))
}

/// A run of a FastFlight digitizer: index, spectra and calibration, packed.
pub fn lettori_fastflight(data: &[u8]) -> Found {
    read(&unpack(FASTFLIGHT, data))
}

/// A spectrum of an Axima: the three files, packed.
pub fn lettori_axima(data: &[u8]) -> Found {
    read(&unpack(AXIMA, data))
}

/// An FT-ICR run with its signal alone: the files of the folder, packed.
pub fn lettori_brukerftms(data: &[u8]) -> Found {
    read(&unpack(BRUKER_FTMS, data))
}

/// The formats on HDF5: mzMLb, mz5 and the runs of MOBILion and TOFWERK.
pub fn lettori_hdf5(data: &[u8]) -> Found {
    let b = file("x.mzMLb", data);
    b.or(file("x.mz5", data))
        .or(file("x.mbi", data))
        .or(file("x.h5", data))
        .or(file("x.iarc", data))
}

/// mzPeak, a ZIP of Parquet files.
pub fn lettori_mzpeak(data: &[u8]) -> Found {
    file("x.mzpeak", data)
}
