//! `quant.targets` without `da` on high-resolution files: centroid scans keep the default half window in Da and the run says so; on a profile a
//! row whose ion reaches out of the measured window is flagged.

use mzlab_core::idxread::Index;
use mzlab_core::json::Value;
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::upload::prepare;
use mzlab_feat::quant_targets::{run, Outcome};

mod common_quant;
use common_quant::{mzml, mzml_of, Ion, SCANS, STEP};

fn index_of(mzml: &[u8]) -> Index<Vec<u8>> {
    let mut src = mzml.to_vec();
    let p = prepare(&mut src, mzml.len() as u64, "x.mzML").unwrap();
    let bytes = build_mzml_to_vec(&p.table, mzml, 64 << 20).unwrap().0;
    let n = bytes.len() as u64;
    Index::open(bytes, n).unwrap()
}

#[test]
fn high_resolution_centroids_keep_the_window_in_da_and_say_so() {
    // a time-of-flight analyzer in the header: a high-resolution centroid file
    let ions = [
        Ion(200.01234, 5.0, 20000.0, 0.1),
        Ion(340.05678, 6.0, 20000.0, 0.1),
        Ion(452.09876, 3.0, 15000.0, 0.1),
    ];
    let file = String::from_utf8(mzml(&ions, 7)).unwrap().replace(
        "<run id=\"r\">",
        "<instrumentConfigurationList count=\"1\"><instrumentConfiguration id=\"IC1\"><componentList count=\"1\"><analyzer order=\"1\">\
         <cvParam cvRef=\"MS\" accession=\"MS:1000084\" name=\"time-of-flight\"/></analyzer></componentList></instrumentConfiguration>\
         </instrumentConfigurationList><run id=\"r\">",
    );
    let table = |p: &[(String, Value)]| -> Outcome {
        let names = vec!["s1.mzML".to_string()];
        let targets = b"id,mz,rt_min,rt_max\na,200.01234,4,6\n";
        run(&mut |_| Ok(index_of(file.as_bytes())), &names, targets, p).unwrap()
    };
    let auto = table(&[]);
    let asked = table(&[("da".to_string(), Value::Str("0.5".to_string()))]);
    assert_eq!(auto.csv, asked.csv);
    assert!(
        auto.log.contains("warn.quant.targets.centroidDa"),
        "{}",
        auto.log
    );
    assert!(!asked.log.contains("centroidDa"));
}

#[test]
fn an_ion_outside_the_window_of_its_profile_file_is_flagged() {
    // three narrow steady ions set the window; the fourth sits 50 ppm above the m/z asked for
    let ions = [
        (300.0, 40000.0),
        (400.0, 40000.0),
        (450.0, 40000.0),
        (500.0 * (1.0 + 50e-6), 20000.0),
    ];
    let scans: Vec<(Vec<f64>, Vec<f64>)> = (0..SCANS)
        .map(|k| {
            let rt = k as f64 * STEP;
            let time = (-(rt - 5.0).powi(2) / (2.0 * 0.1 * 0.1)).exp();
            let (mut mz, mut y) = (Vec::new(), Vec::new());
            for (centre, height) in ions {
                for n in -30..=30 {
                    let ppm = f64::from(n) * 3.0;
                    mz.push(centre * (1.0 + ppm * 1e-6));
                    y.push(height * time * (-(ppm / 15.0).powi(2) / 2.0).exp() + 1.0);
                }
            }
            (mz, y)
        })
        .collect();
    let file = String::from_utf8(mzml_of(&scans)).unwrap().replace(
        "accession=\"MS:1000127\" name=\"centroid spectrum\"",
        "accession=\"MS:1000128\" name=\"profile spectrum\"",
    );
    let targets = b"id,mz,rt_min,rt_max\nsteady,300,4,6\nout,500,4,6\n";
    let names = vec!["p1.mzML".to_string()];
    let o = run(&mut |_| Ok(index_of(file.as_bytes())), &names, targets, &[]).unwrap();
    let row = |id: &str| {
        o.csv
            .lines()
            .find(|l| l.contains(&format!(",{id},")))
            .unwrap()
    };
    assert!(row("out").contains("cut_by_window"), "{}", o.csv);
    assert!(!row("steady").contains("cut_by_window"), "{}", o.csv);
    assert!(o.log.contains("warn.quant.targets.windowCut"), "{}", o.log);
}
