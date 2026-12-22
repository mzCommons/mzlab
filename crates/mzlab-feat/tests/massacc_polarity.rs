//! A synthetic run that switches polarity scan by scan: `qc.mass_accuracy` fits each polarity on its own (a positive offset and a negative offset of
//! opposite sign are both recovered, not averaged away), corrects a table with the fit of the polarity it was detected in, and `features.detect`
//! with polarity 0 refuses the file (`err.flow.detect.polarity`, the two counts) while 1 and -1 are accepted.

use mzlab_core::idxread::Index;
use mzlab_core::json::{parse, Value};
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::upload::prepare;
use mzlab_feat::massacc::{self, FileSpec, Model, Params, RefIon, Role};
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{read_table, write_table, Origin, Slice};
use mzlab_feat::table::{Aligned, CELL_DETECTED};

const POS: [f64; 6] = [150.0412, 262.1187, 374.2561, 486.3302, 598.1749, 710.4426];
const NEG: [f64; 6] = [161.0453, 273.1528, 385.2219, 497.0874, 609.3315, 721.2638];
const SCANS: usize = 40;
const POS_PPM: f64 = 4.0;
const NEG_PPM: f64 = -3.0;

fn b64(data: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in data.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            s.push(if i <= c.len() {
                T[(n >> (18 - 6 * i) & 63) as usize] as char
            } else {
                '='
            });
        }
    }
    s
}

fn array(acc: &str, v: &[f64]) -> String {
    let raw: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
    format!(
        r#"<binaryDataArray encodedLength="0"><cvParam cvRef="MS" accession="MS:1000523" name="64-bit float"/><cvParam cvRef="MS" accession="MS:1000576" name="no compression"/><cvParam cvRef="MS" accession="{acc}" name=""/><binary>{}</binary></binaryDataArray>"#,
        b64(&raw)
    )
}

/// Even scans positive (the `POS` ions off by `POS_PPM`), odd scans negative (the `NEG` ions off by `NEG_PPM`).
fn switching() -> Index<Vec<u8>> {
    let mut x = String::from(
        r#"<?xml version="1.0" encoding="utf-8"?><mzML xmlns="http://psi.ms.info/ms/mzml"><run id="r"><spectrumList count=""#,
    );
    x += &format!("{SCANS}\">");
    for i in 0..SCANS {
        let (ions, ppm, acc, name, sign) = if i % 2 == 0 {
            (&POS, POS_PPM, "MS:1000130", "positive scan", '+')
        } else {
            (&NEG, NEG_PPM, "MS:1000129", "negative scan", '-')
        };
        let mz: Vec<f64> = ions.iter().map(|m| m * (1.0 + ppm * 1e-6)).collect();
        let y = vec![1e6; mz.len()];
        let rt = 1.0 + i as f64 * 0.05;
        x += &format!(
            r#"<spectrum index="{i}" id="scan={}" defaultArrayLength="{}"><cvParam cvRef="MS" accession="MS:1000511" name="ms level" value="1"/><cvParam cvRef="MS" accession="MS:1000127" name="centroid spectrum"/><cvParam cvRef="MS" accession="{acc}" name="{name}"/><cvParam cvRef="MS" accession="MS:1000512" name="filter string" value="FTMS {sign} p ESI Full ms [50.00-1000.00]"/><scanList count="1"><scan><cvParam cvRef="MS" accession="MS:1000016" name="scan start time" value="{rt}" unitCvRef="UO" unitAccession="UO:0000031" unitName="minute"/></scan></scanList><binaryDataArrayList count="2">{}{}</binaryDataArrayList></spectrum>"#,
            i + 1,
            mz.len(),
            array("MS:1000514", &mz),
            array("MS:1000515", &y)
        );
    }
    x += "</spectrumList></run></mzML>";
    let mzml = x.into_bytes();
    let mut src = mzml.clone();
    let p = prepare(&mut src, mzml.len() as u64, "s.mzML").unwrap();
    let bytes = build_mzml_to_vec(&p.table, &mzml, 64 << 20).unwrap().0;
    let n = bytes.len() as u64;
    Index::open(bytes, n).unwrap()
}

fn refs() -> Vec<RefIon> {
    let one = |(i, &mz): (usize, &f64), pol: i8| RefIon {
        name: format!("ion{pol}_{i}"),
        mz,
        pol,
        rt: None,
        window: None,
        role: Role::Reference,
        background: false,
    };
    let pos = POS.iter().enumerate().map(|x| one(x, 1));
    pos.chain(NEG.iter().enumerate().map(|x| one(x, -1)))
        .collect()
}

fn run(p: &Params, table: Option<&[u8]>) -> (Value, Option<Vec<u8>>) {
    let mut ix = Some(switching());
    let mut slice = table.map(Slice);
    let out = massacc::run(
        &mut |_| Ok(ix.take().unwrap()),
        &[FileSpec {
            name: "s.mzML".into(),
            istd: false,
            lock_mass: None,
        }],
        refs(),
        slice.as_mut().zip(table).map(|(s, t)| (s, t.len() as u64)),
        p,
    )
    .unwrap();
    (parse(out.json.as_bytes()).unwrap(), out.table)
}

