//! Tests of `raw ms2 parent` on a synthetic index: a parent at 236.1274 with four ions, a product (+15.9949) that keeps two ions and has the third moved,
//! a second scan of the same product, a scan with two ions only, a scan of the parent itself and a scan of noise.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use super::*;
use crate::idxread::Index;
use crate::json::{parse, Value};
use crate::mzml::Spectrum;
use crate::mzmlwrite::{Header, MzmlWriter};

const PARENT: f64 = 236.1274;
const IONS: &str = "86.0969,149.0237,161.0594,163.0753";
const DELTA: f64 = 15.9949;

type Scan = (f64, f64, Vec<(f64, f32)>);

/// (retention time, precursor, peaks)
fn scans() -> Vec<Scan> {
    let noise = |k: f64| {
        (0..30)
            .map(|i| (60.0 + k + i as f64 * 7.31, 30.0))
            .collect::<Vec<_>>()
    };
    let mut a = vec![
        (86.0969, 400.0),
        (149.0237, 300.0),
        (163.0753 + DELTA, 250.0),
        (400.0, 1000.0),
    ];
    a.extend(noise(0.0));
    let mut b = vec![
        (86.0969, 380.0),
        (149.0237, 280.0),
        (163.0753 + DELTA, 240.0),
        (400.0, 1000.0),
    ];
    b.extend(noise(0.5));
    let mut c = vec![(86.0969, 400.0), (149.0237, 300.0), (400.0, 1000.0)];
    c.extend(noise(1.0));
    let mut p = vec![
        (86.0969, 400.0),
        (149.0237, 300.0),
        (161.0594, 200.0),
        (163.0753, 250.0),
    ];
    p.extend(noise(2.0));
    vec![
        (2.0, PARENT + DELTA, a),
        (2.1, PARENT + DELTA, b),
        (3.0, 300.0, c),
        (4.0, PARENT, p),
        (5.0, 280.0, noise(3.0)),
    ]
}

