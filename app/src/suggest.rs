//! Suggestions under a search box, as you type: passages first (books and
//! chapters, with how many chapters or verses they have), then words of the
//! open Bible that start with what's typed (with how many verses have them).
//! At most six, and they never take over: Enter searches for what you typed,
//! unless you moved to a suggestion with the arrow keys.

use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// The most suggestions shown at once.
pub const MAX: usize = 6;
/// Words need this many letters before they're suggested (as word search).
pub const WORD_MIN: usize = 3;

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// what the row says ("Colossians", "grace")
    pub label: String,
    /// beside it, dimmed ("4 chapters", "159 verses")
    pub detail: String,
    /// what goes in the box when it's chosen
    pub text: String,
    pub word: bool,
}

fn plural(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {}", crate::i18n::t(one))
    } else {
        format!("{n} {}", crate::i18n::t(many))
    }
}

/// Books whose name or code starts with what's typed, and, once one book is
/// meant, the chapter (or verse) typed after it: "col" → Colossians,
/// Colossians 1; "col 2" → Colossians 2; "col 1:16" → Colossians 1:16.
/// `chs` is (book code, chapter, verses) for every chapter, in order.
pub fn passages(chs: &[(String, u16, u16)], typed: &str) -> Vec<Item> {
    let t = typed.trim().to_lowercase();
    if t.is_empty() {
        return vec![];
    }
    // the book part, and the chapter[:verse] after it, if any
    let (book_part, rest) = match t.rfind(' ') {
        Some(i) if t[i + 1..].starts_with(|c: char| c.is_ascii_digit()) && !t[..i].trim().is_empty() => (t[..i].trim().to_string(), Some(t[i + 1..].to_string())),
        _ => (t.clone(), None),
    };
    let mut books: Vec<(String, String, u16)> = vec![]; // (code, name, chapters)
    for (b, c, _) in chs {
        match books.last_mut() {
            Some(l) if l.0 == *b => l.2 = l.2.max(*c),
            _ => books.push((b.clone(), bible_core::refs::Ref::new(b, 1, 0).book_name(), *c)),
        }
    }
    let matching: Vec<&(String, String, u16)> = books
        .iter()
        .filter(|(code, name, _)| {
            name.to_lowercase().starts_with(&book_part) || code.to_lowercase().starts_with(&book_part) || bible_core::refs::canonical_book(&book_part).is_some_and(|c| c == *code)
        })
        .collect();
    let verses = |code: &str, ch: u16| chs.iter().find(|(b, c, _)| b == code && *c == ch).map(|x| x.2 as usize);
    let mut out = vec![];
    let item = |label: String, detail: String| Item { text: label.clone(), label, detail, word: false };
    match (&rest, matching.as_slice()) {
        (None, [only]) => {
            out.push(item(only.1.clone(), plural(only.2 as usize, "chapter", "chapters")));
            if let Some(n) = verses(&only.0, 1) {
                out.push(item(format!("{} 1", only.1), plural(n, "verse", "verses")));
            }
        }
        (None, many) => {
            for b in many.iter().take(3) {
                out.push(item(b.1.clone(), plural(b.2 as usize, "chapter", "chapters")));
            }
        }
        (Some(r), [b, ..]) => {
            let mut it = r.splitn(2, ':');
            let ch: Option<u16> = it.next().and_then(|c| c.parse().ok());
            let v: Option<usize> = it.next().and_then(|v| v.parse().ok());
            if let Some(n) = ch.and_then(|ch| verses(&b.0, ch).map(|n| (ch, n))) {
                let (ch, n) = n;
                match v {
                    Some(v) if (1..=n).contains(&v) => out.push(item(format!("{} {ch}:{v}", b.1), String::new())),
                    Some(_) => {}
                    None => out.push(item(format!("{} {ch}", b.1), plural(n, "verse", "verses"))),
                }
            }
        }
        _ => {}
    }
    out
}

/// The words of the open Bible starting with what's typed, in the most
/// verses first, from the word index word search uses.
pub fn words(ix: &crate::versemap_data::WordIndex, typed: &str, n: usize) -> Vec<Item> {
    let t = typed.trim().to_lowercase();
    if t.chars().count() < WORD_MIN || !t.chars().all(char::is_alphabetic) {
        return vec![];
    }
    let mut hits: Vec<(&String, usize)> = ix.iter().filter(|(w, _)| w.starts_with(&t)).map(|(w, v)| (w, v.len())).collect();
    hits.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    hits.into_iter().take(n).map(|(w, c)| Item { label: w.clone(), detail: plural(c, "verse", "verses"), text: w.clone(), word: true }).collect()
}

/// Passages first, then words, six at most.
pub fn suggestions(chs: &[(String, u16, u16)], ix: Option<&crate::versemap_data::WordIndex>, typed: &str) -> Vec<Item> {
    let mut out = passages(chs, typed);
    out.truncate(3);
    if let Some(ix) = ix {
        let room = MAX - out.len();
        out.extend(words(ix, typed, room));
    }
    out
}

