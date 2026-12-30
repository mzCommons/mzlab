//! `quant lipids` on an invented table: a standard of PC, a PC lipid and a ceramide with no standard.
use super::run;

fn files(tag: &str) -> [String; 3] {
    let dir = std::env::temp_dir().join(format!("mzlab_lipids_{tag}_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let write = |name: &str, text: &str| {
        let p = dir.join(name);
        std::fs::write(&p, text).unwrap();
        p.display().to_string()
    };
    [
        write(
            "t.csv",
            "id,mz,rt,datafile:A.mzML:area\n1,700,5,1000\n2,760.5,5.1,500\n3,540.5,5.2,70\n",
        ),
        write(
            "n.csv",
            "id,compound_name,method,adduct\n2,PC 34:1,matchedlipid,[M+H]+\n3,Cer d18:1/16:0,matchedlipid,[M+H]+\n",
        ),
        write("s.csv", "id,class,conc,unit\n1,PC,10,nM\n"),
    ]
}

fn go([t, n, s]: &[String; 3], extra: &[&str]) -> crate::Outcome {
    let mut a = vec![t.clone(), n.clone(), "--standards".to_string(), s.clone()];
    a.extend(["--polarity", "positive"].map(String::from));
    a.extend(extra.iter().map(|x| x.to_string()));
    run(a)
}

#[test]
fn every_line_says_if_it_is_absolute_and_how_it_was_tried() {
    let f = files("ok");
    let got = go(&f, &[]);
    assert_eq!(got.code, 0, "{}", got.stderr);
    let csv = String::from_utf8(got.stdout).unwrap();
    assert!(
        csv.contains("lipid,PC,PC 34:1,A,absolute,5,nM,500,1,standard_of_the_class,"),
        "{csv}"
    );
    assert!(csv.contains("class,Cer,,A,relative,70,area,70,,no_standard,"));
    assert!(csv
        .lines()
        .skip(1)
        .all(|l| l.ends_with(",synthetic mixture only")));
    assert!(got.stderr.contains("not a concentration"), "{}", got.stderr);
    let json = String::from_utf8(go(&f, &["--json"]).stdout).unwrap();
    let v = mzlab_core::json::parse(json.as_bytes()).unwrap();
    assert_eq!(v.get("schema").unwrap().str(), Some("lipid-amounts/1"));
    assert!(v.get("citation").is_some());
}

#[test]
fn a_missing_file_a_bad_standard_file_and_a_bad_mode_have_their_own_codes() {
    let f = files("err");
    let with = |k: usize, path: &str| {
        let mut g = f.clone();
        g[k] = path.to_string();
        go(&g, &[]).code
    };
    assert_eq!(with(0, "/no/t.csv"), 4);
    assert_eq!(with(2, "/no/s.csv"), 4);
    assert_eq!(with(2, &f[1]), 3);
    assert_eq!(go(&f, &["--polarity", "both"]).code, 2);
    assert_eq!(run(vec![f[0].clone()]).code, 2);
}
