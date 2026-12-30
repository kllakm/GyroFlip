use std::path::Path;

fn main() {
    println!("cargo:rustc-check-cfg=cfg(has_payload)");
    let p_app = Path::new("payload/GyroFlip.exe");
    let p_vigem = Path::new("payload/ViGEmBusSetup_x64.msi");
    let p_hidhide = Path::new("payload/HidHide_x64.exe");

    println!("cargo:rerun-if-changed=payload/GyroFlip.exe");
    println!("cargo:rerun-if-changed=payload/ViGEmBusSetup_x64.msi");
    println!("cargo:rerun-if-changed=payload/HidHide_x64.exe");

    if p_app.exists() && p_vigem.exists() && p_hidhide.exists() {
        println!("cargo:rustc-cfg=has_payload");
    }

    tauri_build::build();
}
