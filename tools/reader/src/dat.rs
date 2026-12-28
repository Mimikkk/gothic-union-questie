//! The compiled scripts: symbols and byte code.
use crate::fast::*;
use crate::threads::parallel;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

pub const CONST: u32 = 1;
pub const RETURN: u32 = 2;
pub const CLASSVAR: u32 = 4;
pub const EXTERNAL: u32 = 8;

pub const INT: u32 = 2;
pub const STRING: u32 = 3;
pub const FUNC: u32 = 5;
pub const INSTANCE: u32 = 7;

/// Byte code operations that the reader looks at.
pub mod op {
    pub const ASSIGN: u8 = 9;
    pub const ADD_ASSIGN: u8 = 19;
    pub const DIV_ASSIGN: u8 = 22;
    pub const RET: u8 = 60;
    pub const CALL: u8 = 61;
    pub const CALL_EXT: u8 = 62;
    pub const PUSH_INT: u8 = 64;
    pub const PUSH_VAR: u8 = 65;
    pub const PUSH_INST: u8 = 67;
    pub const ASSIGN_STR: u8 = 70;
    pub const ASSIGN_FUNC: u8 = 72;
    pub const JUMP: u8 = 75;
    pub const JUMP_IF: u8 = 76;
    pub const SET_INST: u8 = 80;
    pub const PUSH_ARRAY: u8 = 245;
}

#[derive(Default)]
pub struct Symbol {
    pub name: String,
    pub kind: u32,
    pub flags: u32,
    /// Number of elements, for functions the number of parameters
    pub count: usize,
    pub ints: Vec<i32>,
    pub text: Option<String>,
    pub addr: Option<i32>,
}

/// Calls point to a symbol, jumps to an operation of the same function.
#[derive(Clone, Copy)]
pub struct Op {
    pub t: u8,
    pub v: i32,
}

pub const NOWHERE: i32 = -1;

pub struct Dat {
    pub sym: Vec<Symbol>,
    pub by: Map<String, usize>,
    /// Code of functions, prototypes and instances, by symbol
    pub body: Vec<Option<Vec<Op>>>,
}

/// The upper half of the code page of the scripts
const HIGH: &str = "€?‚?„…†‡?‰Š‹ŚŤŽŹ?‘’“”•–—?™š›śťžź\u{a0}ˇ˘Ł¤Ą¦§¨©Ş«¬\u{ad}®Ż°±˛ł´µ¶·¸ąş»Ľ˝ľżŔÁÂĂÄĹĆÇČÉĘËĚÍÎĎĐŃŇÓÔŐÖ×ŘŮÚŰÜÝŢßŕáâăäĺćçčéęëěíîďđńňóôőö÷řůúűüýţ˙";

fn cp1250(high: &[char], b: u8) -> char {
    if b < 128 {
        b as char
    } else {
        high[b as usize - 128]
    }
}

struct Cursor<'a> {
    d: &'a [u8],
    high: Vec<char>,
    p: usize,
}

impl Cursor<'_> {
    fn u32(&mut self) -> u32 {
        let v = u32::from_le_bytes(self.d[self.p..self.p + 4].try_into().unwrap());
        self.p += 4;
        v
    }

    fn i32(&mut self) -> i32 {
        self.u32() as i32
    }

    fn line(&mut self) -> String {
        let end = self.p + self.d[self.p..].iter().position(|&b| b == b'\n').expect("end of a string");
        let s = self.d[self.p..end].iter().map(|&b| cp1250(&self.high, b)).collect();
        self.p = end + 1;
        s
    }
}

