//! What the player does not know must not be seen: everything that is written in all views is compared with the names of the quests.
use questie_core::game::*;
use questie_core::ui::*;
use questie_core::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

fn core(game: &str) -> Core {
    let mut c = Core::new(game, true, 1080.0, None, HashMap::new());
    c.game.now = Now { guild: 0, chapter: 2, day: 3, hour: 12, minute: 0 };
    c
}

/// Every quarter of the quests is known, some are done.
fn journal(c: &Core) -> Vec<Topic> {
    let known = c.game.web.quests.iter().enumerate().filter(|(i, _)| i % 4 == 0);
    known.map(|(i, q)| Topic { title: q.title.clone(), code: q.code.clone(), note: false, status: 1 + (i % 3) as i32, entries: vec!["Wpis bez nazw.".into(); 1 + i % 3] }).collect()
}

/// Draws a view and gives everything that was written, as one text without line breaks.
fn written(c: &mut Core) -> String {
    let all = Rc::new(RefCell::new(vec![]));
    for _ in 0..3 {
        c.ui.written = Some(all.clone());
        c.frame(1920.0, 1080.0, 0.016, true, true);
    }
    let text = all.borrow().join(" ");
    text
}

fn check(game: &str, level: u8) {
    let mut c = core(game);
    let j = journal(&c);
    c.game.journal(vec![]);
    c.journal(j.clone());
    c.game.ready = vec![true; c.game.web.quests.len()];
    c.ui.spoilers = level;
    c.show();
    let known: Vec<&str> = j.iter().map(|t| t.title.as_str()).collect();
    // Titles that are also the name of a place, of a known quest or a part of one prove nothing
    let names: String = c.game.web.quests.iter().map(|q| q.place.as_str()).chain(known.iter().copied()).collect::<Vec<_>>().join(" ");
    let hidden: Vec<String> = c.game.web.quests.iter().map(|q| q.title.clone()).filter(|t| t.chars().count() > 5 && !names.contains(t.as_str())).collect();
    assert!(hidden.len() > c.game.web.quests.len() / 2);
    let count = c.game.web.quests.len();
    let look = |c: &mut Core, what: &str| {
        let text = written(c);
        assert!(text.contains("Questie"), "nothing was written in {what}");
        for t in &hidden {
            assert!(!text.contains(t.as_str()), "{game}, level {level}, {what}: a hidden quest is shown");
        }
    };
    for view in 0..3 {
        c.input().keys.push(Key::View(view));
        c.frame(1920.0, 1080.0, 0.016, true, true);
        for q in 0..count {
            // Even when something hidden is chosen, as after a change of the level
            c.ui.chosen = if q % 2 == 0 { Chosen::Quest(q) } else { Chosen::Place(q) };
            look(&mut c, &format!("view {view} with quest {q}"));
        }
        c.ui.recap = true;
        look(&mut c, "where was I");
        c.ui.recap = false;
        // Searching for a hidden name finds nothing
        for t in hidden.iter().take(20) {
            c.ui.find = t[..t.char_indices().nth(5).unwrap().0].to_string();
            look(&mut c, "a search");
        }
        c.ui.find.clear();
    }
    c.open = false;
    look_overlay(&mut c, &hidden);
}

fn look_overlay(c: &mut Core, hidden: &[String]) {
    c.game.walk("NW_CITY_HABOUR_01");
    c.ui.arrive(&c.game);
    let all = Rc::new(RefCell::new(vec![]));
    c.ui.written = Some(all.clone());
    c.frame(1920.0, 1080.0, 0.5, true, true);
    let text = all.borrow().join(" ");
    assert!(hidden.iter().all(|t| !text.contains(t.as_str())), "a message shows a hidden quest");
}

// The colors belong to one game for the whole process, so all of it is one test
#[test]
fn nothing_hidden_is_shown() {
    for game in ["g2", "g1", "archolos"] {
        for level in [0, 1] {
            check(game, level);
        }
    }
}

#[test]
fn full_spoilers_show_everything() {
    let mut c = core("g2");
    c.ui.spoilers = 2;
    assert_eq!(c.game.quests(2).len(), c.game.web.quests.len());
    assert_eq!(c.game.quests(0).len(), 0);
}

