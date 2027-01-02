//! What the player does in the window: wheel, Ctrl, hints, settings.
use questie_core::draw::Vertex;
use questie_core::game::*;
use questie_core::ui::*;
use questie_core::*;
use std::collections::HashMap;

fn core() -> Core {
    let mut c = Core::new("g2", true, 1080.0, None, HashMap::new());
    (c.game.all.compass, c.game.all.marks, c.game.all.chart) = (true, true, true);
    c.game.now = Now { guild: 0, chapter: 2, day: 3, hour: 12, minute: 0 };
    let known = c.game.web.quests.iter().enumerate().filter(|(i, _)| i % 4 == 0);
    let j = known.map(|(_, q)| Topic { title: q.title.clone(), code: q.code.clone(), note: false, status: 1, entries: vec!["Wpis".into()] }).collect();
    c.game.journal(vec![]);
    c.game.journal(j);
    c.game.ready = vec![true; c.game.web.quests.len()];
    c.ui.spoilers = 1;
    c.game.walk("NW_CITY_HABOUR_01");
    c.show();
    c.input().keys.push(Key::View(0));
    still(&mut c);
    c
}

/// Until nothing moves any more
fn still(c: &mut Core) -> Look {
    for _ in 0..200 {
        c.frame(1920.0, 1080.0, 0.016, true);
    }
    c.ui.look.unwrap()
}

