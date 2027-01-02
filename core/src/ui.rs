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

/// Widest window, narrowest list or paper, and widest paper on a page of its own, for a screen that is 1000 high
const WIDE: f32 = 1640.0;
const LEAST: f32 = 330.0;
const SHEET_WIDE: f32 = 1000.0;
/// How much of the room beside the left column the paper has in each view, until the player pulls its edge
const PAPER: [f32; VIEWS as usize] = [0.38, 0.38, 0.6, 0.52, 0.6];

/// One notch of the wheel: how much bigger the web gets, and which part of its height a list moves
const NOTCH_ZOOM: f32 = 1.3;
const NOTCH_LIST: f32 = 0.2;
/// A wheel that is turned quickly goes up to this many times further
const FAST: f32 = 3.0;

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
    /// The chosen quest in the middle
    Focus,
    PageUp,
    PageDown,
    /// The whole window, whatever is open in it
    Shut,
}

#[derive(Default, Clone)]
pub struct Input {
    pub x: f32,
    pub y: f32,
    pub down: bool,
    pub wheel: f32,
    pub ctrl: bool,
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
    /// The same from the list, and the web goes there
    Hint(usize),
    Filter(usize),
    Spoil(u8),
    Yes,
    No,
    /// A quest from the list of the last ones, and the view goes there
    Recent(usize),
    /// The bar of a part that can be scrolled
    Bar(u8),
    Search,
    Clear,
    Track,
    Link,
    Settings,
    /// The player wants to draw threads, or not
    Own,
    Compass,
    Marks,
    Chart,
    Sounds,
    /// Earlier or later chapters in the grid
    Chapters(i32),
    Unlink(usize),
    InWeb,
    Zoom(bool),
    Whole,
    More(usize),
    /// All quests of the place of this one, in the web from far away
    Group(usize),
    /// A state in the journal: its quests or only their number
    Fold(usize),
    /// What hangs together with the quest on the paper
    Ties,
    /// The edge between the view and the paper
    Edge,
    /// The view or the paper gets all of the room
    Big(bool),
    /// Both side by side again
    Split,
    /// From the view to the paper and back, when each has all of the room
    Turn(bool),
    /// What the keys do
    Keys,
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
    /// Where the bar of a list was taken: from its upper end
    grip: f32,
}

/// Somebody with a mark: 1 = has a new quest, 2 = one can be finished there, 4 = one of theirs goes on. They can be added
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Mark {
    pub kind: i32,
    /// Direction from the hero, like the heading, and how far away, in meters
    pub angle: f32,
    pub far: f32,
    /// Above their head on the screen. Size 0 = not to be seen
    pub x: f32,
    pub y: f32,
    pub size: f32,
    /// Meters without the height
    pub flat: f32,
}

/// Where the hero stands on the picture of the ground.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Chart {
    pub have: bool,
    pub u: f32,
    pub v: f32,
    /// Part of the picture for one meter
    pub meter: f32,
    /// 0 = north, a quarter = east
    pub facing: f32,
    /// Meters from the hero to the edge, as this place needs it, and how many the picture has. 0 = as usual
    pub view: f32,
    pub most: f32,
}

/// What the plugin says about the world around the hero.
pub struct Around {
    pub heading: f32,
    pub top: f32,
    pub marks: Vec<Mark>,
}

/// A part that can be scrolled, as it was drawn
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Area {
    pub r: Rect,
    pub id: u8,
    /// How far it goes
    pub most: f32,
    /// Height of the piece in its bar
    pub piece: f32,
}

/// Parts that can be scrolled
pub const GRID: u8 = 1;
pub const JOURNAL: u8 = 2;
pub const SHEET: u8 = 3;
pub const PEOPLE: u8 = 4;
pub const NOTES: u8 = 5;
/// Links, grid, journal, people, notes
pub const VIEWS: u8 = 5;

pub struct Ui {
    pub polish: bool,
    pub view: u8,
    pub spoilers: u8,
    pub chosen: Chosen,
    pub look: Option<Look>,
    pub goal: Option<Look>,
    /// Show this quest in the middle
    pub center: Option<usize>,
    pub scroll: HashMap<u8, f32>,
    /// Where the lists are going, after the wheel
    roll: HashMap<u8, f32>,
    /// Time, direction and speed of the last notch
    spin: (f32, f32, f32),
    pub off: [bool; 5],
    pub find: String,
    pub searching: bool,
    pub ask: bool,
    asked: bool,
    settings: bool,
    /// First chapter in the grid, when not all have room
    pub from: Option<i32>,
    pub linking: Option<usize>,
    press: Option<Press>,
    was_down: bool,
    pub hot: Vec<(Rect, Act)>,
    pub areas: Vec<Area>,
    web: Rect,
    /// All that is beside the left column and below the head
    room: Rect,
    /// Size of everything, from the last picture
    s: f32,
    /// The paper is seen, where it has a page of its own
    pub paper: bool,
    /// What was chosen before the notes
    before: Chosen,
    /// The web shows places and not quests
    pub grouped: bool,
    /// The web shows all of it in this part of the screen, and the player has not moved it since
    pub whole: Option<Rect>,
    /// Size of the circles of the places, smaller when many have to fit
    pub unit: f32,
    /// All links on the paper, also when they are many
    pub ties: bool,
    keys: bool,
    /// When the edge of the paper was last clicked
    edge: f32,
    /// The open settings
    panel: Rect,
    /// Seconds since the start, for things that move
    pub time: f32,
    /// Opening shows the quest of the newest entry for some seconds
    pub recent: Option<(usize, f32)>,
    /// None = neither compass nor marks now
    pub around: Option<Around>,
    pub chart: Chart,
    /// The part of the small map that is drawn with the picture of the ground
    pub ground: Vec<Vertex>,
    /// Meters to its edge now: it comes closer and goes away smoothly
    pub reach: f32,
    pub close: bool,
    pub written: Option<std::rc::Rc<std::cell::RefCell<Vec<String>>>>,
}

