//! What the plugin calls, see src/Core.h. Texts are in the code page of the game.
use crate::draw::Vertex;
use crate::game::*;
use crate::ui::{Around, Chart, Key, Mark};
use crate::Core;
use std::ffi::{c_char, CStr};
use std::panic::{catch_unwind, AssertUnwindSafe};

/// A mistake in here must not end the game.
fn safe<T>(missing: T, f: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(missing)
}

/// The last mistake, for the log of the plugin. Gives its length.
#[no_mangle]
pub extern "C" fn questie_error(to: *mut u8, room: u32) -> u32 {
    let e = std::mem::take(&mut *ERROR.lock().unwrap_or_else(|e| e.into_inner()));
    let n = e.len().min(room as usize);
    unsafe { std::ptr::copy_nonoverlapping(e.as_ptr(), to, n) };
    n as u32
}

static ERROR: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// Code page 1250: letters of Central Europe. The scripts of the western games only use the letters that both pages have in common.
fn text(p: *const c_char) -> String {
    const HIGH: &str =
        "€?‚?„…†‡?‰Š‹ŚŤŽŹ?‘’“”•–—?™š›śťžź\u{a0}ˇ˘Ł¤Ą¦§¨©Ş«¬\u{ad}®Ż°±˛ł´µ¶·¸ąş»Ľ˝ľżŔÁÂĂÄĹĆÇČÉĘËĚÍÎĎĐŃŇÓÔŐÖ×ŘŮÚŰÜÝŢßŕáâăäĺćçčéęëěíîďđńňóôőö÷řůúűüýţ˙";
    if p.is_null() {
        return String::new();
    }
    let bytes = unsafe { CStr::from_ptr(p) }.to_bytes();
    bytes.iter().map(|&b| if b < 128 { b as char } else { HIGH.chars().nth(b as usize - 128).unwrap_or('?') }).collect()
}

#[repr(C)]
pub struct Status {
    guild: i32,
    chapter: i32,
    day: i32,
    hour: i32,
    minute: i32,
}

static FILES: std::sync::Mutex<Vec<(String, Vec<u8>)>> = std::sync::Mutex::new(vec![]);

/// Name of a file that the core wants from the game before `questie_new`, null after the last one.
#[no_mangle]
pub extern "C" fn questie_wanted(game: *const c_char, number: u32) -> *const c_char {
    thread_local!(static NAME: std::cell::RefCell<std::ffi::CString> = Default::default());
    match crate::atlas::wanted(&text(game)).get(number as usize) {
        Some(n) => NAME.with(|x| {
            *x.borrow_mut() = std::ffi::CString::new(*n).unwrap();
            x.borrow().as_ptr()
        }),
        None => std::ptr::null(),
    }
}

#[no_mangle]
pub extern "C" fn questie_file(name: *const c_char, bytes: *const u8, size: u32) {
    let b = unsafe { std::slice::from_raw_parts(bytes, size as usize) }.to_vec();
    FILES.lock().unwrap_or_else(|e| e.into_inner()).push((text(name), b));
}

/// `game`: g1, g2 or archolos, anything else = only the journal. `file` is UTF-8.
#[no_mangle]
pub extern "C" fn questie_new(game: *const c_char, polish: i32, height: f32, file: *const c_char) -> *mut Core {
    safe(std::ptr::null_mut(), || {
        std::panic::set_hook(Box::new(|i| *ERROR.lock().unwrap_or_else(|e| e.into_inner()) = i.to_string().lines().collect::<Vec<_>>().join(" ")));
        let path = unsafe { CStr::from_ptr(file) }.to_string_lossy().into_owned();
        let files = std::mem::take(&mut *FILES.lock().unwrap_or_else(|e| e.into_inner())).into_iter().collect();
        Box::into_raw(Box::new(Core::new(&text(game), polish != 0, height, (!path.is_empty()).then(|| path.into()), files)))
    })
}

#[no_mangle]
pub extern "C" fn questie_status(c: &mut Core, s: &Status) {
    c.game.now = Now { guild: s.guild, chapter: s.chapter, day: s.day, hour: s.hour, minute: s.minute };
}

