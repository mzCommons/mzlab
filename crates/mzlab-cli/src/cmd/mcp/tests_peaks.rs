//! `--peaks`: the commands that print scan peaks are tools only when the person who starts the server says so; a call never turns them on.

use super::tests::{call, server};
use super::tools::{list_with, PEAK_TOOLS};
use super::Share;

fn names(peaks: bool) -> Vec<String> {
    list_with(peaks)
        .arr()
        .iter()
        .map(|t| t.get("name").unwrap().str().unwrap().to_string())
        .collect()
}

#[test]
fn the_peak_commands_are_tools_only_with_peaks() {
    let (off, on) = (names(false), names(true));
    for c in PEAK_TOOLS {
        let n = c.replace(' ', "_");
        assert!(!off.contains(&n), "{n} without --peaks");
        assert!(on.contains(&n), "{n} with --peaks");
    }
    // the other commands that dump raw scans stay out in both cases
    for gone in ["raw_scan", "raw_profile", "dad_spectrum", "flow_run"] {
        assert!(!on.contains(&gone.to_string()), "{gone}");
    }
    assert_eq!(on.len(), off.len() + PEAK_TOOLS.len());
}

#[test]
fn a_call_without_peaks_is_an_unknown_tool_and_with_peaks_it_reads_ms2() {
    let mut s = server("peaks_off", Share::Tables);
    std::fs::write(s.root.join("dda.mzML"), crate::flow_ms2_tests::dda_mzml()).unwrap();
    let args = r#"{"args":["dda.mzML"],"flags":{"rt":"2","ms-level":"2"}}"#;
    let line = format!(
        r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"spectrum_get","arguments":{args}}}}}"#
    );
    let refused = super::tests::ask(&mut s, &line);
    assert!(
        refused.get("error").is_some(),
        "unknown tool without --peaks"
    );
    s.peaks = true;
    let r = call(&mut s, "spectrum_get", args);
    let text = r.get("content").unwrap().arr()[0]
        .get("text")
        .unwrap()
        .str()
        .unwrap()
        .to_string();
    assert!(r.get("isError").unwrap().bool() == Some(false), "{text}");
    assert!(text.contains("250.1"), "the peaks of the MS2 scan: {text}");
}
