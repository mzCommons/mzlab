//! `features.group@1` charge of the isotope envelopes: one charge per envelope, never per pair. Synthetic envelopes (invented masses, rows that rise and
//! fall together over the files, +-2 ppm of jitter): a doubly charged M, M+0.5017, M+1.0034 is charge 2, 2, 2 with isotope index 0, 1, 2; a singly
//! charged M, M+1.0034, M+2.0067 and a lone +1.0034 pair stay charge 1; the +2 steps of Cl and Br keep their answer; a triply charged envelope is read at 3.
mod version_free;
use version_free::version_free;

use mzlab_core::budget::MemBudget;
use mzlab_core::json::{parse, Value};
use mzlab_feat::ionnet::{group, group_text, params_of, EdgeKind, Grouping, Params};
use mzlab_feat::recipe::Recipe;
use mzlab_feat::table::RowQ;
use mzlab_feat::store::{write_table, Origin};
use mzlab_feat::table::{Aligned, CELL_DETECTED};

const FILES: usize = 8;
const C13: f64 = 1.003_354_8;

/// xorshift64*: the same numbers on every platform.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.next()
    }
}

/// Adds the envelope `offsets` (Da above `mz`, height share of each row) at `rt`; the rows share one level over the files, so they correlate.
fn envelope(t: &mut Aligned, rng: &mut Rng, mz: f64, rt: f64, rows: &[(f64, f64)]) {
    let level: Vec<f64> = (0..FILES).map(|_| rng.range(0.5, 5.0) * 1e5).collect();
    for &(off, share) in rows {
        t.mz.push((mz + off) * (1.0 + rng.range(-2e-6, 2e-6)));
        t.rt.push(rt);
        for &l in &level {
            let h = l * share * rng.range(0.97, 1.03);
            t.area.push(h * 6.0);
            t.height.push(h as f32);
            t.apex_rt.push(rt as f32);
            t.width.push(0.08);
            t.state.push(CELL_DETECTED);
        }
    }
}

fn params(max_charge: &str) -> Params {
    let set = vec![(
        "max_charge".to_string(),
        Value::Num(max_charge.parse().unwrap()),
    )];
    params_of(&set, 1).unwrap().0
}

fn run(t: &Aligned, max_charge: &str) -> Grouping {
    group(t, &params(max_charge))
}

/// The isotope edges of `g` as (a, b, note).
fn iso_edges(g: &Grouping) -> Vec<(usize, usize, &str)> {
    g.edges
        .iter()
        .filter(|e| e.kind == EdgeKind::Isotope)
        .map(|e| (e.a, e.b, e.note.as_str()))
        .collect()
}

/// A row never ends with a charge other than the one of the isotope edge that links it.
fn charges_agree_with_edges(g: &Grouping) {
    for (a, b, note) in iso_edges(g) {
        let z = note
            .split(' ')
            .find_map(|w| w.strip_prefix("z="))
            .and_then(|w| w.parse::<i8>().ok())
            .unwrap();
        assert_eq!((g.charge[a], g.charge[b]), (z, z), "{note}");
    }
}

#[test]
fn a_doubly_charged_envelope_is_read_at_two_in_every_case() {
    let mut rng = Rng(2026);
    let mut t = Aligned::with_capacity(FILES, 3000);
    let n = 1000;
    for i in 0..n {
        let mz = rng.range(300.0, 900.0);
        let rt = 1.0 + i as f64 * 0.3;
        let r1 = 0.000_475 * mz * 2.0;
        let rows = [(0.0, 1.0), (C13 / 2.0, r1), (C13, r1 * 0.3)];
        envelope(&mut t, &mut rng, mz, rt, &rows);
    }
    let g = run(&t, "2");
    let bad: Vec<usize> = (0..n)
        .filter(|&i| {
            let r = 3 * i..3 * i + 3;
            g.charge[r.clone()] != [2, 2, 2] || g.iso[r] != [0, 1, 2]
        })
        .collect();
    assert!(
        bad.is_empty(),
        "{} of {n} envelopes: first {:?}",
        bad.len(),
        &bad[..bad.len().min(5)]
    );
    charges_agree_with_edges(&g);
    // one group per envelope
    assert_eq!(g.group.iter().max(), Some(&(n as u32)));
}

#[test]
fn a_singly_charged_envelope_stays_at_one() {
    let mut rng = Rng(5);
    let mut t = Aligned::with_capacity(FILES, 9);
    for i in 0..3 {
        let mz = 400.0 + 100.0 * i as f64;
        let r1 = 0.000_475 * mz;
        envelope(
            &mut t,
            &mut rng,
            mz,
            2.0 + 0.5 * i as f64,
            &[(0.0, 1.0), (C13, r1), (2.0 * C13, r1 * 0.2)],
        );
    }
    let g = run(&t, "2");
    assert_eq!(g.charge, [1; 9]);
    assert_eq!(g.iso, [0, 1, 2, 0, 1, 2, 0, 1, 2]);
    charges_agree_with_edges(&g);
}