fn click(c: &mut Core, what: impl Fn(&Act) -> bool) {
    let r = c.ui.hot.iter().rev().find(|h| what(&h.1)).expect("nothing to click").0;
    (c.input().x, c.input().y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    for down in [false, true, false] {
        c.input().down = down;
        c.frame(1920.0, 1080.0, 0.016, true);
    }
}

// The colors belong to one game for the whole process, but all tests here have the same game
#[test]
fn what_old_files_say() {
    // The first versions wrote their default level down, a name could be given, and nobody chose either of it
    let dir = std::env::temp_dir().join(format!("questie-old-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("heroes.json");
    let old = r#"{"heroes":[{"id":7,"name":"Bezi","guild":0,"chapter":2,"day":3,"topics":[{"title":"Dowody","code":"","note":false,"status":1,"entries":["a"]}],"times":{"Dowody\na":{"number":1,"day":2,"hour":9}},"next":2,"threads":[["Dowody","Joe"]],"revealed":["Joe"],"told":{"Joe":2},"tracked":"Dowody"},
        {"id":9,"name":"","guild":0,"chapter":1,"day":0,"topics":[{"title":"Joe","code":"","note":false,"status":1,"entries":["b"]}],"times":{},"next":1,"threads":[],"revealed":[],"told":{},"tracked":null}],"view":2,"level":1,"own":true}"#;
    std::fs::write(&file, old).unwrap();
    let make = || Core::new("g2", true, 1080.0, Some(file.clone()), HashMap::new());
    let mut c = make();
    assert_eq!((c.ui.spoilers, c.ui.view), (0, 2), "hints are hidden, the view is kept");
    assert!(c.game.all.own);
    let a = &c.game.all;
    assert!(!a.compass && !a.marks && !a.chart && !a.sounds, "nothing comes up while playing until the player wants it");
    let topics = c.game.all.heroes[0].topics.clone();
    c.game.load_hero(7, &topics);
    c.game.save();
    // All of it is still there after it was written again, also the other hero and the name
    let mut c = make();
    assert_eq!(c.game.all.heroes.iter().filter(|h| !h.topics.is_empty()).count(), 2);
    c.game.load_hero(0, &topics);
    let h = c.game.me();
    assert_eq!((h.id, h.name.as_str(), h.next, h.tracked.as_deref()), (7, "Bezi", 2, Some("Dowody")));
    assert_eq!((h.threads.len(), h.told["Joe"]), (1, 2));
    // What an older version had revealed for good is hidden again
    assert!(!c.game.quests(1).iter().any(|q| q.quest.title == "Joe"));
    assert_eq!(c.game.quests(0).iter().find(|q| q.quest.title == "Dowody").unwrap().last, 1);
    // A choice in the settings is kept
    c.show();
    c.frame(1920.0, 1080.0, 0.016, true);
    click(&mut c, |a| *a == Act::Settings);
    click(&mut c, |a| *a == Act::Spoil(1));
    click(&mut c, |a| *a == Act::Compass);
    c.game.save();
    let c = make();
    assert_eq!((c.ui.spoilers, c.game.all.compass, c.game.all.marks), (1, true, false));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_wheel_and_the_bars() {
    let mut c = core();
    c.game.now.chapter = 6;
    let j = c.game.topics.clone();
    c.game.journal(j);
    c.ui.spoilers = 2;
    for (view, id) in [(1, GRID), (2, JOURNAL), (3, PEOPLE), (2, SHEET)] {
        // A paper that is longer than the screen
        let q = c.game.quests(0)[3].id;
        let title = c.game.web.quests[q].title.clone();
        c.game.topics.iter_mut().find(|t| t.title == title).unwrap().entries = (0..80).map(|n| format!("Wpis {n}")).collect();
        c.input().keys.push(Key::View(view));
        still(&mut c);
        c.ui.chosen = Chosen::Quest(q);
        c.ui.scroll_to(id, 0.0);
        still(&mut c);
        let a = *c.ui.areas.iter().find(|a| a.id == id).unwrap();
        assert!(a.most > a.r.h * 0.4, "list {id} is too short for this test: {}", a.most);
        (c.input().x, c.input().y) = (a.r.x + a.r.w / 2.0, a.r.y + a.r.h / 2.0);
        let at = |c: &Core| c.ui.scroll[&id];
        // One notch: a fifth of what is seen, and not in one jump
        c.input().wheel = -1.0;
        c.frame(1920.0, 1080.0, 0.016, true);
        assert!(at(&c) > 0.0 && at(&c) < a.r.h * 0.15);
        still(&mut c);
        let one = at(&c);
        assert!((one - a.r.h * 0.2).abs() < 1.0);
        // Several notches in one picture all count
        c.input().wheel = -3.0;
        still(&mut c);
        assert!((at(&c) - 4.0 * one).abs() < 2.0 || at(&c) > a.most - 1.0);
        // Half a second of quick turning goes much further than the same notches one by one
        c.ui.scroll_to(id, 0.0);
        for n in 0..30 {
            c.input().wheel = if n % 3 == 0 { -1.0 } else { 0.0 };
            c.frame(1920.0, 1080.0, 0.016, true);
        }
        still(&mut c);
        assert!(at(&c) > 20.0 * one || at(&c) > a.most - 1.0, "{} of {}", at(&c), a.most);
        // A mouse that sends small pieces of a notch
        c.ui.scroll_to(id, 0.0);
        c.input().wheel = -0.125;
        still(&mut c);
        assert!((at(&c) - one / 8.0).abs() < 1.0);
        // The bar can be pulled down to the end and up again
        c.ui.scroll_to(id, 0.0);
        c.frame(1920.0, 1080.0, 0.016, true);
        let x = a.r.right() - 5.0;
        for (y, down, there) in
            [(a.r.y + 5.0, false, 0.0), (a.r.y + 5.0, true, 0.0), (a.r.bottom() + 60.0, true, a.most), (a.r.y + 5.0, true, 0.0), (a.r.y + 5.0, false, 0.0)]
        {
            (c.input().x, c.input().y, c.input().down) = (x, y, down);
            c.frame(1920.0, 1080.0, 0.016, true);
            assert!((at(&c) - there).abs() < 1.0, "{} instead of {there}", at(&c));
        }
    }
    // The whole way from the smallest to the largest web
    c.input().keys.push(Key::View(0));
    (c.input().x, c.input().y) = (800.0, 400.0);
    still(&mut c);
    c.input().wheel = -30.0;
    let far = still(&mut c).z;
    let mut notches = 0;
    while still(&mut c).z < far * 14.0 {
        c.input().wheel = 1.0;
        notches += 1;
        assert!(notches < 12, "the wheel is slow");
    }
}

/// Everything that is written in the whole window
fn written(c: &mut Core) -> Vec<String> {
    let all = std::rc::Rc::new(std::cell::RefCell::new(vec![]));
    c.ui.written = Some(all.clone());
    c.frame(1920.0, 1080.0, 0.016, true);
    let t = all.borrow().clone();
    t
}

/// A game whose journal has nothing, so that every name of a place comes from a hint
fn stranger(polish: bool) -> Core {
    let mut c = Core::new("g2", polish, 1080.0, None, HashMap::new());
    c.game.now = Now { guild: 0, chapter: 1, day: 0, hour: 8, minute: 0 };
    c.game.journal(vec![]);
    c.game.ready = vec![true; c.game.web.quests.len()];
    c.ui.spoilers = 1;
    c
}

#[test]
fn places_are_found_by_going_there() {
    let mut c = stranger(true);
    let places: Vec<String> = {
        let mut p: Vec<String> = c.game.web.quests.iter().map(|q| q.place.clone()).filter(|p| !p.is_empty()).collect();
        p.sort();
        p.dedup();
        p
    };
    let shown = |c: &mut Core, chosen: Option<&str>| {
        let mut all = vec![];
        for v in 0..4 {
            c.input().keys.push(Key::View(v));
            c.frame(1920.0, 1080.0, 0.016, true);
            c.ui.look = None;
            c.ui.chosen = chosen.map_or(Chosen::Nothing, |p| Chosen::Place(c.game.web.quests.iter().position(|q| q.place == p).unwrap()));
            all.extend(written(c));
        }
        all
    };
    c.show();
    // Nowhere yet: a "?" for each place, and nothing that says which or how many, whatever is chosen
    for p in &places {
        let t = shown(&mut c, Some(p));
        assert_eq!(t.iter().filter(|x| *x == "?").count(), places.len());
        assert!(t.iter().any(|x| x == "Nieodkryte miejsce"));
        for x in places.iter().map(String::as_str).chain(["Możesz zacząć", "do zaczęcia", "Możesz tu teraz"]) {
            assert!(!t.iter().any(|l| l.contains(x)), "{x} is shown");
        }
        assert!(!c.ui.hot.iter().any(|h| matches!(h.1, Act::Hint(_) | Act::More(_))));
    }
    // Two of them are found. Only the first time is news
    c.open = false;
    assert!(c.game.walk("NW_CITY_HABOUR_01"));
    assert!(!c.game.walk("NW_CITY_HABOUR_02"));
    let port = c.game.here.clone();
    assert!(!port.is_empty() && c.game.has_found(&port));
    // Nothing comes up on the screen for it
    for _ in 0..30 {
        assert_eq!(written(&mut c), Vec::<String>::new());
    }
    c.game.walk("NW_MONASTERY_ENTRY_01");
    assert!(!c.game.walk("NOBODY_KNOWS_THIS"));
    c.show();
    let t = shown(&mut c, Some(&port));
    let n = c.game.hints(1).iter().find(|h| h.place == port).unwrap().quests.len().to_string();
    assert!(t.contains(&port) && t.contains(&n) && t.contains(&"Możesz zacząć".to_string()));
    assert_eq!(t.iter().filter(|x| *x == "?").count(), places.len() - 2);
    // Without hints nothing of it is there, but places are found all the same
    c.ui.spoilers = 0;
    let t = shown(&mut c, None);
    assert!(!t.contains(&"?".to_string()) && !t.contains(&port));
    assert!(c.game.walk("NW_TROLLAREA_PATH_01") || c.game.walk("NW_FARM1_01"));
    c.ui.spoilers = 1;
    let t = shown(&mut c, None);
    assert_eq!(t.iter().filter(|x| *x == "?").count(), places.len() - 3);
}

#[test]
fn a_save_has_the_places_of_its_time() {
    let mut c = stranger(true);
    let count = |c: &Core| c.game.hints(1).iter().filter(|h| h.found).count();
    c.game.walk("NW_CITY_HABOUR_01");
    let early = c.game.progress();
    c.game.walk("NW_MONASTERY_ENTRY_01");
    let late = c.game.progress();
    assert_eq!(count(&c), 2);
    // Back and forth, without anything from the other time
    for (save, n) in [(&early, 1), (&late, 2), (&early, 1)] {
        c.game.load(save, &[]);
        c.game.ready = vec![true; c.game.web.quests.len()];
        assert_eq!(count(&c), n);
        assert_eq!(&c.game.progress(), save);
    }
    // Older versions of the plugin still find their number
    assert!(early.split_whitespace().next().unwrap().parse::<u32>().unwrap() > 0);
    // A new game begins with nothing, and says so: later it is not taken for an old save
    c.game.new_hero();
    c.game.journal(vec![]);
    let empty = c.game.progress();
    let j =
        vec![Topic { title: c.game.web.quests[0].title.clone(), code: c.game.web.quests[0].code.clone(), note: false, status: 1, entries: vec!["x".into()] }];
    c.game.load(&empty, &j);
    assert!(!c.game.has_found(&c.game.web.quests[0].place.clone()));
    // A save from before: the places of the journal, with a number and without
    for old in ["5", "5\r\n", ""] {
        c.game.load(old, &j);
        assert!(c.game.has_found(&c.game.web.quests[0].place.clone()), "{old:?}");
        c.game.ready = vec![true; c.game.web.quests.len()];
        assert_eq!(count(&c), 1);
        assert!(c.game.progress().contains("places"));
    }
    // The same save in another language
    let mut e = stranger(false);
    e.game.load(&late, &[]);
    e.game.ready = vec![true; e.game.web.quests.len()];
    assert_eq!(count(&e), 2);
    assert_eq!(e.game.progress(), late);
}

#[test]
fn found_places_have_room_in_the_list() {
    let mut c = core();
    // Quests of every state and with new thoughts: the left column is as full as it gets
    let mut j = c.game.topics.clone();
    for (n, t) in j.iter_mut().enumerate().take(9) {
        t.status = 1 + n as i32 % 4;
        t.entries.push("Nowy".into());
    }
    c.game.journal(j);
    for w in ["NW_MONASTERY_ENTRY_01", "NW_CITY_MERCHANT_01"] {
        c.game.walk(w);
    }
    for h in [1080.0, 1440.0, 720.0] {
        c.frame(h * 16.0 / 9.0, h, 0.016, true);
        c.frame(h * 16.0 / 9.0, h, 0.016, true);
        let rows = |f: fn(&Act) -> bool| c.ui.hot.iter().filter(|x| f(&x.1)).count();
        assert_eq!(rows(|a| matches!(a, Act::Hint(_))), 3, "at {h}");
        assert!(rows(|a| matches!(a, Act::Recent(_))) > 0, "at {h}");
    }
}

#[test]
fn every_place_can_be_found() {
    // By any waypoint of the table, in all games
    for (game, table) in [
        ("g1", include_str!("../../data/places-g1.txt")),
        ("g2", include_str!("../../data/places-g2.txt")),
        ("archolos", include_str!("../../data/places-archolos.txt")),
    ] {
        let icons = Core::new("g2", true, 1080.0, None, HashMap::new()).atlas.icons;
        let mut g = Game::new(web(game, &icons), None);
        for l in table.lines().filter(|l| !l.starts_with(['#', '@'])) {
            if let Some((w, _)) = l.split_once(" = ") {
                g.walk(w.trim());
            }
        }
        for q in &g.web.quests {
            assert!(q.place.is_empty() || g.has_found(&q.place), "{game}: {}", q.place);
        }
    }
}

#[test]
fn people_and_their_quests() {
    let mut c = core();
    c.input().keys.push(Key::View(3));
    still(&mut c);
    let list = c.game.quests(1);
    let all = people(&list);
    // Everybody once, with all quests of theirs that are known and none of the others
    let mut names: Vec<&str> = all.iter().map(|p| p.0).collect();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), all.len());
    assert_eq!(all.iter().map(|p| p.1.len()).sum::<usize>(), list.iter().filter(|q| !q.quest.who.is_empty()).count());
    assert!(all.iter().all(|p| p.1.iter().all(|q| q.known && q.quest.who == p.0)));
    let first = all[0].1[0].id;
    // The arrows follow the order that is seen
    let second = all.iter().flat_map(|p| p.1.iter()).nth(1).unwrap().id;
    c.ui.chosen = Chosen::Quest(first);
    c.input().keys.push(Key::Down);
    still(&mut c);
    assert_eq!(c.ui.chosen, Chosen::Quest(second));
}

