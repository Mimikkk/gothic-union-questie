//! The three views: web, grid and journal.
use crate::atlas::*;
use crate::draw::*;
use crate::game::*;
use crate::ui::*;
use std::collections::{BTreeMap, HashMap};


impl Ui {
    fn empty(&self, d: &mut Draw, r: Rect) {
        let s = d.atlas.scale;
        let filtered = !self.find.is_empty() || self.off.iter().any(|o| *o);
        let text = if filtered { self.t("Nic nie pasuje do filtrów.", "Nothing fits the filters.") } else { self.t("Dziennik jest jeszcze pusty.", "The journal is still empty.") };
        let w = d.width(Font::Head, text);
        d.text(r.x + (r.w - w) / 2.0, r.y + r.h / 2.0 + 8.0 * s, Font::Head, pal().weak, text);
    }

    // ------------------------------------------------------------------ web

    /// Moves the look towards its goal and gives where everything has to be drawn.
    fn move_look(&mut self, g: &Game, list: &[Seen], spots: &[(f32, f32)], r: Rect, s: f32, dt: f32) -> Look {
        // The quests alone decide what is seen at first, so that hints change nothing. But one can go to them
        let around = |all: &[(f32, f32)]| all.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |a, p| (a.0.min(p.0), a.1.min(p.1), a.2.max(p.0), a.3.max(p.1)));
        let quests: Vec<(f32, f32)> = list.iter().map(|q| (q.quest.x, q.quest.y)).collect();
        let (x0, y0, x1, y1) = around(if quests.is_empty() { spots } else { &quests });
        let reach = around(&[&quests[..], spots].concat());
        // The names need the same room on the screen at every zoom
        let low = 70.0 * s;
        let z = ((r.w - 170.0 * s) / (x1 - x0).max(1.0)).min((r.h - 170.0 * s - low) / (y1 - y0).max(1.0)).min(1.05 * s);
        let whole = Look { x: (x0 + x1) / 2.0, y: (y0 + y1) / 2.0 + (low / 2.0 - 22.0 * s) / z, z };
        if let Some(q) = self.center.take() {
            let at = &g.web.quests[q];
            let z = self.goal.or(self.look).map_or(0.8 * s, |l| l.z.max(0.62 * s));
            let to = Look { x: at.x, y: at.y + 20.0, z };
            self.look.get_or_insert(to);
            self.goal = Some(to);
        }
        let mut look = *self.look.get_or_insert(whole);
        if let Some(to) = self.goal {
            let k = 1.0 - (-dt * 14.0).exp();
            // Zoom and place together, so that the point under the mouse stays where it is
            let z = look.z * (to.z / look.z).powf(k);
            let (a, b) = (1.0 / look.z, 1.0 / to.z);
            let part = if (a - b).abs() > 1e-5 { (a - 1.0 / z) / (a - b) } else { k };
            look = Look { x: look.x + (to.x - look.x) * part, y: look.y + (to.y - look.y) * part, z };
            if (to.z / look.z - 1.0).abs() < 0.002 && ((to.x - look.x).abs() + (to.y - look.y).abs()) * look.z < 0.5 {
                look = to;
                self.goal = None;
            }
        }
        // The web never gets lost
        look.x = look.x.clamp(reach.0, reach.2);
        look.y = look.y.clamp(reach.1, reach.3 + 20.0);
        self.look = Some(look);
        look
    }

    pub fn draw_web(&mut self, d: &mut Draw, g: &Game, list: &[Seen], r: Rect, dt: f32, i: &Input) {
        let s = d.atlas.scale;
        d.clip = r;
        let hints = if self.find.is_empty() { g.hints(self.spoilers) } else { vec![] };
        // Nobody can see that this is the place of the first of them
        let spots: Vec<(f32, f32)> = hints.iter().map(|h| (g.web.quests[h.quests[0]].x, g.web.quests[h.quests[0]].y)).collect();
        if list.is_empty() && hints.is_empty() {
            self.empty(d, r);
            return;
        }
        let look = self.move_look(g, list, &spots, r, s, dt);
        let (mx, my, z) = (r.x + r.w / 2.0, r.y + r.h / 2.0, look.z);
        let at = |x: f32, y: f32| (mx + (x - look.x) * z, my + (y - look.y) * z);
        let class = class_of(z, s);
        let k = z / (ZOOMS[class] * s);
        let atlas = d.atlas;
        let pictures = &atlas.zoom[class];

        let here: Vec<bool> = {
            let mut h = vec![false; g.web.quests.len()];
            list.iter().for_each(|q| h[q.id] = true);
            h
        };
        let mine: Vec<(usize, usize)> = {
            let id = |t: &str| list.iter().find(|q| q.quest.title == t).map(|q| q.id);
            g.me().threads.iter().filter_map(|t| Some((id(&t.0)?, id(&t.1)?))).collect()
        };
        let chosen = match self.chosen {
            Chosen::Quest(q) if here[q] => Some(q),
            _ => None,
        };
        // What stays bright
        let bright: Option<Vec<usize>> = chosen.map(|c| {
            let all = g.web.threads.iter().map(|t| (t.0, t.1)).chain(mine.iter().copied());
            let near = all.filter_map(|(a, b)| if a == c { Some(b) } else { (b == c).then_some(a) });
            near.chain([c]).collect()
        });
        let dim = |q: usize| bright.as_ref().is_some_and(|b| !b.contains(&q));

        let cord = |d: &mut Draw, a: usize, b: usize, c: Color, width: f32, dashed: bool, arrow: bool| {
            let (p, q) = (&g.web.quests[a], &g.web.quests[b]);
            let l = ((q.x - p.x).powi(2) + (q.y - p.y).powi(2)).sqrt();
            // Threads hang a little
            let m = ((p.x + q.x) / 2.0 + (q.y - p.y) * 0.07, (p.y + q.y) / 2.0 + l * 0.09);
            let point = |t: f32| {
                let (u, v, w) = ((1.0 - t) * (1.0 - t), 2.0 * t * (1.0 - t), t * t);
                at(u * p.x + v * m.0 + w * q.x, u * p.y + v * m.1 + w * q.y)
            };
            let thick = (width * z).max(1.1);
            let n = if dashed { (l / 17.0).clamp(5.0, 61.0) as usize | 1 } else { (l * z / 26.0).clamp(6.0, 26.0) as usize };
            let mut from = point(0.0);
            for i in 1..=n {
                let to = point(i as f32 / n as f32);
                if !dashed || i % 2 == 1 {
                    d.line(from, to, thick, c);
                }
                from = to;
            }
            if arrow && z > 0.35 * s {
                let (a, b) = (point(0.54), point(0.5));
                let l = ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt().max(0.01);
                let (dx, dy) = ((a.0 - b.0) / l * 10.0 * z, (a.1 - b.1) / l * 10.0 * z);
                for side in [-0.75, 0.75] {
                    d.line(a, (a.0 - dx + dy * side, a.1 - dy - dx * side), thick, c);
                }
            }
        };
        // The name of each place above its quests, like on a map. A place without a known quest is not named
        let mut taken: Vec<Rect> = spots.iter().map(|p| at(p.0, p.1)).map(|(x, y)| around(x, y, 30.0 * z.max(0.68 * s))).collect();
        let mut places: BTreeMap<&str, (f32, f32, f32)> = BTreeMap::new();
        for q in list.iter().filter(|q| !q.quest.place.is_empty()) {
            let p = places.entry(&q.quest.place).or_insert((f32::MAX, f32::MIN, f32::MAX));
            *p = (p.0.min(q.quest.x), p.1.max(q.quest.x), p.2.min(q.quest.y));
        }
        let circles: Vec<Rect> = list.iter().map(|q| at(q.quest.x, q.quest.y)).map(|(x, y)| around(x, y, RADIUS * z)).collect();
        let near = ((z / s - 0.45) / 0.3).clamp(0.0, 1.0);
        for (name, (x0, x1, top)) in places {
            let (x, y) = at((x0 + x1) / 2.0, top);
            let k = (z / s * 1.7).clamp(0.72, 1.0);
            let room = ((x1 - x0 + 330.0) * z).max(190.0 * s);
            let lines = d.wrap(Font::Head, room / k, name);
            let high = lines.len() as f32 * 25.0 * k * s;
            let wide = lines.iter().map(|l| d.width(Font::Head, l) * k).fold(0.0, f32::max);
            let low = y - (RADIUS + 24.0) * z - 2.0 * s;
            // From far away the places are closer together than their names are high: then a little higher or lower, and without room not at all
            let steps = [(0.0, 0.0), (0.0, -0.5), (0.0, 0.5), (0.0, -1.0), (0.0, 1.0), (-0.3, 0.0), (0.3, 0.0), (0.0, -1.5), (0.0, 1.5), (-0.3, -1.0), (0.3, -1.0), (-0.3, 1.0), (0.3, 1.0), (0.0, -2.0), (0.0, 2.0)];
            let place = |(dx, dy): (f32, f32)| Rect::new(x - wide / 2.0 + dx * wide, low - high + dy * 25.0 * k * s, wide, high);
            let clear = |t: &Rect, of: &[Rect]| !of.iter().any(|o| { let o = o.and(t.inset(-2.0 * s)); o.w > 0.0 && o.h > 0.0 });
            // At best it hides no quest either
            let best = steps.into_iter().map(place).find(|t| clear(t, &taken) && clear(t, &circles));
            let Some(block) = best.or_else(|| steps.into_iter().map(place).find(|t| clear(t, &taken))) else { continue };
            taken.push(block);
            for (n, l) in lines.iter().enumerate() {
                let w = d.width(Font::Head, l) * k;
                let (lx, ly) = (block.x + (wide - w) / 2.0, block.y + (19.0 + 25.0 * n as f32) * k * s);
                d.scaled(lx.round(), ly.round(), Font::Head, k, faded(pal().weak, 0.95 - 0.3 * near), l);
            }
        }

        let mut strong_ones = vec![];
        for &(a, b, link) in g.web.threads.iter().filter(|t| here[t.0] && here[t.1]) {
            let sure = matches!(link, Link::Opens | Link::Finishes);
            let arrow = link == Link::Opens;
            if chosen.is_some_and(|c| c == a || c == b) {
                strong_ones.push((a, b, sure, arrow));
                continue;
            }
            let fade = if bright.is_some() { 0.42 } else { 0.95 };
            cord(d, a, b, faded(pal().thread, fade), 2.4, !sure, arrow);
        }
        for &(a, b) in &mine {
            cord(d, a, b, pal().mine, 3.2, false, false);
        }
        for (a, b, sure, arrow) in strong_ones {
            cord(d, a, b, pal().text, 3.4, !sure, arrow);
        }

        // The one under the mouse is drawn last, with its whole title
        let size = RADIUS * z * 1.12;
        let free = r.has(i.x, i.y) && !self.ask;
        let under = list.iter().filter(|_| free).find(|q| {
            let (x, y) = at(q.quest.x, q.quest.y);
            (i.x - x).powi(2) + (i.y - y).powi(2) < size.max(9.0 * s).powi(2)
        });
        let next = g.me().next;
        let last_ones = list.iter().filter(|q| Some(q.id) == chosen || Some(q.id) == under.map(|u| u.id));
        let normal = list.iter().filter(|q| Some(q.id) != chosen && Some(q.id) != under.map(|u| u.id));
        for q in normal.chain(last_ones) {
            let (x, y) = at(q.quest.x, q.quest.y);
            let reach = 130.0 * z.max(0.6 * s);
            if x < r.x - reach || x > r.right() + reach || y < r.y - reach || y > r.bottom() + reach {
                continue;
            }
            let hover = under.is_some_and(|u| u.id == q.id);
            let on = hover || chosen == Some(q.id);
            let a = if dim(q.id) && !hover { 0.6 } else { 1.0 };
            let c = color(q.state);
            if self.recent.is_some_and(|f| f.0 == q.id) {
                let t = (self.time * 0.7).fract();
                d.centered(x, y, pictures.glow, k * (0.9 + t), faded(pal().active, 1.0 - t));
            }
            d.centered(x, y, pictures.disc, k, faded(rgb(0x050505), 0.94));
            if on {
                d.centered(x, y, pictures.glow, k, faded(pal().active, 0.9));
            }
            // Gold for what goes on, iron for the rest: green when done, red when failed, dark when closed
            let (ring, tint) = match q.state {
                State::Active => (pictures.gold, 0xffffff),
                State::Done => (pictures.iron, 0xb4d89c),
                State::Failed => (pictures.iron, 0xff8468),
                State::Closed => (pictures.iron, 0x8c8c8c),
                State::Unknown => (pictures.dashed, pal().weak & 0xffffff),
            };
            d.centered(x, y, ring, k, faded(rgb(tint), a));
            if let Some(p) = pictures.icons.get(q.quest.icon % pictures.icons.len()) {
                let strong = matches!(q.state, State::Active | State::Unknown);
                d.centered(x, y, *p, k, faded(pal().text, a * if strong { 1.0 } else { 0.55 }));
            }
            // Thoughts as beads above it
            let n = q.thoughts.len().min(9);
            for (j, t) in q.thoughts[q.thoughts.len() - n..].iter().enumerate() {
                let w = -std::f32::consts::FRAC_PI_2 + (j as f32 - (n as f32 - 1.0) / 2.0) * 0.38;
                let (bx, by) = (x + (RADIUS + 12.0) * z * w.cos(), y + (RADIUS + 12.0) * z * w.sin());
                let newest = t.when.is_some_and(|w| w.number + 1 == next);
                d.centered(bx, by, pictures.disc, k * 0.24, faded(NIGHT, a));
                d.centered(bx, by, pictures.disc, k * 0.175, faded(if newest { pal().text } else { c }, a));
            }
        }
        // Titles never get too small to read. From far away only those are drawn that have room
        let tz = z.max(0.68 * s);
        let crowded = z < tz;
        taken.extend(list.iter().filter(|_| crowded).map(|q| at(q.quest.x, q.quest.y)).map(|(x, y)| around(x, y, RADIUS * z)));
        let mut order: Vec<&Seen> = list.iter().collect();
        order.sort_by_key(|q| (Some(q.id) != under.map(|u| u.id), Some(q.id) != chosen, dim(q.id), q.state));
        for q in order {
            let (x, y) = at(q.quest.x, q.quest.y);
            if x < r.x - 100.0 * s || x > r.right() + 100.0 * s || y < r.y - 90.0 * s || y > r.bottom() {
                continue;
            }
            let on = chosen == Some(q.id) || under.is_some_and(|u| u.id == q.id);
            let y = y + RADIUS * z + 22.0 * tz;
            if crowded {
                let t = title_size(d, tz, &q.quest.title);
                let t = Rect::new(x - t.0 / 2.0 - 3.0 * s, y - 15.0 * tz, t.0 + 6.0 * s, t.1);
                let hits = taken.iter().any(|o| { let o = o.and(t); o.w > 0.0 && o.h > 0.0 });
                if hits && !on {
                    continue;
                }
                taken.push(t);
            }
            let a = if dim(q.id) && !on { 0.6 } else { 1.0 };
            let c = if on || matches!(q.state, State::Active | State::Failed) { pal().text } else { pal().weak };
            title(d, x, y, tz, &q.quest.title, faded(c, a), q.state == State::Closed);
        }
        if let Some(q) = under {
            self.hot.push((Rect::new(i.x - 4.0, i.y - 4.0, 8.0, 8.0), Act::Quest(q.id)));
        }

        // What can begin somewhere: a diamond with a number, at a free spot of that place. Until the hero has been there only a "?"
        for (h, &(sx, sy)) in hints.iter().zip(&spots) {
            let (x, y) = at(sx, sy);
            let tz = z.max(0.68 * s);
            let size = 38.0 * tz * 0.8;
            let over = free && (i.x - x).abs() + (i.y - y).abs() < size;
            let on = matches!(self.chosen, Chosen::Place(q) if g.web.quests[q].place == h.place);
            let kd = tz / (ZOOMS[class_of(tz, s)] * s) * 0.8;
            let p = &atlas.zoom[class_of(tz, s)];
            if on || over {
                d.centered(x, y, atlas.soft, size * 3.0 / atlas.soft.w, faded(pal().mine, 0.5));
            }
            d.centered(x, y, p.diamond, kd, if on || over { pal().text } else { pal().mine });
            let n = if h.found { h.quests.len().to_string() } else { "?".into() };
            let w = d.width(Font::Head, &n);
            d.text(x - w / 2.0, y + 8.0 * s, Font::Head, if on || over { pal().text } else { pal().mine }, &n);
            if h.found && !list.iter().any(|q| q.quest.place == h.place) {
                title(d, x, y + size + 14.0 * tz, tz, &h.place, pal().mine, false);
            }
            self.hot.push((Rect::new(x - size * 0.7, y - size * 0.7, size * 1.4, size * 1.4), Act::Place(h.quests[0])));
        }
        self.draw_legend(d, g, &here, !mine.is_empty(), r);

        // Buttons
        let label = self.t("Całość", "Whole");
        let widths = [label, "–", "+"].map(|t| self.button_width(d, t));
        let y = r.bottom() - 46.0 * s;
        let mut x = r.right() - 14.0 * s;
        for ((text, act), wide) in [(label, Act::Whole), ("–", Act::Zoom(false)), ("+", Act::Zoom(true))].into_iter().zip(widths) {
            x -= wide;
            self.button(d, x, y, text, false, act, i);
            x -= 6.0 * s;
        }
        let line = if self.linking.is_some() {
            Some((self.t("Wskaż zadanie, które chcesz połączyć.", "Choose the quest to connect."), pal().active))
        } else {
            None
        };
        if let Some((text, c)) = line {
            let w = self.button_width(d, text);
            let t = Rect::new((r.x + (r.w - w) / 2.0).round(), (r.y + 12.0 * s).round(), w, (34.0 * s).round());
            d.bar(t, rgb(0xffffff));
            let tw = d.width(Font::Text, text);
            d.text(t.x + (w - tw) / 2.0, t.y + t.h / 2.0 + 6.0 * s, Font::Text, c, text);
        }
    }

    // ------------------------------------------------------------------ grid

    pub fn draw_grid(&mut self, d: &mut Draw, g: &Game, list: &[Seen], r: Rect, i: &Input) {
        let s = d.atlas.scale;
        d.clip = r;
        let mut hints = if self.find.is_empty() { g.hints(self.spoilers) } else { vec![] };
        // A row would name the place
        hints.retain(|h| h.found);
        if list.is_empty() && hints.is_empty() {
            self.empty(d, r);
            return;
        }
        let last = list.iter().map(|q| q.quest.chapter).max().unwrap_or(1).max(1);
        // Without spoilers nothing says that there are more chapters
        let columns = if self.spoilers == 2 { last } else { last.min(g.chapter()) };
        let side = (150.0 * s).round();
        // Titles need room: when there are more chapters than fit, some are shown and one can go on
        let shown = (((r.w - side - 8.0 * s) / (165.0 * s)) as i32).clamp(1, columns);
        let width = ((r.w - side - 8.0 * s) / shown as f32).floor();
        let chapter = |q: &Quest| q.chapter.clamp(1, columns);
        // The one that was chosen with the keys stays in sight
        if let Some(q) = self.center {
            let (c, from) = (chapter(&g.web.quests[q]), self.from.unwrap_or(g.chapter() - 1));
            if c < from || c >= from + shown {
                self.from = Some(c);
            }
        }
        let from = self.from.unwrap_or(g.chapter() - 1).clamp(1, columns - shown + 1);
        let list: Vec<&Seen> = list.iter().filter(|q| (from..from + shown).contains(&chapter(q.quest))).collect();
        let mut rows: BTreeMap<&str, Vec<&Seen>> = BTreeMap::new();
        for q in list.iter().copied() {
            rows.entry(&q.quest.place).or_default().push(q);
        }
        for h in &hints {
            rows.entry(&h.place).or_default();
        }
        // Early places first
        let early = |p: &str| {
            let (n, sum) = g.web.quests.iter().filter(|q| q.place == p).fold((0.0, 0.0), |a, q| (a.0 + 1.0, a.1 + q.x + 4000.0 * chapter(q) as f32));
            sum / f32::max(n, 1.0)
        };
        let mut rows: Vec<(&str, Vec<&Seen>)> = rows.into_iter().collect();
        rows.sort_by(|a, b| a.0.is_empty().cmp(&b.0.is_empty()).then(early(a.0).total_cmp(&early(b.0))));

        let head = (44.0 * s).round();
        let body = Rect::new(r.x, r.y + head, r.w, r.h - head);
        d.clip = body;
        let follow = self.center.take();
        let top = body.y - self.scroll.get(&GRID).copied().unwrap_or(0.0).round();
        let mut y = top;
        let (th, gap) = ((32.0 * s).round(), (7.0 * s).round());
        // The dot, the title and both ends of the bar
        let around = 22.0 * s + 2.0 * self.button_end(d, th);
        for (place, quests) in &rows {
            let name = if place.is_empty() { self.t("Miejsce nieznane", "Place unknown") } else { place };
            let names = d.wrap(Font::Text, side - 26.0 * s, name);
            // Every cell is filled from left to right
            let mut tiles: Vec<(Rect, &Seen, Vec<String>)> = vec![];
            let more = if hints.iter().any(|h| h.place == *place) { 24.0 } else { 0.0 };
            let mut height = (th + 2.0 * gap).max((21.0 * names.len() as f32 + 18.0 + more) * s).round();
            for c in from..from + shown {
                let x0 = r.x + side + (c - from) as f32 * width + gap + 1.0;
                let room = width - 2.0 * gap;
                let (mut x, mut ty, mut high) = (x0, y + gap, th);
                let mut cell: Vec<&&Seen> = quests.iter().filter(|q| chapter(q.quest) == c).collect();
                cell.sort_by_key(|q| (q.state, q.id));
                for q in cell {
                    // Two lines at most
                    let mut text = d.wrap(Font::Text, room - around, &q.quest.title);
                    if text.len() > 2 {
                        text = vec![text[0].clone(), text[1..].join(" ")];
                    }
                    text.iter_mut().for_each(|l| *l = d.cut(Font::Text, room - around, l));
                    let w = (text.iter().map(|l| d.width(Font::Text, l)).fold(0.0, f32::max) + around).round();
                    let t = (th + 20.0 * s * (text.len() - 1) as f32).round();
                    if x > x0 && x + w > x0 + room {
                        x = x0;
                        ty += high + gap;
                        high = t;
                    }
                    high = high.max(t);
                    tiles.push((Rect::new(x, ty, w, t), q, text));
                    x += w + gap;
                    height = height.max(ty + high + gap - y);
                }
            }
            if quests.iter().any(|q| Some(q.id) == follow) {
                let at = y - top;
                let v = self.scroll.get(&GRID).copied().unwrap_or(0.0);
                self.scroll_to(GRID, v.max(at + height - body.h).min(at).max(0.0));
            }
            if y + height > body.y && y < body.bottom() {
                d.rect(Rect::new(r.x, y + height - 1.0, r.w, 1.0), pal().line);
                for c in 0..shown {
                    d.rect(Rect::new(r.x + side + c as f32 * width, y, 1.0, height), pal().line);
                }
                for (k, l) in names.iter().enumerate() {
                    d.text(r.x + 14.0 * s, y + (28.0 + 21.0 * k as f32) * s, Font::Text, pal().weak, l);
                }
                if let Some(h) = hints.iter().find(|h| h.place == *place) {
                    let text = format!("{} {}", h.quests.len(), self.t("do zaczęcia", "can begin"));
                    let t = Rect::new(r.x + 14.0 * s, y + (14.0 + 21.0 * names.len() as f32) * s, side - 20.0 * s, 22.0 * s);
                    let hover = self.over(t, i) && body.has(i.x, i.y);
                    d.text(t.x, t.y + 16.0 * s, Font::Small, if hover { pal().text } else { pal().mine }, &text);
                    self.hot.push((t.and(body), Act::Place(h.quests[0])));
                }
                for (t, q, text) in &tiles {
                    self.tile(d, *t, q, text, body, i);
                }
            }
            y += height;
        }
        self.scrolled(d, GRID, body, y - top);

        d.clip = r;
        d.across(r.x, r.y + head - 1.0, r.w, false);
        if shown < columns {
            let y = r.y + 4.0 * s;
            let x = self.button(d, r.x + 14.0 * s, y, "<", false, Act::Chapters((from - 1).max(1)), i);
            self.button(d, x + 8.0 * s, y, ">", false, Act::Chapters((from + 1).min(columns - shown + 1)), i);
        }
        for c in from..from + shown {
            let text = if width > d.width(Font::Head, self.t("Rozdział 0", "Chapter 0")) + 24.0 * s { format!("{} {c}", self.t("Rozdział", "Chapter")) } else { c.to_string() };
            let now = if c == g.chapter() { pal().active } else { pal().text };
            d.text(r.x + side + (c - from) as f32 * width + 12.0 * s, r.y + 30.0 * s, Font::Head, now, &text);
        }
    }

    fn tile(&mut self, d: &mut Draw, t: Rect, q: &Seen, text: &[String], body: Rect, i: &Input) {
        let s = d.atlas.scale;
        let on = self.chosen == Chosen::Quest(q.id);
        let hover = self.over(t, i) && body.has(i.x, i.y);
        let hidden = q.state == State::Unknown;
        d.bar(t, if on || hover { rgb(0xffffff) } else if hidden { rgb(0x6c6964) } else { rgb(0xa8a49c) });
        if on {
            d.light(t.inset(3.0 * s), faded(pal().active, 0.42));
        }
        let end = self.button_end(d, 32.0 * s);
        d.centered(t.x + end + 8.0 * s, t.y + t.h / 2.0, if hidden { d.atlas.dot_open } else { d.atlas.dot }, 1.0, color(q.state));
        let c = if on || matches!(q.state, State::Active | State::Failed) { pal().text } else { pal().weak };
        let x0 = t.x + end + 19.0 * s;
        for (k, l) in text.iter().enumerate() {
            let y = t.y + (21.5 + 20.0 * k as f32) * s;
            let x1 = d.text(x0, y, Font::Text, c, l);
            if q.state == State::Closed {
                d.rect(Rect::new(x0, (y - 5.5 * s).round(), x1 - x0, 1.0), pal().weak);
            }
        }
        self.hot.push((t.and(body), Act::Quest(q.id)));
    }

    // ------------------------------------------------------------------ journal

    pub fn draw_journal(&mut self, d: &mut Draw, g: &Game, list: &[Seen], r: Rect, i: &Input) {
        let s = d.atlas.scale;
        d.clip = r;
        let find = self.find.to_lowercase();
        let fits = |n: &Note| find.is_empty() || n.title.to_lowercase().contains(&find) || n.thoughts.iter().any(|t| t.text.to_lowercase().contains(&find));
        let notes: Vec<(usize, Note)> = g.notes().into_iter().enumerate().filter(|n| fits(&n.1)).collect();
        if list.is_empty() && notes.is_empty() {
            self.empty(d, r);
            return;
        }
        // The one that was chosen with the keys stays in sight
        let follow = self.center.take();
        let top = r.y - self.scroll.get(&JOURNAL).copied().unwrap_or(0.0).round();
        let mut y = top + 6.0 * s;
        let row = (52.0 * s).round();
        let head = 44.0 * s;
        let order = ordered(list);
        let by: HashMap<usize, &Seen> = list.iter().map(|q| (q.id, q)).collect();
        for state in STATES {
            let part: Vec<&Seen> = order.iter().map(|q| by[q]).filter(|q| q.state == state).collect();
            if part.is_empty() {
                continue;
            }
            let name = match state {
                State::Active => self.t("Aktualne zadania", "Current quests"),
                State::Unknown => self.t("Jeszcze nieznane", "Not known yet"),
                s => self.state_name(s),
            };
            d.text(r.x + 20.0 * s, y + 32.0 * s, Font::Head, pal().text, name);
            y += head;
            for q in part {
                if follow == Some(q.id) {
                    let at = y - top;
                    let v = self.scroll.get(&JOURNAL).copied().unwrap_or(0.0);
                    self.scroll_to(JOURNAL, v.max(at + row - r.h).min(at - head).max(0.0));
                }
                let last = q.thoughts.last().map_or(q.quest.place.as_str(), |t| t.text);
                self.row(d, Rect::new(r.x, y.round(), r.w, row), r, &q.quest.title, last, q.thoughts.len(), Some(state), Act::Quest(q.id), i);
                y += row;
            }
        }
        if !notes.is_empty() {
            d.text(r.x + 20.0 * s, y + 32.0 * s, Font::Head, pal().text, self.t("Notatki", "Notes"));
            y += head;
            for (n, x) in &notes {
                self.row(d, Rect::new(r.x, y.round(), r.w, row), r, x.title, x.thoughts.last().map_or("", |t| t.text), x.thoughts.len(), None, Act::Note(*n), i);
                y += row;
            }
        }
        self.scrolled(d, JOURNAL, r, y - top + 16.0 * s);
    }

    // ------------------------------------------------------------------ people

    /// Who gives quests: each person with theirs. Like all views only with what the player may see.
    pub fn draw_people(&mut self, d: &mut Draw, list: &[Seen], r: Rect, i: &Input) {
        let s = d.atlas.scale;
        d.clip = r;
        let all = people(list);
        if all.is_empty() {
            self.empty(d, r);
            return;
        }
        let follow = self.center.take();
        let top = r.y - self.scroll.get(&PEOPLE).copied().unwrap_or(0.0).round();
        let mut y = top + 8.0 * s;
        let (head, row) = ((36.0 * s).round(), (28.0 * s).round());
        for (who, quests) in all {
            let start = y;
            if y + head > r.y && y < r.bottom() {
                d.rect(Rect::new(r.x, y.round(), r.w, 1.0), pal().line);
                let going = quests.iter().any(|q| q.state == State::Active);
                let end = d.text(r.x + 20.0 * s, y + 26.0 * s, Font::Tab, if going { pal().active } else { pal().text }, who);
                // Where to look for them: only when all of their quests say the same
                let place = &quests[0].quest.place;
                if quests.iter().all(|q| q.quest.place == *place) {
                    let place = d.cut(Font::Small, r.right() - 24.0 * s - end - 30.0 * s, place);
                    let w = d.width(Font::Small, &place);
                    d.text(r.right() - 24.0 * s - w, y + 25.0 * s, Font::Small, faded(pal().weak, 0.85), &place);
                }
            }
            y += head;
            for q in quests {
                if follow == Some(q.id) {
                    let v = self.scroll.get(&PEOPLE).copied().unwrap_or(0.0);
                    self.scroll_to(PEOPLE, v.max(y + row - top - r.h).min(start - top).max(0.0));
                }
                let t = Rect::new(r.x, y.round(), r.w, row);
                y += row;
                if t.bottom() < r.y || t.y > r.bottom() {
                    continue;
                }
                let on = self.chosen == Chosen::Quest(q.id);
                let hover = self.over(t, i) && r.has(i.x, i.y);
                if on || hover {
                    d.light(t, if on { faded(pal().active, 0.3) } else { pal().hover });
                }
                let dot = if q.state == State::Unknown { d.atlas.dot_open } else { d.atlas.dot };
                d.centered(t.x + 44.0 * s, t.y + t.h / 2.0, dot, 1.0, color(q.state));
                let c = if on || hover || matches!(q.state, State::Active | State::Failed) { pal().text } else { pal().weak };
                let title = d.cut(Font::Text, t.w - 90.0 * s, &q.quest.title);
                d.text(t.x + 60.0 * s, t.y + 19.0 * s, Font::Text, c, &title);
                self.hot.push((t.and(r), Act::Quest(q.id)));
            }
            y += 10.0 * s;
        }
        self.scrolled(d, PEOPLE, r, y - top + 8.0 * s);
    }

    /// One line of the journal. Without a state it is a note.
    #[allow(clippy::too_many_arguments)]
    fn row(&mut self, d: &mut Draw, t: Rect, r: Rect, title: &str, last: &str, n: usize, state: Option<State>, act: Act, i: &Input) {
        let s = d.atlas.scale;
        if t.bottom() < r.y || t.y > r.bottom() {
            return;
        }
        let on = matches!((act, self.chosen), (Act::Quest(a), Chosen::Quest(b)) | (Act::Note(a), Chosen::Note(b)) if a == b);
        let c = state.map_or(pal().mine, color);
        if on || self.over(t, i) {
            d.light(t, if on { faded(pal().active, 0.3) } else { pal().hover });
        }
        d.rect(Rect::new(t.x, t.y, t.w, 1.0), pal().line);
        let dot = if state == Some(State::Unknown) { d.atlas.dot_open } else { d.atlas.dot };
        d.centered(t.x + 26.0 * s, t.y + 18.0 * s, dot, 1.0, c);
        let room = t.w - 110.0 * s;
        let title = d.cut(Font::Text, room, title);
        let strong = on || matches!(state, None | Some(State::Active | State::Failed));
        d.text(t.x + 44.0 * s, t.y + 23.0 * s, Font::Text, if strong { pal().text } else { pal().weak }, &title);
        let last = d.cut(Font::Small, room, &last.replace('\n', " "));
        d.text(t.x + 44.0 * s, t.y + 42.0 * s, Font::Small, faded(pal().weak, 0.85), &last);
        if n > 0 {
            let n = n.to_string();
            let w = d.width(Font::Text, &n);
            d.text(t.right() - 24.0 * s - w, t.y + 23.0 * s, Font::Text, pal().weak, &n);
        }
        self.hot.push((t.and(r), act));
    }
}

