//! The table of a trace in every separator, with a decimal point and a decimal comma.

use super::{row, trace};

#[test]
fn every_separator_gives_the_same_row() {
    for line in [
        "0.5,40.25",
        "0.5, 40.25",
        "0.5 ,40.25",
        "0.5;40.25",
        "0.5\t40.25",
        "0.5 40.25",
        "  0.5   40.25",
        "0,5;40,25",
        "0,5\t40,25",
        "0,5 40,25",
        "\u{feff}0,5;40,25;9",
        "0.5,40.25,9",
    ] {
        assert_eq!(row(line), Some((0.5, 40.25)), "{line:?}");
    }
    assert_eq!(row("1,2,3"), Some((1.0, 2.0)));
    assert_eq!(row("5 ,3"), Some((5.0, 3.0)));
    // an empty intensity is no number, and the next column is not the intensity
    for line in [
        "rt;intensity",
        "0,5;;40",
        "0.5,,40",
        "1.234,5;40",
        "0,x",
        "",
    ] {
        assert_eq!(row(line), None, "{line:?}");
    }
}

#[test]
fn a_decimal_comma_gives_the_peaks_of_the_decimal_point() {
    let dir = crate::extract::tests::dir("trace-table");
    let point: String = (0..400)
        .map(|i| {
            let t = f64::from(i) * 0.01;
            let y = 50.0 + 1e4 * (-((t - 2.0) / 0.05).powi(2) / 2.0).exp();
            format!("{t:.3},{y:.2}\n")
        })
        .collect();
    let comma = point.replace(',', ";").replace('.', ",");
    let (a, b) = (dir.join("point.csv"), dir.join("comma.csv"));
    std::fs::write(&a, format!("rt_min,intensity\n{point}")).unwrap();
    std::fs::write(
        &b,
        format!("rt_min;intensity\r\n{}", comma.replace('\n', "\r\n")),
    )
    .unwrap();
    let (a, b) = (a.to_str().unwrap(), b.to_str().unwrap());
    assert_eq!(trace(a), trace(b));
    let run = |cmd: &str, f: &str| {
        let args = ["peak", cmd, f].map(String::from);
        let o = crate::execute(&args);
        assert_eq!(o.code, 0, "{}", o.stderr);
        o.stdout
    };
    for cmd in ["auto", "auto-lr", "noise", "candidates"] {
        assert_eq!(run(cmd, a), run(cmd, b), "peak {cmd}");
    }
    for bad in ["nan", "1e400", "inf"] {
        for args in [
            vec!["peak", "edges", a, "--at", bad],
            vec!["peak", "auto", a, "--from", bad],
            vec!["peak", "auto-lr", a, "--to", bad],
            vec!["peak", "area", a, "--from", bad, "--to", "3"],
            vec![
                "peak", "window", a, "--at", bad, "--end", "1", "--other", "3",
            ],
        ] {
            let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
            assert_eq!(crate::execute(&args).code, 2, "{args:?}");
        }
    }
}

#[test]
fn the_notes_of_a_trace_reach_a_client_without_a_terminal() {
    let dir = crate::extract::tests::dir("trace-notes");
    let f = dir.join("t.csv");
    std::fs::write(&f, "rt,i\n2,5\n1,6\nn/a,7\n3,8\n").unwrap();
    let (t, said) = crate::said::listen(|| trace(f.to_str().unwrap()).unwrap());
    assert_eq!(t, (vec![1.0, 2.0, 3.0], vec![6.0, 5.0, 8.0]));
    assert!(said[0].contains("line 4"), "{said:?}");
    assert!(said[1].contains("sorted by time"), "{said:?}");
}
