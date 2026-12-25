//! `raw xic` and `peak qc` with no polarity on a run that switches: the numbers are those of the polarity where the ion is taller, and the row says it.
#![allow(clippy::indexing_slicing)]

#[path = "fake_reader/mod.rs"]
mod finto;

use std::io::Cursor;

use finto::{Card, Finto};
use mzlab_core::idxread::Index;
use mzlab_core::json;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::SpectrumExtra;
use mzlab_core::qaqc::plan;
use mzlab_core::rawxic::{reader, Ask};
use mzlab_core::routes::{Query, Routes};
use mzlab_core::{mzidx, upload};

/// 400 scans in turn: 300 has its peak in the positive ones, 200 in the negative ones; each has a tenth of it in the other.
fn run() -> Finto {
    let cards = (0..400).map(|k| {
        let positive = k % 2 == 0;
        let peak = 5000.0 * (-0.5 * ((k as f64 - 200.0) / 16.0).powi(2)).exp() + 5.0;
        let of = |own: bool| (if own { peak } else { peak / 10.0 }) as f32;
        let spettro = Spectrum {
            index: k,
            id: format!("scan={}", k + 1),
            level: 1,
            rt: 3.0 + k as f64 * 0.005,
            polarity: if positive { 1 } else { -1 },
            profile: false,
            filter: "".into(),
            precursor: None,
            mz: vec![200.0, 300.0],
            intensity: vec![of(!positive), of(positive)],
            wide: None,
        };
        Card {
            spettro,
            extra: SpectrumExtra::default(),
        }
    });
    Finto::from_sheets(cards.collect())
}

fn routes(l: &mut Finto) -> Routes<Vec<u8>> {
    let p = upload::prepare_reader(l, 0, &[], "x.raw").unwrap();
    let mut out = Cursor::new(Vec::new());
    mzidx::build_reader(&p.table, l, 0, &mut out, mzidx::DEFAULT_BUDGET).unwrap();
    let b = out.into_inner();
    let size = b.len() as u64;
    Routes::new(Index::open(b, size).unwrap())
}

#[test]
fn raw_xic_answers_in_the_polarity_of_each_mass() {
    let mut r = routes(&mut run());
    let ask = |mz: &str| Ask::of(&Query::parse(&format!("mz={mz}&rt=3.6,4.4&da=0.3"))).unwrap();
    let free = r.raw_xic(&ask("300,200")).unwrap();
    assert_eq!(r.pol, None);
    for (i, (mz, pol, sign)) in [("300", 1, "+"), ("200", -1, "-")].into_iter().enumerate() {
        r.pol = Some(pol);
        let named = r.raw_xic(&ask(mz)).unwrap();
        let row = named.rows[0].strip_suffix('}').unwrap();
        assert!(
            !row.contains("polarity") && row.contains("\"verdict\":\"peak\""),
            "{row}"
        );
        assert_eq!(free.rows[i], format!("{row},\"polarity\":\"{sign}\"}}"));
        // the scans of a polarity that is named answer with no index; both polarities need it
        let open =
            || -> mzlab_core::Result<Box<dyn mzlab_core::readers::Reader>> { Ok(Box::new(run())) };
        let direct = |pol| reader::direct(&open, 0, &ask(mz), pol, 1, None).unwrap();
        assert_eq!(direct(Some(pol)).unwrap().rows, named.rows);
        assert!(direct(None).is_none());
    }
}

#[test]
fn peak_qc_measures_the_ion_in_its_polarity() {
    let mut r = routes(&mut run());
    let p = plan(&Query::parse("k=0&roles=sample&mz=200&rt=4&tol=0.3"))
        .unwrap()
        .unwrap();
    let mut answer = |pol| {
        r.pol = pol;
        let row = p.measure(0, &mut r).unwrap().unwrap();
        let v = json::parse(p.finish(&[row]).as_bytes()).unwrap();
        let row = &v.get("rows").unwrap().arr()[0];
        let of = |k: &str| row.get(k).and_then(|x| x.f64()).unwrap();
        let said = row.get("polarity").and_then(|x| x.str()).map(String::from);
        ([of("area"), of("height"), of("rt")], said)
    };
    let (free, named) = (answer(None), answer(Some(-1)));
    assert_eq!(free.0, named.0);
    assert_eq!((free.1.as_deref(), named.1), (Some("-"), None));
}
