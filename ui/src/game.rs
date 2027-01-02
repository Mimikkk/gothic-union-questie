//! What the player knows: the journal of the game, joined with what was read from the scripts.
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord, Serialize, Deserialize)]
pub enum State {
    Active,
    Done,
    Failed,
    Closed,
    Unknown,
}

impl State {
    /// Status of a topic in the engine.
    pub fn of(status: i32) -> State {
        match status {
            2 => State::Done,
            3 => State::Failed,
            4 => State::Closed,
            _ => State::Active,
        }
    }
}

/// A quest of the scripts, or a topic that the scripts did not show.
#[derive(Clone, Default)]
pub struct Quest {
    pub code: String,
    pub title: String,
    pub place: String,
    /// 0 = not known
    pub chapter: i32,
    /// One bit for each side that can begin it
    pub sides: u32,
    pub who: String,
    pub icon: usize,
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Link {
    Opens,
    Finishes,
    Tells,
    Together,
}

#[derive(Default)]
pub struct Web {
    pub sides: Vec<(String, Vec<i32>)>,
    pub quests: Vec<Quest>,
    pub threads: Vec<(usize, usize, Link)>,
    /// Dialogs that begin a quest
    pub dialogs: Vec<(usize, String)>,
    /// Jobs below a quest: the variable that keeps the state, then the dialogs that begin it
    pub jobs: Vec<Vec<String>>,
    places: Vec<(String, String)>,
    /// From the name of a place as it is shown to the one that is written into a save: the same in every language
    keys: HashMap<String, String>,
}

impl Web {
    pub fn parse(game: &str, text: &str, icons: &[String]) -> Web {
        let mut w = Web { places: places(game), ..Default::default() };
        for l in text.lines() {
            let f: Vec<&str> = l.split('\t').collect();
            let int = |i: usize| f.get(i).and_then(|x| x.parse::<i32>().ok()).unwrap_or(0);
            match f[0] {
                "G" => {
                    w.sides = f[1..]
                        .iter()
                        .filter_map(|s| s.split_once('='))
                        .map(|(n, g)| (n.into(), g.split('+').filter_map(|x| x.parse().ok()).collect()))
                        .collect()
                }
                "Q" if f.len() > 9 => w.quests.push(Quest {
                    code: f[1].into(),
                    title: f[2].into(),
                    place: if f[3].starts_with('~') { String::new() } else { f[3].into() },
                    chapter: int(4),
                    sides: int(5) as u32,
                    who: f[6].into(),
                    icon: icons.iter().position(|i| i == f[7]).unwrap_or(0),
                    x: int(8) as f32,
                    y: int(9) as f32,
                }),
                "J" => w.jobs.push(f[1..].iter().map(|n| n.to_string()).collect()),
                "D" => w.dialogs.extend(f[2..].iter().map(|n| (int(1) as usize, n.to_string()))),
                "T" => {
                    w.threads.push((int(1) as usize, int(2) as usize, [Link::Opens, Link::Finishes, Link::Tells, Link::Together][int(3).clamp(0, 3) as usize]))
                }
                _ => {}
            }
        }
        w
    }

    /// Names of places and sides for a game that is not Polish.
    pub fn english(&mut self) {
        let names: HashMap<&str, &str> =
            include_str!("../../data/names-en.txt").lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once(" = ")).collect();
        let places = self.quests.iter_mut().map(|q| &mut q.place).chain(self.places.iter_mut().map(|p| &mut p.1));
        let mut keys = HashMap::new();
        for name in places.chain(self.sides.iter_mut().map(|s| &mut s.0)) {
            if let Some(n) = names.get(name.as_str()) {
                keys.entry(n.to_string()).or_insert(name.clone());
                *name = n.to_string();
            }
        }
        self.keys = keys;
    }

    fn key<'a>(&'a self, place: &'a str) -> &'a str {
        self.keys.get(place).map_or(place, |k| k)
    }
}