#[test]
fn the_actions_stay_where_they_are() {
    let mut c = core();
    let q = c.game.quests(0)[0].id;
    let title = c.game.web.quests[q].title.clone();
    c.ui.chosen = Chosen::Quest(q);
    still(&mut c);
    let at = |c: &Core| c.ui.hot.iter().find(|h| h.1 == Act::Track).unwrap().0;
    let before = at(&c);
    // A long text, scrolled to its end
    let mut j = c.game.topics.clone();
    j.iter_mut().find(|t| t.title == title).unwrap().entries =
        (0..60).map(|n| format!("Wpis {n}, ktory ma troche wiecej slow niz jedna linia pergaminu.")).collect();
    c.game.journal(j);
    still(&mut c);
    let sheet = *c.ui.areas.iter().find(|a| a.id == SHEET).unwrap();
    assert!(sheet.most > 0.0);
    c.ui.scroll_to(SHEET, sheet.most);
    still(&mut c);
    assert_eq!(at(&c), before);
    assert!(sheet.r.bottom() <= before.y, "the text would run into them");
    let web = c.ui.hot.iter().find(|h| h.1 == Act::InWeb).unwrap().0;
    assert_eq!(web.y, before.y, "one line");
}

#[test]
fn compass_and_marks() {
    let mut c = core();
    c.open = false;
    c.game.all.chart = false;
    let written = |c: &mut Core| {
        let all = std::rc::Rc::new(std::cell::RefCell::new(vec![]));
        c.ui.written = Some(all.clone());
        c.frame(1920.0, 1080.0, 0.016, true);
        let t = all.borrow().clone();
        t
    };
    let mark = |kind, degrees: f32, far, size| Mark { kind, angle: degrees.to_radians(), far, x: 500.0, y: 500.0, size, flat: far };
    let has = |t: &[String], x: &str| t.iter().filter(|l| *l == x).count();
    // Looking to the north-east: a "!" to the east that is also seen, a "?" behind the hero
    let around = |marks| Some(Around { heading: 45f32.to_radians(), top: 30.0, marks });
    c.ui.around = around(vec![mark(1, 90.0, 10.0, 40.0), mark(2, 225.0, 20.0, 0.0)]);
    let t = written(&mut c);
    assert_eq!(["N", "E", "S", "W", "!", "?"].map(|x| has(&t, x)), [1, 1, 0, 0, 2, 0]);
    // Around the north nothing gets lost
    c.ui.around = Some(Around { heading: 350f32.to_radians(), top: 30.0, marks: vec![mark(2, 15.0, 20.0, 0.0), mark(1, 15.0, 90.0, 0.0)] });
    let t = written(&mut c);
    assert_eq!(["N", "E", "S", "W", "!", "?"].map(|x| has(&t, x)), [1, 0, 0, 1, 0, 1]);
    // A new quest and one to hand in together; what only goes on is a "?" too, in another color
    for (kind, text) in [(3, "!?"), (7, "!?"), (5, "!"), (6, "?"), (4, "?")] {
        c.ui.around = around(vec![mark(kind, 90.0, 10.0, 0.0)]);
        let t = written(&mut c);
        assert_eq!(["!?", "!", "?"].map(|x| has(&t, x)), ["!?", "!", "?"].map(|x| (x == text) as usize), "{kind}");
    }
    // Each has its own switch
    c.game.all.compass = false;
    c.ui.around = around(vec![mark(1, 90.0, 10.0, 40.0)]);
    let t = written(&mut c);
    assert_eq!((has(&t, "N"), has(&t, "!")), (0, 1));
    c.game.all.marks = false;
    assert!(written(&mut c).is_empty());
    (c.game.all.compass, c.game.all.marks) = (true, true);
    c.ui.around = None;
    assert!(written(&mut c).is_empty());
}

