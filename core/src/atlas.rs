//! One picture with everything that the window is drawn from: frames, paper and letters of the game itself, rings and icons.
//! What has no color of its own is white and gets its color from the vertices.
use crate::tex::*;
use fontdue::{Font as Face, FontSettings};
use std::collections::HashMap;
use tiny_skia::*;

/// Side of the atlas for a scale: letters for large screens need more room.
fn side(scale: f32) -> usize {
    if scale > 1.2 {
        4096
    } else {
        2048
    }
}

/// Files that the look needs from the game: textures without the ending, and fonts.
pub fn wanted(game: &str) -> &'static [&'static str] {
    match game {
        "g1" => &[
            "LOG_PAPER-C.TEX",
            "LOG_BACK-C.TEX",
            "LETTERS-C.TEX",
            "MENU_CHOICE_BACK-C.TEX",
            "FONT_OLD_20_WHITE_HI-C.TEX",
            "FONT_OLD_20_WHITE.FNT",
            "FONT_OLD_10_WHITE_HI-C.TEX",
            "FONT_OLD_10_WHITE.FNT",
        ],
        "archolos" => &[
            "LOG_PAPER-C.TEX",
            "LOG_BACK-C.TEX",
            "SCROLL_NORMAL_01-C.TEX",
            "BAR_BACK-C.TEX",
            "FONT_OLD_20_WHITE_HI-C.TEX",
            "FONT_OLD_20_WHITE.FNT",
            "FONT_OLD_10_WHITE_HI-C.TEX",
            "FONT_OLD_10_WHITE.FNT",
        ],
        _ => &[
            "MENU_INGAME-C.TEX",
            "LOG_BACK-C.TEX",
            "LETTERS-C.TEX",
            "MENU_CHOICE_BACK-C.TEX",
            "FONT_OLD_20_WHITE_HI-C.TEX",
            "FONT_OLD_20_WHITE.FNT",
            "FONT_OLD_10_WHITE_HI-C.TEX",
            "FONT_OLD_10_WHITE.FNT",
        ],
    }
}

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

