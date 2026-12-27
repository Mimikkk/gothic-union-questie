//! The page on the right: one quest, one note, or where the player was.
use crate::atlas::*;
use crate::draw::*;
use crate::game::*;
use crate::ui::*;

/// Writes from top to bottom.
struct Pen {
    r: Rect,
    x: f32,
    w: f32,
    y: f32,
    s: f32,
}

impl Pen {
    fn seen(&self) -> bool {
        self.y > self.r.y - 4.0 * self.s && self.y < self.r.bottom() + 30.0 * self.s
    }

    fn gap(&mut self, h: f32) {
        self.y += h * self.s;
    }

    fn text(&mut self, d: &mut Draw, font: Font, c: Color, text: &str) {
        for l in d.wrap(font, self.w, text) {
            self.y += font.size() * 1.32 * self.s;
            if self.seen() {
                d.text(self.x, self.y.round() - 5.0 * self.s, font, c, &l);
            }
        }
    }

    fn thought(&mut self, d: &mut Draw, day: &str, text: &str, when: Option<When>, c: Color) {
        let s = self.s;
        let (start, x) = (self.y, self.x + 22.0 * s);
        if let Some(w) = when {
            self.y += 19.0 * s;
            d.text(x, self.y - 4.0 * s, Font::Small, INK.metal, &format!("{day} {}, {}:00", w.day + 1, w.hour));
        }
        for l in d.wrap(Font::Text, self.w - 22.0 * s, text) {
            self.y += 23.5 * s;
            if self.seen() {
                d.text(x, self.y.round() - 5.0 * s, Font::Text, INK.text, &l);
            }
        }
        d.rect(Rect::new(self.x + 5.0 * s, start + 4.0 * s, (2.0 * s).round(), self.y - start + 10.0 * s), INK.metal);
        d.centered(self.x + 6.0 * s, start + 13.0 * s, d.atlas.dot, 1.0, c);
        self.y += 11.0 * s;
    }
}

