//! What Questie draws besides the look that all plugins share: rings and pictures of the web, signs above people, its letters.
use paper::tiny_skia::{FillRule, GradientStop, LineJoin, LinearGradient, Mask, Path, PathBuilder, Pixmap, Point, SpreadMode, Stroke, StrokeDash, Transform};
pub use paper::*;

pub type Atlas = paper::Atlas<Pictures>;
pub type Draw<'a> = paper::Draw<'a, Pictures>;

/// Side of the atlas for a scale: letters for large screens need more room.
fn side(scale: f32) -> usize {
    if scale > 1.2 {
        4096
    } else {
        2048
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Font {
    Text,
    Small,
    Tab,
    Head,
    Title,
    Name,
    /// The same on paper, where letters have no shadow
    Ink,
    InkSmall,
    InkTitle,
    /// Titles in the web, in the sizes of `ZOOMS`
    Web(u8),
    /// The dark edge around them
    Halo(u8),
    /// On the screen while playing: the small letters that the game itself uses there
    Track,
}

/// Heights of the baked signs above people for a scale of one, small to large. A drawn sign takes the next larger one.
const SIGNS: [f32; 5] = [20.0, 27.0, 37.0, 50.0, 62.0];
/// Around a sign, for its edge and its shadow
const ROOM: f32 = 3.0;

/// "!" and "?" with their widths, 20 units high. The letters of the games are only about 20 pixels high and would be blurred,
/// so these are drawn after them: the hewn ones of Gothic 1 and the uncial ones of Gothic 2 and Archolos.
fn sign_paths(game: &str) -> [(&'static str, f32); 2] {
    if game == "g1" {
        [
            ("M0 0L5 0L4.9 7.6L4.3 11.6L2.7 13.9L1.2 13.6L0.6 8ZM0.4 16.6L2.4 15.5L4.7 16.4L4.5 19L2.6 20L0.6 19.3Z", 5.0),
            ("M0 5.6L0.5 2.2L3.2 0L8 0L10.8 2.4L10.8 6.4L8.9 9L6.5 11L6.1 13.8L2.9 13.8L3 10.2L6.4 7.2L7.1 5.4L6.7 3.7L5.2 2.9L3.9 3.6L3.4 5.6ZM2 16.5L4.3 15.5L6.6 16.4L6.4 19L4.4 20L2.2 19.3Z", 10.8),
        ]
    } else {
        [
            ("M0 0L5.4 0L5.4 13.4L1.2 13.4L1.2 2C1.2 1.1 0.7 0.7 0 0.6ZM0 20C1.5 19.4 2.5 18.4 3.2 16.6C3.7 18 4.5 18.8 5.8 19L5.8 20Z", 5.8),
            ("M0 2.6C0.5 1 1.4 0.1 3 0L8 0C10.2 0.1 11.2 1.3 11.2 3C11 6.2 9.6 8.6 8.2 11C7.4 12.4 7 13.2 6.6 14.2C5.8 15 4.6 15 3.8 14.2C2.8 13.2 2.4 12 2.9 10.6C3.6 8.6 5 7 6.6 5.4C8 4 8.3 3 7.9 2.2C7.3 1.3 6.2 1.1 5 1.2C3.6 1.4 2.7 2.2 2.3 3.4C1.9 4.6 1.2 5 0.4 4.6C0 4 -0.1 3.4 0 2.6ZM5.3 15.6C5.8 16.7 6.5 17.4 7.6 17.8C6.5 18.2 5.8 18.9 5.3 20C4.8 18.9 4.1 18.2 3 17.8C4.1 17.4 4.8 16.7 5.3 15.6Z", 11.2),
        ]
    }
}

/// The web is drawn from pictures of the next larger size.
pub const ZOOMS: [f32; 4] = [0.35, 0.6, 1.0, 1.6];
/// Radius of a quest in the web
pub const RADIUS: f32 = 34.0;
const EDGE: f32 = 2.6;

impl From<Font> for usize {
    fn from(f: Font) -> usize {
        match f {
            Font::Text => 0,
            Font::Small => 1,
            Font::Tab => 2,
            Font::Head => 3,
            Font::Title => 4,
            Font::Name => 5,
            Font::Ink => 6,
            Font::InkSmall => 7,
            Font::InkTitle => 8,
            Font::Web(z) => 9 + z as usize,
            Font::Halo(z) => 9 + ZOOMS.len() + z as usize,
            Font::Track => 9 + 2 * ZOOMS.len(),
        }
    }
}

impl Font {
    pub fn size(self) -> f32 {
        match self {
            Font::Text => 18.0,
            Font::Track => 20.0,
            Font::Small => 15.5,
            Font::Tab => 20.0,
            Font::Head => 23.0,
            Font::Title => 27.0,
            Font::Name => 36.0,
            Font::Ink => 18.0,
            Font::InkSmall => 15.5,
            Font::InkTitle => 26.0,
            Font::Web(z) | Font::Halo(z) => 20.0 * ZOOMS[z as usize],
        }
    }
}

/// Pictures for one zoom of the web.
#[derive(Clone, Default)]
pub struct Zoom {
    pub disc: Sprite,
    /// Twisted gold, for quests that go on, and iron for the others
    pub gold: Sprite,
    pub iron: Sprite,
    /// Light around the chosen one
    pub glow: Sprite,
    pub dashed: Sprite,
    pub diamond: Sprite,
    pub icons: Vec<Sprite>,
}

#[derive(Default)]
pub struct Pictures {
    pub zoom: Vec<Zoom>,
    /// "!" and "?" in the sizes of `SIGNS`, and their widths for a height of one
    pub signs: Vec<[Sprite; 2]>,
    pub sign_wide: [f32; 2],
    /// Names of the icons, in the order of `Zoom::icons`
    pub icons: Vec<String>,
    /// What one can do with a quest: see `TOOLS`
    pub tools: Vec<Sprite>,
}

impl Own for Pictures {
    type Font = Font;
}

/// Pin, web, link, end of a link, larger, side by side: in a square of 24
const TOOLS: [&str; 6] = [
    "M9 3h6M10 3v7l-3 4h10l-3-4V3M12 14v7",
    "M6 3a3 3 0 100 6 3 3 0 000-6M18 8a3 3 0 100 6 3 3 0 000-6M8 15a3 3 0 100 6 3 3 0 000-6M9 7l6 3M7 9l1 6M15 13l-5 3",
    "M7 9a4 4 0 100 8 4 4 0 000-8zM11 13h4M19 9v8M15 13h8",
    "M6 6l12 12M18 6L6 18",
    "M14 4h6v6M20 4l-7 7M10 20H4v-6M4 20l7-7",
    "M4 5h16v14H4zM12 5v14",
];

/// `files`: what `wanted` asks for, by name.
pub fn atlas(game: &str, scale: f32, files: &Files) -> Atlas {
    let mut a = Atlas::new(game, scale, side(scale), files);
    signs(&mut a, game);
    shapes(&mut a, game);
    a.dots();
    fonts(&mut a, files);
    a
}

fn shapes(a: &mut Atlas, game: &str) {
    let scale = a.scale;
    let list: Vec<(String, Path)> =
        include_str!("../icons.txt").lines().filter_map(|l| l.split_once(" = ")).filter_map(|(n, p)| Some((n.to_string(), svg(p)?))).collect();
    a.own.icons = list.iter().map(|l| l.0.clone()).collect();
    // From the locks of zLockpick, which are modelled on the textures of each game
    let (gold, iron): (&[u8], &[u8]) = match game {
        "g1" => (include_bytes!("../art/g1-gold.png"), include_bytes!("../art/g1-iron.png")),
        "archolos" => (include_bytes!("../art/km-gold.png"), include_bytes!("../art/km-iron.png")),
        _ => (include_bytes!("../art/g2-gold.png"), include_bytes!("../art/g2-iron.png")),
    };
    let (gold, iron) = (Image::png(gold), Image::png(iron));
    for z in ZOOMS {
        let k = z * scale;
        let r = RADIUS * k;
        let disc = a.shape(2.0 * r, |p, t| fill(p, &circle(r, r, r - 0.7), t));
        // 85 and 78 are the outer radii of the rings in their pictures
        let mut ring = |i: &Image, outer: f32| {
            let n = (i.w as f32 / 2.0 * (RADIUS + 5.0) / outer * k * 2.0).round() as usize;
            a.put(&i.sized(n, n))
        };
        let (gold, iron) = (ring(&gold, 85.0), ring(&iron, 78.0));
        let half = r + 9.0 * k;
        let glow = a.shape(2.0 * half, |p, t| {
            for i in 0..6 {
                let mut c = white();
                c.set_color_rgba8(255, 255, 255, 46);
                let s = Stroke { width: (2.0 + 2.6 * i as f32) * k, ..Default::default() };
                p.stroke_path(&circle(half, half, r + 2.0 * k), &c, &s, t, None);
            }
        });
        let half = r + 3.0 * k;
        let dash = StrokeDash::new(vec![6.1 * k, 6.1 * k], 0.0);
        let dashed = a.shape(2.0 * half, |p, t| stroke(p, &circle(half, half, r), 3.0 * k, dash.clone(), t));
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
        let icons = list
            .iter()
            .map(|(_, path)| {
                let size = 39.0 * k;
                a.shape(size, |p, _| stroke(p, path, 1.7, None, Transform::from_scale(size / 25.0, size / 25.0).pre_translate(0.5, 0.5)))
            })
            .collect();
        a.own.zoom.push(Zoom { disc, gold, iron, glow, dashed, diamond, icons });
    }
    let size = 28.0 * scale;
    a.own.tools = TOOLS
        .iter()
        .map(|t| a.shape(size, |p, _| stroke(p, &svg(t).expect("tool"), 1.9, None, Transform::from_scale(size / 25.0, size / 25.0).pre_translate(0.5, 0.5))))
        .collect();
}

/// Light letters with a cut edge and a hard shadow, like those of the game. White, so that they take the color of the vertices.
fn signs(a: &mut Atlas, game: &str) {
    let list = sign_paths(game).map(|(p, w)| (svg(p).expect("sign"), w));
    a.own.sign_wide = [list[0].1 / 20.0, list[1].1 / 20.0];
    for high in SIGNS {
        let k = (high * a.scale).round() / 20.0;
        let one = |(path, wide): &(Path, f32)| {
            let (w, h) = (((wide + 2.0 * ROOM) * k).ceil() as u32, ((20.0 + 2.0 * ROOM) * k).ceil() as u32);
            let mut p = Pixmap::new(w, h).unwrap();
            let at = |x: f32, y: f32| Transform::from_scale(k, k).pre_translate(ROOM + x, ROOM + y);
            let gray = |v: u8| {
                let mut c = white();
                c.set_color_rgba8(v, v, v, 255);
                c
            };
            // Never thinner than a pixel
            let edge = Stroke { width: 2.0 * 0.75f32.max(1.0 / k), line_join: LineJoin::Miter, ..Default::default() };
            for d in [0.0, 0.6, 1.2] {
                p.stroke_path(path, &gray(8), &edge, at(d, d), None);
                p.fill_path(path, &gray(8), FillRule::Winding, at(d, d), None);
            }
            // The side away from the light, and above it the face, a bit darker towards its foot
            p.fill_path(path, &gray(150), FillRule::Winding, at(0.0, 0.0), None);
            let mut inside = Mask::new(w, h).unwrap();
            inside.fill_path(path, FillRule::Winding, true, at(0.0, 0.0));
            let mut face = white();
            let stops = vec![
                GradientStop::new(0.0, tiny_skia::Color::from_rgba8(255, 255, 255, 255)),
                GradientStop::new(1.0, tiny_skia::Color::from_rgba8(212, 212, 212, 255)),
            ];
            face.shader = LinearGradient::new(Point::from_xy(0.0, 0.0), Point::from_xy(0.0, 20.0), stops, SpreadMode::Pad, Transform::identity()).unwrap();
            p.fill_path(path, &face, FillRule::Winding, at(-0.6, -0.6), Some(&inside));
            Image {
                w: w as usize,
                h: h as usize,
                p: p.pixels()
                    .iter()
                    .map(|c| {
                        let c = c.demultiply();
                        [c.red(), c.green(), c.blue(), c.alpha()]
                    })
                    .collect(),
            }
        };
        let pair = [one(&list[0]), one(&list[1])];
        let pair = pair.map(|i| a.put(&i));
        a.own.signs.push(pair);
    }
}

/// A sign of this height in pixels: its picture, how much it has to be scaled, and the room around it in pixels of the screen.
pub fn baked(a: &Atlas, which: usize, high: f32) -> (Sprite, f32, f32) {
    let size = |i: usize| (SIGNS[i] * a.scale).round();
    let i = (0..SIGNS.len()).find(|&i| size(i) >= high - 0.5).unwrap_or(SIGNS.len() - 1);
    (a.own.signs[i][which], high / size(i), ROOM * high / 20.0)
}
fn fonts(a: &mut Atlas, files: &Files) {
    let (game, small) = (Letters::of(files, "FONT_OLD_20_WHITE"), Letters::of(files, "FONT_OLD_10_WHITE"));
    let face = face(include_bytes!("../fonts/Grenze-Regular.ttf"));
    let plain = Cut { size: 0.0, edge: 0.0, shadow: true, space: 1.0, game: game.as_ref(), face: &face, figures: [0; 10] };
    let size = |f: Font| f.size() * a.scale;
    let mut list: Vec<(Font, Cut)> =
        [Font::Text, Font::Small, Font::Tab, Font::Head, Font::Title, Font::Name].map(|f| (f, Cut { size: size(f), ..plain })).into();
    // On paper there is no shadow
    list.extend([Font::Ink, Font::InkSmall, Font::InkTitle].map(|f| (f, Cut { size: size(f), shadow: false, ..plain })));
    for z in 0..ZOOMS.len() as u8 {
        list.push((Font::Web(z), Cut { size: size(Font::Web(z)), ..plain }));
        list.push((Font::Halo(z), Cut { size: size(Font::Halo(z)), edge: EDGE * ZOOMS[z as usize] * a.scale, shadow: false, ..plain }));
    }
    list.push((Font::Track, Cut { size: size(Font::Track), game: small.as_ref().or(game.as_ref()), ..plain }));
    for (font, cut) in list {
        a.write(font, &cut);
    }
}