fn num(v: &Value, k: &str) -> f64 {
    v.get(k).unwrap().f64().unwrap()
}

#[test]
fn each_polarity_has_its_own_fit() {
    let (doc, _) = run(&Params::default(), None);
    let files = doc.get("files").unwrap().arr();
    assert_eq!(files.len(), 2, "one result per polarity");
    let of = |pol: f64| {
        files
            .iter()
            .find(|f| num(f, "polarity") == pol)
            .expect("the polarity is reported")
    };
    let (pos, neg) = (of(1.0), of(-1.0));
    assert!((num(pos, "offset_ppm") - POS_PPM).abs() < 0.2);
    assert!((num(neg, "offset_ppm") - NEG_PPM).abs() < 0.2);
    assert_eq!(num(pos, "ms1_scans"), (SCANS / 2) as f64);
    assert_eq!(pos.get("points").unwrap().arr().len(), POS.len());
    assert_eq!(neg.get("points").unwrap().arr().len(), NEG.len());
    assert!(num(pos, "spread_ppm") < 0.2 && num(neg, "spread_ppm") < 0.2);
}

/// A table detected in the negative scans is corrected with the negative fit.
#[test]
fn a_table_is_corrected_with_the_fit_of_its_polarity() {
    let sha = mzlab_feat::series::source_sha256(&switching());
    let truth = [230.1021, 455.3317];
    let mut t = Aligned::with_capacity(1, truth.len());
    for (r, &m) in truth.iter().enumerate() {
        t.mz.push(m * (1.0 + NEG_PPM * 1e-6));
        t.rt.push(1.5 + r as f64 * 0.1);
        t.area.push(1e6);
        t.height.push(1e5);
        t.apex_rt.push(1.5 + r as f32 * 0.1);
        t.width.push(0.2);
        t.state.push(CELL_DETECTED);
    }
    let o = Origin {
        inputs: vec![("s.mzML".into(), sha)],
        ..Origin::default()
    };
    let mut recipe = Recipe::default();
    recipe.detect.polarity = Some(-1);
    let bytes = write_table(&t, &recipe, &o);
    let p = Params {
        model: Model::Offset,
        ..Params::default()
    };
    let (_, out) = run(&p, Some(&bytes));
    let (after, _) = read_table(&out.expect("a corrected table")).unwrap();
    for (m, t) in after.mz.iter().zip(truth) {
        assert!(((m - t) / t * 1e6).abs() < 0.5, "{m} against {t}");
    }
}

#[test]
fn detect_with_polarity_zero_refuses_a_switching_file() {
    let ix = switching();
    let e = mzlab_feat::nature::one_polarity(&ix, None).unwrap_err();
    assert_eq!(e.key, "err.flow.detect.polarity");
    let half = (SCANS / 2).to_string();
    let param = |k: &str| e.params.iter().find(|p| p.0 == k).map(|p| p.1.clone());
    assert_eq!(param("positive"), Some(half.clone()));
    assert_eq!(param("negative"), Some(half));
    assert!(mzlab_feat::nature::one_polarity(&ix, Some(1)).is_ok());
    assert!(mzlab_feat::nature::one_polarity(&ix, Some(-1)).is_ok());
}

/// Flow gives the names without a SHA-256: the one of the index decides, so an exchanged name never moves the internal standards to another file (#6748).
#[test]
fn the_flag_of_the_standards_follows_the_sha256_of_the_index() {
    use mzlab_core::samples::{to_json, Sample};
    let own = mzlab_feat::series::source_sha256(&switching());
    let check = |rows: &[(&str, &str, bool)]| {
        let all: Vec<Sample> = rows
            .iter()
            .enumerate()
            .map(|(i, (file, sha, istd))| {
                let mut s = Sample::new(file, sha, i as u32 + 1);
                s.istd = *istd;
                s
            })
            .collect();
        let out = massacc::check::<Vec<u8>, Slice>(
            &mut |_| Ok(switching()),
            &[("s.mzML".to_string(), String::new())],
            &[],
            Some(to_json(&all).as_bytes()),
            br#"{"entries":[]}"#,
            Some(b"name,ion,role\nion,230.1021,reference\n"),
            None,
            &Params::default(),
        )
        .unwrap();
        let doc = parse(out.json.as_bytes()).unwrap();
        let file = &doc.get("files").unwrap().arr()[0];
        let flag = file.get("istd_file") == Some(&Value::Bool(true));
        let named = doc.get("files_by_name").map_or(0, |v| v.arr().len());
        (flag, named)
    };
    let other = "c".repeat(64);
    let exchanged = check(&[("s.mzML", &other, false), ("before.mzML", &own, true)]);
    assert_eq!(exchanged, (true, 0));
    assert_eq!(check(&[("s.mzML", &own, true)]), (true, 0));
    // another SHA-256 and the same name: used, and said
    assert_eq!(check(&[("s.mzML", &other, true)]), (true, 1));
}
