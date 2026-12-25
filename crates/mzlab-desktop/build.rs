fn main() {
    // the libraries of the system come from the system's folder only: never a file of the same name beside a program run from Downloads or a USB stick
    if std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|e| e == "msvc") {
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    }
    #[cfg(feature = "app")]
    {
        println!("cargo:rerun-if-changed=windows/app.manifest");
        let win = tauri_build::WindowsAttributes::new()
            .app_manifest(include_str!("windows/app.manifest"));
        let attrs = tauri_build::Attributes::new().windows_attributes(win);
        if let Err(e) = tauri_build::try_build(attrs) {
            println!("{e:#}");
            std::process::exit(1);
        }
    }
}