/// The pictures that are large enough for a zoom.
fn class_of(z: f32, s: f32) -> usize {
    ZOOMS.iter().position(|k| k * s >= z * 0.97).unwrap_or(ZOOMS.len() - 1)
}

/// Title of a quest in the web: up to three lines with a dark edge.
fn title(d: &mut Draw, x: f32, y: f32, z: f32, text: &str, c: Color, struck: bool) {
    let s = d.atlas.scale;
    let class = class_of(z, s);
    let k = z / (ZOOMS[class] * s);
    let (font, halo) = (Font::Web(class as u8), Font::Halo(class as u8));
    let lines = d.wrap(Font::Web(2), 178.0 * s, text);
    for pass in 0..2 {
        for (i, l) in lines.iter().take(5).enumerate() {
            let w = d.width(font, l) * k;
            let (lx, ly) = (x - w / 2.0, y + i as f32 * 21.0 * z);
            if pass == 0 {
                // A weak title needs its edge as much as a strong one
                d.scaled(lx, ly, halo, k, faded(NIGHT, (c >> 24) as f32 / 510.0 + 0.5), l);
                continue;
            }
            d.scaled(lx, ly, font, k, c, l);
            if struck {
                d.rect(Rect::new(lx, ly - 5.5 * z, w, (1.3 * z).max(1.0)), c);
            }
        }
    }
}