#[test]
fn a_lone_pair_at_one_da_stays_at_one_and_names_both_readings() {
    let mut rng = Rng(11);
    let mut t = Aligned::with_capacity(FILES, 2);
    envelope(&mut t, &mut rng, 500.0, 3.0, &[(0.0, 1.0), (C13, 0.24)]);
    let g = run(&t, "2");
    assert_eq!((g.charge.clone(), g.iso.clone()), (vec![1, 1], vec![0, 1]));
    let e = iso_edges(&g);
    assert_eq!(e.len(), 1);
    let note = e[0].2;
    assert!(
        note.starts_with("13C z=1 dm=") && note.contains("13C2 z=2") && note.contains("z=1 kept"),
        "{note}"
    );
    // with max_charge 1 there is no other reading to name
    assert!(!iso_edges(&run(&t, "1"))[0].2.contains(" or "));
}

#[test]
fn the_plus_two_steps_of_cl_and_br_keep_their_answer() {
    let mut rng = Rng(3);
    let mut t = Aligned::with_capacity(FILES, 6);
    // M, M+1 (13C), M+2 (37Cl) and M, M+2 (81Br)
    envelope(
        &mut t,
        &mut rng,
        400.0,
        2.0,
        &[(0.0, 1.0), (C13, 0.2), (1.997_050, 0.32)],
    );
    envelope(
        &mut t,
        &mut rng,
        600.0,
        4.0,
        &[(0.0, 1.0), (1.997_953, 0.97)],
    );
    let g = run(&t, "2");
    assert_eq!(g.charge, [1; 5]);
    assert_eq!(g.iso, [0, 1, 2, 0, 2]);
    let notes: Vec<&str> = iso_edges(&g).iter().map(|e| e.2).collect();
    assert!(
        notes.iter().any(|n| n.starts_with("37Cl z=1 dm=")),
        "{notes:?}"
    );
    assert!(
        notes.iter().any(|n| n.starts_with("81Br z=1 dm=")),
        "{notes:?}"
    );
    // the +2 steps have one reading: their notes carry no second one
    assert!(notes
        .iter()
        .filter(|n| n.contains("Cl") || n.contains("Br"))
        .all(|n| !n.contains(" or ")));
    charges_agree_with_edges(&g);
}

/// Two bromines: M+2 is about twice M (81Br/79Br 0.9727 each), above the old cap of 1.2; the step is still an isotope, as in the per-file grouping.
#[test]
fn a_dibrominated_envelope_keeps_its_plus_two_step() {
    let mut rng = Rng(5);
    let mut t = Aligned::with_capacity(FILES, 3);
    envelope(
        &mut t,
        &mut rng,
        350.0,
        3.0,
        &[(0.0, 0.51), (1.997_953, 1.0), (2.0 * 1.997_953, 0.49)],
    );
    let g = run(&t, "2");
    assert_eq!(g.iso, [0, 2, 4]);
    assert_eq!(g.charge, [1; 3]);
}

#[test]
fn a_triply_charged_envelope_is_read_at_three() {
    let mut rng = Rng(77);
    let mut t = Aligned::with_capacity(FILES, 40);
    let n = 200;
    for i in 0..n {
        let mz = rng.range(400.0, 900.0);
        let r1 = 0.000_475 * mz * 3.0;
        let rows = [
            (0.0, 1.0),
            (C13 / 3.0, r1),
            (2.0 * C13 / 3.0, r1 * 0.4),
            (C13, r1 * 0.1),
        ];
        envelope(&mut t, &mut rng, mz, 1.0 + i as f64 * 0.3, &rows);
    }
    let g = run(&t, "3");
    for i in 0..n {
        let r = 4 * i..4 * i + 4;
        assert_eq!(
            (&g.charge[r.clone()], &g.iso[r]),
            (&[3i8; 4][..], &[0u8, 1, 2, 3][..]),
            "envelope {i}"
        );
    }
    charges_agree_with_edges(&g);
    // the default max_charge 2 cannot name a third charge: such a row is never given a charge it was not read with
    charges_agree_with_edges(&run(&t, "2"));
}

