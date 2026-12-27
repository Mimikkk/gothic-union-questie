//! The window: tabs on the left, the web, the grid or the journal in the middle, a page on the right.
//! This file has what the player does and the parts around the views. The views are in `views.rs`, the page in `page.rs`.
use crate::atlas::*;
use crate::draw::*;
use crate::game::*;
use std::collections::HashMap;

pub const STATES: [State; 5] = [State::Active, State::Done, State::Failed, State::Closed, State::Unknown];

static COLORS: std::sync::OnceLock<Colors> = std::sync::OnceLock::new();

/// The colors of this game. They stay the same until it ends.
pub fn pal() -> &'static Colors {
    COLORS.get().expect("colors")
}

pub fn set_colors(c: Colors) {
    let _ = COLORS.set(c);
}

/// Dark edges and shadows
pub const NIGHT: Color = rgb(0x0b0907);

/// Color of a state, in the web and on paper.
pub fn state_color(c: &Colors, s: State) -> Color {
    match s {
        State::Active => c.active,
        State::Done => c.done,
        State::Failed => c.failed,
        State::Closed => c.closed,
        State::Unknown => c.weak,
    }
}

pub fn color(s: State) -> Color {
    state_color(pal(), s)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    Close,
    Tab,
    Enter,
    Up,
    Down,
    Left,
    Right,
    Back,
    In,
    Out,
    View(u8),
}

#[derive(Default, Clone)]
pub struct Input {
    pub x: f32,
    pub y: f32,
    pub down: bool,
    pub wheel: f32,
    pub keys: Vec<Key>,
    pub text: String,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    View(u8),
    Quest(usize),
    Note(usize),
    /// The place of this quest, which is not known itself
    Place(usize),
    Filter(usize),
    Spoil(u8),
    Yes,
    No,
    Recap,
    Search,
    Clear,
    Track,
    Reveal,
    Link,
    Unlink(usize),
    InWeb,
    Zoom(bool),
    Whole,
    Hero(usize),
    More(usize),
    Heroes,
    Rename,
    Nothing,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Chosen {
    Nothing,
    Quest(usize),
    Note(usize),
    /// The place of this quest, which is not known itself
    Place(usize),
}

/// Where the web is looked at: middle, and pixels for one unit.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

struct Press {
    x: f32,
    y: f32,
    moved: bool,
    web: bool,
    act: Option<Act>,
}

/// Parts that can be scrolled
pub const GRID: u8 = 1;
pub const JOURNAL: u8 = 2;
pub const SHEET: u8 = 3;

pub struct Ui {
    pub polish: bool,
    pub view: u8,
    pub spoilers: u8,
    pub chosen: Chosen,
    pub recap: bool,
    pub look: Option<Look>,
    pub goal: Option<Look>,
    /// Show this quest in the middle
    pub center: Option<usize>,
    pub scroll: HashMap<u8, f32>,
    pub off: [bool; 5],
    pub find: String,
    pub searching: bool,
    /// The new name of the hero that is shown, while it is typed
    pub naming: Option<String>,
    pub ask: bool,
    asked: bool,
    heroes: bool,
    pub linking: Option<usize>,
    press: Option<Press>,
    was_down: bool,
    pub hot: Vec<(Rect, Act)>,
    pub areas: Vec<(Rect, u8, f32)>,
    web: Rect,
    /// Seconds since the start, for things that move
    pub time: f32,
    /// Message: title, text, seconds left
    toast: Option<(String, String, f32)>,
    /// Places and numbers that were announced
    announced: Vec<(String, usize)>,
    /// Opening shows the quest of the last message for some seconds
    pub recent: Option<(usize, f32)>,
    pub close: bool,
    pub written: Option<std::rc::Rc<std::cell::RefCell<Vec<String>>>>,
}

impl Ui {
    pub fn new(polish: bool, view: u8, spoilers: u8) -> Ui {
        Ui {
            polish,
            view: view.min(2),
            // Everything only after a question
            spoilers: spoilers.min(1),
            chosen: Chosen::Nothing,
            recap: false,
            look: None,
            goal: None,
            center: None,
            scroll: HashMap::new(),
            off: [false; 5],
            find: String::new(),
            searching: false,
            naming: None,
            ask: false,
            asked: false,
            heroes: false,
            linking: None,
            press: None,
            was_down: true,
            hot: vec![],
            areas: vec![],
            web: Rect::default(),
            time: 0.0,
            toast: None,
            announced: vec![],
            recent: None,
            close: false,
            written: None,
        }
    }

    pub fn t(&self, polish: &'static str, english: &'static str) -> &'static str {
        if self.polish {
            polish
        } else {
            english
        }
    }