/// The title of a quest in the language of the running game, for all of them once after the start.
#[no_mangle]
pub extern "C" fn questie_title(c: &mut Core, code: *const c_char, title: *const c_char) {
    safe((), || {
        let code = text(code);
        if let Some(q) = c.game.web.quests.iter_mut().find(|q| q.code == code) {
            q.title = text(title);
        }
    });
}

/// The journal is told as a whole: topic, its entries, the next topic, and at the end `questie_journal` or `questie_load`.
#[no_mangle]
pub extern "C" fn questie_topic(c: &mut Core, title: *const c_char, code: *const c_char, note: i32, status: i32) {
    safe((), || c.topics.push(Topic { title: text(title), code: text(code), note: note != 0, status, entries: vec![] }));
}

#[no_mangle]
pub extern "C" fn questie_entry(c: &mut Core, entry: *const c_char) {
    safe((), || {
        if let Some(t) = c.topics.last_mut() {
            t.entries.push(text(entry));
        }
    });
}

#[no_mangle]
pub extern "C" fn questie_journal(c: &mut Core) {
    safe((), || {
        let t = std::mem::take(&mut c.topics);
        c.journal(t);
    });
}

/// Compares the topics that were just told with what is shown, and forgets them. Gives the number of differences, the first ones as text.
#[no_mangle]
pub extern "C" fn questie_check(c: &mut Core, to: *mut u8, room: u32) -> u32 {
    safe(u32::MAX, || {
        let t = std::mem::take(&mut c.topics);
        let all = c.game.differences(&t);
        if room > 0 {
            let s = all.iter().take(5).cloned().collect::<Vec<_>>().join("; ");
            let n = s.len().min(room as usize - 1);
            unsafe {
                std::ptr::copy_nonoverlapping(s.as_ptr(), to, n);
                *to.add(n) = 0;
            }
        }
        all.len() as u32
    })
}

/// A save was loaded. `progress` is what lies next to it, empty = nothing.
#[no_mangle]
pub extern "C" fn questie_load(c: &mut Core, progress: *const c_char) {
    safe((), || {
        let t = std::mem::take(&mut c.topics);
        let text = unsafe { CStr::from_ptr(progress) }.to_string_lossy();
        c.game.load(&text, &t);
        c.ui.reset();
    });
}

#[no_mangle]
pub extern "C" fn questie_new_game(c: &mut Core) {
    safe((), || {
        c.topics.clear();
        c.game.new_game();
        c.ui.reset();
    });
}

/// Writes all heroes into the file.
#[no_mangle]
pub extern "C" fn questie_save(c: &mut Core) {
    safe((), || c.game.save());
}

/// What has to lie next to a save, valid until the next call.
#[no_mangle]
pub extern "C" fn questie_progress(c: &Core) -> *const c_char {
    thread_local!(static TEXT: std::cell::RefCell<std::ffi::CString> = Default::default());
    TEXT.with(|x| {
        *x.borrow_mut() = std::ffi::CString::new(c.game.progress()).unwrap_or_default();
        x.borrow().as_ptr()
    })
}

#[no_mangle]
pub extern "C" fn questie_hero(c: &Core) -> u32 {
    c.game.all.heroes[c.game.hero].id
}

/// At once, for a load that begins while the window is open.
#[no_mangle]
pub extern "C" fn questie_hide(c: &mut Core) {
    c.open = false;
}

#[no_mangle]
pub extern "C" fn questie_show(c: &mut Core) {
    safe((), || c.show());
}

#[no_mangle]
pub extern "C" fn questie_is_open(c: &Core) -> i32 {
    c.open as i32
}

#[no_mangle]
pub extern "C" fn questie_mouse(c: &mut Core, x: f32, y: f32, down: i32, wheel: f32) {
    let i = c.input();
    (i.x, i.y, i.down) = (x, y, down != 0);
    i.wheel += wheel;
}

/// While Ctrl is held the wheel goes to the chosen quest and not to the mouse.
#[no_mangle]
pub extern "C" fn questie_hold(c: &mut Core, ctrl: i32) {
    c.input().ctrl = ctrl != 0;
}