impl Ui {
    pub fn new(polish: bool, view: u8, spoilers: u8) -> Ui {
        Ui {
            polish,
            view: view.min(VIEWS - 1),
            // Everything only after a question
            spoilers: if spoilers == 1 { 1 } else { 0 },
            settings: false,
            from: None,
            chosen: Chosen::Nothing,
            look: None,
            goal: None,
            center: None,
            scroll: HashMap::new(),
            roll: HashMap::new(),
            spin: (0.0, 0.0, 1.0),
            around: None,
            chart: Chart::default(),
            ground: vec![],
            reach: 0.0,
            off: [false; 5],
            find: String::new(),
            searching: false,
            ask: false,
            asked: false,
            linking: None,
            press: None,
            was_down: true,
            hot: vec![],
            areas: vec![],
            web: Rect::default(),
            room: Rect::default(),
            s: 1.0,
            paper: false,
            before: Chosen::Nothing,
            grouped: false,
            whole: None,
            unit: 1.0,
            ties: false,
            keys: false,
            edge: -1.0,
            panel: Rect::default(),
            time: 0.0,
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
        self.before = Chosen::Nothing;
        self.look = None;
        self.goal = None;
        self.linking = None;
        self.recent = None;
        self.from = None;
        self.around = None;
    }

    pub fn open(&mut self, g: &Game) {
        self.close = false;
        self.was_down = true;
        self.press = None;
        self.searching = false;
        self.settings = false;
        self.keys = false;
        self.paper = false;
        self.roll.clear();
        if let Some((q, _)) = self.recent {
            if self.view == 4 {
                self.view = 2;
            }
            self.chosen = Chosen::Quest(q);
            self.center = Some(q);
            self.paper = self.view != 0;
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
        self.to_notes(g);
    }

    /// The notes have a view of their own: there a note is on the paper, and in the others what was there before.
    fn to_notes(&mut self, g: &Game) {
        let note = matches!(self.chosen, Chosen::Note(_));
        if self.view == 4 && !note && !g.notes().is_empty() {
            self.before = self.chosen;
            self.choose(Chosen::Note(0));
        } else if self.view != 4 && note {
            let c = self.before;
            self.choose(c);
        }
    }

    /// Where the view was drawn, without the paper.
    pub fn web(&self) -> Rect {
        self.web
    }

    /// Whether the paper has a page of its own in this view.
    pub fn apart(&self, g: &Game) -> bool {
        g.all.apart & 1 << self.view != 0
    }

    /// Something was clicked in a view: where the paper has a page of its own it comes now. The web only marks it at first.
    fn turn(&mut self) {
        self.paper |= self.view != 0;
    }

    fn act_place(&mut self, q: usize) {
        self.choose(Chosen::Place(q));
        self.center = Some(q);
        self.turn();
    }

    /// On the paper, from its beginning.
    fn choose(&mut self, c: Chosen) {
        self.chosen = c;
        self.scroll_to(SHEET, 0.0);
    }

    /// At once, without rolling there.
    pub fn scroll_to(&mut self, id: u8, to: f32) {
        self.scroll.insert(id, to);
        self.roll.remove(&id);
    }

    pub fn news(&mut self, quest: usize) {
        self.recent = Some((quest, 10.0));
    }

    // ------------------------------------------------------------------ input

    fn act(&mut self, a: Act, g: &mut Game) {
        match a {
            Act::View(v) => {
                self.view = v;
                g.all.view = v;
                self.paper = false;
                self.to_notes(g);
            }
            Act::Group(q) => self.act_group(q, g),
            Act::Fold(k) => g.all.folded ^= 1 << k,
            Act::Ties => self.ties = !self.ties,
            Act::Keys => self.keys = !self.keys,
            Act::Big(paper) => {
                g.all.apart |= 1 << self.view;
                self.paper = paper;
            }
            Act::Split => g.all.apart &= !(1 << self.view),
            Act::Turn(paper) => self.paper = paper,
            Act::Edge => {
                // Twice: as it was at first
                if self.time - self.edge < 0.4 {
                    self.pull(g, 0.0);
                }
                self.edge = self.time;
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
                self.paper |= self.chosen == Chosen::Quest(q);
                self.choose(Chosen::Quest(q));
                self.turn();
            }
            Act::Note(n) => {
                self.choose(Chosen::Note(n));
                self.turn();
            }
            Act::Place(q) => {
                self.paper |= self.chosen == Chosen::Place(q);
                self.choose(Chosen::Place(q));
                self.turn();
            }
            Act::Hint(q) => {
                self.leave_notes(g);
                self.act_place(q);
            }
            Act::Recent(q) => {
                self.leave_notes(g);
                self.choose(Chosen::Quest(q));
                self.center = Some(q);
                self.turn();
            }
            Act::Compass => g.all.compass = !g.all.compass,
            Act::Marks => g.all.marks = !g.all.marks,
            Act::Chart => g.all.chart = !g.all.chart,
            Act::Sounds => g.all.sounds = !g.all.sounds,
            Act::Settings => self.settings = !self.settings,
            Act::Own => {
                g.all.own = !g.all.own;
                self.linking = None;
            }
            Act::Chapters(n) => self.from = Some(n),
            Act::More(q) => {
                let title = g.web.quests[q].title.clone();
                let told = g.me_mut().told.entry(title).or_insert(0);
                *told = (*told + 1).min(2);
            }
            Act::Filter(i) => self.off[i] = !self.off[i],
            Act::Spoil(2) if !self.asked => self.ask = true,
            Act::Spoil(n) => {
                self.spoilers = n;
                g.all.spoilers = n;
            }
            Act::Yes => {
                self.asked = true;
                self.ask = false;
                self.spoilers = 2;
            }
            Act::No => self.ask = false,
            Act::Search => {
                self.searching = true;
                self.paper = false;
            }
            Act::Clear => self.find.clear(),
            Act::Track => {
                if let Chosen::Quest(q) = self.chosen {
                    let title = g.web.quests[q].title.clone();
                    let running = g.quests(0).iter().any(|x| x.id == q && x.state == State::Active);
                    let t = &mut g.me_mut().tracked;
                    *t = Some(title).filter(|n| running && t.as_ref() != Some(n));
                }
            }

            Act::Link => {
                self.linking = match (self.linking, self.chosen) {
                    (None, Chosen::Quest(q)) => Some(q),
                    _ => None,
                };
                if self.linking.is_some() {
                    self.view = 0;
                    self.paper = false;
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
                self.paper = false;
                if let Chosen::Quest(q) = self.chosen {
                    self.center = Some(q);
                }
            }
            Act::Zoom(more) => self.zoom(if more { 1.35 } else { 1.0 / 1.35 }, None),
            Act::Whole => {
                self.look = None;
                self.goal = None;
            }
            Act::Bar(_) | Act::Nothing => {}
        }
    }

    /// A quest of the left column is no note.
    fn leave_notes(&mut self, g: &mut Game) {
        if self.view == 4 {
            self.act(Act::View(2), g);
        }
    }

    /// The paper gets this part of the room, 0 = as usual.
    fn pull(&mut self, g: &mut Game, part: f32) {
        g.all.paper.resize(VIEWS as usize, 0.0);
        g.all.paper[self.view as usize] = part;
    }

    /// The web goes to a place, so near that its quests are seen.
    fn act_group(&mut self, q: usize, g: &mut Game) {
        let list = self.filtered(g);
        let place = &g.web.quests[q].place;
        let all: Vec<&Seen> = list.iter().filter(|x| x.id == q || !place.is_empty() && x.quest.place == *place).collect();
        if all.len() < 2 {
            self.choose(Chosen::Quest(q));
            self.center = Some(q);
            return;
        }
        let edge = |f: fn(f32, f32) -> f32, v: fn(&Quest) -> f32| all.iter().map(|x| v(x.quest)).reduce(f).unwrap();
        let (x0, x1, y0, y1) = (edge(f32::min, |q| q.x), edge(f32::max, |q| q.x), edge(f32::min, |q| q.y), edge(f32::max, |q| q.y));
        let s = self.s;
        let z = ((self.web.w - 220.0 * s) / (x1 - x0).max(1.0)).min((self.web.h - 260.0 * s) / (y1 - y0).max(1.0)).clamp(0.55 * s, 1.05 * s);
        self.whole = None;
        self.goal = Some(Look { x: (x0 + x1) / 2.0, y: (y0 + y1) / 2.0 + 10.0, z });
    }

    /// Bigger or smaller, around a point of the screen.
    fn zoom(&mut self, k: f32, at: Option<(f32, f32)>) {
        let Some(l) = self.goal.or(self.look) else { return };
        self.whole = None;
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
            let web = self.view == 0 && self.web.has(i.x, i.y) && matches!(act, None | Some(Act::Quest(_) | Act::Group(_)));
            let mut grip = 0.0;
            if let Some(Act::Bar(id)) = act {
                if let Some(a) = self.areas.iter().find(|a| a.id == id) {
                    // The piece where it was taken. Next to it: its middle comes there
                    let from = i.y - a.r.y - self.scroll.get(&id).unwrap_or(&0.0) / a.most * (a.r.h - a.piece);
                    grip = if (0.0..a.piece).contains(&from) { from } else { a.piece / 2.0 };
                }
            }
            self.press = Some(Press { x: i.x, y: i.y, moved: false, web, act, grip });
            if act != Some(Act::Search) {
                self.searching = false;
            }
            self.keys &= act == Some(Act::Keys);

            // The question about all quests comes from there
            if !self.ask
                && !matches!(act, Some(Act::Settings | Act::Spoil(_) | Act::Own | Act::Compass | Act::Marks | Act::Chart | Act::Sounds))
                && !self.panel.has(i.x, i.y)
            {
                self.settings = false;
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
                    self.whole = None;
                }
            }
        }
        if let Some((Act::Bar(id), grip)) = self.press.as_ref().filter(|_| i.down).and_then(|p| Some((p.act?, p.grip))) {
            if let Some(a) = self.areas.iter().find(|a| a.id == id).copied() {
                let v = (i.y - grip - a.r.y) / (a.r.h - a.piece).max(1.0) * a.most;
                self.scroll_to(id, v.clamp(0.0, a.most));
            }
        }
        if i.down && self.press.as_ref().is_some_and(|p| p.moved && p.act == Some(Act::Edge)) {
            let r = self.room;
            self.pull(g, ((r.right() - i.x) / r.w.max(1.0)).clamp(0.15, 0.85));
        }
        if released {
            if let Some(p) = self.press.take().filter(|p| !(p.moved && (p.web || p.act == Some(Act::Edge)))) {
                if let Some(a) = p.act.filter(|a| hit(&self.hot) == Some(*a)) {
                    self.act(a, g);
                }
            }
        }
        if i.wheel != 0.0 && !self.ask {
            if self.view == 0 && self.web.has(i.x, i.y) {
                match self.chosen {
                    // With Ctrl the chosen quest comes into the middle and stays there
                    Chosen::Quest(q) | Chosen::Place(q) if i.ctrl => {
                        self.zoom(NOTCH_ZOOM.powf(i.wheel), None);
                        if let Some(l) = &mut self.goal {
                            (l.x, l.y) = (g.web.quests[q].x, g.web.quests[q].y + 20.0);
                        }
                    }
                    _ => self.zoom(NOTCH_ZOOM.powf(i.wheel), Some((i.x, i.y))),
                }
            } else if let Some(a) = self.under(i) {
                // Slowly line by line, quickly through a long list
                let (then, way, speed) = self.spin;
                let on = self.time - then < 0.16 && way == i.wheel.signum();
                let speed = if on { (speed + 0.35 * i.wheel.abs()).min(FAST) } else { 1.0 };
                self.spin = (self.time, i.wheel.signum(), speed);
                self.roll_by(&a, -i.wheel * a.r.h * NOTCH_LIST * speed);
            }
        }
        if self.searching {
            self.find.extend(i.text.chars().filter(|c| !c.is_control()));
        }
        for &k in &i.keys {
            match k {
                Key::Shut => self.close = true,
                Key::Close if self.ask => self.ask = false,
                Key::Close if self.linking.is_some() => self.linking = None,
                Key::Close if self.searching => {
                    self.searching = false;
                    self.find.clear();
                }
                Key::Close if self.settings || self.keys => (self.settings, self.keys) = (false, false),
                Key::Close if self.paper && self.apart(g) => self.paper = false,
                Key::Close => self.close = true,
                Key::PageUp | Key::PageDown => {
                    // The paper, and the list when all of the paper is seen
                    if let Some(a) = self.areas.iter().filter(|a| a.most > 0.0).max_by_key(|a| a.id == SHEET).copied() {
                        let way = if k == Key::PageUp { -0.85 } else { 0.85 };
                        self.roll_by(&a, way * a.r.h);
                    }
                }
                Key::Back if self.searching => {
                    self.find.pop();
                }
                Key::Enter if self.ask => self.act(Act::Yes, g),
                Key::Enter if self.searching => self.searching = false,
                Key::Enter => self.act(Act::Track, g),
                Key::View(_) | Key::In | Key::Out | Key::Focus if self.searching => {}
                Key::Focus => {
                    if let (Chosen::Quest(q) | Chosen::Place(q), 0) = (self.chosen, self.view) {
                        self.center = Some(q);
                    }
                }
                Key::View(v) => self.act(Act::View(v), g),
                Key::Tab => self.act(Act::View((self.view + 1) % VIEWS), g),
                Key::In => self.zoom(1.35, None),
                Key::Out => self.zoom(1.0 / 1.35, None),
                Key::Up | Key::Down | Key::Left | Key::Right => self.step(k, g),
                Key::Back => {}
            }
        }
    }

    /// What the wheel turns: the part under the mouse. If that is none, or all of it is seen, the nearest one beside it.
    fn under(&self, i: &Input) -> Option<Area> {
        let far = |a: &&Area| (a.r.x - i.x).max(i.x - a.r.right()).max(0.0);
        self.areas.iter().rev().filter(|a| a.most > 0.0).min_by(|a, b| far(a).total_cmp(&far(b))).copied()
    }

    fn roll_by(&mut self, a: &Area, by: f32) {
        let now = self.scroll.get(&a.id).copied().unwrap_or(0.0);
        let to = self.roll.get(&a.id).copied().unwrap_or(now) + by;
        self.roll.insert(a.id, to.clamp(0.0, a.most));
    }

    /// The next quest in a direction.
    fn step(&mut self, k: Key, g: &Game) {
        if self.view == 4 {
            let notes = self.found_notes(g);
            let at = notes.iter().position(|n| self.chosen == Chosen::Note(*n));
            let to = match at {
                Some(a) if matches!(k, Key::Up | Key::Left) => a.checked_sub(1),
                Some(a) => Some(a + 1),
                None => Some(0),
            };
            if let Some(n) = to.and_then(|t| notes.get(t)) {
                self.choose(Chosen::Note(*n));
                self.center = Some(*n);
            }
            return;
        }
        let mut list = self.filtered(g);
        if self.view == 2 {
            list.retain(|q| !self.folded(g, q.state));
        }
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
            let order = if self.view == 3 { people(&list).iter().flat_map(|p| p.1.iter().map(|q| q.id)).collect() } else { ordered(&list) };
            let to = match order.iter().position(|&i| i == now) {
                Some(at) if matches!(k, Key::Up | Key::Left) => at.checked_sub(1),
                Some(at) => Some(at + 1),
                None => Some(0),
            };
            to.and_then(|t| order.get(t)).copied()
        };
        if let Some(n) = next {
            self.choose(Chosen::Quest(n));
            self.center = Some(n);
        }
    }

