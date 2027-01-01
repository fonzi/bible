//! The side panel's sections, shared by the reader (Commentary, Notes,
//! Cross-references and Map) and the cross-reference page (Commentary,
//! Notes, Cross-references). Any number can be on at once; they stack, each
//! with a fold arrow. Icon switches turn them on and off. Also the commentary
//! entry for a verse, which both show.

use adw::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

pub struct Item {
    pub name: &'static str,
    pub toggle: gtk::ToggleButton,
    pub section: gtk::Box,
    pub body: gtk::Revealer,
    pub fold: gtk::Button,
    /// beside the title: a count, a short note
    pub note: gtk::Label,
}

pub struct Sections {
    /// the sections, one under another
    pub root: gtk::Box,
    /// the four switches, for the header
    pub switches: gtk::Box,
    pub items: Vec<Item>,
    /// the section last asked for, or last switched on
    last: RefCell<&'static str>,
    changed: RefCell<Vec<Box<dyn Fn()>>>,
    /// the open sections, the one opened longest ago first
    order: RefCell<Vec<&'static str>>,
    quiet: Cell<bool>,
    /// what was on when the panel was closed
    left: RefCell<Vec<&'static str>>,
}

/// One section: its name, title, icon, what its switch's tooltip says, its
/// contents, and anything for the end of its heading (an "open" button).
pub struct Spec {
    pub name: &'static str,
    pub title: &'static str,
    pub icon: &'static str,
    pub what: &'static str,
    pub body: gtk::Widget,
    pub extra: Option<gtk::Widget>,
}