#[test]
fn the_window() {
    let mut c = core();
    // The wheel zooms, and what is under the mouse stays there
    (c.input().x, c.input().y) = (800.0, 400.0);
    let a = still(&mut c);
    c.input().wheel = 2.0;
    let b = still(&mut c);
    assert!(b.z > a.z * 1.3 && (b.x, b.y) != (a.x, a.y));
    // With Ctrl it goes to the chosen quest, and Ctrl alone brings it into the middle
    let q = c.game.quests(0)[7].id;
    let at = (c.game.web.quests[q].x, c.game.web.quests[q].y + 20.0);
    let near = |l: Look| (l.x - at.0).abs() < 1.0 && (l.y - at.1).abs() < 1.0;
    c.ui.chosen = Chosen::Quest(q);
    c.input().ctrl = true;
    c.input().wheel = -1.0;
    let d = still(&mut c);
    assert!(near(d) && d.z < b.z);
    c.input().ctrl = false;
    c.ui.look = Some(Look { x: 0.0, y: 0.0, z: 0.5 });
    c.input().keys.push(Key::Focus);
    assert!(near(still(&mut c)));
    // Another level changes nothing in the web
    c.ui.look = None;
    let with = still(&mut c);
    click(&mut c, |a| *a == Act::Settings);
    click(&mut c, |a| *a == Act::Spoil(0));
    assert_eq!(c.ui.spoilers, 0);
    assert_eq!(still(&mut c), with);
    c.ui.look = None;
    assert_eq!(still(&mut c), with);
    click(&mut c, |a| *a == Act::Spoil(1));
    // A hint in the list opens its place
    click(&mut c, |a| matches!(a, Act::Hint(_)));
    assert!(matches!(c.ui.chosen, Chosen::Place(_)));
    // Links of one's own only after a choice in the settings
    c.ui.chosen = Chosen::Quest(q);
    still(&mut c);
    assert!(!c.ui.hot.iter().any(|h| h.1 == Act::Link));
    click(&mut c, |a| *a == Act::Settings);
    click(&mut c, |a| *a == Act::Own);
    c.ui.chosen = Chosen::Quest(q);
    still(&mut c);
    assert!(c.ui.hot.iter().any(|h| h.1 == Act::Link));
    // The settings lie over the paper
    click(&mut c, |a| *a == Act::Settings);
    // Pin and unpin
    // The last quests are in the left column, one click away in every view
    c.ui.chosen = Chosen::Quest(q);
    let mut j = c.game.topics.clone();
    j[2].entries.push("Nowy".into());
    c.game.journal(j.clone());
    let newest = c.game.quests(0).iter().max_by_key(|q| q.last).unwrap().id;
    for v in 0..4 {
        c.input().keys.push(Key::View(v));
        still(&mut c);
        let first = c.ui.hot.iter().find(|h| matches!(h.1, Act::Recent(_))).unwrap().1;
        assert_eq!(first, Act::Recent(newest));
        click(&mut c, |a| *a == first);
        assert_eq!(c.ui.chosen, Chosen::Quest(newest));
    }
    c.input().keys.push(Key::View(0));
    c.ui.chosen = Chosen::Quest(q);
    still(&mut c);
    let pinned = |c: &Core| c.game.all.heroes[c.game.hero].tracked.clone();
    click(&mut c, |a| *a == Act::Track);
    assert_eq!(pinned(&c), Some(c.game.web.quests[q].title.clone()));
    click(&mut c, |a| *a == Act::Track);
    assert_eq!(pinned(&c), None);
}

