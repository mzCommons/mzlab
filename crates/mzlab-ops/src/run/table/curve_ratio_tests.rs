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
