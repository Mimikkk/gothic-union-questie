//! When a sound is heard and when not.
use questie_core::game::*;
use questie_core::*;
use std::collections::HashMap;

fn topic(title: &str, status: i32, entries: usize) -> Topic {
    Topic { title: title.into(), code: String::new(), note: false, status, entries: (0..entries).map(|n| format!("{title} {n}")).collect() }
}

fn game() -> Game {
    let mut g = Core::new("g1", true, 1080.0, None, HashMap::new()).game;
    g.all.sounds = true;
    g.new_game();
    // The plugin tells the journal once soon after a new game
    g.journal(vec![]);
    assert_eq!(g.take_sound(), Sound::None);
    g
}

fn hear(g: &mut Game, j: Vec<Topic>) -> Sound {
    g.journal(j);
    let s = g.take_sound();
    assert_eq!(g.take_sound(), Sound::None, "only once");
    s
}

#[test]
fn taken_and_done() {
    let mut g = game();
    assert_eq!(hear(&mut g, vec![topic("A", 1, 1)]), Sound::Accept);
    // The same again, and a new entry in a quest that goes on
    assert_eq!(hear(&mut g, vec![topic("A", 1, 1)]), Sound::None);
    assert_eq!(hear(&mut g, vec![topic("A", 1, 2)]), Sound::None);
    assert_eq!(hear(&mut g, vec![topic("A", 2, 3)]), Sound::Complete);
    // An entry after the end
    assert_eq!(hear(&mut g, vec![topic("A", 2, 4)]), Sound::None);
    // Taken and done in one talk
    assert_eq!(hear(&mut g, vec![topic("A", 2, 4), topic("B", 2, 1)]), Sound::Complete);
}

#[test]
fn several_at_once_are_one() {
    let mut g = game();
    assert_eq!(hear(&mut g, vec![topic("A", 1, 1), topic("B", 1, 1), topic("C", 1, 1)]), Sound::Accept);
    assert_eq!(hear(&mut g, vec![topic("A", 2, 2), topic("B", 2, 2), topic("C", 3, 2), topic("D", 1, 1)]), Sound::Complete);
    // Two changes before anybody has asked
    g.journal(vec![topic("A", 2, 2), topic("B", 2, 2), topic("C", 3, 2), topic("D", 2, 1)]);
    g.journal(vec![topic("A", 2, 2), topic("B", 2, 2), topic("C", 3, 2), topic("D", 2, 1), topic("E", 1, 1)]);
    assert_eq!(g.take_sound(), Sound::Complete);
    assert_eq!(g.take_sound(), Sound::None);
}

#[test]
fn failed_closed_and_notes_are_silent() {
    let mut g = game();
    let note = |n| Topic { note: true, ..topic("Nauczyciele", 1, n) };
    assert_eq!(hear(&mut g, vec![note(1)]), Sound::None);
    hear(&mut g, vec![note(1), topic("A", 1, 1), topic("B", 1, 1)]);
    assert_eq!(hear(&mut g, vec![note(2), topic("A", 3, 2), topic("B", 4, 2)]), Sound::None);
    assert_eq!(hear(&mut g, vec![note(2), topic("A", 3, 2), topic("B", 4, 2), topic("C", 3, 1)]), Sound::None);
}

#[test]
fn a_load_and_a_new_game_are_silent() {
    let mut g = game();
    hear(&mut g, vec![topic("A", 1, 1)]);
    let save = g.progress();
    // Later and earlier saves, one of somebody unknown, one without a number, and a sound that was still waiting
    g.journal(vec![topic("A", 1, 1), topic("B", 1, 1)]);
    for text in [save.as_str(), "77", ""] {
        for j in [vec![topic("A", 2, 2), topic("B", 1, 1)], vec![topic("A", 1, 1)], vec![]] {
            g.load(text, &j);
            assert_eq!(g.take_sound(), Sound::None, "'{text}'");
            assert_eq!(hear(&mut g, j.clone()), Sound::None);
        }
    }
    // The first change after a load is heard
    g.load(&save, &[topic("A", 1, 1)]);
    assert_eq!(hear(&mut g, vec![topic("A", 2, 2)]), Sound::Complete);
    // A new game that begins with a quest in the journal
    g.new_game();
    assert_eq!(hear(&mut g, vec![topic("Start", 1, 1)]), Sound::None);
    assert_eq!(hear(&mut g, vec![topic("Start", 1, 1), topic("A", 1, 1)]), Sound::Accept);
    // A load right after a new game
    g.new_game();
    g.load(&save, &[topic("A", 1, 1)]);
    assert_eq!(hear(&mut g, vec![topic("A", 2, 2)]), Sound::Complete);
}

#[test]
fn the_switch() {
    let mut g = game();
    g.all.sounds = false;
    assert_eq!(hear(&mut g, vec![topic("A", 1, 1)]), Sound::None);
    // What was silent does not come later
    g.all.sounds = true;
    assert_eq!(hear(&mut g, vec![topic("A", 1, 1)]), Sound::None);
    assert_eq!(hear(&mut g, vec![topic("A", 2, 1)]), Sound::Complete);
    // Files from before know nothing about it, and the choice is kept
    let old: Heroes = serde_json::from_str(r#"{"heroes":[],"view":1,"compass":true}"#).unwrap();
    assert!(!old.sounds && old.compass);
    let on: Heroes = serde_json::from_str(&serde_json::to_string(&Heroes { sounds: true, ..Default::default() }).unwrap()).unwrap();
    assert!(on.sounds);
}

#[test]
fn jobs_below_a_quest() {
    let mut g = game();
    let hear = |g: &mut Game, j: &[i32]| {
        g.hear_jobs(j);
        g.take_sound()
    };
    // What a save already has is not news
    assert_eq!(hear(&mut g, &[1, 0, 2]), Sound::None);
    assert_eq!(hear(&mut g, &[1, 0, 2]), Sound::None);
    assert_eq!(hear(&mut g, &[1, 1, 2]), Sound::Accept);
    assert_eq!(hear(&mut g, &[2, 1, 2]), Sound::Complete);
    // Failed and closed are silent, and one that was never taken is not done
    assert_eq!(hear(&mut g, &[2, 3, 2]), Sound::None);
    assert_eq!(hear(&mut g, &[2, 4, 2]), Sound::None);
    assert_eq!(hear(&mut g, &[2, 0, 2]), Sound::None);
    assert_eq!(hear(&mut g, &[2, 2, 2]), Sound::None);
    // Together with the journal it is one sound
    g.journal(vec![topic("A", 1, 1)]);
    assert_eq!(hear(&mut g, &[2, 2, 1]), Sound::Accept);
    assert_eq!(g.take_sound(), Sound::None);
    // After a load and in a new game the first look is silent
    let save = g.progress();
    g.load(&save, &[topic("A", 1, 1)]);
    assert_eq!(hear(&mut g, &[0, 1, 1]), Sound::None);
    assert_eq!(hear(&mut g, &[0, 2, 1]), Sound::Complete);
    g.new_game();
    assert_eq!(hear(&mut g, &[1, 1, 1]), Sound::None);
}

#[test]
fn every_game_knows_its_jobs() {
    for (game, job) in [("g1", "WHISTLER_BUYMYSWORD"), ("g2", "MIS_LOBARTKILLBUGS"), ("archolos", "MIS_SQ105")] {
        let c = Core::new(game, true, 1080.0, None, HashMap::new());
        let jobs = &c.game.web.jobs;
        assert!(jobs.iter().any(|j| j[0] == job) && jobs.iter().all(|j| j.len() > 1), "{game}");
    }
}