#[test]
fn a_step_read_at_another_charge_than_its_envelope_is_said() {
    let mut rng = Rng(9);
    let mut t = Aligned::with_capacity(FILES, 3);
    // a half step (charge 2) and a Cl step (charge 1) from the same row: the envelope is read at 2 and the Cl row says what was left out
    envelope(
        &mut t,
        &mut rng,
        450.0,
        2.0,
        &[(0.0, 1.0), (C13 / 2.0, 0.2), (1.997_050, 0.3)],
    );
    let g = run(&t, "2");
    assert_eq!(g.charge, [2, 2, 0]);
    assert_eq!(iso_edges(&g).len(), 1);
    let left: Vec<&str> = g
        .edges
        .iter()
        .filter(|e| e.kind == EdgeKind::Corr && !e.note.is_empty())
        .map(|e| e.note.as_str())
        .collect();
    assert_eq!(left.len(), 1, "{left:?}");
    assert!(
        left[0].starts_with("37Cl z=1 dm=")
            && left[0].ends_with("not used: the envelope is read at z=2"),
        "{left:?}"
    );
    charges_agree_with_edges(&g);
}

/// The table of the parity proof: doubly charged envelopes, a singly charged one, a Cl and a Br step and a lone +1.0034 pair, in eight files.
fn parity_table() -> Vec<u8> {
    let mut rng = Rng(42);
    let mut t = Aligned::with_capacity(FILES, 40);
    for i in 0..8 {
        let mz = 350.0 + 60.0 * i as f64;
        let r1 = 0.000_475 * mz * 2.0;
        envelope(
            &mut t,
            &mut rng,
            mz,
            1.0 + 0.3 * i as f64,
            &[(0.0, 1.0), (C13 / 2.0, r1), (C13, r1 * 0.3)],
        );
    }
    envelope(
        &mut t,
        &mut rng,
        410.0,
        4.0,
        &[(0.0, 1.0), (C13, 0.2), (2.0 * C13, 0.04)],
    );
    envelope(
        &mut t,
        &mut rng,
        520.0,
        4.5,
        &[(0.0, 1.0), (1.997_050, 0.32)],
    );
    envelope(
        &mut t,
        &mut rng,
        610.0,
        5.0,
        &[(0.0, 1.0), (1.997_953, 0.97)],
    );
    envelope(&mut t, &mut rng, 700.0, 5.5, &[(0.0, 1.0), (C13, 0.33)]);
    let origin = Origin {
        inputs: (0..FILES)
            .map(|k| (format!("g{k}.mzML"), format!("{k:02x}").repeat(32)))
            .collect(),
        ..Origin::default()
    };
    write_table(&t, &Recipe::default(), &origin)
}

/// The committed table and text: the shared golden of the engine, the `flowtab` `.wasm` and the CLI (`tests/test_flowtab_group_wasm.py`).
/// `MZLAB_UPDATE_GROUP=1 cargo test -p mzlab-feat --test ionnet_charge` rewrites them.
#[test]
fn the_golden_text_is_the_engine_text() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/group");
    let bytes = parity_table();
    let text = |p: &[(String, Value)]| {
        group_text(p, &bytes, &MemBudget::from_request(0.0))
            .unwrap()
            .text
    };
    let three = vec![("max_charge".to_string(), Value::Num(3.0))];
    if std::env::var_os("MZLAB_UPDATE_GROUP").is_some() {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("z2.mzfeat"), version_free(&bytes)).unwrap();
        std::fs::write(dir.join("z2.json"), text(&[])).unwrap();
        std::fs::write(dir.join("z2_max3.json"), text(&three)).unwrap();
    }
    let read = |n: &str| std::fs::read(dir.join(n)).unwrap();
    assert_eq!(
        read("z2.mzfeat"),
        version_free(&bytes),
        "the committed table is the synthetic one of this test"
    );
    assert_eq!(
        read("z2.json"),
        text(&[]).as_bytes(),
        "MZLAB_UPDATE_GROUP=1 rewrites it"
    );
    assert_eq!(read("z2_max3.json"), text(&three).as_bytes());
    // the golden holds what the rule says: eight doubly charged envelopes of three rows
    let v = parse(&read("z2.json")).unwrap();
    let col = |k: &str| -> Vec<i64> {
        v.get(k)
            .unwrap()
            .arr()
            .iter()
            .map(|x| x.f64().unwrap() as i64)
            .collect()
    };
    assert_eq!(col("charge")[..24], [2; 24]);
    assert_eq!(col("iso")[..6], [0, 1, 2, 0, 1, 2]);
}

