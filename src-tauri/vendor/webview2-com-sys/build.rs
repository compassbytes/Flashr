// Flashr: de WebView2-loader zit als bytes in de exe (zie src/loader.rs), er wordt niets meer gelinkt.
fn main() {
    println!("cargo:rustc-link-lib=advapi32");
}
