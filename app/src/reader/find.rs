//! Find in the chapter: a box in the bar at the bottom, without leaving the
//! page. It marks the words in the text, goes from one verse to the next, and
//! widens to the whole Bible.

use super::*;

pub struct Find {
    pub root: gtk::Box,
    entry: gtk::SearchEntry,
    said: gtk::Label,
    prev: gtk::Button,
    next: gtk::Button,
    wider: gtk::Button,
    /// the verses here that have it, and the whole Bible's once they're counted
    here: RefCell<Vec<u16>>,
    all: RefCell<Vec<Ref>>,
    /// the words, and the Bible, that `all` was counted for
    counted: RefCell<(String, String)>,
    whole: Cell<bool>,
    /// a search for words that have since changed is dropped
    turn: Cell<u64>,
}

impl Find {
    pub fn new() -> Find {
        let root = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        root.set_widget_name("find-bar");
        root.set_visible(false);
        let entry = gtk::SearchEntry::builder().placeholder_text(crate::i18n::t("Find in this chapter")).width_request(210).search_delay(120).build();
        entry.set_widget_name("find-entry");
        let said = gtk::Label::builder().css_classes(["caption", "numeric"]).margin_start(4).build();
        let round = |icon: &str, tip: &str, id: &str| {
            let b = gtk::Button::builder().icon_name(icon).tooltip_text(crate::i18n::t(tip)).valign(gtk::Align::Center).css_classes(["flat", "circular"]).build();
            b.set_widget_name(id);
            b
        };
        let prev = round("go-up-symbolic", "The one before (Shift+Enter)", "find-prev");
        let next = round("go-down-symbolic", "The next one (Enter)", "find-next");
        let wider = gtk::Button::builder().valign(gtk::Align::Center).css_classes(["caption-heading"]).build();
        wider.set_widget_name("find-wider");
        let close = round("window-close-symbolic", "Close (Esc)", "find-close");
        root.append(&entry);
        root.append(&said);
        root.append(&prev);
        root.append(&next);
        root.append(&wider);
        root.append(&close);
        close.connect_clicked(glib::clone!(#[weak] entry, move |_| entry.emit_stop_search()));
        Find { root, entry, said, prev, next, wider, here: RefCell::default(), all: RefCell::default(), counted: RefCell::default(), whole: Cell::new(false), turn: Cell::new(0) }
    }

    /// Typing goes on where it was, with nothing selected to type over.
    fn back_to_box(&self) {
        self.entry.grab_focus();
        self.entry.set_position(-1);
    }

    fn words(&self) -> String {
        if self.root.is_visible() { self.entry.text().trim().to_lowercase() } else { String::new() }
    }
}

/// Where `words` are in a text, as byte ranges: alike as Search has them,
/// "God's" and "God’s", "Judaea" and "Judæa".
pub fn places_of(text: &str, words: &str) -> Vec<(u32, u32)> {
    let words = bible_sword::fold(words);
    if words.is_empty() {
        return vec![];
    }
    // folded, a letter can be longer or shorter: keep where each came from
    let mut low = String::with_capacity(text.len());
    let mut from: Vec<(u32, u32)> = vec![];
    for (i, c) in text.char_indices() {
        let at = (i as u32, (i + c.len_utf8()) as u32);
        if c.is_whitespace() {
            if low.ends_with(' ') {
                continue;
            }
            low.push(' ');
        } else {
            low.push_str(&bible_sword::fold(c.encode_utf8(&mut [0; 4])));
        }
        from.resize(low.len(), at);
    }
    low.match_indices(&words).map(|(i, m)| (from[i].0, from[i + m.len() - 1].1)).collect()
}

/// "G25" or "h430": an original word's number, which Search looks up too.
fn number(words: &str) -> Option<String> {
    let mut c = words.chars();
    (matches!(c.next(), Some('g' | 'h')) && words.len() > 1 && c.all(|d| d.is_ascii_digit())).then(|| bible_step::plain_strong(&words.to_uppercase()))
}

/// Where a verse is in this Bible, book by book.
fn order(m: &Module, r: &Ref) -> (usize, u16, u16) {
    (m.versification().book_index(&r.book).unwrap_or(usize::MAX), r.chapter, r.verse)
}

impl Reader {
    /// Wires the box up; the bar at the bottom holds it.
    pub(super) fn wire_find(self: &Rc<Self>) {
        let f = &self.find;
        self.ctx.bar().add(&f.root);
        let w = Rc::downgrade(self);
        *self.ctx.find_here.borrow_mut() = Some(Box::new(move || w.upgrade().is_some_and(|r| r.open_find())));
        let on = |g: fn(&Rc<Reader>)| {
            let w = Rc::downgrade(self);
            move || {
                if let Some(r) = w.upgrade() {
                    g(&r);
                }
            }
        };
        let changed = on(|r| r.find_words(true));
        f.entry.connect_search_changed(move |_| changed());
        let next = on(|r| r.find_step(1));
        f.entry.connect_activate(move |_| next());
        let next = on(|r| r.find_step(1));
        f.next.connect_clicked(move |_| next());
        let prev = on(|r| r.find_step(-1));
        f.prev.connect_clicked(move |_| prev());
        let shut = on(|r| r.close_find());
        f.entry.connect_stop_search(move |_| shut());
        let wider = on(|r| {
            r.find.whole.set(!r.find.whole.get());
            r.say_found();
            r.find.entry.grab_focus();
        });
        f.wider.connect_clicked(move |_| wider());
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let back = on(|r| r.find_step(-1));
        keys.connect_key_pressed(move |_, k, _, m| {
            if matches!(k, gdk::Key::Return | gdk::Key::KP_Enter) && m.contains(gdk::ModifierType::SHIFT_MASK) {
                back();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        f.entry.add_controller(keys);
    }

    /// Ctrl+F while reading. False where there's no text to look in.
    pub(super) fn open_find(self: &Rc<Self>) -> bool {
        if self.primary().is_none() || self.state.borrow().chapter == 0 {
            return false;
        }
        self.find.root.set_visible(true);
        self.find.whole.set(false);
        self.ctx.bar().draw(&self.ctx);
        self.find.entry.grab_focus();
        self.find.entry.select_region(0, -1);
        self.find_words(false);
        true
    }

    fn close_find(&self) {
        self.find.root.set_visible(false);
        self.find.turn.set(self.find.turn.get() + 1);
        self.paint_all();
        // back to the verse you're at, or the page
        let row = self.row_for(self.state.borrow().sel);
        if !row.is_some_and(|r| r.grab_focus()) {
            self.focus_text();
        }
    }

    /// The page isn't one with verses any more: the box goes, and takes
    /// nothing with it.
    pub(super) fn leave_find(&self) {
        self.find.root.set_visible(false);
        self.find.turn.set(self.find.turn.get() + 1);
    }

    /// What's being looked for in the text now.
    pub(super) fn find_words_now(&self) -> String {
        self.find.words()
    }

    /// The words changed, or the page did: what's here, then the whole Bible.
    pub(super) fn find_words(self: &Rc<Self>, go: bool) {
        let f = &self.find;
        let turn = f.turn.get() + 1;
        f.turn.set(turn);
        let words = f.words();
        let Some(m) = self.primary().filter(|_| f.root.is_visible()) else { return };
        let (book, chapter) = {
            let st = self.state.borrow();
            (st.book.clone(), st.chapter)
        };
        let strong = number(&words);
        let has = |spans: &[bible_sword::markup::Span]| match &strong {
            Some(n) => spans.iter().any(|s| s.note.is_none() && s.strong.as_deref().is_some_and(|s| bible_step::plain_strong(s) == *n)),
            None => !places_of(&spans.iter().filter(|s| s.note.is_none()).map(|s| s.text.as_str()).collect::<String>(), &words).is_empty(),
        };
        let here: Vec<u16> = if words.is_empty() { vec![] } else { m.chapter(&book, chapter).into_iter().filter(|(_, s)| has(s)).map(|(v, _)| v).collect() };
        // counted for other words, or another Bible: that's no count of this
        let now = (words.clone(), m.name.clone());
        let known = *f.counted.borrow() == now;
        if !known {
            f.all.borrow_mut().clear();
            f.counted.replace(Default::default());
        }
        *f.here.borrow_mut() = here;
        self.paint_all();
        if go && !f.whole.get() {
            // to the first from where you are
            let at = self.state.borrow().sel;
            let to = f.here.borrow().iter().find(|v| **v >= at).or(f.here.borrow().first()).copied();
            if let Some(v) = to {
                self.show_verse(v);
            }
        }
        self.say_found();
        if words.chars().count() < 2 || known {
            return;
        }
        // the whole Bible takes longer: once you've stopped typing
        let w = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            glib::timeout_future(std::time::Duration::from_millis(350)).await;
            if w.upgrade().is_none_or(|r| r.find.turn.get() != turn) {
                return;
            }
            let all = gtk::gio::spawn_blocking(move || {
                // (Search has whole words first: here it's the Bible's order)
                let mut all: Vec<Ref> = m.search(&words, usize::MAX, |_| {}).into_iter().map(|(r, _)| r).collect();
                all.sort_by_key(|r| order(&m, r));
                all.dedup();
                all
            })
            .await
            .unwrap_or_default();
            let Some(r) = w.upgrade().filter(|r| r.find.turn.get() == turn) else { return };
            *r.find.all.borrow_mut() = all;
            r.find.counted.replace(now);
            r.say_found();
        });
    }

    /// Where you are among the whole Bible's.
    fn at_in_all(&self) -> Option<usize> {
        let st = self.state.borrow();
        self.find.all.borrow().iter().position(|r| r.book == st.book && r.chapter == st.chapter && r.verse == st.sel)
    }

    fn say_found(&self) {
        let t = crate::i18n::t;
        let f = &self.find;
        let (here, all, sel) = (f.here.borrow(), f.all.borrow(), self.state.borrow().sel);
        let (name, chapter) = {
            let st = self.state.borrow();
            (Ref::new(&st.book, 1, 0).book_name(), st.chapter)
        };
        let words = f.words();
        let whole = f.whole.get();
        let (at, n) = if whole { (self.at_in_all(), all.len()) } else { (here.iter().position(|v| *v == sel), here.len()) };
        let place = if whole { self.primary().map(|m| self.ctx.short_name(&m.name)).unwrap_or_default() } else { format!("{name} {chapter}") };
        let looking = whole && f.counted.borrow().0.is_empty();
        f.said.set_markup(&if words.is_empty() || (looking && words.chars().count() < 2) {
            String::new()
        } else if looking {
            glib::markup_escape_text(&t("Looking…")).to_string()
        } else if n == 0 && !whole {
            glib::markup_escape_text(&t("Not in this chapter")).to_string()
        } else {
            let of = at.map_or(n.to_string(), |i| format!("{} {} {n}", i + 1, t("of")));
            format!("<b>{of} {}</b> {} {}", t(if n == 1 { "verse" } else { "verses" }), t("in"), glib::markup_escape_text(&place))
        });
        f.prev.set_visible(n > 0);
        f.next.set_visible(n > 0);
        f.wider.set_visible(whole || !all.is_empty());
        f.wider.set_label(&if whole { format!("{} {name} {chapter}", t("Only")) } else { format!("{}: {}", t("Whole Bible"), all.len()) });
        f.said.announce(&f.said.text(), gtk::AccessibleAnnouncementPriority::Low);
    }

    /// The next one, or the one before, going round at the end.
    fn find_step(self: &Rc<Self>, by: i64) {
        let round = |i: i64, n: usize| i.rem_euclid(n as i64) as usize;
        if self.find.whole.get() {
            let to = {
                let all = self.find.all.borrow();
                if all.is_empty() {
                    return;
                }
                let st = self.state.borrow();
                let Some(m) = self.primary() else { return };
                let me = order(&m, &Ref::new(&st.book, st.chapter, st.sel));
                // from where you are, on it or between two
                let i = match all.binary_search_by_key(&me, |r| order(&m, r)) {
                    Ok(i) => i as i64 + by,
                    Err(i) => i as i64 + if by > 0 { 0 } else { -1 },
                };
                all[round(i, all.len())].clone()
            };
            self.ctx.move_to(&to);
            self.find.back_to_box();
            self.say_found();
            return;
        }
        let to = {
            let here = self.find.here.borrow();
            if here.is_empty() {
                return;
            }
            let sel = self.state.borrow().sel;
            let i = match here.binary_search(&sel) {
                Ok(i) => i as i64 + by,
                Err(i) => i as i64 + if by > 0 { 0 } else { -1 },
            };
            here[round(i, here.len())]
        };
        self.show_verse(to);
        self.find.back_to_box();
        self.paint_all();
        self.say_found();
    }

    /// Marks what was found, and the word the pointer rests on, in every
    /// verse's own text.
    pub(super) fn paint_all(&self) {
        let words = self.find.words();
        let had = self.painted.replace(!words.is_empty());
        if words.is_empty() && !had {
            return;
        }
        let sel = self.state.borrow().sel;
        let mut child = self.list.first_child();
        while let Some(c) = child {
            child = c.next_sibling();
            let here = c.widget_name() == sel.to_string();
            for l in scripture_labels(&c) {
                paint(&l, &places_of(&l.text(), &words), here, None);
            }
        }
    }
}

/// The verse texts inside a row: one, or two side by side.
pub(super) fn scripture_labels(w: &gtk::Widget) -> Vec<gtk::Label> {
    let mut out = vec![];
    let mut child = w.first_child();
    while let Some(c) = child {
        child = c.next_sibling();
        match c.downcast_ref::<gtk::Label>() {
            Some(l) if l.has_css_class("scripture") => out.push(l.clone()),
            _ => out.extend(scripture_labels(&c)),
        }
    }
    out
}

/// Colours behind words of a label, over whatever its own markup does.
pub(super) fn paint(l: &gtk::Label, found: &[(u32, u32)], here: bool, pointed: Option<(u32, u32)>) {
    if found.is_empty() && pointed.is_none() {
        if l.attributes().is_some() {
            l.set_attributes(None);
        }
        return;
    }
    let list = gtk::pango::AttrList::new();
    let put = |(a, b): (u32, u32), (r, g, bl): (u16, u16, u16), alpha: u16, ink: bool| {
        let mut c = gtk::pango::AttrColor::new_background(r, g, bl);
        c.set_start_index(a);
        c.set_end_index(b);
        list.insert(c);
        let mut t = gtk::pango::AttrInt::new_background_alpha(alpha);
        t.set_start_index(a);
        t.set_end_index(b);
        list.insert(t);
        if ink {
            // dark words on the yellow, by day and by night
            let mut f = gtk::pango::AttrColor::new_foreground(0x2020, 0x1c1c, 0x1010);
            f.set_start_index(a);
            f.set_end_index(b);
            list.insert(f);
        }
    };
    for &r in found {
        put(r, if here { (0xf0f0, 0xb4b4, 0x2929) } else { (0xf7f7, 0xe0e0, 0x8a8a) }, u16::MAX, true);
    }
    if let Some(r) = pointed {
        put(r, (0x3535, 0x8484, 0xe4e4), 0x4000, false);
    }
    l.set_attributes(Some(&list));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{ctx, find_named, gtk_test, pump};

    fn wait(until: impl Fn() -> bool) {
        let t = std::time::Instant::now();
        while !until() && t.elapsed() < std::time::Duration::from_secs(20) {
            pump();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    #[test]
    fn a_word_is_found_in_any_case_and_where_it_stands() {
        assert_eq!(places_of("The LORD said, Lord", "lord"), [(4, 8), (15, 19)]);
        // lowercase İ is longer than İ: the places are still the text's own
        assert_eq!(places_of("İ moon", "moon"), [("İ ".len() as u32, "İ moon".len() as u32)]);
        assert!(places_of("anything", "").is_empty());
        // alike as Search has them
        assert_eq!(places_of("Judæa, and God’s  own", "judaea"), [(0, "Judæa".len() as u32)]);
        let t = "Judæa, and God’s  own";
        assert_eq!(places_of(t, "God's own"), [(t.find("God").unwrap() as u32, t.len() as u32)]);
        assert_eq!((number("g25").as_deref(), number("g"), number("god")), (Some("G25"), None, None));
    }

    #[test]
    fn find_goes_round_the_chapter_then_the_whole_bible_and_marks_the_words() {
        gtk_test(|| {
            let c = ctx();
            c.config.borrow_mut().bible = "engKJV2006eb".into();
            let r = Reader::new(&c);
            let _w = crate::testutil::in_window(&r.widget());
            r.open(&Ref::new("John", 3, 1));
            pump();
            assert!((c.find_here.borrow().as_ref().unwrap())(), "Ctrl+F opens it here");
            assert!(r.find.root.is_visible());
            r.find.entry.set_text("born");
            r.find_words(true);
            let here = r.find.here.borrow().clone();
            assert_eq!(here, [3, 4, 5, 6, 7, 8]);
            let said = || r.find.said.text().to_string();
            assert_eq!(said(), "1 of 6 verses in John 3");
            assert_eq!(r.state.borrow().sel, 3);
            let marked = |v: u16| scripture_labels(r.row_for(v).unwrap().upcast_ref())[0].attributes().is_some();
            assert!(marked(3) && marked(8) && !marked(9), "the words are marked in the text");
            r.find_step(1);
            assert_eq!((said().as_str(), r.state.borrow().sel), ("2 of 6 verses in John 3", 4));
            r.find_step(-1);
            r.find_step(-1);
            assert_eq!(r.state.borrow().sel, 8, "round from the first to the last");
            // the whole Bible, once it's counted
            wait(|| r.find.wider.is_visible());
            let all = r.find.all.borrow().len();
            assert!(all > 6);
            r.find.wider.emit_clicked();
            assert!(said().contains(&format!("of {all} verses in ")), "{}", said());
            assert_eq!(r.find.wider.label().as_deref(), Some("Only John 3"));
            // every one of them, in the Bible's order, once round
            let list = r.find.all.borrow().clone();
            let m = r.primary().unwrap();
            assert!(list.windows(2).all(|w| order(&m, &w[0]) < order(&m, &w[1])), "in order, none twice");
            assert!(list.iter().any(|r| m.verse_plain(&r.book, r.chapter, r.verse).unwrap().contains("firstborn")), "part of a word too");
            // other words: no count until there is one
            r.find.entry.set_text("born ag");
            r.find_words(true);
            assert_eq!(said(), "Looking…");
            wait(|| !r.find.counted.borrow().0.is_empty());
            assert!(said().contains("verses in"), "{}", said());
            r.find.entry.set_text("born");
            r.find_words(true);
            wait(|| !r.find.counted.borrow().0.is_empty());
            r.find_step(1);
            pump();
            assert_ne!(r.state.borrow().chapter, 3, "on into the next chapter that has it");
            assert!(marked(r.state.borrow().sel), "and marked there");
            r.find.entry.emit_stop_search();
            assert!(!r.find.root.is_visible());
            assert!(!marked(r.state.borrow().sel), "closed, the marks go");
            // and what isn't there says so
            r.open(&Ref::new("John", 3, 1));
            r.open_find();
            r.find.entry.set_text("Goliath");
            r.find_words(true);
            assert_eq!(said(), "Not in this chapter");
            wait(|| r.find.wider.is_visible());
            assert!(r.find.wider.label().unwrap().starts_with("Whole Bible: "));
            assert!(find_named(c.bar().root.upcast_ref(), "find-bar").is_some(), "it's in the bar at the bottom");
            r.open(&Ref::new("John", 0, 0));
            assert!(!r.find.root.is_visible() && !r.open_find(), "an introduction has no verses to look in");
        });
    }
}