    pub fn state_name(&self, s: State) -> &'static str {
        match s {
            State::Active => self.t("W toku", "In progress"),
            State::Done => self.t("Ukończone", "Done"),
            State::Failed => self.t("Nieudane", "Failed"),
            State::Closed => self.t("Zamknięte", "Closed"),
            State::Unknown => self.t("Nieznane", "Unknown"),
        }
    }

    /// Another hero or another game: what was chosen means something else now.
    pub fn reset(&mut self) {
        self.chosen = Chosen::Nothing;
        self.look = None;
        self.goal = None;
        self.linking = None;
        self.drop_toast();
        self.recent = None;
        self.recap = false;
    }

    pub fn open(&mut self, g: &Game) {
        self.close = false;
        self.was_down = true;
        self.press = None;
        self.searching = false;
        self.naming = None;
        self.heroes = false;
        self.toast = None;
        if let Some((q, _)) = self.recent {
            self.chosen = Chosen::Quest(q);
            self.recap = false;
            self.center = Some(q);
        }
        let there = |id: usize| g.quests(self.spoilers).iter().any(|q| q.id == id);
        if matches!(self.chosen, Chosen::Quest(id) if !there(id)) {
            self.chosen = Chosen::Nothing;
        }
        if self.chosen == Chosen::Nothing {
            // The quest with the newest thought
            let list = g.quests(0);
            if let Some(q) = list.iter().filter(|q| q.state == State::Active).max_by_key(|q| q.last) {
                self.chosen = Chosen::Quest(q.id);
            }
        }
    }

    /// A message about a place that nobody could see, because of a talk or a load, comes again.
    fn drop_toast(&mut self) {
        if let Some((title, _, _)) = self.toast.take() {
            if self.announced.last().is_some_and(|a| a.0 == title) {
                self.announced.pop();
            }
        }
    }

    /// Somebody else has not seen any message yet.
    pub fn other_hero(&mut self) {
        self.reset();
        self.announced.clear();
    }

    /// The hero has come to a place where something can begin.
    pub fn arrive(&mut self, g: &Game) {
        let Some(h) = g.hints(self.spoilers).into_iter().find(|h| h.place == g.here && !h.place.is_empty()) else { return };
        let mark = (h.place.clone(), h.quests.len());
        if self.announced.contains(&mark) || self.toast.is_some() {
            return;
        }
        self.announced.push(mark);
        let text = format!("{} {}", self.t("Możesz tu zacząć", "Here you can begin"), many(self.polish, h.quests.len()));
        self.toast = Some((h.place, text, 6.0));
    }

    pub fn news(&mut self, quest: usize, title: String, text: String) {
        self.recent = Some((quest, 10.0));
        self.toast = Some((title, text, 6.0));
    }

    // ------------------------------------------------------------------ input

    fn act(&mut self, a: Act, g: &mut Game) {
        match a {
            Act::View(v) => {
                self.view = v;
                g.all.view = v;
            }
            Act::Quest(q) => {
                if let Some(from) = self.linking.take().filter(|&f| f != q) {
                    let pair = (g.web.quests[from].title.clone(), g.web.quests[q].title.clone());
                    let list = &mut g.me_mut().threads;
                    if !list.iter().any(|t| *t == pair || (t.1 == pair.0 && t.0 == pair.1)) {
                        list.push(pair);
                    }
                    return;
                }
                self.chosen = Chosen::Quest(q);
                self.recap = false;
                self.scroll.insert(SHEET, 0.0);
            }
            Act::Note(n) => {
                self.chosen = Chosen::Note(n);
                self.recap = false;
                self.scroll.insert(SHEET, 0.0);
            }
            Act::Place(q) => {
                self.chosen = Chosen::Place(q);
                self.recap = false;
                self.scroll.insert(SHEET, 0.0);
            }
            Act::More(q) => {
                let title = g.web.quests[q].title.clone();
                let told = g.me_mut().told.entry(title.clone()).or_insert(0);
                *told += 1;
                if *told >= 3 {
                    g.me_mut().revealed.push(title);
                    self.chosen = Chosen::Quest(q);
                }
            }
            Act::Filter(i) => self.off[i] = !self.off[i],
            Act::Spoil(2) if !self.asked => self.ask = true,
            Act::Spoil(n) => {
                self.spoilers = n;
                g.all.spoilers = n;
                self.look = None;
            }
            Act::Yes => {
                self.asked = true;
                self.ask = false;
                self.spoilers = 2;
                self.look = None;
            }
            Act::No => self.ask = false,
            Act::Recap => {
                self.recap = !self.recap;
                self.scroll.insert(SHEET, 0.0);
            }
            Act::Search => self.searching = true,
            Act::Clear => self.find.clear(),
            Act::Track => {
                if let (Chosen::Quest(q), None) = (self.chosen, g.peek) {
                    let title = g.web.quests[q].title.clone();
                    let running = g.quests(0).iter().any(|x| x.id == q && x.state == State::Active);
                    let t = &mut g.me_mut().tracked;
                    *t = Some(title).filter(|n| running && t.as_ref() != Some(n));
                }
            }
            Act::Reveal => {
                if let Chosen::Quest(q) = self.chosen {
                    let title = g.web.quests[q].title.clone();
                    g.me_mut().revealed.push(title);
                }
            }
            Act::Link => {
                self.linking = match (self.linking, self.chosen) {
                    (None, Chosen::Quest(q)) => Some(q),
                    _ => None,
                };
                if self.linking.is_some() {
                    self.view = 0;
                }
            }
            Act::Unlink(q) => {
                if let Chosen::Quest(c) = self.chosen {
                    let (a, b) = (g.web.quests[c].title.clone(), g.web.quests[q].title.clone());
                    g.me_mut().threads.retain(|t| !(t.0 == a && t.1 == b || t.0 == b && t.1 == a));
                }
            }
            Act::InWeb => {
                self.view = 0;
                if let Chosen::Quest(q) = self.chosen {
                    self.center = Some(q);
                }
            }
            Act::Zoom(more) => self.zoom(if more { 1.35 } else { 1.0 / 1.35 }, None),
            Act::Whole => {
                self.look = None;
                self.goal = None;
            }
            Act::Heroes => self.heroes = !self.heroes,
            Act::Rename => {
                self.searching = false;
                self.naming = Some(g.me().name.clone());
            }
            Act::Hero(h) => {
                self.naming = None;
                self.heroes = false;
                g.look_at(h);
                self.chosen = Chosen::Nothing;
                self.look = None;
                self.goal = None;
            }
            Act::Nothing => {}
        }
    }

    /// Bigger or smaller, around a point of the screen.
    fn zoom(&mut self, k: f32, at: Option<(f32, f32)>) {
        let Some(l) = self.goal.or(self.look) else { return };
        let r = self.web;
        let (mx, my) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
        let (px, py) = at.unwrap_or((mx, my));
        let s = r.h / 850.0;
        let z = (l.z * k).clamp(0.12 * s, 1.7 * s);
        let (wx, wy) = (l.x + (px - mx) / l.z, l.y + (py - my) / l.z);
        self.goal = Some(Look { x: wx - (px - mx) / z, y: wy - (py - my) / z, z });
    }

    fn input(&mut self, i: &Input, g: &mut Game) {
        let pressed = i.down && !self.was_down;
        let released = !i.down && self.was_down;
        self.was_down = i.down;
        let hit = |hot: &[(Rect, Act)]| hot.iter().rev().find(|h| h.0.has(i.x, i.y)).map(|h| h.1);
        if pressed {
            let act = hit(&self.hot);
            let web = self.view == 0 && self.web.has(i.x, i.y) && matches!(act, None | Some(Act::Quest(_)));
            self.press = Some(Press { x: i.x, y: i.y, moved: false, web, act });
            if act != Some(Act::Search) {
                self.searching = false;
            }
            if !matches!(act, Some(Act::Heroes | Act::Hero(_) | Act::Rename)) {
                self.naming = None;
                self.heroes = false;
            }
        }
        if let Some(p) = &mut self.press {
            let (dx, dy) = (i.x - p.x, i.y - p.y);
            p.moved |= dx.abs() + dy.abs() > 6.0;
            if p.moved && p.web && i.down {
                (p.x, p.y) = (i.x, i.y);
                if let Some(l) = &mut self.look {
                    l.x -= dx / l.z;
                    l.y -= dy / l.z;
                    self.goal = None;
                }
            }
        }
        if released {
            if let Some(p) = self.press.take().filter(|p| !(p.moved && p.web)) {
                if let Some(a) = p.act.filter(|a| hit(&self.hot) == Some(*a)) {
                    self.act(a, g);
                }
            }
        }
        if i.wheel != 0.0 && !self.ask {
            if self.view == 0 && self.web.has(i.x, i.y) {
                self.zoom(1.18f32.powf(i.wheel), Some((i.x, i.y)));
            } else if let Some(a) = self.areas.iter().rev().find(|a| a.0.has(i.x, i.y)) {
                let v = self.scroll.entry(a.1).or_insert(0.0);
                *v = (*v - i.wheel * a.0.h * 0.12).clamp(0.0, a.2);
            }
        }
        if let Some(n) = &mut self.naming {
            n.extend(i.text.chars().filter(|c| !c.is_control()));
            *n = n.chars().take(24).collect();
        } else if self.searching {
            self.find.extend(i.text.chars().filter(|c| !c.is_control()));
        }
        for &k in &i.keys {
            match k {
                Key::Close if self.ask => self.ask = false,
                Key::Close if self.naming.is_some() => self.naming = None,
                Key::Back if self.naming.is_some() => {
                    self.naming.as_mut().map(String::pop);
                }
                Key::Enter if self.naming.is_some() => {
                    let name = self.naming.take().unwrap_or_default();
                    g.rename(name.trim());
                }
                _ if self.naming.is_some() => {}
                Key::Close if self.linking.is_some() => self.linking = None,
                Key::Close if self.searching => {
                    self.searching = false;
                    self.find.clear();
                }
                Key::Close => self.close = true,
                Key::Back if self.searching => {
                    self.find.pop();
                }
                Key::Enter if self.ask => self.act(Act::Yes, g),
                Key::Enter if self.searching => self.searching = false,
                Key::Enter => self.act(Act::Track, g),
                Key::View(_) | Key::In | Key::Out if self.searching => {}
                Key::View(v) => self.act(Act::View(v), g),
                Key::Tab => self.act(Act::View((self.view + 1) % 3), g),
                Key::In => self.zoom(1.35, None),
                Key::Out => self.zoom(1.0 / 1.35, None),
                Key::Up | Key::Down | Key::Left | Key::Right => self.step(k, g),
                Key::Back => {}
            }
        }
    }

    /// The next quest in a direction.
    fn step(&mut self, k: Key, g: &Game) {
        let list = self.filtered(g);
        let Some(first) = list.first() else { return };
        let Chosen::Quest(now) = self.chosen else {
            self.chosen = Chosen::Quest(first.id);
            return;
        };
        let next = if self.view == 0 {
            let from = &g.web.quests[now];
            let far = |q: &Seen| {
                let (dx, dy) = (q.quest.x - from.x, q.quest.y - from.y);
                let (along, side) = match k {
                    Key::Left => (-dx, dy),
                    Key::Right => (dx, dy),
                    Key::Up => (-dy, dx),
                    _ => (dy, dx),
                };
                (along > 20.0).then_some(along + 2.0 * side.abs())
            };
            list.iter().filter_map(|q| Some((far(q)?, q.id))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1)
        } else {
            let order = ordered(&list);
            let at = order.iter().position(|&i| i == now).unwrap_or(0);
            let to = if matches!(k, Key::Up | Key::Left) { at.checked_sub(1) } else { Some(at + 1) };
            to.and_then(|t| order.get(t)).copied()
        };
        if let Some(n) = next {
            self.chosen = Chosen::Quest(n);
            self.recap = false;
            self.center = Some(n);
            self.scroll.insert(SHEET, 0.0);
        }
    }

    /// The quests that all views show.
    pub fn filtered<'a>(&self, g: &'a Game) -> Vec<Seen<'a>> {
        let find = self.find.to_lowercase();
        let mut l = g.quests(self.spoilers);
        l.retain(|q| {
            let on = !self.off[STATES.iter().position(|s| *s == q.state).unwrap()];
            on && (find.is_empty() || q.quest.title.to_lowercase().contains(&find) || q.thoughts.iter().any(|t| t.text.to_lowercase().contains(&find)))
        });
        l
    }

    // ------------------------------------------------------------------ picture

    #[allow(clippy::too_many_arguments)]
    pub fn frame(&mut self, g: &mut Game, atlas: &Atlas, w: f32, h: f32, dt: f32, i: &Input, out: Vec<Vertex>) -> Vec<Vertex> {
        self.time += dt;
        self.input(i, g);
        let s = atlas.scale;
        let screen = Rect::new(0.0, 0.0, w, h);
        let written = std::mem::take(&mut self.written);
        let mut d = Draw { atlas, out, clip: screen, written: written.as_deref() };
        self.hot.clear();
        self.areas.clear();

        // The frame of the game, and what is inside of it
        d.rect(screen, pal().night);
        let outer = screen.inset((h * 0.018).round());
        let (corner, scale, tiled) = atlas.framing();
        let band = (atlas.look.band * atlas.look.scale * s).round();
        let all = outer.inset(band);
        d.rect(outer.inset(band * 0.6), if atlas.frame.w < 1.0 { rgb(0x17150f) } else { pal().ground });
        d.slices(outer, atlas.frame, corner, scale, tiled, rgb(0xffffff));

        let tabs = Rect::new(all.x, all.y, (212.0 * s).round(), all.h);
        let page_w = (400.0 * s).round();
        let head = Rect::new(tabs.right(), all.y, all.w - tabs.w, (62.0 * s).round());
        let gap = (5.0 * s).round();
        let main = Rect::new(tabs.right() + gap, head.bottom() + gap, all.w - tabs.w - page_w - gap, all.h - head.h - gap);
        let page = Rect::new(main.right(), head.bottom() + gap, page_w, main.h);
        self.web = main;

        let list = self.filtered(g);
        match self.view {
            0 => self.draw_web(&mut d, g, &list, main, dt, i),
            1 => self.draw_grid(&mut d, g, &list, main, i),
            _ => self.draw_journal(&mut d, g, &list, main, i),
        }
        d.clip = screen;
        d.down(tabs.right(), all.y, all.h);
        d.across(tabs.right() + 2.0, head.bottom(), head.w - 4.0, false);
        self.draw_page(&mut d, g, page, i);
        self.draw_tabs(&mut d, g, tabs, i);
        self.draw_head(&mut d, g, head, i);
        if self.ask {
            self.draw_question(&mut d, screen, i);
        }
        d.clip = screen;
        self.draw_cursor(&mut d, i);
        d.out
    }

    fn draw_cursor(&self, d: &mut Draw, i: &Input) {
        let s = d.atlas.scale;
        let p = [(0.0, 0.0), (0.0, 21.0), (5.2, 16.2), (14.5, 14.6)].map(|p: (f32, f32)| (i.x + p.0 * s, i.y + p.1 * s));
        for (w, c) in [(5.0, rgb(0)), (1.8, pal().text)] {
            // Filled by lines from the tip
            for k in 0..=10 {
                let t = k as f32 / 10.0;
                let (a, b, u) = if t < 0.5 { (p[1], p[2], t * 2.0) } else { (p[2], p[3], t * 2.0 - 1.0) };
                d.line(p[0], (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u), w * s, c);
            }
        }
    }

    pub fn over(&self, r: Rect, i: &Input) -> bool {
        r.has(i.x, i.y) && !self.ask
    }

    /// A button of the game. Gives its right end.
    #[allow(clippy::too_many_arguments)]
    pub fn button(&mut self, d: &mut Draw, x: f32, y: f32, text: &str, on: bool, act: Act, i: &Input) -> f32 {
        let s = d.atlas.scale;
        let r = Rect::new(x.round(), y.round(), self.button_width(d, text), (34.0 * s).round());
        self.plate(d, r, text, on, self.over(r, i));
        self.hot.push((r.and(d.clip), act));
        r.right()
    }

    pub fn button_width(&self, d: &Draw, text: &str) -> f32 {
        let s = d.atlas.scale;
        (d.width(Font::Text, text) + 14.0 * s + 2.0 * self.button_end(d, 34.0 * s).max(8.0 * s)).max(38.0 * s).round()
    }

    /// Width of the end of a button on the screen.
    fn button_end(&self, d: &Draw, height: f32) -> f32 {
        let b = d.atlas.button;
        if b.w > 0.0 { d.atlas.ends().0 * b.w / 128.0 * height / b.h } else { 0.0 }
    }

    fn plate(&self, d: &mut Draw, r: Rect, text: &str, on: bool, hover: bool) {
        let s = d.atlas.scale;
        let b = d.atlas.button;
        d.rect(r.inset(2.0 * s), rgb(0x0e0d0c));
        if b.w > 0.0 {
            // Only the ends keep their form
            let (end, _) = d.atlas.ends();
            let end = end * b.w / 128.0;
            let e = (end * r.h / b.h).min(r.w / 2.0).round();
            let c = if on || hover { rgb(0xffffff) } else { rgb(0xb8b4ac) };
            d.picture(Rect::new(r.x, r.y, e, r.h), b.part(0.0, 0.0, end, b.h), c);
            d.picture(Rect::new(r.x + e, r.y, r.w - 2.0 * e, r.h), b.part(end, 0.0, b.w - 2.0 * end, b.h), c);
            d.picture(Rect::new(r.right() - e, r.y, e, r.h), b.part(b.w - end, 0.0, end, b.h), c);
        } else {
            d.frame(r, 1.0, pal().metal);
        }
        if on {
            d.light(r.inset(3.0 * s), faded(pal().active, 0.42));
        }
        let c = match (on, hover) {
            (true, _) => rgb(0xffffff),
            (_, true) => pal().active,
            _ => pal().text,
        };
        let w = d.width(Font::Text, text);
        d.text(r.x + (r.w - w) / 2.0, r.y + r.h / 2.0 + 6.0 * s, Font::Text, c, text);
    }

    fn draw_tabs(&mut self, d: &mut Draw, g: &Game, r: Rect, i: &Input) {
        let s = d.atlas.scale;
        d.clip = r;
        self.hot.push((r, Act::Nothing));
        let mid = r.x + r.w / 2.0;
        let center = |d: &mut Draw, y: f32, font: Font, c: Color, text: &str| {
            let w = d.width(font, text);
            d.text(mid - w / 2.0, y, font, c, text);
        };
        let mut y = r.y + 58.0 * s;
        center(d, y, Font::Name, pal().text, "Questie");
        y += 28.0 * s;
        let now = g.now;
        center(d, y, Font::Small, pal().weak, &format!("{} {}", self.t("Rozdział", "Chapter"), g.chapter()));
        if g.peek.is_none() {
            y += 20.0 * s;
            center(d, y, Font::Small, pal().weak, &format!("{} {}, {}:{:02}", self.t("Dzień", "Day"), now.day + 1, now.hour, now.minute));
        }
        y += 26.0 * s;
        let white = rgb(0xffffff);
        let names = [self.t("Sieć", "Web"), self.t("Siatka", "Grid"), self.t("Dziennik", "Journal")];
        for (v, name) in names.iter().enumerate() {
            let t = Rect::new(r.x, y.round(), r.w, (46.0 * s).round());
            let on = self.view == v as u8;
            let hover = self.over(t, i);
            if on || hover {
                d.light(t, if on { faded(pal().active, 0.3) } else { pal().hover });
            }
            d.across(r.x, t.y, r.w - 2.0, true);
            center(d, t.y + 30.0 * s, Font::Tab, if on { white } else if hover { pal().text } else { pal().weak }, name);
            self.hot.push((t, Act::View(v as u8)));
            y += t.h;
        }
        d.across(r.x, y.round(), r.w - 2.0, true);

        y += 30.0 * s;
        let all = g.quests(self.spoilers);
        for (k, state) in STATES.iter().enumerate() {
            let n = all.iter().filter(|q| q.state == *state).count();
            if n == 0 {
                continue;
            }
            let t = Rect::new(r.x, y.round(), r.w, (31.0 * s).round());
            let on = !self.off[k];
            if self.over(t, i) {
                d.light(t, pal().hover);
            }
            let fade = if on { 1.0 } else { 0.4 };
            let dot = if *state == State::Unknown { d.atlas.dot_open } else { d.atlas.dot };
            d.centered(t.x + 26.0 * s, t.y + t.h / 2.0, dot, 1.0, faded(color(*state), fade));
            let x0 = t.x + 42.0 * s;
            let x1 = d.text(x0, t.y + 21.0 * s, Font::Text, faded(pal().text, fade), self.state_name(*state));
            if !on {
                d.rect(Rect::new(x0, (t.y + 15.5 * s).round(), x1 - x0, 1.0), pal().weak);
            }
            let text = n.to_string();
            let w = d.width(Font::Text, &text);
            d.text(t.right() - 20.0 * s - w, t.y + 21.0 * s, Font::Text, faded(pal().weak, fade), &text);
            self.hot.push((t, Act::Filter(k)));
            y += t.h;
        }
        let help = [self.t("Strzałki: następne", "Arrows: next"), self.t("Enter: śledź", "Enter: track"), self.t("Tab: widok", "Tab: view"), self.t("Esc: zamknij", "Esc: close")];
        let mut y = r.bottom() - 34.0 * s - 21.0 * s * (help.len() - 1) as f32;
        for l in help {
            center(d, y, Font::Small, faded(pal().weak, 0.75), l);
            y += 21.0 * s;
        }
    }

    /// What a hero is called: the side and a number, or the name that the player has given.
    fn hero_name(&self, g: &Game, h: usize) -> String {
        let x = &g.all.heroes[h];
        if !x.name.is_empty() {
            return x.name.clone();
        }
        let side = g.web.sides.iter().find(|s| s.1.contains(&x.guild)).map(|s| capital(&s.0));
        format!("{} {}", side.unwrap_or_else(|| self.t("Bez frakcji", "No faction").into()), h + 1)
    }

    fn draw_head(&mut self, d: &mut Draw, g: &Game, r: Rect, i: &Input) {
        let s = d.atlas.scale;
        d.clip = Rect::new(r.x, r.y, r.w, r.h * 12.0);
        self.hot.push((r, Act::Nothing));
        let y = (r.y + 14.0 * s).round();
        let h = (34.0 * s).round();

        // Search
        let f = Rect::new((r.x + 24.0 * s).round(), y, (216.0 * s).round(), h);
        d.rect(f, 0xB0_000000);
        d.frame(f, 1.0, if self.searching { pal().active } else { pal().metal });
        let base = y + h / 2.0 + 6.0 * s;
        if self.find.is_empty() && !self.searching {
            d.text(f.x + 12.0 * s, base, Font::Text, faded(pal().weak, 0.7), self.t("Szukaj", "Search"));
        } else {
            let old = d.clip;
            d.clip = f.inset(4.0 * s);
            let over = (d.width(Font::Text, &self.find) - f.w + 30.0 * s).max(0.0);
            let end = d.text(f.x + 12.0 * s - over, base, Font::Text, pal().text, &self.find);
            if self.searching && self.time.fract() < 0.6 {
                d.rect(Rect::new(end + 1.0, y + 8.0 * s, s.max(1.0), h - 16.0 * s), pal().text);
            }
            d.clip = old;
        }
        self.hot.push((f, Act::Search));
        let mut x = f.right() + 10.0 * s;
        if !self.find.is_empty() {
            x = self.button(d, x, y, "x", false, Act::Clear, i) + 10.0 * s;
        }

        // Spoilers, from the right
        let names = [self.t("Brak", "None"), self.t("Podpowiedzi", "Hints"), self.t("Pełne", "Full")];
        let widths: Vec<f32> = names.iter().map(|n| self.button_width(d, n)).collect();
        let mut sx = (r.right() - 26.0 * s - widths.iter().sum::<f32>()).round();
        let label = self.t("Spoilery:", "Spoilers:");
        let w = d.width(Font::Text, label);
        d.text(sx - 12.0 * s - w, base, Font::Text, pal().weak, label);
        for (k, n) in names.iter().enumerate() {
            sx = self.button(d, sx, y, n, self.spoilers == k as u8, Act::Spoil(k as u8), i);
        }

        // Heroes
        let names: Vec<String> = (0..g.all.heroes.len()).map(|h| self.hero_name(g, h)).collect();
        let current = g.peek.unwrap_or(g.hero);
        let from = x;
        if !names.is_empty() {
            x = self.button(d, x, y, &names[current], self.heroes, Act::Heroes, i) + 10.0 * s;
        }
        self.button(d, x, y, self.t("Na czym skończyłem?", "Where was I?"), self.recap, Act::Recap, i);
        if !self.heroes {
            return;
        }
        let w = (names.iter().map(|n| d.width(Font::Text, n)).fold(0.0, f32::max) + 190.0 * s).round();
        let row = (34.0 * s).round();
        let list = Rect::new(from, y + h + 4.0 * s, w, row * (names.len() + 1) as f32 + 2.0);
        self.hot.push((list, Act::Nothing));
        d.rect(list, rgb(0x100f0e));
        d.frame(list, 1.0, pal().metal);
        for (k, n) in names.iter().enumerate() {
            let t = Rect::new(list.x + 1.0, list.y + 1.0 + row * k as f32, w - 2.0, row);
            if self.over(t, i) {
                d.light(t, pal().raised);
            }
            d.text(t.x + 12.0 * s, t.y + 23.0 * s, Font::Text, if k == current { pal().active } else { pal().text }, n);
            let x = &g.all.heroes[k];
            let note = if k == g.hero { self.t("ta gra", "this game").to_string() } else { format!("{} {}, {} {}", self.t("rozdz.", "ch."), x.chapter.max(1), self.t("dzień", "day"), x.day + 1) };
            let nw = d.width(Font::Small, &note);
            d.text(t.right() - 12.0 * s - nw, t.y + 23.0 * s, Font::Small, pal().weak, &note);
            self.hot.push((t, Act::Hero(k)));
        }
        // The last line: another name for the one who is shown
        let t = Rect::new(list.x + 1.0, list.y + 1.0 + row * names.len() as f32, w - 2.0, row);
        if self.over(t, i) || self.naming.is_some() {
            d.light(t, pal().raised);
        }
        let base = t.y + 23.0 * s;
        match &self.naming {
            Some(n) => {
                let end = d.text(t.x + 12.0 * s, base, Font::Text, pal().active, n);
                if self.time.fract() < 0.6 {
                    d.rect(Rect::new(end + 1.0, t.y + 8.0 * s, s.max(1.0), row - 16.0 * s), pal().text);
                }
            }
            None => {
                d.text(t.x + 12.0 * s, base, Font::Text, pal().weak, self.t("Zmień nazwę", "Rename"));
            }
        }
        self.hot.push((t, Act::Rename));
    }

    fn draw_question(&mut self, d: &mut Draw, all: Rect, i: &Input) {
        let s = d.atlas.scale;
        d.clip = all;
        d.rect(all, 0xA000_0000);
        self.hot.clear();
        // The buttons of the question itself react to the mouse
        self.ask = false;
        let r = Rect::new((all.w / 2.0 - 320.0 * s).round(), (all.h / 2.0 - 140.0 * s).round(), 640.0 * s, 280.0 * s);
        let (corner, scale, tiled) = d.atlas.framing();
        d.rect(r.inset(6.0 * s), rgb(0x12110f));
        d.slices(r, d.atlas.frame, corner, scale * 0.7, tiled, rgb(0xffffff));
        let (x, w) = (r.x + 62.0 * s, r.w - 124.0 * s);
        d.text(x, r.y + 78.0 * s, Font::Title, pal().text, self.t("Pokazać wszystkie zadania?", "Show all quests?"));
        let text = self.t(
            "Zobaczysz nazwy, miejsca i powiązania zadań, których jeszcze nie znasz. Tego nie da się odzobaczyć.",
            "You will see names, places and links of quests that you do not know yet. You cannot unsee them.",
        );
        for (k, l) in d.wrap(Font::Text, w, text).iter().enumerate() {
            d.text(x, r.y + (114.0 + 25.0 * k as f32) * s, Font::Text, pal().weak, l);
        }
        let y = r.bottom() - 88.0 * s;
        let x = self.button(d, x, y, self.t("Pokaż wszystko", "Show everything"), false, Act::Yes, i);
        self.button(d, x + 12.0 * s, y, self.t("Wolę odkrywać", "Keep it hidden"), true, Act::No, i);
        self.ask = true;
    }

    /// Remembers how far a part can be scrolled, and draws the bar.
    pub fn scrolled(&mut self, d: &mut Draw, id: u8, r: Rect, height: f32) {
        let s = d.atlas.scale;
        let most = (height - r.h).max(0.0);
        let v = self.scroll.entry(id).or_insert(0.0);
        *v = v.clamp(0.0, most);
        let v = *v;
        self.areas.push((r, id, most));
        if most > 0.0 {
            let w = (5.0 * s).round().max(3.0);
            let h = (r.h * r.h / height).max(30.0 * s);
            d.clip = r;
            d.rect(Rect::new(r.right() - w - 1.0, r.y, w, r.h), faded(NIGHT, 0.35));
            d.rect(Rect::new(r.right() - w - 1.0, r.y + (r.h - h) * v / most, w, h), pal().metal);
        }
    }

    // ------------------------------------------------------------------ while playing

    /// The tracked quest and new thoughts, when the window is closed.
    #[allow(clippy::too_many_arguments)]
    pub fn overlay(&mut self, g: &Game, atlas: &Atlas, w: f32, h: f32, dt: f32, tracker: bool, messages: bool, out: Vec<Vertex>) -> Vec<Vertex> {
        self.time += dt;
        let s = atlas.scale;
        let written = std::mem::take(&mut self.written);
        let mut d = Draw { atlas, out, clip: Rect::new(0.0, 0.0, w, h), written: written.as_deref() };
        if let Some(r) = &mut self.recent {
            r.1 -= dt;
            if r.1 <= 0.0 {
                self.recent = None;
            }
        }
        // With a dark edge, because the world behind can have any color
        let text = |d: &mut Draw, x: f32, y: f32, c: Color, t: &str| {
            let k = 18.0 / 21.0;
            d.scaled(x, y, Font::Halo(2), k, 0xC000_0000, t);
            d.scaled(x, y, Font::Web(2), k, c, t);
        };
        let tracked = g.all.heroes[g.hero].tracked.as_ref().filter(|_| tracker);
        if let Some(t) = tracked.and_then(|title| g.topics.iter().find(|t| t.title == *title)) {
            let (x, mut y) = (24.0 * s, 0.16 * h);
            text(&mut d, x, y, pal().active, &t.title);
            for l in d.wrap(Font::Text, 320.0 * s, t.entries.last().map_or("", |e| e)).iter().take(5) {
                y += 22.0 * s;
                text(&mut d, x, y, pal().text, l);
            }
        }
        if let Some((title, thought, left)) = &mut self.toast {
            *left -= dt;
            if messages {
                let a = left.clamp(0.0, 1.0) * ((6.0 - *left) * 4.0).clamp(0.0, 1.0);
                let bw = 480.0 * s;
                let mut lines = d.wrap(Font::Text, bw - 36.0 * s, thought);
                lines.truncate(3);
                let r = Rect::new(((w - bw) / 2.0).round(), (0.05 * h).round(), bw, (38.0 + 22.0 * lines.len() as f32) * s);
                d.rect(r, faded(rgb(0x12110f), a * 0.92));
                d.frame(r, 1.0, faded(pal().active, a));
                d.text(r.x + 18.0 * s, r.y + 24.0 * s, Font::Text, faded(pal().active, a), title);
                for (k, l) in lines.iter().enumerate() {
                    d.text(r.x + 18.0 * s, r.y + (46.0 + 22.0 * k as f32) * s, Font::Text, faded(pal().text, a), l);
                }
            }
            if *left <= 0.0 {
                self.toast = None;
            }
        }
        d.out
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}

