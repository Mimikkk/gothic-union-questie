//! The page on the right: one quest, one note, or where the player was.
use crate::atlas::*;
use crate::draw::*;
use crate::game::*;
use crate::ui::*;
use crate::views::{fold, lines_of};

/// More links than this are folded up at first
const TIES: usize = 6;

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
            d.text(x, self.y - 4.0 * s, Font::InkSmall, INK.metal, &format!("{day} {}, {}:00", w.day + 1, w.hour));
        }
        for l in d.wrap(Font::Ink, self.w - 22.0 * s, &lines_of(text)) {
            self.y += 23.5 * s;
            if self.seen() {
                d.text(x, self.y.round() - 5.0 * s, Font::Ink, INK.text, &l);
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
        let mut r = sheet.inset(22.0 * s);
        let seen = g.quests(self.spoilers);
        // What can be done with a quest stays at the lower end, however long the text is
        let foot = Rect::new(r.x + 12.0 * s, r.bottom() - 46.0 * s, r.w - 26.0 * s, 46.0 * s);
        let shown = seen.iter().find(|q| self.chosen == Chosen::Quest(q.id));
        if shown.is_some() {
            r.h -= foot.h + 6.0 * s;
        }
        d.clip = r;
        self.hot.push((all, Act::Nothing));
        let top = r.y - self.scroll.get(&SHEET).copied().unwrap_or(0.0).round();
        let mut p = Pen { r, x: r.x + 12.0 * s, w: r.w - 38.0 * s, y: top + 4.0 * s, s };
        let day = self.t("dzień", "day");

        match self.chosen {
            Chosen::Place(q) => {
                let place = g.web.quests[q].place.clone();
                let found = g.has_found(&place);
                let quests = g.hints(self.spoilers).into_iter().find(|h| h.found && h.place == place).map_or(vec![], |h| h.quests);
                p.text(d, Font::InkTitle, INK.text, if found { &place } else { self.t("Nieodkryte miejsce", "Unknown place") });
                p.gap(6.0);
                if place.is_empty() {
                    p.text(d, Font::Ink, INK.weak, self.t("Coś możesz już zacząć, ale nie wiadomo gdzie.", "Something can begin, but nobody knows where."));
                } else if !found {
                    p.text(
                        d,
                        Font::Ink,
                        INK.weak,
                        self.t("Coś możesz tu zacząć. Wejdź tam, a dowiesz się więcej.", "Something can begin here. Go there to learn more."),
                    );
                } else if quests.is_empty() {
                    p.text(d, Font::Ink, INK.weak, self.t("Nic więcej nie możesz tu teraz zacząć.", "Nothing else can begin here now."));
                } else {
                    p.text(d, Font::Ink, INK.weak, &format!("{} {}.", self.t("Możesz tu teraz zacząć", "Here you can begin"), many(self.polish, quests.len())));
                }
                for (n, q) in quests.into_iter().enumerate() {
                    let quest = &g.web.quests[q];
                    let told = g.me().told.get(&quest.title).copied().unwrap_or(0);
                    p.gap(14.0);
                    let name = if told > 1 { quest.title.clone() } else { format!("{} {}", self.t("Zadanie", "Quest"), n + 1) };
                    p.text(d, Font::Ink, INK.text, &name);
                    if told > 0 {
                        let who = if quest.who.is_empty() { self.t("ktoś bez imienia", "somebody without a name") } else { &quest.who };
                        p.text(d, Font::Ink, INK.weak, &format!("{} {who}", self.t("Porozmawiaj:", "Talk to:")));
                    }
                    // A hint stays on this page: the quest comes into the views only with the journal
                    if told < 2 {
                        let more = if told == 0 { self.t("Kto je daje?", "Who gives it?") } else { self.t("Jak się nazywa?", "What is it called?") };
                        p.gap(8.0);
                        self.wide_button(d, p.x, p.y, p.w, more, false, Act::More(q), i);
                        p.gap(36.0);
                    }
                }
                self.left_page(d, g, &mut p);
            }
            Chosen::Note(n) if n < g.notes().len() => {
                let n = &g.notes()[n];
                p.text(d, Font::InkTitle, INK.text, n.title);
                p.text(d, Font::Ink, INK.weak, self.t("Notatka", "Note"));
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
                p.text(d, Font::InkTitle, INK.text, self.t("Wybierz zadanie", "Choose a quest"));
                p.gap(6.0);
                p.text(
                    d,
                    Font::Ink,
                    INK.weak,
                    self.t(
                        "Kliknij kółko. Małe kulki nad nim to wpisy z dziennika.",
                        "Click a circle. The small beads above it are the entries of the journal.",
                    ),
                );
                if self.spoilers == 1 {
                    p.gap(10.0);
                    p.text(d, Font::Ink, INK.weak, self.t("Romb z liczbą mówi, ile zadań możesz teraz zacząć w tym miejscu. Kliknij go albo nazwę miejsca po lewej, a zdradzi tyle, o ile poprosisz. Znak ? to miejsce, w którym cię jeszcze nie było.", "A diamond says how many quests can begin in that place now. Click it, or the name of the place on the left, and it tells as much as you ask for. A ? is a place where you have not been yet."));
                }
                self.left_page(d, g, &mut p);
            }
        }
        self.scrolled(d, SHEET, r, p.y - top + 24.0 * s);
        if let Some(q) = shown {
            d.clip = all;
            self.actions(d, g, q, foot, i);
        }
    }

    /// What can be done with a quest: signs in one line. The one under the mouse says what it does.
    fn actions(&mut self, d: &mut Draw, g: &Game, q: &Seen, r: Rect, i: &Input) {
        let s = d.atlas.scale;
        let mut all: Vec<(usize, &str, bool, Act)> = vec![];
        if q.state == State::Active {
            let on = g.me().tracked.as_ref() == Some(&q.quest.title);
            all.push((0, if on { self.t("Odepnij", "Unpin") } else { self.t("Przypnij", "Pin") }, on, Act::Track));
        }
        all.push((
            1,
            if self.view == 0 { self.t("Na środek", "Into the middle") } else { self.t("Pokaż w powiązaniach", "Show in the links") },
            false,
            Act::InWeb,
        ));
        let linking = self.linking.is_some();
        if g.all.own || linking {
            all.push((
                if linking { 3 } else { 2 },
                if linking { self.t("Anuluj łączenie", "Cancel") } else { self.t("Połącz z innym", "Link to another") },
                linking,
                Act::Link,
            ));
        }
        d.rect(Rect::new(r.x, r.y.round(), r.w, s.round().max(1.0)), INK.line);
        let mut x = r.x;
        let mut says = None;
        for (tool, text, on, act) in all {
            let t = Rect::new(x.round(), (r.y + 5.0 * s).round(), (42.0 * s).round(), (38.0 * s).round());
            let hover = self.over(t, i);
            if on || hover {
                d.rect(t, if on { INK.raised } else { INK.hover });
            }
            let c = if on {
                INK.active
            } else if hover {
                INK.text
            } else {
                INK.weak
            };
            d.centered(t.x + t.w / 2.0, t.y + t.h / 2.0, d.atlas.tools[tool], 1.0, c);
            if hover {
                says = Some(text);
            }
            self.hot.push((t, act));
            x = t.right() + 6.0 * s;
        }
        if let Some(text) = says {
            d.text(x + 8.0 * s, r.y + 30.0 * s, Font::Ink, INK.text, text);
        }
    }

    fn quest_page(&mut self, d: &mut Draw, g: &Game, seen: &[Seen], q: &Seen, p: &mut Pen, i: &Input) {
        let s = p.s;
        let full = self.spoilers == 2;
        p.text(d, Font::InkTitle, INK.text, &q.quest.title);
        p.gap(26.0);
        let dot = if q.state == State::Unknown { d.atlas.dot_open } else { d.atlas.dot };
        d.centered(p.x + 6.0 * s, p.y - 10.0 * s, dot, 1.0, state_color(&INK, q.state));
        let c = if q.state == State::Closed { INK.weak } else { state_color(&INK, q.state) };
        d.text(p.x + 20.0 * s, p.y - 5.0 * s, Font::Ink, c, self.state_name(q.state));
        let place = &q.quest.place;
        let line = match (place.is_empty(), q.quest.chapter) {
            (_, 0) => place.clone(),
            (true, c) => format!("{} {c}", self.t("Rozdział", "Chapter")),
            (false, c) => format!("{place}, {} {c}", self.t("rozdział", "chapter")),
        };
        if !line.is_empty() {
            p.text(d, Font::Ink, INK.weak, &line);
        }
        if !q.quest.who.is_empty() {
            p.text(d, Font::Ink, INK.weak, &format!("{} {}", self.t("Zleca:", "Given by:"), q.quest.who));
        }
        let open: Vec<&str> = g.web.sides.iter().enumerate().filter(|x| q.quest.sides & 1 << x.0 != 0).map(|x| x.1 .0.as_str()).collect();
        if full && !open.is_empty() && open.len() < g.web.sides.len() {
            p.text(d, Font::Ink, INK.failed, &format!("{} {}", self.t("Tylko:", "Only:"), open.join(", ")));
        }
        p.gap(12.0);
        if q.thoughts.is_empty() {
            let how = if q.quest.who.is_empty() {
                self.t("Zaczyna się od przedmiotu albo wydarzenia.", "It begins with an item or an event.").into()
            } else {
                format!("{} {}.", self.t("Aby zacząć, porozmawiaj z postacią", "To begin, talk to"), q.quest.who)
            };
            p.text(d, Font::Ink, INK.text, &how);
        }
        for t in &q.thoughts {
            p.thought(d, self.t("dzień", "day"), t.text, t.when, state_color(&INK, q.state));
        }
        self.ties(d, g, seen, q, full, p, i);
    }

    /// What is left to find, for each side. Only with hints or full spoilers.
    fn left_page(&self, d: &mut Draw, g: &Game, p: &mut Pen) {
        if self.spoilers == 0 || g.web.sides.is_empty() {
            return;
        }
        let s = p.s;
        let own = g.side();
        p.gap(22.0);
        p.text(
            d,
            Font::Ink,
            INK.text,
            if self.spoilers == 2 {
                self.t("Jeszcze do odkrycia", "Still to find")
            } else {
                self.t("Nieznane do tego rozdziału", "Unknown until this chapter")
            },
        );
        for (k, (name, n)) in g.left(self.spoilers).iter().enumerate() {
            p.gap(23.0);
            if !p.seen() {
                continue;
            }
            // The other sides are over once the hero has chosen one
            let c = if own.is_some_and(|o| o != k) { faded(INK.weak, 0.6) } else { INK.weak };
            let y = p.y.round() - 5.0 * s;
            let end = d.text(p.x, y, Font::Ink, c, name);
            if own.is_some_and(|o| o != k) {
                d.rect(Rect::new(p.x, (y - 5.0 * s).round(), end - p.x, 1.0), c);
            }
            let n = n.to_string();
            d.text(p.x + p.w - d.width(Font::Ink, &n), y, Font::Ink, c, &n);
        }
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
        let name = self.t("Powiązania", "Links");
        let many = ties.len() > TIES;
        if many {
            let t = Rect::new(p.x, p.y + 2.0 * s, p.w, 25.0 * s);
            let c = if self.over(t, i) && p.r.has(i.x, i.y) { INK.text } else { INK.weak };
            p.gap(24.0);
            if p.seen() {
                fold(d, p.x + 6.0 * s, p.y - 11.0 * s, self.ties, c);
                d.text(p.x + 20.0 * s, p.y.round() - 5.0 * s, Font::Ink, c, &format!("{name} ({})", ties.len()));
            }
            self.hot.push((t.and(p.r), Act::Ties));
        } else {
            p.text(d, Font::Ink, INK.weak, name);
        }
        let mut last = u8::MAX;
        for (n, word, other, there) in ties.into_iter().filter(|_| !many || self.ties).collect::<Vec<_>>() {
            if n != last {
                p.text(d, Font::InkSmall, INK.metal, word);
                last = n;
            }
            // A name that is only known because everything is shown
            let act = if there { Act::Quest(other) } else { Act::Nothing };
            self.link(d, p, 12.0, &g.web.quests[other].title, act, i);
        }
        if mine.is_empty() {
            return;
        }
        p.text(d, Font::InkSmall, INK.mine, self.t("twoje własne", "your own"));
        for o in mine {
            let y = p.y;
            self.link(d, p, 12.0, &g.web.quests[o].title, Act::Quest(o), i);
            let t = Rect::new(p.x + p.w - 24.0 * s, y + 2.0 * s, 24.0 * s, 22.0 * s);
            let c = if self.over(t, i) { INK.failed } else { INK.metal };
            d.text(t.x + 8.0 * s, t.y + 16.0 * s, Font::Ink, c, "×");
            self.hot.push((t.and(p.r), Act::Unlink(o)));
        }
    }

    /// A title that can be clicked.
    fn link(&mut self, d: &mut Draw, p: &mut Pen, indent: f32, title: &str, act: Act, i: &Input) {
        let s = p.s;
        let x = p.x + indent * s;
        let w = p.w - (indent + 26.0) * s;
        let lines = d.wrap(Font::Ink, w, title);
        let t = Rect::new(x, p.y + 2.0 * s, w, 23.0 * s * lines.len() as f32);
        let live = act != Act::Nothing;
        let hover = live && self.over(t, i) && p.r.has(i.x, i.y);
        for l in lines {
            p.gap(23.0);
            let end = d.text(x, p.y.round() - 5.0 * s, Font::Ink, if live { INK.text } else { INK.weak }, &l);
            if live {
                d.rect(Rect::new(x, p.y.round() - 2.0 * s, end - x, 1.0), if hover { INK.text } else { INK.metal });
            }
        }
        if live {
            self.hot.push((t.and(p.r), act));
        }
    }
}
