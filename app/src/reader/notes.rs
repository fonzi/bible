//! The Notes section of the side panel: one note in the editor, the verse's
//! own unless you pick or begin another, with what it's on over it and a way
//! to change that; under it, the other notes that are on this verse too. And
//! the thin line beside the text, along the verses a passage's note is on.

use super::*;
use crate::note_about::{self, At};
use bible_core::notes::About;
use crate::i18n::t;

/// The note in the editor that isn't the verse's own: which, and the verse you
/// were at when you picked it.
pub(super) type Picked = Option<(At, u16)>;

/// A note that couldn't be saved yet: which, its words, and what the file had
/// when it was last read.
pub(super) struct Unsaved {
    pub at: At,
    pub text: String,
    pub had: String,
}

/// Which of the notes on the same it is now: another computer, or 0.25, may
/// have added or taken one since it was read.
fn place(n: &ChapterNotes, at: &At, had: &str) -> Option<usize> {
    let all = n.of(at.about);
    let is = |x: &&str| x.trim() == had.trim();
    if !had.trim().is_empty() && !all.get(at.nth).is_some_and(is) {
        if let Some(i) = all.iter().position(|x| is(&x)) {
            return Some(i);
        }
    }
    (at.nth < all.len()).then_some(at.nth)
}

impl Reader {
    /// The note the editor should have: the one picked, while you're where you
    /// picked it, or else the verse's own.
    fn note_wanted(&self, book: &str, chapter: u16, sel: u16) -> Option<At> {
        let mut p = self.note_picked.borrow_mut();
        let stays = p.as_ref().is_some_and(|(at, v)| at.book == book && at.chapter == chapter && (*v == sel || (self.picked.get() != sel && at.about.covers(sel))));
        match p.as_mut().filter(|_| stays) {
            // (the page scrolled on inside what it's about)
            Some((at, v)) => {
                *v = sel;
                Some(at.clone())
            }
            None => {
                *p = None;
                (sel > 0).then(|| At::new(book, chapter, About::verse(sel), 0))
            }
        }
    }

    /// Fills the section for the verse you're at.
    pub(super) fn fill_notes(&self, book: &str, chapter: u16, sel: u16) {
        self.loading_note.set(true);
        let want = self.note_wanted(book, chapter, sel);
        if want != *self.note_at.borrow() {
            self.note_range.set_reveal_child(false);
        }
        self.note_about.set_sensitive(want.is_some());
        self.note_editor.set_visible(want.is_some());
        self.note_menu.set_visible(want.is_some());
        if let Some(at) = want {
            let name = at.name();
            self.note_ref.set_text(&name);
            self.note_about.set_tooltip_text(Some(&t("What this note is on")));
            self.note_about.update_property(&[gtk::accessible::Property::Label(&t("About {}. Change").replace("{}", &name))]);
            self.note_view.update_property(&[gtk::accessible::Property::Label(&format!("{} {name}", t("Your note on")))]);
            let readable = self.ctx.notes().try_load(book, at.file());
            self.note_view.set_sensitive(readable.is_ok());
            self.note_bar.set_marks(self.ctx.config.borrow().note_marks);
            // the note being written isn't put in again: that would move the
            // cursor, and take the space just typed at its end
            // as the file has it now, which can be newer than the page; or
            // the words the disk wouldn't take, still here
            let on_disk = readable.as_ref().ok().and_then(|n| n.of(at.about).get(at.nth).map(|t| t.to_string())).unwrap_or_default();
            let kept = self.unsaved.borrow().iter().find(|u| u.at == at).map(|u| (u.text.clone(), u.had.clone()));
            let (note, had) = kept.unwrap_or_else(|| (on_disk.clone(), on_disk.clone()));
            *self.note_had.borrow_mut() = had;
            let same = self.note_at.borrow().as_ref() == Some(&at) && crate::note_format::all_text(&self.note_view.buffer()).trim() == note.trim();
            if !same {
                self.note_view.buffer().set_text(&note);
            }
            let path = self.ctx.notes().chapter_path(book, at.file());
            let shown = path
                .strip_prefix(crate::folder::home())
                .map(|p| format!("~/{}", p.display()))
                .unwrap_or_else(|_| path.display().to_string());
            self.note_status.set_text(&match readable {
                // (not "saved" under an empty box)
                Ok(_) => if on_disk.trim().is_empty() { t("What you write is saved as you type.") } else { format!("{} {shown}", t("Saved in")) },
                Err(e) => format!("This chapter’s notes can’t be opened, so they’re left as they are: {e}. The file is {shown}"),
            });
            self.note_files.set_visible(true);
            *self.note_at.borrow_mut() = Some(at);
        } else {
            *self.note_at.borrow_mut() = None;
            self.note_ref.set_text(&t("Select a verse to write a note"));
            self.note_about.set_tooltip_text(None);
            self.note_view.buffer().set_text("");
            self.note_view.set_sensitive(false);
            self.note_status.set_text(&t("Your notes are files of your own, one for each chapter. Any text editor opens them, and note apps like Obsidian."));
            self.note_files.set_visible(false);
        }
        self.note_arrow.set_visible(self.note_about.is_sensitive());
        self.loading_note.set(false);
        self.fill_range();
        self.fill_note_cards(book, chapter, sel);
        self.mark_notes();
    }

