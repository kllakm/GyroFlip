use std::path::Path;

fn main() {
    println!("cargo:rustc-check-cfg=cfg(has_webview2_dll)");
    if Path::new("WebView2Loader.dll").exists() {
        println!("cargo:rustc-cfg=has_webview2_dll");
    }
    println!("cargo:rerun-if-changed=WebView2Loader.dll");
    tauri_build::build();
}