#[test]
fn the_small_map() {
    let mut c = core();
    c.open = false;
    (c.game.all.compass, c.game.all.marks) = (false, false);
    let mark = |kind, degrees: f32, flat| Mark { kind, angle: degrees.to_radians(), far: flat, x: 0.0, y: 0.0, size: 0.0, flat };
    let show = |c: &mut Core, marks: Vec<Mark>| {
        let all = std::rc::Rc::new(std::cell::RefCell::new(vec![]));
        c.ui.written = Some(all.clone());
        c.ui.around = Some(Around { heading: 0.0, top: 30.0, marks });
        let v = c.frame(1920.0, 1080.0, 0.016, true).to_vec();
        let t = all.borrow().clone();
        (v, t.len())
    };
    // Without a picture of the ground the map is there all the same
    let (alone, n) = show(&mut c, vec![]);
    assert!(!alone.is_empty() && n == 0 && c.ui.ground.is_empty());
    c.ui.chart = Chart { have: true, u: 0.5, v: 0.25, meter: 0.001, facing: 1.0, view: 45.0, most: 0.0 };
    let (nobody, _) = show(&mut c, vec![]);
    assert_eq!(c.ui.ground.len(), 6);
    let edge = |f: fn(f32, f32) -> f32, g: fn(&Vertex) -> f32, v: &[Vertex]| v.iter().map(g).reduce(f).unwrap();
    let (left, right, top, bottom) = (
        edge(f32::min, |v| v.x, &c.ui.ground),
        edge(f32::max, |v| v.x, &c.ui.ground),
        edge(f32::min, |v| v.y, &c.ui.ground),
        edge(f32::max, |v| v.y, &c.ui.ground),
    );
    assert!(left > 1600.0 && right < 1920.0 && top > 0.0 && bottom < 300.0 && ((right - left) - (bottom - top)).abs() < 0.01);
    // The hero is in the middle of the ground
    let mid = |g: fn(&Vertex) -> f32| c.ui.ground.iter().map(g).sum::<f32>() / 6.0;
    assert!((mid(|v| v.u) - 0.5).abs() < 1e-4 && (mid(|v| v.v) - 0.25).abs() < 1e-4);
    // Somebody near and somebody far away, in every direction: all of it stays inside, and only the far one gets an arrow
    for degrees in (0..360).step_by(7) {
        let (near, a) = show(&mut c, vec![mark(1, degrees as f32, 15.0)]);
        let (far, b) = show(&mut c, vec![mark(4, degrees as f32, 700.0)]);
        assert_eq!((a, b), (1, 1));
        assert_eq!(far.len(), near.len() + 12, "{degrees}");
        let (ground, new) = (&c.ui.ground, |v: &[Vertex]| {
            v.iter().filter(|p| !nobody.iter().any(|o| (o.x, o.y, o.u, o.v, o.color) == (p.x, p.y, p.u, p.v, p.color))).copied().collect::<Vec<_>>()
        });
        assert_eq!(ground.len(), 6);
        for (v, off) in [(new(&near), 15.0 / 45.0), (new(&far), 0.75)] {
            assert!(v.iter().all(|p| p.x >= left - 1.0 && p.x <= right + 1.0 && p.y >= top - 1.0 && p.y <= bottom + 1.0), "{degrees}");
            // and in the right direction
            let (x, y) = (
                v.iter().map(|p| p.x).sum::<f32>() / v.len() as f32 - (left + right) / 2.0,
                v.iter().map(|p| p.y).sum::<f32>() / v.len() as f32 - (top + bottom) / 2.0,
            );
            let (sin, cos) = (degrees as f32).to_radians().sin_cos();
            let l = (x * x + y * y).sqrt();
            assert!(l > off * 0.6 * (right - left) / 2.0 && (x * sin - y * cos) / l > 0.95, "{degrees}: {x} {y}");
        }
    }
    // Several in one direction are one sign, and what can be handed in comes first
    let (_, n) = show(&mut c, vec![mark(4, 90.0, 300.0), mark(2, 91.0, 900.0), mark(4, 89.0, 500.0)]);
    assert_eq!(n, 1);
    // The player zooms, a step at a time, never beyond the picture, and back again
    let wide = |c: &mut Core| {
        for _ in 0..200 {
            show(c, vec![]);
        }
        let (a, b) = (edge(f32::min, |v| v.u, &c.ui.ground), edge(f32::max, |v| v.u, &c.ui.ground));
        (b - a) / 0.002
    };
    assert!((wide(&mut c) - 45.0).abs() < 0.1);
    ffi::questie_chart_zoom(&mut c, 1);
    assert!((wide(&mut c) - 36.0).abs() < 0.1);
    for _ in 0..20 {
        ffi::questie_chart_zoom(&mut c, -1);
    }
    c.ui.chart.most = 60.0;
    assert!((wide(&mut c) - 60.0).abs() < 0.1);
    ffi::questie_chart_zoom(&mut c, 0);
    assert!((wide(&mut c) - 45.0).abs() < 0.1);
    // It comes closer smoothly
    c.ui.chart.view = 16.0;
    show(&mut c, vec![]);
    let first = c.ui.reach;
    assert!(first < 45.0 && first > 35.0 && (wide(&mut c) - 16.0).abs() < 0.1);
    c.game.all.zoom = f32::NAN;
    assert!((wide(&mut c) - 16.0).abs() < 0.1);
    c.game.all.zoom = 1.0;
    // Its own switch, and nothing in a talk
    c.game.all.chart = false;
    assert!(show(&mut c, vec![mark(1, 0.0, 5.0)]).0.is_empty() && c.ui.ground.is_empty());
    c.game.all.chart = true;
    show(&mut c, vec![]);
    c.ui.around = None;
    assert!(c.frame(1920.0, 1080.0, 0.016, true).is_empty());
    assert!(c.ui.ground.is_empty());
}