    /// The other notes on this verse, or all of the chapter's with no verse
    /// picked: to read, each with what it's on.
    pub(super) fn fill_note_cards(&self, book: &str, chapter: u16, sel: u16) {
        let had = self.note_cards.root().and_then(|r| r.focus()).is_some_and(|f| f.is_ancestor(&self.note_cards));
        while let Some(c) = self.note_cards.first_child() {
            self.note_cards.remove(&c);
        }
        let now = self.note_at.borrow().clone();
        let store = self.ctx.notes();
        let mut all = vec![];
        for ch in if chapter > 0 { vec![chapter, 0] } else { vec![0] } {
            let n = store.load(book, ch);
            let mut nth = std::collections::HashMap::new();
            for x in n.all() {
                let i = nth.entry(x.about).or_insert(0);
                let at = At::new(book, chapter, x.about, *i);
                *i += 1;
                if now.as_ref() != Some(&at) && (sel == 0 || x.about.covers(sel)) {
                    all.push((at, x.text));
                }
            }
        }
        // the nearest to the verse first, and the book's last
        all.sort_by_key(|(at, _)| match at.about {
            About::Verses(a, b) => (0, b - a, a),
            About::Chapter => (1, 0, 0),
            About::Book => (2, 0, 0),
        });
        self.note_cards.set_visible(!all.is_empty());
        for (at, text) in all {
            self.note_cards.append(&self.note_card(&at, &text));
        }
        if had {
            self.note_about.grab_focus();
        }
    }

    fn note_card(&self, at: &At, text: &str) -> gtk::Box {
        let name = at.name();
        let card = gtk::Box::new(gtk::Orientation::Vertical, 8);
        card.add_css_class("card");
        card.add_css_class("note-card");
        card.set_widget_name("note-card");
        let head = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let (pill, _) = note_about::pill(&name);
        pill.set_tooltip_text(Some(&t("What this note is on")));
        pill.update_property(&[gtk::accessible::Property::Label(&t("About {}. Change").replace("{}", &name))]);
        pill.set_hexpand(true);
        let (w, a) = (self.me.borrow().clone(), at.clone());
        pill.connect_clicked(move |_| {
            if let Some(r) = w.upgrade() {
                r.edit_note(&a, true);
            }
        });
        head.append(&pill);
        let (w, a) = (self.me.borrow().clone(), at.clone());
        let edit = move || {
            if let Some(r) = w.upgrade() {
                r.edit_note(&a, false);
            }
        };
        let e = edit.clone();
        let (w, a, said) = (self.me.borrow().clone(), at.clone(), text.to_string());
        let (w2, a2) = (w.clone(), at.clone());
        head.append(&note_about::more(
            &t("More about this note"),
            vec![
                (t("Edit Note"), "note-edit", Box::new(e)),
                (t("Print…"), "note-print-one", Box::new(move || {
                    if let Some(r) = w2.upgrade() {
                        r.print_notes(Some(&a2));
                    }
                })),
                (t("Remove Note"), "note-remove", Box::new(move || {
                    if let Some(r) = w.upgrade() {
                        r.remove_note(&a, &said);
                    }
                })),
            ],
        ));
        card.append(&head);
        let l = note_about::words(&self.ctx, text);
        // a click on its words writes in it (not one on a verse, or to select)
        let click = gtk::GestureClick::new();
        click.connect_released(move |g, n, _, _| {
            let l = g.widget().and_downcast::<gtk::Label>();
            if n == 1 && l.is_some_and(|l| l.current_uri().is_none() && l.selection_bounds().is_none()) {
                let edit = edit.clone();
                glib::idle_add_local_once(edit);
            }
        });
        l.add_controller(click);
        card.append(&l);
        card
    }

