fn main() {
    // What people see: 27.1 and 27.1.1, while files and packages always need three numbers (27.1.0)
    let v = std::env::var("CARGO_PKG_VERSION").unwrap();
    println!("cargo:rustc-env=FLASHR_SHOWN={}", v.strip_suffix(".0").unwrap_or(&v));
    let attrs = tauri_build::Attributes::new().windows_attributes(
        tauri_build::WindowsAttributes::new().app_manifest(include_str!("windows-app-manifest.xml")),
    );
    tauri_build::try_build(attrs).expect("tauri-build mislukt");
}
