//! The list of quests for people.
use crate::model::*;
use crate::places::Start;
use crate::threads::*;
use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::Path;

struct Place {
    prefix: String,
    name: String,
    chapter: i32,
    person: Option<String>,
}

/// Beginning of a waypoint = name, chapter. The longest beginning comes first.
/// A line with @ is for one quest by its title.
fn table(path: &Path) -> Vec<Place> {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let line = |l: &str| {
        let (l, person) = l.split_once(" | ").map_or((l, None), |x| (x.0, Some(x.1.trim().to_string())));
        let (a, b) = l.split_once(" = ")?;
        let (n, c) = b.rsplit_once(',')?;
        Some(Place { prefix: a.trim().into(), name: n.trim().into(), chapter: c.trim().parse().ok()?, person })
    };
    let mut all: Vec<Place> = text.lines().filter(|l| !l.starts_with('#')).filter_map(line).collect();
    all.sort_by_key(|p| std::cmp::Reverse(p.prefix.len()));
    all
}

pub const UNKNOWN: &str = "~ Miejsce nieznane";

pub struct Placed {
    pub name: String,
    pub chapter: i32,
    pub person: Option<String>,
}

/// Name of the place and the chapter of each quest.
pub fn placed(root: &Path, g: &str, m: &Model, facts: &Facts, starts: &[Option<Start>]) -> Vec<Placed> {
    let places = table(&root.join(format!("data/places-{}.txt", if g == "km" { "archolos" } else { g })));
    let one = |(i, q): (usize, &Quest)| {
        let fixed = places.iter().find(|p| p.prefix.strip_prefix('@') == Some(&q.title));
        let place = fixed.or_else(|| starts[i].as_ref().and_then(|s| places.iter().find(|p| s.waypoint.to_uppercase().starts_with(&p.prefix))));
        let mut chapter = facts.first[i].iter().flatten().min().copied().unwrap_or(1).max(place.map_or(1, |p| p.chapter));
        if g == "km" {
            // The first digit in the name of the topic is the chapter
            chapter = chapter.max(q.code.chars().find_map(|x| x.to_digit(10)).unwrap_or(1) as i32);
        }
        Placed { name: place.map_or(UNKNOWN.into(), |p| p.name.clone()), chapter, person: place.and_then(|p| p.person.clone()) }
    };
    m.quests.iter().enumerate().map(one).collect()
}

pub fn write(root: &Path, g: &str, m: &Model, game: &Game, facts: &Facts, starts: &[Option<Start>], places: &[Placed]) {
    let file = if g == "km" { "archolos-SPOILERY" } else { g };
    let mut groups: BTreeMap<&str, Vec<(i32, usize)>> = BTreeMap::new();
    let mut chapters: BTreeMap<i32, usize> = BTreeMap::new();
    for (i, p) in places.iter().enumerate() {
        *chapters.entry(p.chapter).or_default() += 1;
        groups.entry(&p.name).or_default().push((p.chapter, i));
    }

    let mut lines: Vec<Vec<String>> = vec![vec![]; m.quests.len()];
    for (&(a, b), link) in &facts.links {
        let (to, from) = match link {
            Link::Opens => ("otwiera", "otwarte przez"),
            Link::Finishes => ("potrzebne do końca", "do końca potrzebuje"),
            Link::Tells => ("pomaga w", "pomaga"),
            Link::Together => ("razem z", "razem z"),
        };
        lines[a].push(format!("{to}: {}", m.quests[b].title));
        lines[b].push(format!("{from}: {}", m.quests[a].title));
    }

    let mut out = String::new();
    for (place, list) in &mut groups {
        list.sort();
        writeln!(out, "{}", place.to_uppercase()).unwrap();
        for &(c, i) in list.iter() {
            let sides: Vec<&str> = game.sides.iter().zip(&facts.first[i]).filter(|x| x.1.is_some()).map(|x| x.0.name).collect();
            let only = match sides.len() {
                0 => "  [?]".into(),
                l if l == game.sides.len() => String::new(),
                _ => format!("  [tylko {}]", sides.join(", ")),
            };
            let who = starts[i].as_ref().filter(|s| !s.person.is_empty()).map_or(String::new(), |s| format!("  ({})", s.person));
            writeln!(out, "  {c}  {}{only}{who}", m.quests[i].title).unwrap();
            lines[i].sort();
            for l in &lines[i] {
                writeln!(out, "         {l}").unwrap();
            }
        }
        out.push('\n');
    }
    let dir = root.join("reports");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(format!("{file}.txt")), out).unwrap();
    println!("without a place: {} of {}, places {}, chapters {chapters:?}", groups.get(UNKNOWN).map_or(0, |x| x.len()), m.quests.len(), groups.len());
}