/// The height a section needs to be read in.
const ROOM: i32 = 260;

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
        let me = Rc::new(Sections { root, switches, items, last: RefCell::new(first), changed: RefCell::default(), order: RefCell::default(), quiet: Cell::new(false), left: RefCell::default() });
        for (i, it) in me.items.iter().enumerate() {
            let w = Rc::downgrade(&me);
            it.toggle.connect_active_notify(move |t| {
                let Some(me) = w.upgrade() else { return };
                let it = &me.items[i];
                it.section.set_visible(t.is_active());
                if t.is_active() {
                    *me.last.borrow_mut() = it.name;
                    me.fold(it.name, false);
                    me.make_room(it.name);
                }
                me.emit();
            });
            let w = Rc::downgrade(&me);
            it.fold.connect_clicked(move |_| {
                if let Some(me) = w.upgrade() {
                    let it = &me.items[i];
                    let folded = it.body.reveals_child();
                    me.fold(it.name, folded);
                    if !folded {
                        me.make_room(it.name);
                    }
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

    /// A section just opened gets room to read: when the panel isn't tall
    /// enough for all that's open, the ones opened longest ago fold to
    /// their headings.
    fn make_room(&self, name: &'static str) {
        let mut order = self.order.borrow_mut();
        order.retain(|n| *n != name);
        order.push(name);
        order.retain(|n| self.item(n).is_some_and(|i| i.toggle.is_active() && i.body.reveals_child()));
        let fit = (self.root.height() / ROOM).max(2) as usize;
        let over: Vec<_> = order.iter().copied().take(order.len().saturating_sub(fit)).collect();
        drop(order);
        for n in over {
            self.fold(n, true);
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
            // as it was left: everything that was on, or the last one
            let left = std::mem::take(&mut *self.left.borrow_mut());
            let last = *self.last.borrow();
            self.quiet.set(true);
            for n in left.iter().filter(|n| **n != last) {
                self.set_visible_child_name(n);
            }
            self.quiet.set(false);
            self.set_visible_child_name(last);
        } else {
            *self.left.borrow_mut() = self.items.iter().filter(|i| i.toggle.is_active()).map(|i| i.name).collect();
            self.quiet.set(true);
            for it in &self.items {
                it.toggle.set_active(false);
            }
            self.quiet.set(false);
            self.emit();
        }
    }

    /// In a narrow window: no gap between the switches.
    pub fn set_compact(&self, on: bool) {
        self.switches.set_spacing(if on { 0 } else { 2 });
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

use bible_core::Ref;
use crate::ctx::Ctx;
use crate::render::long_markup;
/// A heading that folds what's under it, as the reader's side panel has: for
/// the panels beside the family tree and the timeline, and someone's page.
/// It stays as you leave it, whoever is shown next.
pub fn folding(ctx: &Rc<crate::ctx::Ctx>, id: &'static str, icon: &str, title: &str, note: &str, body: &impl IsA<gtk::Widget>, closed: bool) -> gtk::Box {
    // (the config keeps the ones that are the other way than they start)
    let folded = ctx.config.borrow().folds.iter().any(|f| f == id) != closed;
    let arrow = gtk::Image::from_icon_name("pan-down-symbolic");
    let pic = gtk::Image::from_icon_name(icon);
    pic.add_css_class("dim-label");
    let label = gtk::Label::builder().label(title).css_classes(["heading"]).xalign(0.0).wrap(true).build();
    let small = gtk::Label::builder().label(note).css_classes(["dim-label", "caption"]).xalign(0.0).hexpand(true).ellipsize(gtk::pango::EllipsizeMode::End).build();
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    for w in [arrow.upcast_ref::<gtk::Widget>(), pic.upcast_ref(), label.upcast_ref(), small.upcast_ref()] {
        head.append(w);
    }
    let b = gtk::Button::builder().child(&head).css_classes(["flat", "fold-head"]).build();
    b.set_widget_name(&format!("fold-{id}"));
    let hold = gtk::Revealer::builder().child(body).transition_type(gtk::RevealerTransitionType::SlideDown).build();
    let set = {
        let (arrow, title, note) = (arrow.clone(), title.to_string(), note.to_string());
        move |b: &gtk::Button, hold: &gtk::Revealer, folded: bool| {
            hold.set_reveal_child(!folded);
            // (nothing in a folded part for Tab, or a screen reader)
            hold.set_can_focus(!folded);
            hold.set_visible(!folded);
            arrow.set_icon_name(Some(if folded { "pan-end-symbolic" } else { "pan-down-symbolic" }));
            b.update_property(&[gtk::accessible::Property::Label(format!("{title} {note}").trim())]);
            b.update_state(&[gtk::accessible::State::Expanded(Some(!folded))]);
        }
    };
    set(&b, &hold, folded);
    let (c, h) = (ctx.clone(), hold.clone());
    b.connect_clicked(move |b| {
        let folded = h.is_visible();
        set(b, &h, folded);
        {
            let mut conf = c.config.borrow_mut();
            conf.folds.retain(|f| f != id);
            if folded != closed {
                conf.folds.push(id.into());
            }
        }
        c.save_config();
    });
    let all = gtk::Box::new(gtk::Orientation::Vertical, 4);
    all.append(&b);
    all.append(&hold);
    all
}

use bible_sword::{Kind, Module};
use std::sync::Arc;

/// The commentary you chose, or else the first that says something on the
/// book you're reading: the first of all was the Catena Aurea, which is on
/// the Gospels alone, at Genesis.
pub fn commentary_module(ctx: &Ctx) -> Option<Arc<Module>> {
    let (name, book) = {
        let c = ctx.config.borrow();
        (c.commentary.clone(), c.book.clone())
    };
    let lib = ctx.lib();
    lib.get(&name)
        .filter(|m| m.kind == Kind::Commentary && m.is_readable())
        .or_else(|| {
            let all: Vec<_> = lib.of_kind(Kind::Commentary).into_iter().filter(|m| m.is_readable()).collect();
            all.iter().find(|m| m.covers(&book)).or(all.first()).cloned()
        })
}

/// What's said of a commentary that has nothing on a whole book: that, and
/// which of yours do.
pub fn not_on_this_book(ctx: &Ctx, c: &Module, book: &str) -> Option<String> {
    if c.covers(book) {
        return None;
    }
    let lib = ctx.lib();
    let others: Vec<String> = lib.of_kind(Kind::Commentary).into_iter().filter(|m| m.is_readable() && m.name != c.name && m.covers(book)).map(|m| ctx.plain_name(&m.name)).take(4).collect();
    let name = Ref::new(book, 1, 0).book_name();
    let mut said = format!("{} {} {name}.", ctx.plain_name(&c.name), crate::i18n::t("has nothing on"));
    if !others.is_empty() {
        said.push_str(&format!(" {} {}. {}", crate::i18n::t("Yours that do:"), others.join(", "), crate::i18n::t("Choose one above.")));
    }
    Some(said)
}

/// A commentary's entry on a verse: a heading naming the verses it covers
/// ("MHC · John 3:1–8"), and its text as markup.
pub fn commentary_entry(c: &Module, book: &str, chapter: u16, v: u16, dark: bool) -> (String, String) {
    match c.commentary_for(book, chapter, v) {
        Some((at, spans)) => {
            // name the verses the entry covers, not just where it starts
            let last = bible_core::v11n::kjv().book(book).map(|b| b.verse_count(chapter)).unwrap_or(v);
            let end = entry_end(at, v, last, |x| c.commentary_for(book, chapter, x).map(|(a, _)| a));
            (verse_range(book, chapter, at, end), long_markup(&bible_sword::markup::add_links_here(spans, book, chapter), dark))
        }
        None => (Ref::new(book, chapter, v).to_string(), format!("<i>{}</i>", crate::i18n::t("Nothing on this verse in this commentary."))),
    }
}

/// Where in a commentary's entry the part on verse `v` starts, when the
/// entry is in parts headed "Verses 1-8", "Verse 9": the one that names it,
/// or else the last that starts before it.
pub fn part_on(text: &str, v: u16) -> Option<usize> {
    part(text, v).map(|(at, _)| at)
}

/// The part on verse `v` alone, for a screen reader: read whole, the entry
/// began at verse 1 however far down you were.
pub fn words_on(text: &str, v: u16) -> &str {
    let Some(at) = part_on(text, v) else { return text };
    let rest = &text[at..];
    let head = |l: &str| ["Verses ", "Verse ", "Ver. "].iter().any(|p| l.trim_start().strip_prefix(p).is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit())));
    let mut end = 0;
    for (i, line) in rest.split_inclusive('\n').enumerate() {
        if i > 0 && head(line) {
            break;
        }
        end += line.len();
    }
    rest[..end].trim()
}

/// The entry is in parts, and none of them names verse `v`.
pub fn no_part_on(text: &str, v: u16) -> bool {
    part(text, v).is_some_and(|(_, named)| !named)
}

fn part(text: &str, v: u16) -> Option<(usize, bool)> {
    let mut at = 0;
    let mut before = None;
    for line in text.split_inclusive('\n') {
        let l = line.trim();
        if let Some(range) = l.strip_prefix("Verses ").or_else(|| l.strip_prefix("Verse ")).or_else(|| l.strip_prefix("Ver. ")) {
            // the numbers only: some go on with the text on the same line
            let numbers: String = range.chars().take_while(|c| c.is_ascii_digit() || ['-', '–', ',', ' '].contains(c)).collect();
            let mut n = numbers.split(['-', '–', ',']).map(|n| n.trim().parse::<u16>().ok());
            if let Some(Some(from)) = n.next() {
                let to = n.flatten().last().unwrap_or(from);
                if (from..=to).contains(&v) {
                    return Some((at, true));
                }
                if from <= v {
                    before = Some(at);
                }
            }
        }
        at += line.len();
    }
    before.map(|at| (at, false))
}

/// The last verse an entry starting at `at` covers: it runs on while the
/// commentary keeps answering with the same entry (at least to `v`).
pub fn entry_end(at: u16, v: u16, last: u16, entry_at: impl Fn(u16) -> Option<u16>) -> u16 {
    let mut end = v.max(at);
    while end < last && entry_at(end + 1) == Some(at) {
        end += 1;
    }
    end
}

/// "John 3:1" or "John 3:1–8".
pub fn verse_range(book: &str, chapter: u16, from: u16, to: u16) -> String {
    let r = Ref::new(book, chapter, from).to_string();
    if to > from { format!("{r}–{to}") } else { r }
}

use gtk::glib;

#[cfg(test)]
mod tests {
    #[test]
    fn the_part_on_a_verse_is_found() {
        let three = "Chapter 3\nVerses 1-8\nNicodemus\nVerses 22-36\nJohn";
        use super::no_part_on;
        let parts = "Outline\nVerses 1-8\nNicodemus\nVerses 9-21\nGod so loved\nVerse 22\nJohn";
        assert_eq!((super::words_on(parts, 16), super::words_on("All one", 3)), ("Verses 9-21\nGod so loved", "All one"));
        assert!(!no_part_on("Verses 12-19 Every creature, every business\n", 18) && no_part_on("Verses 12-19 Every creature\n", 21));
        assert!(no_part_on(three, 16) && !no_part_on(three, 3) && !no_part_on("One text, no parts", 16));
        let t = "Chapter 3\n\nVerses 1-8\n\nNicodemus was afraid.\nVerses 9-13\nOur Lord spoke.\nVerse 14\nAs Moses.";
        let at = |v| super::part_on(t, v).map(|i| t[i..].lines().next().unwrap());
        assert_eq!((at(1), at(8), at(11), at(14)), (Some("Verses 1-8"), Some("Verses 1-8"), Some("Verses 9-13"), Some("Verse 14")));
        assert_eq!((at(20), super::part_on("Just words on Verses 1 to 3", 2)), (Some("Verse 14"), None));
        assert_eq!(super::part_on("Verses 6-11\nChrist died", 2), None, "nothing before it");
    }
}
