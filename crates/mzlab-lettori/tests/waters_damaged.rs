#![cfg(feature = "waters")]
//! A damaged part of a Waters folder among whole ones (synthetic `flags_folder`, two scanning functions): a record no acquisition writes, an index cut
//! inside a row (its whole rows are read), a `_FUNCTNS.INF` cut at a whole record, a `_HEADER.TXT` cut inside a calibration line, an analog trace that
//! cannot be read. The part is left out and counted (`warn.waters.damaged`, `warn.file.truncated`, or the notice of the traces), everything else reads as
//! in the whole folder.
mod common_waters;
use common_waters::*;
use mzlab_core::mzml::Spectrum;
use mzlab_core::readers::{FileSet, Limits, Losses, Member, TRUNCATED, WATERS_DAMAGED};

type Files = Vec<(String, Vec<u8>)>;

struct Read {
    scans: Vec<Spectrum>,
    losses: Losses,
    chroms: Vec<String>,
    method: String,
}

fn read_set(fs: FileSet) -> Read {
    let mut l =
        mzlab_lettori::open_bare(fs, &Limits::sito()).unwrap_or_else(|e| panic!("{}", e.key));
    let n = l.index(0).unwrap().len();
    assert_eq!(l.samples()[0].scansioni, n, "the sample counts the index");
    let scans = (0..n).map(|k| l.scan(0, k).unwrap()).collect();
    let losses = l.losses(0).unwrap();
    assert_eq!(l.missing(0), losses.lost(), "missing is what losses lost");
    let chroms = l
        .chromatograms(0)
        .unwrap()
        .into_iter()
        .map(|c| c.id)
        .collect();
    Read {
        scans,
        losses,
        chroms,
        method: l.method(0).unwrap(),
    }
}

fn read(f: Files) -> Read {
    read_set(file_set(f))
}

fn bytes<'a>(f: &'a mut Files, name: &str) -> &'a mut Vec<u8> {
    &mut f.iter_mut().find(|x| x.0 == name).unwrap().1
}

/// The scans of function `k` of the whole folder.
fn of_function(r: &Read, k: u32) -> Vec<&Spectrum> {
    let tag = format!("function={k} ");
    r.scans.iter().filter(|s| s.id.starts_with(&tag)).collect()
}

/// Every scan of `part` is the scan of the same id in `whole`, points and all.
fn is_part(part: &Read, whole: &Read) {
    for s in &part.scans {
        let w = whole
            .scans
            .iter()
            .find(|w| w.id == s.id)
            .expect("a scan of the whole folder");
        assert_eq!((&s.mz, &s.intensity), (&w.mz, &w.intensity), "{}", s.id);
    }
}

#[test]
fn a_damaged_record_leaves_out_its_scan_only() {
    let whole = read(flags_folder(0x4C));
    let mut f = flags_folder(0x4C);
    // scan 2 of function 1 (24-byte scans): an intensity word with an exponent and without its leading bit
    bytes(&mut f, "_FUNC001.DAT")[24..28].copy_from_slice(&((1u32 << 22) | 1).to_le_bytes());
    let r = read(f);
    let n = whole.scans.len();
    assert_eq!(r.losses, Losses::of(n, n - 1, WATERS_DAMAGED));
    assert!(!r
        .scans
        .iter()
        .any(|s| s.id == "function=1 process=0 scan=2"));
    is_part(&r, &whole);
    assert!(
        r.method.contains("function 1: 1 damaged scans left out"),
        "{}",
        r.method
    );
}

/// Zeros in the place of a scan (a download that left a hole) are no scan without points: it is left out and counted.
#[test]
fn a_blank_scan_is_left_out_and_counted() {
    let whole = read(flags_folder(0x4C));
    let mut f = flags_folder(0x4C);
    bytes(&mut f, "_FUNC001.DAT")[24..48].fill(0);
    let r = read(f);
    let n = whole.scans.len();
    assert_eq!(r.losses, Losses::of(n, n - 1, WATERS_DAMAGED));
    is_part(&r, &whole);
}

