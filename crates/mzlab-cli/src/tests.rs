//! `mzlab-cli features` writes the same table as the page: the CSV of the CLI on three synthetic mzML files is compared, character by character, with the one
//! the pipeline of the app gives on indexes built in memory (`run::recipe_for` -> `run::detect` -> `run::align` -> the export "full" of the table). Synthetic data only.

#[path = "flow_parity_data_tests.rs"]
mod flow_parity_data_tests;
// the helper that takes the crate version out of a `.mzfeat` (one source, in mzlab-feat/tests)
#[path = "../../mzlab-feat/tests/version_free/mod.rs"]
pub(crate) mod version_free;

use std::path::Path;

use mzlab_core::budget::sha256_hex;
use mzlab_core::idxread::Index;
use mzlab_core::json::Out;
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_core::upload::prepare;
use mzlab_feat::store::Slice;
use mzlab_ops::run::feat::run;
use mzlab_ops::run::table::core::{samples_json, table_file};

/// An mzML of Q1 scans every 3 s: a flat noise floor and two ions, one growing with the treatment time `t`.
pub(crate) fn mzml(t: f64) -> Vec<u8> {
    let mut w = MzmlWriter::new(
        Vec::new(),
        &Header {
            run: format!("t{t}"),
            ..Default::default()
        },
    )
    .unwrap();
    let n = 120;
    w.open_spectra(n).unwrap();
    for i in 0..n {
        let rt = 0.5 + 0.05 * i as f64;
        let g = |m: f64, c: f64, a: f64| (m, (a * (-0.5 * ((rt - c) / 0.07).powi(2)).exp()) as f32);
        let mut peaks = vec![
            g(241.3, 3.0, 3.0e6),
            g(257.3, 4.2, 1.0e5 * t),
            (150.0 + (i % 7) as f64, 2e3),
        ];
        peaks.retain(|p| p.1 > 100.0);
        peaks.sort_by(|a, b| a.0.total_cmp(&b.0));
        w.spectrum(&Spectrum {
            index: i,
            id: format!("sample=1 period=1 cycle={} experiment=1", i + 1),
            level: 1,
            rt,
            polarity: 1,
            profile: false,
            filter: "+ p ESI Q1MS [100.000-400.000]".into(),
            precursor: None,
            mz: peaks.iter().map(|p| p.0).collect(),
            intensity: peaks.iter().map(|p| p.1).collect(),
            wide: None,
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    w.finish().unwrap()
}

/// The table (`.mzfeat`) of the app on `files` (name, mzML bytes) and the files it names: the chain of the page, indexes in memory.
pub(crate) fn page_table(
    files: &[(String, Vec<u8>)],
    params: &str,
) -> (Vec<u8>, Vec<(String, String)>) {
    let idxs: Vec<Vec<u8>> = files
        .iter()
        .map(|(name, b)| {
            let mut src = b.clone();
            let p = prepare(&mut src, b.len() as u64, name).unwrap();
            build_mzml_to_vec(&p.table, b, 64 << 20).unwrap().0
        })
        .collect();
    let open = |k: usize| Index::open(idxs[k].clone(), idxs[k].len() as u64);
    // each file takes its own recipe (the levels of a unit-resolution file are measured on it) and the alignment fills each at its own floor, as the site does
    let recipe_of = |k: usize| run::recipe_for(params, &mut open(k).unwrap()).unwrap();
    let mut r = recipe_of(0);
    let det: Vec<Vec<u8>> = files
        .iter()
        .enumerate()
        .map(|(k, (n, _))| run::detect(&mut open(k).unwrap(), n, &recipe_of(k)).unwrap())
        .collect();
    if r.detect.axis.is_da() {
        r.screen
            .set_file_levels((0..files.len()).map(recipe_of).collect());
    }
    let (tables, origin) = run::read_files(&det).unwrap();
    (
        run::align(&tables, &origin, &r, open).unwrap(),
        origin.inputs.clone(),
    )
}

/// The align-only table of the browser runner: the recipe of `layers` (`run::layers_from_json`, or the text of the pool with `as_text`) over indexes built in memory, as `flow run` writes `ali.mzfeat`.
pub(crate) fn layered_table(files: &[(String, Vec<u8>)], layers: &str, as_text: bool) -> Vec<u8> {
    let idxs: Vec<Vec<u8>> = files
        .iter()
        .map(|(name, b)| {
            let mut src = b.clone();
            let p = prepare(&mut src, b.len() as u64, name).unwrap();
            build_mzml_to_vec(&p.table, b, 64 << 20).unwrap().0
        })
        .collect();
    let open = |k: usize| Index::open(idxs[k].clone(), idxs[k].len() as u64);
    // as_text: the recipe text the browser sends to the pool, `{"layers": [...]}`; each file takes its own recipe (`detect_file`) and the alignment
    // fills each file at the floor it estimated (`series_recipe`)
    let text = format!("{{\"layers\":{layers}}}");
    let parsed = run::layers_from_json(layers).unwrap();
    let recipe_of = |k: usize| {
        if as_text {
            run::recipe_for(&text, &mut open(k).unwrap()).unwrap()
        } else {
            run::recipe_of_layers(&mut open(k).unwrap(), &parsed).unwrap()
        }
    };
    let mut r = recipe_of(0);
    r.fill_gaps = false;
    let det: Vec<Vec<u8>> = files
        .iter()
        .enumerate()
        .map(|(k, (n, _))| {
            let mut rk = recipe_of(k);
            rk.fill_gaps = false;
            run::detect(&mut open(k).unwrap(), n, &rk).unwrap()
        })
        .collect();
    if r.detect.axis.is_da() {
        r.screen
            .set_file_levels((0..files.len()).map(recipe_of).collect());
    }
    let (tables, origin) = run::read_files(&det).unwrap();
    run::align(&tables, &origin, &r, open).unwrap()
}

/// The CSV of the app on `files`: the export "full" of `page_table`.
fn page_csv(files: &[(String, Vec<u8>)], params: &str) -> String {
    let (table, inputs) = page_table(files, params);
    let mut list = Out::default();
    list.raw("{\"files\":[");
    for (k, (n, s)) in inputs.iter().enumerate() {
        list.raw(if k > 0 { ",{\"name\":" } else { "{\"name\":" })
            .str(n)
            .raw(",\"sha256\":")
            .str(s)
            .raw("}");
    }
    list.raw("]}");
    let samples = samples_json(&list.0).unwrap();
    table_file(
        &mut Slice(&table),
        table.len() as u64,
        &samples,
        "",
        &sha256_hex(&table),
        1,
        "full",
    )
    .unwrap()
}

/// `convert.mzml` writes `indexedmzML` and the table step reads it.
#[test]
fn the_convert_step_writes_an_indexed_mzml_the_table_step_reads() {
    use mzlab_core::mzmlwrite::Options;
    let dir = std::env::temp_dir().join(format!("mzlab_cli_conv_{}", std::process::id()));
    let work = dir.join("work");
    std::fs::create_dir_all(&work).unwrap();
    // an mzML whose arrays are numpress: the one open format `import.raw` accepts without a vendor file
    let src = mzml(10.0);
    let mut sample = mzlab_core::mzml::read(&src[..]).unwrap();
    let mut w = MzmlWriter::with_options(
        Vec::new(),
        &Header::default(),
        Options {
            numpress: true,
            ..Default::default()
        },
    )
    .unwrap();
    w.open_spectra(sample.spectra.len()).unwrap();
    for s in &mut sample.spectra {
        // numpress needs three points in an array: add flat noise above the ions
        s.mz.extend([310.0, 320.0, 330.0]);
        s.intensity.extend([2e3, 2e3, 2e3]);
        s.wide = None;
        w.spectrum(s).unwrap();
    }
    w.close_spectra().unwrap();
    std::fs::write(dir.join("a.mzML"), w.finish().unwrap()).unwrap();
    let plan = br#"{"format":"mzflow/2","inputs":[{"name":"a.mzML","type":"raw"}],"steps":[
        {"id":"c","step":"convert.mzml@1","in":{"raw":"file:a.mzML"}},
        {"id":"t","step":"features.table@1","in":{"source":["c.mzml"]},"params":{"polarity":1}}]}"#;
    let (run, prov) = crate::flow::run_plan(plan, &dir, &work, 1, None).unwrap();
    assert!(
        run.skipped.is_empty() && !prov.contains("\"error\""),
        "{prov}"
    );
    let out = std::fs::read(work.join("c-a.mzML")).unwrap();
    let t = String::from_utf8_lossy(&out);
    assert!(t.contains("<indexedmzML ") && t.contains("version=\"4.2.6\""));
    let back = mzlab_core::mzml::read(&out[..]).unwrap();
    assert_eq!(back.spectra.len(), sample.spectra.len());
    // the table step reads the converted file; (`cli` is not used here: it shares a temporary folder per process with the other test)
    assert!(std::fs::metadata(work.join("t.csv")).unwrap().len() > 0);
    let _ = std::fs::remove_dir_all(&dir);
}

/// An mzML with numpress arrays gets the table of its plain twin through `features` (the index is built by the reader of the registry), and `canali` lists its channels.
#[test]
fn a_numpress_mzml_gives_the_table_of_its_plain_twin() {
    use mzlab_core::mzmlwrite::Options;
    let dir = std::env::temp_dir().join(format!("mzlab_cli_np_{}", std::process::id()));
    let tmp = dir.join("tmp");
    std::fs::create_dir_all(&tmp).unwrap();
    let sample = mzlab_core::mzml::read(&mzml(10.0)[..]).unwrap();
    let write = |numpress: bool, name: &str| {
        let mut w = MzmlWriter::with_options(
            Vec::new(),
            &Header::default(),
            Options {
                numpress,
                ..Default::default()
            },
        )
        .unwrap();
        w.open_spectra(sample.spectra.len()).unwrap();
        for s in &mut sample.spectra.clone() {
            // a longer array, so that the writer encodes it: flat noise above the ions
            s.mz.extend((0..40).map(|k| 310.0 + 2.5 * k as f64));
            s.intensity.extend([2e3; 40]);
            s.wide = None;
            w.spectrum(s).unwrap();
        }
        w.close_spectra().unwrap();
        let p = dir.join(name);
        std::fs::write(&p, w.finish().unwrap()).unwrap();
        p
    };
    let (plain, np) = (write(false, "plain.mzML"), write(true, "np.mzML"));
    assert!(std::fs::read_to_string(&np).unwrap().contains("MS:10027"));
    let rows = |p: &std::path::PathBuf, sub: &str| {
        let t = tmp.join(sub);
        std::fs::create_dir_all(&t).unwrap();
        let csv = crate::features(std::slice::from_ref(p), "{}", &t).unwrap();
        csv.lines()
            .map(|l| l.split(',').take(3).collect::<Vec<_>>().join(","))
            .collect::<Vec<_>>()
    };
    let (a, b) = (rows(&plain, "a"), rows(&np, "b"));
    assert!(a.len() > 1, "{a:?}");
    assert_eq!(a, b);
    let ch = cli(&["file", "channels", np.to_str().unwrap()]);
    assert_eq!(ch.code, 0, "{}", ch.stderr);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The command of `main.rs`, run in this process (a binary built for the test would be a second build of the engine with another panic profile).
fn cli(args: &[&str]) -> crate::Outcome {
    let a: Vec<String> = args.iter().map(|x| x.to_string()).collect();
    crate::execute(&a)
}

/// Two `features` runs of one process (threads of a test, a library caller) keep their indexes apart: each gets the CSV it would get alone.
#[test]
fn concurrent_features_runs_do_not_share_their_index_folder() {
    let dir = std::env::temp_dir().join(format!("mzlab_cli_conc_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let paths: Vec<String> = [0.0, 10.0, 30.0]
        .iter()
        .map(|&t| {
            let p = dir.join(format!("std_t{:03}min.mzML", t as u32));
            std::fs::write(&p, mzml(t)).unwrap();
            p.to_string_lossy().into_owned()
        })
        .collect();
    let mut args: Vec<&str> = vec!["features"];
    args.extend(paths.iter().map(String::as_str));
    let alone = cli(&args).stdout;
    let runs: Vec<Vec<u8>> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..4).map(|_| s.spawn(|| cli(&args).stdout)).collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert!(!alone.is_empty());
    assert!(runs.iter().all(|r| *r == alone));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_csv_of_the_cli_is_the_one_of_the_page() {
    let dir = std::env::temp_dir().join(format!("mzlab_cli_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let files: Vec<(String, Vec<u8>)> = [0.0, 10.0, 30.0]
        .iter()
        .map(|&t| (format!("std_t{:03}min.mzML", t as u32), mzml(t)))
        .collect();
    let paths: Vec<String> = files
        .iter()
        .map(|(n, b)| {
            let p = dir.join(n);
            std::fs::write(&p, b).unwrap();
            p.to_string_lossy().into_owned()
        })
        .collect();
    let mut args: Vec<&str> = vec!["features"];
    args.extend(paths.iter().map(String::as_str));

    // default recipe, to a folder
    let out = dir.join("out");
    std::fs::create_dir_all(&out).unwrap();
    let mut a = args.clone();
    a.extend(["--out", out.to_str().unwrap()]);
    let o = cli(&a);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let got = std::fs::read_to_string(out.join("features.csv")).unwrap();
    let want = page_csv(&files, "");
    assert_eq!(got, want, "default recipe");
    let lines: Vec<&str> = got.lines().collect();
    assert!(
        lines[0].starts_with("id,mz,rt,rt_range:min,rt_range:max,charge,datafile:std_t000min:area"),
        "{}",
        lines[0]
    );
    assert!(
        !lines[0].to_lowercase().split(',').any(|c| c == "formula"),
        "no bare formula column"
    );
    assert!(lines.len() > 2, "the ions are rows of the table");

    // the numbers of the panel from a JSON file, to a .csv file, standard output untouched
    let params = r#"{"min_height": 5e4, "fill": false}"#;
    let pj = dir.join("params.json");
    std::fs::write(&pj, params).unwrap();
    let csv = dir.join("series.csv");
    let mut a = args.clone();
    a.extend([
        "--params",
        pj.to_str().unwrap(),
        "--out",
        csv.to_str().unwrap(),
    ]);
    let o = cli(&a);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(o.stdout.is_empty());
    assert_eq!(
        std::fs::read_to_string(&csv).unwrap(),
        page_csv(&files, params),
        "params file"
    );

    // a polarity preset is the recipe `{"polarity": -1}`: no negative scan, no row
    let mut a = args.clone();
    a.extend(["--preset", "neg"]);
    let o = cli(&a);
    assert_eq!(
        String::from_utf8_lossy(&o.stdout),
        page_csv(&files, "{\"polarity\":-1}")
    );

    // --help and the usage errors
    assert!(String::from_utf8_lossy(&cli(&["features", "--help"]).stdout).contains("--preset"));
    assert_eq!(cli(&["features"]).code, 2);
    assert_eq!(
        cli(&["features", "--preset", "x", paths[0].as_str()]).code,
        2
    );
    let _ = std::fs::remove_dir_all(Path::new(&dir));
}
