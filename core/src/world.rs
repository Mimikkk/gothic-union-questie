//! While playing: a strip with the directions at the top of the screen, and marks above the people who have a quest or wait for its end.
//! All of it is made of the letters, the lines and the bar of the game.
use crate::atlas::*;
use crate::draw::*;
use crate::game::*;
use crate::ui::*;
use std::f32::consts::PI;

/// How far the strip reaches to each side
const REACH: f32 = 80.0 * PI / 180.0;
/// Meters: a mark further away is not on the strip, and it gets weaker before
const FAR: f32 = 60.0;

/// An angle between half a turn to the left and half a turn to the right.
fn turn(a: f32) -> f32 {
    (a + PI).rem_euclid(2.0 * PI) - PI
}

/// Silver for what only goes on.
fn tone(kind: i32) -> Color {
    rgb(if kind & 3 == 0 { 0xc4ccd6 } else { 0xffcf3a })
}

/// Gold "!" = a new quest, gold "?" = one can be finished, "!?" = both, silver "?" = one goes on. With a dark edge and its foot on
/// the point. `high` is in pixels.
fn sign(d: &mut Draw, x: f32, y: f32, high: f32, kind: i32, a: f32) {
    let (text, parts): (&str, &[usize]) = match kind & 3 {
        1 => ("!", &[0]),
        3 => ("!?", &[0, 1]),
        _ => ("?", &[1]),
    };
    if let Some(w) = d.written {
        w.borrow_mut().push(text.into());
    }
    let high = high.round();
    let gap = high * 0.12;
    let wide: f32 = parts.iter().map(|&i| d.atlas.sign_wide[i] * high).sum::<f32>() + gap * (parts.len() - 1) as f32;
    let (mut x, y) = ((x - wide / 2.0).round(), y.round() - high);
    for &i in parts {
        let (s, k, room) = d.atlas.sign(i, high);
        // On whole pixels, so that its edges stay sharp
        d.picture(Rect::new((x - room).round(), (y - room).round(), s.w * k, s.h * k), s, faded(tone(kind), a));
        x += (d.atlas.sign_wide[i] * high + gap).round();
    }
}

impl Ui {
    /// Marks and compass.
    pub(crate) fn draw_around(&self, d: &mut Draw, g: &Game, w: f32) {
        let Some(around) = &self.around else { return };
        let s = d.atlas.scale;
        if g.all.marks {
            let mut list: Vec<&Mark> = around.marks.iter().filter(|m| m.size > 0.0).collect();
            // The nearest one lies on top
            list.sort_by(|a, b| b.far.total_cmp(&a.far));
            for m in list {
                sign(d, m.x, m.y, m.size, m.kind, 1.0);
            }
        }
        if !g.all.compass {
            return;
        }
        let r = Rect::new(((w - 560.0 * s) / 2.0).round(), around.top.round(), (560.0 * s).round(), (34.0 * s).round());
        d.bar(r, faded(rgb(0xffffff), 0.88));
        let mid = r.x + r.w / 2.0;
        let half = r.w / 2.0 - self.button_end(d, r.h).max(8.0 * s) - 8.0 * s;
        let at = |a: f32| mid + a / REACH * half;
        // Weaker towards the ends, so that nothing jumps in or out
        let fade = |a: f32| ((REACH - a.abs()) / (0.18 * REACH)).clamp(0.0, 1.0);
        for k in 0..24 {
            let a = turn(k as f32 * PI / 12.0 - around.heading);
            if a.abs() >= REACH {
                continue;
            }
            if k % 6 != 0 {
                let high = if k % 3 == 0 { 12.0 } else { 6.0 } * s;
                let wide = (1.4 * s).round().max(1.0);
                d.rect(Rect::new((at(a) - wide / 2.0).round(), (r.y + (r.h - high) / 2.0).round(), wide, high.round()), faded(pal().weak, 0.8 * fade(a)));
                continue;
            }
            // The same letters in Polish and in English
            let name = ["N", "E", "S", "W"][k / 6];
            let half = d.width(Font::Head, name) / 2.0;
            let c = if k == 0 { pal().active } else { pal().text };
            d.text(at(a) - half, r.y + r.h / 2.0 + 8.0 * s, Font::Head, faded(c, fade(a)), name);
        }
        let mut list: Vec<&Mark> = around.marks.iter().filter(|m| m.far < FAR).collect();
        list.sort_by(|a, b| b.far.total_cmp(&a.far));
        for m in list {
            let a = turn(m.angle - around.heading);
            if a.abs() < REACH {
                sign(d, at(a), r.y + r.h / 2.0 + 10.0 * s, 20.0 * s, m.kind, fade(a) * (1.25 - m.far / FAR).min(1.0));
            }
        }
    }
}

