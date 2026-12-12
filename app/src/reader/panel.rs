//! The side panel's sections: Commentary, Notes, Cross-references and Map.
//! Any number can be on at once; they stack, each with a fold arrow, and the
//! panel shows while at least one is on. Four icon switches in the reader's
//! header turn them on and off.

use adw::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

pub(super) struct Item {
    pub name: &'static str,
    pub toggle: gtk::ToggleButton,
    pub section: gtk::Box,
    pub body: gtk::Revealer,
    pub fold: gtk::Button,
    /// beside the title: a count, a short note
    pub note: gtk::Label,
}

pub(super) struct Sections {
    /// the sections, one under another
    pub root: gtk::Box,
    /// the four switches, for the header
    pub switches: gtk::Box,
    pub items: Vec<Item>,
    /// the section last asked for, or last switched on
    last: RefCell<&'static str>,
    changed: RefCell<Vec<Box<dyn Fn()>>>,
    quiet: Cell<bool>,
}

/// One section: its name, title, icon, what its switch's tooltip says, its
/// contents, and anything for the end of its heading (an "open" button).
pub(super) struct Spec {
    pub name: &'static str,
    pub title: &'static str,
    pub icon: &'static str,
    pub what: &'static str,
    pub body: gtk::Widget,
    pub extra: Option<gtk::Widget>,
}

impl Sections {
    pub fn new(specs: Vec<Spec>) -> Rc<Sections> {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let switches = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        switches.set_widget_name("panel-switches");
        let mut items = vec![];
        for s in specs {
            let title = crate::i18n::t(s.title);
            let toggle = gtk::ToggleButton::new();
            toggle.set_icon_name(s.icon);
            toggle.add_css_class("flat");
            // icons only: each names itself, and what it does, on hover
            toggle.set_tooltip_text(Some(&format!("{title}: {}", crate::i18n::t(s.what))));
            toggle.update_property(&[gtk::accessible::Property::Label(&title), gtk::accessible::Property::Description(&crate::i18n::t(s.what))]);
            switches.append(&toggle);
            let fold = gtk::Button::from_icon_name("pan-down-symbolic");
            fold.add_css_class("flat");
            fold.set_tooltip_text(Some(crate::i18n::t("Fold").as_str()));
            let icon = gtk::Image::from_icon_name(s.icon);
            icon.add_css_class("dim-label");
            let label = gtk::Label::new(Some(&title));
            label.add_css_class("heading");
            label.set_xalign(0.0);
            let note = gtk::Label::new(None);
            note.add_css_class("dim-label");
            note.add_css_class("caption");
            note.set_xalign(0.0);
            note.set_hexpand(true);
            note.set_ellipsize(gtk::pango::EllipsizeMode::End);
            let head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            head.set_margin_start(6);
            head.set_margin_end(8);
            head.set_margin_top(4);
            head.set_margin_bottom(4);
            head.append(&fold);
            head.append(&icon);
            head.append(&label);
            head.append(&note);
            if let Some(x) = &s.extra {
                head.append(x);
            }
            let body = gtk::Revealer::builder().child(&s.body).reveal_child(true).transition_type(gtk::RevealerTransitionType::SlideDown).build();
            let section = gtk::Box::new(gtk::Orientation::Vertical, 0);
            section.set_widget_name(s.name);
            section.add_css_class("panel-section");
            section.append(&head);
            section.append(&body);
            section.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
            section.set_visible(false);
            section.set_vexpand(true);
            body.set_vexpand(true);
            root.append(&section);
            items.push(Item { name: s.name, toggle, section, body, fold, note });
        }
        let first = items.first().map(|i| i.name).unwrap_or("");
        let me = Rc::new(Sections { root, switches, items, last: RefCell::new(first), changed: RefCell::default(), quiet: Cell::new(false) });
        for (i, it) in me.items.iter().enumerate() {
            let w = Rc::downgrade(&me);
            it.toggle.connect_active_notify(move |t| {
                let Some(me) = w.upgrade() else { return };
                let it = &me.items[i];
                it.section.set_visible(t.is_active());
                if t.is_active() {
                    *me.last.borrow_mut() = it.name;
                    me.fold(it.name, false);
                }
                me.emit();
            });
            let w = Rc::downgrade(&me);
            it.fold.connect_clicked(move |_| {
                if let Some(me) = w.upgrade() {
                    let it = &me.items[i];
                    me.fold(it.name, it.body.reveals_child());
                }
            });
        }
        me
    }

