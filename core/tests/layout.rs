//! Who gets the room: the edge of the paper, pages of their own, folded lists, notes, and places instead of quests in the web.
use questie_core::game::*;
use questie_core::ui::*;
use questie_core::*;
use std::collections::HashMap;

/// A long journal: some quests go on, many are done, and there are notes
fn core(game: &str, on: usize, done: usize, w: f32, h: f32) -> Core {
    let mut c = Core::new(game, true, h, None, HashMap::new());
    fill(&mut c, on, done);
    c.show();
    still(&mut c, w, h);
    c
}

fn fill(c: &mut Core, on: usize, done: usize) {
    c.game.now = Now { guild: 0, chapter: 3, day: 3, hour: 12, minute: 0 };
    let mut j: Vec<Topic> = c
        .game
        .web
        .quests
        .iter()
        .take(on + done)
        .enumerate()
        .map(|(n, q)| Topic { title: q.title.clone(), code: q.code.clone(), note: false, status: if n < on { 1 } else { 2 }, entries: vec!["Wpis".into()] })
        .collect();
    j.extend((0..60).map(|n| Topic { title: format!("Notatka {n}"), code: format!("N{n}"), note: true, status: 1, entries: vec!["TRUTKA\\n-Rdest".into()] }));
    c.game.journal(vec![]);
    c.game.journal(j);
}

fn still(c: &mut Core, w: f32, h: f32) {
    for _ in 0..150 {
        c.frame(w, h, 0.016, true);
    }
}

fn find(c: &Core, what: impl Fn(&Act) -> bool) -> Option<draw::Rect> {
    c.ui.hot.iter().rev().find(|h| what(&h.1)).map(|h| h.0)
}

