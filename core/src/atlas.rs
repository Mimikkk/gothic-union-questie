//! One picture with everything that the window is drawn from: letters, circles, icons. Only its alpha is used, the color comes from the vertices.
use fontdue::{Font as Face, FontSettings};
use std::collections::HashMap;
use tiny_skia::*;

pub const SIZE: usize = 2048;

/// Part of the atlas, with its size in pixels.
#[derive(Clone, Copy, Default, Debug)]
pub struct Sprite {
    pub u0: f32,
    pub v0: f32,
    pub u1: f32,
    pub v1: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Copy, Default)]
pub struct Glyph {
    pub sprite: Sprite,
    /// From the pen on the base line to the upper left corner
    pub x: f32,
    pub y: f32,
    pub advance: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Font {
    Text,
    Small,
    Bold,
    Italic,
    Tab,
    Head,
    Title,
    Name,
    /// Titles in the web, in the sizes of `ZOOMS`
    Web(u8),
    /// The dark edge around them
    Halo(u8),
}

/// The web is drawn from pictures of the next larger size.
pub const ZOOMS: [f32; 4] = [0.35, 0.6, 1.0, 1.6];
/// Radius of a quest in the web
pub const RADIUS: f32 = 34.0;
const EDGE: f32 = 3.0;

const FONTS: usize = 8 + 2 * ZOOMS.len();

impl Font {
    fn index(self) -> usize {
        match self {
            Font::Text => 0,
            Font::Small => 1,
            Font::Bold => 2,
            Font::Italic => 3,
            Font::Tab => 4,
            Font::Head => 5,
            Font::Title => 6,
            Font::Name => 7,
            Font::Web(z) => 8 + z as usize,
            Font::Halo(z) => 8 + ZOOMS.len() + z as usize,
        }
    }

