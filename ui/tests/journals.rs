//! The journals in tests/journals, which tests/play/journals.toml also puts into real saves: everything has to arrive, and stay with its hero.
use questie_ui::game::*;
use questie_ui::ui::*;
use questie_ui::*;
use std::collections::HashMap;

const EARLY: usize = 30;

fn read(game: &str, file: &str, lines: usize) -> Vec<Topic> {
    let w = web(game, &[]);
    let text = std::fs::read_to_string(format!("{}/../tests/journals/{file}.txt", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let mut out: Vec<Topic> = vec![];
    for l in text.lines().filter(|l| !l.starts_with('#')).take(lines) {
        let f: Vec<&str> = l.splitn(3, '|').collect();
        let quest = w.quests.iter().find(|q| q.code == f[0]);
        let title = quest.map_or(f[0], |q| &q.title);
        let i = out.iter().position(|t| t.title == title).unwrap_or_else(|| {
            out.push(Topic { title: title.into(), code: quest.map_or(String::new(), |q| q.code.clone()), note: f[1] == "note", status: 1, entries: vec![] });
            out.len() - 1
        });
        out[i].status = match f[1] {
            "done" => 2,
            "fail" => 3,
            _ => 1,
        };
        out[i].entries.push(f[2].into());
    }
    out
}

fn cases() -> Vec<(&'static str, &'static str, usize)> {
    let mut all = vec![];
    for g in ["g1", "g2", "archolos"] {
        all.extend([(g, g, EARLY), (g, g, usize::MAX), (g, "edge", usize::MAX)]);
    }
    all
}

#[test]
fn every_journal_is_shown_as_it_is() {
    for (game, file, lines) in cases() {
        let j = read(game, file, lines);
        assert!(!j.is_empty());
        let mut c = Core::new(game, true, 1080.0, None, HashMap::new());
        c.game.load_hero(0, &j);
        assert_eq!(c.game.differences(&j), Vec::<String>::new(), "{game} {file}");
        c.show();
        for view in 0..4 {
            c.input().keys.push(Key::View(view));
            for _ in 0..3 {
                assert!(!c.frame(1920.0, 1080.0, 0.016, true).is_empty(), "{game} {file}: view {view} is empty");
            }
        }
        // Looking changes nothing
        assert_eq!(c.game.differences(&j), Vec::<String>::new(), "{game} {file}");
    }
}

#[test]
fn a_difference_is_found() {
    let j = read("g1", "g1", EARLY);
    let mut c = Core::new("g1", true, 1080.0, None, HashMap::new());
    c.game.load_hero(0, &j);
    let mut other = j.clone();
    other[0].status = 3;
    assert_eq!(c.game.differences(&other).len(), 1);
    other = j.clone();
    other[1].entries.push("Nowy wpis".into());
    assert_eq!(c.game.differences(&other).len(), 1);
    // One less in the journal, and one that is not shown
    assert_eq!(c.game.differences(&j[1..]).len(), 1);
    other = j.clone();
    other.push(Topic { title: "Brak".into(), code: String::new(), note: true, status: 1, entries: vec![] });
    assert_eq!(c.game.differences(&other).len(), 2);
}

/// The same steps as in tests/play/journals.toml: early save, played on to a late one, another hero, a new start of the game.
#[test]
fn saves_find_their_hero() {
    for game in ["g1", "g2", "archolos"] {
        let dir = std::env::temp_dir().join(format!("questie-journals-{game}-{}", std::process::id()));
        let make = || Core::new(game, true, 1080.0, Some(dir.join("heroes.json")), HashMap::new());
        let (early, late, edge) = (read(game, game, EARLY), read(game, game, usize::MAX), read(game, "edge", usize::MAX));
        let mut c = make();
        c.game.journal(vec![]);
        c.game.journal(early.clone());
        c.game.save();
        let first = c.game.me().id;
        c.game.journal(late.clone());
        c.game.save();
        c.game.new_hero();
        c.game.journal(edge.clone());
        c.game.save();
        let second = c.game.me().id;
        assert_ne!(first, second);
        let mut c = make();
        // With the number that lies next to the save, and without it
        for number in [true, false] {
            for (id, j) in [(first, &early), (second, &edge), (first, &late), (first, &early)] {
                c.game.load_hero(if number { id } else { 0 }, j);
                assert_eq!(c.game.me().id, id, "{game}");
                assert_eq!(c.game.differences(j), Vec::<String>::new(), "{game}");
            }
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
