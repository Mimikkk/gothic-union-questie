//! What the scripts contain: dialogs, calls, writes, items and the events of the quests.
use scripts::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Create,
    Entry,
    End,
}

/// Something that happens to a quest, with its place in the code.
pub struct Event {
    pub f: usize,
    pub k: usize,
    pub kind: Kind,
}

pub struct Quest {
    pub title: String,
    /// Name of the topic in the scripts, without TOPIC_
    pub code: String,
    pub events: Vec<Event>,
}

pub struct Write {
    pub var: usize,
    /// None = can be anything
    pub value: Option<i32>,
    pub k: usize,
}

/// Functions that the solver treats in a special way.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Other,
    /// Gives the address of a variable: it can be written through it
    Address,
    KnowsInfo,
    TrueGuild,
}

pub struct Model {
    pub d: Dat,
    pub cond: Map<usize, usize>,
    pub info: Map<usize, usize>,
    /// The person of a dialog, when a script has to bring them
    pub person: Map<usize, usize>,
    pub dialogs_with: Map<usize, Vec<usize>>,
    pub dialogs: Vec<usize>,
    pub is_dialog: Vec<bool>,
    /// Functions that a function starts, with the operation
    pub calls: Vec<Vec<(usize, usize)>>,
    pub callers: Vec<BTreeSet<usize>>,
    pub writes: Vec<Vec<Write>>,
    /// Items and people that a function brings into the world, with the operation
    pub makes: Vec<Vec<(usize, usize)>>,
    /// Variables with known values
    pub tracked: Vec<bool>,
    /// Never entered: console commands and helpers of the developers
    pub cheat: Vec<bool>,
    /// Started by the engine
    pub free: Vec<usize>,
    /// Functions in which the way matters
    pub branch: Vec<bool>,
    /// Operations that something jumps to
    pub target: Vec<Vec<bool>>,
    /// Loops of Ikarus change local variables behind the back of the code
    pub loops: Vec<bool>,
    pub quests: Vec<Quest>,
    pub guild: usize,
    pub chapter: Option<usize>,
    pub heroes: Vec<usize>,
    /// Logarithm of the length of the code that has to be looked at
    pub size: Vec<u8>,
    pub role: Vec<Role>,
    /// Local variables with one number
    pub local: Vec<bool>,
    /// Dialogs by the function that they start
    pub spoken: Map<usize, Vec<usize>>,
}

fn any(name: &str, parts: &[&str]) -> bool {
    parts.iter().any(|p| name.contains(p))
}

pub fn is_assign(t: u8) -> bool {
    t == op::ASSIGN || (op::ADD_ASSIGN..=op::DIV_ASSIGN).contains(&t)
}

/// Calls that give the address of a variable: it can be written through it.
pub fn is_address(d: &Dat, o: Op) -> bool {
    matches!(d.callee(o), "_@" | "MEM_GETINTADDRESS")
}

/// The value of a push, when it is a constant.
fn constant(d: &Dat, tracked: &[bool], o: Op) -> Option<i32> {
    match o.t {
        op::PUSH_INT => Some(o.v),
        op::PUSH_VAR => {
            let s = &d.sym[o.v as usize];
            let fixed = s.kind == INT && s.flags & CONST != 0 && !tracked[o.v as usize];
            s.ints.first().copied().filter(|_| fixed)
        }
        _ => None,
    }
}

