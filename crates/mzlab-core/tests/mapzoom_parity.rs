//! A region map folded from the per-scan columns of its window (`mapzoom`) is the one the peaks give, bit by bit: same window, other RT stretches, linear and log axes.
#[path = "fake_reader/mod.rs"]
mod finto;

use std::io::Cursor;

use mzlab_core::idxread::Index;
use mzlab_core::routes::Routes;
use mzlab_core::{mzidx, upload};

fn routes(n: usize, peaks: usize) -> Routes<Vec<u8>> {
    let mut l = finto::Finto::vario(n, 1, 7);
    let mut rng = finto::Case(5);
    for (k, sc) in l.cards.iter_mut().enumerate() {
        let sp = &mut sc.spettro;
        sp.level = 1;
        sp.polarity = 1;
        sp.profile = false;
        sp.precursor = None;
        sp.wide = None;
        sp.rt = 0.3 + k as f64 * 25.0 / n as f64;
        sp.mz = (0..peaks).map(|_| 100.0 + rng.unit() * 900.0).collect();
        mzlab_core::sortc::slice_by(&mut sp.mz, |a, b| a.total_cmp(b));
        sp.intensity = (0..peaks).map(|_| (rng.unit() * 1e6) as f32).collect();
    }
    let p = upload::prepare_reader(&mut l, 0, &[], "x.mzML").expect("table");
    let mut out = Cursor::new(Vec::new());
    mzidx::build_reader(&p.table, &mut l, 0, &mut out, 192 << 20).expect("index");
    let bytes = out.into_inner();
    let size = bytes.len() as u64;
    let mut r = Routes::new(Index::open(bytes, size).expect("open"));
    r.pol = Some(1);
    r
}

#[test]
fn columns_give_the_same_region_as_the_peaks() {
    let mut r = routes(1500, 2000);
    let cases = [
        ((0.0, 26.0), (100.0, 1000.0), false),
        ((5.0, 12.0), (100.0, 1000.0), false),
        ((8.1, 9.7), (100.0, 1000.0), false),
        ((8.1, 9.7), (100.0, 1000.0), true),
        ((0.0, 26.0), (150.5, 990.25), false),
        ((10.0, 20.0), (150.5, 990.25), false),
    ];
    for (rt, mz, log) in cases {
        r.set_scan_cells(true);
        let fast = r
            .region_map(1, rt, 300, mz, (1021, log), false)
            .expect("region");
        let third = r
            .region_map(1, (rt.0 + 0.1, rt.1), 300, mz, (1021, log), false)
            .expect("region");
        let again = r
            .region_map(1, (rt.0 + 0.3, rt.1), 300, mz, (1021, log), false)
            .expect("region");
        r.set_scan_cells(false);
        let slow = r
            .region_map(1, rt, 300, mz, (1021, log), false)
            .expect("region");
        let slow3 = r
            .region_map(1, (rt.0 + 0.1, rt.1), 300, mz, (1021, log), false)
            .expect("region");
        let slow2 = r
            .region_map(1, (rt.0 + 0.3, rt.1), 300, mz, (1021, log), false)
            .expect("region");
        let bits = |v: &[f32]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
        assert_eq!(bits(&fast), bits(&slow), "{rt:?} {mz:?} log {log}");
        assert_eq!(bits(&third), bits(&slow3), "{rt:?} {mz:?} log {log} third");
        assert_eq!(
            bits(&again),
            bits(&slow2),
            "{rt:?} {mz:?} log {log} shifted"
        );
    }
}

/// The answers of the routes against a map worked out here peak by peak, with a logarithm for each: the region and the background of the run read in one go, the
/// background kept for the next region of the same window, and a window with an RT stretch of its own.
#[test]
fn a_region_and_its_background_are_the_ones_of_every_peak() {
    use base64::Engine as _;
    use mzlab_core::maproute::map_route;
    use mzlab_core::originroute::ItemMeta;
    use mzlab_core::routes::Query;
    let r = routes(1700, 300);
    let peaks: Vec<(usize, f64, f32)> = {
        let mut rng = finto::Case(5);
        (0..1700)
            .flat_map(|k| {
                let mut mz: Vec<f64> = (0..300).map(|_| 100.0 + rng.unit() * 900.0).collect();
                mzlab_core::sortc::slice_by(&mut mz, |a, b| a.total_cmp(b));
                let y: Vec<f32> = (0..300).map(|_| (rng.unit() * 1e6) as f32).collect();
                mz.into_iter().zip(y).map(move |(m, y)| (k, m, y))
            })
            .collect()
    };
    let rt_of = |k: usize| 0.3 + k as f64 * 25.0 / 1700.0;
    let (nrt, nmz, grp) = (90usize, 40usize, 2usize);
    let items = [ItemMeta {
        slot: 0,
        label: "a".into(),
        time: None,
        full: true,
    }];
    let mut table = std::collections::HashMap::from([(0, r)]);
    for (rt0, rt1, mz0, mz1) in [
        (0.0, 26.0, 100.0, 1000.0),
        (5.0, 12.0, 100.0, 1000.0),
        (5.0, 12.0, 250.5, 420.25),
        (0.0, 26.0, 100.0, 1000.0),
    ] {
        let (mut map, mut runs) = (vec![0f32; nrt * nmz], vec![0f32; 850 * nmz]);
        for &(k, mz, y) in peaks.iter().filter(|p| p.1 >= mz0 && p.1 < mz1) {
            let share = libm::log(mz / mz0) / libm::log(mz1 / mz0) * nmz as f64;
            let j = (share.floor() as usize).min(nmz - 1);
            let c = k / grp * nmz + j;
            runs[c] = runs[c].max(y);
            let rt = rt_of(k);
            if rt >= rt0 && rt < rt1 {
                let i = (((rt - rt0) / (rt1 - rt0) * nrt as f64) as usize).min(nrt - 1);
                map[i * nmz + j] = map[i * nmz + j].max(y);
            }
        }
        let bg: Vec<f32> = (0..nmz)
            .map(|j| {
                let mut c: Vec<f32> = (0..850).map(|g| runs[g * nmz + j]).collect();
                mzlab_core::sortc::slice_by(&mut c, |a, b| a.total_cmp(b));
                (c[424] + c[425]) / 2.0
            })
            .collect();
        assert!(bg.iter().any(|&b| b > 0.0));
        for with_bg in [true, false] {
            let want: Vec<u8> = map
                .iter()
                .enumerate()
                .map(|(i, &v)| {
                    if with_bg {
                        (v - bg[i % nmz]).max(0.0)
                    } else {
                        v
                    }
                })
                .flat_map(f32::to_le_bytes)
                .collect();
            let q = format!(
                "k=0&level=1&agg=max&rt0={rt0}&rt1={rt1}&mz0={mz0}&mz1={mz1}&nrt={nrt}&nmz={nmz}&mzscale=log{}",
                if with_bg { "&bg=1" } else { "" }
            );
            let got = map_route("/api/map", &items, &mut table, &Query::parse(&q));
            let want = base64::engine::general_purpose::STANDARD.encode(want);
            assert!(got.unwrap().unwrap().contains(&want), "{q}");
        }
    }
}