fn click(c: &mut Core, what: impl Fn(&Act) -> bool) {
    let r = find(c, what).expect("nothing to click");
    (c.input().x, c.input().y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    for down in [false, true, false] {
        c.input().down = down;
        c.frame(1920.0, 1080.0, 0.016, true);
    }
}

fn key(c: &mut Core, k: Key) {
    c.input().keys.push(k);
    still(c, 1920.0, 1080.0);
}

fn written(c: &mut Core) -> Vec<String> {
    let all = std::rc::Rc::new(std::cell::RefCell::new(vec![]));
    c.ui.written = Some(all.clone());
    c.frame(1920.0, 1080.0, 0.016, true);
    let t = all.borrow().clone();
    t
}

fn paper(c: &Core) -> Option<Area> {
    c.ui.areas.iter().find(|a| a.id == SHEET).copied()
}

#[test]
fn the_edge_of_the_paper() {
    let dir = std::env::temp_dir().join(format!("questie-edge-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("heroes.json");
    let mut c = Core::new("g2", true, 1080.0, Some(file.clone()), HashMap::new());
    fill(&mut c, 9, 40);
    c.show();
    key(&mut c, Key::View(2));
    let usual = paper(&c).unwrap().r;
    // In the journal the paper has more room than the list
    assert!(usual.w > c.ui.areas.iter().find(|a| a.id == JOURNAL).unwrap().r.w);
    let pull = |c: &mut Core, to: f32| {
        let r = find(c, |a| *a == Act::Edge).unwrap();
        c.input().y = 500.0;
        for (x, down) in [(r.x + 3.0, false), (r.x + 3.0, true), (to, true), (to, false)] {
            (c.input().x, c.input().down) = (x, down);
            c.frame(1920.0, 1080.0, 0.016, true);
        }
        still(c, 1920.0, 1080.0);
    };
    pull(&mut c, 1200.0);
    let edge = find(&c, |a| *a == Act::Edge).unwrap();
    assert!((edge.x - 1200.0).abs() < 12.0 && paper(&c).unwrap().r.w < usual.w);
    // Never so far that nothing is left of one of them
    for to in [0.0, 1919.0] {
        pull(&mut c, to);
        let list = c.ui.areas.iter().find(|a| a.id == JOURNAL).unwrap().r;
        assert!(list.w > 300.0 && paper(&c).unwrap().r.w > 250.0, "{} and {}", list.w, paper(&c).unwrap().r.w);
    }
    pull(&mut c, 1200.0);
    // Each view has its own, and it is still there next time
    let mine = paper(&c).unwrap().r;
    key(&mut c, Key::View(3));
    assert_ne!(paper(&c).unwrap().r, mine);
    key(&mut c, Key::View(2));
    c.game.save();
    let mut c = Core::new("g2", true, 1080.0, Some(file.clone()), HashMap::new());
    fill(&mut c, 9, 40);
    c.show();
    still(&mut c, 1920.0, 1080.0);
    assert_eq!(paper(&c).unwrap().r, mine);
    // One click does nothing, two bring it back
    click(&mut c, |a| *a == Act::Edge);
    assert_eq!(paper(&c).unwrap().r, mine);
    click(&mut c, |a| *a == Act::Edge);
    still(&mut c, 1920.0, 1080.0);
    assert_eq!(paper(&c).unwrap().r, usual);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn pages_of_their_own() {
    let mut c = core("g2", 9, 40, 1920.0, 1080.0);
    key(&mut c, Key::View(2));
    let both = paper(&c).unwrap().r.w;
    click(&mut c, |a| *a == Act::Big(true));
    still(&mut c, 1920.0, 1080.0);
    assert!(paper(&c).unwrap().r.w > both && !c.ui.areas.iter().any(|a| a.id == JOURNAL));
    // Back to the list, a click on a quest opens the paper, and Esc goes back before it closes
    click(&mut c, |a| *a == Act::Turn(false));
    still(&mut c, 1920.0, 1080.0);
    assert!(paper(&c).is_none());
    click(&mut c, |a| matches!(a, Act::Quest(_)));
    still(&mut c, 1920.0, 1080.0);
    assert!(paper(&c).is_some());
    key(&mut c, Key::Close);
    assert!(paper(&c).is_none() && c.open);
    // The key of the journal closes all of it at once
    click(&mut c, |a| matches!(a, Act::Quest(_)));
    c.input().keys.push(Key::Shut);
    c.frame(1920.0, 1080.0, 0.016, true);
    assert!(!c.open);
    // The other views are as they were
    c.show();
    key(&mut c, Key::View(3));
    assert!(paper(&c).is_some() && c.ui.areas.iter().any(|a| a.id == PEOPLE));
    key(&mut c, Key::View(2));
    assert!(paper(&c).is_none());
    click(&mut c, |a| *a == Act::Split);
    still(&mut c, 1920.0, 1080.0);
    assert_eq!(paper(&c).unwrap().r.w, both);
    // The web with all of the room: one click marks a quest, the second one opens it
    key(&mut c, Key::View(0));
    click(&mut c, |a| *a == Act::Big(false));
    let q = c.game.quests(0)[3].id;
    c.ui.chosen = Chosen::Nothing;
    c.ui.center = Some(q);
    still(&mut c, 1920.0, 1080.0);
    for there in [false, true] {
        // The mouse has to be on it before it can be hit
        let l = c.ui.look.unwrap();
        let (x, y) = (c.game.web.quests[q].x, c.game.web.quests[q].y);
        (c.input().x, c.input().y) = mid(&c, l, x, y);
        c.frame(1920.0, 1080.0, 0.016, true);
        for down in [true, false] {
            c.input().down = down;
            c.frame(1920.0, 1080.0, 0.016, true);
        }
        c.frame(1920.0, 1080.0, 0.016, true);
        assert_eq!(c.ui.chosen, Chosen::Quest(q));
        assert_eq!(paper(&c).is_some(), there);
    }
}

/// Where a point of the web is on the screen, from the part that the web has
fn mid(c: &Core, l: Look, x: f32, y: f32) -> (f32, f32) {
    let r = c.ui.web();
    (r.x + r.w / 2.0 + (x - l.x) * l.z, r.y + r.h / 2.0 + (y - l.y) * l.z)
}

#[test]
fn folded_lists_and_notes() {
    let mut c = core("g2", 9, 40, 1920.0, 1080.0);
    key(&mut c, Key::View(2));
    let rows = |c: &Core| c.ui.hot.iter().filter(|h| matches!(h.1, Act::Quest(_))).count();
    assert_eq!(rows(&c), 9);
    let t = written(&mut c);
    assert!(t.contains(&"Ukończone (40)".into()) && !t.iter().any(|l| l.starts_with("Notatka ")));
    // The arrows do not go into what is folded up
    for _ in 0..12 {
        c.input().keys.push(Key::Down);
        c.frame(1920.0, 1080.0, 0.016, true);
    }
    let Chosen::Quest(q) = c.ui.chosen else { panic!() };
    assert!(c.game.quests(0).iter().any(|x| x.id == q && x.state == State::Active));
    click(&mut c, |a| *a == Act::Fold(1));
    still(&mut c, 1920.0, 1080.0);
    assert!(rows(&c) > 9);
    click(&mut c, |a| *a == Act::Fold(1));
    // What is searched for is found there as well
    let done = c.game.quests(0).iter().find(|x| x.state == State::Done).unwrap().quest.title.clone();
    c.ui.find = done.clone();
    assert!(written(&mut c).contains(&done));
    c.ui.find.clear();
    // The notes: the first one is on the paper, with real lines, and the quest comes back afterwards
    let before = c.ui.chosen;
    key(&mut c, Key::View(4));
    assert_eq!(c.ui.chosen, Chosen::Note(0));
    let t = written(&mut c);
    assert!(t.contains(&"-Rdest".into()) && !t.iter().any(|l| l.contains("\\n")));
    c.input().keys.push(Key::Down);
    c.frame(1920.0, 1080.0, 0.016, true);
    assert_eq!(c.ui.chosen, Chosen::Note(1));
    key(&mut c, Key::Tab);
    assert_eq!((c.ui.view, c.ui.chosen), (0, before));
}

#[test]
fn the_wheel_beside_a_list() {
    let mut c = core("g2", 60, 20, 1920.0, 1080.0);
    for (view, id) in [(2, JOURNAL), (3, PEOPLE), (4, NOTES)] {
        key(&mut c, Key::View(view));
        let a = *c.ui.areas.iter().find(|a| a.id == id).unwrap();
        assert!(a.most > 0.0, "view {view}");
        // Over the left column, just beside the list, and over a paper that is seen whole
        for x in [a.r.x - 100.0, a.r.x - 3.0, a.r.right() + 200.0] {
            c.ui.scroll_to(id, 0.0);
            (c.input().x, c.input().y, c.input().wheel) = (x, 600.0, -1.0);
            still(&mut c, 1920.0, 1080.0);
            assert!(c.ui.scroll[&id] > 10.0, "view {view} at {x}");
        }
        c.ui.scroll_to(id, 0.0);
        key(&mut c, Key::PageDown);
        assert!((c.ui.scroll[&id] - (a.r.h * 0.85).min(a.most)).abs() < 2.0);
        key(&mut c, Key::PageUp);
        assert_eq!(c.ui.scroll[&id], 0.0);
    }
}

#[test]
fn places_from_far_away() {
    for game in ["g1", "g2", "archolos"] {
        for (w, h) in [(1920.0, 1080.0), (1280.0, 720.0), (1024.0, 768.0), (3840.0, 2160.0)] {
            let mut c = core(game, 11, 56, w, h);
            assert!(c.ui.grouped, "{game} {w}");
            let all: Vec<(draw::Rect, usize)> = c.ui.hot.iter().filter_map(|h| if let Act::Group(q) = h.1 { Some((h.0, q)) } else { None }).collect();
            let quests = c.game.quests(0);
            // Every quest is in one of them
            for q in &quests {
                assert!(
                    all.iter().any(|g| g.1 == q.id || !q.quest.place.is_empty() && c.game.web.quests[g.1].place == q.quest.place),
                    "{game}: {}",
                    q.quest.title
                );
            }
            // They do not lie on each other, and all are seen
            let r = c.ui.web();
            for (n, a) in all.iter().enumerate() {
                assert!(a.0.x >= r.x && a.0.right() <= r.right() && a.0.y >= r.y && a.0.bottom() <= r.bottom(), "{game} {w}: {:?} outside", a.0);
                for b in &all[n + 1..] {
                    let o = a.0.and(b.0);
                    assert!(o.w <= 1.0 || o.h <= 1.0, "{game} {w}: two at one place");
                }
            }
            // The largest one opens
            let count = |g: &(draw::Rect, usize)| quests.iter().filter(|q| q.quest.place == c.game.web.quests[g.1].place).count();
            let big = all.iter().filter(|g| !c.game.web.quests[g.1].place.is_empty()).max_by_key(|g| count(g)).unwrap();
            (c.input().x, c.input().y) = (big.0.x + big.0.w / 2.0, big.0.y + big.0.h / 2.0);
            for down in [false, true, false] {
                c.input().down = down;
                c.frame(w, h, 0.016, true);
            }
            still(&mut c, w, h);
            assert!(!c.ui.grouped, "{game} {w}");
        }
    }
}