/// 0 close, 1 tab, 2 enter, 3 up, 4 down, 5 left, 6 right, 7 back, 8 in, 9 out, 10 to 13 the views, 14 the chosen quest in the middle, 15 and 16 a page
/// up and down, 17 close whatever is open, 18 the fifth view
#[no_mangle]
pub extern "C" fn questie_key(c: &mut Core, key: i32) {
    const KEYS: [Key; 19] = [
        Key::Close,
        Key::Tab,
        Key::Enter,
        Key::Up,
        Key::Down,
        Key::Left,
        Key::Right,
        Key::Back,
        Key::In,
        Key::Out,
        Key::View(0),
        Key::View(1),
        Key::View(2),
        Key::View(3),
        Key::Focus,
        Key::PageUp,
        Key::PageDown,
        Key::Shut,
        Key::View(4),
    ];
    if let Some(k) = KEYS.get(key as usize) {
        c.input().keys.push(*k);
    }
}

#[no_mangle]
pub extern "C" fn questie_char(c: &mut Core, letter: u32) {
    if let Some(l) = char::from_u32(letter) {
        c.input().text.push(l);
    }
}

/// Triangles for one picture. They stay valid until the next call.
#[no_mangle]
pub extern "C" fn questie_frame(c: &mut Core, w: f32, h: f32, dt: f32, tracker: i32, count: &mut u32) -> *const Vertex {
    *count = 0;
    safe(std::ptr::null(), || {
        let v = c.frame(w, h, dt, tracker != 0);
        *count = v.len() as u32;
        v.as_ptr()
    })
}

/// Scale of the atlas: when it changes the texture has to be made again.
#[no_mangle]
pub extern "C" fn questie_scale(c: &Core) -> f32 {
    c.atlas.scale
}

#[no_mangle]
pub extern "C" fn questie_atlas_size(c: &Core) -> u32 {
    c.atlas.pixels.w as u32
}

/// Writes the atlas as DXT3, size x size bytes.
#[no_mangle]
pub extern "C" fn questie_atlas(c: &Core, to: *mut u8) {
    safe((), || {
        let a = c.atlas.dxt3();
        unsafe { std::ptr::copy_nonoverlapping(a.as_ptr(), to, a.len()) };
    });
}

/// The graphics card has the picture: its copy in here would only take room, 64 MB in one piece on a large screen. The game has 2 GB for everything.
/// Another scale makes a new one.
#[no_mangle]
pub extern "C" fn questie_atlas_done(c: &mut Core) {
    c.atlas.pixels.p = Vec::new();
}

/// The keys are letters for the search now.
#[no_mangle]
pub extern "C" fn questie_is_typing(c: &Core) -> i32 {
    (c.open && c.ui.searching) as i32
}

/// Level of the settings, when the player has not chosen one in the window.
#[no_mangle]
pub extern "C" fn questie_spoilers(c: &mut Core, level: i32) {
    c.ui.spoilers = level.clamp(0, 2) as u8;
}

/// Dialog that begins a quest: its name, null after the last one.
#[no_mangle]
pub extern "C" fn questie_dialog(c: &Core, number: u32, quest: &mut i32) -> *const c_char {
    thread_local!(static NAME: std::cell::RefCell<std::ffi::CString> = Default::default());
    let Some((q, n)) = c.game.web.dialogs.get(number as usize) else { return std::ptr::null() };
    *quest = *q as i32;
    NAME.with(|x| {
        *x.borrow_mut() = std::ffi::CString::new(n.as_str()).unwrap_or_default();
        x.borrow().as_ptr()
    })
}

/// A job below a quest: part 0 is the variable that keeps its state, the others are the dialogs that begin it. Null = no more.
#[no_mangle]
pub extern "C" fn questie_job(c: &Core, number: u32, part: u32) -> *const c_char {
    thread_local!(static NAME: std::cell::RefCell<std::ffi::CString> = Default::default());
    let Some(n) = c.game.web.jobs.get(number as usize).and_then(|j| j.get(part as usize)) else { return std::ptr::null() };
    NAME.with(|x| {
        *x.borrow_mut() = std::ffi::CString::new(n.as_str()).unwrap_or_default();
        x.borrow().as_ptr()
    })
}

