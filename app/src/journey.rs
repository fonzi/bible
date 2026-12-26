//! Places in Order: the places some chapters name, in the order the text
//! names them, beside a map. Naming a place isn't going there, so nothing is
//! joined until you tick the stops of the journey yourself; the lines go
//! straight from one to the next, and aren't roads.

use crate::config::Kept;
use crate::ctx::{page, Ctx, Section};
use crate::i18n::t;
use crate::map::{MapView, Route};
use adw::prelude::*;
use bible_core::places::{places, Place};
use bible_core::{v11n, Ref};
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::rc::{Rc, Weak};

/// A place where the text names it.
#[derive(Clone)]
pub struct Stop {
    pub place: &'static Place,
    pub chapter: u16,
    pub verse: u16,
}

impl Stop {
    /// What a tick is remembered by, whatever chapters are shown.
    fn key(&self) -> (u16, u16, String) {
        (self.chapter, self.verse, self.place.name.clone())
    }
}

/// "13:4 Seleucia", as a kept journey writes a stop.
fn read_key(s: &str) -> Option<(u16, u16, String)> {
    let (at, name) = s.split_once(' ')?;
    let (c, v) = at.split_once(':')?;
    Some((c.parse().ok()?, v.parse().ok()?, name.to_string()))
}

fn same(a: &Place, b: &Place) -> bool {
    a.lat == b.lat && a.lon == b.lon && a.name == b.name
}

/// Where a verse names a place, though it may spell it another way
/// ("Zeboim" for Zeboiim) or name it more shortly ("the river of Egypt" for
/// the Brook of Egypt): the word most like it. Past the end when none is.
fn place_in(words: &str, name: &str) -> usize {
    let lower = words.to_lowercase();
    // (a letter's small form can take more room: then only as written)
    let text = if lower.len() == words.len() { lower.as_str() } else { words };
    let letter = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let whole = |n: &str| text.match_indices(n).map(|(i, _)| i).find(|i| !letter(text[..*i].chars().next_back()) && !letter(text[i + n.len()..].chars().next()));
    let name = name.to_lowercase();
    if let Some(i) = whole(&name) {
        return i;
    }
    if let Some(i) = ALSO.iter().filter(|(n, _)| *n == name).find_map(|(_, other)| whole(other)) {
        return i;
    }
    let small = |s: &str| s.chars().filter(|c| c.is_alphabetic()).flat_map(char::to_lowercase).collect::<Vec<char>>();
    // its own words, not "of" or "gate"
    let wants: Vec<Vec<char>> = name.split([' ', '-']).filter(|w| w.len() > 3 && !["gate", "valley", "brook", "river", "house", "great", "sea", "city", "land"].contains(w)).map(small).collect();
    let mut best = (usize::MAX, usize::MAX);
    let mut at = 0;
    for w in words.split_inclusive(char::is_whitespace) {
        // names are capitalized: "and" is no one's spelling of Ain
        if w.trim_start_matches(|c: char| !c.is_alphabetic()).starts_with(char::is_uppercase) {
            // "Beer-sheba" for Beersheba, and "Kirjath" of Kirjath-arba
            for word in std::iter::once(small(w)).chain(w.split('-').map(small)) {
                for want in &wants {
                    // "the Canaanites" for Canaan
                    let d = if word.starts_with(want) { 0 } else { apart(want, &word) };
                    if d < best.0 && d * 3 <= want.len() {
                        best = (d, at);
                    }
                }
            }
        }
        at += w.len();
    }
    best.1
}

/// How many letters to change, add or leave out to make one word the other.
fn apart(a: &[char], b: &[char]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut last = std::mem::replace(&mut row[0], i + 1);
        for (j, y) in b.iter().enumerate() {
            let here = (last + usize::from(x != y)).min(row[j] + 1).min(row[j + 1] + 1);
            last = std::mem::replace(&mut row[j + 1], here);
        }
    }
    row[b.len()]
}

/// The places named from one chapter to another, in the text's order. A
/// place named again before another is, is one stop, at its first verse.
/// `text` is a verse's words, for the order of the places within it.
pub fn stops(book: &str, from: u16, to: u16, text: impl Fn(u16, u16) -> Option<String>) -> Vec<Stop> {
    let mut out: Vec<Stop> = vec![];
    for chapter in from..=to {
        let mut named: Vec<Stop> = places().in_chapter(book, chapter).into_iter().flat_map(|(place, vs)| vs.iter().map(move |v| Stop { place, chapter, verse: *v })).collect();
        named.sort_by_key(|s| s.verse);
        for one in named.chunk_by_mut(|a, b| a.verse == b.verse) {
            if one.len() > 1 {
                if let Some(words) = text(chapter, one[0].verse) {
                    one.sort_by_key(|s| place_in(&words, &s.place.name));
                }
            }
            for s in one.iter() {
                if !out.last().is_some_and(|l| same(l.place, s.place)) {
                    out.push(s.clone());
                }
            }
        }
    }
    out
}

