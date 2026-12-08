// SPDX-License-Identifier: GPL-3.0-or-later
// The launcher's icon (window, taskbar and the program file) is the project's logo, kept in
// `launcher\branding\logo.ico` (16 to 256 pixels); `icons\icon.ico` is its copy for Tauri.

fn main() {
    let logo = std::path::Path::new("..").join("branding").join("logo.ico");
    let icon = std::path::Path::new("icons").join("icon.ico");
    let bytes = std::fs::read(&logo).expect("launcher/branding/logo.ico");
    if std::fs::read(&icon).ok().as_deref() != Some(bytes.as_slice()) {
        std::fs::create_dir_all("icons").expect("icons folder");
        std::fs::write(&icon, bytes).expect("write the icon");
    }
    println!("cargo:rerun-if-changed=../branding/logo.ico");
    tauri_build::build()
}
