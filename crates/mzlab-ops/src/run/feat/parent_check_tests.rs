use super::*;
use mzlab_feat::table::{CELL_DETECTED, CELL_FILLED};

#[test]
fn only_observations_can_stop_a_series() {
    let mut t = Aligned::with_capacity(4, 1);
    t.mz.push(100.0);
    t.rt.push(1.0);
    t.area.extend([20., 30., 2., 1.]);
    t.state.extend([CELL_DETECTED; 4]);
    let r = TpRoles {
        t0: vec![0],
        blank: vec![1],
        treated: vec![2, 3],
        minutes: vec![0., f64::NAN, 1., 2.],
        ..Default::default()
    };
    let resolve = |t: &Aligned, rt| check(t, t.mz[0], 0.001, rt, &r, false).map_err(|e| e.key);
    assert_eq!(resolve(&t, None).unwrap_err(), "err.flow.link.parentBlank");
    t.state[1] = CELL_FILLED;
    assert_eq!(resolve(&t, None).unwrap(), 1.);
    t.area = vec![20., 30., 20., 20.];
    assert_eq!(
        resolve(&t, Some(1.)).unwrap_err(),
        "err.flow.link.parentFlat"
    );
    assert_eq!(
        resolve(&t, Some(3.)).unwrap_err(),
        "err.flow.link.parentRetention"
    );
    t.mz.push(t.mz[0]);
    t.rt.push(1.2);
    t.state.extend([CELL_DETECTED; 4]);
    t.area.extend([50., 1., 10., 5.]);
    // two comparable rows no longer stop the run: the one nearest the given time, else the strongest, is taken
    assert_eq!(resolve(&t, Some(1.)).unwrap(), 1.);
    assert_eq!(resolve(&t, Some(1.4)).unwrap(), 1.4);
    let unit = |t: &Aligned| check(t, t.mz[1], OFFSET_MAX, None, &r, true);
    // the second row has the larger area at time zero
    assert_eq!(unit(&t).unwrap(), 1.2);
    t.mz[1] += OFFSET_MAX / 2.;
    assert_eq!(unit(&t).unwrap(), t.rt[1]);
    t.mz[1] = t.mz[0];
    t.rt[1] = 4.;
    t.height = vec![1.; 8];
    t.width = vec![0.2; 8];
    t.apex_rt = vec![1., 1., 1., 1., 4., 4., 4., 4.];
    let bytes = mzlab_feat::store::write_table(
        &t,
        &mzlab_feat::recipe::Recipe::default(),
        &Default::default(),
    );
    let c = super::resolve(&bytes, t.mz[0], None, &r, None).unwrap();
    assert_eq!((c.rt, c.others, c.given), (4.0, vec![1.0], false));
    let c = super::resolve(&bytes, t.mz[0], Some(4.), &r, None).unwrap();
    assert_eq!((c.rt, c.others, c.given), (4.0, vec![], true));
    // a given time that lands on a flat series still stops the run
    let e = super::resolve(&bytes, t.mz[0], Some(1.), &r, None).unwrap_err();
    assert_eq!(e.key, "err.flow.link.parentFlat");
}

/// Two rows of the same mass, apart in time, with these areas at time zero and one treated file.
fn rivals(first: f64, second: f64) -> (Aligned, TpRoles) {
    let mut t = Aligned::with_capacity(2, 2);
    for (rt, start, end) in [(5.0, first, first / 4.0), (7.5, second, second * 3.0)] {
        t.mz.push(100.0);
        t.rt.push(rt);
        t.area.extend([start, end]);
        t.state.extend([CELL_DETECTED; 2]);
    }
    let r = TpRoles {
        t0: vec![0],
        treated: vec![1],
        minutes: vec![0., 10.],
        ..Default::default()
    };
    (t, r)
}

#[test]
fn a_trace_of_the_same_mass_does_not_stop_the_search() {
    for (first, second, rt) in [(1000., 100., 5.0), (3., 1000., 7.5)] {
        let (t, r) = rivals(first, second);
        for unit in [false, true] {
            assert_eq!(check(&t, 100.0, 0.001, None, &r, unit).unwrap(), rt);
        }
    }
}

