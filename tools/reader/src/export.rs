//! Writes what the plugin needs to know about a game: quests, threads, and the place of each quest in the web.
//! The places are worked out here once, so that a quest never moves.
use crate::model::*;
use crate::places::Start;
use crate::report::Placed;
use crate::threads::*;
use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::Path;

/// Pictures by parts of the title. The first one that fits counts.
const PICTURES: &[(&str, &[&str])] = &[
    ("dragon", &["smok", "smocz"]),
    ("hood", &["poszukiwacz", "nekromant", "xardas", "kruk", "śniąc", "szaman", "duch", "cmentarz", "strażnika umar", "kult"]),
    ("eye", &["oko", "obserw", "szpieg", "śledz", "ślad", "zagin", "gdzie", "zagub", "znik"]),
    ("book", &["księg", "książk", "almanach", "bibliotek", "tablic", "dokument", "zapisk", "klasztor", "magow", "mapa"]),
    ("letter", &["list", "wiadomoś", "wieśc", "dowod", "posłan", "raport", "zlecen"]),
    ("herb", &["ziel", "ziół", "zioł", "roślin", "aloes", "grzyb", "przepis", "receptur", "mikstur"]),
    (
        "claw",
        &[
            "zębacz",
            "polowan",
            "bestie",
            "wilk",
            "brzytw",
            "węż",
            "szczur",
            "pazur",
            "pełzacz",
            "wilcz",
            "zwierz",
            "szpon",
            "róg",
            "rogi",
            "cieniostwor",
            "owiec",
            "trol",
        ],
    ),
    ("sword", &["miecz", "broń", "bronią", "wojownik", "wyzwanie", "ork", "stal", "trening", "zabój", "morder", "bandyt", "walk", "kusz", "ostrz"]),
    ("bow", &["łuk", "futr", "myśliw", "skór", "strzał"]),
    ("ring", &["pierścień", "amulet", "kamie", "klejnot", "skarb"]),
    ("cup", &["puchar", "wino", "wina", "gorzałk", "grog", "bimber", "napój", "piw", "misa", "do dna", "trunk"]),
    ("pot", &["gulasz", "kiełbas", "mięso", "głód", "głodn", "jedzen", "zup", "ryb", "kuchar"]),
    ("turnip", &["rzep", "farm", "pole", "pastwisk"]),
    ("shirt", &["ubiór", "zbroj", "strój", "szat", "ubran", "laska"]),
    ("helm", &["straż", "warta", "obóz", "obozu", "paladyn", "milicj", "żołnierz"]),
    ("chain", &["więzien", "niewoln", "uratow", "uciecz", "ucieczk", "uwoln", "wydostać", "wygna"]),
    ("sextant", &["okręt", "statek", "statku", "sekstans", "kompas", "żegl", "rejs", "wrak", "załog", "pirac", "morz", "latarn", "plaż"]),
    ("coin", &["złot", "dług", "kupieck", "kupc", "czynsz", "handl", "pieni", "klient", "udział", "interes", "monet"]),
    ("crate", &["dostaw", "paczk", "paczusz", "skrzyni", "towar", "ładun", "drewno", "magazyn"]),
    ("key", &["klucz", "wytrych", "wejdź", "dostać", "drog", "portal", "drzwi", "zamek"]),
    ("mask", &["fałsz", "złodziej", "kradzież", "oszust", "afera", "tajemn", "sprawa", "zdrajc"]),
    ("hammer", &["czeladnik", "kuźni", "kowal", "naprawi", "budow", "narzędz"]),
    ("pick", &["kopal", "kopacz", "rud", "górnik", "węgl"]),
    ("flame", &["ogni", "ogień", "świąty", "kaplicz", "błogosł", "modlit", "klątw", "gwiazd", "run", "magi"]),
    ("pan", &["pateln"]),
];
/// The rest gets one of these, always the same for the same title
const OTHER: &[&str] = &["gate", "letter", "mask", "coin", "key", "book", "sword", "hood"];