impl Ui {
    pub fn draw_page(&mut self, d: &mut Draw, g: &Game, all: Rect, i: &Input) {
        let s = d.atlas.scale;
        // A sheet of paper with torn edges
        let sheet = Rect::new(all.x + 6.0 * s, all.y + 4.0 * s, all.w - 12.0 * s, all.h - 10.0 * s);
        d.clip = all;
        if d.atlas.paper.w > 0.0 {
            let (_, edge) = d.atlas.ends();
            d.slices(sheet, d.atlas.paper, edge, 0.9 * s, false, rgb(0xf2ece0));
        } else {
            d.rect(sheet, rgb(0xc8b894));
        }
        let r = sheet.inset(22.0 * s);
        d.clip = r;
        self.hot.push((all, Act::Nothing));
        let top = r.y - self.scroll.get(&SHEET).copied().unwrap_or(0.0).round();
        let mut p = Pen { r, x: r.x + 12.0 * s, w: r.w - 26.0 * s, y: top + 4.0 * s, s };
        let day = self.t("dzień", "day");
        let seen = g.quests(self.spoilers);
        if self.recap {
            self.recap_page(d, &seen, &mut p, i);
            self.scrolled(d, SHEET, r, p.y - top + 24.0 * s);
            return;
        }
        match self.chosen {
            Chosen::Place(q) => {
                let place = g.web.quests[q].place.clone();
                let quests = g.hints(self.spoilers).into_iter().find(|h| h.place == place).map_or(vec![], |h| h.quests);
                p.text(d, Font::Title, INK.text, if place.is_empty() { self.t("Gdzieś", "Somewhere") } else { &place });
                p.gap(6.0);
                if quests.is_empty() {
                    p.text(d, Font::Text, INK.weak, self.t("Nic więcej nie możesz tu teraz zacząć.", "Nothing else can begin here now."));
                } else {
                    p.text(d, Font::Text, INK.weak, &format!("{} {}.", self.t("Możesz tu teraz zacząć", "Here you can begin"), many(self.polish, quests.len())));
                }
                for (n, q) in quests.into_iter().enumerate() {
                    let quest = &g.web.quests[q];
                    let told = g.me().told.get(&quest.title).copied().unwrap_or(0);
                    p.gap(14.0);
                    let name = if told > 1 { quest.title.clone() } else { format!("{} {}", self.t("Zadanie", "Quest"), n + 1) };
                    p.text(d, Font::Text, INK.text, &name);
                    if told > 0 {
                        let who = if quest.who.is_empty() { self.t("ktoś bez imienia", "somebody without a name") } else { &quest.who };
                        p.text(d, Font::Text, INK.weak, &format!("{} {who}", self.t("Porozmawiaj:", "Talk to:")));
                    }
                    let more = [self.t("Kto je daje?", "Who gives it?"), self.t("Jak się nazywa?", "What is it called?"), self.t("Odsłoń całe", "Reveal it")][told.min(2) as usize];
                    p.gap(8.0);
                    self.button(d, p.x, p.y, more, false, Act::More(q), i);
                    p.gap(36.0);
                }
            }
            Chosen::Note(n) if n < g.notes().len() => {
                let n = &g.notes()[n];
                p.text(d, Font::Title, INK.text, n.title);
                p.text(d, Font::Text, INK.weak, self.t("Notatka", "Note"));
                p.gap(12.0);
                for t in &n.thoughts {
                    p.thought(d, day, t.text, t.when, INK.mine);
                }
            }
            Chosen::Quest(id) if seen.iter().any(|q| q.id == id) => {
                let q = seen.iter().find(|q| q.id == id).unwrap();
                self.quest_page(d, g, &seen, q, &mut p, i);
            }
            _ => {
                self.chosen = Chosen::Nothing;
                p.text(d, Font::Title, INK.text, self.t("Wybierz zadanie", "Choose a quest"));
                p.gap(6.0);
                p.text(d, Font::Text, INK.weak, self.t("Kliknij kółko w sieci. Małe kulki nad nim to twoje myśli, czyli wpisy z dziennika.", "Click a circle in the web. The small beads above it are your thoughts, the entries of the journal."));
                if self.spoilers == 1 {
                    p.gap(10.0);
                    p.text(d, Font::Text, INK.weak, self.t("Romb z liczbą mówi, ile zadań możesz teraz zacząć w tym miejscu. Kliknij go, a zdradzi tyle, o ile poprosisz.", "A diamond says how many quests can begin in that place now. Click it, and it tells as much as you ask for."));
                }
            }
        }
        self.scrolled(d, SHEET, r, p.y - top + 24.0 * s);
    }

    fn recap_page(&mut self, d: &mut Draw, seen: &[Seen], p: &mut Pen, i: &Input) {
        p.text(d, Font::Title, INK.text, self.t("Na czym skończyłem?", "Where was I?"));
        p.gap(12.0);
        let last = latest(seen);
        if last.is_empty() {
            p.text(d, Font::Text, INK.weak, self.t("Questie zna kolejność wpisów dopiero od chwili, gdy je widzi. Zagraj kawałek i wróć tutaj.", "Questie knows the order of entries from the moment it sees them. Play for a while and come back."));
        }
        let day = self.t("dzień", "day");
        let mut before = None;
        for (id, text, when) in last {
            let q = seen.iter().find(|x| x.id == id).unwrap();
            if before != Some(id) {
                self.link(d, p, 0.0, &q.quest.title, Act::Quest(id), i);
                p.gap(4.0);
                before = Some(id);
            }
            p.thought(d, day, text, when, state_color(&INK, q.state));
        }
        p.gap(10.0);
        p.text(d, Font::Text, INK.weak, self.t("Nadal w toku", "Still in progress"));
        for id in ordered(seen) {
            let q = seen.iter().find(|x| x.id == id).unwrap();
            if q.state == State::Active {
                self.link(d, p, 0.0, &q.quest.title, Act::Quest(id), i);
            }
        }
    }