/// Only a doubly charged reading of the light row matches the adduct of twice the mass.
fn check_adduct(positive: bool, reverse: bool, charge: u8, doubled: bool) {
    let (mode, single, double, adduct) = if positive {
        ("positive", "[M+H]+", "[M+2H]2+", "[M+K]+")
    } else {
        ("negative", "[M-H]-", "[M-2H]2-", "[M+Cl]-")
    };
    let args = [("polarity".to_string(), Value::Str(mode.into()))];
    let p = params_of(&args, 0).unwrap().0;
    let shift = |name: &str| p.ions.iter().find(|ion| ion.name == name).unwrap().shift;
    let mass = Rng(9836).range(300., 500.);
    let light = mass + shift(single);
    let mut rows = vec![(light, 1.)];
    if charge != 0 {
        rows.push((light + if charge == 1 { 1.997_050 } else { C13 / 2. }, 0.24));
    }
    rows.push((mass * if doubled { 2. } else { 1. } + shift(adduct), 0.52));
    if reverse {
        rows.reverse();
    }
    let n = rows.len();
    let mut t = Aligned::with_capacity(FILES, n);
    for (mz, share) in rows {
        t.mz.push(mz);
        t.rt.push(3.);
        for file in 1..=FILES {
            let h = file as f64 * 1e5 * share;
            t.area.push(h * 6.);
            t.height.push(h as f32);
            t.apex_rt.push(3.);
            t.width.push(0.08);
            t.state.push(CELL_DETECTED);
        }
    }
    let origin = Origin {
        inputs: (0..FILES)
            .map(|k| (format!("g{k}.mzML"), format!("{k:02x}").repeat(32)))
            .collect(),
        ..Origin::default()
    };
    let bytes = write_table(&t, &Recipe::default(), &origin);
    let result = group_text(&args, &bytes, &MemBudget::from_request(0.)).unwrap();
    let v = parse(result.text.as_bytes()).unwrap();
    let col = |key: &str| v.get(key).unwrap().arr();
    let (a, b) = if reverse { (n - 1, 0) } else { (0, n - 1) };
    assert_eq!(col("id").len(), n);
    assert_eq!(col("charge")[a], Value::Num(charge.into()));
    let edges = |kind: &str| {
        col("edges")
            .iter()
            .filter(|e| e.get("EdgeType").unwrap().str() == Some(kind))
            .collect::<Vec<_>>()
    };
    let isotopes = edges("MS1 isotope");
    assert_eq!(isotopes.len(), usize::from(charge != 0));
    if charge != 0 {
        assert_eq!(col("group")[a], col("group")[1]);
        assert_eq!(col("charge")[a], col("charge")[1]);
        assert!(isotopes[0]
            .get("Annotation")
            .unwrap()
            .str()
            .unwrap()
            .contains(if charge == 1 { "37Cl z=1" } else { "13C z=2" }));
    }
    let matched = charge != 1 || !doubled;
    assert_eq!(edges("MS1 annotation").len(), usize::from(matched));
    assert_eq!(col("group")[a] == col("group")[b], matched);
    assert_eq!(
        col("ion")[a].str(),
        matched.then_some(if doubled { double } else { single })
    );
    assert_eq!(col("ion")[b].str(), matched.then_some(adduct));
}

#[test]
fn single_charge_excludes_incompatible_adducts() {
    for positive in [true, false] {
        for reverse in [false, true] {
            check_adduct(positive, reverse, 1, true);
        }
    }
}

#[test]
fn compatible_and_unknown_charges_allow_adducts() {
    for positive in [true, false] {
        for reverse in [false, true] {
            check_adduct(positive, reverse, 1, false);
            check_adduct(positive, reverse, 2, true);
            check_adduct(positive, reverse, 0, true);
        }
    }
}

/// A family table (the default of `features.align`) holds one row per envelope and keeps its charge: a row read as 2+ there is never a singly
/// charged species, though no isotope row is left for the step to see. Without it the pair reads as `[M+H]+` and `[2M+Na]+` of half the mass.
#[test]
fn the_charge_of_the_table_bounds_the_species_without_isotope_rows() {
    let mut rng = Rng(21);
    let mut t = Aligned::with_capacity(FILES, 2);
    let neutral = 600.3;
    let two = neutral / 2.0 + 1.007_276;
    envelope(&mut t, &mut rng, two, 2.0, &[(0.0, 1.0)]);
    envelope(&mut t, &mut rng, neutral + 22.989_218, 2.0, &[(0.0, 1.0)]);
    let level: Vec<f32> = t.height[..FILES].to_vec();
    t.height[FILES..].copy_from_slice(&level);
    for z in [2, 1] {
        t.meta.push(&RowQ {
            charge: z,
            ..RowQ::NONE
        });
    }
    let g = run(&t, "2");
    let names: Vec<&str> = g
        .ion
        .iter()
        .map(|i| i.map_or("", |i| params("2").ions[i].name))
        .collect();
    assert_eq!(names, ["[M+2H]2+", "[M+Na]+"]);
    assert_eq!(g.charge, [2, 1]);
    assert!((g.neutral[0] - neutral).abs() < 0.005, "{}", g.neutral[0]);
}
