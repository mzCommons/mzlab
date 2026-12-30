//! A polymer in the suspect list of `screen.suspects`: the oligomers of an invented unit in an invented table, with one missing, among random ions; then the same
//! table without them. No row of a parent exists.

use mzlab_core::elements::{mass, parse_formula};
use mzlab_core::json::{parse, Value};
use mzlab_feat::facts::FileFacts;
use mzlab_feat::flow_screen_suspects::{screen_text, Params};
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_table, Origin};
use mzlab_feat::table::{Aligned, CELL_DETECTED};

const PROTON: f64 = 1.007_276_466;

fn table(rows: &[(f64, f64)]) -> Vec<u8> {
    let mut t = Aligned::with_capacity(1, rows.len());
    for (mz, rt) in rows {
        t.mz.push(*mz);
        t.rt.push(*rt);
        t.area.push(1000.0);
        t.height.push(100.0);
        t.apex_rt.push(*rt as f32);
        t.width.push(0.2);
        t.state.push(CELL_DETECTED);
    }
    let origin = Origin {
        inputs: vec![("a.mzML".into(), "ab".repeat(32))],
        facts: vec![FileFacts {
            polarity: 1,
            resolution: 60000.0,
            ..FileFacts::default()
        }],
        ..Origin::default()
    };
    write_table(&t, &Recipe::default(), &origin)
}

fn screen(csv: &str, rows: &[(f64, f64)]) -> Result<Value, mzlab_core::error::Error> {
    screen_as("[M+H]+", csv, rows)
}

fn screen_as(
    adducts: &str,
    csv: &str,
    rows: &[(f64, f64)],
) -> Result<Value, mzlab_core::error::Error> {
    let p = Params::from_params(&[("adducts".into(), Value::Str(adducts.into()))]);
    let list = [("list.csv", csv.as_bytes())];
    let text = screen_text(&p, &table(rows), (&list, &[]), None, &[])?;
    Ok(parse(text.as_bytes()).unwrap())
}

fn ion(formula: &str) -> f64 {
    mass(&parse_formula(formula).unwrap()) + PROTON
}

/// Ions with a mass defect between the one of chlorinated and the one of aliphatic molecules, from a fixed linear generator.
fn noise(count: usize, mut seed: u64) -> Vec<(f64, f64)> {
    let mut next = || {
        seed = (seed.wrapping_mul(6_364_136_223_846_793_005)).wrapping_add(1_442_695_040_888_963);
        (seed >> 33) as f64 / (1u64 << 31) as f64
    };
    (0..count)
        .map(|_| {
            let m = 150.0 + (next() * 650.0).floor();
            (m + next() * m * 0.0007, 1.0 + next() * 15.0)
        })
        .collect()
}

fn names(v: &Value) -> Vec<String> {
    let hits = v.get("hits").unwrap().arr();
    hits.iter()
        .flat_map(|h| h.get("candidates").unwrap().arr())
        .map(|c| c.get("name").unwrap().str().unwrap().to_string())
        .collect()
}

/// Per series: how many members, the missing lengths and the kinds as text.
fn series(v: &Value) -> Vec<(Vec<i64>, Vec<i64>, String)> {
    let ints = |v: &Value| v.f64().unwrap() as i64;
    let of = |s: &Value| {
        let kinds = s.get("kinds").unwrap().arr().iter().map(|k| {
            let text = |n: &str| k.get(n).unwrap().str().unwrap().to_string();
            format!(
                "{}{}{}",
                text("ends"),
                text("loss"),
                ints(k.get("times").unwrap())
            )
        });
        (
            (s.get("members").unwrap().arr().iter())
                .map(|m| ints(m.get("n").unwrap()))
                .collect(),
            s.get("missing").unwrap().arr().iter().map(ints).collect(),
            kinds.collect::<Vec<_>>().join("|"),
        )
    };
    v.get("series").unwrap().arr().iter().map(of).collect()
}

/// `C3H5ClO`, invented: n from 3 to 8 without 6, ends H/OH and H/acid.
fn oligomers() -> Vec<(f64, f64)> {
    let mut out = vec![];
    for n in [3u32, 4, 5, 7, 8] {
        let f = |o: u32| format!("C{}H{}Cl{n}O{}", 3 * n, 5 * n + 2, n + o);
        out.push((ion(&f(1)), 2.0 + f64::from(n)));
        // the acid keeps one H less at its end than the alcohol has in all
        out.push((
            ion(&format!("C{}H{}Cl{n}O{}", 3 * n, 5 * n, n + 2)),
            2.5 + f64::from(n),
        ));
    }
    out
}

const LIST: &str = "name,smiles,n,ends\nPolyx,*CC(CCl)O*,3-8,H/OH;H/acid\n";

#[test]
fn the_oligomers_are_found_without_a_parent_and_a_missing_one_is_said() {
    let random = noise(600, 7);
    let mut rows = random.clone();
    rows.extend(oligomers());
    let v = screen(LIST, &rows).unwrap();
    let found = series(&v);
    let long: Vec<_> = found.iter().filter(|s| s.0.len() == 5).collect();
    assert_eq!(long.len(), 2, "{found:?}");
    for (s, kind) in long.iter().zip(["H, OH0", "H, acid0"]) {
        assert_eq!((&s.0[..], &s.1[..]), (&[3, 4, 5, 7, 8][..], &[6][..]));
        assert_eq!(s.2, kind);
    }
    assert_eq!(found.len(), 2, "no series by chance");
    // the random ions alone: no series, and the step ends well
    assert!(series(&screen(LIST, &random).unwrap()).is_empty());
}

