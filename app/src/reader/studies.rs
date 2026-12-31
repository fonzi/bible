//! Studies in the reader: the study's name at the start of the tabs (a
//! click, or Ctrl+Shift+S, opens the switcher), keeping the tabs as a
//! study, and opening one.

use super::*;
use crate::studies::{self, Study, RECENT};
use crate::tabs::{Tab, Tabs};

impl Reader {
    fn notes_dir(&self) -> std::path::PathBuf {
        self.ctx.config.borrow().notes_dir.clone()
    }

    /// The study the tabs belong to, if it's still there.
    pub(super) fn current_study(&self) -> Option<Study> {
        let name = self.ctx.config.borrow().current_study.clone();
        if name.is_empty() {
            return None;
        }
        studies::load(&self.notes_dir(), &name)
    }

    /// The tabs as they are now, one at least.
    fn tabs_now(&self) -> Tabs {
        self.sync_tab();
        let t = self.tabs.borrow().clone();
        if t.is_empty() {
            Tabs::new(vec![self.snapshot()], 0)
        } else {
            t
        }
    }

    /// The open study with the tabs as they are now, if they show something
    /// else than it was kept with. A study changes only when you say so.
    pub(super) fn changed_study(&self) -> Option<Study> {
        let mut s = self.current_study()?;
        let t = self.tabs_now();
        let what = |t: &[Tab]| t.iter().map(|t| (t.book.clone(), t.chapter, t.bible.clone(), t.side_by_side.then(|| (t.parallel.clone(), t.more.clone())), t.commentary.clone())).collect::<Vec<_>>();
        if what(&s.tabs) == what(&t.items) {
            return None;
        }
        s.active = t.active;
        s.tabs = t.items.into_iter().map(|t| Tab { beside: false, ..t }).collect();
        Some(s)
    }

    /// "Save changes": it keeps the tabs as they are now instead.
    pub(super) fn update_study(&self) {
        match self.changed_study() {
            Some(s) => self.put_study(&s),
            None => self.ctx.toast(&crate::i18n::t("This study is already as you have it")),
        }
        for t in &mut self.tabs.borrow_mut().items {
            t.beside = false;
        }
        self.save_tabs();
        self.fill_tabs();
    }

    /// Ctrl+S: keeps the open study as it is now, or these tabs as a new one.
    pub fn save_study(&self) {
        if self.current_study().is_some() {
            self.update_study();
        } else {
            self.open_keep_dialog(false);
        }
    }

    fn put_study(&self, s: &Study) {
        match studies::save(&self.notes_dir(), s) {
            Ok(_) => self.ctx.toast(&format!("{} “{}”", crate::i18n::t("Updated"), s.name)),
            Err(e) => self.ctx.toast(&format!("Couldn't keep it: {e}")),
        }
        self.ctx.refresh_one("studies");
    }

    /// Keeps the tabs as a study under this name and colour.
    pub fn keep_study(&self, name: &str, colour: &str) -> std::io::Result<()> {
        let mut t = self.tabs_now();
        for t in &mut t.items {
            t.beside = false;
        }
        let s = Study { name: name.trim().to_string(), colour: colour.to_string(), tabs: t.items.clone(), active: t.active, opened: crate::clock::today().format("%Y-%m-%d").to_string() };
        studies::save(&self.notes_dir(), &s)?;
        *self.tabs.borrow_mut() = t;
        self.ctx.config.borrow_mut().current_study = s.name.clone();
        self.save_tabs();
        self.fill_tabs();
        self.ctx.refresh_one("studies");
        Ok(())
    }

