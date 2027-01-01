//! `quant.targets` without `da` on high-resolution centroid scans: the areas stay those of the default half window in Da, and the run says so.

use mzlab_core::idxread::Index;
use mzlab_core::json::Value;
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::upload::prepare;
use mzlab_feat::quant_targets::{run, Outcome};

mod common_quant;
use common_quant::{mzml, Ion};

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