impl Model {
    pub fn new(d: Dat, in_world: &[bool]) -> Model {
        let n = d.sym.len();
        let body = |i: usize| d.body[i].as_deref().unwrap_or(&[]);
        let has = |i: usize| d.body[i].is_some();
        let symbol = |v: i32| usize::try_from(v).ok().filter(|&i| i < n);

        // Dialogs, their conditions and what they do
        let (fc, fi) = (d.by["C_INFO.CONDITION"] as i32, d.by["C_INFO.INFORMATION"] as i32);
        let (mut cond, mut info, mut is_dialog) = (Map::default(), Map::default(), vec![false; n]);
        for i in (0..n).filter(|&i| d.sym[i].kind == INSTANCE) {
            let o = body(i);
            for k in 2..o.len() {
                let to = o[k - 1];
                if !matches!(o[k].t, op::ASSIGN | op::ASSIGN_FUNC) || to.t != op::PUSH_VAR || (to.v != fc && to.v != fi) {
                    continue;
                }
                is_dialog[i] = true;
                if let Some(w) = symbol(o[k - 2].v) {
                    if to.v == fc { &mut cond } else { &mut info }.insert(i, w);
                }
            }
        }
        let dialogs: Vec<usize> = (0..n).filter(|&i| is_dialog[i]).collect();

        // Constants that the code writes to are variables
        let mut written = vec![false; n];
        for i in 0..n {
            for p in body(i).windows(2) {
                if p[0].t == op::PUSH_VAR && (is_assign(p[1].t) || is_address(&d, p[1])) {
                    written[p[0].v as usize] = true;
                }
            }
        }
        let tracked: Vec<bool> = (0..n)
            .map(|v| {
                let s = &d.sym[v];
                let plain = s.kind == INT && s.count == 1 && s.flags & CLASSVAR == 0;
                plain && if s.flags & CONST != 0 { written[v] } else { !s.name.contains('.') }
            })
            .collect();

        // Who starts what
        let takes_function = |c: usize| (1..=d.sym[c].count).any(|q| d.sym.get(c + q).is_some_and(|p| p.kind == FUNC));
        let mut calls: Vec<Vec<(usize, usize)>> = vec![vec![]; n];
        let mut callers = vec![BTreeSet::new(); n];
        for (i, calls) in calls.iter_mut().enumerate() {
            let o = body(i);
            for k in 0..o.len() {
                let Some(v) = symbol(o[k].v) else { continue };
                let is_function = d.sym[v].kind == FUNC && has(v);
                // A number that is a function: only where the next call takes one
                let given = || {
                    o[k + 1..].iter().take(8).find_map(|x| match x.t {
                        op::CALL | op::CALL_EXT => Some(symbol(x.v).is_some_and(takes_function)),
                        op::PUSH_VAR if d.sym[x.v as usize].kind == FUNC => Some(true),
                        _ => None,
                    })
                };
                let starts = match o[k].t {
                    op::CALL => true,
                    op::PUSH_VAR => is_function,
                    op::PUSH_INT => is_function && given() == Some(true),
                    _ => false,
                };
                if starts {
                    calls.push((k, v));
                    callers[v].insert(i);
                }
            }
        }

        let mut writes: Vec<Vec<Write>> = (0..n).map(|_| vec![]).collect();
        for (i, writes) in writes.iter_mut().enumerate() {
            let o = body(i);
            for k in 0..o.len() {
                if o[k].t != op::PUSH_VAR || !tracked[o[k].v as usize] {
                    continue;
                }
                let Some(&next) = o.get(k + 1) else { continue };
                let var = o[k].v as usize;
                if is_assign(next.t) {
                    let value = if next.t == op::ASSIGN && k > 0 { constant(&d, &tracked, o[k - 1]) } else { None };
                    writes.push(Write { var, value, k: k + 1 });
                } else if is_address(&d, next) {
                    let status = o.get(k + 4).is_some_and(|x| d.callee(*x).contains("SETSTATUS"));
                    let value = if status { constant(&d, &tracked, o[k + 3]) } else { None };
                    writes.push(Write { var, value, k });
                }
            }
        }

        let cheat: Vec<bool> = (0..n)
            .map(|i| {
                let m = &d.sym[i].name;
                has(i) && !m.starts_with("DIA_") && (any(m, &["CONSOLE", "CHEAT", "MARVIN_TEST"]) || m.starts_with("CC_") || m.starts_with("STORYHELPER"))
            })
            .collect();

        // An item can be used when it lies in the world or something has made it
        let is_item = |i: usize| d.sym[i].kind == INSTANCE && has(i) && d.sym[i].name.starts_with("IT") && !is_dialog[i];
        let mut makes: Vec<Vec<(usize, usize)>> = vec![vec![]; n];
        let (mut made, mut placed) = (vec![false; n], vec![false; n]);
        for (i, makes) in makes.iter_mut().enumerate() {
            let o = body(i);
            for k in 0..o.len() {
                if !matches!(o[k].t, op::PUSH_INT | op::PUSH_VAR | op::PUSH_INST) {
                    continue;
                }
                let Some(w) = symbol(o[k].v).filter(|&w| d.sym[w].kind == INSTANCE) else { continue };
                let next = o[k + 1..].iter().take(5).map(|x| d.callee(*x)).find(|m| !m.is_empty()).unwrap_or("");
                if is_item(w) && any(next, &["CREATEINV", "INSERTITEM", "INSERTOBJ", "CREATEITEM", "GIVEINV", "GIVEITEM", "REWARD", "ADDITEM"]) {
                    makes.push((k, w));
                    made[w] = true;
                }
                if any(next, &["INSERT", "SPAWN", "SUMMON"]) && has(w) && !is_item(w) && !is_dialog[w] {
                    makes.push((k, w));
                    placed[w] = true;
                }
            }
        }

        let dialog_code: Set<usize> = cond.values().chain(info.values()).copied().collect();
        // People for tests own everything and stand in no world
        let nowhere = |i: usize| d.sym[i].kind == INSTANCE && !placed[i] && makes[i].len() > 40;
        let by_engine = |i: usize| {
            let m = &d.sym[i].name;
            callers[i].iter().all(|&c| c == i) && !m.starts_with("DIA_") && !m.starts_with("INFO_") && !nowhere(i)
        };
        let free = (0..n)
            .filter(|&i| has(i) && !cheat[i] && !is_dialog[i] && !dialog_code.contains(&i))
            .filter(|&i| in_world[i] || if is_item(i) { !made[i] } else { !placed[i] && by_engine(i) })
            .collect();

        let npc = d.by["C_INFO.NPC"] as i32;
        let (mut person, mut dialogs_with) = (Map::default(), Map::<usize, Vec<usize>>::default());
        for &i in &dialogs {
            for p in body(i).windows(3).filter(|p| p[2].t == op::ASSIGN && p[1].t == op::PUSH_VAR && p[1].v == npc) {
                if let Some(w) = symbol(p[0].v).filter(|&w| placed[w]) {
                    person.insert(i, w);
                    dialogs_with.entry(w).or_default().push(i);
                }
            }
        }
        let quests = quests(&d, &tracked, &writes, &cheat);
        let mut events = vec![false; n];
        for e in quests.iter().flat_map(|q| &q.events) {
            events[e.f] = true;
        }
        let matters = |i: usize| events[i] || !calls[i].is_empty() || !writes[i].is_empty() || !makes[i].is_empty();
        let branch = (0..n).map(|i| body(i).iter().any(|o| o.t == op::JUMP_IF) && matters(i)).collect();
        let target = (0..n)
            .map(|i| {
                let mut t = vec![false; body(i).len()];
                for o in body(i).iter().filter(|o| matches!(o.t, op::JUMP | op::JUMP_IF) && o.v >= 0) {
                    t[o.v as usize] = true;
                }
                t
            })
            .collect();
        let is_loop = |o: &Op| matches!(d.callee(*o), "REPEAT" | "WHILE" | "MEM_LABEL" | "MEM_GOTO" | "MEM_INITLABELS");
        let loops = (0..n).map(|i| body(i).iter().any(is_loop)).collect();
        let guild = d.by["C_NPC.GUILD"];
        let chapter = d.by.get("KAPITEL").copied();
        let heroes = ["OTHER", "HERO"].iter().filter_map(|h| d.by.get(*h).copied()).collect();
        let role = d
            .sym
            .iter()
            .map(|s| match s.name.as_str() {
                "_@" | "MEM_GETINTADDRESS" => Role::Address,
                "NPC_KNOWSINFO" => Role::KnowsInfo,
                "NPC_GETTRUEGUILD" => Role::TrueGuild,
                _ => Role::Other,
            })
            .collect();
        let local = d.sym.iter().map(|s| s.kind == INT && s.count == 1 && s.flags & (CLASSVAR | CONST) == 0 && s.name.contains('.')).collect();
        let mut spoken: Map<usize, Vec<usize>> = Map::default();
        for i in &dialogs {
            if let Some(&f) = info.get(i) {
                spoken.entry(f).or_default().push(*i);
            }
        }
        let log = |i: usize| (usize::BITS - body(i).len().leading_zeros()) as u8;
        let size = (0..n).map(|i| if is_dialog[i] { cond.get(&i).map_or(0, |&c| log(c)) } else { log(i) }).collect();
        Model {
            cond,
            info,
            person,
            dialogs_with,
            dialogs,
            is_dialog,
            calls,
            callers,
            writes,
            makes,
            tracked,
            cheat,
            free,
            branch,
            target,
            loops,
            quests,
            guild,
            chapter,
            heroes,
            size,
            role,
            local,
            spoken,
            d,
        }
    }

