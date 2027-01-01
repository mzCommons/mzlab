//! The ICH LOD and LOQ of `quant.curve`: which scatter a weighted line takes, and when the run says they cannot be trusted.

use super::tests::{close, exact, log_has, num, run};
use mzlab_core::json::Value;

#[test]
fn a_weighted_line_takes_the_scatter_at_its_lowest_standard() {
    let (r, s) = exact();
    let r = r.replace("s3,A,350,", "s3,A,356,");
    // weight 1/x at the lowest standard (x = 1) is 1, so σ = s_w; at a level of 2 it would be s_w·√2
    let (doc, _, _) = run(&[("weight", "1/x")], &r, &s);
    let c = doc.get("curves").unwrap().at(0).unwrap();
    let lod = c.get("lod").unwrap().at(0).unwrap();
    assert_eq!(
        lod.get("method").and_then(Value::str),
        Some("ich_3.3_s_lowest_standard_over_slope")
    );
    close(num(lod, "value"), 3.3 * num(c, "s_w") / num(c, "b"));
    let (doc, _, _) = run(&[("weight", "1/x"), ("exclude", "A|s1|test")], &r, &s);
    let c = doc.get("curves").unwrap().at(0).unwrap();
    let loq = c.get("loq").unwrap().at(0).unwrap();
    close(
        num(loq, "value"),
        10.0 * num(c, "s_w") * 2.0_f64.sqrt() / num(c, "b"),
    );
}

#[test]
fn a_limit_that_cannot_be_trusted_says_why() {
    let (r, s) = exact();
    let limits = "warn.flow.curve.limits".to_string();
    // five noisy standards that read well: nothing to say
    let noisy = r.replace("s1,A,150,", "s1,A,152,");
    let noisy = noisy.replace("s3,A,350,", "s3,A,356,");
    let (doc, _, warn) = run(&[("weight", "1")], &noisy, &s);
    assert!(!warn.contains(&limits), "{warn:?}");
    assert!(!log_has(&doc, "kept", "limit_few_points", "2"));
    // four standards: two degrees of freedom
    let (doc, _, warn) = run(&[("weight", "1"), ("exclude", "A|s5|test")], &noisy, &s);
    assert!(warn.contains(&limits), "{warn:?}");
    assert!(log_has(&doc, "kept", "limit_few_points", "2"));
    // the top standard pulls the unweighted line away from the lowest one
    let bent = r.replace("s5,A,1100,", "s5,A,1400,");
    let (doc, _, warn) = run(&[("weight", "1")], &bent, &s);
    assert!(warn.contains(&limits), "{warn:?}");
    assert!(
        log_has(&doc, "kept", "limit_above_standards", "20")
            || doc.get("log").unwrap().arr().iter().any(|l| {
                l.get("reason").and_then(Value::str) == Some("limit_low_standard_off")
            })
    );
}
