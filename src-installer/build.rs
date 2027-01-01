use std::path::Path;

fn main() {
    println!("cargo:rustc-check-cfg=cfg(has_payload)");
    println!("cargo:rustc-check-cfg=cfg(has_webview2_dll)");
    let p_app = Path::new("payload/OpenStation.exe");
    let p_wv2 = Path::new("payload/WebView2Loader.dll");

    println!("cargo:rerun-if-changed=payload/OpenStation.exe");
    println!("cargo:rerun-if-changed=payload/WebView2Loader.dll");
    println!("cargo:rerun-if-changed=icons/icon.ico");
    println!("cargo:rerun-if-changed=icons/icon.png");

    if p_app.exists() {
        println!("cargo:rustc-cfg=has_payload");
    }
    if p_wv2.exists() {
        println!("cargo:rustc-cfg=has_webview2_dll");
    }

    tauri_build::build();
}
