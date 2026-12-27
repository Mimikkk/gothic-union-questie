//! What can happen for given guilds and a chapter.
//! A value is one of a set of numbers, or anything. Everything is repeated until nothing new can happen.
use crate::dat::*;
use crate::model::*;
use std::collections::{HashMap, HashSet};

/// Number of a set of values, see `Sets`.
type Id = u32;
const ANY: Id = 0;
const FALSE: Id = 1;
const TRUE: Id = 2;

struct Sets {
    all: Vec<Vec<i32>>,
    by: HashMap<Vec<i32>, Id>,
}

impl Sets {
    fn new() -> Sets {
        let mut s = Sets { all: vec![vec![]], by: HashMap::new() };
        assert_eq!((s.id(vec![0]), s.id(vec![1])), (FALSE, TRUE));
        s
    }

    fn id(&mut self, mut v: Vec<i32>) -> Id {
        v.sort_unstable();
        v.dedup();
        if v.len() > 24 {
            return ANY;
        }
        if let Some(&i) = self.by.get(&v) {
            return i;
        }
        let i = self.all.len() as Id;
        self.all.push(v.clone());
        self.by.insert(v, i);
        i
    }

    fn has(&self, id: Id, x: i32) -> bool {
        id == ANY || self.all[id as usize].contains(&x)
    }