    pub fn size(self) -> f32 {
        match self {
            Font::Text | Font::Italic | Font::Bold => 18.0,
            Font::Small => 16.0,
            Font::Tab => 19.0,
            Font::Head => 25.0,
            Font::Title => 31.0,
            Font::Name => 40.0,
            Font::Web(z) | Font::Halo(z) => 21.0 * ZOOMS[z as usize],
        }
    }
}

/// Pictures for one zoom of the web.
#[derive(Clone, Default)]
pub struct Pictures {
    pub disc: Sprite,
    pub ring: Sprite,
    pub thick: Sprite,
    pub dashed: Sprite,
    pub diamond: Sprite,
    pub icons: Vec<Sprite>,
}

pub struct Atlas {
    pub alpha: Vec<u8>,
    pub scale: f32,
    glyphs: Vec<Vec<Glyph>>,
    letters: HashMap<char, usize>,
    pub zoom: Vec<Pictures>,
    pub white: Sprite,
    pub dot: Sprite,
    pub dot_open: Sprite,
    pub line: Sprite,
    /// Names of the icons, in the order of `Pictures::icons`
    pub icons: Vec<String>,
    /// Where the next picture goes
    x: usize,
    y: usize,
    row: usize,
    pub full: bool,
}

const LETTERS: &str = " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~\
ĄĆĘŁŃÓŚŹŻąćęłńóśźżÄÖÜäöüßÁÉÍÚÝáéíúýČĎĚŇŘŠŤŮŽčďěňřšťůžŐŰőűĽĺľŔŕÔôÇçŞşŢţĂăÂâÎîËë„”“‘’–—…•§«»°×";

impl Atlas {
    pub fn new(scale: f32) -> Atlas {
        let mut a = Atlas {
            alpha: vec![0; SIZE * SIZE],
            scale,
            glyphs: vec![],
            letters: LETTERS.chars().enumerate().map(|(i, c)| (c, i)).collect(),
            zoom: vec![],
            white: Sprite::default(),
            dot: Sprite::default(),
            dot_open: Sprite::default(),
            line: Sprite::default(),
            icons: vec![],
            x: 1,
            y: 1,
            row: 0,
            full: false,
        };
        let white = a.put(4, 4, &[255; 16]);
        // Only the middle, so that nothing else is mixed in
        let t = 1.5 / SIZE as f32;
        a.white = Sprite { u0: white.u0 + t, v0: white.v0 + t, u1: white.u1 - t, v1: white.v1 - t, w: 1.0, h: 1.0 };
        // Across a thread: soft on both sides
        let mut line = vec![0; 4 * 8];
        for (i, p) in line.iter_mut().enumerate() {
            *p = [0, 90, 255, 255, 255, 255, 90, 0][i / 4];
        }
        a.line = a.put(4, 8, &line);
        a.line.u0 += t;
        a.line.u1 -= t;
        let list: Vec<(String, Path)> = include_str!("../icons.txt")
            .lines()
            .filter_map(|l| l.split_once(" = "))
            .filter_map(|(n, p)| Some((n.to_string(), svg(p)?)))
            .collect();
        a.icons = list.iter().map(|l| l.0.clone()).collect();
        for z in ZOOMS {
            let k = z * scale;
            let r = RADIUS * k;
            let disc = a.shape(2.0 * r, |p, t| fill(p, &circle(r, r, r - 0.7), t));
            let mut ring = |width: f32, dash: Option<StrokeDash>| {
                let half = r + 3.0 * k;
                a.shape(2.0 * half, |p, t| stroke(p, &circle(half, half, r), width * k, dash.clone(), t))
            };
            let (normal, thick) = (ring(3.0, None), ring(5.0, None));
            let dashed = ring(3.0, StrokeDash::new(vec![6.1 * k, 6.1 * k], 0.0));
            let half = 38.0 * k;
            let diamond = a.shape(2.0 * half, |p, t| {
                let mut b = PathBuilder::new();
                let e = half - 2.0 * k;
                b.move_to(half, half - e);
                b.line_to(half + e, half);
                b.line_to(half, half + e);
                b.line_to(half - e, half);
                b.close();
                stroke(p, &b.finish().unwrap(), 2.6 * k, StrokeDash::new(vec![3.0 * k, 5.0 * k], 0.0), t);
            });
            let icon = |a: &mut Atlas, path: &Path| {
                let size = 40.0 * k;
                a.shape(size, |p, _| {
                    let t = Transform::from_scale(size / 25.0, size / 25.0).pre_translate(0.5, 0.5);
                    stroke(p, path, 1.6, None, t);
                })
            };
            let icons = list.iter().map(|l| icon(&mut a, &l.1)).collect();
            a.zoom.push(Pictures { disc, ring: normal, thick, dashed, diamond, icons });
        }
        let r = 6.0 * scale;
        a.dot = a.shape(2.0 * r, |p, t| fill(p, &circle(r, r, r - 0.5), t));
        a.dot_open = a.shape(2.0 * r, |p, t| stroke(p, &circle(r, r, r - 1.5 * scale), 2.0 * scale, StrokeDash::new(vec![3.4 * scale, 2.6 * scale], 0.0), t));

        let face = |bytes: &[u8]| Face::from_bytes(bytes, FontSettings { scale: 40.0, ..Default::default() }).expect("font");
        let text = face(include_bytes!("../fonts/Grenze-Regular.ttf"));
        let bold = face(include_bytes!("../fonts/Grenze-SemiBold.ttf"));
        let italic = face(include_bytes!("../fonts/Grenze-Italic.ttf"));
        let display = face(include_bytes!("../fonts/GrenzeGotisch-SemiBold.ttf"));
        a.glyphs = vec![vec![]; FONTS];
        let mut plain = vec![
            (Font::Text, &text),
            (Font::Small, &text),
            (Font::Bold, &bold),
            (Font::Italic, &italic),
            (Font::Tab, &text),
            (Font::Head, &display),
            (Font::Title, &display),
            (Font::Name, &display),
        ];
        plain.extend((0..ZOOMS.len() as u8).map(|z| (Font::Web(z), &text)));
        for (font, face) in plain {
            a.letters_of(font, face, 0.0);
        }
        for z in 0..ZOOMS.len() as u8 {
            a.letters_of(Font::Halo(z), &text, EDGE * ZOOMS[z as usize] * scale);
        }
        a
    }

    fn letters_of(&mut self, font: Font, face: &Face, edge: f32) {
        let size = font.size() * self.scale;
        let pad = edge.ceil() as usize;
        let list = LETTERS
            .chars()
            .map(|c| {
                let (m, bits) = face.rasterize(c, size);
                let glyph = Glyph { sprite: Sprite::default(), x: m.xmin as f32 - pad as f32, y: -(m.ymin as f32 + m.height as f32) - pad as f32, advance: m.advance_width };
                if m.width == 0 {
                    return glyph;
                }
                let sprite = if pad == 0 {
                    self.put(m.width, m.height, &bits)
                } else {
                    let (w, h) = (m.width + 2 * pad, m.height + 2 * pad);
                    self.put(w, h, &grown(&bits, m.width, m.height, pad, edge))
                };
                Glyph { sprite, ..glyph }
            })
            .collect();
        self.glyphs[font.index()] = list;
    }