/// Beginning of a waypoint and the name of its place, the longest first.
fn places(game: &str) -> Vec<(String, String)> {
    let text = match game {
        "g1" => include_str!("../../data/places-g1.txt"),
        "g2" => include_str!("../../data/places-g2.txt"),
        "archolos" => include_str!("../../data/places-archolos.txt"),
        _ => "",
    };
    let line = |l: &str| {
        let (a, b) = l.split_once(" = ")?;
        Some((a.trim().to_string(), b.rsplit_once(',')?.0.trim().to_string()))
    };
    let mut all: Vec<_> = text.lines().filter(|l| !l.starts_with(['#', '@'])).filter_map(line).collect();
    all.sort_by_key(|p| std::cmp::Reverse(p.0.len()));
    all
}

/// Quests that can begin in a place now, without anything that the player has not asked for.
pub struct Hint {
    pub place: String,
    /// The hero has been there. Otherwise it is only a "?" in the web, without a name and a number
    pub found: bool,
    pub quests: Vec<usize>,
}

/// Second line of what lies next to a save, before the places
const PLACES: &str = "places";

/// A topic as the game has it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Topic {
    pub title: String,
    /// Name of its constant in the scripts, the same in every language
    pub code: String,
    pub note: bool,
    pub status: i32,
    pub entries: Vec<String>,
}

/// When a thought came. The game does not keep that.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct When {
    pub number: u32,
    pub day: i32,
    pub hour: i32,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Hero {
    pub id: u32,
    /// From an older version, where a hero could be named. Only kept, so that nothing gets lost
    pub name: String,
    pub guild: i32,
    pub chapter: i32,
    pub day: i32,
    /// The journal of the last save
    pub topics: Vec<Topic>,
    /// By title and text of a thought
    pub times: HashMap<String, When>,
    pub next: u32,
    /// Threads that the player has made, by title
    pub threads: Vec<(String, String)>,
    /// How much was told about a quest that is not known, by title
    pub told: HashMap<String, u8>,
    pub tracked: Option<String>,
}

impl Hero {
    fn key(title: &str, text: &str) -> String {
        format!("{title}\n{text}")
    }
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Heroes {
    pub heroes: Vec<Hero>,
    /// What the window looked like
    pub view: u8,
    /// Another name than in older versions, which wrote down their default although nobody had chosen it
    #[serde(rename = "hints")]
    pub spoilers: u8,
    /// The player wants to draw threads
    pub own: bool,
    /// While playing, all of it off until the player wants it: the strip with the directions, and the marks above people
    pub compass: bool,
    pub marks: bool,
    /// The small map in the corner
    pub chart: bool,
    /// How much closer the player wants it than usual
    pub zoom: f32,
    /// When a quest is taken and when one is done
    pub sounds: bool,
    /// How much of the room the paper has in each view, 0 = as usual
    pub paper: Vec<f32>,
    /// Views in which the paper has a page of its own, one bit for each
    pub apart: u32,
    /// States that are folded up in the journal, one bit for each of `STATES`
    pub folded: u32,
}

/// What can be heard. Several changes at once are one sound, and the better news wins.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub enum Sound {
    #[default]
    None,
    Accept,
    Complete,
}

impl Default for Heroes {
    fn default() -> Heroes {
        Heroes {
            heroes: vec![],
            view: 0,
            spoilers: 0,
            own: false,
            compass: false,
            marks: false,
            chart: false,
            zoom: 1.0,
            sounds: false,
            paper: vec![],
            apart: 0,
            folded: 0b01110,
        }
    }
}

/// Where the hero is in the game now.
#[derive(Clone, Copy, Default)]
pub struct Now {
    pub guild: i32,
    pub chapter: i32,
    pub day: i32,
    pub hour: i32,
    pub minute: i32,
}

pub struct Thought<'a> {
    pub text: &'a str,
    pub when: Option<When>,
}

/// A quest as it may be shown.
pub struct Seen<'a> {
    pub id: usize,
    pub quest: &'a Quest,
    pub state: State,
    /// The journal has it
    pub known: bool,
    pub thoughts: Vec<Thought<'a>>,
    /// Newest thought, 0 = from before the plugin
    pub last: u32,
}

pub struct Note<'a> {
    pub title: &'a str,
    pub thoughts: Vec<Thought<'a>>,
}