/// Meters from the hero to the edge of the small map
const VIEW: f32 = 45.0;

/// A part with four corners around a point, turned: 0 = up, a quarter = to the right.
fn turned(d: &mut Draw, x: f32, y: f32, angle: f32, k: f32, p: [(f32, f32); 4], c: Color) {
    let (sin, cos) = angle.sin_cos();
    let w = d.atlas.white;
    d.four(p.map(|(a, b)| (x + (a * cos - b * sin) * k, y + (a * sin + b * cos) * k)), [(w.u0, w.v0); 4], [c; 4]);
}

/// An arrow with a dark edge, pointing to `angle`.
fn arrow(d: &mut Draw, x: f32, y: f32, angle: f32, k: f32, notch: f32, c: Color) {
    turned(d, x, y, angle, k, [(0.0, -9.5), (8.0, 8.0), (0.0, notch + 2.6), (-8.0, 8.0)], faded(NIGHT, 0.9));
    turned(d, x, y, angle, k, [(0.0, -6.5), (5.4, 5.6), (0.0, notch), (-5.4, 5.6)], c);
}

impl Ui {
    /// The small map in the upper right corner, north is up. People with a mark are on it, and whoever is further away has an arrow at
    /// the edge.
    pub(crate) fn draw_chart(&mut self, d: &mut Draw, g: &Game, w: f32, dt: f32) {
        let Some(around) = &self.around else { return };
        if !g.all.chart {
            return;
        }
        let s = d.atlas.scale;
        let side = (212.0 * s).round();
        let r = Rect::new((w - 18.0 * s - side).round(), (18.0 * s).round(), side, side);
        let inside = r.inset((d.atlas.small_band() - 1.0).max(1.0));
        let (x, y, half) = (r.x + r.w / 2.0, r.y + r.h / 2.0, inside.w / 2.0);
        let c = self.chart;
        // Closer in a room than in the wild, and as the player wants it. A file changed by hand must not break it
        let zoom = if g.all.zoom.is_finite() { g.all.zoom.clamp(0.4, 3.1) } else { 1.0 };
        let wish = (if c.view > 1.0 { c.view } else { VIEW } / zoom).clamp(6.0, if c.most > 6.0 { c.most } else { 200.0 });
        self.reach = if self.reach > 0.0 { self.reach + (wish - self.reach) * (1.0 - (-7.0 * dt).exp()) } else { wish };
        let view = self.reach;
        if c.have {
            let reach = view * c.meter;
            let ground = Sprite { u0: c.u - reach, v0: c.v - reach, u1: c.u + reach, v1: c.v + reach, ..Default::default() };
            let mut below = Draw { atlas: d.atlas, out: std::mem::take(&mut self.ground), clip: d.clip, written: None };
            below.picture(inside, ground, rgb(0xffffff));
            self.ground = below.out;
        } else {
            d.rect(inside, faded(rgb(0x12110f), 0.94));
        }
        d.border(r);

        let mut list: Vec<&Mark> = around.marks.iter().filter(|m| m.kind != 0).collect();
        // What can be done now comes before what only goes on, and the nearest first
        list.sort_by(|a, b| (a.kind & 3 == 0).cmp(&(b.kind & 3 == 0)).then(a.flat.total_cmp(&b.flat)));
        let high = 20.0 * s;
        let mut taken: Vec<(f32, f32)> = vec![];
        for m in list {
            let (sin, cos) = m.angle.sin_cos();
            let (dx, dy) = (sin * m.flat / view * half, -cos * m.flat / view * half);
            let far = dx.abs().max(dy.abs());
            let out = far > half - 12.0 * s;
            // At the edge the sign stands beside its arrow, both in the direction of that person
            let to = |room: f32| ((x + dx / far * (half - room)), (y + dy / far * (half - room)));
            let (px, py) = if out { to(if m.kind & 3 == 3 { 31.0 } else { 24.0 } * s) } else { (x + dx, y + dy) };
            if taken.iter().any(|t| (t.0 - px).abs() < 11.0 * s && (t.1 - py).abs() < 15.0 * s) {
                continue;
            }
            taken.push((px, py));
            if out {
                let (ax, ay) = to(9.0 * s);
                arrow(d, ax, ay, m.angle, 0.85 * s, 5.6, tone(m.kind));
            }
            sign(d, px, py + high / 2.0, high, m.kind, 1.0);
        }
        arrow(d, x, y, c.facing, 1.05 * s, 2.2, rgb(0xf4ead2));
    }
}
