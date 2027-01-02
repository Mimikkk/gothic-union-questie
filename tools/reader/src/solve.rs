//! What can happen for given guilds and a chapter.
//! A value is one of a set of numbers, or anything. Everything is repeated until nothing new can happen.
use crate::model::*;
use scripts::*;
use std::collections::VecDeque;
use std::sync::Arc;

/// Number of a set of values, see `Sets`.
type Id = u32;
const ANY: Id = 0;
const FALSE: Id = 1;
const TRUE: Id = 2;

#[derive(Clone)]
struct Sets {
    all: Vec<Arc<[i32]>>,
    by: Map<Arc<[i32]>, Id>,
    single: Map<i32, Id>,
    /// Results of operations
    done: Map<(u8, Id, Id), Id>,
}

impl Sets {
    fn new() -> Sets {
        let mut s = Sets { all: vec![Arc::new([])], by: Map::default(), single: Map::default(), done: Map::default() };
        assert_eq!((s.one(0), s.one(1)), (FALSE, TRUE));
        s
    }

    fn one(&mut self, x: i32) -> Id {
        if let Some(&i) = self.single.get(&x) {
            return i;
        }
        let i = self.id(vec![x]);
        self.single.insert(x, i);
        i
    }

    fn id(&mut self, mut v: Vec<i32>) -> Id {
        v.sort_unstable();
        v.dedup();
        if v.len() > 24 {
            return ANY;
        }
        if let Some(&i) = self.by.get(v.as_slice()) {
            return i;
        }
        let (i, v) = (self.all.len() as Id, Arc::<[i32]>::from(v));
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
        let v = [&*self.all[a as usize], &*self.all[b as usize]].concat();
        self.id(v)
    }

    fn binary(&mut self, t: u8, x: Id, y: Id) -> Id {
        if t == 12 && (x == FALSE || y == FALSE) {
            return FALSE;
        }
        if t == 11 && (!self.has(x, 0) || !self.has(y, 0)) {
            return TRUE;
        }
        if x == ANY || y == ANY {
            return ANY;
        }
        if let Some(&z) = self.done.get(&(t, x, y)) {
            return z;
        }
        let (a, b) = (&self.all[x as usize], &self.all[y as usize]);
        let v: Option<Vec<i32>> = a.iter().flat_map(|&p| b.iter().map(move |&q| compute(t, p, q))).collect();
        let z = v.map_or(ANY, |v| self.id(v));
        self.done.insert((t, x, y), z);
        z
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
        let v = self.all[x as usize].iter().map(change).collect();
        self.id(v)
    }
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

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Item {
    Set(Id),
    Var(u32),
    Inst(u32),
    HeroGuild,
}

/// A way through a function that is still to be followed. Between statements the stack is empty.
struct Way {
    k: usize,
    /// The instance in use is the hero
    hero: bool,
    /// Values of local variables
    env: Vec<(u32, Id)>,
}

/// Where a quest is not allowed to begin.
#[derive(Default, Clone)]
pub struct Block {
    functions: Vec<usize>,
    ops: Vec<(usize, usize)>,
}

impl Block {
    pub fn quest(m: &Model, q: &Quest) -> Block {
        let mut b = Block::default();
        for e in q.events.iter().filter(|e| e.kind == Kind::Create) {
            let name = &m.d.sym[e.f].name;
            let dialog = name.starts_with("DIA_") || name.starts_with("INFO_") || m.spoken.contains_key(&e.f);
            if dialog || !m.branch[e.f] {
                b.functions.push(e.f);
                continue;
            }
            // Only the part of the function that starts the quest
            let o = m.body(e.f);
            let mut k = e.k;
            while k > 0 && !m.target[e.f][k] && !matches!(o[k - 1].t, op::JUMP | op::JUMP_IF | op::RET) {
                k -= 1;
            }
            b.ops.push((e.f, k));
        }
        b
    }
}

pub struct World {
    pub done: Vec<bool>,
    /// Operations that can be reached, None = all
    seen: Vec<Option<Arc<[bool]>>>,
    pub live: Vec<bool>,
    values: Vec<Id>,
    /// Functions with too many ways, taken as a whole
    pub wide: usize,
}

impl World {
    pub fn reaches(&self, f: usize, k: usize) -> bool {
        self.done[f] && self.seen[f].as_ref().is_none_or(|s| s[k])
    }

