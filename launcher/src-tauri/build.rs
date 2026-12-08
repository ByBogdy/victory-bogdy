// SPDX-License-Identifier: GPL-3.0-or-later
// The launcher's icon (window, taskbar and the program file) is the project's logo (16 to 256
// pixels). The repository keeps only text, so the .ico file is stored as base64 in
// `launcher\branding\logo-ico.json` (one JSON string); `icons\icon.ico` is its decoded copy for Tauri.

fn decode_base64(text: &str) -> Vec<u8> {
    fn value(c: u8) -> u32 {
        match c {
            b'A'..=b'Z' => u32::from(c - b'A'),
            b'a'..=b'z' => u32::from(c - b'a') + 26,
            b'0'..=b'9' => u32::from(c - b'0') + 52,
            b'+' => 62,
            b'/' => 63,
            _ => panic!("launcher/branding/logo-ico.json: not base64"),
        }
    }
    let digits: Vec<u8> = text
        .bytes()
        .filter(|c| !c.is_ascii_whitespace() && *c != b'"' && *c != b'=')
        .collect();
    let mut out = Vec::with_capacity(digits.len() * 3 / 4);
    for chunk in digits.chunks(4) {
        let mut n = 0u32;
        for (i, c) in chunk.iter().enumerate() {
            n |= value(*c) << (18 - 6 * i);
        }
        let bytes = n.to_be_bytes();
        out.extend_from_slice(&bytes[1..chunk.len()]);
    }
    out
}

fn main() {
    let logo = std::path::Path::new("..")
        .join("branding")
        .join("logo-ico.json");
    let icon = std::path::Path::new("icons").join("icon.ico");
    let text = std::fs::read_to_string(&logo).expect("launcher/branding/logo-ico.json");
    let bytes = decode_base64(&text);
    assert!(
        bytes.starts_with(&[0, 0, 1, 0]),
        "launcher/branding/logo-ico.json is not an .ico file"
    );
    if std::fs::read(&icon).ok().as_deref() != Some(bytes.as_slice()) {
        std::fs::create_dir_all("icons").expect("icons folder");
        std::fs::write(&icon, bytes).expect("write the icon");
    }
    println!("cargo:rerun-if-changed=../branding/logo-ico.json");
    tauri_build::build()
}
