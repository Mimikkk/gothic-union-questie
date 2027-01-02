//! Cuts the rings out of the locks of gothic-union-lockpick: cargo run --example rings -- <in.dxt> <out.png> <outer radius> <inner radius>
use paper::tiny_skia::*;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let d = std::fs::read(&a[0]).unwrap();
    let (outer, inner): (f32, f32) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    let word = |i: usize| u32::from_le_bytes(d[i * 4..i * 4 + 4].try_into().unwrap()) as usize;
    let (w, h) = (word(0), word(1));
    let n = (outer.ceil() * 2.0) as usize + 4;
    let mut m = Pixmap::new(n as u32, n as u32).unwrap();
    for y in 0..n {
        for x in 0..n {
            let (sx, sy) = (x + w / 2 - n / 2, y + h / 2 - n / 2);
            let b = &d[12 + (sy / 4 * (w / 4) + sx / 4) * 16..][..16];
            let i = sy % 4 * 4 + sx % 4;
            let c = |i: usize| {
                let c = u16::from_le_bytes([b[8 + 2 * i], b[9 + 2 * i]]) as u32;
                [(c >> 11) * 255 / 31, (c >> 5 & 63) * 255 / 63, (c & 31) * 255 / 31]
            };
            let k = [(3, 0), (0, 3), (2, 1), (1, 2)][(u32::from_le_bytes(b[12..16].try_into().unwrap()) >> (2 * i) & 3) as usize];
            let v = |j: usize| ((c(0)[j] * k.0 + c(1)[j] * k.1) / 3) as f32;
            let r = ((sx as f32 + 0.5 - w as f32 / 2.0).powi(2) + (sy as f32 + 0.5 - h as f32 / 2.0).powi(2)).sqrt();
            let alpha = (outer + 0.5 - r).clamp(0.0, 1.0) * (r - inner + 0.5).clamp(0.0, 1.0);
            // The locks are dark on purpose, a small ring has to shine a bit more
            let bright = |c: f32| (c * 1.35).min(255.0) as u8;
            m.pixels_mut()[y * n + x] = ColorU8::from_rgba(bright(v(0)), bright(v(1)), bright(v(2)), (alpha * 255.0) as u8).premultiply();
        }
    }
    m.save_png(&a[1]).unwrap();
}
