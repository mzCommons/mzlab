//! `peak table --columns ionratio --roles` on invented MRM files: two standards with a qualifier at half the quantifier, a sample on the same ratio and one far off.

use crate::execute;

fn b64(v: &[f64]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
    let mut s = String::new();
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            s.push(if i <= c.len() {
                A[(n >> (18 - 6 * i) & 63) as usize] as char
            } else {
                '='
            });
        }
    }
    s
}

fn peak(h: f64) -> Vec<f64> {
    (0..60)
        .map(|i| 50.0 + h * (-((i as f64 * 0.05 - 1.5) / 0.15).powi(2)).exp())
        .collect()
}

fn mzml(dir: &std::path::Path, name: &str, quant: f64, qual: f64) -> String {
    let t: Vec<f64> = (0..60).map(|i| i as f64 * 0.05).collect();
    let arr = |acc: &str, v: &[f64]| {
        format!("<binaryDataArray encodedLength=\"1\"><cvParam accession=\"MS:1000523\" name=\"64-bit float\"/><cvParam accession=\"{acc}\" name=\"x\"/><binary>{}</binary></binaryDataArray>", b64(v))
    };
    let chrom = |i: usize, id: &str, y: &[f64]| {
        format!("<chromatogram index=\"{i}\" id=\"{id}\" defaultArrayLength=\"60\"><cvParam accession=\"MS:1001473\" name=\"x\"/><binaryDataArrayList count=\"2\">{}{}</binaryDataArrayList></chromatogram>", arr("MS:1000595", &t), arr("MS:1000515", y))
    };
    let xml = format!(
        "<mzML><run><chromatogramList count=\"2\">{}{}</chromatogramList></run></mzML>",
        chrom(0, "SRM SIC Q1=300.1 Q3=100.1 CE=20 sample=1", &peak(quant)),
        chrom(1, "SRM SIC Q1=300.1 Q3=200.1 CE=20 sample=1", &peak(qual))
    );
    let f = dir.join(name);
    std::fs::write(&f, xml).unwrap();
    f.display().to_string()
}

/// The files of one call, in a folder of its own: the tests run at the same time in one process.
fn files() -> Vec<String> {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("mzlab_ionratio_table_{}_{n}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    vec![
        mzml(&d, "std1.mzML", 1.0e4, 5.0e3),
        mzml(&d, "std2.mzML", 2.0e4, 1.0e4),
        mzml(&d, "ok.mzML", 1.5e4, 7.5e3),
        mzml(&d, "off.mzML", 1.5e4, 1.2e4),
    ]
}

fn verdicts(extra: &[&str]) -> Vec<(String, String)> {
    let f = files();
    let d = std::path::Path::new(&f[0]).parent().unwrap().to_path_buf();
    let w = d.join("w.json");
    let win = |file: usize, tr: usize| {
        format!("{{\"file\":{file},\"tr\":{tr},\"a\":1.0,\"b\":2.0,\"baseline\":\"zero\"}}")
    };
    let all: Vec<String> = (0..4).flat_map(|k| [win(k, 0), win(k, 1)]).collect();
    std::fs::write(&w, format!("[{}]", all.join(","))).unwrap();
    let mut a: Vec<String> = vec!["peak".into(), "table".into()];
    a.extend(f.iter().cloned());
    a.extend([
        "--windows".into(),
        w.display().to_string(),
        "--columns".into(),
        "ionratio".into(),
    ]);
    a.extend(extra.iter().map(|s| s.to_string()));
    let o = execute(&a);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let t = String::from_utf8(o.stdout).unwrap();
    t.lines()
        .skip(1)
        .map(|l| l.split(',').map(str::to_string).collect::<Vec<_>>())
        .filter(|c| !c[c.len() - 1].is_empty())
        .map(|c| (c[1].clone(), c[c.len() - 1].clone()))
        .collect()
}

#[test]
fn the_roles_come_from_the_names_and_the_verdicts_follow_the_standards() {
    let v = verdicts(&[]);
    let get = |n: &str| v.iter().find(|x| x.0 == n).map(|x| x.1.clone());
    assert_eq!(get("ok").as_deref(), Some("pass"), "{v:?}");
    assert_eq!(get("off").as_deref(), Some("fail"), "{v:?}");
}

#[test]
fn a_roles_file_replaces_the_role_of_the_name() {
    let d = std::env::temp_dir().join(format!("mzlab_ionratio_roles_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let r = d.join("roles.json");
    // no standard at all: nothing to judge against
    std::fs::write(&r, r#"{"std1":"sample","std2":"sample"}"#).unwrap();
    assert!(verdicts(&["--roles", &r.display().to_string()]).is_empty());
}