#[test]
fn comparable_rows_take_the_strongest_and_name_the_others() {
    let (t, r) = rivals(1000., 101.);
    let c = pick(&t, 100.0, 0.001, None, &r, (false, None)).unwrap();
    assert_eq!((c.rt, c.others, c.given), (5.0, vec![7.5], false));
    // the other row is the one the user wants: its time goes in the card, and then it is the nearest
    let c = pick(&t, 100.0, 0.001, Some(7.4), &r, (false, None)).unwrap();
    assert_eq!((c.rt, c.given), (7.4, true));
    // the same choice whatever the order of the rows
    let (mut u, _) = rivals(101., 1000.);
    u.rt.swap(0, 1);
    u.area.swap(0, 2);
    u.area.swap(1, 3);
    let c = pick(&u, 100.0, 0.001, None, &r, (false, None)).unwrap();
    assert_eq!((c.rt, c.others), (7.5, vec![5.0]));
}

#[test]
fn rows_absent_from_time_zero_are_never_dominant() {
    let (mut t, r) = rivals(1000., 1.);
    t.state[0] = CELL_FILLED;
    t.state[2] = CELL_FILLED;
    let c = pick(&t, 100.0, 0.001, None, &r, (false, None)).unwrap();
    assert_eq!(c.others.len(), 1);
}

#[test]
fn a_more_distant_unit_ion_cannot_mask_the_selected_rows_controls() {
    let (mut t, mut roles) = rivals(100., 100.);
    t.rt[1] = t.rt[0];
    t.mz[1] += OFFSET_MAX / 2.;
    let ion = t.mz[0] + OFFSET_MAX / 8.;
    let resolve =
        |table: &Aligned, roles: &TpRoles| check(table, ion, OFFSET_MAX, None, roles, true);
    assert_eq!(resolve(&t, &roles).unwrap(), t.rt[0]);
    t.area[1] = t.area[0];
    assert_eq!(
        resolve(&t, &roles).unwrap_err().key,
        "err.flow.link.parentFlat"
    );
    roles.blank = vec![1];
    roles.treated.clear();
    assert_eq!(
        resolve(&t, &roles).unwrap_err().key,
        "err.flow.link.parentBlank"
    );
    t.state[1] = CELL_FILLED;
    assert_eq!(resolve(&t, &roles).unwrap(), t.rt[0]);
}

#[test]
fn a_time_read_before_the_alignment_finds_the_aligned_row() {
    let (mut t, r) = rivals(1000.0, 10.0);
    let ask = |t: &Aligned, at: f64| pick(t, 100.0, 0.001, Some(at), &r, (false, None));
    // the file of time zero ran 0.6 min late: its peak is at 5.6 there and at 5.0 in the table
    t.apex_rt = vec![5.6, 5.0, 8.1, 7.5];
    let c = ask(&t, 5.65).unwrap();
    assert_eq!((c.rt, c.raw, c.given), (5.0, Some(5.65), true));
    // a time that fits the aligned axis is taken as before
    let c = ask(&t, 5.1).unwrap();
    assert_eq!((c.rt, c.raw), (5.1, None));
    // the peak of a treated file, or a filled value, is no proof
    t.apex_rt = vec![5.0, 5.6, 7.5, 7.5];
    let key = |t: &Aligned| ask(t, 5.65).unwrap_err().key;
    assert_eq!(key(&t), "err.flow.link.parentRetention");
    t.apex_rt = vec![5.6, 5.0, 8.1, 7.5];
    t.state[0] = CELL_FILLED;
    assert_eq!(key(&t), "err.flow.link.parentRetention");
}

/// A table of three files (time zero, blank, end of the series): each row is an m/z, a retention time and the three areas.
fn study(rows: &[(f64, f64, [f64; 3])]) -> (Aligned, TpRoles) {
    let mut t = Aligned::with_capacity(3, rows.len());
    for (mz, rt, areas) in rows {
        t.mz.push(*mz);
        t.rt.push(*rt);
        t.area.extend(areas);
        t.state.extend([CELL_DETECTED; 3]);
    }
    let r = TpRoles {
        t0: vec![0],
        blank: vec![1],
        treated: vec![2],
        minutes: vec![0., f64::NAN, 10.],
        ..Default::default()
    };
    (t, r)
}