fn picture(title: &str) -> &'static str {
    let t = title.to_lowercase();
    let found = PICTURES.iter().find(|p| p.1.iter().any(|w| t.contains(w))).map(|p| p.0);
    found.unwrap_or_else(|| OTHER[t.bytes().map(usize::from).sum::<usize>() % OTHER.len()])
}

/// Room for one quest: the circle, its thoughts above and up to three lines below.
const CELL: (f32, f32) = (206.0, 196.0);

struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() >> 11) as usize % n
    }

    fn part(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// Room between two places, and for the name above one.
const GAP: f32 = 110.0;
const NAME: f32 = 90.0;

/// Quests of one place, in rows. Every second row is moved by half a cell.
struct Island {
    quests: Vec<usize>,
    columns: usize,
    /// Size and middle
    w: f32,
    h: f32,
    x: f32,
    y: f32,
    chapter: f32,
    region: String,
}

impl Island {
    fn cells(&self) -> usize {
        self.columns * self.quests.len().div_ceil(self.columns)
    }

    fn at(&self, cell: usize) -> (f32, f32) {
        let (c, r) = (cell % self.columns, cell / self.columns);
        let rows = self.quests.len().div_ceil(self.columns);
        // The last row stays in the middle
        let left = self.quests.len() - r * self.columns;
        let short = if r + 1 == rows { (self.columns - left.min(self.columns)) as f32 / 2.0 } else { 0.0 };
        let wide = if rows > 1 { r % 2 } else { 0 } as f32 * 0.5;
        (self.x - self.w / 2.0 + (c as f32 + short + wide + 0.5) * CELL.0, self.y - self.h / 2.0 + NAME + (r as f32 + 0.4) * CELL.1)
    }
}

/// How much two islands lie over each other, 0 = there is the gap between them.
fn over(a: &Island, b: &Island) -> (f32, f32) {
    let dx = (a.w + b.w) / 2.0 + GAP - (a.x - b.x).abs();
    let dy = (a.h + b.h) / 2.0 + GAP * 0.5 - (a.y - b.y).abs();
    if dx > 0.0 && dy > 0.0 {
        (dx, dy)
    } else {
        (0.0, 0.0)
    }
}

/// Every place is an island of its own. Islands with threads between them lie close, chapters go from left to right.
/// Then the quests of each island change places until the threads are short. Nothing can overlap.
fn layout(places: &[Placed], links: &BTreeMap<(usize, usize), Link>) -> Vec<(f32, f32)> {
    let n = places.len();
    let mut by: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, p) in places.iter().enumerate() {
        by.entry(&p.name).or_default().push(i);
    }
    let mut islands: Vec<Island> = by
        .into_iter()
        .map(|(name, mut quests)| {
            quests.sort_by_key(|&q| (places[q].chapter, q));
            let count = quests.len();
            let columns = ((count as f32 * 1.35).sqrt().round() as usize).clamp(1, count);
            let rows = count.div_ceil(columns);
            let chapter = quests.iter().map(|&q| places[q].chapter as f32).sum::<f32>() / count as f32;
            let half = if rows > 1 { 0.5 } else { 0.0 };
            let region = name.split(',').next().unwrap().to_string();
            Island { quests, columns, w: (columns as f32 + half) * CELL.0, h: NAME + rows as f32 * CELL.1, x: 0.0, y: 0.0, chapter, region }
        })
        .collect();
    let home: Vec<usize> = (0..n).map(|q| islands.iter().position(|i| i.quests.contains(&q)).unwrap()).collect();
    let m = islands.len();
    let mut pull = vec![vec![0.0f32; m]; m];
    for (&(a, b), l) in links {
        let w = if matches!(l, Link::Opens | Link::Finishes) { 1.0 } else { 0.6 };
        pull[home[a]][home[b]] += w;
        pull[home[b]][home[a]] += w;
    }
    for a in 0..m {
        for b in 0..m {
            if a != b && islands[a].region == islands[b].region {
                pull[a][b] += 1.5;
            }
        }
    }
    let area: f32 = islands.iter().map(|i| (i.w + GAP) * (i.h + GAP * 0.5)).sum();
    let (wide, high) = ((area * 1.6).sqrt() * 1.12, (area / 1.6).sqrt() * 1.12);
    // Chapters in the order of their room
    let mut order: Vec<usize> = (0..m).collect();
    order.sort_by(|&a, &b| islands[a].chapter.total_cmp(&islands[b].chapter));
    let mut wish = vec![0.0; m];
    let mut used = 0.0;
    for &i in &order {
        let part = islands[i].w * islands[i].h / islands.iter().map(|i| i.w * i.h).sum::<f32>();
        wish[i] = (used + part / 2.0 - 0.5) * wide;
        used += part;
    }
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    for i in 0..m {
        (islands[i].x, islands[i].y) = (wish[i], (random.part() - 0.5) * high);
    }
    const STEPS: usize = 1_500_000;
    for step in 0..STEPS {
        let t = 1.0 - step as f32 / STEPS as f32;
        let a = random.below(m);
        let old = (islands[a].x, islands[a].y);
        let b = random.below(m);
        let other = (islands[b].x, islands[b].y);
        let cost = |is: &[Island], a: usize| {
            let i = &is[a];
            let mut sum = 1.1 * (i.x - wish[a]).abs()
                + 1.4 * (i.y.abs() + i.h / 2.0 - high / 2.0).max(0.0) * 3.0
                + 1.4 * (i.x.abs() + i.w / 2.0 - wide / 2.0).max(0.0) * 3.0;
            for (o, p) in pull[a].iter().enumerate() {
                if o == a {
                    continue;
                }
                let (dx, dy) = over(i, &is[o]);
                sum += p * ((i.x - is[o].x).powi(2) + (i.y - is[o].y).powi(2)).sqrt() * 0.6
                    + dx.min(dy) * (3.0 + 40.0 * (1.0 - t))
                    + if dx > 0.0 { 200.0 } else { 0.0 };
            }
            sum
        };
        let swap = a != b && random.below(8) == 0;
        let before = cost(&islands, a) + if swap { cost(&islands, b) } else { 0.0 };
        if swap {
            (islands[a].x, islands[a].y) = other;
            (islands[b].x, islands[b].y) = old;
        } else {
            let reach = 60.0 + 1800.0 * t * t;
            islands[a].x += (random.part() - 0.5) * reach;
            islands[a].y += (random.part() - 0.5) * reach;
        }
        let worse = cost(&islands, a) + if swap { cost(&islands, b) } else { 0.0 } - before;
        let heat = 900.0 * t * t + 1.0;
        if worse > 0.0 && random.part() >= (-worse / heat).exp() {
            (islands[a].x, islands[a].y) = old;
            if swap {
                (islands[b].x, islands[b].y) = other;
            }
        }
    }
    // Whatever still touches is pushed apart
    for _ in 0..4000 {
        let mut moved = false;
        for a in 0..m {
            for b in a + 1..m {
                let (dx, dy) = over(&islands[a], &islands[b]);
                if dx <= 0.0 {
                    continue;
                }
                moved = true;
                if dx < dy {
                    let k = if islands[a].x < islands[b].x { -0.5 } else { 0.5 } * (dx + 1.0);
                    islands[a].x += k;
                    islands[b].x -= k;
                } else {
                    let k = if islands[a].y < islands[b].y { -0.5 } else { 0.5 } * (dy + 1.0);
                    islands[a].y += k;
                    islands[b].y -= k;
                }
            }
        }
        if !moved {
            break;
        }
    }

    // The quests of each island
    let mut near: Vec<Vec<usize>> = vec![vec![]; n];
    for &(a, b) in links.keys() {
        near[a].push(b);
        near[b].push(a);
    }
    let mut cell = vec![0usize; n];
    for i in &islands {
        i.quests.iter().enumerate().for_each(|(k, &q)| cell[q] = k);
        debug_assert!(i.cells() >= i.quests.len());
    }
    for step in 0..2_000_000 {
        let q = random.below(n);
        let i = &islands[home[q]];
        let o = i.quests[random.below(i.quests.len())];
        let cost = |cell: &[usize]| {
            let one = |q: usize| {
                let p = islands[home[q]].at(cell[q]);
                let threads: f32 = near[q]
                    .iter()
                    .map(|&x| {
                        let t = islands[home[x]].at(cell[x]);
                        ((p.0 - t.0).powi(2) + (p.1 - t.1).powi(2)).sqrt()
                    })
                    .sum();
                threads + 0.25 * cell[q] as f32 * (7 - places[q].chapter) as f32
            };
            one(q) + if o == q { 0.0 } else { one(o) }
        };
        let before = cost(&cell);
        cell.swap(q, o);
        let worse = cost(&cell) - before;
        let heat = 160.0 * (1.0 - step as f32 / 2_000_000.0).powi(2) + 0.1;
        if worse > 0.0 && random.part() >= (-worse / heat).exp() {
            cell.swap(q, o);
        }
    }
    // Not like soldiers
    (0..n)
        .map(|q| {
            let (x, y) = islands[home[q]].at(cell[q]);
            (x + (random.part() - 0.5) * 22.0, y + (random.part() - 0.5) * 30.0)
        })
        .collect()
}

