//! Benchmark of the unit-resolution feature chain on a synthetic QTRAP-like Q1 profile with ground truth and decoys (`tools/lr_synthetic.py`, run into a
//! temp dir; skipped without python3 and numpy, `MZLAB_GOLDEN_STRICT=1` fails instead). Path A = `spectra.centroid` -> `index.mzidx` -> `features.detect`,
//! path B = the profile index as it is -> `features.detect`. The rows are scored against the truth (0.2 Da / 4 s); the floors hold what the chain does today.

use std::path::{Path, PathBuf};
use std::process::Command;

use mzlab_ops::run::feat::run;

const TOL_DA: f64 = 0.2;
const TOL_S: f64 = 4.0;
/// Compounds below this apex (counts) are not expected to be found.
const MIN_APEX: f64 = 150.0;

struct Ion {
    compound: u64,
    kind: String,
    mz: f64,
    rt: f64,
    height: f64,
}

struct Truth {
    ions: Vec<Ion>,
    pairs: Vec<(usize, usize)>,
}

/// `(mz, rt in s)` of every row of a `.mzfeatf`.
type Rows = Vec<(f64, f64)>;

#[derive(Debug, Default)]
struct Score {
    rows: usize,
    recall: f64,
    precision: f64,
    pairs_both: usize,
    pairs: usize,
    split: f64,
    mean_dm: f64,
    merged: usize,
}

fn tools() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools")
}

/// The files of the generator in a new folder; `None` without python3 and numpy.
fn generate(tag: &str, jitter: f64) -> Option<PathBuf> {
    let d = std::env::temp_dir().join(format!("mzlab_lr_bench_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let ok = Command::new("python3")
        .arg(tools().join("lr_synthetic.py"))
        .arg(&d)
        .args(["--seed", "1", "--jitter", &jitter.to_string()])
        .output()
        .is_ok_and(|o| o.status.success());
    if !ok {
        assert!(
            std::env::var("MZLAB_GOLDEN_STRICT").is_err(),
            "python3 or numpy missing"
        );
        eprintln!("skipped: python3/numpy not available");
        return None;
    }
    Some(d)
}

fn truth(d: &Path) -> Truth {
    let v =
        mzlab_core::json::parse(&std::fs::read(d.join("LR_bench-s1_truth.json")).unwrap()).unwrap();
    let ions: Vec<Ion> = v
        .get("ions")
        .unwrap()
        .arr()
        .iter()
        .map(|i| Ion {
            compound: i.get("compound").unwrap().f64().unwrap() as u64,
            kind: i.get("kind").unwrap().str().unwrap().to_string(),
            mz: i.get("mz").unwrap().f64().unwrap(),
            rt: i.get("rt_s").unwrap().f64().unwrap(),
            height: i.get("height").unwrap().f64().unwrap(),
        })
        .collect();
    let at = |c: u64| ions.iter().position(|i| i.compound == c).unwrap();
    let pairs = v
        .get("pairs")
        .unwrap()
        .arr()
        .iter()
        .map(|p| {
            (
                at(p.get("a").unwrap().f64().unwrap() as u64),
                at(p.get("b").unwrap().f64().unwrap() as u64),
            )
        })
        .collect();
    Truth { ions, pairs }
}

/// How the chain meets the data: A centroids them with the `spectra.centroid` step first; B is the profile points as they are (`centroid`, `recenter` off:
/// the path of before `--centroid`); C is the profile file with the defaults, which centroid it before detection.
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    A,
    B,
    C,
}

impl Mode {
    /// The params of `features.detect` and of `features.align` this mode sets.
    fn detect(self) -> &'static str {
        // the minimum height of the unit profile as the user's own value: the thresholds of this bench are those of the constant, the levels measured on a
        // generated series would move them (`lr_measured.rs` holds the measurement)
        if self == Mode::B {
            r#","params":{"centroid":"off","min_height":7000}"#
        } else {
            // centroid areas take the constant floor, as before: a profile peak is many points, a centroid one area
            r#","params":{"floor":3000,"min_height":7000}"#
        }
    }
    fn align(self) -> &'static str {
        if self == Mode::B {
            r#","params":{"recenter":"off"}"#
        } else {
            ""
        }
    }
}

