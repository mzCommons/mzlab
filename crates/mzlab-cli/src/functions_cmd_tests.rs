//! `file functions` on an invented Waters file: both readings, the correction of `--function`, a function that is not there.
use crate::functions_opt::tests::fixture;

fn cli(args: &[&str]) -> (u8, String, String) {
    let o = crate::execute(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    (o.code, String::from_utf8(o.stdout).unwrap(), o.stderr)
}

#[test]
fn the_automatic_reading_stays_beside_the_one_of_the_user() {
    let d = std::env::temp_dir().join(format!("mzlab-file-functions-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let lock = fixture::Waters {
        surveys: 60,
        every: 20,
        step: 0.013,
        energy: Some(6.0),
        reference: true,
        declared: false,
    };
    let file = d.join("lock.mzML");
    std::fs::write(&file, lock.mzml()).unwrap();
    let file = file.to_string_lossy();
    let (code, out, err) = cli(&["file", "functions", &file, "--json"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(out, "{\"schema\":\"functions/1\",\"functions\":[{\"function\":\"2\",\"scans\":3,\"level\":2,\"auto\":\"lock\",\"read\":\"lock\",\"by_user\":false}]}\n");
    let (code, out, _) = cli(&["file", "functions", &file, "--function", "2=ms2"]);
    assert_eq!(code, 0);
    assert!(
        out.contains("\"auto\":\"lock\",\"read\":\"ms2\",\"by_user\":true"),
        "{out}"
    );
    let (code, _, err) = cli(&["file", "functions", &file, "--function", "7=ms2"]);
    assert_eq!(code, 5, "{err}");
    assert!(err.contains('7'), "{err}");
    std::fs::remove_dir_all(d).unwrap();
}
