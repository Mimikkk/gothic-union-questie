//! Links between quests: each quest is left out once, and what cannot happen then hangs on it.
use crate::fast::*;
use crate::model::*;
use crate::solve::*;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Link {
    /// The second one cannot begin without the first
    Opens,
    /// The second one cannot be finished without the first
    Finishes,
    /// The second one gets a thought from the first
    Tells,
    /// Both belong to one conversation
    Together,
}

pub struct Side {
    pub name: &'static str,
    pub guilds: &'static [i32],
}

pub struct Game {
    pub sides: &'static [Side],
    /// Guilds of a hero who has not decided yet
    pub none: &'static [i32],
}

pub const LAST_CHAPTER: i32 = 6;

const G1: Game = Game {
    sides: &[Side { name: "Stary Obóz", guilds: &[1, 2, 3, 4] }, Side { name: "Nowy Obóz", guilds: &[6, 7, 8] }, Side { name: "Bractwo", guilds: &[12, 13] }],
    none: &[0],
};
const G2: Game = Game {
    sides: &[Side { name: "straż", guilds: &[1, 2] }, Side { name: "najemnicy", guilds: &[6, 7] }, Side { name: "klasztor", guilds: &[4, 5] }],
    none: &[0],
};
const ARCHOLOS: Game = Game { sides: &[Side { name: "straż", guilds: &[2] }, Side { name: "Araxos", guilds: &[7] }], none: &[0, 3] };

pub fn game(g: &str) -> &'static Game {
    match g {
        "g1" => &G1,
        "g2" => &G2,
        _ => &ARCHOLOS,
    }
}

impl Game {
    pub fn all_guilds(&self) -> Vec<i32> {
        self.none.iter().chain(self.sides.iter().flat_map(|s| s.guilds)).copied().collect()
    }
}

/// Runs a job for 0..n on all processors. Each one gets its own helper.
pub fn parallel<H: Clone + Sync, T: Send>(n: usize, helper: &H, job: impl Fn(&mut H, usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let work = || {
        let (mut h, mut out) = (helper.clone(), vec![]);
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            if i >= n {
                return out;
            }
            out.push((i, job(&mut h, i)));
        }
    };
    let threads = std::thread::available_parallelism().map_or(4, |x| x.get());
    let mut all: Vec<(usize, T)> = std::thread::scope(|s| {
        let hands: Vec<_> = (0..threads).map(|_| s.spawn(work)).collect();
        hands.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    all.sort_by_key(|x| x.0);
    all.into_iter().map(|x| x.1).collect()
}

pub struct Facts {
    /// First chapter for each side, by quest
    pub first: Vec<Vec<Option<i32>>>,
    pub links: BTreeMap<(usize, usize), Link>,
}

pub fn facts(m: &Model, g: &Game) -> Facts {
    let last = LAST_CHAPTER as usize;
    // The first run teaches the solver, the others start from what it knows
    let mut solver = Solver::new(m);
    let base = solver.run(&g.all_guilds(), LAST_CHAPTER, &Block::default());
    let begins = parallel(g.sides.len() * last, &solver, |s, i| {
        let guilds = [g.none, g.sides[i / last].guilds].concat();
        let w = s.run(&guilds, (i % last) as i32 + 1, &Block::default());
        m.quests.iter().map(|q| w.begins(q)).collect::<Vec<_>>()
    });
    let chapter = |q: usize, s: usize| (0..last).find(|c| begins[s * last + c][q]).map(|c| c as i32 + 1);
    let first = (0..m.quests.len()).map(|q| (0..g.sides.len()).map(|s| chapter(q, s)).collect()).collect();
    Facts { first, links: links(m, g, &solver, &base) }
}

fn links(m: &Model, g: &Game, solver: &Solver, base: &World) -> BTreeMap<(usize, usize), Link> {
    let q = &m.quests;
    let all = g.all_guilds();
    let own: Vec<Set<usize>> = q.iter().map(|x| x.events.iter().filter(|e| e.kind == Kind::Create).map(|e| e.f).collect()).collect();
    let talks: Vec<Set<usize>> = own.iter().map(|x| x.iter().flat_map(|&f| m.dialogs_of(f)).collect()).collect();

    // For each quest: what hangs on it
    let hangs: Vec<BTreeMap<usize, Link>> = parallel(q.len(), solver, |s, a| {
        let w = s.run(&all, LAST_CHAPTER, &Block::quest(m, &q[a]));
        let mut out = BTreeMap::new();
        for b in (0..q.len()).filter(|&b| b != a && base.begins(&q[b])) {
            if !w.begins(&q[b]) {
                out.insert(b, Link::Opens);
                continue;
            }
            let of = |kind: Kind| q[b].events.iter().filter(move |e| e.kind == kind).filter(|e| base.happens(e)).collect::<Vec<_>>();
            let ends = of(Kind::End);
            if !ends.is_empty() && ends.iter().all(|e| !w.happens(e)) {
                out.insert(b, Link::Finishes);
                continue;
            }
            let lost: Vec<&Event> = of(Kind::Entry).into_iter().filter(|e| !w.happens(e) && !own[b].contains(&e.f)).collect();
            if !lost.is_empty() {
                let same = lost.iter().all(|e| own[a].contains(&e.f));
                out.insert(b, if same { Link::Together } else { Link::Tells });
            }
        }
        out
    });

    let opens = |a: usize, b: usize| hangs[a].get(&b) == Some(&Link::Opens);
    let pair = |a: usize, b: usize| (a.min(b), a.max(b));
    let mut out = BTreeMap::new();
    let mut together = BTreeSet::new();
    for a in 0..q.len() {
        for (&b, &link) in &hangs[a] {
            // One conversation, or each needs the other
            if link == Link::Together || !talks[a].is_disjoint(&talks[b]) || opens(a, b) && opens(b, a) {
                together.insert(pair(a, b));
                continue;
            }
            // What A gives through C belongs to C
            let through = |c: usize| c != a && c != b && opens(a, c) && !opens(c, a) && !opens(b, c) && hangs[c].get(&b).is_some_and(|&l| l <= link);
            if !(0..q.len()).any(through) {
                out.insert((a, b), link);
            }
        }
    }
    // Written down in one function. One that touches many quests says nothing about them
    let mut by: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    for (i, x) in q.iter().enumerate() {
        for e in x.events.iter().filter(|e| base.happens(e)) {
            by.entry(e.f).or_default().insert(i);
        }
    }
    for x in by.values().filter(|x| x.len() < 4) {
        for &a in x {
            for &b in x.iter().filter(|&&b| a < b) {
                if !out.contains_key(&(a, b)) && !out.contains_key(&(b, a)) {
                    together.insert((a, b));
                }
            }
        }
    }
    for (a, b) in together {
        out.remove(&(b, a));
        out.insert((a, b), Link::Together);
    }
    out
}