/// The acceptance numbers of the parent check on made-up studies: 20 clear parents all found, 10 pairs of comparable rows never taken in silence,
/// and an ion that is only background never accepted. The order of the rows changes nothing.
#[test]
fn clear_parents_are_found_and_doubtful_ones_are_said() {
    const ION: f64 = 200.0;
    let both = |rows: &[(f64, f64, [f64; 3])], rt: Option<f64>| {
        let ask = |rows: &[_]| {
            let (t, r) = study(rows);
            pick(&t, ION, ION * 5e-6, rt, &r, (false, None))
                .map(|c| (c.rt, c.others))
                .map_err(|e| e.key)
        };
        let back: Vec<_> = rows.iter().rev().copied().collect();
        let first = ask(rows);
        assert_eq!(first, ask(&back), "{rows:?}");
        first
    };
    for n in 0..5 {
        let (at, strong) = (2.0 + f64::from(n), 1000.0 * f64::from(n + 1));
        let parent = (ION + 1e-4 * f64::from(n), at, [strong, 1.0, strong / 5.0]);
        let clear = [
            // alone, and beside a stronger ion of another mass
            (vec![parent], None),
            (
                vec![parent, (ION + 0.02, at + 0.1, [strong * 9.0, 1.0, strong])],
                None,
            ),
            // a product of the same mass that is a trace at time zero
            (
                vec![parent, (ION, at + 3.0, [strong / 500.0, 0.1, strong])],
                None,
            ),
            // a stronger isomer outside the window of the given time
            (
                vec![parent, (ION, at + 3.0, [strong * 2.0, 1.0, strong])],
                Some(at),
            ),
        ];
        for (rows, rt) in clear {
            let (rt, others) = both(&rows, rt).unwrap();
            assert!((rt - at).abs() < 1e-6 && others.is_empty(), "{rows:?}");
        }
        for share in [0.5, 0.9] {
            let rival = (ION, at + 3.0, [strong * share, 1.0, strong / 9.0]);
            let (_, others) = both(&[parent, rival], None).unwrap();
            assert_eq!(others.len(), 1, "{share}");
        }
        let background = (ION, at, [strong, strong, strong / 5.0]);
        assert_eq!(
            both(&[background], None).unwrap_err(),
            "err.flow.link.parentBlank"
        );
    }
}

/// The bytes of a table of `study` or `rivals`, as `resolve` reads them (one peak per cell, at the retention time of its row).
fn bytes_of(mut t: Aligned) -> Vec<u8> {
    let cells = t.len() * t.n_files;
    t.height = vec![1.; cells];
    t.width = vec![0.2; cells];
    t.apex_rt = (0..cells).map(|i| t.rt[i / t.n_files] as f32).collect();
    mzlab_feat::store::write_table(
        &t,
        &mzlab_feat::recipe::Recipe::default(),
        &Default::default(),
    )
}

/// The ion of the tests below and the m/z of a row `ppm` away from it.
const ION: f64 = 200.0;
fn off(ppm: f64) -> f64 {
    ION * (1.0 + ppm * 1e-6)
}

fn chosen(rows: &[(f64, f64, [f64; 3])], unc: Option<f64>) -> std::result::Result<Chosen, String> {
    let (t, r) = study(rows);
    super::resolve(&bytes_of(t), ION, None, &r, unc).map_err(|e| e.key.to_string())
}

#[test]
fn the_calibration_uncertainty_ranks_comparable_rows_by_mass_error() {
    // the stronger row is 4 ppm off, the weaker 0.5 ppm: within 5 ppm both fit, and without an uncertainty the area decides
    let rows = [
        (off(4.0), 5.0, [1000., 1.0, 100.]),
        (off(0.5), 7.5, [300., 1.0, 100.]),
    ];
    let c = chosen(&rows, None).unwrap();
    assert_eq!((c.rt, c.others, c.mass), (5.0, vec![7.5], None));
    // a calibration good to 1.5 ppm takes the row that fits it, and names the other with its error
    let c = chosen(&rows, Some(1.5)).unwrap();
    assert_eq!((c.rt, c.others), (7.5, vec![5.0]));
    let m = c.mass.unwrap();
    assert_eq!(m.unc, 1.5);
    assert!((m.ppm - 0.5).abs() < 1e-6 && (m.others[0] - 4.0).abs() < 1e-6);
    // good to 6 ppm both fit, and the area decides again
    let c = chosen(&rows, Some(6.0)).unwrap();
    assert_eq!((c.rt, c.others), (5.0, vec![7.5]));
    // the order of the rows changes nothing
    let back = [rows[1], rows[0]];
    assert_eq!(chosen(&back, Some(1.5)).unwrap().rt, 7.5);
    // an empty, negative or wrong value is no uncertainty
    for bad in [f64::NAN, -1.0] {
        let c = chosen(&rows, Some(bad)).unwrap();
        assert_eq!((c.rt, c.mass), (5.0, None));
    }
}