#[test]
fn an_index_cut_inside_a_row_reads_its_whole_rows() {
    let whole = read(flags_folder(0x4C));
    let mut f = flags_folder(0x4C);
    let idx = bytes(&mut f, "_FUNC002.IDX");
    let rows = idx.len() / 22;
    idx.truncate(idx.len() - 5);
    let r = read(f);
    // cut at a whole row, the DAT going on past it: the same read
    let mut g = flags_folder(0x4C);
    let idx = bytes(&mut g, "_FUNC002.IDX");
    idx.truncate(idx.len() - 22);
    let at_row = read(g);
    assert_eq!(
        (at_row.losses, at_row.scans.len()),
        (r.losses, r.scans.len())
    );
    let n1 = of_function(&whole, 1).len();
    // the cut row is lost, the rows before it read as in the whole folder
    assert_eq!(r.losses, Losses::of(n1 + rows, n1 + rows - 1, TRUNCATED));
    assert_eq!(r.scans.len(), n1 + rows - 1);
    assert_eq!(of_function(&r, 2).len(), rows - 1);
    is_part(&r, &whole);
    assert!(
        r.method.contains(&format!(
            "_FUNC002.IDX cut short, {} whole scans read",
            rows - 1
        )),
        "{}",
        r.method
    );
}

#[test]
fn a_function_list_cut_at_a_whole_record_leaves_out_the_rest() {
    let whole = read(flags_folder(0x4C));
    let mut f = flags_folder(0x4C);
    bytes(&mut f, "_FUNCTNS.INF").truncate(416);
    let r = read(f);
    let (n1, n2) = (of_function(&whole, 1).len(), of_function(&whole, 2).len());
    assert_eq!(r.losses, Losses::of(n1 + n2, n1, WATERS_DAMAGED));
    is_part(&r, &whole);
    assert!(
        r.method
            .contains("1 functions past the end of _FUNCTNS.INF"),
        "{}",
        r.method
    );
}

#[test]
fn a_calibration_line_cut_leaves_out_its_function_never_uncalibrated() {
    // function 2 stored uncalibrated (0x18): without its line its m/z would be wrong
    let whole = read(flags_folder(0x18));
    let mut f = flags_folder(0x18);
    let (a, b) = FLAGS_CAL;
    let cut = format!(
        "$$ Acquired Name: FLAGS_001\r\n$$ Cal Function 1: {a},{b},T1\r\n$$ Cal Function 2: {a},1.00"
    );
    *bytes(&mut f, "_HEADER.TXT") = cut.clone().into_bytes();
    let r = read(f);
    let (n1, n2) = (of_function(&whole, 1).len(), of_function(&whole, 2).len());
    assert_eq!(r.losses, Losses::of(n1 + n2, n1, WATERS_DAMAGED));
    is_part(&r, &whole);
    assert!(
        r.method.contains("no whole Cal Function line"),
        "{}",
        r.method
    );
    // stored calibrated (0x4C), function 2 needs no line: its m/z are those of the whole folder
    let whole = read(flags_folder(0x4C));
    let mut f = flags_folder(0x4C);
    *bytes(&mut f, "_HEADER.TXT") = cut.into_bytes();
    let r = read(f);
    assert_eq!(r.losses.lost(), 0);
    is_part(&r, &whole);
}

#[test]
fn a_folder_with_nothing_left_is_still_refused() {
    let mut f = flags_folder(0x4C);
    // both indexes cut inside their first row: no whole row is left
    for k in ["_FUNC001.IDX", "_FUNC002.IDX"] {
        bytes(&mut f, k).truncate(5);
    }
    let e = mzlab_lettori::open_bare(file_set(f), &Limits::sito())
        .err()
        .expect("refused");
    assert_eq!(e.key, "err.file.indexCut");
}

/// `_CHROMS.INF` with traces `names` and their `_CHROnnn.DAT` (8-byte points after a 128-byte head).
fn with_traces(f: &mut Files, names: &[&str]) {
    let mut inf = vec![0u8; 128];
    for n in names {
        let mut r = vec![0u8; 85];
        let t = format!("{n}\0$CC$,1.0,0,0,100,psi");
        r[4..4 + t.len()].copy_from_slice(t.as_bytes());
        inf.extend(r);
    }
    f.push(("_CHROMS.INF".into(), inf));
    for k in 1..=names.len() {
        let mut d = vec![0u8; 128];
        for i in 0..5 {
            d.extend((i as f32 * 0.5).to_le_bytes());
            d.extend((100.0f32 + i as f32).to_le_bytes());
        }
        f.push((format!("_CHRO{k:03}.DAT"), d));
    }
}