/// The states of all jobs, in their order. For the sounds.
#[no_mangle]
pub extern "C" fn questie_jobs(c: &mut Core, states: *const i32, count: u32) {
    safe((), || {
        let list = if count == 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(states, count as usize) } };
        c.game.hear_jobs(list);
    });
}

/// The quests that can begin now.
#[no_mangle]
pub extern "C" fn questie_ready(c: &mut Core, quests: *const i32, count: u32) {
    safe((), || {
        let mut ready = vec![false; c.game.web.quests.len()];
        for i in 0..count as usize {
            if let Some(r) = ready.get_mut(unsafe { *quests.add(i) } as usize) {
                *r = true;
            }
        }
        c.game.ready = ready;
    });
}

/// Only with hints somebody wants to know what can begin.
#[no_mangle]
pub extern "C" fn questie_hints(c: &Core) -> i32 {
    (c.ui.spoilers == 1) as i32
}

/// 1 when the journal has the quest.
#[no_mangle]
pub extern "C" fn questie_known(c: &Core, quest: i32) -> i32 {
    c.game.knows(quest as usize) as i32
}

/// 1 when the quest is in the journal and goes on
#[no_mangle]
pub extern "C" fn questie_going(c: &Core, quest: i32) -> i32 {
    c.game.goes_on(quest as usize) as i32
}

/// What the player wants to see while playing: 1 = compass, 2 = marks above people, 4 = small map.
#[no_mangle]
pub extern "C" fn questie_wants(c: &Core) -> i32 {
    c.game.all.compass as i32 | (c.game.all.marks as i32) << 1 | (c.game.all.chart as i32) << 2
}

/// The sound for what has changed in the journal: 0 = none, 1 = a quest is taken, 2 = one is done. Only once for each change.
#[no_mangle]
pub extern "C" fn questie_sound(c: &mut Core) -> i32 {
    c.game.take_sound() as i32
}

/// For tests: the switches in the settings, as `questie_wants` gives them.
#[no_mangle]
pub extern "C" fn questie_want(c: &mut Core, what: i32) {
    (c.game.all.compass, c.game.all.marks, c.game.all.chart) = (what & 1 != 0, what & 2 != 0, what & 4 != 0);
}

/// Where the hero looks and who has a mark, for the next pictures. `show` 0 = neither compass nor marks, as in a talk.
/// `heading`: 0 = north, a quarter = east. `top`: where the compass may begin, in pixels.
#[no_mangle]
pub extern "C" fn questie_around(c: &mut Core, show: i32, heading: f32, top: f32, marks: *const Mark, count: u32) {
    let list = if count == 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(marks, count as usize) } };
    c.ui.around = (show != 0).then(|| Around { heading, top, marks: list.to_vec() });
}

/// The small map: where the hero is on the picture of the ground (0 to 1), how much of it a meter is, where the hero looks, the meters to its edge that fit this place, and how many the
/// picture has.
/// `have` 0 = there is no picture.
#[no_mangle]
pub extern "C" fn questie_chart(c: &mut Core, have: i32, u: f32, v: f32, meter: f32, facing: f32, view: f32, most: f32) {
    c.ui.chart = Chart { have: have != 0, u, v, meter, facing, view, most };
}

/// The player zooms the small map: 1 = closer, -1 = away, 0 = as it was at first. It stays so.
#[no_mangle]
pub extern "C" fn questie_chart_zoom(c: &mut Core, step: i32) {
    let z = c.game.all.zoom;
    c.game.all.zoom = if step == 0 { 1.0 } else { (z * 1.25f32.powi(step.signum())).clamp(0.4, 3.1) };
}

/// What has to be drawn with the picture of the ground, below the triangles of `questie_frame`.
#[no_mangle]
pub extern "C" fn questie_chart_picture(c: &Core, count: &mut u32) -> *const Vertex {
    *count = c.ui.ground.len() as u32;
    c.ui.ground.as_ptr()
}

/// The waypoint next to the hero. Nothing is shown. Gives 1 when `questie_progress` has changed.
#[no_mangle]
pub extern "C" fn questie_walk(c: &mut Core, waypoint: *const c_char) -> i32 {
    safe(0, || c.game.walk(&text(waypoint)) as i32)
}