fn around(x: f32, y: f32, r: f32) -> Rect {
    Rect::new(x - r, y - r, 2.0 * r, 2.0 * r)
}

/// Width and height of a title at a zoom.
fn title_size(d: &Draw, z: f32, text: &str) -> (f32, f32) {
    let s = d.atlas.scale;
    let lines = d.wrap(Font::Web(2), 178.0 * s, text);
    let w = lines.iter().map(|l| d.width(Font::Web(2), l)).fold(0.0, f32::max);
    (w * z / s, 21.0 * z * lines.len().min(5) as f32)
}

impl Ui {
    /// What the lines mean. Only those that are there, with the words that the page uses as well.
    fn draw_legend(&self, d: &mut Draw, g: &Game, here: &[bool], mine: bool, r: Rect) {
        let s = d.atlas.scale;
        let has = |l: &[Link]| g.web.threads.iter().any(|t| l.contains(&t.2) && here[t.0] && here[t.1]);
        // Text, dashed, with an arrow, color
        let mut rows: Vec<(&str, bool, bool, Color)> = vec![];
        if has(&[Link::Opens]) {
            rows.push((self.t("otwiera kolejne zadanie", "opens the next quest"), false, true, pal().thread));
        }
        if has(&[Link::Finishes]) {
            rows.push((self.t("potrzebne, by skończyć", "needed to finish"), false, false, pal().thread));
        }
        if has(&[Link::Tells, Link::Together]) {
            rows.push((self.t("pomaga lub idzie w parze", "helps or goes together"), true, false, pal().thread));
        }
        if mine {
            rows.push((self.t("twoje własne", "your own"), false, false, pal().mine));
        }
        if rows.is_empty() {
            return;
        }
        // No frame: only a shade that keeps the web behind it quiet
        let (line, row) = (30.0 * s, 20.0 * s);
        let w = rows.iter().map(|x| d.width(Font::Small, x.0)).fold(0.0, f32::max) + line + 22.0 * s;
        let h = row * rows.len() as f32 + 8.0 * s;
        let t = Rect::new(r.x, (r.bottom() - h - 6.0 * s).round(), w.round(), h.round());
        let (dark, none) = (faded(NIGHT, 0.75), faded(NIGHT, 0.0));
        d.rect(t, dark);
        d.shade(Rect::new(t.right(), t.y, 40.0 * s, t.h), [dark, none, none, dark]);
        for (k, (text, dashed, arrow, c)) in rows.into_iter().enumerate() {
            let (x, y) = (t.x + 12.0 * s, t.y + 14.0 * s + row * k as f32);
            let c = faded(c, 0.85);
            let n = if dashed { 5 } else { 1 };
            for j in (0..n).step_by(2) {
                let at = |j: usize| x + line * j as f32 / n as f32;
                d.line((at(j), y), (at(j + 1), y), 1.3 * s, c);
            }
            if arrow {
                let m = x + line * 0.62;
                d.line((m, y), (m - 5.0 * s, y - 4.0 * s), 1.2 * s, c);
                d.line((m, y), (m - 5.0 * s, y + 4.0 * s), 1.2 * s, c);
            }
            d.text(x + line + 10.0 * s, y + 5.0 * s, Font::Small, pal().weak, text);
        }
    }
}