    pub fn glyph(&self, font: Font, c: char) -> &Glyph {
        let i = self.letters.get(&c).or_else(|| self.letters.get(&'?')).copied().unwrap_or(0);
        &self.glyphs[font.index()][i]
    }

    fn shape(&mut self, size: f32, draw: impl Fn(&mut Pixmap, Transform)) -> Sprite {
        let n = size.ceil() as u32 + 2;
        let mut p = Pixmap::new(n, n).unwrap();
        draw(&mut p, Transform::from_translate(1.0, 1.0));
        let alpha: Vec<u8> = p.pixels().iter().map(|x| x.alpha()).collect();
        let s = self.put(n as usize, n as usize, &alpha);
        // Without the empty edge
        let t = 1.0 / SIZE as f32;
        Sprite { u0: s.u0 + t, v0: s.v0 + t, u1: s.u0 + t + size / SIZE as f32, v1: s.v0 + t + size / SIZE as f32, w: size, h: size }
    }

    fn put(&mut self, w: usize, h: usize, bits: &[u8]) -> Sprite {
        if self.x + w + 1 > SIZE {
            self.x = 1;
            self.y += self.row + 1;
            self.row = 0;
        }
        if self.y + h + 1 > SIZE {
            self.full = true;
            return Sprite::default();
        }
        for r in 0..h {
            let at = (self.y + r) * SIZE + self.x;
            self.alpha[at..at + w].copy_from_slice(&bits[r * w..(r + 1) * w]);
        }
        let t = 1.0 / SIZE as f32;
        let s = Sprite { u0: self.x as f32 * t, v0: self.y as f32 * t, u1: (self.x + w) as f32 * t, v1: (self.y + h) as f32 * t, w: w as f32, h: h as f32 };
        self.x += w + 1;
        self.row = self.row.max(h);
        s
    }

    /// The atlas as DXT5: white with alpha. Every renderer takes it, and it has a quarter of the size.
    pub fn dxt5(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(SIZE * SIZE);
        for by in 0..SIZE / 4 {
            for bx in 0..SIZE / 4 {
                let mut a = [0u8; 16];
                for y in 0..4 {
                    let at = (by * 4 + y) * SIZE + bx * 4;
                    a[y * 4..y * 4 + 4].copy_from_slice(&self.alpha[at..at + 4]);
                }
                out.extend(alpha_block(&a));
                out.extend([255, 255, 255, 255, 0, 0, 0, 0]);
            }
        }
        out
    }
}

/// Eight steps between the largest and the smallest alpha, three bits for each pixel.
fn alpha_block(a: &[u8; 16]) -> [u8; 8] {
    let (hi, lo) = (*a.iter().max().unwrap(), *a.iter().min().unwrap());
    let mut out = [hi, lo, 0, 0, 0, 0, 0, 0];
    if hi == lo {
        return out;
    }
    let range = (hi - lo) as u32;
    let mut bits = 0u64;
    for (i, &x) in a.iter().enumerate() {
        // 0 = hi, 1 = lo, 2 to 7 = in between, from hi to lo
        let step = ((hi - x) as u32 * 7 + range / 2) / range;
        let code = match step {
            0 => 0,
            7 => 1,
            s => s as u64 + 1,
        };
        bits |= code << (3 * i);
    }
    out[2..].copy_from_slice(&bits.to_le_bytes()[..6]);
    out
}

/// The letter with an edge around it.
fn grown(bits: &[u8], w: usize, h: usize, pad: usize, edge: f32) -> Vec<u8> {
    let (nw, nh) = (w + 2 * pad, h + 2 * pad);
    let mut out = vec![0u8; nw * nh];
    let reach = pad as i32;
    for y in 0..h {
        for x in 0..w {
            let v = bits[y * w + x] as f32;
            if v < 8.0 {
                continue;
            }
            for dy in -reach..=reach {
                for dx in -reach..=reach {
                    let far = ((dx * dx + dy * dy) as f32).sqrt();
                    let k = (edge + 0.5 - far).clamp(0.0, 1.0);
                    let p = &mut out[(y as i32 + reach + dy) as usize * nw + (x as i32 + reach + dx) as usize];
                    *p = (*p).max((v * k) as u8);
                }
            }
        }
    }
    out
}

fn circle(x: f32, y: f32, r: f32) -> Path {
    PathBuilder::from_circle(x, y, r).unwrap()
}

fn white() -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(255, 255, 255, 255);
    p.anti_alias = true;
    p
}

fn fill(p: &mut Pixmap, path: &Path, t: Transform) {
    p.fill_path(path, &white(), FillRule::Winding, t, None);
}