    /// Puts a note in the editor, with its from and to open if `range`.
    pub(super) fn edit_note(&self, at: &At, range: bool) {
        self.flush_note();
        let (book, chapter, sel) = self.note_here();
        *self.note_picked.borrow_mut() = Some((at.clone(), sel));
        self.fill_notes(&book, chapter, sel);
        self.note_range.set_reveal_child(range);
        self.fill_range();
        self.mark_notes();
        if range { self.note_about.grab_focus() } else { self.note_view.grab_focus() };
    }

    fn note_here(&self) -> (String, u16, u16) {
        let st = self.state.borrow();
        (st.book.clone(), st.chapter, st.sel)
    }

    /// What another page, or the plus, asked for.
    pub(super) fn ask_note(self: &Rc<Self>, a: &crate::note_about::Ask) {
        self.flush_note();
        let (book, chapter, _) = self.note_here();
        let there = a.at.passage();
        // (the whole book's are beside any of its chapters, and its introduction)
        if book != a.at.book || (a.at.about != About::Book && chapter != a.at.chapter) {
            self.open(&there);
        } else if let About::Verses(v, to) = a.at.about {
            let sel = self.state.borrow().sel;
            if !(v..=to).contains(&sel) {
                self.show_verse(v);
            }
        }
        let (book, chapter, sel) = self.note_here();
        let mut at = At::new(&book, chapter, a.at.about, a.at.nth);
        if a.new {
            at.nth = self.ctx.notes().load(&book, at.file()).of(at.about).len();
        }
        *self.note_picked.borrow_mut() = Some((at, sel));
        self.panel_stack.set_visible_child_name("notes");
        self.panel_toggle.set_active(true);
        self.split.set_show_sidebar(true);
        self.fill_notes(&book, chapter, sel);
        self.note_range.set_reveal_child(a.range);
        self.fill_range();
        self.mark_notes();
        // (what it's on first, if that's to be picked)
        if a.range { self.note_steps[1].2.grab_focus() } else { self.note_view.grab_focus() };
    }

    /// The from and to of the note in the editor.
    fn range_of(&self, at: &At) -> (u16, u16) {
        match at.about {
            About::Verses(a, b) => (a, b),
            _ => (1, self.last_verse()),
        }
    }

    fn last_verse(&self) -> u16 {
        let st = self.state.borrow();
        st.verses.last().copied().unwrap_or_else(|| note_about::last_verse(&st.book, st.chapter))
    }

    fn fill_range(&self) {
        let Some(at) = self.note_at.borrow().clone() else { return };
        let (a, b) = self.range_of(&at);
        let last = self.last_verse();
        for (i, v) in [a, b].into_iter().enumerate() {
            self.note_steps[i].1.set_text(&format!("v. {v}"));
        }
        self.note_steps[0].0.set_sensitive(a > 1);
        self.note_steps[0].2.set_sensitive(a < last);
        self.note_steps[1].0.set_sensitive(b > 1);
        self.note_steps[1].2.set_sensitive(b < last);
        // (the introduction has no verses to step through)
        let verses = at.chapter > 0;
        self.note_steps.iter().for_each(|s| s.3.set_visible(verses));
        self.note_whole.set_visible(verses);
        self.note_whole.set_sensitive(at.about != About::Chapter);
    }

    /// One press of From's (0) or To's (1) − or +.
    pub(super) fn step_range(&self, which: usize, by: i32) {
        let Some(at) = self.note_at.borrow().clone() else { return };
        let (mut a, mut b) = self.range_of(&at);
        let last = self.last_verse();
        let go = |v: u16| (v as i32 + by).clamp(1, last as i32) as u16;
        // (one end never passes the other: it takes it along)
        if which == 0 {
            a = go(a);
            b = b.max(a);
        } else {
            b = go(b);
            a = a.min(b);
        }
        self.put_note_on(About::Verses(a, b));
    }