#[test]
fn an_unreadable_analog_trace_leaves_out_that_trace_only() {
    let mut f = flags_folder(0x4C);
    with_traces(&mut f, &["Pressure A", "Pressure B"]);
    let whole = read(f.clone());
    assert!(
        whole.chroms.iter().any(|c| c == "Pressure B"),
        "{:?}",
        whole.chroms
    );
    // the second trace's member says it holds more bytes than the small members may: it cannot be read
    let mut fs = file_set(f);
    let m: &mut Member = fs
        .members
        .iter_mut()
        .find(|m| m.name.ends_with("_CHRO002.DAT"))
        .unwrap();
    m.dim = 9 << 20;
    let r = read_set(fs);
    assert_eq!(r.losses, whole.losses);
    assert_eq!(r.scans.len(), whole.scans.len());
    let want: Vec<_> = whole
        .chroms
        .iter()
        .filter(|c| *c != "Pressure B")
        .cloned()
        .collect();
    assert_eq!(r.chroms, want);
    assert!(
        r.method
            .contains("1 analog traces unreadable, left out: 2 (Pressure B)"),
        "{}",
        r.method
    );
}

#[test]
fn an_analog_trace_shorter_than_its_header_is_left_out_without_a_panic() {
    let mut f = flags_folder(0x4C);
    with_traces(&mut f, &["Pressure A", "Pressure B"]);
    let m = f.iter_mut().find(|m| m.0 == "_CHRO002.DAT").unwrap();
    m.1.truncate(60);
    let r = read(f);
    assert!(r.chroms.iter().any(|c| c == "Pressure A"), "{:?}", r.chroms);
    assert!(
        !r.chroms.iter().any(|c| c == "Pressure B"),
        "{:?}",
        r.chroms
    );
}

/// The points of trace `id` in the folder `f`, and its method text.
fn trace_of(f: Files, id: &str) -> (Vec<f64>, Vec<f64>, String) {
    let mut l = mzlab_lettori::open_bare(file_set(f), &Limits::sito()).unwrap();
    l.chromatograms(0).unwrap();
    let c = l.chromatogram(0, id).unwrap();
    (c.time.clone(), c.intensity.clone(), l.method(0).unwrap())
}

#[test]
fn whole_analog_traces_say_nothing() {
    let mut f = flags_folder(0x4C);
    with_traces(&mut f, &["Pressure A", "Pressure B"]);
    let (time, _, method) = trace_of(f, "Pressure B");
    assert_eq!(time, [0.0, 0.5, 1.0, 1.5, 2.0]);
    assert!(!method.contains("analog trace"), "{method}");
}

/// A pressure in psi is in pascal, as from the other makers: the mzML has a term for that unit only.
#[test]
fn a_pressure_is_in_pascal() {
    let mut f = flags_folder(0x4C);
    with_traces(&mut f, &["Pressure A"]);
    let mut l = mzlab_lettori::open_bare(file_set(f), &Limits::sito()).unwrap();
    let c = l.chromatogram(0, "Pressure A").unwrap();
    assert_eq!(c.unit, "pascal");
    assert!(
        (c.intensity[0] - 689_475.729).abs() < 0.01,
        "{}",
        c.intensity[0]
    );
}

#[test]
fn a_missing_analog_trace_is_named() {
    let mut f = flags_folder(0x4C);
    with_traces(&mut f, &["Pressure A", "Pressure B"]);
    f.retain(|m| m.0 != "_CHRO001.DAT");
    let (time, _, method) = trace_of(f, "Pressure B");
    assert_eq!(time.len(), 5);
    assert!(
        method.contains("analog trace 1 (Pressure A): _CHRO001.DAT missing"),
        "{method}"
    );
}