    /// Opens a study: its tabs replace these. If these were another study's
    /// and had moved on, that one stays as it was kept, with a way to keep
    /// what was open instead.
    pub fn open_study(&self, name: &str) {
        let left = self.changed_study();
        let Some(mut s) = studies::load(&self.notes_dir(), name) else { return };
        if s.tabs.is_empty() {
            s.tabs.push(self.snapshot());
        }
        let tabs = Tabs::new(s.tabs.clone(), s.active);
        let front = tabs.items[tabs.active].clone();
        *self.tabs.borrow_mut() = tabs;
        self.ctx.config.borrow_mut().current_study = s.name.clone();
        self.apply(&front);
        self.land();
        s.opened = crate::clock::today().format("%Y-%m-%d").to_string();
        let _ = studies::save(&self.notes_dir(), &s);
        self.save_tabs();
        self.fill_tabs();
        self.ctx.refresh_one("studies");
        // and say where you are now, unless there's more to say: that would wait
        if left.is_none() {
            self.ctx.toast(&format!("{} · {}", s.name, s.summary(&|n| self.ctx.short_name(n))));
        }
        if let Some(l) = left {
            let w = self.me.borrow().clone();
            // the same one opened again: as it was kept, with the way back to
            // what you'd changed
            let again = l.name == name;
            let (say, act) = if again { ("is open as you kept it", "Bring Back My Changes") } else { ("stays as you kept it", "Update It") };
            self.ctx.toast_action(&format!("“{}” {}", l.name, crate::i18n::t(say)), &crate::i18n::t(act), move || {
                if let Some(r) = w.upgrade() {
                    r.put_study(&l);
                    if again {
                        r.open_study(&l.name);
                    }
                }
            });
        }
    }