    fn quest_page(&mut self, d: &mut Draw, g: &Game, seen: &[Seen], q: &Seen, p: &mut Pen, i: &Input) {
        let s = p.s;
        let full = self.spoilers == 2 || g.me().revealed.contains(&q.quest.title);
        p.text(d, Font::Title, INK.text, &q.quest.title);
        p.gap(26.0);
        let dot = if q.state == State::Unknown { d.atlas.dot_open } else { d.atlas.dot };
        d.centered(p.x + 6.0 * s, p.y - 10.0 * s, dot, 1.0, state_color(&INK, q.state));
        let c = if q.state == State::Closed { INK.weak } else { state_color(&INK, q.state) };
        d.text(p.x + 20.0 * s, p.y - 5.0 * s, Font::Text, c, self.state_name(q.state));
        let place = &q.quest.place;
        let line = match (place.is_empty(), q.quest.chapter) {
            (_, 0) => place.clone(),
            (true, c) => format!("{} {c}", self.t("Rozdział", "Chapter")),
            (false, c) => format!("{place}, {} {c}", self.t("rozdział", "chapter")),
        };
        if !line.is_empty() {
            p.text(d, Font::Text, INK.weak, &line);
        }
        if !q.quest.who.is_empty() {
            p.text(d, Font::Text, INK.weak, &format!("{} {}", self.t("Zleca:", "Given by:"), q.quest.who));
        }
        let open: Vec<&str> = g.web.sides.iter().enumerate().filter(|x| q.quest.sides & 1 << x.0 != 0).map(|x| x.1 .0.as_str()).collect();
        if full && !open.is_empty() && open.len() < g.web.sides.len() {
            p.text(d, Font::Text, INK.failed, &format!("{} {}", self.t("Tylko:", "Only:"), open.join(", ")));
        }
        p.gap(12.0);
        if q.thoughts.is_empty() {
            let how = if q.quest.who.is_empty() { self.t("Zaczyna się od przedmiotu albo wydarzenia.", "It begins with an item or an event.").into() } else { format!("{} {}.", self.t("Aby zacząć, porozmawiaj z postacią", "To begin, talk to"), q.quest.who) };
            p.text(d, Font::Text, INK.text, &how);
        }
        for t in &q.thoughts {
            p.thought(d, self.t("dzień", "day"), t.text, t.when, state_color(&INK, q.state));
        }
        self.ties(d, g, seen, q, full, p, i);
        if g.peek.is_some() {
            return;
        }

        let title = &q.quest.title;
        let mut buttons: Vec<(&str, bool, Act)> = vec![];
        if q.state == State::Active {
            let on = g.me().tracked.as_ref() == Some(title);
            buttons.push((if on { self.t("Przestań śledzić", "Stop tracking") } else { self.t("Śledź na ekranie", "Track") }, on, Act::Track));
        }
        if self.view != 0 {
            buttons.push((self.t("Pokaż w sieci", "Show in the web"), false, Act::InWeb));
        }
        let linking = self.linking.is_some();
        buttons.push((if linking { self.t("Anuluj łączenie", "Cancel") } else { self.t("Dodaj własną nić", "Add a thread") }, linking, Act::Link));
        if !full {
            buttons.push((self.t("Odsłoń tylko to zadanie", "Reveal only this quest"), false, Act::Reveal));
        }
        p.gap(18.0);
        let mut x = p.x;
        for (text, on, act) in buttons {
            let w = self.button_width(d, text);
            if x > p.x && x + w > p.x + p.w {
                x = p.x;
                p.gap(40.0);
            }
            x = self.button(d, x, p.y, text, on, act, i) + 8.0 * s;
        }
        p.gap(34.0);
    }

