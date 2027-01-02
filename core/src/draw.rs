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
    /// Everything that was written, for tests
    pub written: Option<&'a std::cell::RefCell<Vec<String>>>,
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

    pub(crate) fn four(&mut self, p: [(f32, f32); 4], t: [(f32, f32); 4], c: [Color; 4]) {
        // This direction is the front for GD3D11. The others are told to draw both sides
        for i in [0, 2, 1, 0, 3, 2] {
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

    /// A straight line, cut off at the edges of `clip`.
    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), width: f32, c: Color) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = (dx * dx + dy * dy).sqrt();
        if l < 0.01 || c >> 24 == 0 {
            return;
        }
        // The part of it that lies inside
        let k = self.clip.inset(width * 0.5);
        let (mut from, mut to) = (0.0f32, 1.0f32);
        for (d, low, high) in [(dx, k.x - a.0, k.right() - a.0), (dy, k.y - a.1, k.bottom() - a.1)] {
            if d.abs() < 1e-4 {
                if low > 0.0 || high < 0.0 {
                    return;
                }
                continue;
            }
            let (p, q) = (low / d, high / d);
            from = from.max(p.min(q));
            to = to.min(p.max(q));
        }
        if from >= to {
            return;
        }
        let (a, b) = ((a.0 + dx * from, a.1 + dy * from), (a.0 + dx * to, a.1 + dy * to));
        let half = width * 0.5 + 1.0;
        let (nx, ny) = (-dy / l * half, dx / l * half);
        let s = self.atlas.line;
        self.four(
            [(a.0 + nx, a.1 + ny), (b.0 + nx, b.1 + ny), (b.0 - nx, b.1 - ny), (a.0 - nx, a.1 - ny)],
            [(s.u0, s.v0), (s.u1, s.v0), (s.u1, s.v1), (s.u0, s.v1)],
            [c; 4],
        );
    }

    /// A picture whose corners keep their size: corner in its pixels, and size of one of them on the screen.
    pub fn slices(&mut self, r: Rect, s: Sprite, corner: f32, scale: f32, tiled: bool, c: Color) {
        if s.w < 1.0 {
            return;
        }
        let e = (corner * scale).min(r.w / 2.0).min(r.h / 2.0).round();
        let (mw, mh) = (s.w - 2.0 * corner, s.h - 2.0 * corner);
        let rows = [(r.y, e, 0.0, corner), (r.y + e, r.h - 2.0 * e, corner, mh), (r.bottom() - e, e, s.h - corner, corner)];
        let columns = [(r.x, e, 0.0, corner), (r.x + e, r.w - 2.0 * e, corner, mw), (r.right() - e, e, s.w - corner, corner)];
        for (j, &(y, h, sy, sh)) in rows.iter().enumerate() {
            for (i, &(x, w, sx, sw)) in columns.iter().enumerate() {
                if !tiled || (i == 1) == (j == 1) {
                    self.picture(Rect::new(x, y, w, h), s.part(sx, sy, sw, sh), c);
                    continue;
                }
                // An ornament: again and again, every second time turned, so that no seam is seen
                let (long, one) = if i == 1 { (w, sw * scale) } else { (h, sh * scale) };
                let n = (long / one).round().max(1.0);
                let step = long / n;
                for k in 0..n as usize {
                    let mut p = s.part(sx, sy, sw, sh);
                    let at = k as f32 * step;
                    if i == 1 {
                        if k % 2 == 1 {
                            (p.u0, p.u1) = (p.u1, p.u0);
                        }
                        self.picture(Rect::new(x + at, y, step, h), p, c);
                    } else {
                        if k % 2 == 1 {
                            (p.v0, p.v1) = (p.v1, p.v0);
                        }
                        self.picture(Rect::new(x, y + at, w, step), p, c);
                    }
                }
            }
        }
    }

    /// A small part with the frame of the game around it, dark inside. Without the picture of the frame a plain line.
    pub fn panel(&mut self, r: Rect, a: f32) {
        let (corner, scale, tiled) = self.atlas.framing();
        let band = self.atlas.small_band();
        self.rect(r.inset((band * 0.6).round()), faded(rgb(0x12110f), a * 0.94));
        if self.atlas.frame.w < 1.0 {
            return self.frame(r, 1.0, faded(self.atlas.look.colors.metal, a));
        }
        self.slices(r, self.atlas.frame, corner, scale * self.atlas.small(), tiled, faded(rgb(0xffffff), a));
    }

    /// Only the frame of such a part.
    pub fn border(&mut self, r: Rect) {
        let (corner, scale, tiled) = self.atlas.framing();
        if self.atlas.frame.w < 1.0 {
            return self.frame(r, 1.0, self.atlas.look.colors.metal);
        }
        // The picture has a broad dark edge inside its metal: only the metal
        let (s, scale, c) = (self.atlas.frame, scale * self.atlas.small(), rgb(0xffffff));
        let band = self.atlas.look.band * s.w / 512.0;
        let (e, b) = ((corner * scale).round(), (band * scale).round());
        let (mw, mh) = (s.w - 2.0 * corner, s.h - 2.0 * corner);
        for end in [false, true] {
            let (y, sy) = if end { (r.bottom() - b, s.h - band) } else { (r.y, 0.0) };
            self.picture(Rect::new(r.x, y, e, b), s.part(0.0, sy, corner, band), c);
            self.picture(Rect::new(r.right() - e, y, e, b), s.part(s.w - corner, sy, corner, band), c);
            let (x, sx) = if end { (r.right() - b, s.w - band) } else { (r.x, 0.0) };
            self.picture(Rect::new(x, r.y + b, b, e - b), s.part(sx, band, band, corner - band), c);
            self.picture(Rect::new(x, r.bottom() - e, b, e - b), s.part(sx, s.h - corner, band, corner - band), c);
            let n = |long: f32, one: f32| if tiled { (long / (one * scale)).round().max(1.0) } else { 1.0 };
            let (across, down) = (n(r.w - 2.0 * e, mw), n(r.h - 2.0 * e, mh));
            for k in 0..across as usize {
                let mut p = s.part(corner, sy, mw, band);
                if k % 2 == 1 {
                    (p.u0, p.u1) = (p.u1, p.u0);
                }
                let step = (r.w - 2.0 * e) / across;
                self.picture(Rect::new(r.x + e + k as f32 * step, y, step, b), p, c);
            }
            for k in 0..down as usize {
                let mut p = s.part(sx, corner, band, mh);
                if k % 2 == 1 {
                    (p.v0, p.v1) = (p.v1, p.v0);
                }
                let step = (r.h - 2.0 * e) / down;
                self.picture(Rect::new(x, r.y + e + k as f32 * step, b, step), p, c);
            }
        }
    }

    /// The bar of the game that lies under buttons. `c` makes it darker, or lets it fade.
    pub fn bar(&mut self, r: Rect, c: Color) {
        let b = self.atlas.button;
        let s = self.atlas.scale;
        self.rect(r.inset(2.0 * s), faded(rgb(0x0e0d0c), (c >> 24) as f32 / 255.0));
        if b.w < 1.0 {
            return self.frame(r, 1.0, self.atlas.look.colors.metal);
        }
        // Only the ends keep their form
        let end = self.atlas.ends().0 * b.w / 128.0;
        // A bar for two lines gets no wider ends
        let e = (end * r.h.min(36.0 * s) / b.h).min(r.w / 2.0).round();
        self.picture(Rect::new(r.x, r.y, e, r.h), b.part(0.0, 0.0, end, b.h), c);
        self.picture(Rect::new(r.x + e, r.y, r.w - 2.0 * e, r.h), b.part(end, 0.0, b.w - 2.0 * end, b.h), c);
        self.picture(Rect::new(r.right() - e, r.y, e, r.h), b.part(b.w - end, 0.0, end, b.h), c);
    }

    /// A dark groove, and in it a piece of the line of the game that says where one is.
    pub fn scrollbar(&mut self, r: Rect, y: f32, h: f32) {
        self.rect(r, 0x70_000000);
        let old = self.clip;
        self.clip = Rect::new(old.x, y, old.w, h).and(old);
        if self.atlas.down.w < 1.0 {
            self.rect(Rect::new(r.x, y, r.w, h), self.atlas.look.colors.metal);
        } else {
            let s = self.atlas.down;
            self.rect(Rect::new(r.x, y, r.w, h), self.atlas.look.colors.metal);
            self.picture(Rect::new(r.x, y, r.w, h), s, rgb(0xffffff));
        }
        self.clip = old;
    }

    /// A line of the game between two parts, from left to right.
    pub fn across(&mut self, x: f32, y: f32, w: f32, ornament: bool) {
        let c = rgb(0xffffff);
        let s = self.atlas.across;
        if s.w < 1.0 {
            return self.rect(Rect::new(x, y.round(), w, 1.0), c);
        }
        let k = self.atlas.look_scale(s);
        let (o, h) = (self.atlas.ornament(), s.h * k);
        if ornament && o > 0.0 {
            self.picture(Rect::new(x, y - h / 2.0, o * k, h), s.part(0.0, 0.0, o, s.h), c);
            self.picture(Rect::new(x + o * k, y - h / 2.0, w - o * k, h), s.part(o, 0.0, s.w - o, s.h), c);
        } else {
            self.picture(Rect::new(x, y - h / 2.0, w, h), s.part(o, 0.0, s.w - o, s.h), c);
        }
    }

    /// The same from top to bottom.
    pub fn down(&mut self, x: f32, y: f32, h: f32) {
        let c = rgb(0xffffff);
        let s = self.atlas.down;
        if s.w < 1.0 {
            return self.rect(Rect::new(x.round(), y, 1.0, h), c);
        }
        let k = self.atlas.look_scale(s);
        let w = s.w * k;
        let n = (h / (s.h * k)).round().max(1.0);
        for i in 0..n as usize {
            let mut p = s;
            if i % 2 == 1 {
                (p.v0, p.v1) = (p.v1, p.v0);
            }
            self.picture(Rect::new(x - w / 2.0, y + i as f32 * h / n, w, h / n), p, c);
        }
    }

    /// Light behind something chosen, strongest in the middle.
    pub fn light(&mut self, r: Rect, c: Color) {
        let r = r.and(self.clip);
        if r.h <= 0.0 || r.w <= 0.0 {
            return;
        }
        let (a, m) = (faded(c, 0.0), r.w * 0.4);
        self.shade(Rect::new(r.x, r.y, m, r.h), [a, c, c, a]);
        self.shade(Rect::new(r.x + m, r.y, r.w - m, r.h), [c, a, a, c]);
    }

    /// Text from a point on its base line. Gives where it ends.
    pub fn text(&mut self, x: f32, y: f32, font: Font, c: Color, text: &str) -> f32 {
        self.scaled(x.round(), y.round(), font, 1.0, c, text)
    }

    pub fn scaled(&mut self, mut x: f32, y: f32, font: Font, k: f32, c: Color, text: &str) -> f32 {
        if let Some(w) = self.written {
            w.borrow_mut().push(text.into());
        }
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
