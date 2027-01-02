//! Takes textures out of the volumes of a game and saves them as pictures: cargo run --release --example tex -- <out> <volume>... -- <NAME>...
//! With one name "sheet" all that are found also go on one sheet.
use paper::tiny_skia::*;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

fn word(b: &[u8], i: usize) -> usize {
    u32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().unwrap()) as usize
}

fn files(path: &str) -> Vec<(String, u64, usize)> {
    let mut f = File::open(path).unwrap();
    let mut head = [0u8; 24];
    f.seek(SeekFrom::Start(272)).unwrap();
    f.read_exact(&mut head).unwrap();
    let mut table = vec![0u8; word(&head, 0) * 80];
    f.seek(SeekFrom::Start(word(&head, 4) as u64)).unwrap();
    f.read_exact(&mut table).unwrap();
    table
        .chunks(80)
        .filter(|e| word(&e[64..], 2) & 0x8000_0000 == 0)
        .map(|e| (String::from_utf8_lossy(&e[..64]).trim().to_uppercase(), word(&e[64..], 0) as u64, word(&e[64..], 1)))
        .collect()
}

fn rgb565(c: u16) -> [u32; 3] {
    let (r, g, b) = ((c >> 11) as u32, (c >> 5 & 63) as u32, (c & 31) as u32);
    [r * 255 / 31, g * 255 / 63, b * 255 / 31]
}

fn decode(d: &[u8]) -> Option<(u32, u32, Vec<[u8; 4]>)> {
    if &d[..4] != b"ZTEX" {
        return None;
    }
    let (format, w, h) = (word(d, 2), word(d, 3), word(d, 4));
    let mut out = vec![[0u8; 4]; w * h];
    // The largest level is the last one
    if (10..=14).contains(&format) {
        let block = if format == 10 { 8 } else { 16 };
        let from = &d[d.len() - w * h * block / 16..];
        for (n, b) in from.chunks(block).enumerate() {
            let (bx, by) = (n % (w / 4) * 4, n / (w / 4) * 4);
            let c = &b[block - 8..];
            let (c0, c1) = (u16::from_le_bytes([c[0], c[1]]), u16::from_le_bytes([c[2], c[3]]));
            let (a, z) = (rgb565(c0), rgb565(c1));
            let bits = u32::from_le_bytes(c[4..8].try_into().unwrap());
            for p in 0..16 {
                let k = bits >> (2 * p) & 3;
                let mix = |i: usize| match k {
                    0 => a[i],
                    1 => z[i],
                    2 if format > 10 || c0 > c1 => (2 * a[i] + z[i]) / 3,
                    2 => (a[i] + z[i]) / 2,
                    _ if format > 10 || c0 > c1 => (a[i] + 2 * z[i]) / 3,
                    _ => 0,
                } as u8;
                let alpha = if format == 10 {
                    if c0 <= c1 && k == 3 {
                        0
                    } else {
                        255
                    }
                } else {
                    (b[p / 2] >> (4 * (p % 2)) & 15) * 17
                };
                out[(by + p / 4) * w + bx + p % 4] = [mix(0), mix(1), mix(2), alpha];
            }
        }
    } else {
        let size = match format {
            0..=3 => 4,
            4 | 5 => 3,
            6..=8 => 2,
            _ => return None,
        };
        let from = &d[d.len() - w * h * size..];
        for (p, b) in out.iter_mut().zip(from.chunks(size)) {
            *p = match format {
                0 => [b[2], b[1], b[0], b[3]],
                1 => [b[0], b[1], b[2], b[3]],
                2 => [b[3], b[2], b[1], b[0]],
                3 => [b[1], b[2], b[3], b[0]],
                4 => [b[2], b[1], b[0], 255],
                5 => [b[0], b[1], b[2], 255],
                _ => {
                    let c = u16::from_le_bytes([b[0], b[1]]);
                    match format {
                        6 => [((c >> 8 & 15) * 17) as u8, ((c >> 4 & 15) * 17) as u8, ((c & 15) * 17) as u8, ((c >> 12) * 17) as u8],
                        7 => [((c >> 10 & 31) * 8) as u8, ((c >> 5 & 31) * 8) as u8, ((c & 31) * 8) as u8, if c >> 15 != 0 { 255 } else { 0 }],
                        _ => {
                            let x = rgb565(c);
                            [x[0] as u8, x[1] as u8, x[2] as u8, 255]
                        }
                    }
                }
            };
        }
    }
    Some((w as u32, h as u32, out))
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let cut = a.iter().position(|x| x == "--").unwrap();
    let (out, volumes, names) = (&a[0], &a[1..cut], &a[cut + 1..]);
    let sheet = names.iter().any(|n| n == "sheet");
    let mut all: Vec<(String, Pixmap)> = vec![];
    for v in volumes {
        let mut f = File::open(v).unwrap();
        for (name, at, size) in files(v) {
            let base = name.trim_end_matches(".TEX").trim_end_matches("-C");
            let hit = names.iter().any(|n| base == n || n.strip_suffix('*').is_some_and(|p| base.starts_with(p)));
            if !hit || name.ends_with(".TGA") {
                continue;
            }
            let mut d = vec![0u8; size];
            f.seek(SeekFrom::Start(at)).unwrap();
            f.read_exact(&mut d).unwrap();
            if name.ends_with(".FNT") {
                std::fs::write(format!("{out}/{name}"), &d).unwrap();
                continue;
            }
            let Some((w, h, p)) = decode(&d) else { continue };
            let mut m = Pixmap::new(w, h).unwrap();
            for (o, p) in m.pixels_mut().iter_mut().zip(&p) {
                *o = ColorU8::from_rgba(p[0], p[1], p[2], p[3]).premultiply();
            }
            println!("{base} {w}x{h} format {}", word(&d, 2));
            m.save_png(format!("{out}/{base}.png")).unwrap();
            all.push((base.into(), m));
        }
    }
    if sheet {
        let mut s = Pixmap::new(1920, 1400).unwrap();
        s.fill(Color::from_rgba8(90, 100, 120, 255));
        let (mut x, mut y, mut row) = (4.0f32, 4.0f32, 0.0f32);
        for (_, m) in &all {
            let k = (380.0 / m.width().max(m.height()) as f32).min(1.0);
            let (w, h) = (m.width() as f32 * k, m.height() as f32 * k);
            if x + w > 1916.0 {
                (x, y, row) = (4.0, y + row + 4.0, 0.0);
            }
            let paint = PixmapPaint { quality: FilterQuality::Bilinear, ..Default::default() };
            s.draw_pixmap(0, 0, m.as_ref(), &paint, Transform::from_scale(k, k).post_translate(x, y), None);
            (x, row) = (x + w + 4.0, row.max(h));
        }
        s.save_png(format!("{out}/sheet.png")).unwrap();
    }
}