/// Newest first. Quests without a time come in the order of the chapters.
pub fn ordered(list: &[Seen]) -> Vec<usize> {
    let mut l: Vec<&Seen> = list.iter().collect();
    l.sort_by_key(|q| (q.state, std::cmp::Reverse(q.last), q.quest.chapter, q.id));
    l.iter().map(|q| q.id).collect()
}

/// The last five thoughts of all quests, the newest first.
pub fn latest<'a>(list: &'a [Seen]) -> Vec<(usize, &'a str, Option<When>)> {
    let mut l: Vec<(usize, &str, When)> = list.iter().flat_map(|q| q.thoughts.iter().filter_map(move |t| Some((q.id, t.text, t.when?)))).collect();
    l.sort_by_key(|t| std::cmp::Reverse(t.2.number));
    l.truncate(5);
    l.into_iter().map(|t| (t.0, t.1, Some(t.2))).collect()
}

/// "2 zadania", "5 zadań"
pub fn many(polish: bool, n: usize) -> String {
    let word = match (polish, n % 10, n % 100) {
        (true, _, _) if n == 1 => "zadanie",
        (true, 2..=4, c) if !(12..=14).contains(&c) => "zadania",
        (true, _, _) => "zadań",
        _ if n == 1 => "quest",
        _ => "quests",
    };
    format!("{n} {word}")
}