pub fn write(root: &Path, g: &str, m: &Model, game: &Game, facts: &Facts, starts: &[Option<Start>], places: &[Placed]) {
    let mut out = String::from("# Made by tools/reader. G sides | Q code, title, place, chapter, sides, person, picture, x, y | T from, to, kind | D quest, dialogs that begin it | J variable of a job, dialogs that begin it\n");
    writeln!(
        out,
        "G\t{}",
        game.sides
            .iter()
            .map(|s| format!("{}={}", s.name, s.guilds.iter().map(|g| g.to_string()).collect::<Vec<_>>().join("+")))
            .collect::<Vec<_>>()
            .join("\t")
    )
    .unwrap();
    let at = layout(places, &facts.links);
    for (i, q) in m.quests.iter().enumerate() {
        let sides: u32 = facts.first[i].iter().enumerate().map(|(s, c)| (c.is_some() as u32) << s).sum();
        let who = starts[i].as_ref().map_or("", |s| s.person.as_str());
        // A person that only the developers see
        let who = if who.to_lowercase().contains("helper") { "" } else { who };
        let p = &places[i];
        let who = p.person.as_deref().unwrap_or(who);
        writeln!(out, "Q\t{}\t{}\t{}\t{}\t{sides}\t{who}\t{}\t{:.0}\t{:.0}", q.code, q.title, p.name, p.chapter, picture(&q.title), at[i].0, at[i].1).unwrap();
    }
    for (&(a, b), l) in &facts.links {
        writeln!(out, "T\t{a}\t{b}\t{}", *l as u8).unwrap();
    }
    // The dialogs that begin each quest: the plugin looks at their conditions while playing
    for (i, q) in m.quests.iter().enumerate() {
        let all: std::collections::BTreeSet<&str> =
            q.events.iter().filter(|e| e.kind == Kind::Create).flat_map(|e| m.dialogs_of(e.f)).map(|d| m.d.sym[d].name.as_str()).collect();
        if !all.is_empty() {
            writeln!(out, "D\t{i}\t{}", all.into_iter().collect::<Vec<_>>().join("\t")).unwrap();
        }
    }
    for j in crate::jobs::jobs(m) {
        let all: Vec<&str> = j.dialogs.iter().map(|&i| m.d.sym[i].name.as_str()).collect();
        writeln!(out, "J\t{}\t{}", m.d.sym[j.var].name, all.join("\t")).unwrap();
    }
    let file = if g == "km" { "archolos" } else { g };
    std::fs::write(root.join(format!("core/web/{file}.tsv")), out).unwrap();
}
