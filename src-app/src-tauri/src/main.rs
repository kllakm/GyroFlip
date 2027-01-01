#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(has_webview2_dll)]
const WEBVIEW2_LOADER: &[u8] = include_bytes!("../WebView2Loader.dll");

#[cfg(has_webview2_dll)]
fn preload_webview2_loader() {
    use std::fs;
    use std::path::PathBuf;
    use windows::core::PCWSTR;
    use windows::Win32::System::LibraryLoader::LoadLibraryW;

    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join("OpenStation");
    let _ = fs::create_dir_all(&dir);
    let dll_path = dir.join("WebView2Loader.dll");
    if !dll_path.exists() {
        let _ = fs::write(&dll_path, WEBVIEW2_LOADER);
    }
    let wide: Vec<u16> = dll_path
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let _ = LoadLibraryW(PCWSTR(wide.as_ptr()));
    }
}

fn main() {
    if !openstation::init_single_instance() {
        return;
    }

    #[cfg(has_webview2_dll)]
    preload_webview2_loader();

    openstation::run();
}
