//! QA/QC of one ion (`api/qaqc`) in the plan of the shared routes: the app, the engine `.wasm` and `mzlab-cli peak qc` give the same bytes.
use super::{example, from_wasm, Got};
use serde_json::{json, Value};

/// The two questions of the QA/QC panel (`api/qaqc`): Da with the sample/blank ratio, ppm without; the series is the one example.
const QAQC: [&str; 2] = [
    "k=0&roles=sample&mz=250.1&rt=5&win=0.5&tol=0.5&unit=da&level=1&thr=3&ratio=1",
    "k=0&roles=qc&mz=250.1&rt=5&win=1&tol=900&unit=ppm&level=1&thr=3",
];

pub fn steps() -> [Value; 2] {
    QAQC.map(|q| json!({"op": "qaqc", "query": q}))
}

/// `mzlab-cli peak qc` for the same two questions: its members after `files` are the bytes of the page's answer.
pub fn check_the_cli(plan: &[Value], wasm: &[Value]) {
    let file = example().display().to_string();
    let flags = [
        "--rt 5 --da 0.5 --roles sample --ratio",
        "--rt 5 --win 1 --ppm 900 --roles qc",
    ];
    for (query, flags) in QAQC.iter().zip(flags) {
        let k = plan.iter().position(|s| s["query"] == *query).unwrap();
        let Got::Text(page) = from_wasm(&wasm[k]) else {
            panic!("{query}: {:?}", wasm[k]);
        };
        assert!(page.contains("\"rows\":[{"), "the ion is found: {page}");
        let mut args = vec!["peak", "qc", &file, "--mz", "250.1"];
        args.extend(flags.split(' '));
        let args: Vec<String> = args.into_iter().map(String::from).collect();
        let cli = String::from_utf8(mzlab_cli::execute(&args).stdout).unwrap();
        assert!(cli.trim_end().ends_with(&page[1..]), "{cli}\n{page}");
    }
}