    /// The study's name, first in the row of tabs.
    pub(super) fn study_chip(&self, s: &Study) -> gtk::Button {
        let b = gtk::Button::new();
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 7);
        row.append(&studies::swatch(&s.colour, 14));
        let l = gtk::Label::new(Some(&s.name));
        l.set_ellipsize(gtk::pango::EllipsizeMode::End);
        let most = if self.narrow.get() { 8 } else { 22 };
        l.set_max_width_chars(most);
        l.set_width_chars((s.name.chars().count() as i32).min(most.min(14)));
        row.append(&l);
        b.set_child(Some(&row));
        b.add_css_class("study-chip");
        b.set_widget_name("study-chip");
        b.set_tooltip_text(Some(&format!("{} (Ctrl+Shift+S)", crate::i18n::t("Switch study"))));
        b.update_property(&[gtk::accessible::Property::Label(&format!("{}, {}", s.name, crate::i18n::t("switch study")))]);
        let w = self.me.borrow().clone();
        b.connect_clicked(move |_| {
            if let Some(r) = w.upgrade() {
                r.open_switcher();
            }
        });
        b
    }

    /// The switcher: the most recent studies, to open one; with none yet,
    /// a name and a colour to keep these tabs as one.
    pub fn open_switcher(&self) {
        let dir = self.notes_dir();
        let all = studies::list(&dir);
        let current = self.ctx.config.borrow().current_study.clone();
        if all.is_empty() {
            self.open_keep_dialog(true);
            return;
        }
        let dialog = adw::Dialog::builder().title(crate::i18n::t("Switch study")).content_width(520).build();
        dialog.set_widget_name("study-switcher");
        let col = gtk::Box::new(gtk::Orientation::Vertical, 14);
        col.set_margin_top(6);
        col.set_margin_bottom(18);
        col.set_margin_start(18);
        col.set_margin_end(18);
        let find = gtk::SearchEntry::builder().placeholder_text(crate::i18n::t("Type to find a study")).build();
        find.set_widget_name("study-find");
        let cards = gtk::Box::new(gtk::Orientation::Vertical, 2);
        cards.set_widget_name("study-rows");
        let none = gtk::Label::new(Some(&crate::i18n::t("No study by that name")));
        none.add_css_class("dim-label");
        none.set_margin_top(12);
        none.set_margin_bottom(12);
        let more = gtk::Button::with_label(&format!("{} ({})…", crate::i18n::t("All Studies"), all.len()));
        more.add_css_class("flat");
        more.set_halign(gtk::Align::Center);
        // only when there are more than are shown
        more.set_visible(all.len() > RECENT);
        col.append(&find);
        col.append(&cards);
        col.append(&none);
        col.append(&more);
        let tv = adw::ToolbarView::new();
        tv.add_top_bar(&adw::HeaderBar::new());
        // scrolls rather than ever being taller than the window
        tv.set_content(Some(&gtk::ScrolledWindow::builder().child(&col).hscrollbar_policy(gtk::PolicyType::Never).propagate_natural_height(true).build()));
        dialog.set_child(Some(&tv));
        // which card is picked; the next study after this one to begin with
        let shown: Rc<RefCell<Vec<Study>>> = Rc::new(RefCell::new(vec![]));
        let picked = Rc::new(Cell::new(0usize));
        // opening one, by a click or by Return
        let choose: Rc<dyn Fn(&str)> = {
            let (dialog, w) = (dialog.downgrade(), self.me.borrow().clone());
            Rc::new(move |name| {
                if let Some(d) = dialog.upgrade() {
                    d.close();
                }
                if let Some(r) = w.upgrade() {
                    r.open_study(name);
                }
            })
        };
        let draw: Rc<dyn Fn()> = {
            let (cards, shown, picked, find, none, choose) = (cards.clone(), shown.clone(), picked.clone(), find.clone(), none.clone(), choose.clone());
            let (all, current) = (all.clone(), current.clone());
            Rc::new(move || {
                while let Some(c) = cards.first_child() {
                    cards.remove(&c);
                }
                let list: Vec<Study> = studies::find(&all, &find.text()).into_iter().take(RECENT).cloned().collect();
                if picked.get() >= list.len() {
                    picked.set(0);
                }
                for (i, s) in list.iter().enumerate() {
                    let row = study_row(s, &current);
                    if i == picked.get() {
                        row.add_css_class("picked");
                    }
                    let (go, name) = (choose.clone(), s.name.clone());
                    row.connect_clicked(move |_| go(&name));
                    cards.append(&row);
                }
                none.set_visible(list.is_empty());
                *shown.borrow_mut() = list;
            })
        };
        // start on the study after this one: what you most likely want
        let start = all.iter().position(|s| s.name == current).map(|i| (i + 1) % all.len().min(RECENT)).unwrap_or(0);
        picked.set(start);
        draw();
        let d = draw.clone();
        find.connect_search_changed(move |_| d());
        let step = {
            let (picked, shown, draw) = (picked.clone(), shown.clone(), draw.clone());
            move |by: i32| {
                let n = shown.borrow().len().max(1) as i32;
                picked.set((picked.get() as i32 + by).rem_euclid(n) as usize);
                draw();
            }
        };
        let go = {
            let (shown, picked, draw, choose) = (shown.clone(), picked.clone(), draw.clone(), choose.clone());
            move || {
                // the search box waits a moment after a letter: don't
                draw();
                let name = shown.borrow().get(picked.get()).map(|s| s.name.clone());
                if let Some(n) = name {
                    choose(&n);
                }
            }
        };
        let go = Rc::new(go);
        let g = go.clone();
        find.connect_activate(move |_| g());
        let (d, c) = (dialog.clone(), self.ctx.clone());
        more.connect_clicked(move |_| {
            d.close();
            c.go("studies");
        });
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let step = Rc::new(step);
        let d = dialog.clone();
        let esc = move || {
            d.close();
        };
        let rt = self.root.clone();
        keys.connect_key_pressed(move |_, key, _, state| {
            use gtk::gdk::{Key, ModifierType};
            let ctrl_shift = state.contains(ModifierType::CONTROL_MASK | ModifierType::SHIFT_MASK);
            match key {
                Key::Right | Key::Down => step(1),
                Key::Left | Key::Up => step(-1),
                Key::S | Key::s if ctrl_shift => step(1),
                Key::Return | Key::KP_Enter => {
                    // a button under the keyboard does what it says
                    if let Some(b) = rt.root().and_then(|r| r.focus()).and_downcast::<gtk::Button>() {
                        b.emit_clicked();
                        return gtk::glib::Propagation::Stop;
                    }
                    go()
                }
                // even from the search box, Esc stays here
                Key::Escape => esc(),
                _ => return gtk::glib::Propagation::Proceed,
            }
            gtk::glib::Propagation::Stop
        });
        dialog.add_controller(keys);
        dialog.present(Some(&self.root));
        find.grab_focus();
    }

    /// "Keep these tabs as a study": a name (the passage, to begin with) and
    /// a colour. `none_yet` says so when there are no studies at all.
    pub fn open_keep_dialog(&self, none_yet: bool) {
        let dir = self.notes_dir();
        let t = self.tabs_now();
        let title = if none_yet { crate::i18n::t("Keep your first study") } else { crate::i18n::t("Keep these tabs as a study") };
        let dialog = adw::Dialog::builder().title(&title).content_width(520).content_height(390).build();
        dialog.set_widget_name("study-keep");
        let col = gtk::Box::new(gtk::Orientation::Vertical, 12);
        col.set_margin_top(6);
        col.set_margin_bottom(20);
        col.set_margin_start(24);
        col.set_margin_end(24);
        let what = gtk::Label::new(Some(&format!(
            "{} {}. {}",
            crate::i18n::t("Keep what's open now as a study:"),
            t.items.iter().map(Tab::label).collect::<Vec<_>>().join(", "),
            crate::i18n::t("Give it a name, and come back to it any time.")
        )));
        what.set_wrap(true);
        what.set_xalign(0.0);
        let name = gtk::Entry::builder().text(studies::default_name(&dir, &t.items)).activates_default(true).build();
        name.set_widget_name("study-name");
        name.update_property(&[gtk::accessible::Property::Label("Name")]);
        let name_l = gtk::Label::new(Some(&crate::i18n::t("Name")));
        name_l.set_xalign(0.0);
        name_l.add_css_class("heading");
        let colour = Rc::new(RefCell::new(studies::next_colour(&dir).to_string()));
        let c2 = colour.clone();
        let picker = studies::colour_picker(&colour.borrow(), &self.ctx.config.borrow().made_colours(), move |hex| *c2.borrow_mut() = hex.to_string());
        let colour_l = gtk::Label::new(Some(&crate::i18n::t("Colour")));
        colour_l.set_xalign(0.0);
        colour_l.add_css_class("heading");
        let foot = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        foot.set_halign(gtk::Align::End);
        let not_now = gtk::Button::with_label(&crate::i18n::t("Not Now"));
        let keep = gtk::Button::with_label(&crate::i18n::t("Keep as a Study"));
        keep.add_css_class("suggested-action");
        keep.set_widget_name("study-keep-go");
        foot.append(&not_now);
        foot.append(&keep);
        for w in [what.upcast_ref::<gtk::Widget>(), name_l.upcast_ref(), name.upcast_ref(), colour_l.upcast_ref(), picker.upcast_ref()] {
            col.append(w);
        }
        let tv = adw::ToolbarView::new();
        tv.add_top_bar(&adw::HeaderBar::new());
        // always in view, however much is open above them
        foot.set_margin_top(6);
        foot.set_margin_bottom(20);
        foot.set_margin_end(24);
        tv.add_bottom_bar(&foot);
        tv.set_content(Some(&gtk::ScrolledWindow::builder().child(&col).hscrollbar_policy(gtk::PolicyType::Never).propagate_natural_height(true).build()));
        dialog.set_child(Some(&tv));
        let d = dialog.clone();
        not_now.connect_clicked(move |_| {
            d.close();
        });
        let (go_b, over) = (keep.clone(), Rc::new(RefCell::new(String::new())));
        let (b2, o2, first) = (keep.clone(), over.clone(), keep.label().unwrap_or_default());
        name.connect_changed(move |_| {
            o2.borrow_mut().clear();
            b2.set_label(&first);
        });
        let (d, w, n) = (dialog.clone(), self.me.borrow().clone(), name.clone());
        let go = Rc::new(move || {
            let Some(r) = w.upgrade() else { return };
            let title = n.text().trim().to_string();
            if title.is_empty() {
                n.grab_focus();
                return;
            }
            // the name of one you have: said, and a second press replaces it
            if studies::taken(&r.notes_dir(), &title) && *over.borrow() != title {
                r.ctx.toast(&format!("{} “{title}”", crate::i18n::t("There's already a study called")));
                go_b.set_label(&crate::i18n::t("Replace It"));
                *over.borrow_mut() = title;
                n.grab_focus();
                return;
            }
            match r.keep_study(&title, &colour.borrow()) {
                Ok(()) => {
                    d.close();
                    r.ctx.toast(&format!("{} “{title}”", crate::i18n::t("Kept as")));
                }
                Err(e) => r.ctx.toast(&format!("Couldn't keep it: {e}")),
            }
        });
        let g = go.clone();
        keep.connect_clicked(move |_| g());
        name.connect_activate(move |_| go());
        dialog.present(Some(&self.root));
        name.grab_focus();
    }

    /// Ctrl+Shift+S, New study under the plus, and the Studies page's
    /// ways in.
    pub(super) fn wire_studies(self: &Rc<Self>) {
        let keys = gtk::ShortcutController::new();
        keys.set_scope(gtk::ShortcutScope::Managed);
        let w = Rc::downgrade(self);
        keys.add_shortcut(gtk::Shortcut::new(
            gtk::ShortcutTrigger::parse_string("<Control><Shift>s"),
            Some(gtk::CallbackAction::new(move |_, _| {
                if let Some(r) = w.upgrade() {
                    r.open_switcher();
                }
                gtk::glib::Propagation::Stop
            })),
        ));
        // Ctrl+S saves, as everywhere: it did nothing here
        let w = Rc::downgrade(self);
        keys.add_shortcut(gtk::Shortcut::new(
            gtk::ShortcutTrigger::parse_string("<Control>s"),
            Some(gtk::CallbackAction::new(move |_, _| {
                if let Some(r) = w.upgrade() {
                    r.save_study();
                }
                gtk::glib::Propagation::Stop
            })),
        ));
        self.root.add_controller(keys);
        {
            let menu = &self.plus_box;
            let b = gtk::Button::new();
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            row.append(&gtk::Image::from_icon_name("view-paged-symbolic"));
            let l = gtk::Label::new(Some(&crate::i18n::t("New study…")));
            l.set_xalign(0.0);
            row.append(&l);
            b.set_child(Some(&row));
            b.add_css_class("flat");
            b.set_widget_name("menu-keep-study");
            b.set_tooltip_text(Some(&crate::i18n::t("Starts with what you have open")));
            let w = Rc::downgrade(self);
            b.connect_clicked(move |b| {
                if let Some(p) = b.ancestor(gtk::Popover::static_type()).and_downcast::<gtk::Popover>() {
                    p.popdown();
                }
                if let Some(r) = w.upgrade() {
                    r.open_keep_dialog(false);
                }
            });
            match menu.first_child() {
                Some(first) => menu.insert_child_after(&b, Some(&first)),
                None => menu.append(&b),
            }
            // and a note, on the verse you're at
            let n = gtk::Button::new();
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            row.append(&gtk::Image::from_icon_name("document-edit-symbolic"));
            row.append(&gtk::Label::builder().label(crate::i18n::t("New note")).xalign(0.0).build());
            n.set_child(Some(&row));
            n.add_css_class("flat");
            n.set_widget_name("menu-new-note");
            n.set_tooltip_text(Some(&crate::i18n::t("On the verse you’re at")));
            let w = Rc::downgrade(self);
            n.connect_clicked(move |b| {
                if let Some(p) = b.ancestor(gtk::Popover::static_type()).and_downcast::<gtk::Popover>() {
                    p.popdown();
                }
                if let Some(r) = w.upgrade().filter(|r| r.state.borrow().chapter > 0) {
                    let v = r.state.borrow().sel.max(1);
                    r.open_note(v);
                }
            });
            menu.append(&n);
        }
        let w = Rc::downgrade(self);
        self.ctx.set_open_study(move |name| {
            if let Some(r) = w.upgrade() {
                r.open_study(name);
            }
        });
        let w = Rc::downgrade(self);
        self.ctx.set_keep_study(move || {
            if let Some(r) = w.upgrade() {
                r.open_keep_dialog(false);
            }
        });
    }
}

