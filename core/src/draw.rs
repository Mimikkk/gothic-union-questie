//! What is drawn in one picture: a list of triangles that all use the atlas.
use crate::atlas::*;

/// The same as D3DTLVERTEX.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Vertex {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub rhw: f32,
    pub color: u32,
    pub specular: u32,
    pub u: f32,
    pub v: f32,
}

/// 0xAARRGGBB
pub type Color = u32;

/// The engine takes the fog from the alpha of the second color: 255 = none
const NO_FOG: u32 = 0xFF00_0000;

pub const fn rgb(c: u32) -> Color {
    0xFF00_0000 | c
}

/// The same color, but weaker.
pub fn faded(c: Color, k: f32) -> Color {
    let a = ((c >> 24) as f32 * k.clamp(0.0, 1.0)) as u32;
    c & 0x00FF_FFFF | a << 24
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }

    pub fn has(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }

    pub fn inset(&self, d: f32) -> Rect {
        Rect::new(self.x + d, self.y + d, self.w - 2.0 * d, self.h - 2.0 * d)
    }

    pub fn and(&self, o: Rect) -> Rect {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        Rect::new(x, y, ((self.x + self.w).min(o.x + o.w) - x).max(0.0), ((self.y + self.h).min(o.y + o.h) - y).max(0.0))
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
}

pub struct Draw<'a> {
    pub atlas: &'a Atlas,
    pub out: Vec<Vertex>,
    pub clip: Rect,
}

impl Draw<'_> {
    /// A picture in a rectangle, cut off at the edges of `clip`.
    pub fn picture(&mut self, r: Rect, s: Sprite, c: Color) {
        let k = r.and(self.clip);
        if k.w <= 0.0 || k.h <= 0.0 || c >> 24 == 0 {
            return;
        }
        let (du, dv) = ((s.u1 - s.u0) / r.w, (s.v1 - s.v0) / r.h);
        let (u0, v0) = (s.u0 + (k.x - r.x) * du, s.v0 + (k.y - r.y) * dv);
        let (u1, v1) = (u0 + k.w * du, v0 + k.h * dv);
        self.four([(k.x, k.y), (k.right(), k.y), (k.right(), k.bottom()), (k.x, k.bottom())], [(u0, v0), (u1, v0), (u1, v1), (u0, v1)], [c; 4]);
    }

    fn four(&mut self, p: [(f32, f32); 4], t: [(f32, f32); 4], c: [Color; 4]) {
        for i in [0, 1, 2, 0, 2, 3] {
            // Pixels of Direct3D 7 have their middle at whole numbers
            self.out.push(Vertex { x: p[i].0 - 0.5, y: p[i].1 - 0.5, z: 0.0, rhw: 1.0, color: c[i], specular: NO_FOG, u: t[i].0, v: t[i].1 });
        }
    }

    pub fn rect(&mut self, r: Rect, c: Color) {
        self.picture(r, self.atlas.white, c);
    }

    /// Four colors: upper left, upper right, lower right, lower left. Not cut off.
    pub fn shade(&mut self, r: Rect, c: [Color; 4]) {
        let w = self.atlas.white;
        self.four([(r.x, r.y), (r.right(), r.y), (r.right(), r.bottom()), (r.x, r.bottom())], [(w.u0, w.v0); 4], c);
    }

    pub fn frame(&mut self, r: Rect, width: f32, c: Color) {
        self.rect(Rect::new(r.x, r.y, r.w, width), c);
        self.rect(Rect::new(r.x, r.bottom() - width, r.w, width), c);
        self.rect(Rect::new(r.x, r.y + width, width, r.h - 2.0 * width), c);
        self.rect(Rect::new(r.right() - width, r.y + width, width, r.h - 2.0 * width), c);
    }

    pub fn centered(&mut self, x: f32, y: f32, s: Sprite, k: f32, c: Color) {
        let (w, h) = (s.w * k, s.h * k);
        self.picture(Rect::new(x - w / 2.0, y - h / 2.0, w, h), s, c);
    }

    /// Not cut off: whatever lies around the web is drawn afterwards.
    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), width: f32, c: Color) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = (dx * dx + dy * dy).sqrt();
        let k = self.clip;
        let outside = a.0.max(b.0) < k.x || a.1.max(b.1) < k.y || a.0.min(b.0) > k.right() || a.1.min(b.1) > k.bottom();
        if l < 0.01 || outside {
            return;
        }
        let half = width * 0.5 + 1.0;
        let (nx, ny) = (-dy / l * half, dx / l * half);
        let s = self.atlas.line;
        self.four([(a.0 + nx, a.1 + ny), (b.0 + nx, b.1 + ny), (b.0 - nx, b.1 - ny), (a.0 - nx, a.1 - ny)], [(s.u0, s.v0), (s.u1, s.v0), (s.u1, s.v1), (s.u0, s.v1)], [c; 4]);
    }

    /// Text from a point on its base line. Gives where it ends.
    pub fn text(&mut self, x: f32, y: f32, font: Font, c: Color, text: &str) -> f32 {
        self.scaled(x.round(), y.round(), font, 1.0, c, text)
    }

    pub fn scaled(&mut self, mut x: f32, y: f32, font: Font, k: f32, c: Color, text: &str) -> f32 {
        for ch in text.chars() {
            let g = *self.atlas.glyph(font, ch);
            if g.sprite.w > 0.0 {
                let left = if k == 1.0 { (x + g.x).round() } else { x + g.x * k };
                self.picture(Rect::new(left, y + g.y * k, g.sprite.w * k, g.sprite.h * k), g.sprite, c);
            }
            x += g.advance * k;
        }
        x
    }

    pub fn width(&self, font: Font, text: &str) -> f32 {
        text.chars().map(|c| self.atlas.glyph(font, c).advance).sum()
    }

    /// Breaks a text into lines of at most this width.
    pub fn wrap(&self, font: Font, width: f32, text: &str) -> Vec<String> {
        let space = self.width(font, " ");
        let mut out = vec![];
        for part in text.split('\n') {
            let (mut line, mut used) = (String::new(), 0.0);
            for word in part.split_whitespace() {
                let w = self.width(font, word);
                if !line.is_empty() && used + space + w > width {
                    out.push(std::mem::take(&mut line));
                    used = 0.0;
                }
                if !line.is_empty() {
                    line.push(' ');
                    used += space;
                }
                line.push_str(word);
                used += w;
            }
            out.push(line);
        }
        out
    }

    /// One line, with dots when it does not fit.
    pub fn cut(&self, font: Font, width: f32, text: &str) -> String {
        if self.width(font, text) <= width {
            return text.into();
        }
        let room = width - self.width(font, "…");
        let mut used = 0.0;
        let mut out: String = text
            .chars()
            .take_while(|c| {
                used += self.atlas.glyph(font, *c).advance;
                used <= room
            })
            .collect();
        out.truncate(out.trim_end_matches([' ', ',', '.']).len());
        out.push('…');
        out
    }
}