#[test]
fn a_poor_calibration_widens_the_window_of_the_parent() {
    // 8 ppm off: no parent in 5 ppm, the parent when the files are good to 10 ppm
    let rows = [(off(8.0), 5.0, [1000., 1.0, 100.])];
    assert_eq!(chosen(&rows, None).unwrap_err(), "err.flow.link.parent");
    assert_eq!(
        chosen(&rows, Some(3.0)).unwrap_err(),
        "err.flow.link.parent"
    );
    let c = chosen(&rows, Some(10.0)).unwrap();
    assert!((c.mass.unwrap().ppm - 8.0).abs() < 1e-6);
}

#[test]
fn a_chosen_row_still_has_to_pass_the_controls() {
    // the row that fits the calibration is the one the blank covers: the run says so and does not go back to the stronger one
    let mut rows = [
        (off(4.0), 5.0, [1000., 1.0, 100.]),
        (off(0.5), 7.5, [300., 400., 100.]),
    ];
    assert_eq!(
        chosen(&rows, Some(1.5)).unwrap_err(),
        "err.flow.link.parentBlank"
    );
    // the controls change: the blank of that row is small, and the same row is taken
    rows[1].2[1] = 1.0;
    assert_eq!(chosen(&rows, Some(1.5)).unwrap().rt, 7.5);
    // a reconstructed blank is no reason to refuse it
    let (mut t, r) = study(&rows);
    t.area[3 + 1] = 400.0;
    t.state[3 + 1] = CELL_FILLED;
    let bytes = bytes_of(t);
    assert_eq!(
        super::resolve(&bytes, ION, None, &r, Some(1.5)).unwrap().rt,
        7.5
    );
}

#[test]
fn the_opposite_polarity_is_no_parent() {
    // the table holds the [M+H]+ of the parent; the same molecule as [M-H]- is 2.0146 below, and no row has it
    let rows = [(ION, 5.0, [1000., 1.0, 100.])];
    let (t, r) = study(&rows);
    let bytes = bytes_of(t);
    let ask = |mz: f64| super::resolve(&bytes, mz, None, &r, Some(3.0)).map_err(|e| e.key);
    assert!(ask(ION).is_ok());
    assert_eq!(ask(ION - 2.014_55).unwrap_err(), "err.flow.link.parent");
}

#[test]
fn a_hidden_member_is_found_and_never_judged_by_the_row_of_another_ion() {
    // the parent breaks up in the source: it is a member of the row of its fragment, which is strong in the blank
    let (mut t, r) = study(&[(150.0, 5.0, [1000., 900., 100.])]);
    t.member_start = vec![0, 2];
    t.member_mz = vec![150.0, off(1.0)];
    t.member_rt = vec![5.0, 5.5];
    t.member_role = vec![mzlab_feat::table::ROLE_M, mzlab_feat::table::ROLE_ISF];
    let c = pick(&t, ION, ION * 5e-6, None, &r, (false, Some(3.0))).unwrap();
    assert_eq!((c.rt, c.others), (5.5, vec![]));
    assert!((c.mass.unwrap().ppm - 1.0).abs() < 1e-6);
}

/// An mzML of 20 scans whose peaks are the `ions`, and the index of it.
fn index_with(ions: &[f64]) -> mzlab_core::idxread::Index<Vec<u8>> {
    let b64 = |data: &[u8]| {
        const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        data.chunks(3)
            .flat_map(|c| {
                let n = (u32::from(c[0]) << 16)
                    | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
                    | u32::from(*c.get(2).unwrap_or(&0));
                (0..4).map(move |i| {
                    if i <= c.len() {
                        T[(n >> (18 - 6 * i) & 63) as usize] as char
                    } else {
                        '='
                    }
                })
            })
            .collect::<String>()
    };
    let array = |acc: &str, v: &[f64]| {
        let raw: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
        format!(
            r#"<binaryDataArray encodedLength="0"><cvParam cvRef="MS" accession="MS:1000523" name="64-bit float"/><cvParam cvRef="MS" accession="MS:1000576" name="no compression"/><cvParam cvRef="MS" accession="{acc}" name=""/><binary>{}</binary></binaryDataArray>"#,
            b64(&raw)
        )
    };
    let mut x = String::from(
        r#"<?xml version="1.0" encoding="utf-8"?><mzML xmlns="http://psi.ms.info/ms/mzml"><run id="r"><spectrumList count="20">"#,
    );
    for i in 0..20 {
        let rt = 1.0 + f64::from(i) * 0.1;
        let y = vec![1e6; ions.len()];
        x += &format!(
            r#"<spectrum index="{i}" id="scan={}" defaultArrayLength="{}"><cvParam cvRef="MS" accession="MS:1000511" name="ms level" value="1"/><cvParam cvRef="MS" accession="MS:1000127" name="centroid spectrum"/><cvParam cvRef="MS" accession="MS:1000130" name="positive scan"/><cvParam cvRef="MS" accession="MS:1000512" name="filter string" value="FTMS + p ESI Full ms [50.00-1000.00]"/><scanList count="1"><scan><cvParam cvRef="MS" accession="MS:1000016" name="scan start time" value="{rt}" unitCvRef="UO" unitAccession="UO:0000031" unitName="minute"/></scan></scanList><binaryDataArrayList count="2">{}{}</binaryDataArrayList></spectrum>"#,
            i + 1,
            ions.len(),
            array("MS:1000514", ions),
            array("MS:1000515", &y)
        );
    }
    x += "</spectrumList></run></mzML>";
    let mzml = x.into_bytes();
    let mut src = mzml.clone();
    let p = mzlab_core::upload::prepare(&mut src, mzml.len() as u64, "x.mzML").unwrap();
    let bytes = mzlab_core::mzidx::build_mzml_to_vec(&p.table, &mzml, 64 << 20)
        .unwrap()
        .0;
    let n = bytes.len() as u64;
    mzlab_core::idxread::Index::open(bytes, n).unwrap()
}

