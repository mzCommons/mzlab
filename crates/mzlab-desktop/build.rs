fn main() {
    // the libraries of the system come from the system's folder only: never a file of the same name beside a program run from Downloads or a USB stick
    if std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|e| e == "msvc") {
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    }
    #[cfg(feature = "app")]
    {
        println!("cargo:rerun-if-changed=windows/app.manifest");
        page();
        let win = tauri_build::WindowsAttributes::new()
            .app_manifest(include_str!("windows/app.manifest"));
        let attrs = tauri_build::Attributes::new().windows_attributes(win);
        if let Err(e) = tauri_build::try_build(attrs) {
            println!("{e:#}");
            std::process::exit(1);
        }
    }
}

/// `web.pack` (prepare.py) where `src/web_file_app.rs` compiles it in; empty when it was not made, and then the app says so and ends.
#[cfg(feature = "app")]
fn page() {
    println!("cargo:rerun-if-changed=web.pack");
    let to =
        std::path::Path::new(&std::env::var("OUT_DIR").expect("set by cargo")).join("web.pack");
    let page = std::fs::read("web.pack").unwrap_or_else(|_| {
        println!("cargo:warning=no web.pack: run prepare.py, or the app has no page to show");
        Vec::new()
    });
    std::fs::write(to, page).expect("OUT_DIR is writable");
}