impl Sprite {
    /// A part of it, in its pixels.
    pub fn part(&self, x: f32, y: f32, w: f32, h: f32) -> Sprite {
        let (ku, kv) = ((self.u1 - self.u0) / self.w, (self.v1 - self.v0) / self.h);
        Sprite { u0: self.u0 + x * ku, v0: self.v0 + y * kv, u1: self.u0 + (x + w) * ku, v1: self.v0 + (y + h) * kv, w, h }
    }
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

const FONTS: usize = 10 + 2 * ZOOMS.len();

impl Font {
    fn index(self) -> usize {
        match self {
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
pub struct Pictures {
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

/// Colors that fit the pictures of a game, 0xAARRGGBB.
#[derive(Clone, Copy)]
pub struct Colors {
    pub text: u32,
    pub weak: u32,
    pub metal: u32,
    pub line: u32,
    /// Behind the chosen one, and behind the one under the mouse
    pub raised: u32,
    pub hover: u32,
    /// Around the window, and inside when the frame can be seen through
    pub night: u32,
    pub ground: u32,
    pub thread: u32,
    pub active: u32,
    pub done: u32,
    pub failed: u32,
    pub closed: u32,
    pub mine: u32,
}

/// Dark ink on paper.
pub const INK: Colors = Colors {
    text: 0xFF2B1D10,
    weak: 0xFF553F24,
    metal: 0xFF6E5430,
    line: 0x60_6E5638,
    raised: 0x30_6E4A1C,
    hover: 0x1E_6E4A1C,
    night: 0,
    ground: 0,
    thread: 0xFF6E5638,
    active: 0xFFA05A08,
    done: 0xFF4F6B22,
    failed: 0xFFA02818,
    closed: 0xFF6B6055,
    mine: 0xFF2C5C74,
};

/// How the pictures of a game are put together.
#[derive(Clone, Copy)]
pub struct Style {
    pub colors: Colors,
    /// Corner of the frame in pixels of its picture, size of one of them on the screen, and what the frame covers inside
    corner: f32,
    pub scale: f32,
    pub band: f32,
    /// Size of the same frame around small things, as a part of the large one
    small: f32,
    /// Edges with an ornament are repeated, plain ones are stretched
    tiled: bool,
    /// Lines between the parts, cut out of LOG_BACK (512 x 512)
    down: (f32, f32, f32, f32),
    across: (f32, f32, f32, f32),
    /// Ornament at the beginning of the line across, which must not be stretched
    start: f32,
    ground: f32,
    button: f32,
    paper: f32,
}

fn look(game: &str) -> Style {
    match game {
        "g1" => Style {
            colors: Colors {
                text: 0xFFDCD6C8,
                weak: 0xFFA6A298,
                metal: 0xFF7E8288,
                line: 0x38_A8ACB4,
                raised: 0x34_B4BCC8,
                hover: 0x1C_B4BCC8,
                night: 0xC0_000000,
                ground: 0,
                thread: 0xFF8C8E90,
                active: 0xFFE3A544,
                done: 0xFF8FAE76,
                failed: 0xFFD0553C,
                closed: 0xFF74777C,
                mine: 0xFF86AECB,
            },
            corner: 92.0,
            scale: 1.35,
            band: 35.0,
            small: 0.34,
            tiled: true,
            down: (178.0, 340.0, 14.0, 128.0),
            across: (24.0, 124.0, 160.0, 34.0),
            start: 36.0,
            ground: 34.0,
            button: 18.0,
            paper: 60.0,
        },
        "archolos" => Style {
            colors: Colors {
                text: 0xFFDDD0B4,
                weak: 0xFFA99C82,
                metal: 0xFF7C6A46,
                line: 0x40_A08A5C,
                raised: 0x34_B89A5C,
                hover: 0x1C_B89A5C,
                night: 0xC0_000000,
                ground: 0,
                thread: 0xFF8F7D58,
                active: 0xFFE0AE58,
                done: 0xFF96AE74,
                failed: 0xFFC2503E,
                closed: 0xFF726C62,
                mine: 0xFF86AEC0,
            },
            corner: 112.0,
            scale: 1.25,
            band: 13.0,
            small: 0.4,
            tiled: false,
            down: (186.0, 340.0, 6.0, 150.0),
            across: (12.0, 202.0, 174.0, 5.0),
            start: 0.0,
            ground: 40.0,
            button: 5.0,
            paper: 60.0,
        },
        _ => Style {
            colors: Colors {
                text: 0xFFE8DCC0,
                weak: 0xFFA89C84,
                metal: 0xFF9A7228,
                line: 0x40_D09028,
                raised: 0x34_E0A030,
                hover: 0x1C_E0A030,
                night: 0x90_000000,
                ground: 0xF0_101218,
                thread: 0xFFA08244,
                active: 0xFFF0AC34,
                done: 0xFF92B46C,
                failed: 0xFFDC5638,
                closed: 0xFF7A7870,
                mine: 0xFF86B4D0,
            },
            corner: 30.0,
            scale: 1.5,
            band: 10.0,
            small: 0.6,
            tiled: false,
            down: (182.0, 340.0, 9.0, 150.0),
            across: (10.0, 202.0, 170.0, 9.0),
            start: 0.0,
            ground: 70.0,
            button: 5.0,
            paper: 60.0,
        },
    }
}

pub struct Atlas {
    pub pixels: Image,
    pub scale: f32,
    pub look: Style,
    glyphs: Vec<Vec<Glyph>>,
    letters: HashMap<char, usize>,
    pub zoom: Vec<Pictures>,
    pub white: Sprite,
    /// "!" and "?" in the sizes of `SIGNS`, and their widths for a height of one
    pub signs: Vec<[Sprite; 2]>,
    pub sign_wide: [f32; 2],
    pub dot: Sprite,
    pub dot_open: Sprite,
    pub line: Sprite,
    /// Fades out to all sides
    pub soft: Sprite,
    pub frame: Sprite,
    pub paper: Sprite,
    pub down: Sprite,
    pub across: Sprite,
    pub button: Sprite,
    /// Names of the icons, in the order of `Pictures::icons`
    pub icons: Vec<String>,
    /// What one can do with a quest: see `TOOLS`
    pub tools: Vec<Sprite>,
    /// Where the next picture goes
    sky: Vec<usize>,
    pub full: bool,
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

const LETTERS: &str = " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~\
ĄĆĘŁŃÓŚŹŻąćęłńóśźżÄÖÜäöüßÁÉÍÚÝáéíúýČĎĚŇŘŠŤŮŽčďěňřšťůžŐŰőűĽĺľŔŕÔôÇçŞşŢţĂăÂâÎîËë„”“‘’–—…•§«»°×";

/// Place of a letter in code page 1250.
fn code(c: char) -> Option<usize> {
    if (c as usize) < 128 {
        return Some(c as usize);
    }
    CP1250.chars().position(|x| x == c).map(|i| i + 128)
}

pub const CP1250: &str = "€\u{81}‚\u{83}„…†‡\u{88}‰Š‹ŚŤŽŹ\u{90}‘’“”•–—\u{98}™š›śťžź\u{a0}ˇ˘Ł¤Ą¦§¨©Ş«¬\u{ad}®Ż°±˛ł´µ¶·¸ąş»Ľ˝ľżŔÁÂĂÄĹĆÇČÉĘËĚÍÎĎĐŃŇÓÔŐÖ×ŘŮÚŰÜÝŢßŕáâăäĺćçčéęëěíîďđńňóôőö÷řůúűüýţ˙";

impl Atlas {
    /// `files`: what `wanted` asks for, by name. Whatever is missing is replaced by something plain.
    pub fn new(game: &str, scale: f32, files: &HashMap<String, Vec<u8>>) -> Atlas {
        let look = look(game);
        let mut a = Atlas {
            pixels: Image::new(side(scale), side(scale)),
            scale,
            look,
            glyphs: vec![vec![]; FONTS],
            letters: LETTERS.chars().enumerate().map(|(i, c)| (c, i)).collect(),
            zoom: vec![],
            white: Sprite::default(),
            signs: vec![],
            sign_wide: [0.0; 2],
            dot: Sprite::default(),
            dot_open: Sprite::default(),
            line: Sprite::default(),
            soft: Sprite::default(),
            frame: Sprite::default(),
            paper: Sprite::default(),
            down: Sprite::default(),
            across: Sprite::default(),
            button: Sprite::default(),
            icons: vec![],
            tools: vec![],
            sky: vec![0; side(scale) / 4],
            full: false,
        };
        a.white = a.alpha(4, 4, &[255; 16]).part(1.5, 1.5, 1.0, 1.0);
        // Across a thread: soft on both sides
        let line: Vec<u8> = (0..32).map(|i| [0, 90, 255, 255, 255, 255, 90, 0][i / 4]).collect();
        a.line = a.alpha(4, 8, &line).part(1.0, 0.0, 2.0, 8.0);
        let soft: Vec<u8> = (0..64 * 64)
            .map(|i| {
                let (x, y) = ((i % 64) as f32 / 31.5 - 1.0, (i / 64) as f32 / 31.5 - 1.0);
                ((1.0 - (x * x + y * y).sqrt()).clamp(0.0, 1.0).powf(1.4) * 255.0) as u8
            })
            .collect();
        a.soft = a.alpha(64, 64, &soft);
        a.of_game(game, files);
        a.signs(game);
        a.shapes(game);
        a.fonts(files);
        a
    }

    /// Frame, lines, paper and buttons.
    fn of_game(&mut self, game: &str, files: &HashMap<String, Vec<u8>>) {
        let get = |n: &str| files.get(&format!("{n}-C.TEX")).and_then(|b| Image::tex(b));
        let look = self.look;
        // No picture is needed larger than this. All measures are for 512
        let small = |i: Image, most: usize| if i.w > most { i.sized(most, i.h * most / i.w) } else { i };
        if let Some(mut i) = get(if game == "g1" || game == "archolos" { "LOG_PAPER" } else { "MENU_INGAME" }) {
            i = small(i, if game == "archolos" { 768 } else { 512 });
            if game == "g1" && i.w == 512 {
                // The emblem would be cut into pieces
                i.cover((228, 340), (352, 340), (122, 118));
            }
            self.frame = self.put(&i);
        }
        if let Some(i) = get("LOG_BACK") {
            let k = i.w as f32 / 512.0;
            let cut =
                |(x, y, w, h): (f32, f32, f32, f32)| i.cut((x * k) as usize, (y * k) as usize, (w * k) as usize, (h * k) as usize).without_ground(look.ground);
            let (down, across) = (cut(look.down), cut(look.across));
            self.down = self.put(&down);
            self.across = self.put(&across);
        }
        if let Some(i) = get(if game == "archolos" { "SCROLL_NORMAL_01" } else { "LETTERS" }) {
            self.paper = self.put(&small(i, 512));
        }
        if let Some(i) = get(if game == "archolos" { "BAR_BACK" } else { "MENU_CHOICE_BACK" }) {
            self.button = self.put(&small(i, 512).trimmed());
        }
    }

    fn shapes(&mut self, game: &str) {
        let scale = self.scale;
        let list: Vec<(String, Path)> =
            include_str!("../icons.txt").lines().filter_map(|l| l.split_once(" = ")).filter_map(|(n, p)| Some((n.to_string(), svg(p)?))).collect();
        self.icons = list.iter().map(|l| l.0.clone()).collect();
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
            let disc = self.shape(2.0 * r, |p, t| fill(p, &circle(r, r, r - 0.7), t));
            // 85 and 78 are the outer radii of the rings in their pictures
            let mut ring = |i: &Image, outer: f32| {
                let n = (i.w as f32 / 2.0 * (RADIUS + 5.0) / outer * k * 2.0).round() as usize;
                self.put(&i.sized(n, n))
            };
            let (gold, iron) = (ring(&gold, 85.0), ring(&iron, 78.0));
            let half = r + 9.0 * k;
            let glow = self.shape(2.0 * half, |p, t| {
                for i in 0..6 {
                    let mut c = white();
                    c.set_color_rgba8(255, 255, 255, 46);
                    let s = Stroke { width: (2.0 + 2.6 * i as f32) * k, ..Default::default() };
                    p.stroke_path(&circle(half, half, r + 2.0 * k), &c, &s, t, None);
                }
            });
            let half = r + 3.0 * k;
            let dash = StrokeDash::new(vec![6.1 * k, 6.1 * k], 0.0);
            let dashed = self.shape(2.0 * half, |p, t| stroke(p, &circle(half, half, r), 3.0 * k, dash.clone(), t));
            let half = 38.0 * k;
            let diamond = self.shape(2.0 * half, |p, t| {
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
                    self.shape(size, |p, _| stroke(p, path, 1.7, None, Transform::from_scale(size / 25.0, size / 25.0).pre_translate(0.5, 0.5)))
                })
                .collect();
            self.zoom.push(Pictures { disc, gold, iron, glow, dashed, diamond, icons });
        }
        let size = 28.0 * scale;
        self.tools = TOOLS
            .iter()
            .map(|t| {
                self.shape(size, |p, _| stroke(p, &svg(t).expect("tool"), 1.9, None, Transform::from_scale(size / 25.0, size / 25.0).pre_translate(0.5, 0.5)))
            })
            .collect();
        let r = 5.5 * scale;
        self.dot = self.shape(2.0 * r, |p, t| fill(p, &circle(r, r, r - 0.5), t));
        self.dot_open =
            self.shape(2.0 * r, |p, t| stroke(p, &circle(r, r, r - 1.4 * scale), 1.8 * scale, StrokeDash::new(vec![3.2 * scale, 2.4 * scale], 0.0), t));
    }

    /// Light letters with a cut edge and a hard shadow, like those of the game. White, so that they take the color of the vertices.
    fn signs(&mut self, game: &str) {
        let list = sign_paths(game).map(|(p, w)| (svg(p).expect("sign"), w));
        self.sign_wide = [list[0].1 / 20.0, list[1].1 / 20.0];
        for high in SIGNS {
            let k = (high * self.scale).round() / 20.0;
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
                let stops = vec![GradientStop::new(0.0, Color::from_rgba8(255, 255, 255, 255)), GradientStop::new(1.0, Color::from_rgba8(212, 212, 212, 255))];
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
            let pair = pair.map(|i| self.put(&i));
            self.signs.push(pair);
        }
    }

    /// A sign of this height in pixels: its picture, how much it has to be scaled, and the room around it in pixels of the screen.
    pub fn sign(&self, which: usize, high: f32) -> (Sprite, f32, f32) {
        let size = |i: usize| (SIGNS[i] * self.scale).round();
        let i = (0..SIGNS.len()).find(|&i| size(i) >= high - 0.5).unwrap_or(SIGNS.len() - 1);
        (self.signs[i][which], high / size(i), ROOM * high / 20.0)
    }

    fn fonts(&mut self, files: &HashMap<String, Vec<u8>>) {
        let game = files.get("FONT_OLD_20_WHITE.FNT").zip(files.get("FONT_OLD_20_WHITE_HI-C.TEX")).and_then(|(f, t)| Letters::new(f, Image::tex(t)?));
        let face = Face::from_bytes(include_bytes!("../fonts/Grenze-Regular.ttf") as &[u8], FontSettings { scale: 40.0, ..Default::default() }).expect("font");
        let mut list = vec![Font::Text, Font::Small, Font::Tab, Font::Head, Font::Title, Font::Name, Font::Ink, Font::InkSmall, Font::InkTitle];
        list.extend((0..ZOOMS.len() as u8).flat_map(|z| [Font::Web(z), Font::Halo(z)]));
        for font in list {
            let edge = if let Font::Halo(z) = font { EDGE * ZOOMS[z as usize] * self.scale } else { 0.0 };
            self.letters_of(font, game.as_ref(), &face, edge);
        }
        let small = files.get("FONT_OLD_10_WHITE.FNT").zip(files.get("FONT_OLD_10_WHITE_HI-C.TEX")).and_then(|(f, t)| Letters::new(f, Image::tex(t)?));
        self.letters_of(Font::Track, small.as_ref().or(game.as_ref()), &face, 0.0);
    }

    fn letters_of(&mut self, font: Font, game: Option<&Letters>, face: &Face, edge: f32) {
        let size = font.size() * self.scale;
        let pad = edge.ceil() as usize;
        // On paper there is no shadow
        let shadow = pad == 0 && !matches!(font, Font::Ink | Font::InkSmall | Font::InkTitle);
        let list = LETTERS
            .chars()
            .map(|c| {
                // Alpha, size, place and way to the next letter
                let of_game = game.and_then(|g| {
                    let (x, y, w, h) = g.at[code(c)?];
                    let k = size * g.size() / g.cap;
                    let i = g.image.cut(x.round() as usize, y.round() as usize, w.round() as usize, h.round() as usize);
                    // Some fonts lack letters: their place is empty
                    if c != ' ' && !i.p.iter().any(|p| p[3] > 100) {
                        return None;
                    }
                    let (nw, nh) = ((i.w as f32 * k).round().max(1.0) as usize, (i.h as f32 * k).round().max(1.0) as usize);
                    let i = i.sized(nw, nh);
                    // The shadow of the letters is dark, the letters are light
                    let light = |p: &[u8; 4]| (p[0].max(p[1]) as u32 * 5 / 4).min(255);
                    let bits: Vec<u8> = i.p.iter().map(|p| (p[3] as u32 * light(p) / 255) as u8).collect();
                    let whole = shadow.then(|| Image { w: nw, h: nh, p: i.p.iter().map(|p| [light(p) as u8, light(p) as u8, light(p) as u8, p[3]]).collect() });
                    // As far apart as in the game
                    Some((bits, whole, nw, nh, 0.0, -(g.base * k).round(), g.wide[code(c)?] * k))
                });
                let (bits, whole, w, h, x, y, advance) = of_game.unwrap_or_else(|| {
                    let (m, bits) = face.rasterize(c, size);
                    (bits, None, m.width, m.height, m.xmin as f32, -(m.ymin as f32 + m.height as f32), m.advance_width)
                });
                let glyph = Glyph { sprite: Sprite::default(), x: x - pad as f32, y: y - pad as f32, advance };
                if w == 0 || c == ' ' {
                    return glyph;
                }
                let sprite = if let Some(i) = whole {
                    self.put(&i)
                } else if pad == 0 {
                    self.alpha(w, h, &bits)
                } else {
                    self.alpha(w + 2 * pad, h + 2 * pad, &grown(&bits, w, h, pad, edge))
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
        // Without the empty edge
        self.alpha(n as usize, n as usize, &alpha).part(1.0, 1.0, size, size)
    }

    fn alpha(&mut self, w: usize, h: usize, bits: &[u8]) -> Sprite {
        self.put(&Image { w, h, p: bits.iter().map(|&a| [255, 255, 255, a]).collect() })
    }

    /// Every picture begins at a multiple of four, because colors are packed in blocks of that size.
    /// It goes where it lies highest: `sky` has the height that is used in each column of four pixels.
    fn put(&mut self, i: &Image) -> Sprite {
        let (w, h) = ((i.w + 2).div_ceil(4), (i.h + 2).div_ceil(4));
        let n = self.sky.len();
        let mut best = (usize::MAX, 0);
        for x in 0..(n + 1).saturating_sub(w) {
            let y = *self.sky[x..x + w].iter().max().unwrap();
            if y < best.0 {
                best = (y, x);
            }
        }
        let (y, x) = best;
        if y == usize::MAX || y + h > n {
            self.full = true;
            return Sprite::default();
        }
        self.sky[x..x + w].fill(y + h);
        let (x, y, size) = (x * 4, y * 4, self.pixels.w);
        for r in 0..i.h {
            let at = (y + r) * size + x;
            self.pixels.p[at..at + i.w].copy_from_slice(&i.p[r * i.w..(r + 1) * i.w]);
        }
        let t = 1.0 / size as f32;
        Sprite { u0: x as f32 * t, v0: y as f32 * t, u1: (x + i.w) as f32 * t, v1: (y + i.h) as f32 * t, w: i.w as f32, h: i.h as f32 }
    }

    /// Pixels of the screen for one pixel of a line that was cut out of LOG_BACK.
    pub fn look_scale(&self, s: Sprite) -> f32 {
        let (_, _, w, h) = if s.w > s.h { self.look.across } else { self.look.down };
        self.look.scale * self.scale * w.max(h) / s.w.max(s.h)
    }

    /// Length of the ornament at the beginning of the line across, in its pixels.
    pub fn ornament(&self) -> f32 {
        self.look.start * self.across.w / self.look.across.2
    }

    /// The frame of the game around a rectangle, with what is inside. Gives the free room.
    pub fn framing(&self) -> (f32, f32, bool) {
        (self.look.corner * self.frame.w / 512.0, self.look.scale * self.scale * 512.0 / self.frame.w.max(1.0), self.look.tiled)
    }

    /// What the small frame covers inside, on the screen.
    pub fn small_band(&self) -> f32 {
        if self.frame.w < 1.0 {
            1.0
        } else {
            (self.look.band * self.look.scale * self.look.small * self.scale).round()
        }
    }

    pub fn small(&self) -> f32 {
        self.look.small
    }

    /// Ends of a button in its pixels, and the edge of the paper.
    pub fn ends(&self) -> (f32, f32) {
        (self.look.button, self.look.paper)
    }

    /// The atlas as DXT3: colors in blocks and alpha in 16 steps. The engine takes no DXT5, and without packing it would need four times the memory.
    pub fn dxt3(&self) -> Vec<u8> {
        let size = self.pixels.w;
        let mut out = vec![0u8; size * size];
        for (n, o) in out.chunks_exact_mut(16).enumerate() {
            let (bx, by) = (n % (size / 4) * 4, n / (size / 4) * 4);
            let mut p = [[0u8; 4]; 16];
            for y in 0..4 {
                let at = (by + y) * size + bx;
                p[y * 4..y * 4 + 4].copy_from_slice(&self.pixels.p[at..at + 4]);
            }
            for (i, c) in p.iter().enumerate() {
                o[i / 2] |= (((c[3] as u32 * 15 + 127) / 255) as u8) << (4 * (i % 2));
            }
            o[8..].copy_from_slice(&color_block(&p));
        }
        out
    }
}

/// Two colors at the ends of the longest way through all sixteen, and two in between.
fn color_block(p: &[[u8; 4]; 16]) -> [u8; 8] {
    let seen: Vec<[f32; 3]> = p.iter().filter(|c| c[3] > 0).map(|c| [c[0] as f32, c[1] as f32, c[2] as f32]).collect();
    let Some(first) = seen.first() else { return [255, 255, 255, 255, 0, 0, 0, 0] };
    if seen.iter().all(|c| c == first) {
        let c = pack(*first).to_le_bytes();
        return [c[0], c[1], c[0], c[1], 0, 0, 0, 0];
    }
    let mut mean = [0.0f32; 3];
    seen.iter().for_each(|c| (0..3).for_each(|i| mean[i] += c[i] / seen.len() as f32));
    let mut axis = [1.0f32, 1.0, 1.0];
    for _ in 0..4 {
        let mut next = [0.0f32; 3];
        for c in &seen {
            let d: f32 = (0..3).map(|i| (c[i] - mean[i]) * axis[i]).sum();
            (0..3).for_each(|i| next[i] += d * (c[i] - mean[i]));
        }
        let l = next.iter().map(|x| x * x).sum::<f32>().sqrt();
        if l < 1e-3 {
            break;
        }
        axis = next.map(|x| x / l);
    }
    let along = |c: &[f32; 3]| (0..3).map(|i| (c[i] - mean[i]) * axis[i]).sum::<f32>();
    let (lo, hi) = seen.iter().map(along).fold((f32::MAX, f32::MIN), |a, d| (a.0.min(d), a.1.max(d)));
    let at = |d: f32| pack([0, 1, 2].map(|i| mean[i] + axis[i] * d));
    let (a, b) = (at(hi), at(lo));
    let mut bits = 0u32;
    for (i, c) in p.iter().enumerate() {
        let t = if hi > lo { (hi - along(&[c[0] as f32, c[1] as f32, c[2] as f32])) / (hi - lo) } else { 0.0 };
        // 0 = the first, 1 = the second, 2 and 3 in between
        bits |= [0u32, 2, 3, 1][(t * 3.0).round().clamp(0.0, 3.0) as usize] << (2 * i);
    }
    let (a, b, c) = (a.to_le_bytes(), b.to_le_bytes(), bits.to_le_bytes());
    [a[0], a[1], b[0], b[1], c[0], c[1], c[2], c[3]]
}

fn pack(c: [f32; 3]) -> u16 {
    let k = |x: f32, n: f32| (x.clamp(0.0, 255.0) * n / 255.0).round() as u16;
    k(c[0], 31.0) << 11 | k(c[1], 63.0) << 5 | k(c[2], 31.0)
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
