//! Pictures of gothic-union-lockpick (.dxt: width, height, levels, DXT3) on one sheet: cargo run --example dxt -- <out.png> <file>...
use paper::tiny_skia::*;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut s = Pixmap::new(1800, 1400).unwrap();
    s.fill(Color::from_rgba8(70, 78, 96, 255));
    let (mut x, mut y, mut row) = (4.0f32, 4.0f32, 0.0f32);
    for f in &a[1..] {
        let d = std::fs::read(f).unwrap();
        let word = |i: usize| u32::from_le_bytes(d[i * 4..i * 4 + 4].try_into().unwrap()) as usize;
        let (w, h) = (word(0), word(1));
        let mut m = Pixmap::new(w as u32, h as u32).unwrap();
        for (n, b) in d[12..12 + w * h].chunks(16).enumerate() {
            let (bx, by) = (n % (w / 4) * 4, n / (w / 4) * 4);
            let c = |i: usize| {
                let c = u16::from_le_bytes([b[8 + 2 * i], b[9 + 2 * i]]) as u32;
                [(c >> 11) * 255 / 31, (c >> 5 & 63) * 255 / 63, (c & 31) * 255 / 31]
            };
            let (p, q) = (c(0), c(1));
            let bits = u32::from_le_bytes(b[12..16].try_into().unwrap());
            for i in 0..16 {
                let k = [(3, 0), (0, 3), (2, 1), (1, 2)][(bits >> (2 * i) & 3) as usize];
                let v = |j: usize| ((p[j] * k.0 + q[j] * k.1) / 3) as u8;
                let alpha = (b[i / 2] >> (4 * (i % 2)) & 15) * 17;
                m.pixels_mut()[(by + i / 4) * w + bx + i % 4] = ColorU8::from_rgba(v(0), v(1), v(2), alpha).premultiply();
            }
        }
        let k = 290.0 / w.max(h) as f32;
        if x + w as f32 * k > 1796.0 {
            (x, y, row) = (4.0, y + row + 4.0, 0.0);
        }
        s.draw_pixmap(
            0,
            0,
            m.as_ref(),
            &PixmapPaint { quality: FilterQuality::Bicubic, ..Default::default() },
            Transform::from_scale(k, k).post_translate(x, y),
            None,
        );
        (x, row) = (x + w as f32 * k + 4.0, row.max(h as f32 * k));
        println!("{f} {w}x{h}");
    }
    s.save_png(&a[0]).unwrap();
}