    /// The note in the editor is on this now.
    pub(super) fn put_note_on(&self, about: About) {
        let Some(at) = self.note_at.borrow().clone() else { return };
        if at.about == about {
            return;
        }
        self.flush_note();
        if !self.unsaved.borrow().is_empty() {
            return; // (said already: the words have to be in the file first)
        }
        let (store, had) = (self.ctx.notes(), self.note_had.borrow().clone());
        let mut to = At::new(&at.book, at.chapter, about, 0);
        let moved = if had.trim().is_empty() {
            to.nth = store.load(&at.book, to.file()).of(about).len();
            Ok(())
        } else if at.file() == to.file() {
            store
                .update(&at.book, at.file(), |n| {
                    if let Some(text) = place(n, &at, &had).and_then(|i| n.take(at.about, i)) {
                        to.nth = n.add(about, &text);
                    }
                })
                .map(|_| ())
        } else {
            // into the other file first: cut short, it's in both, not in neither
            store.update(&at.book, to.file(), |n| to.nth = n.add(about, &had)).and_then(|_| {
                store.update(&at.book, at.file(), |n| {
                    if let Some(i) = place(n, &at, &had) {
                        n.take(at.about, i);
                    }
                })
            }).map(|_| ())
        };
        if let Err(e) = moved {
            self.ctx.toast(&format!("{} {e}", t("That couldn’t be done:")));
            return;
        }
        let (book, chapter, sel) = self.note_here();
        if chapter > 0 {
            self.state.borrow_mut().notes = store.load(&book, chapter);
        }
        *self.note_picked.borrow_mut() = Some((to.clone(), sel));
        *self.note_at.borrow_mut() = Some(to);
        // a verse's own note has its pencil in the text, which is drawn again;
        // for the others the line is enough
        let one = |a: About| matches!(a, About::Verses(x, y) if x == y);
        if !had.trim().is_empty() && (one(at.about) || one(about)) {
            self.render_in_place();
        } else {
            self.fill_notes(&book, chapter, sel);
        }
        self.ctx.say(&self.note_ref.text());
    }

    /// Takes a note away, with a way to have it back.
    /// `words` is what it says here: the file may have been written since.
    pub(super) fn remove_note(&self, at: &At, words: &str) {
        self.flush_note();
        let mut had = None;
        let gone = self.ctx.notes().update(&at.book, at.file(), |n| {
            if let Some(i) = place(n, at, words).filter(|i| n.of(at.about)[*i].trim() == words.trim()) {
                had = n.take(at.about, i);
            }
        });
        if let Err(e) = gone {
            self.ctx.toast(&format!("{} {e}", t("That couldn’t be done:")));
            return;
        }
        *self.note_picked.borrow_mut() = None;
        *self.note_at.borrow_mut() = None;
        self.note_range.set_reveal_child(false);
        self.render_in_place();
        let Some(text) = had else { return };
        let (w, c, at) = (self.me.borrow().clone(), self.ctx.clone(), at.clone());
        self.ctx.toast_action(&t("Note removed"), &t("Undo"), move || {
            if let Err(e) = c.notes().update(&at.book, at.file(), |n| { n.add(at.about, &text); }) {
                c.toast(&format!("{} {e}", t("That couldn’t be done:")));
            }
            if let Some(r) = w.upgrade() {
                r.render_in_place();
            }
        });
    }

    pub(super) fn print_notes(&self, at: Option<&At>) {
        self.flush_note();
        let here = at.cloned().or_else(|| self.note_at.borrow().clone());
        let (book, _, _) = self.note_here();
        let study = self.current_study().map(|s| s.name);
        crate::note_print::open(&self.ctx, crate::note_print::From { note: here.map(crate::note_print::One::OnText), study, book: Some(book) });
    }