impl Dat {
    pub fn parse(d: &[u8]) -> Dat {
        let mut c = Cursor { d, high: HIGH.chars().collect(), p: 1 };
        let n = c.u32() as usize;
        c.p += 4 * n;
        let mut sym = Vec::with_capacity(n);
        for _ in 0..n {
            let mut s = Symbol::default();
            if c.u32() != 0 {
                s.name = c.line().to_uppercase();
            }
            c.p += 4;
            let bits = c.u32();
            c.p += 20;
            s.count = (bits & 0xFFF) as usize;
            s.kind = bits >> 12 & 15;
            s.flags = bits >> 16 & 63;
            if s.flags & CLASSVAR == 0 {
                match s.kind {
                    1 => c.p += 4 * s.count,
                    INT => s.ints = (0..s.count).map(|_| c.i32()).collect(),
                    STRING => {
                        for i in 0..s.count {
                            let l = c.line();
                            if i == 0 {
                                s.text = Some(l);
                            }
                        }
                    }
                    4..=7 => s.addr = Some(c.i32()),
                    _ => {}
                }
            }
            c.p += 4;
            sym.push(s);
        }
        let size = c.u32() as usize;
        let code = &d[c.p..c.p + size];

        let has_code = |s: &Symbol| (5..=7).contains(&s.kind) && s.flags & EXTERNAL == 0 && (s.kind != FUNC || s.flags & CONST != 0);
        let at: Map<i32, usize> = sym
            .iter()
            .enumerate()
            .filter(|(_, s)| has_code(s))
            .filter_map(|(i, s)| s.addr.map(|a| (a, i)))
            .filter(|&(a, _)| a >= 0 && (a as usize) < size)
            .collect();
        let mut starts: Vec<i32> = at.keys().copied().collect();
        starts.sort();
        let mut body: Vec<Option<Vec<Op>>> = (0..n).map(|_| None).collect();
        for (k, &a) in starts.iter().enumerate() {
            let end = starts.get(k + 1).map_or(size, |&e| e as usize);
            body[at[&a]] = Some(decode(code, a as usize, end, &at));
        }
        let by = sym.iter().enumerate().filter(|(_, s)| !s.name.is_empty()).map(|(i, s)| (s.name.clone(), i)).collect();
        Dat { sym, by, body }
    }

    pub fn load(game: &str) -> Dat {
        let home = std::env::var("USERPROFILE").expect("USERPROFILE");
        let read = |p: String| std::fs::read(&p).unwrap_or_else(|e| panic!("{p}: {e}"));
        let bytes = match game {
            "g1" => read(format!("{home}/gothic1-test/_work/DATA/scripts/_compiled/Gothic.dat")),
            "g2" => read(format!("{home}/gothic2-test-1/_work/Data/Scripts/_compiled/GOTHIC.DAT")),
            "km" => volume("C:/Program Files (x86)/Steam/steamapps/common/TheChroniclesOfMyrtana/Data/KM_ScriptsPL.mod", "GOTHIC.DAT"),
            _ => panic!("the game is g1, g2 or km"),
        };
        Dat::parse(&bytes)
    }

    pub fn name(&self, i: i32) -> &str {
        usize::try_from(i).ok().and_then(|i| self.sym.get(i)).map_or("", |s| &s.name)
    }

    /// Name of the function that an operation calls, empty for other operations.
    pub fn callee(&self, o: Op) -> &str {
        if o.t == op::CALL || o.t == op::CALL_EXT {
            self.name(o.v)
        } else {
            ""
        }
    }

    /// Text of a string that an operation pushes.
    pub fn text(&self, o: Op) -> Option<&str> {
        if o.t != op::PUSH_VAR {
            return None;
        }
        self.sym.get(o.v as usize).and_then(|s| s.text.as_deref())
    }

    pub fn word(&self, o: Op) -> String {
        let sign = match o.t {
            op::CALL | op::CALL_EXT | op::PUSH_VAR | op::PUSH_INST | op::PUSH_ARRAY => self.name(o.v),
            op::PUSH_INT => return o.v.to_string(),
            op::SET_INST => return format!("{}.", self.name(o.v)),
            op::JUMP => return format!("JUMP>{}", o.v),
            op::JUMP_IF => return format!("IFNOT>{}", o.v),
            op::RET => "RET",
            7 => "<",
            8 => ">",
            9 => "=",
            11 => "||",
            12 => "&&",
            15 => "<=",
            16 => "==",
            17 => "!=",
            18 => ">=",
            19 => "+=",
            32 => "!",
            t => return format!("#{t}"),
        };
        sign.to_string()
    }

    pub fn show(&self, i: usize) -> String {
        self.body[i].iter().flatten().map(|&o| self.word(o)).collect::<Vec<_>>().join(" ")
    }
}

