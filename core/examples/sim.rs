//! Draws the window without the game, into pictures: cargo run --release --example sim -- <out> <width> <height> <script>...
//! A script is a list of steps: view1, spoil2, click=x,y, wheel=x,y,n, key=close, find=text, quest=CODE, wait, shot=name
use questie_core::draw::Vertex;
use questie_core::game::*;
use questie_core::ui::*;
use questie_core::*;
use std::time::Instant;
use tiny_skia::*;

/// A journal as somebody could have it, from docs/example-g2.txt: code, status and entries.
fn journal(web: &Web, steps: usize) -> Vec<Topic> {
    let mut out: Vec<Topic> = vec![];
    for l in include_str!("../../docs/example-g2.txt").lines().take(steps) {
        let f: Vec<&str> = l.split('|').collect();
        let status = match f[1] {
            "done" => 2,
            "fail" => 3,
            _ => 1,
        };
        if !out.iter().any(|t| t.code == f[0]) {
            let title = web.quests.iter().find(|q| q.code == f[0]).map_or(f[0], |q| &q.title);
            out.push(Topic { title: title.into(), code: f[0].into(), note: f[1] == "note", status: 1, entries: vec![] });
        }
        let t = out.iter_mut().find(|t| t.code == f[0]).unwrap();
        t.entries.push(f[2].into());
        t.status = status;
    }
    out
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (dir, w, h) = (&a[0], a[1].parse::<f32>().unwrap(), a[2].parse::<f32>().unwrap());
    let t = Instant::now();
    let mut c = Core::new("g2", true, h, None);
    println!("start {:?}, atlas full {}", t.elapsed(), c.atlas.full);
    c.game.now = Now { guild: 0, chapter: 1, day: 0, hour: 9, minute: 5 };
    c.game.journal(vec![]);
    for n in 1..=40 {
        c.game.now = Now { guild: if n > 21 { 2 } else { 0 }, chapter: if n > 29 { 2 } else { 1 }, day: n / 6, hour: 7 + n % 14, minute: 12 };
        let j = journal(&c.game.web, n as usize);
        c.journal(j);
    }
    c.show();
    c.frame(w, h, 0.016, true, true);
    for step in &a[3..] {
        let (name, value) = step.split_once('=').unwrap_or((step, ""));
        let numbers: Vec<f32> = value.split(',').filter_map(|x| x.parse().ok()).collect();
        match name {
            "view0" | "view1" | "view2" => c.input().keys.push(Key::View(name.as_bytes()[4] - b'0')),
            "spoil" => c.ui.spoilers = value.parse().unwrap(),
            "click" => {
                (c.input().x, c.input().y, c.input().down) = (numbers[0], numbers[1], false);
                c.frame(w, h, 0.016, true, true);
                c.input().down = true;
                c.frame(w, h, 0.016, true, true);
                c.input().down = false;
            }
            "wheel" => (c.input().x, c.input().y, c.input().wheel) = (numbers[0], numbers[1], numbers[2]),
            "find" => c.ui.find = value.into(),
            "recap" => c.ui.recap = true,
            "down" => c.input().keys.push(Key::Down),
            "right" => c.input().keys.push(Key::Right),
            "quest" => {
                let q = c.game.web.quests.iter().position(|q| q.code == value).expect("quest");
                c.ui.chosen = Chosen::Quest(q);
                c.ui.center = Some(q);
            }
            "close" => {
                c.input().keys.push(Key::Close);
                c.game.me_mut().tracked = Some("Kopacze i ruda".into());
                c.ui.news(5, "Garond napisze list, gdy sprawdzę, co z trzema grupami kopaczy.".into());
            }
            "shot" => {
                for _ in 0..40 {
                    c.frame(w, h, 0.05, true, true);
                }
                let t = Instant::now();
                for _ in 0..50 {
                    c.frame(w, h, 0.016, true, true);
                }
                let time = t.elapsed() / 50;
                let v = c.frame(w, h, 0.016, true, true).to_vec();
                println!("{value}: {} triangles, {time:?}", v.len() / 3);
                paint(&c, &v, w as u32, h as u32).save_png(format!("{dir}/{value}.png")).unwrap();
            }
            _ => panic!("unknown step {step}"),
        }
        c.frame(w, h, 0.016, true, true);
    }
}