fn mzidx(scans: Vec<Scan>) -> Vec<u8> {
    let mut w = MzmlWriter::new(
        Vec::new(),
        &Header {
            run: "r".into(),
            ..Default::default()
        },
    )
    .unwrap();
    w.open_spectra(20).unwrap();
    for (i, (rt, p, peaks)) in scans.into_iter().enumerate() {
        let mut peaks = peaks;
        peaks.sort_by(|a, b| a.0.total_cmp(&b.0));
        w.spectrum(&Spectrum {
            index: i,
            id: format!("scan={}", i + 1),
            level: 2,
            rt,
            polarity: 1,
            precursor: Some(p),
            mz: peaks.iter().map(|x| x.0).collect(),
            intensity: peaks.iter().map(|x| x.1).collect(),
            ..Default::default()
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    let b = w.finish().unwrap();
    let mut src = b.clone();
    let p = crate::upload::prepare(&mut src, b.len() as u64, "r.mzML").unwrap();
    crate::mzidx::build_mzml_to_vec(&p.table, &b, 64 << 20)
        .unwrap()
        .0
}

fn index(an: &str) -> Index<Vec<u8>> {
    let idx = mzidx(scans());
    let n = idx.len() as u64;
    let mut ix = Index::open(idx, n).unwrap();
    for s in std::sync::Arc::make_mut(&mut ix.scans) {
        s.an = Some(an.into());
    }
    ix
}

fn route(an: &str, query: &str) -> crate::Result<Value> {
    let t = crate::rawinfo::handle(
        &mut Routes::new(index(an)),
        "/api/rawms2",
        &Query::parse(query),
    )?
    .unwrap();
    Ok(parse(t.as_bytes()).unwrap())
}

fn q(extra: &str) -> String {
    format!(
        "op=parent&parent={PARENT}&ions={}{extra}",
        IONS.replace(',', "%2C")
    )
}

#[test]
fn a_product_that_keeps_two_ions_and_moves_a_third_is_one_group() {
    let v = route("FTMS", &q("")).unwrap();
    let rows = v.get("rows").unwrap().arr();
    assert_eq!(rows.len(), 1, "{v:?}");
    let r = &rows[0];
    assert_eq!(
        r.get("n_scans").unwrap().f64(),
        Some(2.0),
        "the two scans are one group"
    );
    assert_eq!(r.get("n_found").unwrap().f64(), Some(2.0));
    assert_eq!(r.get("n_kept").unwrap().f64(), Some(2.0));
    assert_eq!(r.get("n_shifted").unwrap().f64(), Some(1.0));
    assert!((r.get("delta").unwrap().f64().unwrap() - DELTA).abs() < 1e-3);
    let ions = r.get("ions").unwrap().arr();
    assert_eq!(ions.len(), 3);
    assert!(ions
        .iter()
        .any(|i| i.get("kind").unwrap().str() == Some("shifted")));
    let s = v.get("summary").unwrap();
    // the parent's own scan is not searched; the scan with two ions is searched and not found
    assert_eq!(s.get("n_skipped_parent").unwrap().f64(), Some(1.0));
    assert_eq!(s.get("n_searched").unwrap().f64(), Some(4.0));
    assert_eq!(s.get("n_groups_found").unwrap().f64(), Some(1.0));
}

#[test]
fn the_control_moves_every_ion_and_finds_nothing_here() {
    let v = route("FTMS", &q("")).unwrap();
    let c = v.get("control").unwrap();
    assert_eq!(c.get("offsets").unwrap().arr().len(), 15);
    assert!(
        c.get("groups_found")
            .unwrap()
            .arr()
            .iter()
            .all(|x| x.f64() == Some(0.0)),
        "{c:?}"
    );
    assert_eq!(c.get("max").unwrap().f64(), Some(0.0));
}

#[test]
fn a_reference_scan_takes_the_scan_out_of_the_search() {
    let mut ask = Ask::of(&Query::parse(&q(""))).unwrap();
    ask.parent.as_mut().unwrap().seen = vec![(PARENT + DELTA, 2.05)];
    let mut r = Routes::new(index("FTMS"));
    let o = r.raw_ms2(&ask).unwrap();
    assert!(o.rows.is_empty());
    assert!(
        o.summary.contains("\"n_skipped_reference\":2"),
        "{}",
        o.summary
    );
}

#[test]
fn unit_resolution_is_refused_and_the_question_is_checked() {
    assert!(route("ITMS", &q("")).is_err());
    assert!(route(
        "FTMS",
        &format!("op=parent&parent={PARENT}&ions=86.0969,149.0237")
    )
    .is_err());
    assert!(route("FTMS", &format!("op=parent&ions={IONS}")).is_err());
    assert!(route("FTMS", &q("&alpha=2")).is_err());
}

#[test]
fn the_chance_is_exact() {
    // two independent hits of 0.5 and 0.5: P(>=1) = 0.75, P(>=2) = 0.25
    assert!((tail(&[0.5, 0.5], 1) - 0.75).abs() < 1e-12);
    assert!((tail(&[0.5, 0.5], 2) - 0.25).abs() < 1e-12);
    assert!(tail(&[0.1, 0.2, 0.3], 4).abs() < 1e-12);
}

#[test]
fn the_scans_of_a_reference_run_are_not_searched_and_the_route_gives_the_same_list_as_the_command()
{
    // `op=seen` is what the command reads from `--reference`; `seen=` hands it back to `op=parent`
    let seen = route("FTMS", "op=seen").unwrap();
    let rows = seen.get("rows").unwrap().arr();
    let direct = Routes::new(index("FTMS")).ms2_seen().unwrap();
    assert_eq!(rows.len(), direct.len());
    assert!(!rows.is_empty(), "{seen:?}");
    let text: Vec<String> = rows
        .iter()
        .map(|r| {
            let a = r.arr();
            format!("{}:{}", a[0].f64().unwrap(), a[1].f64().unwrap())
        })
        .collect();
    for (t, d) in text.iter().zip(&direct) {
        assert_eq!(
            *t,
            format!("{}:{}", d.0, d.1),
            "the numbers are not rounded"
        );
    }
    let v = route("FTMS", &q(&format!("&seen={}", text.join("%2C")))).unwrap();
    let s = v.get("summary").unwrap();
    assert_eq!(s.get("n_groups_found").unwrap().f64(), Some(0.0), "{v:?}");
    assert!(
        s.get("n_skipped_reference").unwrap().f64().unwrap() >= 1.0,
        "{v:?}"
    );
    assert!(
        route("FTMS", &q("&seen=12.5")).is_err(),
        "a pair needs both numbers"
    );
}