pub struct Game {
    pub web: Web,
    pub now: Now,
    pub file: Option<PathBuf>,
    pub all: Heroes,
    /// Place in `all`
    pub hero: usize,
    pub topics: Vec<Topic>,
    /// Quest of each topic, None = a note
    link: Vec<Option<usize>>,
    /// Quests that came after those of the scripts
    base: usize,
    /// A thought that has just come
    pub fresh: Option<(usize, String)>,
    synced: bool,
    /// The next journal is what a new game begins with
    begins: bool,
    sound: Sound,
    /// States of the jobs when they were last told, empty = not yet since a load
    jobs: Vec<i32>,
    /// Quests that can begin at this moment
    pub ready: Vec<bool>,
    /// Where the hero is
    pub here: String,
    /// Places where the hero has been, by their keys. They belong to the save, see `progress`
    found: Vec<String>,
}

impl Game {
    pub fn new(web: Web, file: Option<PathBuf>) -> Game {
        let bytes = file.as_deref().and_then(|f| std::fs::read(f).ok());
        let read = bytes.as_ref().and_then(|b| serde_json::from_slice(b).ok());
        // A file that cannot be read is put aside, not written over
        if let (Some(_), None, Some(f)) = (&bytes, &read, &file) {
            let _ = std::fs::rename(f, f.with_extension("broken"));
        }
        let mut all: Heroes = read.unwrap_or_default();
        all.heroes.retain(|h| h.id > 0);
        let base = web.quests.len();
        let mut g = Game {
            web,
            now: Now::default(),
            file,
            all,
            hero: 0,
            topics: vec![],
            link: vec![],
            base,
            fresh: None,
            synced: false,
            begins: false,
            sound: Sound::None,
            jobs: vec![],
            ready: vec![],
            here: String::new(),
            found: vec![],
        };
        g.new_hero();
        g
    }