#[test]
fn a_cut_analog_trace_says_where_it_ends() {
    // 100 points a trace, a point every 0.5 min; the second is cut at a whole point, then inside one
    for (len, want) in [
        (128 + 8 * 40, "ends at 19.50 min, the longest at 49.50 min"),
        (128 + 8 * 99 + 3, "cut inside a point after 49.00 min"),
    ] {
        let mut f = flags_folder(0x4C);
        with_traces(&mut f, &["Pressure A", "Pressure B"]);
        for k in 1..=2 {
            let d = bytes(&mut f, &format!("_CHRO00{k}.DAT"));
            d.truncate(128);
            for i in 0..100 {
                d.extend((i as f32 * 0.5).to_le_bytes());
                d.extend(100.0f32.to_le_bytes());
            }
        }
        bytes(&mut f, "_CHRO002.DAT").truncate(len);
        let (time, _, method) = trace_of(f, "Pressure B");
        assert_eq!(time.len(), (len - 128) / 8);
        assert!(
            method.contains(&format!("analog trace 2 (Pressure B): {want}")),
            "{method}"
        );
        assert!(!method.contains("analog trace 1"), "{method}");
    }
}

#[test]
fn a_damaged_time_leaves_out_its_own_point_only() {
    for (at, bad, time, kept) in [
        (
            2,
            9.0e9f32,
            vec![0.0, 0.5, 1.5, 2.0],
            vec![100.0, 101.0, 103.0, 104.0],
        ),
        (
            2,
            -7.0,
            vec![0.0, 0.5, 1.5, 2.0],
            vec![100.0, 101.0, 103.0, 104.0],
        ),
        (
            2,
            f32::NAN,
            vec![0.0, 0.5, 1.5, 2.0],
            vec![100.0, 101.0, 103.0, 104.0],
        ),
        (
            4,
            9.0e9,
            vec![0.0, 0.5, 1.0, 1.5],
            vec![100.0, 101.0, 102.0, 103.0],
        ),
    ] {
        let mut f = flags_folder(0x4C);
        with_traces(&mut f, &["Pressure A", "Pressure B"]);
        let o = 128 + 8 * at;
        bytes(&mut f, "_CHRO002.DAT")[o..o + 4].copy_from_slice(&bad.to_le_bytes());
        let (t, v, method) = trace_of(f, "Pressure B");
        // the file is in psi, the trace in pascal
        let kept: Vec<f64> = kept.iter().map(|y| y * 6_894.757_293_168).collect();
        assert_eq!((t, v), (time, kept), "point {at} at {bad}");
        assert!(
            method.contains("analog trace 2 (Pressure B): 1 damaged points left out"),
            "{method}"
        );
    }
}

#[test]
fn a_list_shorter_than_the_traces_is_told() {
    let mut f = flags_folder(0x4C);
    with_traces(&mut f, &["Pressure A", "Pressure B"]);
    bytes(&mut f, "_CHROMS.INF").truncate(128 + 85);
    let (_, _, method) = trace_of(f.clone(), "Pressure A");
    assert!(
        method.contains("_CHROMS.INF lists 1 analog traces, left out: _CHRO002.DAT"),
        "{method}"
    );
    f.retain(|m| m.0 != "_CHROMS.INF");
    assert!(read(f.clone())
        .method
        .contains("_CHROMS.INF missing, left out: _CHRO001.DAT, _CHRO002.DAT"));
    // a gap in the numbers does not hide the traces after it
    f.retain(|m| m.0 != "_CHRO001.DAT");
    assert!(read(f)
        .method
        .contains("_CHROMS.INF missing, left out: _CHRO002.DAT"));
}