/// The rows the chain gives for `file` in `mode`; `tag` names the work folder.
fn rows(d: &Path, file: &str, mode: Mode, tag: &str) -> Rows {
    let (first, source) = if mode == Mode::A {
        (
            format!(
                r#"{{"id":"cen","step":"spectra.centroid@1","in":{{"source":"file:{file}"}}}},"#
            ),
            "cen.mzml".to_string(),
        )
    } else {
        (String::new(), format!("file:{file}"))
    };
    let plan = format!(
        r#"{{"format":"mzflow/2","inputs":[{{"name":"{file}","type":"raw"}}],"steps":[{first}
        {{"id":"idx","step":"index.mzidx@1","in":{{"source":"{source}"}}}},
        {{"id":"det","step":"features.detect@1","in":{{"index":["idx.index"]}}{}}}]}}"#,
        mode.detect()
    );
    let w = d.join(tag);
    std::fs::create_dir_all(&w).unwrap();
    let (run_, prov) = crate::flow::run_plan(plan.as_bytes(), d, &w, 2, None).unwrap();
    assert!(
        run_.skipped.is_empty() && !prov.contains("\"error\""),
        "{prov}"
    );
    let bytes = std::fs::read_dir(&w)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.extension().is_some_and(|e| e == "mzfeatf"))
        .map(|p| std::fs::read(p).unwrap())
        .unwrap();
    let (f, _) = run::read_files([bytes]).unwrap();
    (0..f[0].mz.len())
        .map(|k| (f[0].mz[k], f[0].rt[k] as f64 * 60.0))
        .collect()
}