    /// The thin line along the verses that are in a passage's note; where
    /// you're choosing its from and to, that note's own alone.
    pub(super) fn mark_notes(&self) {
        let now = self.note_at.borrow().clone().filter(|a| a.chapter > 0 && self.note_range.reveals_child());
        let picking = now.as_ref().map(|a| self.note_drag.get().unwrap_or_else(|| self.range_of(a)));
        let spans: Vec<(u16, u16)> = match picking {
            Some(r) => vec![r],
            None => self.state.borrow().notes.more.iter().filter_map(|n| match n.about {
                About::Verses(a, b) if a < b => Some((a, b)),
                _ => None,
            }).collect(),
        };
        let mut rows = vec![];
        let mut child = self.list.first_child();
        while let Some(c) = child {
            child = c.next_sibling();
            rows.push((c.widget_name().parse::<u16>().unwrap_or(0), c));
        }
        for i in 0..rows.len() {
            let v = rows[i].0;
            let on = if v > 0 {
                spans.iter().any(|(a, b)| (*a..=*b).contains(&v))
            } else {
                // a heading between two verses of the same note
                let before = rows[..i].iter().rev().find(|r| r.0 > 0).map_or(0, |r| r.0);
                let after = rows[i..].iter().find(|r| r.0 > 0).map_or(0, |r| r.0);
                before > 0 && after > 0 && spans.iter().any(|(a, b)| *a <= before && after <= *b)
            };
            let w = &rows[i].1;
            let end = |f: fn((u16, u16)) -> u16| v > 0 && picking.is_some_and(|r| f(r) == v);
            for (class, is) in [("noted", on), ("noted-now", on && picking.is_some()), ("noted-from", end(|r| r.0)), ("noted-to", end(|r| r.1))] {
                if is { w.add_css_class(class) } else { w.remove_css_class(class) }
            }
        }
    }

    /// The ends of the line beside the text, dragged while a note's from and to
    /// are open: 0 or 1, if that's what's at this place in the page.
    fn end_at(&self, x: f64, y: f64) -> Option<usize> {
        let at = self.note_at.borrow().clone().filter(|a| a.chapter > 0 && self.note_range.reveals_child())?;
        if !(0.0..=26.0).contains(&x) {
            return None;
        }
        let (a, b) = self.range_of(&at);
        let side = |v: u16| {
            let mut c = self.list.first_child();
            while let Some(w) = c {
                if w.widget_name() == v.to_string() {
                    return w.compute_bounds(&self.list).map(|r| (r.y() as f64, (r.y() + r.height()) as f64));
                }
                c = w.next_sibling();
            }
            None
        };
        let (top, foot) = (side(a)?.0, side(b)?.1);
        let near = [(y - top).abs(), (y - foot).abs()];
        let which = usize::from(near[1] < near[0]);
        (near[which] <= 22.0).then_some(which)
    }

    /// The range with this end at a place in the page.
    fn dragged(&self, which: usize, y: f64) -> Option<(u16, u16)> {
        let at = self.note_at.borrow().clone()?;
        let (a, b) = self.range_of(&at);
        let v = self.list.row_at_y(y as i32)?.widget_name().parse::<u16>().ok().filter(|v| *v > 0)?;
        Some(if which == 0 { (v.min(b), b) } else { (a, v.max(a)) })
    }

    fn drag_to(&self, which: usize, y: f64) {
        let Some(r) = self.dragged(which, y) else { return };
        if self.note_drag.replace(Some(r)) != Some(r) {
            for (i, v) in [r.0, r.1].into_iter().enumerate() {
                self.note_steps[i].1.set_text(&format!("v. {v}"));
            }
            self.mark_notes();
        }
        // near the edge of the page, it comes along
        if let Some(p) = self.list.compute_point(&self.scroller, &gtk::graphene::Point::new(0.0, y as f32)) {
            let (at, tall, adj) = (p.y() as f64, self.scroller.height() as f64, self.scroller.vadjustment());
            if at < 30.0 {
                adj.set_value(adj.value() - 12.0);
            } else if at > tall - 30.0 {
                adj.set_value(adj.value() + 12.0);
            }
        }
    }

    pub(super) fn schedule_note_save(self: &Rc<Self>) {
        if self.loading_note.get() {
            return;
        }
        *self.note_waits.borrow_mut() = self.note_at.borrow().clone();
        let gen = self.save_gen.get() + 1;
        self.save_gen.set(gen);
        self.note_status.set_text(&t("Editing…"));
        let w = Rc::downgrade(self);
        glib::timeout_add_local_once(std::time::Duration::from_millis(700), move || {
            let Some(r) = w.upgrade() else { return };
            if r.save_gen.get() != gen || !r.flush_note() {
                return;
            }
            // the note's mark beside the verse; not under an open menu, which
            // would go with the page: that waits until it closes
            if r.menu.upgrade().is_some() {
                r.redraw.set(true);
            } else {
                let focus = r.note_view.has_focus();
                r.render_in_place();
                if focus {
                    r.note_view.grab_focus();
                }
            }
            r.note_status.set_text(&t("Saved"));
            r.ctx.say(&t("Saved"));
        });
    }

