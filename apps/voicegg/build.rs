//! Gives VoiceGG.exe its icon and version, drawn by the same code as the tray icon.
use voicegg_core::icon::{Glyph, rgba};

/// An .ico holding uncompressed images, which every Windows version reads.
fn ico(sizes: &[u32]) -> Vec<u8> {
    let images: Vec<Vec<u8>> = sizes
        .iter()
        .map(|&s| {
            let mut b = Vec::new();
            for v in [40, s, s * 2, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
                b.extend(v.to_le_bytes());
            }
            let pixels = rgba(s, [0x7f, 0xd6, 0xc2], [0x0a, 0x1f, 0x1b], Glyph::Clean);
            for row in pixels.chunks_exact(s as usize * 4).rev() {
                b.extend(
                    row.as_chunks::<4>()
                        .0
                        .iter()
                        .flat_map(|p| [p[2], p[1], p[0], p[3]]),
                );
            }
            b.resize(b.len() + (s.div_ceil(32) * 4 * s) as usize, 0); // mask: alpha decides
            b
        })
        .collect();
    let mut out = Vec::new();
    for v in [0u16, 1, sizes.len() as u16] {
        out.extend(v.to_le_bytes());
    }
    let mut at = 6 + 16 * sizes.len() as u32;
    for (&s, image) in sizes.iter().zip(&images) {
        let side = if s == 256 { 0 } else { s as u8 };
        out.extend([side, side, 0, 0, 1, 0, 32, 0]);
        out.extend((image.len() as u32).to_le_bytes());
        out.extend(at.to_le_bytes());
        at += image.len() as u32;
    }
    out.extend(images.concat());
    out
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let path = std::path::Path::new(&std::env::var_os("OUT_DIR").unwrap()).join("voicegg.ico");
    std::fs::write(&path, ico(&[16, 20, 24, 32, 48, 64, 256])).unwrap();
    let mut r = winresource::WindowsResource::new();
    r.set_icon(path.to_str().unwrap())
        .set("ProductName", "VoiceGG")
        .set("FileDescription", "VoiceGG");
    r.compile().unwrap();
}