/// The list under a search box.
pub struct Suggest {
    pub pop: gtk::Popover,
    pub list: gtk::ListBox,
    pub items: RefCell<Vec<Item>>,
    /// the row moved to with the arrow keys; None: Enter searches what's typed
    pub chosen: Cell<Option<usize>>,
    entry: gtk::SearchEntry,
    /// set while the box's text is put there by a choice, not typed
    choosing: Cell<bool>,
    hint: gtk::Label,
}

impl Suggest {
    /// Suggestions under `entry`, from `source` (what's typed → items).
    /// Choosing one puts its text in the box and searches for it, as Enter.
    pub fn attach(entry: &gtk::SearchEntry, source: impl Fn(&str) -> Vec<Item> + 'static) -> Rc<Suggest> {
        let list = gtk::ListBox::new();
        list.set_selection_mode(gtk::SelectionMode::Single);
        list.add_css_class("navigation-sidebar");
        list.set_can_focus(false);
        let hint = gtk::Label::new(None);
        hint.add_css_class("caption");
        hint.add_css_class("dim-label");
        hint.set_xalign(0.0);
        hint.set_margin_start(10);
        hint.set_margin_top(4);
        hint.set_margin_bottom(4);
        let body = gtk::Box::new(gtk::Orientation::Vertical, 2);
        body.append(&list);
        body.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        body.append(&hint);
        body.set_size_request(260, -1);
        let pop = gtk::Popover::new();
        pop.set_child(Some(&body));
        pop.set_parent(entry);
        // taken off before its box goes, or GTK would lose it while showing
        let p = pop.downgrade();
        entry.connect_destroy(move |_| {
            if let Some(p) = p.upgrade().filter(|p| p.parent().is_some()) {
                p.unparent();
            }
        });
        pop.set_position(gtk::PositionType::Bottom);
        pop.set_has_arrow(false);
        // typing goes on in the box: the list never takes the focus
        pop.set_autohide(false);
        pop.set_can_focus(false);
        pop.set_halign(gtk::Align::Start);
        let s = Rc::new(Suggest { pop, list, items: RefCell::default(), chosen: Cell::new(None), entry: entry.clone(), choosing: Cell::new(false), hint });
        {
            let w = Rc::downgrade(&s);
            entry.connect_search_changed(move |e| {
                let Some(s) = w.upgrade() else { return };
                if s.choosing.get() {
                    return;
                }
                let typed = e.text().to_string();
                let items = if typed.trim().chars().count() >= 2 { source(&typed) } else { vec![] };
                s.hint.set_text(&format!("{} “{}”", crate::i18n::t("↑↓ to choose · Enter searches for"), typed.trim()));
                s.show(items);
            });
        }
        {
            let w = Rc::downgrade(&s);
            s.list.connect_row_activated(move |_, row| {
                if let Some(s) = w.upgrade() {
                    s.chosen.set(Some(row.index() as usize));
                    s.take();
                    s.entry.emit_activate();
                }
            });
        }
        // the arrow keys move through the list while you go on typing; Enter
        // on a row moved to puts it in the box first; Escape closes it
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let w = Rc::downgrade(&s);
        keys.connect_key_pressed(move |_, key, _, _| {
            let Some(s) = w.upgrade() else { return glib::Propagation::Proceed };
            let open = s.pop.is_visible() && !s.items.borrow().is_empty();
            match key {
                gtk::gdk::Key::Down | gtk::gdk::Key::Up if open => {
                    let n = s.items.borrow().len();
                    let next = match (s.chosen.get(), key == gtk::gdk::Key::Down) {
                        (None, true) => Some(0),
                        (None, false) => Some(n - 1),
                        (Some(i), true) => Some((i + 1) % n),
                        (Some(0), false) => None,
                        (Some(i), false) => Some(i - 1),
                    };
                    s.choose(next);
                    glib::Propagation::Stop
                }
                gtk::gdk::Key::Return | gtk::gdk::Key::KP_Enter => {
                    if open && s.chosen.get().is_some() {
                        s.take();
                    }
                    s.pop.popdown();
                    glib::Propagation::Proceed
                }
                gtk::gdk::Key::Escape if s.pop.is_visible() => {
                    s.pop.popdown();
                    glib::Propagation::Stop
                }
                _ => glib::Propagation::Proceed,
            }
        });
        entry.add_controller(keys);
        // leaving the box closes the list
        let focus = gtk::EventControllerFocus::new();
        let w = Rc::downgrade(&s);
        focus.connect_leave(move |_| {
            if let Some(s) = w.upgrade() {
                s.pop.popdown();
            }
        });
        entry.add_controller(focus);
        s
    }