    /// Save the note being written, if it still waits to be, where it was
    /// written. False if nothing waited or it couldn't be saved: then it goes
    /// on waiting, and is tried again the next time.
    pub(super) fn flush_note(&self) -> bool {
        if let Some(at) = self.note_waits.borrow_mut().take() {
            let text = crate::note_format::all_text(&self.note_view.buffer());
            let had = self.note_had.borrow().clone();
            let mut un = self.unsaved.borrow_mut();
            un.retain(|u| u.at != at);
            un.push(Unsaved { at, text, had });
        }
        let waiting = self.unsaved.take();
        let any = !waiting.is_empty();
        let mut failed = None;
        for u in waiting {
            let at = &u.at;
            let text = u.text.trim();
            let mut both = false;
            let mut nth = at.nth;
            let saved = self.ctx.notes().update(&at.book, at.file(), |n| {
                let there = place(n, at, &u.had);
                let now = there.and_then(|i| n.of(at.about).get(i).map(|t| t.trim().to_string())).unwrap_or_default();
                // changed somewhere else since it was read: keep both
                both = !now.is_empty() && now != u.had.trim() && !text.contains(&now);
                let new = match (both, text.is_empty()) {
                    (true, false) => format!("{now}\n\n{text}"),
                    (true, true) => now,
                    _ => text.to_string(),
                };
                nth = match there {
                    Some(i) if new.is_empty() => {
                        n.take(at.about, i);
                        // (emptied, it's a new one again, not the one after it)
                        n.of(at.about).len()
                    }
                    Some(i) => {
                        n.set(at.about, i, &new);
                        i
                    }
                    None if new.is_empty() => at.nth,
                    None => n.add(at.about, &new),
                };
            });
            match saved {
                Ok(_) => {
                    // read back: the file says some things its own way
                    let n = self.ctx.notes().load(&at.book, at.file());
                    if both {
                        self.ctx.toast(&t("This note was changed somewhere else too. Both are kept."));
                    }
                    if self.note_at.borrow().as_ref() == Some(at) {
                        *self.note_had.borrow_mut() = n.of(at.about).get(nth).map(|t| t.to_string()).unwrap_or_default();
                        let now = At { nth, ..at.clone() };
                        if let Some(p) = self.note_picked.borrow_mut().as_mut().filter(|p| p.0 == *at) {
                            p.0 = now.clone();
                        } else if now != *at {
                            *self.note_picked.borrow_mut() = Some((now.clone(), self.state.borrow().sel));
                        }
                        *self.note_at.borrow_mut() = Some(now);
                    }
                    let mut st = self.state.borrow_mut();
                    if st.book == at.book && st.chapter == at.file() && st.chapter > 0 {
                        st.notes = n;
                    }
                }
                Err(e) => {
                    failed = Some(e);
                    self.unsaved.borrow_mut().push(u);
                }
            }
        }
        if let Some(e) = &failed {
            self.note_status.set_text(&format!("Couldn’t save: {e}"));
            self.ctx.toast(&format!("Couldn’t save your note yet: {e}"));
        }
        any && failed.is_none()
    }
}

/// From's and To's row: −, "v. 16", +, and the row itself.
pub(super) type Step = (gtk::Button, gtk::Label, gtk::Button, gtk::Box);

/// The section's own widgets.
pub(super) struct Parts {
    pub body: gtk::Widget,
    /// beside the heading: print, and the plus
    pub head: gtk::Box,
    pub editor: gtk::Box,
    pub about: gtk::Button,
    pub arrow: gtk::Widget,
    pub note_ref: gtk::Label,
    pub menu: gtk::Box,
    pub range: gtk::Revealer,
    pub steps: [Step; 2],
    pub whole: gtk::Button,
    pub done: gtk::Button,
    pub cards: gtk::Box,
    pub print: gtk::Button,
}