fn decode(code: &[u8], start: usize, end: usize, at: &Map<i32, usize>) -> Vec<Op> {
    let mut out = vec![];
    let mut index = Map::default();
    let mut p = start;
    while p < end {
        let t = code[p];
        index.insert(p as i32, out.len() as i32);
        p += 1;
        let mut v = 0;
        if matches!(t, 61 | 62 | 64 | 65 | 67 | 75 | 76 | 80 | 245) {
            if p + 4 > code.len() {
                break;
            }
            v = i32::from_le_bytes(code[p..p + 4].try_into().unwrap());
            p += if t == op::PUSH_ARRAY { 5 } else { 4 };
        }
        out.push(Op { t, v });
    }
    for o in &mut out {
        match o.t {
            op::CALL => o.v = at.get(&o.v).map_or(NOWHERE, |&i| i as i32),
            op::JUMP | op::JUMP_IF => o.v = index.get(&o.v).copied().unwrap_or(NOWHERE),
            _ => {}
        }
    }
    out
}

/// Reads one file out of a .mod or .vdf volume.
fn volume(path: &str, want: &str) -> Vec<u8> {
    let word = |b: &[u8], i: usize| u32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().unwrap());
    let mut f = File::open(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut head = [0u8; 24];
    f.seek(SeekFrom::Start(256 + 16)).unwrap();
    f.read_exact(&mut head).unwrap();
    let mut table = vec![0u8; word(&head, 0) as usize * 80];
    f.seek(SeekFrom::Start(word(&head, 4) as u64)).unwrap();
    f.read_exact(&mut table).unwrap();
    for e in table.chunks(80) {
        let name = String::from_utf8_lossy(&e[..64]).trim().to_uppercase();
        if word(&e[64..], 2) & 0x8000_0000 == 0 && name == want {
            let mut out = vec![0u8; word(&e[64..], 1) as usize];
            f.seek(SeekFrom::Start(word(&e[64..], 0) as u64)).unwrap();
            f.read_exact(&mut out).unwrap();
            return out;
        }
    }
    panic!("{want} is not in {path}")
}

/// Longest name that is looked for in the maps
const NAME: usize = 100;
const PIECE: u64 = 4 << 20;

/// Items and functions that the maps name: what lies in the world or in chests, and what triggers start.
pub fn named_in_worlds(d: &Dat, game: &str) -> Vec<bool> {
    let home = std::env::var("USERPROFILE").expect("USERPROFILE");
    let files = match game {
        "g1" => vec![format!("{home}/gothic1-test/Data/worlds.VDF")],
        "g2" => vec![format!("{home}/gothic2-test-1/Data/Worlds.vdf"), format!("{home}/gothic2-test-1/Data/Worlds_Addon.vdf")],
        _ => vec!["C:/Program Files (x86)/Steam/steamapps/common/TheChroniclesOfMyrtana/Data/KM_Worlds.mod".into()],
    };
    let names: Map<&[u8], usize> = d.by.iter().filter(|x| d.body[*x.1].is_some() && (6..NAME).contains(&x.0.len())).map(|(k, &i)| (k.as_bytes(), i)).collect();
    let mut pieces = vec![];
    for f in &files {
        let size = std::fs::metadata(f).unwrap_or_else(|e| panic!("{f}: {e}")).len();
        pieces.extend((0..size.div_ceil(PIECE)).map(|i| (f, i * PIECE)));
    }
    let found = parallel(pieces.len(), &Vec::new(), |buffer: &mut Vec<u8>, i| {
        let (path, start) = pieces[i];
        // A bit more on both sides, for words that lie across the border
        let from = start.saturating_sub(1);
        buffer.clear();
        let mut f = File::open(path).unwrap();
        f.seek(SeekFrom::Start(from)).unwrap();
        f.take(PIECE + 1 + NAME as u64).read_to_end(buffer).unwrap();
        names_in(buffer, from > 0, &names)
    });
    let mut named = vec![false; d.sym.len()];
    for i in found.into_iter().flatten() {
        named[i] = true;
    }
    named
}

fn names_in(bytes: &[u8], cut: bool, names: &Map<&[u8], usize>) -> Vec<usize> {
    let mut out = vec![];
    let mut upper = [0u8; NAME];
    let mut words = bytes.split(|b| !b.is_ascii_alphanumeric() && *b != b'_');
    if cut {
        // The first one belongs to the piece before
        words.next();
    }
    for w in words.filter(|w| (6..NAME).contains(&w.len())) {
        let u = &mut upper[..w.len()];
        u.copy_from_slice(w);
        u.make_ascii_uppercase();
        out.extend(names.get(&*u));
    }
    out
}