    /// The lists come to where the wheel has sent them.
    fn move_lists(&mut self, dt: f32) {
        let k = 1.0 - (-dt * 22.0).exp();
        let scroll = &mut self.scroll;
        self.roll.retain(|id, to| {
            let v = scroll.entry(*id).or_insert(0.0);
            *v += (*to - *v) * k;
            let going = (*to - *v).abs() > 0.5;
            if !going {
                *v = *to;
            }
            going
        });
    }

    /// Whether the journal shows only the number of these. What was searched for is always seen.
    pub fn folded(&self, g: &Game, state: State) -> bool {
        self.find.is_empty() && g.all.folded & 1 << STATES.iter().position(|s| *s == state).unwrap() != 0
    }

    /// The notes that fit the search.
    pub fn found_notes(&self, g: &Game) -> Vec<usize> {
        let find = self.find.to_lowercase();
        let fits = |n: &Note| find.is_empty() || n.title.to_lowercase().contains(&find) || n.thoughts.iter().any(|t| t.text.to_lowercase().contains(&find));
        g.notes().iter().enumerate().filter(|n| fits(n.1)).map(|n| n.0).collect()
    }

    /// The quests that all views show.
    pub fn filtered<'a>(&self, g: &'a Game) -> Vec<Seen<'a>> {
        let find = self.find.to_lowercase();
        let mut l = g.quests(self.spoilers);
        l.retain(|q| {
            let on = !self.off[STATES.iter().position(|s| *s == q.state).unwrap()];
            on && (find.is_empty()
                || q.quest.title.to_lowercase().contains(&find)
                || q.quest.who.to_lowercase().contains(&find)
                || q.thoughts.iter().any(|t| t.text.to_lowercase().contains(&find)))
        });
        l
    }

    // ------------------------------------------------------------------ picture

    #[allow(clippy::too_many_arguments)]
    pub fn frame(&mut self, g: &mut Game, atlas: &Atlas, w: f32, h: f32, dt: f32, i: &Input, out: Vec<Vertex>) -> Vec<Vertex> {
        self.time += dt;
        self.input(i, g);
        self.move_lists(dt);
        let s = atlas.scale;
        let screen = Rect::new(0.0, 0.0, w, h);
        let written = std::mem::take(&mut self.written);
        let mut d = Draw { atlas, out, clip: screen, written: written.as_deref() };
        self.hot.clear();
        self.areas.clear();

        // The frame of the game, and what is inside of it
        d.rect(screen, pal().night);
        // Not wider than the eyes can follow: on a wide screen it lies in the middle
        let outer = screen.inset((h * 0.018).round());
        let wide = outer.w.min((WIDE * s).round());
        let outer = Rect::new(((w - wide) / 2.0).round(), outer.y, wide, outer.h);
        let (corner, scale, tiled) = atlas.framing();
        let band = (atlas.look.band * atlas.look.scale * s).round();
        let all = outer.inset(band);
        d.rect(outer.inset(band * 0.6), if atlas.frame.w < 1.0 { rgb(0x17150f) } else { pal().ground });
        d.slices(outer, atlas.frame, corner, scale, tiled, rgb(0xffffff));

        let tabs = Rect::new(all.x, all.y, self.tabs_width(&d), all.h);
        let head = Rect::new(tabs.right(), all.y, all.w - tabs.w, (62.0 * s).round());
        let gap = (5.0 * s).round();
        let room = Rect::new(tabs.right() + gap, head.bottom() + gap, all.w - tabs.w - gap, all.h - head.h - gap);
        // Side by side, or one of them alone
        let (main, page) = if !self.apart(g) {
            let least = (LEAST * s).min(room.w * 0.45);
            let part = g.all.paper.get(self.view as usize).copied().filter(|p| *p > 0.0).unwrap_or(PAPER[self.view as usize]);
            let w = (room.w * part).clamp(least, room.w - least).round();
            (Rect::new(room.x, room.y, room.w - w, room.h), Rect::new(room.right() - w, room.y, w, room.h))
        } else if self.paper {
            let w = room.w.min(SHEET_WIDE * s).round();
            (Rect::default(), Rect::new((room.x + (room.w - w) / 2.0).round(), room.y, w, room.h))
        } else {
            (room, Rect::default())
        };
        (self.web, self.room, self.s) = (main, room, s);

        if main.w > 0.0 {
            let list = self.filtered(g);
            match self.view {
                0 => self.draw_web(&mut d, g, &list, main, dt, i),
                1 => self.draw_grid(&mut d, g, &list, main, i),
                2 => self.draw_journal(&mut d, g, &list, main, i),
                3 => self.draw_people(&mut d, &list, main, i),
                _ => self.draw_notes(&mut d, g, main, i),
            }
        }
        d.clip = screen;
        d.down(tabs.right(), all.y, all.h);
        d.across(tabs.right() + 2.0, head.bottom(), head.w - 4.0, false);
        if page.w > 0.0 {
            self.draw_page(&mut d, g, page, i);
        }
        if main.w > 0.0 && page.w > 0.0 {
            // Its edge can be pulled
            d.clip = screen;
            let t = Rect::new(page.x - 2.0 * s, page.y, 10.0 * s, page.h);
            let held = self.press.as_ref().is_some_and(|p| p.act == Some(Act::Edge));
            let on = held || self.over(t, i) && self.press.is_none();
            let (x, h) = ((page.x + 2.0 * s).round(), if on { page.h } else { 46.0 * s });
            d.rect(
                Rect::new(x, (page.y + (page.h - h) / 2.0).round(), (2.0 * s).round().max(1.0), h.round()),
                if on { pal().active } else { faded(pal().weak, 0.7) },
            );
            self.hot.push((t, Act::Edge));
        }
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

    /// The same with a width of its own. Gives its lower end.
    #[allow(clippy::too_many_arguments)]
    pub fn wide_button(&mut self, d: &mut Draw, x: f32, y: f32, w: f32, text: &str, on: bool, act: Act, i: &Input) -> f32 {
        let r = Rect::new(x.round(), y.round(), w.round(), (36.0 * d.atlas.scale).round());
        let text = d.cut(Font::Text, r.w - 2.0 * self.button_end(d, r.h), text);
        self.plate(d, r, &text, on, self.over(r.and(d.clip), i));
        self.hot.push((r.and(d.clip), act));
        r.bottom()
    }

    pub fn button_width(&self, d: &Draw, text: &str) -> f32 {
        let s = d.atlas.scale;
        (d.width(Font::Text, text) + 14.0 * s + 2.0 * self.button_end(d, 34.0 * s).max(8.0 * s)).max(38.0 * s).round()
    }

    /// Width of the end of a button on the screen.
    pub fn button_end(&self, d: &Draw, height: f32) -> f32 {
        let b = d.atlas.button;
        if b.w > 0.0 {
            d.atlas.ends().0 * b.w / 128.0 * height / b.h
        } else {
            0.0
        }
    }

    fn plate(&self, d: &mut Draw, r: Rect, text: &str, on: bool, hover: bool) {
        let s = d.atlas.scale;
        d.bar(r, if on || hover { rgb(0xffffff) } else { rgb(0xb8b4ac) });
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

    fn names(&self) -> [&'static str; VIEWS as usize] {
        [self.t("Powiązania", "Links"), self.t("Siatka", "Grid"), self.t("Dziennik", "Journal"), self.t("Postaci", "People"), self.t("Notatki", "Notes")]
    }

    /// As narrow as the words of this game and language allow.
    fn tabs_width(&self, d: &Draw) -> f32 {
        let s = d.atlas.scale;
        let names = self.names().map(|n| d.width(Font::Tab, n) + 34.0 * s);
        let states = STATES[..3].iter().map(|x| d.width(Font::Text, self.state_name(*x)) + 78.0 * s);
        let title = d.width(Font::Name, self.t("Zadania", "Quests")) + 34.0 * s;
        names.into_iter().chain(states).fold(title, f32::max).clamp(160.0 * s, 240.0 * s).round()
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
        center(d, y, Font::Name, pal().text, self.t("Zadania", "Quests"));
        y += 28.0 * s;
        let now = g.now;
        center(d, y, Font::Small, pal().weak, &format!("{} {}", self.t("Rozdział", "Chapter"), g.chapter()));
        y += 20.0 * s;
        center(d, y, Font::Small, pal().weak, &format!("{} {}, {}:{:02}", self.t("Dzień", "Day"), now.day + 1, now.hour, now.minute));
        y += 26.0 * s;
        let white = rgb(0xffffff);
        for (v, name) in self.names().iter().enumerate() {
            let t = Rect::new(r.x, y.round(), r.w, (46.0 * s).round());
            let on = self.view == v as u8;
            let hover = self.over(t, i);
            if on || hover {
                d.light(t, if on { faded(pal().active, 0.3) } else { pal().hover });
            }
            d.across(r.x, t.y, r.w - 2.0, true);
            center(
                d,
                t.y + 30.0 * s,
                Font::Tab,
                if on {
                    white
                } else if hover {
                    pal().text
                } else {
                    pal().weak
                },
                name,
            );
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
            d.centered(t.x + 18.0 * s, t.y + t.h / 2.0, dot, 1.0, faded(color(*state), fade));
            let x0 = t.x + 32.0 * s;
            let x1 = d.text(x0, t.y + 21.0 * s, Font::Text, faded(pal().text, fade), self.state_name(*state));
            if !on {
                d.rect(Rect::new(x0, (t.y + 15.5 * s).round(), x1 - x0, 1.0), pal().weak);
            }
            let text = n.to_string();
            let w = d.width(Font::Text, &text);
            d.text(t.right() - 14.0 * s - w, t.y + 21.0 * s, Font::Text, faded(pal().weak, fade), &text);
            self.hot.push((t, Act::Filter(k)));
            y += t.h;
        }
        let label = self.t("Klawisze", "Keys");
        let end = r.bottom() - 52.0 * s;
        let x = mid - self.button_width(d, label) / 2.0;
        self.button(d, x, end, label, self.keys, Act::Keys, i);
        // Up to four places where something can begin get their room first
        let places = g.hints(self.spoilers).iter().filter(|h| h.found).count().min(4);
        let kept = if places > 0 { 47.0 * s + (29.0 * s).round() * places as f32 } else { 0.0 };
        y = self.draw_recent(d, &all, Rect::new(r.x, y, r.w, end - 10.0 * s - y - kept), i);
        self.draw_hints(d, g, Rect::new(r.x, y, r.w, end - 10.0 * s - y), i);
        if self.keys {
            self.draw_keys(d, r.right() + 6.0 * s, r.bottom() - 14.0 * s);
        }
    }

    /// What the keys do, beside the button that asks for it.
    fn draw_keys(&mut self, d: &mut Draw, x: f32, low: f32) {
        let s = d.atlas.scale;
        let rows = [
            ("1 - 5, Tab", self.t("zmiana widoku", "change the view")),
            (self.t("Strzałki", "Arrows"), self.t("następne zadanie", "next quest")),
            ("PgUp, PgDn", self.t("przewijanie kartki", "scroll the paper")),
            (self.t("Kółko", "Wheel"), self.t("przewijanie, na mapie przybliżanie", "scroll, zoom in the web")),
            ("Ctrl", self.t("wybrane zadanie na środek mapy", "chosen quest into the middle of the web")),
            ("Enter", self.t("przypięcie zadania do ekranu", "pin the quest to the screen")),
            (self.t("Krawędź kartki", "Edge of the paper"), self.t("przeciągnij, dwa kliknięcia cofają", "pull it, two clicks undo it")),
            ("Esc", self.t("wstecz, zamknij", "back, close")),
        ];
        d.clip = Rect::new(0.0, 0.0, f32::MAX, f32::MAX);
        let edge = d.atlas.small_band() + 14.0 * s;
        let wide = |d: &Draw, f: fn(&(&'static str, &'static str)) -> &'static str| rows.iter().map(|r| d.width(Font::Small, f(r))).fold(0.0, f32::max);
        let first = wide(d, |r| r.0) + 18.0 * s;
        let row = 24.0 * s;
        let h = (row * rows.len() as f32 + 2.0 * edge - 4.0 * s).round();
        let r = Rect::new(x.round(), (low - h).round(), (first + wide(d, |r| r.1) + 2.0 * edge).round(), h);
        d.panel(r, 1.0);
        self.hot.push((r, Act::Nothing));
        for (k, (key, what)) in rows.iter().enumerate() {
            let y = r.y + edge + 14.0 * s + row * k as f32;
            d.text(r.x + edge, y, Font::Small, pal().active, key);
            d.text(r.x + edge + first, y, Font::Small, pal().text, what);
        }
    }

    /// A sign without a frame. Says whether the mouse is there.
    fn sign(&mut self, d: &mut Draw, x: f32, y: f32, tool: usize, act: Act, i: &Input) -> bool {
        let s = d.atlas.scale;
        let t = Rect::new(x.round(), y.round(), (34.0 * s).round(), (34.0 * s).round());
        let hover = self.over(t, i);
        if hover {
            d.light(t, pal().hover);
        }
        d.centered(t.x + t.w / 2.0, t.y + t.h / 2.0, d.atlas.tools[tool], 0.9, if hover { pal().active } else { pal().weak });
        self.hot.push((t, act));
        hover
    }

    /// Where the player was: the quests with the newest thoughts, below the states. Gives where it ends.
    fn draw_recent(&mut self, d: &mut Draw, all: &[Seen], r: Rect, i: &Input) -> f32 {
        let s = d.atlas.scale;
        let row = (45.0 * s).round();
        let room = ((r.h - 46.0 * s) / row).floor().max(0.0) as usize;
        let mut last = latest(all);
        last.truncate(room);
        if last.is_empty() {
            return r.y;
        }
        let mut y = r.y + 34.0 * s;
        d.text(r.x + 20.0 * s, y, Font::Text, pal().active, self.t("Ostatnio", "Lately"));
        y += 10.0 * s;
        for (q, when) in last {
            let t = Rect::new(r.x, y.round(), r.w, row);
            let on = self.chosen == Chosen::Quest(q.id);
            let hover = self.over(t, i);
            if on || hover {
                d.light(t, if on { faded(pal().active, 0.3) } else { pal().hover });
            }
            let title = d.cut(Font::Small, r.w - 36.0 * s, &q.quest.title);
            d.text(t.x + 20.0 * s, t.y + 18.0 * s, Font::Small, if on || hover { rgb(0xffffff) } else { pal().text }, &title);
            let time = format!("{} {}, {}:00", self.t("dzień", "day"), when.day + 1, when.hour);
            d.text(t.x + 20.0 * s, t.y + 37.0 * s, Font::Small, faded(pal().weak, 0.8), &time);
            self.hot.push((t, Act::Recent(q.id)));
            y += row;
        }
        y
    }

    /// Where something can begin now, below the states: each place can be clicked. The web looks the same with and without them.
    fn draw_hints(&mut self, d: &mut Draw, g: &Game, r: Rect, i: &Input) {
        let s = d.atlas.scale;
        let mut hints = g.hints(self.spoilers);
        hints.retain(|h| h.found);
        let row = (29.0 * s).round();
        let room = ((r.h - 46.0 * s) / row).floor();
        if hints.is_empty() || room < 1.0 {
            return;
        }
        let mut y = r.y + 34.0 * s;
        d.text(r.x + 20.0 * s, y, Font::Text, pal().mine, self.t("Możesz zacząć", "You can begin"));
        y += 10.0 * s;
        let most = if hints.len() > room as usize { room as usize - 1 } else { hints.len() };
        for h in &hints[..most] {
            let t = Rect::new(r.x, y.round(), r.w, row);
            let on = matches!(self.chosen, Chosen::Place(q) if g.web.quests[q].place == h.place);
            let hover = self.over(t, i);
            if on || hover {
                d.light(t, if on { faded(pal().mine, 0.3) } else { pal().hover });
            }
            let n = h.quests.len().to_string();
            let w = d.width(Font::Text, &n);
            let name = d.cut(Font::Small, r.w - 48.0 * s - w, &h.place);
            d.text(t.x + 20.0 * s, t.y + 19.0 * s, Font::Small, if on || hover { pal().text } else { pal().weak }, &name);
            d.text(t.right() - 20.0 * s - w, t.y + 20.0 * s, Font::Text, pal().mine, &n);
            self.hot.push((t, Act::Hint(h.quests[0])));
            y += row;
        }
        if most < hints.len() {
            d.text(r.x + 20.0 * s, y + 20.0 * s, Font::Small, pal().weak, &format!("{} {}", self.t("i miejsc:", "more places:"), hints.len() - most));
        }
    }

    fn draw_head(&mut self, d: &mut Draw, g: &Game, r: Rect, i: &Input) {
        let s = d.atlas.scale;
        d.clip = Rect::new(r.x, r.y, r.w, r.h * 12.0);
        self.hot.push((r, Act::Nothing));
        let y = (r.y + 14.0 * s).round();
        let h = (34.0 * s).round();

        // Search
        let f = Rect::new((r.x + 24.0 * s).round(), y, (216.0 * s).round(), h);
        d.bar(f, if self.searching || self.over(f, i) { rgb(0xffffff) } else { rgb(0xb8b4ac) });
        let pad = self.button_end(d, h).max(8.0 * s) + 6.0 * s;
        let base = y + h / 2.0 + 6.0 * s;
        if self.find.is_empty() && !self.searching {
            d.text(f.x + pad, base, Font::Text, faded(pal().weak, 0.8), self.t("Szukaj", "Search"));
        } else {
            let old = d.clip;
            d.clip = Rect::new(f.x + pad - 2.0, f.y, f.w - 2.0 * pad + 4.0, f.h);
            let over = (d.width(Font::Text, &self.find) - f.w + 2.0 * pad + 4.0 * s).max(0.0);
            let end = d.text(f.x + pad - over, base, Font::Text, pal().text, &self.find);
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

        // Everything that is chosen once, on the right
        let label = self.t("Ustawienia", "Settings");
        let sx = r.right() - 26.0 * s - self.button_width(d, label);
        self.button(d, sx, y, label, self.settings, Act::Settings, i);

        // Who gets the room: signs at both sides of the edge, or one that brings it back
        let wide = 34.0 * s;
        let mut says = None;
        if !self.apart(g) {
            let edge = self.web.right();
            let view = [self.t("Powiększ mapę", "Larger web"), self.t("Powiększ siatkę", "Larger grid")]
                .get(self.view as usize)
                .copied()
                .unwrap_or(self.t("Powiększ listę", "Larger list"));
            for (x, act, text) in [(edge - wide - 6.0 * s, Act::Big(false), view), (edge + 8.0 * s, Act::Big(true), self.t("Powiększ kartkę", "Larger paper"))]
            {
                if self.sign(d, x, y, 4, act, i) {
                    says = Some((x, text));
                }
            }
        } else {
            let at = sx - wide - 12.0 * s;
            if self.sign(d, at, y, 5, Act::Split, i) {
                says = Some((at, self.t("Obok siebie", "Side by side")));
            }
            if self.paper {
                let back = format!("< {}", self.names()[self.view as usize]);
                self.button(d, x, y, &back, false, Act::Turn(false), i);
            } else if self.chosen != Chosen::Nothing {
                let text = self.t("Kartka >", "Paper >");
                let at = at - self.button_width(d, text) - 10.0 * s;
                self.button(d, at, y, text, false, Act::Turn(true), i);
            }
        }
        if let Some((x, text)) = says {
            let w = d.width(Font::Small, text) + 20.0 * s;
            let t = Rect::new((x + wide / 2.0 - w / 2.0).round(), y + h + 4.0 * s, w.round(), (26.0 * s).round());
            d.rect(t, faded(NIGHT, 0.95));
            d.text(t.x + 10.0 * s, t.y + 18.0 * s, Font::Small, pal().text, text);
        }

        self.panel = Rect::default();
        if self.settings {
            self.draw_settings(d, g, r.x + 10.0 * s, r.right() - 26.0 * s, y + h + 4.0 * s, i);
        }
    }

    fn draw_settings(&mut self, d: &mut Draw, g: &Game, left: f32, right: f32, top: f32, i: &Input) {
        let s = d.atlas.scale;
        let edge = d.atlas.small_band() + 12.0 * s;
        let rows: [(&str, &str, bool, Act); 8] = [
            (
                self.t("Bez podpowiedzi", "No hints"),
                self.t("Tylko to, co wiesz z dziennika.", "Only what the journal says."),
                self.spoilers == 0,
                Act::Spoil(0),
            ),
            (
                self.t("Podpowiedzi", "Hints"),
                self.t("Gdzie możesz coś zacząć. ? to miejsce nieodkryte.", "Where something can begin. ? is an unknown place."),
                self.spoilers == 1,
                Act::Spoil(1),
            ),
            (
                self.t("Wszystko", "Everything"),
                self.t("Wszystkie zadania w grze, z nazwami.", "All quests of the game, with names."),
                self.spoilers == 2,
                Act::Spoil(2),
            ),
            (
                self.t("Kompas", "Compass"),
                self.t("Pasek ze stronami świata u góry ekranu.", "A strip with the directions at the top of the screen."),
                g.all.compass,
                Act::Compass,
            ),
            (
                self.t("Znaki nad postaciami", "Marks above people"),
                self.t(
                    "! – ma zadanie, srebrny ? – w toku, złoty ? – do oddania, !? – ma i do oddania.",
                    "! – has a quest, silver ? – goes on, gold ? – to hand in, !? – both.",
                ),
                g.all.marks,
                Act::Marks,
            ),
            (
                self.t("Minimapa", "Small map"),
                self.t(
                    "W prawym górnym rogu. Strzałki na brzegu prowadzą do osób ze znakiem. + i - przybliża i oddala, * przywraca.",
                    "In the upper right corner. Arrows at its edge lead to people with a mark. + and - zoom, * resets.",
                ),
                g.all.chart,
                Act::Chart,
            ),
            (
                self.t("Dźwięki zadań", "Quest sounds"),
                self.t("Gdy podejmujesz zadanie i gdy je kończysz.", "When you take a quest and when you finish it."),
                g.all.sounds,
                Act::Sounds,
            ),
            (
                self.t("Własne powiązania", "Own links"),
                self.t("Przycisk na pergaminie do łączenia zadań.", "A button on the paper that connects quests."),
                g.all.own,
                Act::Own,
            ),
        ];
        // Before which row
        let heads = [(0, self.t("Ile zdradzać", "How much to tell")), (3, self.t("Podczas gry", "While playing")), (7, self.t("Dodatki", "More"))];
        let (row, head) = ((50.0 * s).round(), (34.0 * s).round());
        // Never wider than the place beside the left column: what is too long goes on in the next line
        let around = 34.0 * s + 2.0 * edge;
        let text = rows.iter().map(|r| d.width(Font::Text, r.0).max(d.width(Font::Small, r.1))).fold(0.0, f32::max).min(right - left - around);
        let w = text + around;
        // The sum of the words differs from the whole line by a rounding
        let what: Vec<Vec<String>> = rows.iter().map(|r| d.wrap(Font::Small, text + 0.5, r.1)).collect();
        let line = (18.0 * s).round();
        let more: usize = what.iter().map(|l| l.len() - 1).sum();
        let r = Rect::new(
            (right - w).round(),
            top.round(),
            w.round(),
            (row * rows.len() as f32 + line * more as f32 + head * heads.len() as f32 + 2.0 * edge - 8.0 * s).round(),
        );
        self.panel = r;
        d.panel(r, 1.0);
        self.hot.push((r, Act::Nothing));
        let mut y = r.y + edge;
        for (k, (name, _, on, act)) in rows.into_iter().enumerate() {
            let row = row + line * (what[k].len() - 1) as f32;
            if let Some((_, text)) = heads.iter().find(|h| h.0 == k) {
                d.text(r.x + edge, y + 16.0 * s, Font::Tab, pal().active, text);
                y += head;
            }
            let t = Rect::new(r.x + edge - 8.0 * s, y - 4.0 * s, r.w - 2.0 * edge + 16.0 * s, row);
            let hover = self.over(t, i);
            if on || hover {
                d.light(t, if on { faded(pal().active, 0.25) } else { pal().hover });
            }
            let dot = if on { d.atlas.dot } else { d.atlas.dot_open };
            d.centered(t.x + 16.0 * s, t.y + 16.0 * s, dot, 1.0, if on { pal().active } else { pal().weak });
            d.text(t.x + 34.0 * s, t.y + 21.0 * s, Font::Text, if on || hover { rgb(0xffffff) } else { pal().text }, name);
            for (n, l) in what[k].iter().enumerate() {
                d.text(t.x + 34.0 * s, t.y + 40.0 * s + line * n as f32, Font::Small, pal().weak, l);
            }
            self.hot.push((t, act));
            y += row;
        }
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
        let piece = (r.h * r.h / height.max(1.0)).max(30.0 * s).min(r.h).round();
        self.areas.push(Area { r, id, most, piece });
        if most > 0.0 {
            let w = (7.0 * s).round().max(4.0);
            d.clip = r;
            d.scrollbar(Rect::new(r.right() - w - 1.0, r.y, w, r.h), (r.y + (r.h - piece) * v / most).round(), piece);
            // Easier to hit than it is wide
            let wide = (16.0 * s).round();
            self.hot.push((Rect::new(r.right() - wide, r.y, wide, r.h), Act::Bar(id)));
        }
    }

    // ------------------------------------------------------------------ while playing

    /// The tracked quest, compass, marks and map, when the window is closed.
    #[allow(clippy::too_many_arguments)]
    pub fn overlay(&mut self, g: &Game, atlas: &Atlas, w: f32, h: f32, dt: f32, tracker: bool, out: Vec<Vertex>) -> Vec<Vertex> {
        self.time += dt;
        let s = atlas.scale;
        let written = std::mem::take(&mut self.written);
        let mut d = Draw { atlas, out, clip: Rect::new(0.0, 0.0, w, h), written: written.as_deref() };
        self.recent = self.recent.map(|r| (r.0, r.1 - dt)).filter(|r| r.1 > 0.0);
        self.ground.clear();
        self.draw_around(&mut d, g, w);
        self.draw_chart(&mut d, g, w, dt);
        let tracked = g.all.heroes[g.hero].tracked.as_ref().filter(|_| tracker);
        if let Some(t) = tracked.and_then(|title| g.topics.iter().find(|t| t.title == *title)) {
            let (x, mut y) = (24.0 * s, 0.16 * h);
            d.text(x, y, Font::Track, pal().active, &t.title);
            for l in d.wrap(Font::Track, 370.0 * s, &crate::views::lines_of(t.entries.last().map_or("", |e| e))).iter().take(5) {
                y += 26.0 * s;
                d.text(x, y, Font::Track, rgb(0xf4f0e6), l);
            }
        }
        d.out
    }
}

/// Newest first. Quests without a time come in the order of the chapters.
pub fn ordered(list: &[Seen]) -> Vec<usize> {
    let mut l: Vec<&Seen> = list.iter().collect();
    l.sort_by_key(|q| (q.state, std::cmp::Reverse(q.last), q.quest.chapter, q.id));
    l.iter().map(|q| q.id).collect()
}

/// Who gives quests, by name, with their quests. Whoever waits for something comes first.
pub fn people<'a, 'b>(list: &'b [Seen<'a>]) -> Vec<(&'b str, Vec<&'b Seen<'a>>)> {
    let mut all: std::collections::BTreeMap<String, (&str, Vec<&Seen>)> = Default::default();
    for q in list.iter().filter(|q| !q.quest.who.is_empty()) {
        all.entry(q.quest.who.to_lowercase()).or_insert((&q.quest.who, vec![])).1.push(q);
    }
    let mut all: Vec<_> = all.into_values().collect();
    for p in &mut all {
        p.1.sort_by_key(|q| (q.state, std::cmp::Reverse(q.last), q.quest.chapter, q.id));
    }
    // Stable: the names stay in their order
    all.sort_by_key(|p| p.1[0].state != State::Active);
    all
}

/// The four quests with the newest thoughts, and when these came. Quests from before the plugin have no time.
pub fn latest<'a, 'b>(list: &'b [Seen<'a>]) -> Vec<(&'b Seen<'a>, When)> {
    let mut l: Vec<(&Seen, When)> = list.iter().filter_map(|q| Some((q, q.thoughts.iter().filter_map(|t| t.when).max_by_key(|w| w.number)?))).collect();
    l.sort_by_key(|t| std::cmp::Reverse(t.1.number));
    l.truncate(4);
    l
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