fn stroke(p: &mut Pixmap, path: &Path, width: f32, dash: Option<StrokeDash>, t: Transform) {
    let s = Stroke { width, dash, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
    p.stroke_path(path, &white(), &s, t, None);
}

/// Paths of the icons: the part of SVG that they use.
fn svg(d: &str) -> Option<Path> {
    let mut b = PathBuilder::new();
    let (mut x, mut y, mut sx, mut sy) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    // A letter and its numbers
    let mut parts: Vec<(u8, String)> = vec![];
    for c in d.chars() {
        if c.is_ascii_alphabetic() {
            parts.push((c as u8, String::new()));
        } else {
            parts.last_mut()?.1.push(c);
        }
    }
    for (c, args) in parts {
        let rel = c.is_ascii_lowercase();
        let v = numbers(&args, c.eq_ignore_ascii_case(&b'a'));
        match c.to_ascii_uppercase() {
            b'M' | b'L' | b'T' => {
                for (n, p) in v.chunks_exact(2).enumerate() {
                    let (bx, by) = if rel { (x, y) } else { (0.0, 0.0) };
                    (x, y) = (bx + p[0], by + p[1]);
                    if n == 0 && c.eq_ignore_ascii_case(&b'M') {
                        b.move_to(x, y);
                        (sx, sy) = (x, y);
                    } else {
                        b.line_to(x, y);
                    }
                }
            }
            b'H' => {
                for p in &v {
                    x = if rel { x + p } else { *p };
                    b.line_to(x, y);
                }
            }
            b'V' => {
                for p in &v {
                    y = if rel { y + p } else { *p };
                    b.line_to(x, y);
                }
            }
            b'C' => {
                for p in v.chunks_exact(6) {
                    let (bx, by) = if rel { (x, y) } else { (0.0, 0.0) };
                    b.cubic_to(bx + p[0], by + p[1], bx + p[2], by + p[3], bx + p[4], by + p[5]);
                    (x, y) = (bx + p[4], by + p[5]);
                }
            }
            b'A' => {
                for p in v.chunks_exact(7) {
                    let (bx, by) = if rel { (x, y) } else { (0.0, 0.0) };
                    let to = (bx + p[5], by + p[6]);
                    arc(&mut b, (x, y), p[0], p[3] != 0.0, p[4] != 0.0, to);
                    (x, y) = to;
                }
            }
            b'Z' => {
                b.close();
                (x, y) = (sx, sy);
            }
            _ => return None,
        }
    }
    b.finish()
}

fn numbers(s: &str, arc: bool) -> Vec<f32> {
    let b = s.as_bytes();
    let (mut out, mut i) = (vec![], 0);
    while i < b.len() {
        if b[i] == b' ' || b[i] == b',' {
            i += 1;
            continue;
        }
        // The two flags of an arc are written without a space
        if arc && matches!(out.len() % 7, 3 | 4) {
            out.push((b[i] == b'1') as u8 as f32);
            i += 1;
            continue;
        }
        let from = i;
        let mut dot = false;
        i += (b[i] == b'-') as usize;
        while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.' && !dot) {
            dot |= b[i] == b'.';
            i += 1;
        }
        if i == from {
            break;
        }
        out.push(s[from..i].parse().unwrap_or(0.0));
    }
    out
}

/// An arc of a circle, in small straight pieces.
fn arc(b: &mut PathBuilder, from: (f32, f32), r: f32, large: bool, sweep: bool, to: (f32, f32)) {
    let (dx, dy) = ((to.0 - from.0) / 2.0, (to.1 - from.1) / 2.0);
    let half = (dx * dx + dy * dy).sqrt();
    let r = r.max(half);
    let h = (r * r - half * half).max(0.0).sqrt();
    let side = if large == sweep { -1.0 } else { 1.0 };
    let (mx, my) = (from.0 + dx, from.1 + dy);
    let (cx, cy) = if half > 0.0 { (mx - side * -dy / half * h, my - side * dx / half * h) } else { (mx, my) };
    let a = (from.1 - cy).atan2(from.0 - cx);
    let mut turn = (to.1 - cy).atan2(to.0 - cx) - a;
    let full = std::f32::consts::TAU;
    if sweep && turn < 0.0 {
        turn += full;
    }
    if !sweep && turn > 0.0 {
        turn -= full;
    }
    for i in 1..=16 {
        let t = a + turn * i as f32 / 16.0;
        b.line_to(cx + r * t.cos(), cy + r * t.sin());
    }
}