/// The number of each ticked stop (None: not ticked). The same place twice
/// running is one stop still.
pub fn numbers(stops: &[Stop], on: impl Fn(usize) -> bool) -> Vec<Option<usize>> {
    let (mut n, mut last) = (0, None::<usize>);
    (0..stops.len())
        .map(|i| {
            if !on(i) {
                return None;
            }
            if !last.is_some_and(|l| same(stops[l].place, stops[i].place)) {
                n += 1;
            }
            last = Some(i);
            Some(n)
        })
        .collect()
}

/// Places the King James or the World English Bible calls by another name
/// altogether ("the south" for the Negeb), to find them in the verse.
const ALSO: &[(&str, &str)] = &[
    ("lod", "lydda"),
    ("negeb", "south"),
    ("cush", "ethiopia"),
    ("cush", "ethiopian"),
    ("cush", "ethiopians"),
    ("euphrates", "river"),
    ("arabah", "plain"),
    ("arabah", "plains"),
    ("shephelah", "vale"),
    ("shephelah", "valley"),
    ("shephelah", "low plains"),
    ("shephelah", "low country"),
    ("shephelah", "lowland"),
    ("shephelah", "plain"),
    ("nile", "river"),
    ("nile", "rivers"),
    ("media", "medes"),
    ("tyre", "tyrus"),
    ("rome", "roman"),
    ("rome", "romans"),
    ("memphis", "noph"),
    ("memphis", "moph"),
    ("sidon", "zidon"),
    ("sidon", "zidonians"),
    ("greece", "javan"),
    ("greece", "grecia"),
    ("hor mount", "mount hor"),
    ("ai", "hai"),
    ("ai", "aiath"),
    ("assyria", "asshur"),
    ("babylon", "babel"),
    ("babylon", "shinar"),
    ("caphtor", "cretes"),
    ("caphtor", "cretans"),
    ("cyprus", "chittim"),
    ("cyprus", "kittim"),
    ("kanah", "cana"),
    ("thebes", "no"),
    ("gaza", "azzah"),
    ("libya", "lubims"),
    ("libya", "lubim"),
    ("libya", "phut"),
    ("judea", "judah"),
    ("judea", "jews"),
    ("salt valley", "valley of salt"),
    ("sinai", "horeb"),
    ("fountain gate", "gate of the fountain"),
    ("socoh", "shochoh"),
    ("dan", "danites"),
    ("gath", "gittites"),
    ("gath", "gittite"),
    ("chaldea", "chaldeans"),
    ("ammon", "rabbah"),
    ("three taverns", "the three taverns"),
];

pub struct Journey {
    ctx: Rc<Ctx>,
    root: adw::ToolbarView,
    title: adw::WindowTitle,
    split: gtk::Box,
    side: gtk::Box,
    map: Rc<MapView>,
    from: gtk::DropDown,
    to: gtk::DropDown,
    count: gtk::Label,
    all: gtk::Button,
    clear: gtk::Button,
    list: gtk::ListBox,
    place: gtk::Label,
    verse: gtk::Button,
    text: gtk::Label,
    prev: gtk::Button,
    next: gtk::Button,
    book: RefCell<String>,
    stops: RefCell<Vec<Stop>>,
    ticked: RefCell<BTreeSet<(u16, u16, String)>>,
    /// the stop picked, whose verse shows under the map
    at: Cell<usize>,
    /// filling the menus or the list, which isn't you choosing
    filling: Cell<bool>,
    me: RefCell<Weak<Journey>>,
}