/// The rows of the aligned table of the sample and the blank; with `rule`, only those the blank rule keeps (`table.filter`, `blank_ratio` 3 on the heights).
fn aligned(d: &Path, mode: Mode, rule: bool, tag: &str) -> Rows {
    let names = ["LR_bench-s1.mzML", "LR_bench-blank-s1.mzML"];
    let files: Vec<_> = names
        .iter()
        .map(|n| (n.to_string(), String::new(), String::new()))
        .collect();
    let samples = mzlab_core::samples::to_json(&mzlab_core::samples::propose(&files));
    std::fs::write(d.join("samples.json"), samples).unwrap();
    let raw: Vec<String> = names
        .iter()
        .map(|n| format!(r#"{{"name":"{n}","type":"raw"}}"#))
        .collect();
    let src: Vec<String> = names.iter().map(|n| format!(r#""file:{n}""#)).collect();
    let (first, source) = if mode == Mode::A {
        (
            format!(
                r#"{{"id":"cen","step":"spectra.centroid@1","in":{{"source":[{}]}}}},"#,
                src.join(",")
            ),
            r#""cen.mzml""#.to_string(),
        )
    } else {
        (String::new(), src.join(","))
    };
    let filter = if rule {
        r#",{"id":"flt","step":"table.filter@1","in":{"table":"ali.table","samples":"file:samples.json"},"params":{"blank_ratio":3,"blank_quantity":"height"}}"#
    } else {
        ""
    };
    let plan = format!(
        r#"{{"format":"mzflow/2","inputs":[{},{{"name":"samples.json","type":"samples"}}],"steps":[{first}
        {{"id":"idx","step":"index.mzidx@1","in":{{"source":[{source}]}}}},
        {{"id":"det","step":"features.detect@1","in":{{"index":["idx.index"]}}{}}},
        {{"id":"ali","step":"features.align@1","in":{{"peaks":["det.peaks"]}}{}}}{filter}]}}"#,
        raw.join(","),
        mode.detect(),
        mode.align()
    );
    let w = d.join(tag);
    std::fs::create_dir_all(&w).unwrap();
    let (run_, prov) = crate::flow::run_plan(plan.as_bytes(), d, &w, 2, None).unwrap();
    assert!(
        run_.skipped.is_empty() && !prov.contains("\"error\""),
        "{prov}"
    );
    let (t, _) =
        mzlab_feat::store::read_table(&std::fs::read(w.join("ali.mzfeat")).unwrap()).unwrap();
    let kept: Vec<usize> = if rule {
        let view = mzlab_core::json::parse(&std::fs::read(w.join("flt.json")).unwrap()).unwrap();
        // the view names the rows by their ids
        let ids: Vec<u32> = view
            .get("rows")
            .unwrap()
            .arr()
            .iter()
            .map(|k| k.f64().unwrap() as u32)
            .collect();
        (0..t.mz.len())
            .filter(|&k| ids.contains(&t.id(k)))
            .collect()
    } else {
        (0..t.mz.len()).collect()
    };
    kept.into_iter()
        .map(|k| (t.mz[k], t.rt[k] * 60.0))
        .collect()
}

fn near(r: (f64, f64), i: &Ion) -> bool {
    (r.0 - i.mz).abs() <= TOL_DA && (r.1 - i.rt).abs() <= TOL_S
}

fn score(t: &Truth, rows: &Rows) -> Score {
    let mut s = Score {
        rows: rows.len(),
        ..Score::default()
    };
    let monos: Vec<&Ion> = t
        .ions
        .iter()
        .filter(|i| i.kind == "mono" && i.height >= MIN_APEX)
        .collect();
    let matches = |i: &Ion| rows.iter().filter(|&&r| near(r, i)).count();
    s.recall = monos.iter().filter(|i| matches(i) > 0).count() as f64 / monos.len() as f64;
    s.split = monos.iter().filter(|i| matches(i) > 1).count() as f64 / monos.len() as f64;
    s.precision = rows
        .iter()
        .filter(|&&r| t.ions.iter().any(|i| near(r, i)))
        .count() as f64
        / rows.len().max(1) as f64;
    let dm: Vec<f64> = monos
        .iter()
        .filter_map(|i| {
            rows.iter()
                .filter(|&&r| near(r, i))
                .map(|r| (r.0 - i.mz).abs())
                .fold(None, |m: Option<f64>, d| Some(m.map_or(d, |m| m.min(d))))
        })
        .collect();
    s.mean_dm = dm.iter().sum::<f64>() / dm.len().max(1) as f64;
    // both members found on two different rows
    s.pairs = t.pairs.len();
    s.pairs_both = t
        .pairs
        .iter()
        .filter(|&&(a, b)| {
            let (ra, rb): (Vec<usize>, Vec<usize>) = (
                (0..rows.len())
                    .filter(|&k| near(rows[k], &t.ions[a]))
                    .collect(),
                (0..rows.len())
                    .filter(|&k| near(rows[k], &t.ions[b]))
                    .collect(),
            );
            ra.iter().any(|x| rb.iter().any(|y| x != y))
        })
        .count();
    // a merged pair: a row on no true ion, between the two members of a pair (within the tolerance) and within 4 s of one of them
    s.merged = rows
        .iter()
        .filter(|&&r| {
            !t.ions.iter().any(|i| near(r, i))
                && t.pairs.iter().any(|&(a, b)| {
                    let (a, b) = (&t.ions[a], &t.ions[b]);
                    r.0 >= a.mz.min(b.mz) - TOL_DA
                        && r.0 <= a.mz.max(b.mz) + TOL_DA
                        && ((r.1 - a.rt).abs() <= TOL_S || (r.1 - b.rt).abs() <= TOL_S)
                })
        })
        .count();
    s
}

/// Scores of the three modes, the rows on the blank of each, the rows of the blank rule (sample against blank) and the rows on a blank of only noise.
struct Bench {
    a: Score,
    b: Score,
    c: Score,
    blank: (usize, usize, usize),
    table: (Score, Score, Score),
    ruled: (Score, Score, Score),
    noise: (usize, usize, usize),
}

fn bench(tag: &str, jitter: f64) -> Option<Bench> {
    let d = generate(tag, jitter)?;
    let t = truth(&d);
    let f = "LR_bench-s1.mzML";
    let blank = "LR_bench-blank-s1.mzML";
    let noise = "LR_bench-noise-s1.mzML";
    let modes = [Mode::A, Mode::B, Mode::C];
    let name = |m: Mode, x: &str| format!("{x}{}", ["a", "b", "c"][m as usize]);
    let on = |file: &str, x: &str| -> Vec<usize> {
        modes
            .iter()
            .map(|&m| rows(&d, file, m, &name(m, x)).len())
            .collect()
    };
    let (ba, na) = (on(blank, "bl"), on(noise, "no"));
    let table: Vec<Score> = modes
        .iter()
        .map(|&m| score(&t, &aligned(&d, m, false, &name(m, "t"))))
        .collect();
    let ruled: Vec<Score> = modes
        .iter()
        .map(|&m| score(&t, &aligned(&d, m, true, &name(m, "f"))))
        .collect();
    let s: Vec<Score> = modes
        .iter()
        .map(|&m| score(&t, &rows(&d, f, m, &name(m, "s"))))
        .collect();
    println!("jitter {jitter}: blank rows {ba:?}; noise-only blank {na:?}");
    for (k, label) in [
        "A (centroid step)",
        "B (profile as is)",
        "C (profile, defaults)",
    ]
    .iter()
    .enumerate()
    {
        println!("jitter {jitter}  {label}: {:?}", s[k]);
        println!("jitter {jitter}  {label} aligned: {:?}", table[k]);
        println!("jitter {jitter}  {label} + blank rule: {:?}", ruled[k]);
    }
    let _ = std::fs::remove_dir_all(&d);
    let mut s = s.into_iter();
    let (mut table, mut ruled) = (table.into_iter(), ruled.into_iter());
    let mut next = || (table.next().unwrap(), ruled.next().unwrap());
    let (ta, ra) = next();
    let (tb, rb) = next();
    let (tc, rc) = next();
    Some(Bench {
        a: s.next().unwrap(),
        b: s.next().unwrap(),
        c: s.next().unwrap(),
        blank: (ba[0], ba[1], ba[2]),
        table: (ta, tb, tc),
        ruled: (ra, rb, rc),
        noise: (na[0], na[1], na[2]),
    })
}

/// The floors are today's numbers minus 10 % (ceilings plus 10 % for split rate, mean |dm| and the blank rows). Both paths drop the rows under 3 times the
/// noise of their flanks (`lrnoise`), and the profile floor is the mode of the noise lump instead of the 3 sigma floor made for centroid areas
/// (`recipe_lr::profile_floor`): precision 0.19 -> 0.35 (A) and 0.38 -> 0.38 (B), recall 0.91 -> 0.98 (B), blank rows 461 -> 140 (A) and 127 -> 91 (B), split
/// of B 0.66 -> 0.55. The evidence against the background beside the row (`evidence`) then takes A from 0.35 to 0.82 with the recall still at 1.00, and
/// its blank rows from 140 to 16. The mean |dm| ceiling of B is higher because the weaker compounds it now finds are less accurate in mass. What is left on the blank is
/// the constant background, which only the blank rule removes. The width gate (`min_width`) is off in the recipe: it lifts precision further on this data
/// but drops a documented sharp product of the demo series. Raising a floor is the proof of a fix; lowering one needs a reason in the PR.
#[test]
fn the_lr_profile_bench_at_the_nominal_jitter() {
    let Some(Bench {
        a,
        b,
        c,
        blank,
        table,
        ruled,
        noise,
    }) = bench("n", 0.05)
    else {
        return;
    };
    assert!(a.rows > 0 && b.rows > 0);
    assert!(
        a.recall >= b.recall,
        "centroids must not find fewer compounds than the profile: {} < {}",
        a.recall,
        b.recall
    );
    assert!(a.recall >= 0.90 && b.recall >= 0.88, "recall {a:?} {b:?}");
    assert!(
        a.precision >= 0.74 && b.precision >= 0.40,
        "precision {a:?} {b:?}"
    );
    assert!(a.pairs_both >= 6 && b.pairs_both >= 11, "pairs {a:?} {b:?}");
    assert!(a.split <= 0.076 && b.split <= 0.61, "split {a:?} {b:?}");
    assert!(
        a.mean_dm <= 0.024 && b.mean_dm <= 0.061,
        "mean |dm| {a:?} {b:?}"
    );
    // merged pairs: rows between the two members of a decoy pair that sit on no true ion
    assert!(a.merged <= 6 && b.merged <= 6, "merged {a:?} {b:?}");
    assert!(blank.0 <= 18 && blank.1 <= 61, "blank rows {blank:?}");
    // C, the profile file with the defaults (`centroid` auto): it is centroided before detection, so it scores like A and not like B: no split rows
    assert!(c.recall >= 0.90 && c.recall >= b.recall, "recall C {c:?}");
    assert!(c.precision >= 0.74, "precision C {c:?}");
    assert!(c.pairs_both >= 6, "pairs C {c:?}");
    assert!(c.split <= 0.076, "split C {c:?}");
    assert!(c.mean_dm <= 0.024, "mean |dm| C {c:?}");
    assert!(c.merged <= 6, "merged C {c:?}");
    assert!(blank.2 <= 18, "blank rows C {blank:?}");
    // the blank rule of the table (sample against blank on the heights) keeps fewer rows and a larger share of them on true ions; compounds that sit under
    // the background of the blank at their m/z go with it
    assert!(
        ruled.0.rows < table.0.rows && ruled.0.precision > table.0.precision,
        "blank rule A {:?} {:?}",
        table.0,
        ruled.0
    );
    assert!(
        ruled.1.rows < table.1.rows && ruled.1.precision > table.1.precision,
        "blank rule B {:?} {:?}",
        table.1,
        ruled.1
    );
    assert!(
        ruled.2.rows < table.2.rows && ruled.2.precision > table.2.precision,
        "blank rule C {:?} {:?}",
        table.2,
        ruled.2
    );
    assert_eq!(noise, (0, 0, 0), "a blank of only noise gives no row");
}

/// The 0.35 Da recipe against a jitter three times larger: numbers only, nothing asserted.
#[test]
fn the_lr_profile_bench_with_a_large_jitter_prints_its_numbers() {
    let _ = bench("j", 0.15);
}