/// 40 tables of 1000 random ions against the widest search (15 pairs of ends, three losses): how often chance makes a series.
#[test]
fn chance_rarely_makes_a_series() {
    let csv = "name,smiles,n,loss\nPolyx,*CC(CCl)O*,3-8,HCl\n";
    let (mut hits, mut short, mut long) = (0, 0, 0);
    for seed in 0..40 {
        let v = screen(csv, &noise(1000, seed + 100)).unwrap();
        hits += v.get("hits").unwrap().arr().len();
        for s in series(&v) {
            if s.0.len() > 3 {
                long += 1;
            } else {
                short += 1;
            }
        }
    }
    eprintln!("40 random tables: {hits} hits by mass, {short} series of 3 members, {long} longer");
    assert!(hits > 200, "the mass alone does fit random ions: {hits}");
    assert!(long <= 2 && short <= 20, "{short} short, {long} long");
}

#[test]
fn a_loss_and_ends_of_one_formula_are_all_shown() {
    let csv = "name,repeat_unit,n,ends,loss\nPolyx,C2H3Cl,4-6,H/H;OH/alkene;H/carbonyl,HCl:2\n";
    let rows: Vec<_> = [4u32, 5, 6]
        .iter()
        .flat_map(|&n| {
            [
                (
                    ion(&format!("C{}H{}Cl{}", 2 * n, 3 * n, n - 2)),
                    12.0 - f64::from(n),
                ),
                (ion(&format!("C{}H{}Cl{n}O", 2 * n, 3 * n)), f64::from(n)),
            ]
        })
        .collect();
    let v = screen(csv, &rows).unwrap();
    let names = names(&v);
    for want in [
        "Polyx n=4 (H, H) \u{2212}2 HCl",
        "Polyx n=4 (H, carbonyl)",
        "Polyx n=4 (OH, alkene)",
    ] {
        assert!(names.iter().any(|n| n == want), "{want}: {names:?}");
    }
    let found = series(&v);
    assert!(found.iter().any(|s| s.2 == "H, carbonyl0|OH, alkene0"));
    assert!(found.iter().any(|s| s.2.contains("H, HHCl2")));
}

#[test]
fn a_row_that_cannot_be_read_says_what_and_where() {
    let key = |row: &str| {
        let e = screen(
            &format!("name,smiles,n,ends,loss\n{row}\n"),
            &[(200.0, 1.0)],
        )
        .unwrap_err();
        let of = |n: &str| e.params.iter().find(|p| p.0 == n).map(|p| p.1.clone());
        (e.key, of("line"), of("value"))
    };
    let polymer = |v: &str| ("err.suspects.polymer", Some("2".into()), Some(v.into()));
    assert_eq!(key("P,*CC*,8-3,,"), polymer("8-3"));
    assert_eq!(key("P,*CC*,3-8,H+OH,"), polymer("H+OH"));
    assert_eq!(key("P,*CC*,3-8,H/zz,"), polymer("zz"));
    assert_eq!(key("P,*C?C*,3-8,,"), polymer("*C?C*"));
    assert_eq!(key("P,*CC*,1-500,,H2:100").0, "err.suspects.polymerLimit");
}

#[test]
fn a_list_of_compounds_has_no_series_and_a_row_with_stars_and_a_formula_stays_a_compound() {
    let csv = "name,smiles,formula\nCut,*CC*,C10H14O2\n";
    let v = screen(csv, &[(ion("C10H14O2"), 4.0)]).unwrap();
    assert_eq!(names(&v), ["Cut"]);
    assert!(v.get("series").is_none());
}

/// Lengths 5 and 6 are seen only with sodium: 5 at its place in the series, 6 far from it. Only 6 is missing.
#[test]
fn a_length_another_adduct_gives_is_not_missing() {
    let sodium = 22.989_218 - PROTON;
    let unit = |n: u32| ion(&format!("C{}H{}Cl{n}O{}", 3 * n, 5 * n + 2, n + 1));
    let mut rows: Vec<_> = [3u32, 4, 7, 8]
        .iter()
        .map(|&n| (unit(n), 2.0 + f64::from(n)))
        .collect();
    rows.extend([(unit(5) + sodium, 7.1), (unit(6) + sodium, 14.0)]);
    let csv = "name,smiles,n,ends\nPolyx,*CC(CCl)O*,3-8,H/OH\n";
    let v = screen_as("[M+H]+,[M+Na]+", csv, &rows).unwrap();
    let s = &v.get("series").unwrap().arr()[0];
    let int = |v: &Value, k: &str| v.get(k).unwrap().f64().unwrap();
    assert_eq!(series(&v)[0].0, [3, 4, 7, 8]);
    assert_eq!(series(&v)[0].1, [6]);
    let there = s.get("elsewhere").unwrap().arr();
    assert_eq!((there.len(), int(&there[0], "n")), (1, 5.0));
    assert_eq!(there[0].get("adduct").unwrap().str(), Some("[M+Na]+"));
    // with one adduct the text is the one of before
    let one = screen(csv, &rows).unwrap();
    assert_eq!(series(&one)[0].1, [5, 6]);
    assert!(one.get("series").unwrap().arr()[0]
        .get("elsewhere")
        .is_none());
}