    pub fn body(&self, i: usize) -> &[Op] {
        self.d.body[i].as_deref().unwrap_or(&[])
    }

    pub fn is(&self, o: Op, role: Role) -> bool {
        (o.t == op::CALL || o.t == op::CALL_EXT) && o.v >= 0 && self.role[o.v as usize] == role
    }

    /// The symbol of a number, when there is one.
    pub fn dialog(&self, v: i32) -> Option<usize> {
        usize::try_from(v).ok().filter(|&i| i < self.d.sym.len())
    }

    /// Dialogs that lead to a function.
    pub fn dialogs_of(&self, f: usize) -> Vec<usize> {
        let (mut out, mut seen, mut todo) = (vec![], Set::default(), vec![(f, 0)]);
        while let Some((f, depth)) = todo.pop() {
            if depth > 14 || !seen.insert(f) {
                continue;
            }
            out.extend(self.spoken.get(&f).into_iter().flatten());
            todo.extend(self.callers[f].iter().filter(|&&c| !self.cheat[c] && !self.is_dialog[c]).map(|&c| (c, depth + 1)));
        }
        out
    }
}

fn quests(d: &Dat, tracked: &[bool], writes: &[Vec<Write>], cheat: &[bool]) -> Vec<Quest> {
    let mut all: BTreeMap<String, Quest> = BTreeMap::new();
    let functions: Vec<(usize, &[Op])> = d.body.iter().enumerate().filter_map(|(i, b)| b.as_deref().map(|b| (i, b))).collect();
    for &(f, o) in &functions {
        for k in 2..o.len() {
            if d.callee(o[k]) != "LOG_CREATETOPIC" {
                continue;
            }
            let Some(&t) = o[k.saturating_sub(3)..k].iter().rev().find(|x| d.text(**x).is_some()) else { continue };
            // Section 0 = missions, 1 = notes
            if constant(d, tracked, o[k - 1]) != Some(0) {
                continue;
            }
            let title = d.text(t).unwrap().to_string();
            let code = d.name(t.v).replace("TOPIC_", "");
            let q = all.entry(title.clone()).or_insert(Quest { title, code, events: vec![] });
            if !cheat[f] {
                q.events.push(Event { f, k, kind: Kind::Create });
            }
        }
    }

    // The variable that holds the state of a quest
    let mut state: Map<usize, String> = Map::default();
    for &(_, o) in &functions {
        for k in 0..o.len() {
            if d.callee(o[k]) != "B_CLOSETOPIC" {
                continue;
            }
            let args = &o[k.saturating_sub(4)..k];
            let title = args.iter().find_map(|x| d.text(*x)).filter(|t| all.contains_key(*t));
            let var = args.iter().find(|x| x.t == op::PUSH_VAR && d.name(x.v).starts_with("MIS_"));
            if let (Some(t), Some(v)) = (title, var) {
                state.entry(v.v as usize).or_insert(t.to_string());
            }
        }
    }
    let mut made: Map<usize, BTreeSet<&str>> = Map::default();
    for q in all.values() {
        for e in &q.events {
            made.entry(e.f).or_default().insert(&q.title);
        }
    }
    for (f, titles) in made.iter().filter(|x| x.1.len() == 1).collect::<BTreeMap<_, _>>() {
        let vars: BTreeSet<usize> = writes[*f].iter().filter(|w| w.value == Some(1) && d.sym[w.var].name.starts_with("MIS_")).map(|w| w.var).collect();
        if vars.len() == 1 {
            state.entry(*vars.first().unwrap()).or_insert(titles.first().unwrap().to_string());
        }
    }

    for &(f, o) in functions.iter().filter(|x| !cheat[x.0]) {
        for w in writes[f].iter().filter(|w| w.value == Some(2)) {
            if let Some(q) = state.get(&w.var).and_then(|t| all.get_mut(t)) {
                q.events.push(Event { f, k: w.k, kind: Kind::End });
            }
        }
        for k in 1..o.len() {
            let m = d.callee(o[k]);
            if !any(m, &["LOG", "TOPIC"]) {
                continue;
            }
            let kind = if m.contains("ENTRY") {
                Kind::Entry
            } else if m.contains("STATUS") && constant(d, tracked, o[k - 1]) == Some(2) {
                Kind::End
            } else {
                continue;
            };
            let title = o[k.saturating_sub(4)..k].iter().filter_map(|x| d.text(*x)).find(|t| all.contains_key(*t));
            if let Some(t) = title {
                all.get_mut(t).unwrap().events.push(Event { f, k, kind });
            }
        }
    }
    all.into_values().collect()
}
