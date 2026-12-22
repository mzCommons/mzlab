//! Native reference of the `flowpkg` `.wasm` export `flow_package` and of the app's `flow/package`: one operation of `mzlab_ops::flowpkg::native`, its bytes
//! on stdout (`tests/test_flow_package_wasm.py`). usage: flow_package <save|write|read|info|long> <params json> <body file>
use std::io::Write;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let body = std::fs::read(&a[2]).expect("body");
    let out = mzlab_ops::flowpkg::native(&a[0], &a[1], &body).unwrap_or_else(|e| {
        eprintln!("{}", e.to_json());
        std::process::exit(1)
    });
    std::io::stdout().write_all(&out).expect("stdout");
}
