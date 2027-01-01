//! `row_traces/2` follows the mass axis and the polarity of the table: on a unit-resolution table the XIC of a detected row holds its apex in the window of the
//! table (Da), an explicit `--ppm` still wins, and on a polarity-switching file a negative table draws the negative scans. Synthetic data only.

use mzlab_core::json::{parse, Value};
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_core::upload::prepare;
use mzlab_feat::store::Slice;
use mzlab_ops::run::table::core;

use crate::tests::page_table;

const SHIFT: f64 = 0.30;

struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// One unit-resolution file of scans every 3 s: centroids scattered by 0.03 Da around `ion + SHIFT`, noise peaks, and per scan the polarity from `pol(i)`;
/// `ions` are `(m/z, apex rt, amplitude, polarity)`.
fn file(seed: u64, ions: &[(f64, f64, f64, i8)], pol: impl Fn(usize) -> i8) -> Vec<u8> {
    let mut rng = Lcg(seed);
    let mut w = MzmlWriter::new(
        Vec::new(),
        &Header {
            run: format!("u{seed}"),
            ..Default::default()
        },
    )
    .unwrap();
    let n = 270;
    w.open_spectra(n).unwrap();
    for i in 0..n {
        let rt = 0.5 + 0.05 * i as f64;
        let p = pol(i);
        let mut peaks: Vec<(f64, f32)> = (0..40)
            .map(|_| {
                (
                    100.0 + 300.0 * rng.next(),
                    (3e3 * (0.5 + rng.next())) as f32,
                )
            })
            .collect();
        for &(m, c, a, _) in ions.iter().filter(|x| x.3 == p) {
            let v = a * (-0.5 * ((rt - c) / 0.07).powi(2)).exp();
            if v > 100.0 {
                peaks.push((m + SHIFT + 0.03 * (rng.next() - 0.5) * 2.0, v as f32));
            }
        }
        peaks.sort_by(|a, b| a.0.total_cmp(&b.0));
        w.spectrum(&Spectrum {
            index: i,
            id: format!("sample=1 period=1 cycle={} experiment=1", i + 1),
            level: 1,
            rt,
            polarity: p,
            profile: false,
            filter: format!(
                "{} p ESI Q1MS [100.000-400.000]",
                if p < 0 { "-" } else { "+" }
            ),
            precursor: None,
            mz: peaks.iter().map(|x| x.0).collect(),
            intensity: peaks.iter().map(|x| x.1).collect(),
            wide: None,
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    w.finish().unwrap()
}

/// The table of `files` (`params` of the recipe), its samples and the index of each file, built in memory.
struct Series {
    table: Vec<u8>,
    samples: String,
    idx: Vec<Vec<u8>>,
}

/// The levels of the unit profile as the user's own values: the synthetic series has no noise to measure.
const PINNED: &str = "{\"floor\":3000,\"min_height\":7000}";

fn series(files: Vec<Vec<u8>>, params: &str) -> Series {
    let named: Vec<(String, Vec<u8>)> = files
        .into_iter()
        .enumerate()
        .map(|(k, b)| (format!("u{k}.mzML"), b))
        .collect();
    let idx = named
        .iter()
        .map(|(n, b)| {
            let mut src = b.clone();
            let p = prepare(&mut src, b.len() as u64, n).unwrap();
            build_mzml_to_vec(&p.table, b, 64 << 20).unwrap().0
        })
        .collect();
    let (table, inputs) = page_table(&named, params);
    let list = inputs
        .iter()
        .map(|(n, s)| format!("{{\"name\":\"{n}\",\"sha256\":\"{s}\"}}"))
        .collect::<Vec<_>>()
        .join(",");
    let samples = core::samples_json(&format!("{{\"files\":[{list}]}}")).unwrap();
    Series {
        table,
        samples,
        idx,
    }
}

impl Series {
    fn traces(&self, id: u32, ppm: f64) -> Value {
        let open = |k: usize| {
            mzlab_core::idxread::Index::open(self.idx[k].clone(), self.idx[k].len() as u64)
        };
        let text = core::row_traces_json(
            &mut Slice(&self.table),
            self.table.len() as u64,
            &self.samples,
            id,
            ppm,
            open,
        )
        .unwrap();
        parse(text.as_bytes()).unwrap()
    }

    /// The id and the height of the cell of file 0 of the row nearest `(mz, rt)`.
    fn row_at(&self, mz: f64, rt: f64) -> (u32, f64) {
        let view = parse(
            core::view_json(
                &mut Slice(&self.table),
                self.table.len() as u64,
                &self.samples,
                "",
            )
            .unwrap()
            .as_bytes(),
        )
        .unwrap();
        let mut best = (f64::MAX, 0u32);
        for id in view
            .get("rows")
            .unwrap()
            .arr()
            .iter()
            .filter_map(Value::f64)
        {
            let row = self.row(id as u32);
            let d = (row.get("mz").unwrap().f64().unwrap() - mz).abs()
                + (row.get("rt").unwrap().f64().unwrap() - rt).abs();
            if d < best.0 {
                best = (d, id as u32);
            }
        }
        let row = self.row(best.1);
        let h = row.get("cells").unwrap().arr()[0]
            .get("height")
            .and_then(Value::f64)
            .expect("a detected cell has a height");
        (best.1, h)
    }

    fn row(&self, id: u32) -> Value {
        parse(
            core::row_json(
                &mut Slice(&self.table),
                self.table.len() as u64,
                &self.samples,
                id,
                "",
            )
            .unwrap()
            .as_bytes(),
        )
        .unwrap()
    }
}

fn apex(v: &Value) -> f64 {
    v.get("xic").unwrap().arr()[0]
        .get("y")
        .unwrap()
        .arr()
        .iter()
        .filter_map(Value::f64)
        .fold(0.0, f64::max)
}

fn points(v: &Value) -> usize {
    v.get("xic").unwrap().arr()[0]
        .get("y")
        .unwrap()
        .arr()
        .iter()
        .filter_map(Value::f64)
        .filter(|&y| y > 0.0)
        .count()
}

#[test]
fn a_unit_resolution_row_draws_its_apex_in_the_window_of_the_table() {
    let ions = [(241.0, 9.0, 3.0e6, 1i8), (257.0, 7.4, 1.2e6, 1)];
    let s = series((0..3).map(|k| file(11 + k, &ions, |_| 1)).collect(), PINNED);
    let recipe = String::from_utf8_lossy(&s.table);
    assert!(
        recipe.contains("axis: Da {"),
        "the series is unit resolution"
    );
    let (id, height) = s.row_at(241.0 + SHIFT, 9.0);
    let tr = s.traces(id, 0.0);
    assert!(
        apex(&tr) >= 0.8 * height,
        "apex {} of a row of height {height}",
        apex(&tr)
    );
    // the window of the table is named, in Da
    let w = tr.get("window").unwrap();
    assert_eq!(w.get("unit").unwrap().str(), Some("Da"));
    assert!(w.get("value").unwrap().f64().unwrap() >= 0.1);
    // an explicit ppm wins: 5 ppm around m/z 241 is 0.0012 Da, the old default, and holds hardly a point
    let narrow = s.traces(id, 5.0);
    assert_eq!(
        narrow.get("window").unwrap().get("unit").unwrap().str(),
        Some("ppm")
    );
    assert!(
        points(&narrow) < points(&tr) / 4,
        "{} points",
        points(&narrow)
    );
    // minus Da is Da
    let da = s.traces(id, -0.4);
    assert_eq!(
        da.get("window").unwrap().get("unit").unwrap().str(),
        Some("Da")
    );
    assert_eq!(
        da.get("window").unwrap().get("value").unwrap().f64(),
        Some(0.4)
    );
}

#[test]
fn a_negative_table_draws_the_negative_scans_of_a_switching_file() {
    // the same m/z is a strong peak at 9 min in the negative scans and a weaker one at 6 min in the positive scans (they alternate)
    let ions = [(241.0, 9.0, 3.0e6, -1i8), (241.0, 6.0, 1.0e6, 1)];
    let pol = |i: usize| if i.is_multiple_of(2) { 1i8 } else { -1 };
    let files = || (0..3).map(|k| file(31 + k, &ions, pol)).collect::<Vec<_>>();
    let neg = series(
        files(),
        "{\"polarity\":-1,\"floor\":3000,\"min_height\":7000}",
    );
    let (id, _) = neg.row_at(241.0 + SHIFT, 9.0);
    let tr = neg.traces(id, 0.0);
    assert_eq!(tr.get("polarity").unwrap().f64(), Some(-1.0));
    let xic = &tr.get("xic").unwrap().arr()[0];
    let (x, y) = (floats(xic, "rt"), floats(xic, "y"));
    let top = (0..y.len()).max_by(|&a, &b| y[a].total_cmp(&y[b])).unwrap();
    assert!(
        (x[top] - 9.0).abs() < 0.3,
        "the apex of a negative row is at {} min, the positive peak is at 6",
        x[top]
    );
    // a positive table of the same files draws the positive scans
    let pos = series(
        files(),
        "{\"polarity\":1,\"floor\":3000,\"min_height\":7000}",
    );
    let (pid, _) = pos.row_at(241.0 + SHIFT, 6.0);
    let tp = pos.traces(pid, 0.0);
    assert_eq!(tp.get("polarity").unwrap().f64(), Some(1.0));
    let xp = &tp.get("xic").unwrap().arr()[0];
    let (x, y) = (floats(xp, "rt"), floats(xp, "y"));
    let top = (0..y.len()).max_by(|&a, &b| y[a].total_cmp(&y[b])).unwrap();
    assert!((x[top] - 6.0).abs() < 0.3, "{} min", x[top]);
}

/// The map's feature table detects without a polarity: its recipe says none and only the facts of its files do.
#[test]
fn a_table_detected_without_polarity_draws_a_negative_file() {
    let ions = [(241.0, 9.0, 3.0e6, -1i8)];
    let s = series(
        (0..3).map(|k| file(41 + k, &ions, |_| -1)).collect(),
        PINNED,
    );
    let (id, height) = s.row_at(241.0 + SHIFT, 9.0);
    let tr = s.traces(id, 0.0);
    assert_eq!(tr.get("polarity").unwrap().f64(), Some(-1.0));
    assert!(
        apex(&tr) >= 0.8 * height,
        "apex {} of a row of height {height}",
        apex(&tr)
    );
}

fn floats(v: &Value, k: &str) -> Vec<f64> {
    v.get(k)
        .unwrap()
        .arr()
        .iter()
        .filter_map(Value::f64)
        .collect()
}

/// One high-resolution file: scans every 3 s with 30 noise centroids and the ion at `mz`, `wander_ppm` below it in every scan but the apex one, `wander_ppm` above.
fn hr_file(seed: u64, mz: f64, apex_rt: f64, wander_ppm: f64) -> Vec<u8> {
    let mut rng = Lcg(seed);
    let mut w = MzmlWriter::new(
        Vec::new(),
        &Header {
            run: format!("h{seed}"),
            ..Default::default()
        },
    )
    .unwrap();
    let n = 270;
    w.open_spectra(n).unwrap();
    for i in 0..n {
        let rt = 0.5 + 0.05 * i as f64;
        let mut peaks: Vec<(f64, f32)> = (0..30)
            .map(|_| {
                (
                    100.0 + 300.0 * rng.next(),
                    (3e3 * (0.5 + rng.next())) as f32,
                )
            })
            .collect();
        let v = 3.0e6 * (-0.5 * ((rt - apex_rt) / 0.07).powi(2)).exp();
        if v > 100.0 {
            // the scan of the apex sits on the far side of the others: a window narrower than the wander loses it
            let off = wander_ppm
                * 1e-6
                * mz
                * if (rt - apex_rt).abs() < 0.025 {
                    1.0
                } else {
                    -1.0
                };
            peaks.push((mz + off, v as f32));
        }
        peaks.sort_by(|a, b| a.0.total_cmp(&b.0));
        w.spectrum(&Spectrum {
            index: i,
            id: format!("sample=1 period=1 cycle={} experiment=1", i + 1),
            level: 1,
            rt,
            polarity: 1,
            profile: false,
            filter: "FTMS + p ESI Full ms [100.0000-400.0000]".into(),
            precursor: None,
            mz: peaks.iter().map(|x| x.0).collect(),
            intensity: peaks.iter().map(|x| x.1).collect(),
            wide: None,
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    w.finish().unwrap()
}

#[test]
fn a_high_resolution_row_draws_an_ion_that_wanders_8_ppm_in_the_window_of_its_summaries() {
    let s = series(
        (0..3)
            .map(|k| hr_file(51 + k, 301.1412, 9.0, 8.0))
            .collect(),
        PINNED,
    );
    let recipe = String::from_utf8_lossy(&s.table);
    assert!(
        !recipe.contains("axis: Da {"),
        "the series is high resolution"
    );
    let (id, height) = s.row_at(301.1412, 9.0);
    let tr = s.traces(id, 0.0);
    assert!(
        apex(&tr) >= 0.8 * height,
        "apex {} of a row of height {height}",
        apex(&tr)
    );
    // the peak is drawn with its scans, in the window of the summaries (15 ppm), not the 5 ppm of before
    assert!(points(&tr) >= 5, "{} points", points(&tr));
    let w = tr.get("window").unwrap();
    assert_eq!(
        (w.get("unit").unwrap().str(), w.get("value").unwrap().f64()),
        (Some("ppm"), Some(15.0))
    );
    // an explicit ppm still wins
    let narrow = s.traces(id, 2.0);
    assert_eq!(
        narrow.get("window").unwrap().get("value").unwrap().f64(),
        Some(2.0)
    );
}