#[test]
fn new_entries_say_nothing_on_the_screen() {
    let mut c = core();
    c.open = false;
    c.ui.around = None;
    let (title, code) = {
        let q = &c.game.web.quests[8];
        (q.title.clone(), q.code.clone())
    };
    let j = |e: &[&str]| vec![Topic { title: title.clone(), code: code.clone(), note: false, status: 1, entries: e.iter().map(|x| x.to_string()).collect() }];
    c.journal(j(&["Raz"]));
    c.journal(j(&["Raz", "Dwa"]));
    c.game.all.heroes[c.game.hero].tracked = None;
    for _ in 0..200 {
        assert!(c.frame(1920.0, 1080.0, 0.05, true).is_empty());
    }
}

#[test]
fn asking_for_a_hint_changes_no_view() {
    let mut c = core();
    let list = |c: &Core| c.game.quests(1).iter().map(|q| q.id).collect::<Vec<_>>();
    let hint = c.game.hints(1).into_iter().find(|h| h.found).expect("a place with a hint");
    c.ui.chosen = Chosen::Place(hint.quests[0]);
    let (look, quests) = (still(&mut c), list(&c));
    let more = |a: &Act| matches!(a, Act::More(q) if *q == hint.quests[0]);
    for step in 1..=2 {
        click(&mut c, more);
        let now = still(&mut c);
        assert_eq!(c.game.me().told[&c.game.web.quests[hint.quests[0]].title], step);
        assert_eq!((now.x, now.y, now.z), (look.x, look.y, look.z), "the web has moved");
        assert!(c.ui.chosen == Chosen::Place(hint.quests[0]), "another page was opened");
        assert_eq!(list(&c), quests, "a quest has come into the views");
    }
    assert!(!c.ui.hot.iter().any(|h| more(&h.1)), "there is nothing more to ask");
}