/// The ions of an invented list of lab background, and the list as `contaminanti.json` writes it.
const LAB: [f64; 8] = [
    149.0233, 279.1591, 391.2843, 445.12, 579.181, 683.4642, 797.5278, 881.2105,
];
fn lab_list() -> Vec<u8> {
    let items: Vec<String> = LAB
        .iter()
        .map(|m| format!(r#"{{"name":"x","z":1,"adduct":"","pol":1,"mz":{m}}}"#))
        .collect();
    format!(r#"{{"lists":[{{"items":[{}]}}]}}"#, items.join(",")).into_bytes()
}

#[test]
fn the_calibration_of_the_files_gives_the_uncertainty_when_the_step_gives_none() {
    let rows = [
        (off(4.0), 5.0, [1000., 1.0, 100.]),
        (off(0.5), 7.5, [300., 1.0, 100.]),
    ];
    let (t, r) = study(&rows);
    let bytes = bytes_of(t);
    let seen: Vec<f64> = LAB.iter().map(|m| m * (1.0 + 0.4e-6)).collect();
    let ask = |lists: &[u8], given: Option<f64>, ions: &[f64]| {
        let mut open = |_: usize| Ok(index_with(ions));
        super::resolve_in(&bytes, ION, None, &r, (given, lists), (3, &mut open)).map_err(|e| e.key)
    };
    let list = lab_list();
    // no list: the strongest row, as without the check
    assert_eq!(ask(&[], None, &seen).unwrap().rt, 5.0);
    // files good to 1 ppm: the row that fits it, said to come from the calibration
    let c = ask(&list, None, &seen).unwrap();
    assert_eq!((c.rt, c.others), (7.5, vec![5.0]));
    let m = c.mass.unwrap();
    assert_eq!((m.from, m.unc), ("calibration", 1.0));
    // a value of the step wins, and the check is not made
    let c = ask(&list, Some(6.0), &seen).unwrap();
    assert_eq!(c.rt, 5.0);
    assert_eq!(c.mass.unwrap().from, "given");
    // files without the reference ions say nothing: the answer of today
    let c = ask(&list, None, &[300.0, 301.0]).unwrap();
    assert_eq!((c.rt, c.mass), (5.0, None));
}

#[test]
fn a_calibration_that_finds_the_parent_widens_the_window_and_one_that_fails_changes_nothing() {
    let (t, r) = study(&[(off(8.0), 5.0, [1000., 1.0, 100.])]);
    let bytes = bytes_of(t);
    let list = lab_list();
    // the files are 8 ppm high: the parent is 8 ppm off and the window has to follow
    let high: Vec<f64> = LAB.iter().map(|m| m * (1.0 + 8e-6)).collect();
    let mut open = |_: usize| Ok(index_with(&high));
    let c = super::resolve_in(&bytes, ION, None, &r, (None, &list), (3, &mut open)).unwrap();
    assert!(c.mass.unwrap().unc >= 8.0);
    // an index that cannot be read leaves the error of today
    let mut broken = |_: usize| -> mzlab_core::error::Result<mzlab_core::idxread::Index<Vec<u8>>> {
        Err(Error::new("error.badIndex"))
    };
    let e = super::resolve_in(&bytes, ION, None, &r, (None, &list), (3, &mut broken)).unwrap_err();
    assert_eq!(e.key, "err.flow.link.parent");
}
