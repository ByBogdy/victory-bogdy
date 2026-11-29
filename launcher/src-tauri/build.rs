// SPDX-License-Identifier: GPL-3.0-or-later
// The launcher's icon is the runtime's own VI monogram, drawn by the same
// code (no bitmap is kept in the repository).
#[path = "../../runtime/crates/victory-gpu/src/branding.rs"]
#[allow(dead_code)]
mod branding;

fn main() {
    let icon = std::path::Path::new("icons").join("icon.ico");
    let bytes = branding::icon_file();
    if std::fs::read(&icon).ok().as_deref() != Some(bytes.as_slice()) {
        std::fs::create_dir_all("icons").expect("icons folder");
        std::fs::write(&icon, bytes).expect("write the VI icon");
    }
    println!("cargo:rerun-if-changed=../../runtime/crates/victory-gpu/src/branding.rs");
    tauri_build::build()
}