/// The same as the graphics card: triangles with a texture, one over the other.
fn paint(c: &Core, v: &[Vertex], w: u32, h: u32) -> Pixmap {
    let mut out = vec![[60.0f32, 72.0, 60.0]; (w * h) as usize];
    let size = atlas::SIZE as f32;
    let alpha = |u: f32, v: f32| {
        let (x, y) = ((u * size - 0.5).clamp(0.0, size - 1.001), (v * size - 0.5).clamp(0.0, size - 1.001));
        let (xi, yi) = (x as usize, y as usize);
        let (fx, fy) = (x.fract(), y.fract());
        let a = |x: usize, y: usize| c.atlas.alpha[y.min(atlas::SIZE - 1) * atlas::SIZE + x.min(atlas::SIZE - 1)] as f32;
        (a(xi, yi) * (1.0 - fx) + a(xi + 1, yi) * fx) * (1.0 - fy) + (a(xi, yi + 1) * (1.0 - fx) + a(xi + 1, yi + 1) * fx) * fy
    };
    for t in v.chunks(3) {
        let area = (t[1].x - t[0].x) * (t[2].y - t[0].y) - (t[1].y - t[0].y) * (t[2].x - t[0].x);
        if area.abs() < 1e-6 {
            continue;
        }
        let (x0, x1) = (t.iter().map(|p| p.x).fold(f32::MAX, f32::min).max(0.0), t.iter().map(|p| p.x).fold(0.0, f32::max));
        let (y0, y1) = (t.iter().map(|p| p.y).fold(f32::MAX, f32::min).max(0.0), t.iter().map(|p| p.y).fold(0.0, f32::max));
        for y in y0.ceil() as u32..=(y1.floor() as u32).min(h - 1) {
            for x in x0.ceil() as u32..=(x1.floor() as u32).min(w - 1) {
                let (px, py) = (x as f32, y as f32);
                let edge = |a: &Vertex, b: &Vertex| ((b.x - a.x) * (py - a.y) - (b.y - a.y) * (px - a.x)) / area;
                let k = [edge(&t[1], &t[2]), edge(&t[2], &t[0]), edge(&t[0], &t[1])];
                // An edge that two triangles share belongs to one of them
                let mine = (0..3).all(|i| {
                    let (a, b) = (&t[(i + 1) % 3], &t[(i + 2) % 3]);
                    let (dx, dy) = ((b.x - a.x) * area.signum(), (b.y - a.y) * area.signum());
                    k[i] > 0.0 || k[i] == 0.0 && (dy < 0.0 || dy == 0.0 && dx > 0.0)
                });
                if !mine {
                    continue;
                }
                let mix = |f: &dyn Fn(&Vertex) -> f32| k[0] * f(&t[0]) + k[1] * f(&t[1]) + k[2] * f(&t[2]);
                let part = |shift: u32| mix(&|p| (p.color >> shift & 255) as f32);
                let a = alpha(mix(&|p| p.u), mix(&|p| p.v)) / 255.0 * part(24) / 255.0;
                let p = &mut out[(y * w + x) as usize];
                for (i, shift) in [16, 8, 0].into_iter().enumerate() {
                    p[i] += (part(shift) - p[i]) * a;
                }
            }
        }
    }
    let mut m = Pixmap::new(w, h).unwrap();
    for (p, o) in m.pixels_mut().iter_mut().zip(&out) {
        *p = PremultipliedColorU8::from_rgba(o[0] as u8, o[1] as u8, o[2] as u8, 255).unwrap();
    }
    m
}