impl Journey {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<Journey> {
        let from = gtk::DropDown::from_strings(&[]);
        from.set_tooltip_text(Some(&t("From this chapter")));
        let to = gtk::DropDown::from_strings(&[]);
        to.set_tooltip_text(Some(&t("To this chapter")));
        let range = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        range.append(&from);
        range.append(&gtk::Label::new(Some(&t("to"))));
        range.append(&to);
        let hint = gtk::Label::builder().label(t("Tick the stops of a journey to join them in the order the text names them. The lines aren’t roads.")).wrap(true).xalign(0.0).max_width_chars(1).hexpand(true).css_classes(["dim-label", "caption"]).build();
        let count = gtk::Label::builder().xalign(0.0).hexpand(true).css_classes(["heading"]).build();
        count.set_widget_name("journey-count");
        let clear = gtk::Button::with_label(&t("Clear"));
        clear.set_tooltip_text(Some(&t("Untick all the stops")));
        clear.add_css_class("flat");
        let all = gtk::Button::with_label(&t("Select All"));
        all.set_tooltip_text(Some(&t("Join every place listed, in the text's order")));
        all.add_css_class("flat");
        all.set_widget_name("journey-all");
        count.set_wrap(true);
        let counted = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        counted.set_size_request(-1, 36);
        counted.append(&count);
        counted.append(&all);
        counted.append(&clear);
        let head = gtk::Box::new(gtk::Orientation::Vertical, 8);
        head.set_margin_top(8);
        head.set_margin_start(14);
        head.set_margin_end(14);
        head.append(&range);
        head.append(&hint);
        head.append(&counted);
        let list = gtk::ListBox::new();
        list.set_widget_name("journey-stops");
        list.add_css_class("navigation-sidebar");
        list.update_property(&[gtk::accessible::Property::Label(&t("Places, in the order the text names them"))]);
        let side = gtk::Box::new(gtk::Orientation::Vertical, 6);
        side.set_size_request(330, -1);
        side.set_hexpand(false);
        side.append(&head);
        side.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        side.append(&gtk::ScrolledWindow::builder().child(&list).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build());

        // the verse, under the map and never over a place
        let place = gtk::Label::builder().xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["heading"]).build();
        place.set_widget_name("journey-place");
        let verse = gtk::Button::with_label("");
        verse.set_widget_name("journey-verse");
        verse.add_css_class("flat");
        let gap = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        gap.set_hexpand(true);
        let prev = gtk::Button::with_label(&t("Previous"));
        prev.set_tooltip_text(Some(&t("The stop before")));
        let next = gtk::Button::with_label(&t("Next"));
        next.set_tooltip_text(Some(&t("The stop after")));
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        top.append(&place);
        top.append(&verse);
        top.append(&gap);
        top.append(&prev);
        top.append(&next);
        let text = gtk::Label::builder().xalign(0.0).yalign(0.0).wrap(true).css_classes(["scripture-snippet", "journey-text"]).build();
        // as tall for a short verse as for a long one: the map stays put
        let words = gtk::ScrolledWindow::builder().child(&text).hscrollbar_policy(gtk::PolicyType::Never).height_request(84).build();
        let card = gtk::Box::new(gtk::Orientation::Vertical, 6);
        for m in [gtk::Box::set_margin_start, gtk::Box::set_margin_end, gtk::Box::set_margin_top, gtk::Box::set_margin_bottom] {
            m(&card, 14);
        }
        card.append(&top);
        card.append(&words);

        let split = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        let (root, hb) = page(ctx, "Places in Order", "", &split);
        let title = adw::WindowTitle::new(&t("Places in Order"), "");
        hb.set_title_widget(Some(&title));
        let back = gtk::Button::from_icon_name("go-previous-symbolic");
        back.set_tooltip_text(Some(&t("Back to the Bible")));
        let c = ctx.clone();
        back.connect_clicked(move |_| c.go("bible"));
        hb.pack_start(&back);

