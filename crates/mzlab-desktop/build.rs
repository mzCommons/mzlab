fn main() {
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