    pub fn show(&self, items: Vec<Item>) {
        while let Some(c) = self.list.first_child() {
            self.list.remove(&c);
        }
        self.chosen.set(None);
        for it in &items {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            row.set_margin_top(2);
            row.set_margin_bottom(2);
            let icon = gtk::Image::from_icon_name(if it.word { "format-text-bold-symbolic" } else { "bibleapp-book-symbolic" });
            icon.add_css_class("dim-label");
            row.append(&icon);
            let l = gtk::Label::new(Some(&it.label));
            l.add_css_class("heading");
            l.set_xalign(0.0);
            l.set_hexpand(true);
            l.set_ellipsize(gtk::pango::EllipsizeMode::End);
            row.append(&l);
            let d = gtk::Label::new(Some(&it.detail));
            d.add_css_class("dim-label");
            d.add_css_class("caption");
            row.append(&d);
            let r = gtk::ListBoxRow::new();
            r.set_child(Some(&row));
            r.set_can_focus(false);
            self.list.append(&r);
        }
        let any = !items.is_empty();
        *self.items.borrow_mut() = items;
        if any && self.entry.has_focus() {
            self.pop.popup();
        } else {
            self.pop.popdown();
        }
    }

    pub fn choose(&self, i: Option<usize>) {
        self.chosen.set(i);
        match i.and_then(|i| self.list.row_at_index(i as i32)) {
            Some(r) => self.list.select_row(Some(&r)),
            None => self.list.unselect_all(),
        }
    }

    /// Put the chosen suggestion's text in the box.
    pub fn take(&self) {
        let Some(it) = self.chosen.get().and_then(|i| self.items.borrow().get(i).cloned()) else { return };
        self.choosing.set(true);
        self.entry.set_text(&it.text);
        self.entry.set_position(-1);
        self.choosing.set(false);
        self.chosen.set(None);
        self.pop.popdown();
    }
}

use gtk::glib;

#[cfg(test)]
mod tests {
    use super::*;

    fn chs() -> Vec<(String, u16, u16)> {
        let mut v = vec![];
        for (b, n) in [("Gen", 3u16), ("Col", 4), ("1Cor", 2), ("John", 1)] {
            for c in 1..=n {
                v.push((b.to_string(), c, if b == "Col" && c == 1 { 29 } else { 20 }));
            }
        }
        v
    }

    #[test]
    fn a_book_typed_suggests_it_and_its_first_chapter() {
        let s = passages(&chs(), "col");
        assert_eq!(s.iter().map(|i| (i.label.as_str(), i.detail.as_str())).collect::<Vec<_>>(), [("Colossians", "4 chapters"), ("Colossians 1", "29 verses")]);
        assert!(s.iter().all(|i| !i.word));
        assert_eq!(passages(&chs(), "col 2")[0].label, "Colossians 2");
        assert_eq!(passages(&chs(), "Col 1:16")[0].label, "Colossians 1:16");
        assert!(passages(&chs(), "col 9").is_empty());
        assert!(passages(&chs(), "col 1:40").is_empty());
        assert_eq!(passages(&chs(), "1 co")[0].label, "1 Corinthians");
        assert_eq!(passages(&chs(), "jn 1")[0].label, "John 1");
        assert!(passages(&chs(), "grace").is_empty());
    }

    #[test]
    fn words_come_from_the_bible_with_their_verse_counts() {
        let ix = crate::versemap_data::word_index(
            ["Grace to you, and grace.", "By grace are ye saved", "The grass withereth", "And God said"].into_iter().enumerate().map(|(i, t)| (0, i as u16 + 1, t.to_string())),
        );
        let w = words(&ix, "gra", 6);
        assert_eq!(w.iter().map(|i| (i.label.as_str(), i.detail.as_str())).collect::<Vec<_>>(), [("grace", "2 verses"), ("grass", "1 verse")], "most verses first; twice in a verse counts once");
        assert!(words(&ix, "gr", 6).is_empty(), "three letters first");
        assert!(words(&ix, "zzz", 6).is_empty());
        assert!(w.iter().all(|i| i.word));
    }

    #[test]
    fn passages_come_first_and_six_at_most() {
        let ix = crate::versemap_data::word_index(std::iter::once((0, 1, "cold colt colour colours collar college collection".to_string())));
        let s = suggestions(&chs(), Some(&ix), "col");
        assert_eq!(s.len(), MAX);
        assert_eq!(s[0].label, "Colossians");
        assert!(!s[1].word && s[2].word);
    }

    #[test]
    fn arrows_choose_enter_takes_it_and_a_click_searches() {
        crate::testutil::gtk_test(|| {
            let e = gtk::SearchEntry::new();
            let win = gtk::Window::new();
            win.set_child(Some(&e));
            win.present();
            e.grab_focus();
            let s = Suggest::attach(&e, |t| passages(&chs(), t));
            let searched = Rc::new(RefCell::new(vec![]));
            let got = searched.clone();
            e.connect_activate(move |e| got.borrow_mut().push(e.text().to_string()));
            e.set_text("col");
            s.show(passages(&chs(), "col"));
            assert_eq!(s.items.borrow().len(), 2);
            assert_eq!(s.chosen.get(), None, "nothing chosen: Enter searches what's typed");
            s.choose(Some(1));
            s.take();
            assert_eq!(e.text(), "Colossians 1", "a row moved to goes in the box");
            assert!(!s.pop.is_visible());
            s.show(passages(&chs(), "col 2"));
            s.list.row_at_index(0).unwrap().emit_activate();
            assert_eq!(searched.borrow().last().map(|s| s.as_str()), Some("Colossians 2"), "a click searches at once");
            win.close();
        });
    }
}
