// The tests of external.rs: the answers of a fake module become the types of the contract (no JS).
use super::*;
use mzlab_core::readers::{
    Position, AGILENT_DAMAGED, BRUKER_CUT_BIN, BRUKER_NO_CALIBRATION, DAMAGED, SPECTRUM_DAMAGED,
    WATERS_DAMAGED,
};

struct Fake;

impl Module for Fake {
    fn samples(&mut self) -> Result<String> {
        Ok(r#"{"formato":"thermo-raw","campioni":[{"id":1,"name":"a","scans":2}],"not_carried":[["a field","no term"]]}"#.into())
    }
    fn protocol(&mut self) -> Result<u32> {
        Ok(PROTOCOLLO)
    }
    fn index(&mut self, c: usize) -> Result<Vec<u8>> {
        if c != 0 {
            return Err(Error::new("error.badIndex"));
        }
        Ok(mzlab_core::transport::encode_index(&[
            ScanEntry {
                id: "scan=1".into(),
                rt: 0.1234567890123,
                livello: 2,
                polarita: -1,
                tic: 1e300,
                base_peak: None,
                filtro: "f".into(),
                precursore: Some(445.5),
                position: Some(Position {
                    membro: 0,
                    offset: 4096,
                    length: 77,
                }),
            },
            ScanEntry {
                id: "scan=2".into(),
                rt: 0.2,
                livello: 1,
                polarita: 1,
                tic: 3.5,
                base_peak: Some(200.25),
                filtro: "g".into(),
                precursore: None,
                position: None,
            },
        ]))
    }
    fn scan(&mut self, _: usize, _: usize) -> Result<Vec<u8>> {
        Ok(mzlab_core::transport::encode_scan(&Spectrum {
            level: 1,
            rt: 0.5,
            polarity: 1,
            profile: true,
            mz: vec![100.0, 200.5],
            intensity: vec![1.5, 16777216.0],
            wide: Some(vec![1.5, 16777217.0]),
            ..Spectrum::default()
        }))
    }
    fn scan_extra(&mut self, _: usize, k: usize) -> Result<Vec<u8>> {
        if k > 0 {
            return Ok(vec![9]);
        }
        Ok(mzlab_core::transport::encode_extra(&SpectrumExtra {
            tic: Some(7.5),
            iso_half: Some(0.8),
            params: vec![("k".into(), "v".into())],
            ..SpectrumExtra::default()
        }))
    }
    fn row_extra(&mut self, _: usize, k: usize) -> Result<Vec<u8>> {
        if k == 0 {
            return Ok(vec![9]); // truncated compact reply, valid full trailer
        }
        Ok(mzlab_core::transport::encode_extra(&SpectrumExtra {
            tic: Some(3.5),
            ..SpectrumExtra::default()
        }))
    }
    fn scan_header(&mut self, _: usize, _: usize) -> Result<String> {
        Ok(r#"[{"name":"a","value":"b","unit":"volt","cv":null}]"#.into())
    }
    fn chromatograms(&mut self, _: usize) -> Result<String> {
        Ok(r#"[{"id":"TIC","kind":"Tic","unit":"u"},{"id":"x","kind":"Nuovo","unit":"","terms":[-1,25,null,0.35,null,null,0.5]}]"#.into())
    }
    fn chromatogram(&mut self, _: usize, id: &str) -> Result<String> {
        Ok(format!(
            r#"{{"id":"{id}","kind":"Srm","q1":300.1,"q3":null,"unit":"u","time":[0.0,1.5],"intensity":[3.0,4.0]}}"#
        ))
    }
    fn method(&mut self, _: usize) -> Result<String> {
        Ok("{}".into())
    }
    fn missing(&mut self, _: usize) -> Result<u32> {
        Ok(3)
    }
    fn file_header(&mut self, _: usize) -> Result<String> {
        Ok(r#"{"run":"r","sources":["r.raw"],"instrument":["MS:1","Orbitrap"],"components":[["analyzer","MS:2","orbitrap"]],"software":["mzLab","1.0"],"acquired":"2026-01-01T00:00:00","serial":null,"source_sha1":["ab"],"source_cv":[["MS:3","Thermo RAW format"]],"sample":null,"run_params":[["k","v"]],"content":[],"extra_software":[],"centroided":true}"#.into())
    }
}

#[test]
fn truncated_row_metadata_retries_the_full_trailer() {
    let mut reader = ExternalReader::new(Fake).unwrap();
    let first = reader.scan(0, 0).unwrap();
    let row = reader.row_extra(0, 0, &first);
    assert_eq!(row.tic, Some(7.5));
    assert_eq!(row.iso_half, Some(0.8));
    let second = reader.scan(0, 1).unwrap();
    assert_eq!(reader.row_extra(0, 1, &second).tic, Some(3.5));
}

#[test]
fn the_replies_become_the_types_of_the_contract() {
    let mut l = ExternalReader::new(Fake).unwrap();
    assert_eq!(l.format(), Format::ThermoRaw);
    assert_eq!(l.samples()[0].scansioni, 2);
    let i = l.index(0).unwrap().to_vec();
    assert_eq!(i.len(), 2);
    // the numbers come back exactly (the index of the file is made of them)
    assert_eq!(i[0].rt, 0.1234567890123);
    assert_eq!(i[0].tic, 1e300);
    assert_eq!(
        i[0].position,
        Some(Position {
            membro: 0,
            offset: 4096,
            length: 77
        })
    );
    assert_eq!(
        (i[0].base_peak, i[0].precursore, i[0].polarita),
        (None, Some(445.5), -1)
    );
    assert_eq!((i[1].base_peak, i[1].position), (Some(200.25), None));
    assert_eq!(l.index(1).err().map(|e| e.key), Some("error.badIndex"));
    let s = l.scan(0, 1).unwrap();
    assert_eq!((s.index, s.level, s.profile, s.mz.len()), (1, 1, true, 2));
    // the id and the filter are the ones of the row of the index
    assert_eq!((s.id.as_str(), s.filter.as_str()), ("scan=2", "g"));
    // 16777217 does not fit a 32-bit float: the scan keeps the 64-bit intensities
    assert_eq!(s.wide.as_deref(), Some(&[1.5, 16777217.0][..]));
    // the extras of the scan are the module's; an answer that does not decode leaves none (the plain precursor of the scan)
    let e = l.scan_extra(0, 0, &s);
    assert_eq!(
        (e.tic, e.iso_half, e.params.len()),
        (Some(7.5), Some(0.8), 1)
    );
    assert_eq!(l.scan_extra(0, 1, &s).tic, None);
    assert_eq!(l.not_carried(), [("a field", "no term")]);
    assert_eq!(
        l.scan_header(0, 0).unwrap()[0].unita.as_deref(),
        Some("volt")
    );
    let c = l.chromatograms(0).unwrap();
    assert_eq!((c[0].tipo, c[1].tipo), (ChromKind::Tic, ChromKind::Other));
    let t = c[1].terms;
    assert!(c[0].terms.is_empty());
    assert_eq!((t.polarity, t.ce, t.dwell), (-1, Some(25.0), None));
    assert_eq!((t.q1, t.q3), ([Some(0.35), None], [None, Some(0.5)]));
    let x = l.chromatogram(0, "SRM").unwrap();
    assert_eq!(
        (x.kind, x.q1, x.q3, x.intensity),
        (ChromKind::Srm, Some(300.1), None, vec![3.0, 4.0])
    );
    assert_eq!(l.method(0).unwrap(), "{}");
    // the count of a truncated file comes from the module; a module with none (the wrapper below) says 0
    assert_eq!(l.missing(0), 3);
    let t = l.mzml_header(0).unwrap().unwrap();
    assert_eq!(t.instrument, Some(("MS:1".into(), "Orbitrap".into())));
    assert_eq!(
        (t.software, t.sample, t.serial, t.centroided),
        (("mzLab".into(), "1.0".into()), None, None, true)
    );
    assert_eq!(t.run_params, vec![("k".to_string(), "v".to_string())]);
}

#[test]
fn a_module_of_another_protocol_is_refused() {
    struct Old(Fake);
    impl Module for Old {
        fn protocol(&mut self) -> Result<u32> {
            Ok(PROTOCOLLO - 1)
        }
        fn samples(&mut self) -> Result<String> {
            self.0.samples()
        }
        fn index(&mut self, c: usize) -> Result<Vec<u8>> {
            self.0.index(c)
        }
        fn scan(&mut self, c: usize, k: usize) -> Result<Vec<u8>> {
            self.0.scan(c, k)
        }
        fn scan_extra(&mut self, c: usize, k: usize) -> Result<Vec<u8>> {
            self.0.scan_extra(c, k)
        }
        fn scan_header(&mut self, c: usize, k: usize) -> Result<String> {
            self.0.scan_header(c, k)
        }
        fn chromatograms(&mut self, c: usize) -> Result<String> {
            self.0.chromatograms(c)
        }
        fn chromatogram(&mut self, c: usize, id: &str) -> Result<String> {
            self.0.chromatogram(c, id)
        }
        fn method(&mut self, c: usize) -> Result<String> {
            self.0.method(c)
        }
        fn file_header(&mut self, c: usize) -> Result<String> {
            self.0.file_header(c)
        }
    }
    let e = ExternalReader::new(Old(Fake)).err().unwrap();
    assert_eq!(
        (e.key, e.params),
        (
            "err.file.wiffLoad",
            vec![
                ("family", "thermo".to_string()),
                ("detail", "protocol".to_string())
            ]
        )
    );
}

#[test]
fn the_module_error_keeps_key_and_params() {
    let e = module_error(r#"{"error_key":"err.file.raw","params":{"detail":"member"}}"#);
    assert_eq!(
        (e.key, e.params),
        ("err.file.raw", vec![("detail", "member".to_string())])
    );
    assert_eq!(module_error("boom").key, "err.module.reply");
    assert_eq!(
        interned("err.file.raw").as_ptr(),
        interned("err.file.raw").as_ptr()
    );
}

/// A module that says why its scans are missing: `missing` of them and `cause`.
struct Says(u32, &'static str);
impl Module for Says {
    fn protocol(&mut self) -> Result<u32> {
        Fake.protocol()
    }
    fn samples(&mut self) -> Result<String> {
        Fake.samples()
    }
    fn index(&mut self, c: usize) -> Result<Vec<u8>> {
        Fake.index(c)
    }
    fn scan(&mut self, c: usize, k: usize) -> Result<Vec<u8>> {
        Fake.scan(c, k)
    }
    fn scan_extra(&mut self, c: usize, k: usize) -> Result<Vec<u8>> {
        Fake.scan_extra(c, k)
    }
    fn scan_header(&mut self, c: usize, k: usize) -> Result<String> {
        Fake.scan_header(c, k)
    }
    fn chromatograms(&mut self, c: usize) -> Result<String> {
        Fake.chromatograms(c)
    }
    fn chromatogram(&mut self, c: usize, id: &str) -> Result<String> {
        Fake.chromatogram(c, id)
    }
    fn method(&mut self, c: usize) -> Result<String> {
        Fake.method(c)
    }
    fn file_header(&mut self, c: usize) -> Result<String> {
        Fake.file_header(c)
    }
    fn missing(&mut self, _: usize) -> Result<u32> {
        Ok(self.0)
    }
    fn cause(&mut self, _: usize) -> Result<String> {
        Ok(self.1.into())
    }
}

/// The losses of the module's reader cross whole: scans past the end of a cut file (also from a module of an older build, which names no cause),
/// or scans of the index without their event or damaged or undecodable (no points), read but fewer than the rows; a cause key the engine does not know reads as a cut file.
#[test]
fn the_losses_keep_the_cause_the_module_gives() {
    let l = |m: Says| ExternalReader::new(m).unwrap().losses(0).unwrap();
    assert_eq!(l(Says(3, "")), Losses::of(5, 2, TRUNCATED));
    assert_eq!(l(Says(3, TRUNCATED)), Losses::of(5, 2, TRUNCATED));
    assert_eq!(
        l(Says(0, TRUNCATED)),
        Losses::complete(2).with_cut_end(true)
    );
    assert_eq!(l(Says(1, EVENTS_REFUSED)), Losses::of(2, 1, EVENTS_REFUSED));
    // a scan whose data do not decode stays in the index with no points: read is one fewer than the rows
    assert_eq!(
        l(Says(1, SPECTRUM_DAMAGED)),
        Losses::of(2, 1, SPECTRUM_DAMAGED)
    );
    assert_eq!(l(Says(3, DAMAGED)), Losses::of(5, 2, DAMAGED));
    // a damaged Thermo scan keeps its row, with no points: read is fewer than the rows, as in the module's `RawReader`
    assert_eq!(l(Says(1, RAW_DAMAGED)), Losses::of(2, 1, RAW_DAMAGED));
    assert_eq!(l(Says(3, WATERS_DAMAGED)), Losses::of(5, 2, WATERS_DAMAGED));
    // damaged Agilent index records are left out of the index, like scans past a cut
    assert_eq!(
        l(Says(3, AGILENT_DAMAGED)),
        Losses::of(5, 2, AGILENT_DAMAGED)
    );
    // Bruker frames past a cut `_bin` or without a usable calibration are left out of the index too
    assert_eq!(l(Says(3, BRUKER_CUT_BIN)), Losses::of(5, 2, BRUKER_CUT_BIN));
    assert_eq!(
        l(Says(3, BRUKER_NO_CALIBRATION)),
        Losses::of(5, 2, BRUKER_NO_CALIBRATION)
    );
    assert_eq!(
        l(Says(3, "warn.file.memberMissing")),
        Losses::of(5, 2, "warn.file.memberMissing")
    );
    assert_eq!(l(Says(3, "warn.unknown")), Losses::of(5, 2, TRUNCATED));
    // MRM traces with no masses are read whole: no scan is missing, the traces are counted
    let unnamed = l(Says(3, WIFF_NO_MASSES));
    assert_eq!(unnamed, Losses::complete(2).with_unnamed(3));
    assert_eq!(unnamed.shown(), 3);
    // only chromatograms are damaged: every scan is read
    let traces = l(Says(3, TRACES_ONLY));
    assert_eq!(traces, Losses::complete(2).with_traces(3));
    assert_eq!((traces.cause, traces.shown()), (SPECTRUM_DAMAGED, 3));
    // the file ends early with every scan listed: the page says it, though no scan is missing
    let early = l(Says(0, CUT_END));
    assert_eq!(early, Losses::complete(2).with_cut_end(true));
    assert_eq!((early.shown(), early.shown_cause()), (0, CUT_END));
    // damaged TSF profiles: every scan is read, and the read stays partial
    let lines = l(Says(0, Losses::BRUKER_PROFILE_LOST));
    assert_eq!(lines, Losses::complete(2).with_lost_profiles(true));
    assert!(lines.partial());
    assert_eq!(l(Says(0, "")), Losses::complete(2));
}

/// A readers module whose scans are a precursor-ion and a neutral-loss scan, as the SCIEX one gives them.
struct SpecialScans;
impl Module for SpecialScans {
    fn samples(&mut self) -> Result<String> {
        Fake.samples()
    }
    fn protocol(&mut self) -> Result<u32> {
        Fake.protocol()
    }
    fn index(&mut self, _: usize) -> Result<Vec<u8>> {
        let row = |id: &str, rt: f64, fixed: f64| ScanEntry {
            id: id.into(),
            rt,
            livello: 2,
            polarita: 1,
            tic: 3.0,
            base_peak: None,
            filtro: String::new(),
            precursore: Some(fixed),
            position: None,
        };
        Ok(mzlab_core::transport::encode_index(&[
            row("scan=1", 0.1, 150.0),
            row("scan=2", 0.2, 98.0),
        ]))
    }
    fn scan(&mut self, _: usize, k: usize) -> Result<Vec<u8>> {
        Ok(mzlab_core::transport::encode_scan(&Spectrum {
            level: 2,
            rt: 0.1 * (k + 1) as f64,
            polarity: 1,
            mz: vec![400.0, 500.5],
            intensity: vec![1.0, 2.0],
            ..Spectrum::default()
        }))
    }
    fn scan_extra(&mut self, _: usize, k: usize) -> Result<Vec<u8>> {
        let (term, name) = [
            ("cv:MS:1000341", "precursor ion spectrum"),
            ("cv:MS:1000326", "constant neutral loss spectrum"),
        ][k];
        Ok(mzlab_core::transport::encode_extra(&SpectrumExtra {
            params: vec![(term.into(), name.into())],
            ..SpectrumExtra::default()
        }))
    }
    fn row_extra(&mut self, c: usize, k: usize) -> Result<Vec<u8>> {
        self.scan_extra(c, k)
    }
    fn scan_header(&mut self, _: usize, _: usize) -> Result<String> {
        Ok("[]".into())
    }
    fn chromatograms(&mut self, _: usize) -> Result<String> {
        Ok("[]".into())
    }
    fn chromatogram(&mut self, c: usize, id: &str) -> Result<String> {
        Fake.chromatogram(c, id)
    }
    fn method(&mut self, c: usize) -> Result<String> {
        Fake.method(c)
    }
    fn file_header(&mut self, c: usize) -> Result<String> {
        Fake.file_header(c)
    }
}

/// The type of a scan reaches the index of the page: without the feature `cv-extra` of the engine both scans were plain product-ion scans, in one group.
#[test]
fn the_type_of_a_precursor_ion_or_neutral_loss_scan_reaches_the_index() {
    let mut reader = ExternalReader::new(SpecialScans).unwrap();
    let entries = reader.index(0).unwrap().to_vec();
    let mut rows = mzlab_core::mzidx_reader::righe(&mut reader, 0).unwrap();
    let text = mzlab_core::mzidx_reader::rows_json(&mut rows, &entries);
    assert!(
        text.contains("\"PREC\"") && text.contains("\"NL\""),
        "{text}"
    );
}

#[test]
fn a_timstof_module_is_not_asked_the_whole_index_before_its_scans() {
    use std::{cell::Cell, rc::Rc};
    struct Tims(Fake, Rc<Cell<usize>>);
    impl Module for Tims {
        fn protocol(&mut self) -> Result<u32> {
            Ok(PROTOCOLLO)
        }
        fn samples(&mut self) -> Result<String> {
            Ok(self.0.samples()?.replace("thermo-raw", "bruker-tdf"))
        }
        fn index(&mut self, c: usize) -> Result<Vec<u8>> {
            self.1.set(self.1.get() + 1);
            self.0.index(c)
        }
        fn index_rows(&mut self, c: usize) -> Result<Vec<u8>> {
            self.0.index(c)
        }
        fn scan(&mut self, c: usize, k: usize) -> Result<Vec<u8>> {
            self.0.scan(c, k)
        }
        fn scan_extra(&mut self, c: usize, k: usize) -> Result<Vec<u8>> {
            self.0.scan_extra(c, k)
        }
        fn scan_header(&mut self, c: usize, k: usize) -> Result<String> {
            self.0.scan_header(c, k)
        }
        fn chromatograms(&mut self, c: usize) -> Result<String> {
            self.0.chromatograms(c)
        }
        fn chromatogram(&mut self, c: usize, id: &str) -> Result<String> {
            self.0.chromatogram(c, id)
        }
        fn method(&mut self, c: usize) -> Result<String> {
            self.0.method(c)
        }
        fn file_header(&mut self, c: usize) -> Result<String> {
            self.0.file_header(c)
        }
    }
    let asked = Rc::new(Cell::new(0));
    let mut reader = ExternalReader::new(Tims(Fake, asked.clone())).unwrap();
    let rows = reader.index_rows(0).unwrap().len();
    assert_eq!(reader.index_without_tic(0).unwrap().len(), rows);
    assert_eq!(reader.scan_data(0, 0).unwrap().id, "scan=1");
    assert_eq!(asked.get(), 0, "no frame decoded for a sum yet");
    assert_eq!(reader.index(0).unwrap().len(), rows);
    assert_eq!(reader.index_rows(0).unwrap().len(), rows);
    assert_eq!(asked.get(), 1);
}
