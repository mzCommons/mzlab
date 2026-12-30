use super::curve_text;

#[test]
fn calibration_keeps_the_ratio_decision_on_both_transitions() {
    let standards =
        b"sample,concentration,role\ns1,1,standard\ns2,2,standard\ns3,3,standard\nu,,sample\n";
    for (reference, verdict, expected) in [
        ("0.5", "pass", "pass"),
        ("0.2", "fail", "fail"),
        ("", "pass", "not checked"),
    ] {
        let mut input = String::from(
            "sample,channel,area,ion_ratio,ion_ratio_ref,ion_ratio_tol,ion_ratio_eu,ion_ratio_40\n",
        );
        for (s, x) in [("s1", 10), ("s2", 20), ("s3", 30), ("u", 16)] {
            input+=&format!("{s},500>100,{x},,,,,\n{s},500>200,{},0.5,{reference},0.25,{verdict},{verdict}\n{s},600>100,{x},,,,,\n",x/2);
        }
        let (doc, csv, _) = curve_text(&[], input.as_bytes(), standards).unwrap();
        assert!(doc.contains("\"ion_ratios\""));
        for channel in ["500>100", "500>200", "600>100"] {
            let line = csv
                .lines()
                .find(|l| l.starts_with(&format!("{channel},u,")))
                .unwrap();
            let status = if channel == "600>100" {
                "not checked"
            } else {
                expected
            };
            assert!(line.ends_with(&format!(",{status},{status}")), "{line}");
            assert!((line.split(',').nth(7).unwrap().parse::<f64>().unwrap() - 1.6).abs() < 1e-10);
        }
    }
}

#[test]
fn quantifier_keeps_the_entire_worst_ratio_in_either_order() {
    let standards =
        b"sample,concentration,role\ns1,1,standard\ns2,2,standard\ns3,3,standard\nu,,sample\n";
    let checks = ["0.1,0.5,0.25,fail,fail", "0.35,0.5,0.25,fail,pass"];
    for order in [vec![0], vec![0, 1], vec![1, 0]] {
        let mut input = String::from(
            "sample,channel,area,ion_ratio,ion_ratio_ref,ion_ratio_tol,ion_ratio_eu,ion_ratio_40\n",
        );
        let channel = |index: usize| format!("{}>{index}", checks.len() + 2);
        for (sample, area) in [("s1", 100), ("s2", 200), ("s3", 300), ("u", 160)] {
            input += &format!("{sample},{},{area},,,,,\n", channel(1));
            for &i in &order {
                input += &format!(
                    "{sample},{},{},{}\n",
                    channel(i + 2),
                    area * [10, 35][i] / 100,
                    checks[i]
                );
            }
        }
        let (_, csv, _) = curve_text(&[], input.as_bytes(), standards).unwrap();
        let row = |index| {
            csv.lines()
                .find(|line| line.starts_with(&format!("{},u,", channel(index))))
                .unwrap()
        };
        for &i in &order {
            assert!(row(i + 2).ends_with(checks[i]), "{}", row(i + 2));
        }
        let quantifier = row(1);
        assert_eq!(quantifier.split(',').nth(10), Some("ok"));
        assert!(quantifier.ends_with(checks[0]), "{quantifier}");
        assert!(
            (quantifier
                .split(',')
                .nth(7)
                .unwrap()
                .parse::<f64>()
                .unwrap()
                - 1.6)
                .abs()
                < 1e-10
        );
    }
}

#[test]
fn a_named_quantifier_gets_the_verdict_without_a_precursor() {
    let standards =
        b"sample,concentration,role\ns1,1,standard\ns2,2,standard\ns3,3,standard\nu,,sample\n";
    // the table of `quant.targets`: ids of any shape, the qualifier names its quantifier
    let mut targets = String::from(
        "file,id,area,state,ion_ratio,ion_ratio_ref,ion_ratio_tol,ion_ratio_eu,ion_ratio_40,quantifier\n",
    );
    // SIM windows of a manual table: one name, `quant` on the quantifier
    let mut sim = String::from(
        "sample,channel,label,area,ion_ratio,ion_ratio_ref,ion_ratio_tol,ion_ratio_eu,ion_ratio_40\n",
    );
    for (s, x) in [("s1", 10), ("s2", 20), ("s3", 30), ("u", 16)] {
        targets += &format!(
            "{s},main,{x},detected,,,,,,\n{s},second,{},detected,0.5,0.2,0.25,fail,fail,main\n",
            x / 2
        );
        sim += &format!(
            "{s},117,Inventol quant,{x},,,,,\n{s},119,Inventol,{},0.5,0.2,0.25,fail,fail\n",
            x / 2
        );
    }
    for (input, quantifier) in [(targets, "main"), (sim, "Inventol quant")] {
        let (_, csv, _) = curve_text(&[], input.as_bytes(), standards).unwrap();
        let line = csv
            .lines()
            .find(|l| l.starts_with(&format!("{quantifier},u,")))
            .unwrap();
        assert!(line.ends_with(",fail,fail"), "{line}");
    }
}

#[test]
fn a_qualifier_under_the_same_name_is_evidence_and_not_a_second_peak() {
    let standards =
        b"sample,concentration,role\ns1,1,standard\ns2,2,standard\ns3,3,standard\nu,,sample\n";
    // the table of the manual integrations of two SIM windows that share their name
    let mut input = String::from(
        "sample,channel,label,area,start_min,end_min,ion_ratio,ion_ratio_ref,ion_ratio_tol,ion_ratio_eu,ion_ratio_40\n",
    );
    for (s, x) in [("s1", 10), ("s2", 20), ("s3", 30), ("u", 16)] {
        input += &format!(
            "{s},117,Inventol,{x},1,2,,,,,\n{s},119,Inventol,{},1,2,0.5,0.2,0.25,fail,fail\n",
            x / 2
        );
    }
    let (_, csv, warn) = curve_text(&[], input.as_bytes(), standards).unwrap();
    let line = csv.lines().find(|l| l.starts_with("Inventol,u,")).unwrap();
    assert!(
        (line.split(',').nth(7).unwrap().parse::<f64>().unwrap() - 1.6).abs() < 1e-10,
        "{line}"
    );
    assert!(line.ends_with(",fail,fail"), "{line}");
    assert!(!warn.iter().any(|w| w.ends_with(".several")), "{warn:?}");
}
