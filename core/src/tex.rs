//! Pictures and letters of the games: .TEX and .FNT files.

/// A picture with straight alpha.
#[derive(Clone, Default)]
pub struct Image {
    pub w: usize,
    pub h: usize,
    pub p: Vec<[u8; 4]>,
}

fn word(b: &[u8], i: usize) -> usize {
    b.get(i * 4..i * 4 + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()) as usize)
}

fn rgb565(c: u16) -> [u32; 3] {
    let (r, g, b) = ((c >> 11) as u32, (c >> 5 & 63) as u32, (c & 31) as u32);
    [r * 255 / 31, g * 255 / 63, b * 255 / 31]
}

impl Image {
    pub fn new(w: usize, h: usize) -> Image {
        Image { w, h, p: vec![[0; 4]; w * h] }
    }

    pub fn png(bytes: &[u8]) -> Image {
        let m = tiny_skia::Pixmap::decode_png(bytes).expect("png");
        let p = m.pixels().iter().map(|p| p.demultiply()).map(|p| [p.red(), p.green(), p.blue(), p.alpha()]).collect();
        Image { w: m.width() as usize, h: m.height() as usize, p }
    }

    /// The largest level of a texture of the engine.
    pub fn tex(d: &[u8]) -> Option<Image> {
        if d.get(..4)? != b"ZTEX" {
            return None;
        }
        let (format, w, h) = (word(d, 2), word(d, 3), word(d, 4));
        let size = match format {
            0..=3 => 32,
            4 | 5 => 24,
            6..=8 => 16,
            10 => 4,
            11..=14 => 8,
            _ => return None,
        };
        if w == 0 || h == 0 || w > 4096 || h > 4096 {
            return None;
        }
        // The levels go from the smallest to the largest
        let from = d.get(d.len().checked_sub(w * h * size / 8)?..)?;
        let mut out = Image::new(w, h);
        if size <= 8 {
            for (n, b) in from.chunks_exact(size * 2).enumerate() {
                let (bx, by) = (n % (w / 4) * 4, n / (w / 4) * 4);
                let c = &b[size * 2 - 8..];
                let (c0, c1) = (u16::from_le_bytes([c[0], c[1]]), u16::from_le_bytes([c[2], c[3]]));
                let (a, z) = (rgb565(c0), rgb565(c1));
                let four = format > 10 || c0 > c1;
                let bits = u32::from_le_bytes(c[4..8].try_into().unwrap());
                for p in 0..16 {
                    let k = bits >> (2 * p) & 3;
                    let mix = |i: usize| match k {
                        0 => a[i],
                        1 => z[i],
                        2 if four => (2 * a[i] + z[i]) / 3,
                        2 => (a[i] + z[i]) / 2,
                        _ if four => (a[i] + 2 * z[i]) / 3,
                        _ => 0,
                    } as u8;
                    let alpha = match format {
                        10 => {
                            if four || k != 3 {
                                255
                            } else {
                                0
                            }
                        }
                        11 | 12 => (b[p / 2] >> (4 * (p % 2)) & 15) * 17,
                        _ => 255,
                    };
                    out.p[(by + p / 4) * w + bx + p % 4] = [mix(0), mix(1), mix(2), alpha];
                }
            }
            return Some(out);
        }
        for (p, b) in out.p.iter_mut().zip(from.chunks_exact(size / 8)) {
            let c = u16::from_le_bytes([b[0], b[1]]);
            *p = match format {
                0 => [b[2], b[1], b[0], b[3]],
                1 => [b[0], b[1], b[2], b[3]],
                2 => [b[3], b[2], b[1], b[0]],
                3 => [b[1], b[2], b[3], b[0]],
                4 => [b[2], b[1], b[0], 255],
                5 => [b[0], b[1], b[2], 255],
                6 => [(c >> 8 & 15) as u8 * 17, (c >> 4 & 15) as u8 * 17, (c & 15) as u8 * 17, (c >> 12) as u8 * 17],
                7 => [(c >> 10 & 31) as u8 * 8, (c >> 5 & 31) as u8 * 8, (c & 31) as u8 * 8, if c >> 15 != 0 { 255 } else { 0 }],
                _ => {
                    let x = rgb565(c);
                    [x[0] as u8, x[1] as u8, x[2] as u8, 255]
                }
            };
        }
        Some(out)
    }

    pub fn cut(&self, x: usize, y: usize, w: usize, h: usize) -> Image {
        let mut out = Image::new(w, h);
        for r in 0..h {
            for c in 0..w {
                if x + c < self.w && y + r < self.h {
                    out.p[r * w + c] = self.p[(y + r) * self.w + x + c];
                }
            }
        }
        out
    }

    /// Another size. Every new pixel is the average of what it covers, so small pictures stay clean.
    pub fn sized(&self, w: usize, h: usize) -> Image {
        let (w, h) = (w.max(1), h.max(1));
        let mut out = Image::new(w, h);
        let (kx, ky) = (self.w as f32 / w as f32, self.h as f32 / h as f32);
        // How much of each old pixel belongs to a new one
        let parts = |i: usize, k: f32, n: usize| -> Vec<(usize, f32)> {
            if k >= 1.0 {
                let (a, b) = (i as f32 * k, (i + 1) as f32 * k);
                return (a as usize..(b.ceil() as usize).min(n)).map(|p| (p, (b.min(p as f32 + 1.0) - a.max(p as f32)).max(0.0) / k)).collect();
            }
            let m = ((i as f32 + 0.5) * k - 0.5).clamp(0.0, n as f32 - 1.0);
            let (p, t) = (m as usize, m.fract());
            vec![(p, 1.0 - t), ((p + 1).min(n - 1), t)]
        };
        let columns: Vec<_> = (0..w).map(|x| parts(x, kx, self.w)).collect();
        for y in 0..h {
            let rows = parts(y, ky, self.h);
            for (x, column) in columns.iter().enumerate() {
                let mut s = [0.0f32; 4];
                for &(r, a) in &rows {
                    for &(c, b) in column {
                        let p = self.p[r * self.w + c];
                        let k = a * b * p[3] as f32;
                        for i in 0..3 {
                            s[i] += p[i] as f32 * k;
                        }
                        s[3] += k;
                    }
                }
                if s[3] > 0.0 {
                    out.p[y * w + x] = [(s[0] / s[3]) as u8, (s[1] / s[3]) as u8, (s[2] / s[3]) as u8, (s[3] + 0.5) as u8];
                }
            }
        }
        out
    }

