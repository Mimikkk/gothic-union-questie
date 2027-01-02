//! Reader of the quests in the compiled scripts, see docs/SPEC.md, sections 5.2 to 5.6.
//!
//!     cargo run --release -- report g1|g2|km
//!     cargo run --release -- why km Q205          what stops a quest
//!     cargo run --release -- var km Q205_         values that are never reached
//!     cargo run --release -- off km FUNCTION      where a function is cut off
//!     cargo run --release -- jobs g1              jobs below a quest, see jobs.rs
mod dat;
mod export;
mod fast;
mod jobs;
mod model;
mod places;
mod report;
mod solve;
mod threads;

use dat::*;
use fast::*;
use model::*;
use solve::*;
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Instant;
use threads::*;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (Some(what), Some(g)) = (a.first(), a.get(1)) else {
        eprintln!("report|why|var|off|jobs  g1|g2|km  [name]");
        return;
    };
    let t = Instant::now();
    let d = Dat::load(g);
    let in_world = named_in_worlds(&d, g);
    let m = Model::new(d, &in_world);
    let game = game(g);
    println!("== {g}: {} dialogs, {} quests, read in {:.1?}", m.dialogs.len(), m.quests.len(), t.elapsed());
    if what == "report" {
        return whole(g, &m, game);
    }
    if what == "jobs" {
        for j in jobs::jobs(&m) {
            println!("{} {:?}", m.d.sym[j.var].name, j.dialogs.iter().map(|&i| &m.d.sym[i].name).collect::<Vec<_>>());
        }
        return;
    }
    let name = a.get(2).expect("a name").to_uppercase();
    let t = Instant::now();
    let mut s = Solver::new(&m);
    let w = s.run(&game.all_guilds(), LAST_CHAPTER, &Block::default());
    println!("solved in {:.1?}, given up on {} functions", t.elapsed(), w.wide);
    match what.as_str() {
        "why" => {
            // A quest by its code, or a function by its name
            let quest = m.quests.iter().find(|q| q.code == name);
            let from = quest.map_or_else(|| vec![m.d.by[&name]], |q| q.events.iter().filter(|e| e.kind == Kind::Create).map(|e| e.f).collect());
            let mut seen = Set::default();
            for f in from {
                why(&m, &s, &w, f, 0, &mut seen);
            }
        }
        "var" => {
            for (f, writes) in m.writes.iter().enumerate() {
                for x in writes.iter().filter(|x| m.d.sym[x.var].name.starts_with(&name) && !w.reaches(f, x.k)) {
                    println!(
                        "{} = {:?} not reached in {} (entered {}), values {}",
                        m.d.sym[x.var].name,
                        x.value,
                        m.d.sym[f].name,
                        w.done[f],
                        s.show(&w, x.var)
                    );
                }
            }
        }
        "off" => off(&m, &s, &w, m.d.by[&name]),
        "show" => println!("{}", m.d.show(m.d.by[&name])),
        _ => eprintln!("unknown command {what}"),
    }
}

/// Conditions after which nothing can follow.
fn off(m: &Model, s: &Solver, w: &World, f: usize) {
    let o = m.body(f);
    for k in 1..o.len() {
        if !w.reaches(f, k - 1) || w.reaches(f, k) || o[k - 1].t != op::JUMP_IF {
            continue;
        }
        let part = &o[k.saturating_sub(10)..k];
        println!("{k}: {}", part.iter().map(|&x| m.d.word(x)).collect::<Vec<_>>().join(" "));
        for x in part.iter().filter(|x| x.t == op::PUSH_VAR && m.tracked[x.v as usize]) {
            println!("      {} {}", m.d.name(x.v), s.show(w, x.v as usize));
        }
    }
}

fn why(m: &Model, s: &Solver, w: &World, f: usize, depth: usize, seen: &mut Set<usize>) {
    if depth > 30 || !seen.insert(f) {
        return;
    }
    let pad = "  ".repeat(depth);
    let state = if w.done[f] {
        "entered"
    } else if m.cheat[f] {
        "cheat"
    } else {
        "NOT entered"
    };
    println!("{pad}{} {state}", m.d.sym[f].name);
    if w.done[f] {
        return;
    }
    for i in m.dialogs.iter().filter(|i| m.info.get(i) == Some(&f)) {
        let Some(&c) = m.cond.get(i) else { continue };
        println!("{pad}  dialog {} {} | {}", m.d.sym[*i].name, if w.live[*i] { "live" } else { "DEAD" }, m.d.show(c));
        for x in m.body(c).iter().filter(|x| x.t == op::PUSH_VAR && m.tracked[x.v as usize]) {
            println!("{pad}      {} {}", m.d.name(x.v), s.show(w, x.v as usize));
        }
        for x in m.body(c).iter().filter(|x| x.t == op::PUSH_INT) {
            let Some(j) = usize::try_from(x.v).ok().filter(|&j| j < m.is_dialog.len() && m.is_dialog[j]) else { continue };
            println!("{pad}      {} {}", m.d.sym[j].name, if w.live[j] { "live" } else { "DEAD" });
            if let (false, Some(&f)) = (w.live[j], m.info.get(&j)) {
                why(m, s, w, f, depth + 1, seen);
            }
        }
    }
    for &c in m.callers[f].iter().filter(|&&c| !m.is_dialog[c]) {
        // Items that use this function, and who makes them
        for (g, made) in m.makes.iter().enumerate() {
            for &(k, _) in made.iter().filter(|x| x.1 == c) {
                println!("{pad}    made in {} (entered {}, reached {})", m.d.sym[g].name, w.done[g], w.reaches(g, k));
            }
        }
        why(m, s, w, c, depth + 1, seen);
    }
}

fn whole(g: &str, m: &Model, game: &Game) {
    let t = Instant::now();
    let f = facts(m, game);
    println!("solved {} times in {:.1?}", m.quests.len() + game.sides.len() * LAST_CHAPTER as usize + 1, t.elapsed());
    // Archolos must not be told: only the codes
    let label = |i: usize| if g == "km" { m.quests[i].code.clone() } else { m.quests[i].title.clone() };
    let quests = 0..m.quests.len();
    for (s, side) in game.sides.iter().enumerate() {
        let can = f.first.iter().filter(|x| x[s].is_some()).count();
        let only: Vec<String> = quests.clone().filter(|&q| f.first[q].iter().enumerate().all(|(k, c)| c.is_some() == (k == s))).map(label).collect();
        println!("{}: {can}, only there {}: {}", side.name, only.len(), only.join(", "));
    }
    println!("never: {:?}", quests.filter(|&q| f.first[q].iter().all(|c| c.is_none())).map(label).collect::<Vec<_>>());
    let mut kinds: BTreeMap<Link, usize> = BTreeMap::new();
    for l in f.links.values() {
        *kinds.entry(*l).or_default() += 1;
    }
    let touched: Set<usize> = f.links.keys().flat_map(|&(a, b)| [a, b]).collect();
    println!("links {kinds:?}, quests with one: {} of {}", touched.len(), m.quests.len());
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let starts = places::starts(m);
    let placed = report::placed(&root, g, m, &f, &starts);
    report::write(&root, g, m, game, &f, &starts, &placed);
    export::write(&root, g, m, game, &f, &starts, &placed);
}