#[test]
fn the_picture_is_given_away_once() {
    let mut c = core();
    let size = ffi::questie_atlas_size(&c);
    let mut to = vec![0u8; (size * size) as usize];
    ffi::questie_atlas(&c, to.as_mut_ptr());
    assert!(to.iter().any(|b| *b != 0));
    ffi::questie_atlas_done(&mut c);
    assert_eq!(c.atlas.pixels.p.capacity(), 0, "it still takes room");
    // The window goes on with it, and a screen of another size gets a new one
    assert_eq!(ffi::questie_atlas_size(&c), size);
    still(&mut c);
    c.frame(3440.0, 1440.0, 0.016, true);
    assert!(!c.atlas.pixels.p.is_empty());
}

#[test]
fn the_settings_fit_beside_the_column() {
    // The letters of the game are wider than those of the tests. A narrow window is the same case
    for polish in [true, false] {
        for (w, h) in [(1920.0, 1080.0), (1280.0, 720.0), (1024.0, 768.0), (800.0, 600.0), (3440.0, 1440.0), (1200.0, 1080.0), (1050.0, 1080.0)] {
            let mut c = Core::new("g2", polish, h, None, HashMap::new());
            c.show();
            for _ in 0..200 {
                c.frame(w, h, 0.016, true);
            }
            let find = |c: &Core, a: Act| c.ui.hot.iter().rev().find(|x| x.1 == a).expect("not there").0;
            let r = find(&c, Act::Settings);
            (c.input().x, c.input().y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
            for down in [false, true, false] {
                c.input().down = down;
                c.frame(w, h, 0.016, true);
            }
            let column = find(&c, Act::View(0)).right();
            let mut below = 0.0;
            for a in [Act::Spoil(0), Act::Spoil(1), Act::Spoil(2), Act::Compass, Act::Marks, Act::Chart, Act::Sounds, Act::Own] {
                let r = find(&c, a);
                assert!(r.x >= column - 1.0, "{w} x {h}: {a:?} begins at {} under the left column, which ends at {column}", r.x);
                assert!(r.y >= below - 1.0 && r.bottom() <= h, "{w} x {h}: {a:?} from {} to {}", r.y, r.bottom());
                below = r.bottom();
            }
        }
    }
}
