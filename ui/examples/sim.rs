//! Draws the window without the game, into pictures: cargo run --release --example sim -- <out> <width> <height> <script>...
//! A script is a list of steps: view1, spoil2, click=x,y, wheel=x,y,n, key=close, find=text, quest=CODE, wait, shot=name
use paper::tiny_skia::*;
use questie_ui::atlas::Vertex;
use questie_ui::game::*;
use questie_ui::ui::*;
use questie_ui::*;
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::time::Instant;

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

/// The files that the look needs, straight from the volumes of the game.
fn files(game: &str) -> HashMap<String, Vec<u8>> {
    let home = std::env::var("USERPROFILE").unwrap();
    let volumes = match game {
        "g1" => vec![format!("{home}/gothic1-test-3/Data/Textures.vdf"), format!("{home}/gothic1-test-3/Data/Fonts.vdf")],
        "archolos" => vec![format!("{home}/archolos-test-1/Data/Textures.vdf"), format!("{home}/archolos-test-1/Data/KM_Textures.mod")],
        _ => vec![format!("{home}/gothic2-test-1/Data/Textures.vdf"), format!("{home}/gothic2-test-1/Data/Textures_Addon.vdf")],
    };
    let word = |b: &[u8], i: usize| u32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().unwrap());
    let mut out = HashMap::new();
    for v in volumes {
        let mut f = std::fs::File::open(&v).unwrap();
        let mut head = [0u8; 24];
        f.seek(SeekFrom::Start(272)).unwrap();
        f.read_exact(&mut head).unwrap();
        let mut table = vec![0u8; word(&head, 0) as usize * 80];
        f.seek(SeekFrom::Start(word(&head, 4) as u64)).unwrap();
        f.read_exact(&mut table).unwrap();
        for e in table.chunks(80) {
            let name = String::from_utf8_lossy(&e[..64]).trim().to_uppercase();
            if atlas::wanted(game).contains(&name.as_str()) {
                let mut d = vec![0u8; word(&e[64..], 1) as usize];
                f.seek(SeekFrom::Start(word(&e[64..], 0) as u64)).unwrap();
                f.read_exact(&mut d).unwrap();
                out.insert(name, d);
            }
        }
    }
    out
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (dir, w, h) = (&a[0], a[1].parse::<f32>().unwrap(), a[2].parse::<f32>().unwrap());
    let t = Instant::now();
    // The look of any of the games, but always with the quests of Gothic II, so that nothing is given away
    let name = std::env::var("LOOK").unwrap_or("g2".into());
    let mut c = Core::new(&name, true, h, None, files(&name));
    c.game = Game::new(web(&std::env::var("WEB").unwrap_or("g2".into()), &c.atlas.own.icons), None);
    (c.game.all.compass, c.game.all.marks, c.game.all.chart) = (true, true, true);
    if let Ok(f) = std::env::var("ATLAS") {
        save(&c, &f);
    }
    println!("start {:?}, atlas full {}", t.elapsed(), c.atlas.full);
    c.game.now = Now { guild: 0, chapter: 1, day: 0, hour: 9, minute: 5 };
    c.game.journal(vec![]);
    for n in 1..=if std::env::var("WEB").is_ok() { 0 } else { 40 } {
        c.game.now = Now { guild: if n > 21 { 2 } else { 0 }, chapter: if n > 29 { 2 } else { 1 }, day: n / 6, hour: 7 + n % 14, minute: 12 };
        let j = journal(&c.game.web, n as usize);
        c.journal(j);
    }
    c.show();
    c.frame(w, h, 0.016, true);
    for step in &a[3..] {
        let (name, value) = step.split_once('=').unwrap_or((step, ""));
        let numbers: Vec<f32> = value.split(',').filter_map(|x| x.parse().ok()).collect();
        match name {
            "view0" | "view1" | "view2" | "view3" | "view4" => c.input().keys.push(Key::View(name.as_bytes()[4] - b'0')),
            "spoil" => c.ui.spoilers = value.parse().unwrap(),
            "click" => {
                (c.input().x, c.input().y, c.input().down) = (numbers[0], numbers[1], false);
                c.frame(w, h, 0.016, true);
                c.input().down = true;
                c.frame(w, h, 0.016, true);
                c.input().down = false;
            }
            "wheel" => (c.input().x, c.input().y, c.input().wheel) = (numbers[0], numbers[1], numbers[2]),
            "ready" => {
                let codes: Vec<&str> = value.split(',').collect();
                c.game.ready = c.game.web.quests.iter().map(|q| codes.contains(&q.code.as_str())).collect();
            }
            "place" => {
                let q = c.game.web.quests.iter().position(|q| q.code == value).expect("quest");
                c.ui.chosen = Chosen::Place(q);
            }
            // the hero has been near these waypoints
            "been" => value.split(',').for_each(|w| {
                c.game.walk(w);
            }),
            "find" => c.ui.find = value.into(),
            // heading in degrees, then for each mark: kind, direction, meters, x, y, size
            "around" => {
                let marks = numbers[1..]
                    .chunks(6)
                    .map(|m| Mark { kind: m[0] as i32, angle: m[1].to_radians(), far: m[2], x: m[3], y: m[4], size: m[5], flat: m[2] })
                    .collect();
                c.ui.around = Some(Around { heading: numbers[0].to_radians(), top: 0.035 * h, marks });
            }
            "settings" => {
                let r = c.ui.hot.iter().rev().find(|x| x.1 == Act::Settings).unwrap().0;
                (c.input().x, c.input().y) = (r.x + 9.0, r.y + 9.0);
                for down in [false, true, false] {
                    c.input().down = down;
                    c.frame(w, h, 0.016, true);
                }
            }
            // a long journal: so many quests go on, are done and are notes
            "many" => {
                let (on, done) = (numbers[0] as usize, numbers[1] as usize);
                let long =
                    "Mam to zrobić jeszcze dzisiaj, zanim ktoś inny się tym zajmie. Podobno najlepiej zacząć od karczmy, bo tam wszyscy wszystko wiedzą.";
                let mut order: Vec<&Quest> = c.game.web.quests.iter().collect();
                order.sort_by_key(|q| q.chapter);
                let mut j: Vec<Topic> = order
                    .iter()
                    .take(on + done)
                    .enumerate()
                    .map(|(n, q)| Topic {
                        title: q.title.clone(),
                        code: q.code.clone(),
                        note: false,
                        status: if n * on / (on + done) != (n + 1) * on / (on + done) { 1 } else { 2 },
                        entries: vec![long.into(); 1 + n % 6],
                    })
                    .collect();
                j.extend((0..numbers[2] as usize).map(|n| Topic {
                    title: format!("Notatka {n}"),
                    code: format!("N{n}"),
                    note: true,
                    status: 1,
                    entries: vec!["TRUTKA NA SZCZURY\\n-Rdest polny\\n-Smażone mięso".into()],
                }));
                c.game.journal(j);
                c.ui.look = None;
            }
            // clicks the first thing of this kind
            "do" => {
                let r = c.ui.hot.iter().rev().find(|x| format!("{:?}", x.1).starts_with(value)).expect("nothing to click").0;
                (c.input().x, c.input().y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
                for down in [false, true, false] {
                    c.input().down = down;
                    c.frame(w, h, 0.016, true);
                }
            }
            "mouse" => (c.input().x, c.input().y) = (numbers[0], numbers[1]),
            "part" => c.game.all.paper = vec![numbers[0]; 5],
            "own" => c.game.all.own = true,
            "focus" => c.input().keys.push(Key::Focus),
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
                c.ui.news(5);
            }
            "shot" => {
                for _ in 0..40 {
                    c.frame(w, h, 0.05, true);
                }
                let t = Instant::now();
                for _ in 0..50 {
                    c.frame(w, h, 0.016, true);
                }
                let time = t.elapsed() / 50;
                let v = c.frame(w, h, 0.016, true).to_vec();
                println!("{value}: {} triangles, {time:?}", v.len() / 3);
                paint(&c, &v, w as u32, h as u32).save_png(format!("{dir}/{value}.png")).unwrap();
            }
            _ => panic!("unknown step {step}"),
        }
        c.frame(w, h, 0.016, true);
    }
}