        let j = Rc::new_cyclic(|me: &Weak<Journey>| {
            let w = me.clone();
            let (map, frame) = MapView::alone(ctx, move |pin| {
                if let Some(j) = w.upgrade() {
                    j.pin_picked(pin);
                }
            });
            frame.set_hexpand(true);
            let left = gtk::Box::new(gtk::Orientation::Vertical, 0);
            left.append(&frame);
            left.append(&card);
            left.append(&gtk::Label::builder().label(bible_core::places::CREDIT).wrap(true).xalign(0.0).margin_start(14).margin_end(14).margin_bottom(8).css_classes(["dim-label", "caption"]).build());
            split.append(&left);
            split.append(&gtk::Separator::new(gtk::Orientation::Vertical));
            split.append(&side);
            Journey {
                ctx: ctx.clone(),
                root,
                title,
                split,
                side,
                map,
                from,
                to,
                count,
                all,
                clear,
                list,
                place,
                verse,
                text,
                prev,
                next,
                book: RefCell::default(),
                stops: RefCell::default(),
                ticked: RefCell::default(),
                at: Cell::new(0),
                filling: Cell::new(false),
                me: RefCell::new(me.clone()),
            }
        });
        for (dd, first) in [(&j.from, true), (&j.to, false)] {
            let w = Rc::downgrade(&j);
            dd.connect_selected_notify(move |_| {
                if let Some(j) = w.upgrade().filter(|j| !j.filling.get()) {
                    j.range_changed(first);
                }
            });
        }
        let w = Rc::downgrade(&j);
        j.clear.connect_clicked(move |_| {
            if let Some(j) = w.upgrade() {
                j.tick_all(false);
            }
        });
        let w = Rc::downgrade(&j);
        j.all.connect_clicked(move |_| {
            if let Some(j) = w.upgrade() {
                j.tick_all(true);
            }
        });
        let w = Rc::downgrade(&j);
        j.list.connect_row_selected(move |_, row| {
            if let (Some(j), Some(row)) = (w.upgrade().filter(|j| !j.filling.get()), row) {
                j.pick(row.index() as usize);
            }
        });
        for (b, step) in [(&j.prev, -1), (&j.next, 1)] {
            let w = Rc::downgrade(&j);
            b.connect_clicked(move |_| {
                if let Some(j) = w.upgrade() {
                    // past the last one, the first again
                    if let Some(i) = j.beside(step).or_else(|| j.first().filter(|_| step > 0)) {
                        j.list.select_row(j.list.row_at_index(i as i32).as_ref());
                        j.pick(i);
                    }
                }
            });
        }
        let w = Rc::downgrade(&j);
        j.verse.connect_clicked(move |_| {
            let Some(j) = w.upgrade() else { return };
            let to = j.stops.borrow().get(j.at.get()).map(|s| Ref::new(&j.book.borrow(), s.chapter, s.verse));
            if let Some(r) = to {
                j.ctx.open_ref(&r);
            }
        });
        let w = Rc::downgrade(&j);
        ctx.set_open_journey(move |book, chapter| {
            if let Some(j) = w.upgrade() {
                j.open(book, chapter);
            }
        });
        j
    }

    /// The places of one chapter to begin with; more by the two menus. Back
    /// in the same chapters, what was ticked still is.
    pub fn open(&self, book: &str, chapter: u16) {
        let (a, b) = self.range();
        if *self.book.borrow() == book && (a..=b).contains(&chapter) {
            return;
        }
        let Some(info) = v11n::kjv().book(book) else { return };
        let chapter = chapter.clamp(1, info.chapters());
        let mut range = (chapter, chapter);
        if *self.book.borrow() != book {
            *self.book.borrow_mut() = book.to_string();
            // the journey you left in this book, last time or last week
            let kept = self.ctx.config.borrow().journeys.get(book).cloned().unwrap_or_default();
            *self.ticked.borrow_mut() = kept.stops.iter().filter_map(|k| read_key(k)).collect();
            if (kept.from..=kept.to).contains(&chapter) && kept.to <= info.chapters() {
                range = (kept.from, kept.to);
            }
        }
        self.filling.set(true);
        let names: Vec<String> = (1..=info.chapters()).map(|c| Ref::new(book, c, 0).to_string()).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        for (dd, c) in [(&self.from, range.0), (&self.to, range.1)] {
            dd.set_model(Some(&gtk::StringList::new(&names)));
            dd.set_selected(c as u32 - 1);
        }
        self.filling.set(false);
        self.load();
    }

    /// The chapters chosen, the first and the last (0, 0: none yet).
    fn range(&self) -> (u16, u16) {
        let n = |d: &gtk::DropDown| u16::try_from(d.selected()).map_or(0, |i| i.saturating_add(1));
        (n(&self.from), n(&self.to))
    }

    /// The last chapter is never before the first.
    fn range_changed(&self, first: bool) {
        let (a, b) = (self.from.selected(), self.to.selected());
        if a > b {
            self.filling.set(true);
            if first {
                self.to.set_selected(a);
            } else {
                self.from.set_selected(b);
            }
            self.filling.set(false);
        }
        self.load();
    }

    fn words(&self, chapter: u16, verse: u16) -> Option<String> {
        self.ctx.bible()?.verse_plain(&self.book.borrow(), chapter, verse).map(|t| t.trim().to_string())
    }

    fn load(&self) {
        let (a, b) = self.range();
        let book = self.book.borrow().clone();
        let found = stops(&book, a, b, |c, v| self.words(c, v));
        *self.stops.borrow_mut() = found;
        self.at.set(0);
        let name = Ref::new(&book, a, 0).to_string();
        self.title.set_subtitle(&if a == b { name } else { format!("{name}–{b}") });
        self.fill();
        self.show_stop(true);
        self.save();
    }

    /// The chapters and the ticks, for when you come back to this book.
    fn save(&self) {
        let (from, to) = self.range();
        let kept = Kept { from, to, stops: self.ticked.borrow().iter().map(|(c, v, name)| format!("{c}:{v} {name}")).collect() };
        let book = self.book.borrow().clone();
        let mut c = self.ctx.config.borrow_mut();
        // (nothing ticked isn't worth remembering)
        let had = if kept.stops.is_empty() { c.journeys.remove(&book) } else { c.journeys.insert(book, kept.clone()) };
        let changed = had != Some(kept.clone()) && !(had.is_none() && kept.stops.is_empty());
        drop(c);
        if changed {
            self.ctx.save_config();
        }
    }

    /// Every stop listed ticked, or none, with the way back to how it was.
    fn tick_all(&self, on: bool) {
        let had = self.ticked.borrow().clone();
        let shown: BTreeSet<_> = self.stops.borrow().iter().map(Stop::key).collect();
        if on {
            self.ticked.borrow_mut().extend(shown);
        } else {
            self.ticked.borrow_mut().retain(|k| !shown.contains(k));
        }
        // from its beginning
        self.at.set(0);
        self.fill();
        self.save();
        let (w, book) = (self.me.borrow().clone(), self.book.borrow().clone());
        self.ctx.toast_action(&if on { t("All the places joined") } else { t("Stops cleared") }, &t("Undo"), move || {
            if let Some(j) = w.upgrade().filter(|j| *j.book.borrow() == book) {
                *j.ticked.borrow_mut() = had.clone();
                j.fill();
                j.save();
            }
        });
    }

    fn is_on(&self, i: usize) -> bool {
        self.stops.borrow().get(i).is_some_and(|s| self.ticked.borrow().contains(&s.key()))
    }

    /// The rows, each a tick, its number, the place and its verse.
    fn fill(&self) {
        self.filling.set(true);
        while let Some(c) = self.list.first_child() {
            self.list.remove(&c);
        }
        let stops = self.stops.borrow().clone();
        for (i, s) in stops.iter().enumerate() {
            let at = format!("{}:{}", s.chapter, s.verse);
            let tick = gtk::CheckButton::builder().active(self.is_on(i)).valign(gtk::Align::Center).build();
            tick.set_tooltip_text(Some(&format!("{} {}, {at}", t("Join"), s.place.name)));
            tick.update_property(&[gtk::accessible::Property::Label(&format!("{} {}, {at}", t("Join"), s.place.name))]);
            let (w, key) = (self.me.borrow().clone(), s.key());
            tick.connect_toggled(move |b| {
                let Some(j) = w.upgrade().filter(|j| !j.filling.get()) else { return };
                if b.is_active() {
                    j.ticked.borrow_mut().insert(key.clone());
                } else {
                    j.ticked.borrow_mut().remove(&key);
                }
                j.list.select_row(j.list.row_at_index(i as i32).as_ref());
                j.at.set(i);
                j.show_stop(false);
                j.save();
            });
            let number = gtk::Label::builder().xalign(1.0).width_chars(2).css_classes(["dim-label", "numeric"]).build();
            number.set_widget_name("stop-number");
            let name = gtk::Label::builder().label(&s.place.name).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).build();
            let names = gtk::Box::new(gtk::Orientation::Vertical, 0);
            names.set_hexpand(true);
            names.set_valign(gtk::Align::Center);
            names.append(&name);
            if !s.place.brief.is_empty() {
                let brief = gtk::Label::builder().label(&s.place.brief).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).max_width_chars(1).hexpand(true).css_classes(["dim-label", "caption"]).build();
                brief.set_tooltip_text(Some(&s.place.brief));
                names.append(&brief);
            }
            let verse = gtk::Label::builder().label(&at).css_classes(["dim-label", "numeric"]).build();
            let b = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            b.append(&tick);
            b.append(&number);
            b.append(&names);
            b.append(&verse);
            let row = gtk::ListBoxRow::builder().child(&b).build();
            row.update_property(&[gtk::accessible::Property::Label(&format!("{}, {at}. {}", s.place.name, s.place.brief))]);
            self.list.append(&row);
        }
        if stops.is_empty() {
            let none = gtk::Label::builder().label(t("These chapters name no places.")).wrap(true).margin_top(12).margin_bottom(12).css_classes(["dim-label"]).build();
            self.list.append(&gtk::ListBoxRow::builder().child(&none).selectable(false).activatable(false).build());
        } else {
            self.list.select_row(self.list.row_at_index(self.at.get() as i32).as_ref());
        }
        self.filling.set(false);
        self.show_stop(false);
    }

    fn pick(&self, i: usize) {
        self.at.set(i);
        self.show_stop(false);
    }

    /// The stop one before or after the one picked: of the ticked ones, or of
    /// them all while none is.
    fn beside(&self, step: i32) -> Option<usize> {
        let n = self.stops.borrow().len();
        let any = (0..n).any(|i| self.is_on(i));
        let at = self.at.get();
        let ok = |i: &usize| !any || self.is_on(*i);
        if step < 0 {
            (0..at).rev().find(ok)
        } else {
            (at + 1..n).find(ok)
        }
    }

    /// The first stop (of the ticked ones, if any is), unless you're on it.
    fn first(&self) -> Option<usize> {
        let n = self.stops.borrow().len();
        let any = (0..n).any(|i| self.is_on(i));
        (0..n).find(|i| !any || self.is_on(*i)).filter(|i| *i != self.at.get())
    }

    /// The next stop at a place clicked on the map, from the one picked on.
    fn pin_picked(&self, pin: usize) {
        let (_, of) = self.pins();
        let n = of.len();
        let at = self.at.get();
        let there: Vec<usize> = (1..=n).map(|d| (at + d) % n).filter(|i| of[*i] == pin).collect();
        // one of the journey's stops, if it's one
        if let Some(i) = there.iter().find(|i| self.is_on(**i)).or_else(|| there.first()).copied() {
            self.list.select_row(self.list.row_at_index(i as i32).as_ref());
            self.pick(i);
        }
    }

    /// Each place once, and which of them every stop is at.
    fn pins(&self) -> (Vec<&'static Place>, Vec<usize>) {
        let mut pins: Vec<&'static Place> = vec![];
        let of = self.stops.borrow().iter().map(|s| pins.iter().position(|p| same(p, s.place)).unwrap_or_else(|| {
            pins.push(s.place);
            pins.len() - 1
        })).collect();
        (pins, of)
    }

    /// The numbers, the map and the verse, as things stand.
    fn show_stop(&self, fit: bool) {
        let stops = self.stops.borrow().clone();
        let num = numbers(&stops, |i| self.is_on(i));
        let places = self.pins().0.len();
        let joined = num.iter().flatten().max().copied().unwrap_or(0);
        self.count.set_text(&match (joined, stops.len()) {
            (0, 1) => t("1 place named"),
            (0, n) if n == places => format!("{n} {}", t("places named")),
            (0, n) => format!("{places} {}, {n} {}", t("places"), t("times named")),
            (1, _) => t("1 stop: tick the next"),
            (n, _) => format!("{n} {}", t("stops joined")),
        });
        self.clear.set_visible(joined > 0);
        self.all.set_visible(stops.len() > 1 && (0..stops.len()).any(|i| !self.is_on(i)));
        for (i, n) in num.iter().enumerate() {
            let Some(row) = self.list.row_at_index(i as i32) else { continue };
            let mut c = row.child().and_then(|b| b.first_child());
            while let Some(w) = c {
                if w.widget_name() == "stop-number" {
                    if let Some(l) = w.downcast_ref::<gtk::Label>() {
                        l.set_text(&n.map(|n| n.to_string()).unwrap_or_default());
                    }
                }
                c = w.next_sibling();
            }
        }
        let (pins, of) = self.pins();
        let at = self.at.get();
        let mut route = Route { numbers: vec![vec![]; pins.len()], legs: vec![], picked: of.get(at).copied() };
        let mut last: Option<(usize, usize)> = None;
        for (i, n) in num.iter().enumerate() {
            let Some(n) = *n else { continue };
            if !route.numbers[of[i]].contains(&n) {
                route.numbers[of[i]].push(n);
            }
            if let Some((l, _)) = last.filter(|(_, m)| *m != n) {
                route.legs.push((of[l], of[i], i == at));
            }
            last = Some((i, n));
        }
        // the one picked is drawn over the others
        route.legs.sort_by_key(|l| l.2);
        self.map.set_route(&pins, route, fit);
        if let Some(p) = of.get(at) {
            self.map.bring_in(*p);
        }
        match stops.get(at) {
            Some(s) => {
                self.place.set_text(&match num[at] {
                    Some(n) => format!("{n}. {}", s.place.name),
                    None => s.place.name.clone(),
                });
                let r = Ref::new(&self.book.borrow(), s.chapter, s.verse);
                self.verse.set_label(&r.to_string());
                self.verse.set_tooltip_text(Some(&format!("{} {r}", t("Read"))));
                self.verse.set_visible(true);
                self.text.set_text(&self.words(s.chapter, s.verse).unwrap_or_default());
            }
            None => {
                self.place.set_text(&t("These chapters name no places."));
                self.verse.set_visible(false);
                self.text.set_text("");
            }
        }
        self.prev.set_sensitive(self.beside(-1).is_some());
        // ticking the stops in order leaves you on the last: from there it
        // goes back to the first, rather than nowhere
        let more = self.beside(1).is_some();
        self.next.set_sensitive(more || self.first().is_some());
        self.next.set_label(&if more || self.first().is_none() { t("Next") } else { t("First Stop") });
        self.next.set_tooltip_text(Some(&if more { t("The stop after") } else { t("Back to where it begins") }));
    }
}