    fn item(&self, name: &str) -> Option<&Item> {
        self.items.iter().find(|i| i.name == name)
    }

    /// Fold a section to its heading, or open it again. A folded section
    /// gives its room to the others.
    pub fn fold(&self, name: &str, folded: bool) {
        if let Some(it) = self.item(name) {
            it.body.set_reveal_child(!folded);
            it.section.set_vexpand(!folded);
            it.fold.set_icon_name(if folded { "pan-end-symbolic" } else { "pan-down-symbolic" });
            it.fold.set_tooltip_text(Some(crate::i18n::t(if folded { "Open" } else { "Fold" }).as_str()));
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn is_folded(&self, name: &str) -> bool {
        self.item(name).is_some_and(|i| !i.body.reveals_child())
    }

    /// Switch a section on (and open it), as asking for a tab did.
    pub fn set_visible_child_name(&self, name: &str) {
        if let Some(it) = self.item(name) {
            *self.last.borrow_mut() = it.name;
            it.toggle.set_active(true);
            self.fold(name, false);
        }
    }

    /// The section last asked for, while it's on; else the first one on.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn visible_child_name(&self) -> Option<glib::GString> {
        let last = *self.last.borrow();
        if self.is_on(last) {
            return Some(last.into());
        }
        self.items.iter().find(|i| i.toggle.is_active()).map(|i| i.name.into())
    }

    pub fn is_on(&self, name: &str) -> bool {
        self.item(name).is_some_and(|i| i.toggle.is_active())
    }

    pub fn any_on(&self) -> bool {
        self.items.iter().any(|i| i.toggle.is_active())
    }

    /// Everything off (the panel closed), or the last section back on.
    pub fn set_open(&self, open: bool) {
        if open == self.any_on() {
            return;
        }
        if open {
            let last = *self.last.borrow();
            self.set_visible_child_name(last);
        } else {
            self.quiet.set(true);
            for it in &self.items {
                it.toggle.set_active(false);
            }
            self.quiet.set(false);
            self.emit();
        }
    }

    /// In a narrow window: no gap or line before the switches.
    pub fn set_compact(&self, on: bool) {
        if let Some(slot) = self.switches.parent().and_downcast::<gtk::Box>() {
            slot.set_spacing(if on { 0 } else { 6 });
            if let Some(sep) = slot.first_child().filter(|w| w.is::<gtk::Separator>()) {
                sep.set_visible(!on && !self.any_on());
            }
        }
    }

    pub fn note(&self, name: &str, text: &str) {
        if let Some(it) = self.item(name) {
            it.note.set_text(text);
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn toggle(&self, name: &str) -> Option<gtk::ToggleButton> {
        self.item(name).map(|i| i.toggle.clone())
    }

    /// Call `f` when a section is switched on or off.
    pub fn connect_changed(&self, f: impl Fn() + 'static) {
        self.changed.borrow_mut().push(Box::new(f));
    }

    fn emit(&self) {
        if self.quiet.get() {
            return;
        }
        for f in self.changed.borrow().iter() {
            f();
        }
    }
}

use gtk::glib;

// ----- the cross-references of a verse --------------------------------------

/// (book index in Bible order, chapter, verse)
pub(super) type Key = (u8, u16, u16);

/// Every verse's cross-references, both ways, with OpenBible.info's votes:
/// made once, the first time it's asked for.
pub(super) fn links_of(book: &str, chapter: u16, verse: u16) -> Vec<(Key, i32)> {
    static INDEX: std::sync::OnceLock<std::collections::HashMap<Key, Vec<(Key, i32)>>> = std::sync::OnceLock::new();
    let index = INDEX.get_or_init(|| {
        let books = bible_core::plans::books();
        let key = |osis: &str| -> Option<Key> {
            let first = osis.split('-').next()?;
            let mut p = first.split('.');
            let name = p.next()?;
            let b = books.iter().position(|x| *x == name)? as u8;
            Some((b, p.next()?.parse().ok()?, p.next()?.parse().ok()?))
        };
        let mut m: std::collections::HashMap<Key, Vec<(Key, i32)>> = Default::default();
        for (from, to, votes) in bible_core::crossrefs::all() {
            if let (Some(a), Some(b)) = (key(&from), key(&to)) {
                m.entry(a).or_default().push((b, votes));
                m.entry(b).or_default().push((a, votes));
            }
        }
        for v in m.values_mut() {
            // most votes first; each passage once
            v.sort_by(|x, y| y.1.cmp(&x.1).then(x.0.cmp(&y.0)));
            let mut seen = std::collections::HashSet::new();
            v.retain(|(k, _)| seen.insert(*k));
        }
        m
    });
    let books = bible_core::plans::books();
    let Some(b) = books.iter().position(|x| *x == book) else { return vec![] };
    index.get(&(b as u8, chapter, verse)).cloned().unwrap_or_default()
}

/// The colour of a link by how far apart its two verses are in the Bible,
/// on the same scale as the cross-reference drawings' key: red for
/// neighbours, through yellow and green, to violet for opposite ends.
pub(super) fn distance_colour(from_book: usize, to_book: usize) -> (f64, f64, f64) {
    let t = (from_book as f64 - to_book as f64).abs() / 65.0;
    // hue 0 (red) .. 0.75 (violet)
    let h = 0.75 * t.clamp(0.0, 1.0);
    let (s, v) = (0.7, 0.92);
    let i = (h * 6.0).floor();
    let f = h * 6.0 - i;
    let (p, q, u) = (v * (1.0 - s), v * (1.0 - f * s), v * (1.0 - (1.0 - f) * s));
    match i as i32 % 6 {
        0 => (v, u, p),
        1 => (q, v, p),
        2 => (p, v, u),
        3 => (p, q, v),
        4 => (u, p, v),
        _ => (v, p, q),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_verse_s_links_come_both_ways_most_votes_first() {
        let l = links_of("Col", 1, 16);
        assert!(l.len() > 30, "{}", l.len());
        let books = bible_core::plans::books();
        let name = |k: &Key| format!("{}.{}.{}", books[k.0 as usize], k.1, k.2);
        let top: Vec<String> = l.iter().take(3).map(|x| name(&x.0)).collect();
        assert!(top.contains(&"Gen.1.1".to_string()) && top.contains(&"Rom.11.36".to_string()), "OpenBible.info's top votes, both ways: {top:?}");
        assert!(l.windows(2).all(|w| w[0].1 >= w[1].1), "most votes first");
        let mut keys: Vec<Key> = l.iter().map(|x| x.0).collect();
        keys.dedup();
        assert_eq!(keys.len(), l.len(), "each passage once");
        assert!(links_of("Nope", 1, 1).is_empty());
    }

    #[test]
    fn colours_go_from_red_for_neighbours_to_violet_for_opposite_ends() {
        let (r, g, b) = distance_colour(0, 0);
        assert!(r > g && r > b, "red");
        let (r, g, b) = distance_colour(0, 65);
        assert!(b > g && r > g, "violet");
    }

    #[test]
    fn sections_stack_fold_and_report_what_is_on() {
        crate::testutil::gtk_test(|| {
            let mk = |name, title| Spec { name, title, icon: "document-edit-symbolic", what: "test", body: gtk::Label::new(Some(title)).upcast(), extra: None };
            let s = Sections::new(vec![mk("commentary", "Commentary"), mk("notes", "Notes"), mk("xrefs", "Cross-references"), mk("map", "Map")]);
            let changes = Rc::new(Cell::new(0));
            let c = changes.clone();
            s.connect_changed(move || c.set(c.get() + 1));
            assert!(!s.any_on() && s.visible_child_name().is_none());
            // several at once
            s.set_visible_child_name("commentary");
            s.toggle("xrefs").unwrap().set_active(true);
            assert!(s.is_on("commentary") && s.is_on("xrefs") && !s.is_on("notes"));
            assert_eq!(s.visible_child_name().as_deref(), Some("xrefs"), "the last switched on");
            assert!(s.items.iter().filter(|i| i.section.is_visible()).count() == 2, "both shown, stacked");
            // folding keeps it on, gives its room away
            s.fold("commentary", true);
            assert!(s.is_on("commentary") && s.is_folded("commentary"));
            // asking for a section opens it, as a tab did
            s.set_visible_child_name("commentary");
            assert!(!s.is_folded("commentary"));
            assert_eq!(s.visible_child_name().as_deref(), Some("commentary"));
            // closing the panel switches them all off, in one change; opening brings the last back
            let before = changes.get();
            s.set_open(false);
            assert!(!s.any_on());
            assert_eq!(changes.get(), before + 1);
            s.set_open(true);
            assert_eq!(s.visible_child_name().as_deref(), Some("commentary"));
            // each switch is an icon that says what it is
            for it in &s.items {
                assert!(it.toggle.label().is_none() && it.toggle.icon_name().is_some());
                assert!(it.toggle.tooltip_text().is_some_and(|t| t.contains(": ")));
            }
        });
    }
}
