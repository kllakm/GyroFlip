use std::path::Path;

fn main() {
    println!("cargo:rustc-check-cfg=cfg(has_payload)");
    println!("cargo:rustc-check-cfg=cfg(has_webview2_dll)");
    let p_app = Path::new("payload/GyroFlip.exe");
    let p_svc = Path::new("payload/GyroFlipService.exe");
    let p_vigem = Path::new("payload/ViGEmBusSetup_x64.msi");
    let p_hidhide = Path::new("payload/HidHide_x64.exe");
    let p_wv2 = Path::new("payload/WebView2Loader.dll");

    println!("cargo:rerun-if-changed=payload/GyroFlip.exe");
    println!("cargo:rerun-if-changed=payload/GyroFlipService.exe");
    println!("cargo:rerun-if-changed=payload/ViGEmBusSetup_x64.msi");
    println!("cargo:rerun-if-changed=payload/HidHide_x64.exe");
    println!("cargo:rerun-if-changed=payload/WebView2Loader.dll");
    println!("cargo:rerun-if-changed=icons/icon.ico");
    println!("cargo:rerun-if-changed=icons/icon.png");

    if p_app.exists() && p_svc.exists() && p_vigem.exists() && p_hidhide.exists() {
        println!("cargo:rustc-cfg=has_payload");
    }
    if p_wv2.exists() {
        println!("cargo:rustc-cfg=has_webview2_dll");
    }

    tauri_build::build();
}