impl Section for Journey {
    fn id(&self) -> &'static str {
        "journey"
    }
    fn title(&self) -> &'static str {
        "Places in Order"
    }
    fn icon(&self) -> &'static str {
        "mark-location-symbolic"
    }
    fn widget(&self) -> gtk::Widget {
        self.root.clone().upcast()
    }
    fn in_sidebar(&self) -> bool {
        false
    }
    fn shown(&self) {
        // the verse in the Bible you read now
        self.show_stop(false);
    }
    fn set_narrow(&self, on: bool) {
        self.split.set_orientation(if on { gtk::Orientation::Vertical } else { gtk::Orientation::Horizontal });
        self.side.set_size_request(if on { -1 } else { 330 }, if on { 220 } else { -1 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{ctx_with_books, descendants, find_named, gtk_test, pump};

    #[test]
    fn places_come_in_the_order_the_text_names_them() {
        let all = stops("Acts", 13, 14, |_, _| None);
        assert!(all.len() > 10);
        assert!(all.windows(2).all(|p| (p[0].chapter, p[0].verse) <= (p[1].chapter, p[1].verse) && !same(p[0].place, p[1].place)));
        assert_eq!(all.first().map(|s| (s.chapter, s.verse)), Some((13, 1)));
        // within a verse, the words decide
        let two = all.iter().find(|a| all.iter().any(|b| b.verse == a.verse && b.chapter == a.chapter && !same(a.place, b.place))).unwrap().clone();
        let names: Vec<String> = all.iter().filter(|s| (s.chapter, s.verse) == (two.chapter, two.verse)).map(|s| s.place.name.clone()).collect();
        let back: Vec<String> = names.iter().rev().cloned().collect();
        let turned = stops("Acts", two.chapter, two.chapter, |_, v| (v == two.verse).then(|| back.join(" ")));
        let seen: Vec<String> = turned.iter().filter(|s| s.verse == two.verse).map(|s| s.place.name.clone()).collect();
        assert_eq!(seen, back);
    }

    #[test]
    fn a_name_the_bible_spells_another_way_keeps_its_place() {
        let v = "from Sidon, as thou comest to Gerar, unto Gaza; as thou goest, unto Sodom, and Gomorrah, and Admah, and Zeboim, even unto Lasha.";
        assert!(place_in(v, "Admah") < place_in(v, "Zeboiim") && place_in(v, "Zeboiim") < place_in(v, "Lasha"));
        assert_eq!(place_in("Naboth the Jezreelite had a vineyard, which was in Jezreel", "Jezreel"), 51, "not inside another word");
        assert_eq!(place_in(v, "Damascus"), usize::MAX);
        let order = |v: &str, names: &[&str]| names.windows(2).all(|n| place_in(v, n[0]) < place_in(v, n[1]) && place_in(v, n[1]) < v.len());
        assert!(order("And all that dwelt at Lydda and Saron saw him, and turned to the Lord.", &["Lod", "Sharon"]));
        assert!(order("they came to meet us as far as Appii forum, and The three taverns", &["Forum of Appius", "Three Taverns"]));
        assert!(order("And Jacob went out from Beer-sheba, and went toward Haran.", &["Beersheba", "Haran"]));
        assert!(order("And Abram went up out of Egypt, he, and his wife, into the south.", &["Egypt", "Negeb"]));
        let ctx = ctx_with_books();
        let Some(m) = ctx.lib().get("engKJV2006eb") else { return };
        let got: Vec<String> = stops("Gen", 10, 10, |_, v| m.verse_plain("Gen", 10, v)).into_iter().filter(|s| s.verse == 19).map(|s| s.place.name.clone()).collect();
        // (Canaan too, but verse 18 ended there: the same stop)
        assert_eq!(got, ["Sidon", "Gerar", "Gaza", "Sodom", "Gomorrah", "Admah", "Zeboiim", "Lasha"]);
    }

    #[test]
    fn the_same_place_twice_running_is_one_stop() {
        let all = stops("Acts", 13, 14, |_, _| None);
        let a = all[0].clone();
        let b = all.iter().find(|s| !same(s.place, a.place)).unwrap().clone();
        let path = vec![a.clone(), b.clone(), a.clone(), b, a];
        assert_eq!(numbers(&path, |_| true), [Some(1), Some(2), Some(3), Some(4), Some(5)]);
        // the ones between aren't ticked: it's the same stop still
        assert_eq!(numbers(&path, |i| i % 2 == 0), [Some(1), None, Some(1), None, Some(1)]);
    }

    #[test]
    fn ticking_joins_the_stops_and_next_goes_along_them() {
        gtk_test(|| {
            let ctx = ctx_with_books();
            let j = Journey::new(&ctx);
            let win = crate::testutil::in_window(&j.root);
            j.open("Acts", 13);
            assert_eq!((j.from.selected(), j.to.selected()), (12, 12));
            j.to.set_selected(13);
            pump();
            let n = j.stops.borrow().len();
            assert!(n > 10 && j.count.text().ends_with(&format!(" places, {n} times named")), "{}", j.count.text());
            assert_eq!(j.title.subtitle(), "Acts 13–14");
            assert!(!j.clear.is_visible(), "nothing is joined till you say so");
            let ticks: Vec<gtk::CheckButton> = descendants(j.list.upcast_ref()).into_iter().filter_map(|w| w.downcast().ok()).collect();
            for i in [1, 3, 5] {
                ticks[i].set_active(true);
            }
            assert_eq!(j.count.text(), "3 stops joined");
            // the last: the owner found Next "always grayed out" there
            assert!(j.place.text().starts_with("3. ") && j.next.is_sensitive());
            assert_eq!(j.next.label().as_deref(), Some("First Stop"));
            j.next.emit_clicked();
            assert_eq!((j.at.get(), j.next.label().as_deref()), (1, Some("Next")));
            j.next.emit_clicked();
            j.next.emit_clicked();
            assert_eq!(j.at.get(), 5);
            j.prev.emit_clicked();
            assert_eq!(j.at.get(), 3);
            // a tick and a number for each row, read out with its place
            assert_eq!(find_named(j.list.row_at_index(3).unwrap().upcast_ref(), "stop-number").and_downcast::<gtk::Label>().unwrap().text(), "2");
            // chapter 13 alone: what's ticked there stays
            j.to.set_selected(12);
            pump();
            assert!(j.stops.borrow().len() < n && j.count.text().ends_with("joined"), "{}", j.count.text());
            // another day, a new window: as you left it
            let again = Journey::new(&ctx);
            again.open("Acts", 13);
            assert_eq!(again.count.text(), j.count.text());
            assert!(!ctx.config.borrow().journeys["Acts"].stops.is_empty());
            // all of them at once, and back to those you'd ticked
            again.all.emit_clicked();
            let shown = again.stops.borrow().len();
            assert_eq!(again.count.text(), format!("{shown} stops joined"));
            assert!(!again.all.is_visible() && again.clear.is_visible());
            assert!(again.place.text().starts_with("1. ") && again.next.label().as_deref() == Some("Next"));
            assert!(descendants(again.list.upcast_ref()).into_iter().filter_map(|w| w.downcast::<gtk::CheckButton>().ok()).all(|t| t.is_active()));
            // cleared, it can be undone (the message's button), and is forgotten
            again.clear.emit_clicked();
            assert!(again.all.is_visible());
            assert!(!again.clear.is_visible() && !ctx.config.borrow().journeys.contains_key("Acts"));
            // the first chapter past the last takes it along
            j.from.set_selected(20);
            assert_eq!(j.to.selected(), 20);
            assert!(!j.clear.is_visible());
            // chapters without a place say so
            j.open("Ps", 23);
            assert!(crate::testutil::has_text(j.list.upcast_ref(), "These chapters name no places."));
            assert!(!j.verse.is_visible() && !j.next.is_sensitive() && !j.prev.is_sensitive());
            win.close();
        });
    }

    #[test]
    fn a_click_on_the_map_picks_its_stop_and_the_verse_opens() {
        gtk_test(|| {
            let ctx = ctx_with_books();
            let went = Rc::new(RefCell::new(String::new()));
            let g = went.clone();
            ctx.set_open_ref(move |r| *g.borrow_mut() = r.to_string());
            let j = Journey::new(&ctx);
            let win = crate::testutil::in_window(&j.root);
            j.open("Acts", 13);
            pump();
            let (_, of) = j.pins();
            j.pin_picked(of[4]);
            assert_eq!(of[j.at.get()], of[4]);
            assert_eq!(j.list.selected_row().map(|r| r.index() as usize), Some(j.at.get()));
            j.verse.emit_clicked();
            assert_eq!(*went.borrow(), j.verse.label().unwrap().to_string());
            win.close();
        });
    }
}