    /// Somebody who has not been seen before. Only kept when saved.
    pub fn new_hero(&mut self) {
        // One that never got a journal is used again
        self.all.heroes.retain(|h| !h.topics.is_empty());
        // The time, so that a number is never given twice: saves of somebody who is not in the file any more may still exist
        let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_secs() as u32);
        let id = time.max(self.all.heroes.iter().map(|h| h.id).max().unwrap_or(0) + 1);
        self.all.heroes.push(Hero { id, next: 1, ..Default::default() });
        self.hero = self.all.heroes.len() - 1;
        self.fresh = None;
        self.synced = false;
        self.begins = false;
        self.sound = Sound::None;
        self.jobs.clear();
        self.here.clear();
        self.found.clear();
    }

    /// A new hero with an empty journal. What the scripts write into it before the player can do anything makes no sound.
    pub fn new_game(&mut self) {
        self.new_hero();
        self.journal(vec![]);
        self.begins = true;
    }

    /// The sound for what has changed, only once.
    pub fn take_sound(&mut self) -> Sound {
        let sound = std::mem::take(&mut self.sound);
        if self.all.sounds {
            sound
        } else {
            Sound::None
        }
    }

    /// Compares a journal with the one from before.
    fn listen(&self, topics: &[Topic]) -> Sound {
        let before: std::collections::HashMap<&str, State> = self.topics.iter().filter(|t| !t.note).map(|t| (t.title.as_str(), State::of(t.status))).collect();
        let change = |t: &Topic| match (before.get(t.title.as_str()), State::of(t.status)) {
            (Some(State::Done), _) => Sound::None,
            (_, State::Done) => Sound::Complete,
            (None, State::Active) => Sound::Accept,
            _ => Sound::None,
        };
        topics.iter().filter(|t| !t.note).map(change).max().unwrap_or_default()
    }

    /// The states of the jobs now. The journal says nothing about them, so they have to be heard on their own.
    /// Together with a quest that changes at the same time it is still one sound.
    pub fn hear_jobs(&mut self, now: &[i32]) {
        if self.jobs.len() == now.len() {
            let change = |(&was, &is): (&i32, &i32)| match (was, is) {
                _ if was == is => Sound::None,
                (_, 1) => Sound::Accept,
                (1, 2) => Sound::Complete,
                _ => Sound::None,
            };
            let sound = self.jobs.iter().zip(now).map(change).max().unwrap_or_default();
            self.sound = self.sound.max(sound);
        }
        self.jobs = now.to_vec();
    }

    /// What lies next to a save: the number of the hero, and the places where they have been. A save thus never knows
    /// more than its hero did. Older versions wrote only the number, and they still find it in here.
    pub fn progress(&self) -> String {
        let mut out = format!("{}\n{PLACES}\n", self.all.heroes[self.hero].id);
        self.found.iter().for_each(|p| out += &format!("{p}\n"));
        out
    }

    /// Loads a save. `text` is what `progress` gave for it, empty for one from before the plugin.
    pub fn load(&mut self, text: &str, topics: &[Topic]) {
        let mut lines = text.lines().map(str::trim);
        let id = lines.next().and_then(|l| l.parse().ok()).unwrap_or(0);
        self.load_hero(id, topics);
        self.jobs.clear();
        self.here.clear();
        self.found.clear();
        if lines.next() == Some(PLACES) {
            self.found = lines.filter(|l| !l.is_empty()).map(String::from).collect();
            return;
        }
        // From before places were written down: the hero has been where the quests of the journal are
        for q in self.link.clone().into_iter().flatten() {
            let place = self.web.quests[q].place.clone();
            self.discover(&place);
        }
    }

    /// True when the hero has not been there before.
    fn discover(&mut self, place: &str) -> bool {
        let key = self.web.key(place).to_string();
        let new = !key.is_empty() && !self.found.contains(&key);
        if new {
            self.found.push(key);
        }
        new
    }

    pub fn has_found(&self, place: &str) -> bool {
        let key = self.web.key(place);
        self.found.iter().any(|f| f == key)
    }

    /// The hero of a save. 0 = the save does not say: whoever has the longest journal that fits.
    pub fn load_hero(&mut self, id: u32, topics: &[Topic]) {
        let shared = |h: &Hero| {
            let here: usize = topics.iter().map(|t| t.entries.iter().filter(|e| h.times.contains_key(&Hero::key(&t.title, e))).count()).sum();
            let there: usize = h.topics.iter().map(|t| t.entries.len()).sum();
            let mine: usize = topics.iter().map(|t| t.entries.len()).sum();
            // The beginning or the continuation of the other
            if here > 0 && here == there.min(mine) {
                here
            } else {
                0
            }
        };
        let found = if id > 0 {
            self.all.heroes.iter().position(|h| h.id == id)
        } else {
            (0..self.all.heroes.len()).filter(|&i| shared(&self.all.heroes[i]) > 0).max_by_key(|&i| shared(&self.all.heroes[i]))
        };
        match found {
            Some(i) => {
                self.hero = i;
                self.fresh = None;
                self.synced = false;
                self.begins = false;
                self.sound = Sound::None;
            }
            None => {
                self.new_hero();
                if id > 0 {
                    self.all.heroes[self.hero].id = id;
                }
            }
        }
        self.journal(topics.to_vec());
    }

    pub fn me(&self) -> &Hero {
        &self.all.heroes[self.hero]
    }

    pub fn me_mut(&mut self) -> &mut Hero {
        &mut self.all.heroes[self.hero]
    }

    /// The whole journal, whenever something has changed in it.
    pub fn journal(&mut self, topics: Vec<Topic>) {
        let now = self.now;
        let first = !self.synced;
        self.synced = true;
        // Neither a load nor the beginning of a game is news
        let quiet = std::mem::take(&mut self.begins) || first;
        if !quiet {
            self.sound = self.sound.max(self.listen(&topics));
        }
        let hero = &mut self.all.heroes[self.hero];
        let new_one = hero.times.is_empty();
        let mut fresh = None;
        for (i, t) in topics.iter().enumerate() {
            for e in &t.entries {
                let key = Hero::key(&t.title, e);
                if hero.times.contains_key(&key) {
                    continue;
                }
                // Entries from before the plugin have no time
                let number = if first && new_one { 0 } else { hero.next };
                hero.times.insert(key, When { number, day: now.day, hour: now.hour });
                if number > 0 {
                    hero.next += 1;
                    fresh = Some((i, e.clone()));
                }
            }
        }
        hero.guild = now.guild;
        hero.chapter = now.chapter;
        hero.day = now.day;
        self.topics = topics;
        self.connect();
        if let Some((i, text)) = fresh.filter(|_| !first) {
            if let Some(q) = self.link[i] {
                self.fresh = Some((q, text));
            }
        }
        // The one who is followed is over
        let hero = &mut self.all.heroes[self.hero];
        if let Some(t) = &hero.tracked {
            if !self.topics.iter().any(|x| x.title == *t && State::of(x.status) == State::Active) {
                hero.tracked = None;
            }
        }
    }

    /// Finds the quest of each topic. One that the scripts did not show gets a place below the others.
    fn connect(&mut self) {
        self.web.quests.truncate(self.base);
        let topics = &self.topics;
        let q = &mut self.web.quests;
        let bottom = q.iter().map(|x| x.y).fold(0.0, f32::max) + if q.is_empty() { 0.0 } else { 260.0 };
        self.link = topics
            .iter()
            .map(|t| {
                if t.note {
                    return None;
                }
                let found = q.iter().position(|x| !t.code.is_empty() && x.code == t.code).or_else(|| q.iter().position(|x| x.title == t.title));
                Some(found.unwrap_or_else(|| {
                    let n = q.len() - self.base;
                    q.push(Quest {
                        code: t.code.clone(),
                        title: t.title.clone(),
                        icon: n,
                        x: (n % 16) as f32 * 215.0,
                        y: bottom + (n / 16) as f32 * 200.0,
                        ..Default::default()
                    });
                    q.len() - 1
                }))
            })
            .collect();
        // The words of the game, not those of the file
        for (t, l) in self.topics.iter().zip(&self.link) {
            if let Some(l) = l {
                self.web.quests[*l].title = t.title.clone();
            }
        }
    }

    fn thoughts<'a>(&'a self, t: &'a Topic) -> Vec<Thought<'a>> {
        let h = self.me();
        t.entries.iter().map(|e| Thought { text: e, when: h.times.get(&Hero::key(&t.title, e)).copied().filter(|w| w.number > 0) }).collect()
    }

    /// The side of the hero, when there is one.
    pub fn side(&self) -> Option<usize> {
        let g = self.me().guild;
        self.web.sides.iter().position(|s| s.1.contains(&g))
    }

    /// The journal has this quest.
    pub fn knows(&self, quest: usize) -> bool {
        self.link.contains(&Some(quest))
    }

    /// The journal has it, and it is not over.
    pub fn goes_on(&self, quest: usize) -> bool {
        self.topics.iter().zip(&self.link).any(|(t, l)| *l == Some(quest) && State::of(t.status) == State::Active)
    }

    pub fn chapter(&self) -> i32 {
        self.me().chapter.max(1)
    }

    /// The only way to the quests: all views use it, so that nothing hidden can get out.
    pub fn quests(&self, spoilers: u8) -> Vec<Seen<'_>> {
        let mut topic: Vec<Option<usize>> = vec![None; self.web.quests.len()];
        for (i, l) in self.link.iter().enumerate() {
            if let Some(l) = l {
                topic[*l] = Some(i);
            }
        }
        let side = self.side();
        let mut out = vec![];
        for (id, quest) in self.web.quests.iter().enumerate() {
            if let Some(t) = topic[id] {
                let t = &self.topics[t];
                let thoughts = self.thoughts(t);
                let last = thoughts.iter().filter_map(|x| x.when).map(|w| w.number).max().unwrap_or(0);
                out.push(Seen { id, quest, state: State::of(t.status), known: true, thoughts, last });
            } else if spoilers == 2 {
                let closed = side.is_some_and(|s| quest.sides != 0 && quest.sides & 1 << s == 0);
                out.push(Seen { id, quest, state: if closed { State::Closed } else { State::Unknown }, known: false, thoughts: vec![], last: 0 });
            }
        }
        out
    }

    /// What can begin now, by place. Only quests that are neither known nor shown.
    pub fn hints(&self, spoilers: u8) -> Vec<Hint> {
        if spoilers != 1 {
            return vec![];
        }
        let shown = self.quests(spoilers);
        let mut out: Vec<Hint> = vec![];
        for (id, q) in self.web.quests.iter().enumerate().take(self.base) {
            if !self.ready.get(id).copied().unwrap_or(false) || shown.iter().any(|s| s.id == id) {
                continue;
            }
            match out.iter_mut().find(|h| h.place == q.place) {
                Some(h) => h.quests.push(id),
                None => out.push(Hint { place: q.place.clone(), found: self.has_found(&q.place), quests: vec![id] }),
            }
        }
        out
    }

    /// How many quests each side can still find: in the chapters until now, or in all with full spoilers.
    pub fn left(&self, spoilers: u8) -> Vec<(String, usize)> {
        let known: Vec<usize> = self.quests(0).iter().filter(|q| q.known).map(|q| q.id).collect();
        let last = if spoilers == 2 { i32::MAX } else { self.chapter() };
        let open = |s: usize| {
            self.web.quests[..self.base].iter().enumerate().filter(|(i, q)| q.chapter <= last && q.sides & 1 << s != 0 && !known.contains(i)).count()
        };
        self.web.sides.iter().enumerate().map(|(s, side)| (side.0.clone(), open(s))).collect()
    }

    /// The hero is near this waypoint. True when they have never been in its place before.
    pub fn walk(&mut self, waypoint: &str) -> bool {
        let w = waypoint.to_uppercase();
        let place = self.web.places.iter().find(|p| w.starts_with(&p.0)).map_or(String::new(), |p| p.1.clone());
        let new = self.discover(&place);
        self.here = place;
        new
    }

    pub fn notes(&self) -> Vec<Note<'_>> {
        self.topics.iter().filter(|t| t.note).map(|t| Note { title: &t.title, thoughts: self.thoughts(t) }).collect()
    }

    /// What is shown without spoilers, compared with a journal: one line for each difference. For tests.
    pub fn differences(&self, journal: &[Topic]) -> Vec<String> {
        let mut out = vec![];
        let texts = |t: &[Thought]| t.iter().map(|x| x.text.to_string()).collect::<Vec<_>>();
        let (quests, notes) = (self.quests(0), self.notes());
        for t in journal {
            let found = if t.note {
                notes.iter().find(|n| n.title == t.title).map(|n| (None, texts(&n.thoughts)))
            } else {
                quests.iter().find(|q| q.known && q.quest.title == t.title).map(|q| (Some(q.state), texts(&q.thoughts)))
            };
            let Some((state, entries)) = found else {
                out.push(format!("'{}' is missing", t.title));
                continue;
            };
            if state.is_some_and(|s| s != State::of(t.status)) {
                out.push(format!("'{}' is {:?}, not {:?}", t.title, state.unwrap(), State::of(t.status)));
            }
            if entries != t.entries {
                out.push(format!("'{}' has other entries: {} of {}", t.title, entries.len(), t.entries.len()));
            }
        }
        let shown = quests.iter().filter(|q| q.known).count() + notes.len();
        if shown != journal.len() {
            out.push(format!("{shown} topics are shown, {} are in the journal", journal.len()));
        }
        out
    }

    /// Writes all heroes. A journal without anything is not worth it.
    pub fn save(&mut self) {
        let now = self.now;
        let topics = self.topics.clone();
        if topics.is_empty() {
            return;
        }
        let hero = self.me_mut();
        hero.topics = topics;
        (hero.guild, hero.chapter, hero.day) = (now.guild, now.chapter, now.day);
        self.write();
    }

    pub fn write(&self) {
        let Some(file) = &self.file else { return };
        let Ok(bytes) = serde_json::to_vec(&self.all) else { return };
        replace(file, &bytes);
    }
}

/// Never leaves half a file behind.
fn replace(file: &Path, bytes: &[u8]) {
    if let Some(d) = file.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let new = file.with_extension("new");
    if std::fs::write(&new, bytes).is_ok() {
        let _ = std::fs::rename(&new, file);
    }
}