/// Builds it round the editor and its formatting bar.
pub(super) fn parts(view: &gtk::TextView, bar: &crate::note_format::Bar, hl_box: &gtk::Box, status_row: &gtk::Box, marks: &gtk::ListBox) -> Parts {
    let (about, note_ref) = note_about::pill(&t("Select a verse to write a note"));
    let arrow = note_ref.next_sibling().unwrap();
    about.set_hexpand(true);
    let menu = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    let top = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    top.append(&about);
    top.append(&menu);
    let step = |what: &str, back: String, on: String| -> Step {
        let b = |icon: &str, says: &str| {
            let b = gtk::Button::builder().icon_name(icon).tooltip_text(says).build();
            b.update_property(&[gtk::accessible::Property::Label(says)]);
            b
        };
        let (less, more) = (b("list-remove-symbolic", &back), b("list-add-symbolic", &on));
        let v = gtk::Label::builder().width_chars(6).css_classes(["heading", "numeric"]).build();
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        row.append(&gtk::Label::builder().label(what).xalign(0.0).width_chars(6).build());
        row.append(&less);
        row.append(&v);
        row.append(&more);
        (less, v, more, row)
    };
    let steps = [
        step(&t("From"), t("From: a verse earlier"), t("From: a verse later")),
        step(&t("To"), t("To: a verse earlier"), t("To: a verse later")),
    ];
    let inside = gtk::Box::new(gtk::Orientation::Vertical, 8);
    inside.add_css_class("note-range");
    inside.append(&steps[0].3);
    inside.append(&steps[1].3);
    let whole = gtk::Button::with_label(&t("Whole Chapter"));
    whole.set_widget_name("note-whole");
    let done = gtk::Button::with_label(&t("Done"));
    done.add_css_class("suggested-action");
    done.set_widget_name("note-range-done");
    let ends = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    ends.append(&whole);
    ends.append(&done);
    inside.append(&ends);
    inside.append(&gtk::Label::builder().label(t("Or drag the ends of the blue line beside the text.")).xalign(0.0).wrap(true).css_classes(["caption", "dim-label"]).build());
    let range = gtk::Revealer::builder().child(&inside).transition_type(gtk::RevealerTransitionType::SlideDown).build();
    range.set_widget_name("note-range");
    // (closed, it has nothing for Tab, and takes no room)
    range.set_visible(false);
    range.connect_reveal_child_notify(|r| {
        if r.reveals_child() {
            r.set_visible(true);
        }
    });
    range.connect_child_revealed_notify(|r| r.set_visible(r.reveals_child() || r.is_child_revealed()));
    // a long note scrolls in its own box, where the line you're on stays in sight
    let words = gtk::ScrolledWindow::builder().child(view).hscrollbar_policy(gtk::PolicyType::Never).propagate_natural_height(true).min_content_height(120).max_content_height(420).vexpand(true).build();
    let editor = gtk::Box::new(gtk::Orientation::Vertical, 0);
    editor.append(&bar.outer);
    editor.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    editor.append(&words);
    let card = gtk::Box::new(gtk::Orientation::Vertical, 8);
    card.add_css_class("card");
    card.add_css_class("note-card");
    card.add_css_class("note-now");
    card.append(&top);
    card.append(hl_box);
    card.append(&range);
    card.append(&editor);
    card.set_vexpand(true);
    let cards = gtk::Box::new(gtk::Orientation::Vertical, 10);
    cards.set_widget_name("note-cards");
    cards.set_visible(false);
    let body = gtk::Box::new(gtk::Orientation::Vertical, 10);
    body.set_margin_start(12);
    body.set_margin_end(12);
    body.set_margin_top(8);
    body.set_margin_bottom(16);
    body.append(&card);
    body.append(status_row);
    body.append(&cards);
    body.append(marks);
    let scroll = gtk::ScrolledWindow::builder().child(&body).hscrollbar_policy(gtk::PolicyType::Never).propagate_natural_height(true).min_content_height(260).vexpand(true).build();
    let print = gtk::Button::from_icon_name("document-print-symbolic");
    print.add_css_class("flat");
    print.set_valign(gtk::Align::Center);
    print.set_widget_name("notes-print");
    print.set_tooltip_text(Some(&t("Print these notes")));
    print.update_property(&[gtk::accessible::Property::Label(&t("Print these notes"))]);
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    head.append(&print);
    Parts { body: scroll.upcast(), head, editor, about, arrow, note_ref, menu, range, steps, whole, done, cards, print }
}