    /// What hangs together with a quest.
    #[allow(clippy::too_many_arguments)]
    fn ties(&mut self, d: &mut Draw, g: &Game, seen: &[Seen], q: &Seen, full: bool, p: &mut Pen, i: &Input) {
        let s = p.s;
        let mut ties: Vec<(u8, &'static str, usize, bool)> = vec![];
        for &(a, b, link) in &g.web.threads {
            let (other, out) = match (a == q.id, b == q.id) {
                (true, _) => (b, true),
                (_, true) => (a, false),
                _ => continue,
            };
            let (n, word) = match (link, out) {
                (Link::Opens, false) => (0, self.t("wynika z", "opened by")),
                (Link::Finishes, false) => (1, self.t("nie skończysz bez", "cannot end without")),
                (Link::Tells, false) => (2, self.t("pomaga", "is helped by")),
                (Link::Opens, true) => (3, self.t("otwiera", "opens")),
                (Link::Finishes, true) => (4, self.t("potrzebne, by skończyć", "needed to finish")),
                (Link::Tells, true) => (5, self.t("pomaga w", "helps with")),
                (Link::Together, _) => (6, self.t("razem z", "together with")),
            };
            let there = seen.iter().any(|x| x.id == other);
            if there || full {
                ties.push((n, word, other, there));
            }
        }
        ties.sort();
        let title = &q.quest.title;
        let other = |t: &(String, String)| if t.0 == *title { Some(t.1.clone()) } else { (t.1 == *title).then(|| t.0.clone()) };
        let mine: Vec<usize> = g.me().threads.iter().filter_map(other).filter_map(|o| seen.iter().find(|x| x.quest.title == o).map(|x| x.id)).collect();
        if ties.is_empty() && mine.is_empty() {
            return;
        }
        p.gap(8.0);
        p.text(d, Font::Text, INK.weak, self.t("Nici", "Threads"));
        let mut last = u8::MAX;
        for (n, word, other, there) in ties {
            if n != last {
                p.text(d, Font::Small, INK.metal, word);
                last = n;
            }
            // A name that is only known because this quest was revealed
            let act = if there { Act::Quest(other) } else { Act::Nothing };
            self.link(d, p, 12.0, &g.web.quests[other].title, act, i);
        }
        if mine.is_empty() {
            return;
        }
        p.text(d, Font::Small, INK.mine, self.t("twoje nici", "your threads"));
        for o in mine {
            let y = p.y;
            self.link(d, p, 12.0, &g.web.quests[o].title, Act::Quest(o), i);
            if g.peek.is_none() {
                let t = Rect::new(p.x + p.w - 24.0 * s, y + 2.0 * s, 24.0 * s, 22.0 * s);
                let c = if self.over(t, i) { INK.failed } else { INK.metal };
                d.text(t.x + 8.0 * s, t.y + 16.0 * s, Font::Text, c, "×");
                self.hot.push((t.and(p.r), Act::Unlink(o)));
            }
        }
    }

    /// A title that can be clicked.
    fn link(&mut self, d: &mut Draw, p: &mut Pen, indent: f32, title: &str, act: Act, i: &Input) {
        let s = p.s;
        let x = p.x + indent * s;
        let w = p.w - (indent + 26.0) * s;
        let lines = d.wrap(Font::Text, w, title);
        let t = Rect::new(x, p.y + 2.0 * s, w, 23.0 * s * lines.len() as f32);
        let live = act != Act::Nothing;
        let hover = live && self.over(t, i) && p.r.has(i.x, i.y);
        for l in lines {
            p.gap(23.0);
            let end = d.text(x, p.y.round() - 5.0 * s, Font::Text, if live { INK.text } else { INK.weak }, &l);
            if live {
                d.rect(Rect::new(x, p.y.round() - 2.0 * s, end - x, 1.0), if hover { INK.text } else { INK.metal });
            }
        }
        if live {
            self.hot.push((t.and(p.r), act));
        }
    }
}