/// A study in the switcher: its colour, its name, what it's open at, and
/// when it was last opened.
fn study_row(s: &Study, current: &str) -> gtk::Button {
    let line = |text: &str, class: &str| {
        let l = gtk::Label::new(Some(text));
        l.set_xalign(0.0);
        l.set_ellipsize(gtk::pango::EllipsizeMode::End);
        l.add_css_class(class);
        l
    };
    let words = gtk::Box::new(gtk::Orientation::Vertical, 2);
    words.set_hexpand(true);
    words.append(&line(&s.name, "heading"));
    let at = s.passages_once();
    words.append(&line(&at, "dim-label"));
    let when = if s.name == current { crate::i18n::t("Open now") } else { s.when(crate::clock::today()) };
    let when = line(&when, "dim-label");
    when.add_css_class("caption");
    when.set_ellipsize(gtk::pango::EllipsizeMode::None);
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let dot = studies::swatch(&s.colour, 14);
    dot.set_valign(gtk::Align::Center);
    row.append(&dot);
    row.append(&words);
    row.append(&when);
    let b = gtk::Button::builder().child(&row).css_classes(["flat", "study-row"]).build();
    b.update_property(&[gtk::accessible::Property::Label(&format!("{}, {at}, {}", s.name, when.text()))]);
    b
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{ctx, find_named, gtk_test};

    fn scratch(c: &Rc<Ctx>) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("bible-reader-studies-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let mut cfg = c.config.borrow_mut();
        cfg.notes_dir = d.clone();
        cfg.tabs.clear();
        cfg.current_study.clear();
        d
    }

    #[test]
    fn tabs_are_kept_as_a_study_and_come_back_when_it_opens() {
        gtk_test(|| {
            let c = ctx();
            let dir = scratch(&c);
            let r = Reader::new(&c);
            r.open(&Ref::new("John", 3, 0));
            r.new_tab();
            r.open(&Ref::new("Num", 21, 0));
            r.keep_study("Sunday: so loved", "#E69F00").unwrap();
            assert!(find_named(r.under.tabs_box.upcast_ref(), "study-chip").is_some(), "the study's name starts the row");
            let s = studies::load(&dir, "Sunday: so loved").unwrap();
            assert_eq!(s.passages(), ["John 3", "Numbers 21"]);
            // another study: one tab, kept from Isaiah (leaving this one as it is)
            c.config.borrow_mut().current_study.clear();
            *r.tabs.borrow_mut() = Tabs::default();
            r.open(&Ref::new("Isa", 9, 0));
            r.keep_study("Advent", "#CC79A7").unwrap();
            assert!(r.under.tabs_row.is_visible(), "a study shows its row, one tab or more");
            // back to the first: its tabs, its passage in front
            r.open_study("Sunday: so loved");
            assert_eq!(r.tabs.borrow().items.iter().map(Tab::label).collect::<Vec<_>>(), ["John 3", "Numbers 21"]);
            assert_eq!(c.config.borrow().current_study, "Sunday: so loved");
            // and Advent kept where it was
            assert_eq!(studies::load(&dir, "Advent").unwrap().passages(), ["Isaiah 9"]);
            c.config.borrow_mut().tabs.clear();
            c.config.borrow_mut().current_study.clear();
            c.save_config();
            let _ = std::fs::remove_dir_all(&dir);
        });
    }

    #[test]
    fn a_study_stays_as_it_was_kept() {
        gtk_test(|| {
            let c = ctx();
            let dir = scratch(&c);
            let r = Reader::new(&c);
            let labels = |r: &Reader| r.tabs.borrow().items.iter().map(Tab::label).collect::<Vec<_>>();
            r.open(&Ref::new("John", 3, 0));
            r.keep_study("Thursday", "#E69F00").unwrap();
            // a search's verse opens beside it, and so does the next one
            c.open_ref(&Ref::new("1Pet", 1, 3));
            assert_eq!(labels(&r), ["John 3", "1 Peter 1"]);
            c.open_ref(&Ref::new("Ezek", 36, 25));
            assert_eq!(labels(&r), ["John 3", "Ezekiel 36"], "one tab for them all");
            // Back goes to the passage it was opened from
            c.trail_back();
            assert_eq!(r.state.borrow().book, "1Pet");
            // reading on in the study's own tab leaves the study alone too
            r.select_tab(0);
            r.step_chapter(1);
            c.move_to(&Ref::new("Gen", 1, 0));
            assert_eq!(labels(&r)[0], "Genesis 1", "the passage menu moves this tab");
            assert_eq!(studies::load(&dir, "Thursday").unwrap().passages(), ["John 3"]);
            r.open_study("Thursday");
            assert_eq!(labels(&r), ["John 3"], "as it was kept");
            assert_eq!((r.state.borrow().book.clone(), r.state.borrow().chapter), ("John".into(), 3));
            // until you say otherwise
            c.open_ref(&Ref::new("1Pet", 1, 3));
            let save = || find_named(r.root.upcast_ref(), "study-save").and_downcast::<gtk::Button>();
            save().expect("Save changes, beside its name").emit_clicked();
            for _ in 0..20 {
                crate::testutil::pump();
            }
            assert!(save().is_none(), "nothing to save now");
            assert_eq!(studies::load(&dir, "Thursday").unwrap().passages(), ["John 3", "1 Peter 1"]);
            assert!(r.tabs.borrow().items.iter().all(|t| !t.beside), "part of it now");
            assert!(r.changed_study().is_none());
            // with no study, a link opens where you are, as ever
            c.config.borrow_mut().current_study.clear();
            *r.tabs.borrow_mut() = Tabs::default();
            c.open_ref(&Ref::new("Rom", 8, 0));
            assert!(r.tabs.borrow().is_empty());
            c.config.borrow_mut().tabs.clear();
            c.save_config();
            let _ = std::fs::remove_dir_all(&dir);
        });
    }

    #[test]
    fn the_switcher_offers_to_keep_one_when_there_are_none() {
        gtk_test(|| {
            let c = ctx();
            let dir = scratch(&c);
            let r = Reader::new(&c);
            r.open(&Ref::new("John", 3, 0));
            assert!(find_named(r.root.upcast_ref(), "menu-keep-study").is_some(), "under the plus");
            let card = study_row(&Study { name: "Romans".into(), colour: "#009E73".into(), tabs: vec![Tab { book: "Rom".into(), chapter: 3, ..Default::default() }], active: 0, opened: "2026-12-01".into() }, "");
            assert!(crate::testutil::has_text(card.upcast_ref(), "Romans 3"));
            assert!(studies::list(&dir).is_empty());
            let _ = std::fs::remove_dir_all(&dir);
        });
    }

    /// The dialog named `name`, wherever it was presented.
    fn dialog(name: &str) -> Option<gtk::Widget> {
        for _ in 0..10 {
            crate::testutil::pump();
        }
        gtk::Window::list_toplevels().into_iter().find_map(|w| crate::testutil::find_named(&w, name))
    }

    /// Until `done`, or two seconds (the search box waits a moment before it searches).
    fn settle(done: impl Fn() -> bool) {
        for _ in 0..200 {
            if done() {
                return;
            }
            crate::testutil::pump();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    fn click(root: &gtk::Widget, name: &str) {
        find_named(root, name).and_downcast::<gtk::Button>().unwrap_or_else(|| panic!("{name}")).emit_clicked();
        for _ in 0..10 {
            crate::testutil::pump();
        }
    }

    #[test]
    fn the_keep_dialog_names_a_study_and_won_t_take_a_name_twice() {
        gtk_test(|| {
            let c = ctx();
            let dir = scratch(&c);
            let r = Reader::new(&c);
            let win = crate::testutil::in_window(&r.root);
            r.open(&Ref::new("John", 3, 0));
            r.open_keep_dialog(true);
            let d = dialog("study-keep").expect("the keep dialog");
            assert!(crate::testutil::has_text(&d, "John 3"), "it says what's open");
            let name = find_named(&d, "study-name").and_downcast::<gtk::Entry>().unwrap();
            assert!(!name.text().is_empty(), "a name to begin with");
            // no name: nothing is kept
            name.set_text("  ");
            click(&d, "study-keep-go");
            assert!(studies::list(&dir).is_empty());
            name.set_text("Nicodemus");
            click(&d, "study-keep-go");
            assert_eq!(studies::list(&dir).iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Nicodemus"]);
            // the same name again is refused
            r.open_keep_dialog(false);
            let d = dialog("study-keep").unwrap();
            let name = find_named(&d, "study-name").and_downcast::<gtk::Entry>().unwrap();
            name.set_text("Nicodemus");
            name.emit_activate();
            for _ in 0..10 {
                crate::testutil::pump();
            }
            assert_eq!(studies::list(&dir).len(), 1);
            // a second press replaces it with what's open now
            assert_eq!(find_named(&d, "study-keep-go").and_downcast::<gtk::Button>().unwrap().label().as_deref(), Some("Replace It"));
            r.open(&Ref::new("John", 7, 0));
            click(&d, "study-keep-go");
            assert_eq!(studies::list(&dir).len(), 1);
            assert_eq!(studies::load(&dir, "Nicodemus").unwrap().passages(), ["John 7"]);
            c.config.borrow_mut().tabs.clear();
            c.config.borrow_mut().current_study.clear();
            win.close();
            let _ = std::fs::remove_dir_all(&dir);
        });
    }

    #[test]
    fn the_switcher_opens_the_study_after_this_one_or_the_one_found() {
        gtk_test(|| {
            let c = ctx();
            let dir = scratch(&c);
            let r = Reader::new(&c);
            let win = crate::testutil::in_window(&r.root);
            r.open(&Ref::new("Isa", 9, 0));
            r.keep_study("Advent", "#CC79A7").unwrap();
            c.config.borrow_mut().current_study.clear();
            *r.tabs.borrow_mut() = Tabs::default();
            r.open(&Ref::new("Rom", 8, 0));
            r.keep_study("Romans", "#009E73").unwrap();
            // in Romans now: the switcher starts on the other one
            r.open_switcher();
            let d = dialog("study-switcher").expect("the switcher");
            let picked = |d: &gtk::Widget| crate::testutil::descendants(d).into_iter().find(|w| w.has_css_class("picked")).and_downcast::<gtk::Button>();
            let says = |d: &gtk::Widget| picked(d).map(|b| crate::testutil::label_texts(b.upcast_ref())[0].clone());
            assert_eq!(says(&d).as_deref(), Some("Advent"));
            picked(&d).unwrap().emit_clicked();
            assert_eq!(c.config.borrow().current_study, "Advent");
            assert_eq!(r.tabs.borrow().items[0].book, "Isa");
            // typing finds one, Return opens it
            r.open_switcher();
            let d = dialog("study-switcher").unwrap();
            let find = find_named(&d, "study-find").and_downcast::<gtk::SearchEntry>().unwrap();
            find.set_text("rom");
            settle(|| says(&d).as_deref() == Some("Romans"));
            find.emit_activate();
            for _ in 0..10 {
                crate::testutil::pump();
            }
            assert_eq!(c.config.borrow().current_study, "Romans");
            // nothing found: nothing to open
            r.open_switcher();
            let d = dialog("study-switcher").unwrap();
            let find = find_named(&d, "study-find").and_downcast::<gtk::SearchEntry>().unwrap();
            find.set_text("zzz");
            settle(|| picked(&d).is_none());
            assert!(picked(&d).is_none() && crate::testutil::has_text(&d, "No study by that name"));
            d.downcast_ref::<adw::Dialog>().map(|d| d.close());
            c.config.borrow_mut().tabs.clear();
            c.config.borrow_mut().current_study.clear();
            c.save_config();
            win.close();
            let _ = std::fs::remove_dir_all(&dir);
        });
    }

    /// The owner pressed it six times in one evening (his log), and it did
    /// nothing.
    #[test]
    fn ctrl_s_keeps_a_new_study_and_then_saves_over_it() {
        gtk_test(|| {
            let c = ctx();
            let dir = scratch(&c);
            let r = Reader::new(&c);
            let win = crate::testutil::in_window(&r.root);
            r.open(&Ref::new("Rom", 8, 0));
            r.save_study();
            let d = dialog("study-keep").expect("no study yet: asks for a name");
            d.downcast_ref::<adw::Dialog>().map(|d| d.close());
            r.keep_study("Romans", "#009E73").unwrap();
            r.open(&Ref::new("Rom", 9, 0));
            r.save_study();
            assert_eq!(studies::load(&dir, "Romans").unwrap().tabs[0].chapter, 9, "saved over it");
            assert_eq!(studies::list(&dir).len(), 1);
            c.config.borrow_mut().tabs.clear();
            c.config.borrow_mut().current_study.clear();
            c.save_config();
            win.close();
            let _ = std::fs::remove_dir_all(&dir);
        });
    }
}