/// The same as the graphics card: triangles with a texture, one over the other.
fn paint(c: &Core, v: &[Vertex], w: u32, h: u32) -> Pixmap {
    let mut out = vec![[60.0f32, 72.0, 60.0]; (w * h) as usize];
    let size = c.atlas.pixels.w as f32;
    let look = |u: f32, v: f32| -> [f32; 4] {
        let (x, y) = ((u * size - 0.5).clamp(0.0, size - 1.001), (v * size - 0.5).clamp(0.0, size - 1.001));
        let (xi, yi, fx, fy) = (x as usize, y as usize, x.fract(), y.fract());
        let p = |x: usize, y: usize| c.atlas.pixels.p[y.min(c.atlas.pixels.w - 1) * c.atlas.pixels.w + x.min(c.atlas.pixels.w - 1)];
        let (a, b, e, f) = (p(xi, yi), p(xi + 1, yi), p(xi, yi + 1), p(xi + 1, yi + 1));
        [0, 1, 2, 3].map(|i| (a[i] as f32 * (1.0 - fx) + b[i] as f32 * fx) * (1.0 - fy) + (e[i] as f32 * (1.0 - fx) + f[i] as f32 * fx) * fy)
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
                let t4 = look(mix(&|p| p.u), mix(&|p| p.v));
                let a = t4[3] / 255.0 * part(24) / 255.0;
                let p = &mut out[(y * w + x) as usize];
                for (i, shift) in [16, 8, 0].into_iter().enumerate() {
                    p[i] += (part(shift) * t4[i] / 255.0 - p[i]) * a;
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

fn save(c: &Core, path: &str) {
    let mut m = Pixmap::new(c.atlas.pixels.w as u32, c.atlas.pixels.w as u32).unwrap();
    for (o, p) in m.pixels_mut().iter_mut().zip(&c.atlas.pixels.p) {
        *o = ColorU8::from_rgba(p[0], p[1], p[2], p[3]).premultiply();
    }
    m.save_png(path).unwrap();
}
