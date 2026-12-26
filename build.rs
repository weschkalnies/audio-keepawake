//! Gibt den Windows-Programmen ihr Symbol. Auf anderen Systemen gibt es nichts zu tun.

#[path = "src/gui/icon.rs"]
mod icon;

use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/gui/icon.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let file = PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("icon.ico");
    std::fs::write(&file, ico(&[16, 20, 24, 32, 40, 48, 64, 256])).unwrap();
    winresource::WindowsResource::new()
        .set_icon(file.to_str().unwrap())
        .compile()
        .unwrap();
}

/// ICO-Datei mit unkomprimierten Bildern in 32 Bit.
fn ico(sizes: &[u32]) -> Vec<u8> {
    let mut directory = [0u16, 1, sizes.len() as u16].map(u16::to_le_bytes).concat();
    let mut images = Vec::new();
    let start = 6 + 16 * sizes.len();
    for &size in sizes {
        let offset = (start + images.len()) as u32;
        // Die Höhe zählt doppelt, weil nach den Farben noch eine Maske folgt.
        for value in [40, size, size * 2, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
            images.extend(u32::to_le_bytes(value));
        }
        let pixels = icon::picture(size, icon::GREEN);
        for row in pixels.chunks_exact(size as usize * 4).rev() {
            for pixel in row.chunks_exact(4) {
                images.extend([pixel[2], pixel[1], pixel[0], pixel[3]]);
            }
        }
        // Leere Maske, die Transparenz steckt schon im Bild. Zeilen sind auf 4 Byte aufgefüllt.
        images.resize(images.len() + (size.div_ceil(32) * 4 * size) as usize, 0);
        // 256 steht im Verzeichnis als 0.
        directory.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
        let length = (start + images.len()) as u32 - offset;
        directory.extend(length.to_le_bytes());
        directory.extend(offset.to_le_bytes());
    }
    directory.extend(images);
    directory
}