    pub fn happens(&self, e: &Event) -> bool {
        self.reaches(e.f, e.k)
    }

    pub fn begins(&self, q: &Quest) -> bool {
        q.events.iter().any(|e| e.kind == Kind::Create && self.happens(e))
    }
}

/// The outcome of a function for the values that it asked for.
#[derive(Clone)]
struct Memo {
    guilds: Id,
    chapters: Id,
    vars: Arc<[(u32, Id)]>,
    dialogs: Arc<[(u32, bool)]>,
    out: Outcome,
}

#[derive(Clone)]
struct Outcome {
    /// What it returns
    value: Id,
    /// Operations that can be reached, None = too many ways
    reached: Option<Arc<[bool]>>,
}

/// Function, walk or value, how deep, arguments
type Key = (u32, bool, u8, Vec<Item>);

const STEPS_VALUE: usize = 4_000;
/// A place, for the hero or not, and the local variables that were known there
type Passed = (u32, bool, Vec<(u32, Id)>);

const STEPS_WALK: usize = 60_000;
/// Outcomes that are kept for each function
const MEMOS: usize = 6;

/// Keeps what it has learned from one run to the next: most functions see the same values again.
#[derive(Clone)]
pub struct Solver<'a> {
    m: &'a Model,
    sets: Sets,
    /// Values at the start of the game
    start: Vec<Id>,
    memo: Map<Key, Vec<Memo>>,
    values: Vec<Id>,
    live: Vec<bool>,
    guilds: Id,
    chapters: Id,
    block: Block,
    /// Variables and dialogs that the current function asked for
    vars: Vec<(u32, Id)>,
    dialogs: Vec<(u32, bool)>,
}

