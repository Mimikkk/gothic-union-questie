//! Where the people of the quests are.
use crate::dat::*;
use crate::model::*;
use crate::fast::*;

#[derive(Default)]
struct Person {
    routine: Option<usize>,
    id: Option<i32>,
    name: Option<String>,
    put: Option<String>,
}

pub struct Start {
    pub waypoint: String,
    pub person: String,
}

/// Hours at each waypoint, the longest first.
fn routine(m: &Model, f: usize) -> Vec<(String, i32)> {
    let o = m.body(f);
    let mut hours: Vec<(String, i32)> = vec![];
    for k in 3..o.len() {
        let name = m.d.callee(o[k]);
        if !name.starts_with("TA_") {
            continue;
        }
        let args = &o[k.saturating_sub(7)..k];
        let Some(w) = args.iter().rev().find_map(|x| m.d.text(*x)) else { continue };
        let n: Vec<i32> = args.iter().filter(|x| x.t == op::PUSH_INT).map(|x| x.v).collect();
        let (from, to) = match n.len() {
            l if name.contains("MIN") && l >= 4 => (n[l - 4], n[l - 2]),
            l if l >= 2 => (n[l - 2], n[l - 1]),
            _ => (0, 1),
        };
        let h = match (to - from).rem_euclid(24) {
            0 => 24,
            h => h,
        };
        match hours.iter_mut().find(|x| x.0 == w) {
            Some(x) => x.1 += h,
            None => hours.push((w.to_string(), h)),
        }
    }
    hours.sort_by_key(|x| -x.1);
    hours
}

/// Waits outside of the map
fn away(w: &str) -> bool {
    w.to_uppercase().starts_with("TOT")
}

/// For each quest the waypoint and the name of the person with whom it begins.
pub fn starts(m: &Model) -> Vec<Option<Start>> {
    let d = &m.d;
    let var = |n: &str| d.by.get(n).map_or(-9, |&i| i as i32);
    let (npc, daily, id, name) = (var("C_INFO.NPC"), var("C_NPC.DAILY_ROUTINE"), var("C_NPC.ID"), var("C_NPC.NAME"));
    let mut people: Map<usize, Person> = Map::default();
    let mut who: Map<usize, usize> = Map::default();
    let mut later: Map<i32, Vec<(bool, usize)>> = Map::default();
    for i in 0..d.sym.len() {
        let o = m.body(i);
        for k in 2..o.len() {
            if d.callee(o[k]) == "WLD_INSERTNPC" {
                if let (Some(w), Ok(p)) = (d.text(o[k - 1]), usize::try_from(o[k - 2].v)) {
                    people.entry(p).or_default().put.get_or_insert(w.to_string());
                }
            }
            if o[k - 1].t != op::PUSH_VAR || d.sym[i].kind != INSTANCE {
                continue;
            }
            let (to, from, t) = (o[k - 1].v, o[k - 2], o[k].t);
            if to == npc && t == op::ASSIGN && m.is_dialog[i] {
                who.insert(i, from.v as usize);
            } else if to == daily && matches!(t, op::ASSIGN | op::ASSIGN_FUNC) {
                people.entry(i).or_default().routine = usize::try_from(from.v).ok();
            } else if to == id && t == op::ASSIGN && from.t == op::PUSH_INT {
                people.entry(i).or_default().id = Some(from.v);
            } else if to == name && matches!(t, op::ASSIGN | op::ASSIGN_STR) {
                people.entry(i).or_default().name = d.text(from).map(str::to_string);
            }
        }
        if let Some((n, x)) = d.sym[i].name.strip_prefix("RTN_").and_then(|r| r.rsplit_once('_')) {
            if let (Ok(x), false) = (x.parse(), o.is_empty()) {
                later.entry(x).or_default().push((n != "START", i));
            }
        }
    }
    let on_map = |f: usize| routine(m, f).into_iter().map(|w| w.0).find(|w| !away(w));
    let home = |p: usize| -> Option<String> {
        let x = people.get(&p)?;
        let first = x.routine.and_then(|f| routine(m, f).into_iter().next()).map(|w| w.0);
        if let Some(w) = first.filter(|w| !away(w)) {
            return Some(w);
        }
        // Waits outside of the map: the first other routine that is on it
        let mut other = x.id.and_then(|i| later.get(&i).cloned()).unwrap_or_default();
        other.sort();
        other.iter().find_map(|&(_, f)| on_map(f)).or_else(|| x.put.clone().filter(|w| !away(w)))
    };
    // Guards and diggers share their names, people with a story do not
    let mut names: Map<&str, usize> = Map::default();
    people.values().filter_map(|p| p.name.as_deref()).for_each(|n| *names.entry(n).or_default() += 1);
    // The person with whom it begins most often. Of several the one whose name is in the quest
    let start = |q: &Quest| {
        let mut all: Vec<(usize, usize)> = vec![];
        for e in q.events.iter().filter(|e| e.kind == Kind::Create) {
            for i in m.dialogs_of(e.f) {
                let Some(&p) = who.get(&i) else { continue };
                match all.iter_mut().find(|x| x.0 == p) {
                    Some(x) => x.1 += 1,
                    None => all.push((p, 1)),
                }
            }
        }
        let places: Vec<Option<String>> = all.iter().map(|x| home(x.0)).collect();
        let title = q.title.to_lowercase();
        let name = |p: usize| people.get(&p).and_then(|x| x.name.clone()).unwrap_or_default();
        // How many of the others are at the same place
        let near = |w: &Option<String>| places.iter().filter(|o| o.is_some() && area(o) == area(w)).count();
        let best = (0..all.len()).filter(|&k| places[k].is_some()).max_by_key(|&k| {
            let n = name(all[k].0).to_lowercase();
            let own = names.get(name(all[k].0).as_str()) == Some(&1);
            (n.len() > 3 && title.contains(&n), own, near(&places[k]), all[k].1, std::cmp::Reverse(k))
        })?;
        Some(Start { waypoint: places[best].clone()?, person: name(all[best].0) })
    };
    m.quests.iter().map(start).collect()
}

/// The first two words of a waypoint.
fn area(w: &Option<String>) -> String {
    w.as_deref().unwrap_or("").to_uppercase().split('_').take(2).collect::<Vec<_>>().join("_")
}