#[test]
fn the_journal_is_complete() {
    let mut c = core("g2");
    let mut j = journal(&c);
    j.push(Topic { title: "Nauczyciele".into(), code: String::new(), note: true, status: 1, entries: vec!["Bosper".into()] });
    j.push(Topic { title: "Zadanie z innej modyfikacji".into(), code: String::new(), note: false, status: 2, entries: vec!["Wpis".into()] });
    c.game.journal(j.clone());
    for t in &j {
        let (texts, state): (Vec<String>, _) = if t.note {
            let n = c.game.notes();
            let n = n.iter().find(|n| n.title == t.title).expect("note");
            (n.thoughts.iter().map(|x| x.text.to_string()).collect(), None)
        } else {
            let q = c.game.quests(0);
            let q = q.iter().find(|q| q.quest.title == t.title).expect("quest");
            (q.thoughts.iter().map(|x| x.text.to_string()).collect(), Some(q.state))
        };
        assert_eq!(texts, t.entries);
        assert!(state.is_none() || state == Some(State::of(t.status)));
    }
}

#[test]
fn heroes_stay_apart() {
    let dir = std::env::temp_dir().join(format!("questie-test-{}", std::process::id()));
    let file = dir.join("heroes.json");
    let make = || Core::new("g2", true, 1080.0, Some(file.clone()), HashMap::new());
    let topic = |t: &str, e: &[&str]| Topic { title: t.into(), code: String::new(), note: false, status: 1, entries: e.iter().map(|x| x.to_string()).collect() };
    let (a, b) = (vec![topic("Dowody", &["a", "b"])], vec![topic("Mięso", &["x"])]);
    let mut c = make();
    c.game.journal(a.clone());
    c.game.save();
    let first = c.game.all.heroes[c.game.hero].id;
    c.game.new_hero();
    c.game.journal(b.clone());
    c.game.me_mut().revealed.push("Joe".into());
    c.game.save();
    let second = c.game.all.heroes[c.game.hero].id;
    assert_ne!(first, second);
    // Another start of the game: by the number in the save, and without it by the journal
    let mut c = make();
    c.game.load_hero(first, &a);
    assert!(c.game.me().revealed.is_empty());
    c.game.load_hero(0, &b);
    assert_eq!(c.game.me().id, second);
    assert_eq!(c.game.me().revealed, ["Joe"]);
    // An older save of the same hero: the entries keep their time
    c.game.load_hero(0, &[topic("Dowody", &["a"])]);
    assert_eq!(c.game.me().id, first);
    // Looking at the other one shows their journal and changes nothing
    let other = c.game.all.heroes.iter().position(|h| h.id == second).unwrap();
    c.game.look_at(other);
    let titles: Vec<String> = c.game.quests(0).iter().map(|q| q.quest.title.clone()).collect();
    // Their own journal and what they had revealed, nothing of the first hero
    assert_eq!(titles.len(), 2);
    assert!(titles.contains(&"Mięso".to_string()) && titles.contains(&"Joe".to_string()));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_broken_file_is_kept() {
    let dir = std::env::temp_dir().join(format!("questie-broken-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("heroes.json");
    std::fs::write(&file, "{\"heroes\": [").unwrap();
    let mut c = Core::new("g2", true, 1080.0, Some(file.clone()), HashMap::new());
    let j = journal(&c);
    c.game.journal(j);
    c.game.save();
    assert_eq!(std::fs::read_to_string(dir.join("heroes.broken")).unwrap(), "{\"heroes\": [");
    assert!(file.exists());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_hero_gets_a_name() {
    let mut c = core("g2");
    let j = journal(&c);
    c.journal(j);
    c.show();
    c.ui.naming = Some(String::new());
    c.input().text = "Bezimienny".into();
    c.frame(1920.0, 1080.0, 0.016, true, true);
    // Keys that do something elsewhere are letters here
    c.input().keys.extend([Key::View(2), Key::Back, Key::Enter]);
    c.frame(1920.0, 1080.0, 0.016, true, true);
    assert_eq!(c.game.me().name, "Bezimienn");
    assert!(c.open && c.ui.naming.is_none() && c.ui.view == 0);
    assert!(written(&mut c).contains("Bezimienn"));
}

#[test]
fn every_place_has_an_english_name() {
    for game in ["g1", "g2", "archolos"] {
        let polish = core(game);
        let english = Core::new(game, false, 1080.0, None, HashMap::new());
        for (p, e) in polish.game.web.quests.iter().zip(&english.game.web.quests) {
            assert!(e.place.is_ascii(), "{}", e.place);
            assert!(p.place.is_empty() || p.place != e.place || ["Silbach", "Araxos"].contains(&e.place.as_str()), "{}", p.place);
        }
        assert!(english.game.web.sides.iter().all(|s| s.0.is_ascii()));
    }
}