impl<'a> Solver<'a> {
    pub fn new(m: &'a Model) -> Solver<'a> {
        let mut sets = Sets::new();
        let start =
            m.d.sym
                .iter()
                .enumerate()
                .map(|(v, s)| match s.ints.first() {
                    Some(&x) if m.tracked[v] || s.flags & CONST != 0 && s.kind == INT && s.count == 1 => sets.one(x),
                    _ => ANY,
                })
                .collect();
        Solver {
            m,
            sets,
            start,
            memo: Map::default(),
            values: vec![],
            live: vec![],
            guilds: ANY,
            chapters: ANY,
            block: Block::default(),
            vars: vec![],
            dialogs: vec![],
        }
    }

    /// The values of a variable, for people.
    pub fn show(&self, w: &World, v: usize) -> String {
        match w.values[v] {
            ANY => "anything".into(),
            i => format!("{:?}{}", self.sets.all[i as usize], if i == self.start[v] { " (never changed)" } else { "" }),
        }
    }

    fn value(&mut self, x: Option<Item>) -> Id {
        match x {
            Some(Item::Set(i)) => i,
            Some(Item::Var(v)) if Some(v as usize) == self.m.chapter => self.chapters,
            Some(Item::Var(v)) => {
                let i = self.values[v as usize];
                if self.m.tracked[v as usize] {
                    self.vars.push((v, i));
                }
                i
            }
            Some(Item::HeroGuild) => self.guilds,
            _ => ANY,
        }
    }

    /// What a call gives back.
    fn result(&mut self, o: Op, args: &[Item], depth: u8) -> Id {
        let m = self.m;
        match m.role[o.v as usize] {
            Role::KnowsInfo => {
                let which = match args.last() {
                    Some(&Item::Var(w)) if m.d.sym[w as usize].kind == INSTANCE => m.dialog(w as i32).map(|w| vec![w]),
                    Some(&Item::Inst(w)) => m.dialog(w as i32).map(|w| vec![w]),
                    x => match self.value(x.copied()) {
                        ANY => None,
                        i => self.sets.all[i as usize].iter().map(|&w| m.dialog(w)).collect(),
                    },
                };
                let Some(which) = which else { return ANY };
                self.dialogs.extend(which.iter().map(|&w| (w as u32, self.live[w])));
                if which.iter().any(|&w| self.live[w]) {
                    ANY
                } else {
                    FALSE
                }
            }
            Role::TrueGuild => match args.last() {
                Some(&(Item::Var(w) | Item::Inst(w))) if m.heroes.contains(&(w as usize)) => self.guilds,
                _ => ANY,
            },
            _ if o.t == op::CALL && depth < 3 => {
                let given = args.iter().map(|&a| if let Item::Set(_) | Item::Inst(_) = a { a } else { Item::Set(self.value(Some(a))) }).collect();
                self.outcome(o.v as usize, false, depth + 1, given).value
            }
            _ => ANY,
        }
    }

    /// Follows a function, or remembers what came out of it for the same values.
    fn outcome(&mut self, f: usize, walk: bool, depth: u8, args: Vec<Item>) -> Outcome {
        let key = (f as u32, walk, depth, args);
        let blocked = self.block.ops.iter().any(|o| o.0 == f);
        if let (false, Some(memos)) = (blocked, self.memo.get(&key)) {
            let same = |x: &&Memo| {
                x.guilds == self.guilds
                    && x.chapters == self.chapters
                    && x.vars.iter().all(|v| self.values[v.0 as usize] == v.1)
                    && x.dialogs.iter().all(|d| self.live[d.0 as usize] == d.1)
            };
            if let Some(x) = memos.iter().rev().find(same) {
                self.vars.extend_from_slice(&x.vars);
                self.dialogs.extend_from_slice(&x.dialogs);
                return x.out.clone();
            }
        }
        // Only what this function asks for
        let before = (std::mem::take(&mut self.vars), std::mem::take(&mut self.dialogs));
        let out = self.follow(f, walk, depth, &key.3);
        self.vars.sort_unstable();
        self.vars.dedup();
        self.dialogs.sort_unstable();
        self.dialogs.dedup();
        if !blocked {
            let x = Memo {
                guilds: self.guilds,
                chapters: self.chapters,
                vars: self.vars.as_slice().into(),
                dialogs: self.dialogs.as_slice().into(),
                out: out.clone(),
            };
            let memos = self.memo.entry(key).or_default();
            if memos.len() == MEMOS {
                memos.remove(0);
            }
            memos.push(x);
        }
        self.vars.extend(before.0);
        self.dialogs.extend(before.1);
        out
    }

    fn follow(&mut self, f: usize, walk: bool, depth: u8, args: &[Item]) -> Outcome {
        const GIVEN_UP: Outcome = Outcome { value: ANY, reached: None };
        let m = self.m;
        let (o, target) = (m.body(f), &m.target[f]);
        let stops: Vec<usize> = self.block.ops.iter().filter(|x| x.0 == f).map(|x| x.1).collect();
        let limit = if walk { STEPS_WALK } else { STEPS_VALUE };
        let (mut out, mut steps) = (None, 0);
        let mut reached = vec![false; o.len()];
        // Places that were passed without known local variables, one bit for the hero and one for others
        let mut passed = vec![0u8; o.len()];
        let mut passed_with: Set<Passed> = Set::default();
        let mut stack: Vec<Item> = args.to_vec();
        let mut todo = vec![Way { k: 0, hero: false, env: vec![] }];
        while let Some(Way { mut k, mut hero, mut env }) = todo.pop() {
            let mut entry = true;
            while k < o.len() {
                if entry || target[k] {
                    let new = if env.is_empty() {
                        let bit = 1 << hero as u8;
                        let new = passed[k] & bit == 0;
                        passed[k] |= bit;
                        new
                    } else {
                        passed_with.insert((k as u32, hero, env.clone()))
                    };
                    if !new {
                        break;
                    }
                    // The arguments are there at the beginning, results that nobody used are not needed
                    if k > 0 {
                        stack.clear();
                    }
                    entry = false;
                }
                if stops.contains(&k) {
                    break;
                }
                steps += 1;
                if steps > limit {
                    return GIVEN_UP;
                }
                reached[k] = true;
                let Op { t, v } = o[k];
                k += 1;
                match t {
                    op::RET => {
                        if !walk {
                            let x = stack.last().map_or(FALSE, |&i| self.value(Some(i)));
                            let all = out.map_or(x, |y| self.sets.join(x, y));
                            if all == ANY {
                                return GIVEN_UP;
                            }
                            out = Some(all);
                        }
                        break;
                    }
                    op::PUSH_INT => stack.push(Item::Set(self.sets.one(v))),
                    op::PUSH_VAR => {
                        let v = v as u32;
                        let known = if env.is_empty() { None } else { env.iter().find(|e| e.0 == v).map(|e| e.1) };
                        stack.push(match known {
                            Some(i) if !o.get(k).is_some_and(|x| m.is(*x, Role::Address)) => Item::Set(i),
                            _ if hero && v as usize == m.guild => Item::HeroGuild,
                            _ => Item::Var(v),
                        });
                    }
                    op::PUSH_INST => stack.push(Item::Inst(v as u32)),
                    op::PUSH_ARRAY => stack.push(Item::Set(ANY)),
                    op::SET_INST => hero = m.heroes.iter().any(|&h| h as i32 == v),
                    op::JUMP => {
                        if v < 0 {
                            break;
                        }
                        k = v as usize;
                    }
                    op::JUMP_IF => {
                        let x = stack.pop();
                        let x = self.value(x);
                        if v >= 0 && self.sets.has(x, 0) {
                            if x == FALSE {
                                k = v as usize;
                            } else {
                                todo.push(Way { k: v as usize, hero, env: env.clone() });
                            }
                        }
                        stack.clear();
                    }
                    0..=8 | 11..=18 => {
                        let (a, b) = (stack.pop(), stack.pop());
                        let (x, y) = (self.value(a), self.value(b));
                        stack.push(Item::Set(self.sets.binary(t, x, y)));
                    }
                    30..=33 => {
                        let a = stack.pop();
                        let x = self.value(a);
                        stack.push(Item::Set(self.sets.unary(t, x)));
                    }
                    op::ASSIGN | op::ADD_ASSIGN..=op::DIV_ASSIGN | op::ASSIGN_STR..=74 => {
                        stack.pop();
                        let from = stack.pop();
                        // A known local variable is on the stack by its value, so its name comes from the operation before
                        let to = o[..k - 1].last().filter(|x| x.t == op::PUSH_VAR && m.local[x.v as usize]);
                        if let Some(w) = to.map(|x| x.v as u32) {
                            env.retain(|e| e.0 != w);
                            if t == op::ASSIGN && !m.loops[f] {
                                let x = self.value(from);
                                if x != ANY {
                                    env.push((w, x));
                                    env.sort_unstable();
                                }
                            }
                        }
                    }
                    op::CALL | op::CALL_EXT => {
                        if v < 0 {
                            if !walk {
                                return GIVEN_UP;
                            }
                            stack.clear();
                            continue;
                        }
                        let y = &m.d.sym[v as usize];
                        let from = stack.len().saturating_sub(y.count);
                        if let (Role::Address, Some(&Item::Var(w))) = (m.role[v as usize], stack.last()) {
                            env.retain(|e| e.0 != w);
                        }
                        if y.flags & RETURN != 0 {
                            let args = stack.split_off(from);
                            stack.push(Item::Set(self.result(o[k - 1], &args, depth)));
                        } else {
                            stack.truncate(from);
                        }
                    }
                    _ => {}
                }
            }
        }
        Outcome { value: out.unwrap_or(FALSE), reached: walk.then(|| reached.into()) }
    }

    pub fn run(&mut self, guilds: &[i32], chapter: i32, block: &Block) -> World {
        let m = self.m;
        let n = m.d.sym.len();
        self.guilds = self.sets.id(guilds.to_vec());
        self.chapters = self.sets.id((1..=chapter).collect());
        self.values.clone_from(&self.start);
        self.live = vec![false; n];
        self.block = block.clone();
        let mut done = vec![false; n];
        let mut seen: Vec<Option<Arc<[bool]>>> = vec![None; n];
        let mut wide = 0;
        // Who asked for a variable or a dialog, each pair once
        let mut asked: Vec<Vec<u32>> = vec![vec![]; n];
        let mut pairs: Set<(u32, u32)> = Set::default();
        let mut work = Work::new(m);
        m.dialogs.iter().for_each(|&i| work.wake(m, i));
        let enter = |f: usize, done: &mut Vec<bool>, work: &mut Work| {
            if !done[f] && !m.cheat[f] && m.d.body[f].is_some() && !block.functions.contains(&f) {
                done[f] = true;
                work.enter(m, f);
            }
        };
        for &f in &m.free {
            enter(f, &mut done, &mut work);
        }
        while let Some((x, first)) = work.next() {
            let is_dialog = m.is_dialog[x];
            if is_dialog && (self.live[x] || m.person.get(&x).is_some_and(|&p| !done[p])) {
                continue;
            }
            // Somebody new to talk to
            if let (true, Some(d)) = (first, m.dialogs_with.get(&x)) {
                d.iter().for_each(|&y| work.wake(m, y));
            }
            let f = if is_dialog { m.cond.get(&x).copied().filter(|&c| m.d.body[c].is_some()) } else { m.branch[x].then_some(x) };
            let out = f.map(|f| {
                self.vars.clear();
                self.dialogs.clear();
                let out = self.outcome(f, !is_dialog, 0, vec![]);
                let names = self.vars.iter().map(|v| v.0).chain(self.dialogs.iter().map(|d| d.0));
                for v in names.filter(|&v| pairs.insert((v, x as u32))) {
                    asked[v as usize].push(x as u32);
                }
                out
            });
            if is_dialog {
                if out.is_none_or(|o| o.value != FALSE) {
                    self.live[x] = true;
                    if let Some(&f) = m.info.get(&x) {
                        enter(f, &mut done, &mut work);
                    }
                    asked[x].iter().for_each(|&y| work.wake(m, y as usize));
                }
                continue;
            }
            if let Some(o) = out {
                wide += (o.reached.is_none() && (first || seen[x].is_some())) as usize;
                if !first && (seen[x].is_none() || seen[x] == o.reached) {
                    continue;
                }
                seen[x] = o.reached;
            } else if !first {
                continue;
            }
            let on = |k: usize| seen[x].as_ref().is_none_or(|s| s[k]);
            for w in m.writes[x].iter().filter(|w| on(w.k)) {
                let old = self.values[w.var];
                let new = match w.value {
                    Some(c) if self.sets.has(old, c) => continue,
                    Some(c) => {
                        let c = self.sets.one(c);
                        self.sets.join(old, c)
                    }
                    None => ANY,
                };
                if new != old {
                    self.values[w.var] = new;
                    asked[w.var].iter().for_each(|&y| work.wake(m, y as usize));
                }
            }
            for &(k, y) in m.calls[x].iter().chain(&m.makes[x]) {
                if on(k) {
                    enter(y, &mut done, &mut work);
                }
            }
        }
        World { done, seen, live: std::mem::take(&mut self.live), values: self.values.clone(), wide }
    }
}

/// What still has to be looked at. The small ones go first: a change wakes the big functions again and again,
/// so they wait until everything else has settled.
struct Work {
    /// By the size of the function, each list in the order of arrival
    lists: Vec<VecDeque<u32>>,
    queued: Vec<bool>,
    /// Functions that were never looked at
    new: Vec<bool>,
}

impl Work {
    fn new(m: &Model) -> Work {
        let n = m.d.sym.len();
        Work { lists: vec![VecDeque::new(); 32], queued: vec![false; n], new: vec![false; n] }
    }

    fn enter(&mut self, m: &Model, y: usize) {
        self.new[y] = true;
        self.wake(m, y);
    }

    fn wake(&mut self, m: &Model, y: usize) {
        if !self.queued[y] {
            self.queued[y] = true;
            self.lists[m.size[y] as usize].push_back(y as u32);
        }
    }

    /// The next one, and whether it is new.
    fn next(&mut self) -> Option<(usize, bool)> {
        let x = self.lists.iter_mut().find_map(|l| l.pop_front())? as usize;
        self.queued[x] = false;
        Some((x, std::mem::take(&mut self.new[x])))
    }
}