/// What its buttons do.
pub(super) fn wire(r: &Rc<Reader>) {
    let w = Rc::downgrade(r);
    let plus = note_about::plus(&r.ctx, move || {
        let r = w.upgrade()?;
        let (book, chapter, verse) = r.note_here();
        Some(note_about::Place { book, chapter, verse, study: r.current_study().map(|s| s.name) })
    });
    r.note_head.append(&plus);
    let w = Rc::downgrade(r);
    r.note_print.connect_clicked(move |_| {
        if let Some(r) = w.upgrade() {
            r.print_notes(None);
        }
    });
    let w = Rc::downgrade(r);
    r.note_about.connect_clicked(move |_| {
        if let Some(r) = w.upgrade() {
            r.note_range.set_reveal_child(!r.note_range.reveals_child());
            r.fill_range();
            r.mark_notes();
        }
    });
    let w = Rc::downgrade(r);
    r.note_done.connect_clicked(move |_| {
        if let Some(r) = w.upgrade() {
            r.note_range.set_reveal_child(false);
            r.mark_notes();
            r.note_view.grab_focus();
        }
    });
    let w = Rc::downgrade(r);
    r.note_whole.connect_clicked(move |_| {
        if let Some(r) = w.upgrade() {
            r.put_note_on(About::Chapter);
        }
    });
    for (i, s) in r.note_steps.iter().enumerate() {
        for (b, by) in [(&s.0, -1), (&s.2, 1)] {
            let w = Rc::downgrade(r);
            b.connect_clicked(move |_| {
                if let Some(r) = w.upgrade() {
                    r.step_range(i, by);
                }
            });
        }
    }
    // before the verses' own: a press on an end isn't one on its verse
    let drag = gtk::GestureDrag::new();
    drag.set_name(Some("note-ends"));
    drag.set_propagation_phase(gtk::PropagationPhase::Capture);
    let from = Rc::new(Cell::new(None::<(usize, f64)>));
    let (w, f) = (Rc::downgrade(r), from.clone());
    drag.connect_drag_begin(move |g, x, y| {
        f.set(w.upgrade().and_then(|r| r.end_at(x, y)).map(|i| (i, y)));
        g.set_state(if f.get().is_some() { gtk::EventSequenceState::Claimed } else { gtk::EventSequenceState::Denied });
    });
    let (w, f) = (Rc::downgrade(r), from.clone());
    drag.connect_drag_update(move |_, _, by| {
        if let (Some(r), Some((i, y))) = (w.upgrade(), f.get()) {
            r.drag_to(i, y + by);
        }
    });
    let w = Rc::downgrade(r);
    drag.connect_drag_end(move |_, _, _| {
        let Some(r) = w.upgrade().filter(|_| from.take().is_some()) else { return };
        if let Some((a, b)) = r.note_drag.take() {
            r.put_note_on(About::Verses(a, b));
        }
        r.fill_range();
        r.mark_notes();
    });
    r.list.add_controller(drag);
    let (w, w2) = (Rc::downgrade(r), Rc::downgrade(r));
    r.note_menu.append(&note_about::more(
        &t("More about this note"),
        vec![
            (t("Print…"), "note-print-one", Box::new(move || {
                if let Some(r) = w.upgrade() {
                    r.print_notes(None);
                }
            })),
            (t("Remove Note"), "note-remove", Box::new(move || {
                if let Some(r) = w2.upgrade() {
                    let at = r.note_at.borrow().clone();
                    if let Some(at) = at {
                        r.flush_note();
                        let at = r.note_at.borrow().clone().unwrap_or(at);
                        let words = r.note_had.borrow().clone();
                        r.remove_note(&at, &words);
                    }
                }
            })),
        ],
    ));
    let w = Rc::downgrade(r);
    r.ctx.set_ask_note(move |a| {
        if let Some(r) = w.upgrade() {
            r.ask_note(a);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Another computer adds and takes notes while one is open here.
    #[test]
    fn a_note_is_found_again_by_its_words() {
        let on = About::Verses(14, 18);
        let mut n = ChapterNotes::default();
        for t in ["one", "two", "three"] {
            n.add(on, t);
        }
        let at = |nth| At::new("John", 3, on, nth);
        assert_eq!(place(&n, &at(1), "two"), Some(1));
        assert_eq!(n.take(on, 0).as_deref(), Some("one"));
        assert_eq!((place(&n, &at(1), "two"), place(&n, &at(2), "three")), (Some(0), Some(1)));
        // changed there: the one in its place, whose words are kept beside yours
        assert_eq!(place(&n, &at(1), "two, as it was"), Some(1));
        assert_eq!(place(&n, &at(2), ""), None, "a new one has no place yet");
    }
}