#[test]
fn a_header_cut_before_cal_function_leaves_out_the_uncalibrated_function() {
    let mut all_scan = flags_folder(0x18);
    // Cut mid-line on the first header line, before any `$$ Cal Function` line appears.
    *bytes(&mut all_scan, "_HEADER.TXT") = b"$$ Acquired Name: FL".to_vec();
    let e = mzlab_lettori::open_bare(file_set(all_scan), &Limits::sito())
        .err()
        .expect("refused when no scanning function has a whole calibration line");
    assert_eq!(e.key, "err.file.headerCut");

    // With an MRM function alongside the scanning one, the MRM channels still load cleanly.
    let mut mixed = folder_file();
    *bytes(&mut mixed, "_HEADER.TXT") = b"$$ Acquired Name: SY".to_vec();
    let r = read(mixed);
    assert_eq!(r.losses, Losses::of(3, 0, WATERS_DAMAGED));
    assert!(
        r.chroms.iter().any(|c| c.contains("200.1")),
        "{:?}",
        r.chroms
    );
    assert!(
        r.method.contains("no whole Cal Function line"),
        "{}",
        r.method
    );
}

#[test]
fn a_subnormal_channel_mz_in_functns_inf_is_reported() {
    let mut f = folder_file();
    // Function 2 is the second 416-byte record; slot 0 Q1 sits at offset 0xA0.
    let at = 416 + 0xA0;
    bytes(&mut f, "_FUNCTNS.INF")[at..at + 4].copy_from_slice(&6.0e-34f32.to_le_bytes());
    let r = read(f);
    assert!(
        r.method.contains("invalid m/z in _FUNCTNS.INF"),
        "{}",
        r.method
    );
}

/// `f` with the last bytes of the file `name`, from `at` on, never written.
fn unwritten(f: &Files, name: &str, at: usize) -> Files {
    let mut f = f.clone();
    bytes(&mut f, name)[at..].fill(0);
    f
}

/// The scans at the end of an index that was not written to its end have points but no time: they are lost, never read at 0 minutes.
#[test]
fn a_scan_whose_time_was_never_written_is_lost() {
    let whole = read(folder_file());
    assert!(!whole.losses.partial());
    for (index, len) in [("_FUNC001.IDX", 3), ("_FUNC002.IDX", 3)] {
        // the count and the TIC of the last row are there, its time is not, whole or in its upper bytes
        for at in [56, 58] {
            let r = read(unwritten(&folder_file(), index, at));
            assert!(r.losses.partial(), "{index} from {at}");
            let told = format!("1 of {len} scans damaged in {index}, left out");
            assert!(r.method.contains(&told), "{}", r.method);
            is_part(&r, &whole);
        }
    }
}

/// A channel of no counts is common, a scan of no counts next to a TIC is not.
#[test]
fn a_transition_scan_that_was_never_written_is_lost() {
    for at in [0, 1, 9] {
        let r = read(unwritten(&folder_file(), "_FUNC002.DAT", at));
        let told = "function 2: 3 damaged scans left out";
        let told = if at == 9 {
            "function 2: 2 damaged scans left out"
        } else {
            told
        };
        assert!(r.method.contains(told), "from {at}: {}", r.method);
    }
}

#[test]
fn the_side_files_that_were_never_written_to_their_end_are_told() {
    let mut f = folder_file();
    with_traces(&mut f, &["Pressure A", "Pressure B"]);
    let whole = read(f.clone());
    let told = |f: Files, what: &str| {
        assert!(!whole.method.contains(what), "{}", whole.method);
        let r = read(f);
        assert!(r.method.contains(what), "{what}: {}", r.method);
    };
    // the products of the two channels of function 2
    told(
        unwritten(&f, "_FUNCTNS.INF", 416 + 0x120),
        "function 2: 2 channels without Q3 in _FUNCTNS.INF",
    );
    // from the name of the second trace on, and from its scale on
    for at in [128 + 85, 128 + 85 + 22] {
        told(
            unwritten(&f, "_CHROMS.INF", at),
            "no name, scale or unit for analog traces 2",
        );
    }
    // every point, and the last three
    for (at, n) in [(0, 5), (128 + 16, 3)] {
        let what = format!("{n} damaged points left out");
        told(unwritten(&f, "_CHRO001.DAT", at), &what);
    }
    // a header that ends at the end of a line, before the line of the calibration
    let mut cut = f.clone();
    let header = bytes(&mut cut, "_HEADER.TXT");
    let at = header.windows(6).position(|w| w == b"$$ Cal").unwrap();
    header.truncate(at);
    told(cut, "function 1: no calibration line in _HEADER.TXT");
}