    /// Only what shines: the dark ground becomes clear.
    pub fn without_ground(&self, ground: f32) -> Image {
        let mut out = self.clone();
        for p in &mut out.p {
            let m = p[0].max(p[1]).max(p[2]) as f32;
            let a = ((m - ground) / (150.0 - ground)).clamp(0.0, 1.0);
            let k = if m > 0.0 { (m.max(150.0) / m).min(3.0) } else { 0.0 };
            *p = [(p[0] as f32 * k).min(255.0) as u8, (p[1] as f32 * k).min(255.0) as u8, (p[2] as f32 * k).min(255.0) as u8, (a * p[3] as f32) as u8];
        }
        out
    }
}

/// The letters of a font: where they are in its picture.
pub struct Letters {
    pub image: Image,
    /// Left, top, width, height in pixels, by the code of the letter
    pub at: Vec<(f32, f32, f32, f32)>,
    /// The way to the next letter, in the same pixels
    pub wide: Vec<f32>,
    /// Height of a capital letter and the place of the base line in a cell
    pub cap: f32,
    pub base: f32,
}

impl Letters {
    pub fn new(fnt: &[u8], image: Image) -> Option<Letters> {
        // Version and name, one line each, then height and number
        let mut p = 0;
        for _ in 0..2 {
            p += fnt[p..].iter().position(|b| *b == b'\n')? + 1;
        }
        let high = u32::from_le_bytes(fnt.get(p..p + 4)?.try_into().ok()?) as f32;
        let widths = fnt.get(p + 8..p + 8 + 256)?;
        let uv = fnt.get(p + 8 + 256..p + 8 + 256 + 4096)?;
        let f = |i: usize| f32::from_le_bytes(uv[i * 4..i * 4 + 4].try_into().unwrap());
        let (w, h) = (image.w as f32, image.h as f32);
        let at: Vec<_> = (0..256)
            .map(|c| {
                let (x0, y0, x1, y1) = (f(c * 2) * w, f(c * 2 + 1) * h, f(512 + c * 2) * w, f(512 + c * 2 + 1) * h);
                (x0.max(0.0), y0, x1 - x0.max(0.0), y1 - y0)
            })
            .collect();
        // The H stands on the line and has the height of the capitals
        let (x, y, gw, gh) = at[b'H' as usize];
        let solid = |r: usize| {
            (0..gw as usize).any(|c| {
                let q = image.p.get((y as usize + r) * image.w + x as usize + c).copied().unwrap_or_default();
                q[3] > 140 && q[0].max(q[1]) > 110 || q[3] > 200
            })
        };
        let rows: Vec<usize> = (0..gh as usize).filter(|&r| solid(r)).collect();
        let (top, bottom) = (*rows.first()? as f32, *rows.last()? as f32 + 1.0);
        // The engine leaves one pixel between two letters. Its pixels are those of the height that the file names
        let k = gh / high.max(1.0);
        let wide = widths.iter().map(|&w| (w as f32 + 1.0) * k).collect();
        Some(Letters { cap: bottom - top, base: bottom, image, at, wide })
    }
}

impl Image {
    /// Without the clear edge around it.
    pub fn trimmed(&self) -> Image {
        let seen = |x: usize, y: usize| self.p[y * self.w + x][3] > 40;
        let rows: Vec<usize> = (0..self.h).filter(|&y| (0..self.w).any(|x| seen(x, y))).collect();
        let columns: Vec<usize> = (0..self.w).filter(|&x| (0..self.h).any(|y| seen(x, y))).collect();
        match (rows.first(), rows.last(), columns.first(), columns.last()) {
            (Some(&t), Some(&b), Some(&l), Some(&r)) => self.cut(l, t, r - l + 1, b - t + 1),
            _ => self.clone(),
        }
    }

    /// Covers a part with another one of the same size.
    pub fn cover(&mut self, from: (usize, usize), to: (usize, usize), size: (usize, usize)) {
        let part = self.cut(from.0, from.1, size.0, size.1);
        for y in 0..size.1 {
            for x in 0..size.0 {
                // Soft at the sides
                let edge = x.min(size.0 - 1 - x).min(y).min(size.1 - 1 - y);
                let k = (edge as f32 / 10.0).min(1.0);
                let p = &mut self.p[(to.1 + y) * self.w + to.0 + x];
                let q = part.p[y * size.0 + x];
                for i in 0..3 {
                    p[i] = (p[i] as f32 * (1.0 - k) + q[i] as f32 * k) as u8;
                }
            }
        }
    }
}

impl Letters {
    /// Height of the capitals for a size of one. Narrow letters may be a bit larger.
    pub fn size(&self) -> f32 {
        let (_, _, w, _) = self.at[b'n' as usize];
        if w / self.cap < 0.95 {
            0.72
        } else {
            0.66
        }
    }
}