    fn join(&mut self, a: Id, b: Id) -> Id {
        if a == b {
            return a;
        }
        if a == ANY || b == ANY {
            return ANY;
        }
        let v = [self.all[a as usize].as_slice(), &self.all[b as usize]].concat();
        self.id(v)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Item {
    Set(Id),
    Var(u32),
    Inst(u32),
    HeroGuild,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct State {
    k: usize,
    stack: Vec<Item>,
    inst: Option<usize>,
    /// Values of local variables
    env: Vec<(u32, Id)>,
}

/// Where a quest is not allowed to begin.
#[derive(Default)]
pub struct Block {
    functions: HashSet<usize>,
    ops: HashSet<(usize, usize)>,
}

impl Block {
    pub fn quest(m: &Model, q: &Quest) -> Block {
        let mut b = Block::default();
        for e in q.events.iter().filter(|e| e.kind == Kind::Create) {
            let name = &m.d.sym[e.f].name;
            let dialog = name.starts_with("DIA_") || name.starts_with("INFO_") || m.info.values().any(|&f| f == e.f);
            if dialog || !m.branch[e.f] {
                b.functions.insert(e.f);
                continue;
            }
            // Only the part of the function that starts the quest
            let o = m.body(e.f);
            let mut k = e.k;
            while k > 0 && !m.target[e.f][k] && !matches!(o[k - 1].t, op::JUMP | op::JUMP_IF | op::RET) {
                k -= 1;
            }
            b.ops.insert((e.f, k));
        }
        b
    }
}

pub struct World {
    pub done: Vec<bool>,
    /// Operations that can be reached, None = all
    seen: Vec<Option<Vec<bool>>>,
    pub live: Vec<bool>,
    /// None = never written, Some(None) = anything
    pub values: Vec<Option<Option<Vec<i32>>>>,
    /// Functions with too many ways, taken as a whole
    pub wide: usize,
}

impl World {
    pub fn reaches(&self, f: usize, k: usize) -> bool {
        self.done[f] && self.seen[f].as_ref().map_or(true, |s| s[k])
    }

    pub fn happens(&self, e: &Event) -> bool {
        self.reaches(e.f, e.k)
    }

    pub fn begins(&self, q: &Quest) -> bool {
        q.events.iter().any(|e| e.kind == Kind::Create && self.happens(e))
    }
}

struct Run<'a> {
    m: &'a Model,
    block: &'a Block,
    sets: Sets,
    guilds: Id,
    chapters: Id,
    values: HashMap<usize, Id>,
    live: Vec<bool>,
    /// Variables and dialogs that were asked for
    reads: Vec<usize>,
    dialog_reads: Vec<usize>,
}

fn compute(t: u8, a: i32, b: i32) -> Option<i32> {
    Some(match t {
        0 => a.wrapping_add(b),
        1 => a.wrapping_sub(b),
        2 => a.wrapping_mul(b),
        5 => a | b,
        6 => a & b,
        7 => (a < b) as i32,
        8 => (a > b) as i32,
        11 => (a != 0 || b != 0) as i32,
        12 => (a != 0 && b != 0) as i32,
        15 => (a <= b) as i32,
        16 => (a == b) as i32,
        17 => (a != b) as i32,
        18 => (a >= b) as i32,
        _ => return None,
    })
}

const STEPS_VALUE: usize = 4_000;
const STEPS_WALK: usize = 60_000;

impl Run<'_> {
    fn symbol(&mut self, v: usize) -> Id {
        if Some(v) == self.m.chapter {
            return self.chapters;
        }
        let s = &self.m.d.sym[v];
        if self.m.tracked[v] {
            self.reads.push(v);
            if let Some(&i) = self.values.get(&v) {
                return i;
            }
            return self.sets.id(vec![s.ints.first().copied().unwrap_or(0)]);
        }
        match s.ints.first() {
            Some(&x) if s.flags & CONST != 0 && s.kind == INT && s.count == 1 => self.sets.id(vec![x]),
            _ => ANY,
        }
    }

    fn value(&mut self, x: Option<Item>) -> Id {
        match x {
            Some(Item::Set(i)) => i,
            Some(Item::Var(v)) => self.symbol(v as usize),
            Some(Item::HeroGuild) => self.guilds,
            _ => ANY,
        }
    }

    fn binary(&mut self, t: u8, x: Id, y: Id) -> Id {
        if t == 12 && (x == FALSE || y == FALSE) {
            return FALSE;
        }
        if t == 11 && [x, y].iter().any(|&i| !self.sets.has(i, 0)) {
            return TRUE;
        }
        if x == ANY || y == ANY {
            return ANY;
        }
        let (a, b) = (&self.sets.all[x as usize], &self.sets.all[y as usize]);
        let v: Option<Vec<i32>> = a.iter().flat_map(|&p| b.iter().map(move |&q| compute(t, p, q))).collect();
        v.map_or(ANY, |v| self.sets.id(v))
    }

    fn unary(&mut self, t: u8, x: Id) -> Id {
        if x == ANY {
            return ANY;
        }
        let change = |&w: &i32| match t {
            31 => w.wrapping_neg(),
            32 => (w == 0) as i32,
            33 => !w,
            _ => w,
        };
        let v = self.sets.all[x as usize].iter().map(change).collect();
        self.sets.id(v)
    }

    /// What a call gives back.
    fn result(&mut self, o: Op, args: &[Item], depth: usize) -> Id {
        let m = self.m;
        match m.d.name(o.v) {
            "NPC_KNOWSINFO" => {
                let which = match args.last() {
                    Some(&Item::Var(w)) if m.d.sym[w as usize].kind == INSTANCE => vec![w as i32],
                    Some(&Item::Inst(w)) => vec![w as i32],
                    x => {
                        let i = self.value(x.copied());
                        self.sets.all[i as usize].clone()
                    }
                };
                self.dialog_reads.extend(which.iter().filter_map(|&w| usize::try_from(w).ok()).filter(|&w| w < self.live.len()));
                let known = which.iter().any(|&w| self.live.get(w as usize).copied().unwrap_or(true));
                if which.is_empty() || known {
                    ANY
                } else {
                    FALSE
                }
            }
            "NPC_GETTRUEGUILD" if matches!(args.last(), Some(&(Item::Var(w) | Item::Inst(w))) if m.heroes.contains(&(w as usize))) => self.guilds,
            _ if o.t == op::CALL && depth < 3 => {
                let mut given = vec![];
                for &a in args {
                    given.push(match a {
                        Item::Set(_) | Item::Inst(_) => a,
                        _ => Item::Set(self.value(Some(a))),
                    });
                }
                self.follow(o.v as usize, given, depth + 1, None).unwrap_or(ANY)
            }
            _ => ANY,
        }
    }

    /// Follows a function. Gives what it can return, and marks in `visit` what can be reached.
    /// None = given up, too many ways.
    fn follow(&mut self, f: usize, args: Vec<Item>, depth: usize, mut visit: Option<&mut Vec<bool>>) -> Option<Id> {
        let m = self.m;
        let o = m.body(f);
        let limit = if visit.is_some() { STEPS_WALK } else { STEPS_VALUE };
        let (mut out, mut steps) = (None, 0);
        let mut seen: HashSet<State> = HashSet::new();
        let mut todo = vec![State { k: 0, stack: args, inst: None, env: vec![] }];
        while let Some(mut s) = todo.pop() {
            let mut entry = true;
            while s.k < o.len() && !self.block.ops.contains(&(f, s.k)) {
                steps += 1;
                if steps > limit {
                    return None;
                }
                if (entry || m.target[f][s.k]) && !seen.insert(s.clone()) {
                    break;
                }
                entry = false;
                if let Some(v) = visit.as_deref_mut() {
                    v[s.k] = true;
                }
                let k = s.k;
                let Op { t, v } = o[k];
                s.k += 1;
                match t {
                    op::RET => {
                        if visit.is_none() {
                            let x = match s.stack.last() {
                                Some(&i) => self.value(Some(i)),
                                None => FALSE,
                            };
                            let all = out.map_or(x, |y| self.sets.join(x, y));
                            if all == ANY {
                                return Some(ANY);
                            }
                            out = Some(all);
                        }
                        break;
                    }
                    op::PUSH_INT => {
                        let i = self.sets.id(vec![v]);
                        s.stack.push(Item::Set(i));
                    }
                    op::PUSH_VAR => {
                        let known = s.env.iter().find(|e| e.0 == v as u32).map(|e| e.1);
                        let address = o.get(s.k).is_some_and(|x| is_address(&m.d, *x));
                        let hero = v as usize == m.guild && s.inst.is_some_and(|i| m.heroes.contains(&i));
                        s.stack.push(match known {
                            Some(i) if !address => Item::Set(i),
                            _ if hero => Item::HeroGuild,
                            _ => Item::Var(v as u32),
                        });
                    }
                    op::PUSH_INST => s.stack.push(Item::Inst(v as u32)),
                    op::PUSH_ARRAY => s.stack.push(Item::Set(ANY)),
                    op::SET_INST => s.inst = usize::try_from(v).ok(),
                    op::JUMP => {
                        if v < 0 {
                            break;
                        }
                        s.k = v as usize;
                    }
                    op::JUMP_IF => {
                        let x = s.stack.pop();
                        let x = self.value(x);
                        if v >= 0 && self.sets.has(x, 0) {
                            let other = State { k: v as usize, ..s.clone() };
                            if x == FALSE {
                                s = other;
                                continue;
                            }
                            todo.push(other);
                        }
                    }
                    0..=8 | 11..=18 => {
                        let (a, b) = (s.stack.pop(), s.stack.pop());
                        let (x, y) = (self.value(a), self.value(b));
                        s.stack.push(Item::Set(self.binary(t, x, y)));
                    }
                    30..=33 => {
                        let a = s.stack.pop();
                        let x = self.value(a);
                        s.stack.push(Item::Set(self.unary(t, x)));
                    }
                    op::ASSIGN | op::ADD_ASSIGN..=op::DIV_ASSIGN | op::ASSIGN_STR..=74 => {
                        s.stack.pop();
                        let from = s.stack.pop();
                        // A known local variable is on the stack by its value, so its name comes from the operation before
                        let to = o[..k].last().filter(|x| x.t == op::PUSH_VAR).map(|x| x.v as usize);
                        let local = |w: usize| {
                            let y = &m.d.sym[w];
                            y.kind == INT && y.count == 1 && y.flags & (CLASSVAR | CONST) == 0 && y.name.contains('.')
                        };
                        if let Some(w) = to.filter(|&w| local(w)) {
                            s.env.retain(|e| e.0 != w as u32);
                            let x = self.value(from);
                            if t == op::ASSIGN && !m.loops[f] && x != ANY {
                                s.env.push((w as u32, x));
                                s.env.sort_unstable();
                            }
                        }
                    }
                    op::CALL | op::CALL_EXT => {
                        if v < 0 {
                            s.stack.clear();
                            if visit.is_none() {
                                return Some(ANY);
                            }
                            continue;
                        }
                        let y = &m.d.sym[v as usize];
                        let args = s.stack.split_off(s.stack.len().saturating_sub(y.count));
                        if let (true, Some(Item::Var(w))) = (is_address(&m.d, o[k]), args.last()) {
                            s.env.retain(|e| e.0 != *w);
                        }
                        if y.flags & RETURN != 0 {
                            s.stack.push(Item::Set(self.result(o[k], &args, depth)));
                        }
                    }
                    _ => {}
                }
            }
        }
        Some(out.unwrap_or(FALSE))
    }
}

/// What still has to be looked at.
struct Work {
    /// Functions that were just entered
    new: Vec<usize>,
    /// Functions and dialogs that asked for something that changed
    again: Vec<usize>,
    queued: Vec<bool>,
}

impl Work {
    fn wake(&mut self, who: &HashSet<usize>) {
        for &y in who {
            if !self.queued[y] {
                self.queued[y] = true;
                self.again.push(y);
            }
        }
    }
}

pub fn solve(m: &Model, guilds: &[i32], chapter: i32, block: &Block) -> World {
    let n = m.d.sym.len();
    let mut sets = Sets::new();
    let (guilds, chapters) = (sets.id(guilds.to_vec()), sets.id((1..=chapter).collect()));
    let mut r = Run { m, block, sets, guilds, chapters, values: HashMap::new(), live: vec![false; n], reads: vec![], dialog_reads: vec![] };
    let mut done = vec![false; n];
    let mut seen: Vec<Option<Vec<bool>>> = vec![None; n];
    let mut wide = vec![false; n];
    // Who asked for a variable, and for a dialog
    let mut on_value: Vec<HashSet<usize>> = vec![HashSet::new(); n];
    let mut on_dialog: Vec<HashSet<usize>> = vec![HashSet::new(); n];
    let mut work = Work { new: vec![], again: m.dialogs.clone(), queued: m.is_dialog.clone() };
    let enter = |f: usize, done: &mut Vec<bool>, work: &mut Work| {
        if !done[f] && !m.cheat[f] && !block.functions.contains(&f) && m.d.body[f].is_some() {
            done[f] = true;
            work.new.push(f);
        }
    };
    for &f in &m.free {
        enter(f, &mut done, &mut work);
    }
    loop {
        let (x, first) = match work.new.pop() {
            Some(x) => (x, true),
            None => match work.again.pop() {
                Some(x) => (x, false),
                None => break,
            },
        };
        if !first {
            work.queued[x] = false;
        }
        r.reads.clear();
        r.dialog_reads.clear();
        if m.is_dialog[x] {
            if r.live[x] || m.person.get(&x).is_some_and(|&p| !done[p]) {
                continue;
            }
            let c = m.cond.get(&x).filter(|&&c| m.d.body[c].is_some());
            let ok = c.map_or(true, |&c| r.follow(c, vec![], 0, None) != Some(FALSE));
            for &v in &r.reads {
                on_value[v].insert(x);
            }
            for &v in &r.dialog_reads {
                on_dialog[v].insert(x);
            }
            if ok {
                r.live[x] = true;
                if let Some(&f) = m.info.get(&x) {
                    enter(f, &mut done, &mut work);
                }
                work.wake(&on_dialog[x]);
            }
            continue;
        }
        // Somebody new to talk to
        if let (true, Some(d)) = (first, m.dialogs_with.get(&x)) {
            for &y in d {
                if !work.queued[y] {
                    work.queued[y] = true;
                    work.again.push(y);
                }
            }
        }
        if m.branch[x] && !wide[x] {
            let mut v = vec![false; m.body(x).len()];
            if r.follow(x, vec![], 0, Some(&mut v)).is_none() {
                wide[x] = true;
                seen[x] = None;
            } else {
                for &w in &r.reads {
                    on_value[w].insert(x);
                }
                for &w in &r.dialog_reads {
                    on_dialog[w].insert(x);
                }
                if let Some(old) = &seen[x] {
                    let more = v.iter().zip(old).any(|(a, b)| *a && !*b);
                    if !more {
                        continue;
                    }
                    // Never take back what was possible before
                    for (a, b) in v.iter_mut().zip(old) {
                        *a |= *b;
                    }
                }
                seen[x] = Some(v);
            }
        } else if !first {
            continue;
        }
        let on = |k: usize| seen[x].as_ref().map_or(true, |s| s[k]);
        for w in m.writes[x].iter().filter(|w| on(w.k)) {
            let old = match r.values.get(&w.var) {
                Some(&i) => i,
                None => r.sets.id(vec![m.d.sym[w.var].ints.first().copied().unwrap_or(0)]),
            };
            let new = match w.value {
                Some(c) => {
                    let c = r.sets.id(vec![c]);
                    r.sets.join(old, c)
                }
                None => ANY,
            };
            if new != old {
                r.values.insert(w.var, new);
                work.wake(&on_value[w.var]);
            }
        }
        for &(k, y) in m.calls[x].iter().chain(&m.makes[x]) {
            if on(k) {
                enter(y, &mut done, &mut work);
            }
        }
    }
    let values = (0..n).map(|v| r.values.get(&v).map(|&i| (i != ANY).then(|| r.sets.all[i as usize].clone()))).collect();
    World { done, seen, live: r.live, values, wide: wide.iter().filter(|&&w| w).count() }
}
