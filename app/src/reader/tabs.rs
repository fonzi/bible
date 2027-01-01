//! The reader's tabs: each keeps its own passage, its Bibles and its trail.
//! The row of tabs shows once there are two; a lone tab is the reader as
//! it always was.

use super::*;
/// About what a tab takes, with its verse and its ×.
const TAB_WIDTH: i32 = 165;

use crate::tabs::{Tab, Tabs, SHOWN, SHOWN_PLAYING};

pub(super) fn osis(r: &Ref) -> String {
    r.uri().trim_start_matches("bible://").to_string()
}

impl Reader {
    /// What the reader shows now, as a tab.
    pub(super) fn snapshot(&self) -> Tab {
        let st = self.state.borrow();
        let c = self.ctx.config.borrow();
        Tab {
            book: st.book.clone(),
            chapter: st.chapter,
            verse: st.sel,
            bible: c.bible.clone(),
            parallel: c.parallel.clone(),
            side_by_side: self.par_toggle.is_active(),
            more: c.beside_more.clone(),
            commentary: c.commentary.clone(),
            seen: None,
            trail: self.ctx.trail.borrow().items().iter().map(osis).collect(),
            beside: self.tabs.try_borrow().ok().and_then(|t| t.items.get(t.active).map(|t| t.beside)).unwrap_or(false),
        }
    }

    pub(super) fn save_tabs(&self) {
        {
            let t = self.tabs.borrow();
            let mut c = self.ctx.config.borrow_mut();
            c.tabs = t.items.clone();
            c.active_tab = t.active;
        }
        // (a study they came from keeps what it was kept with: see studies.rs)
        self.ctx.save_config();
    }

    /// Opens a passage a link, a search or another page asked for. In a
    /// study's own tab it opens in a tab beside it, one for them all, so the
    /// study's passage stays where it is.
    pub(super) fn open_asked(&self, r: &Ref) {
        let bible = self.ctx.bible_wanted.take().filter(|b| *b != self.ctx.config.borrow().bible);
        let own = !self.ctx.config.borrow().current_study.is_empty() && self.tabs.borrow().items.get(self.tabs.borrow().active).is_some_and(|t| !t.beside);
        let here = {
            let st = self.state.borrow();
            st.book == r.book && st.chapter.max(1) == r.chapter.max(1)
        };
        if !own || here || self.ctx.moves_here.get() {
            let was = self.ctx.bible().map(|m| m.name.clone());
            let changed = bible.is_some();
            if let Some(b) = bible {
                self.flush_note();
                self.ctx.config.borrow_mut().bible = b;
                self.fill_versions();
                self.fill_books();
            }
            self.open(r);
            // the Bible you read has changed with it: said, with the way back
            if let (true, Some(was), Some(now)) = (changed, was, self.ctx.bible()) {
                if was != now.name {
                    let (c, r) = (self.ctx.clone(), r.clone());
                    let back = format!("{} {}", crate::i18n::t("Back to"), self.ctx.short_name(&was));
                    self.ctx.toast_action(&format!("{} {}", crate::i18n::t("You’re reading the"), self.ctx.plain_name(&now.name)), &back, move || c.open_ref_in(&r, &was));
                }
            }
            return;
        }
        let from = self.snapshot();
        let mut tab = from.clone();
        (tab.book, tab.chapter, tab.verse, tab.beside) = (r.book.clone(), r.chapter, r.verse, true);
        if let Some(b) = bible {
            tab.bible = b;
        }
        // Back goes to the passage it was opened from
        tab.trail = [Ref::new(&from.book, from.chapter.max(1), from.verse), r.clone()].iter().filter(|r| r.chapter > 0).map(osis).collect();
        {
            let mut t = self.tabs.borrow_mut();
            let a = t.active;
            t.items[a] = from;
            if t.items.get(a + 1).is_some_and(|n| n.beside) {
                t.items[a + 1] = tab.clone();
                t.active = a + 1;
            } else {
                t.open(tab.clone());
            }
        }
        self.apply(&tab);
        self.save_tabs();
        self.fill_tabs();
    }

    /// Keeps the tab in front up to date as you read.
    pub(super) fn sync_tab(&self) {
        let snap = self.snapshot();
        {
            let mut t = self.tabs.borrow_mut();
            if t.is_empty() {
                return;
            }
            let a = t.active;
            if t.items[a] == snap {
                return;
            }
            t.items[a] = snap;
        }
        self.save_tabs();
        self.fill_tabs();
    }

    /// Brings a tab's passage, Bibles and trail into the reader.
    pub(super) fn apply(&self, tab: &Tab) {
        self.flush_note();
        {
            let mut c = self.ctx.config.borrow_mut();
            if !tab.bible.is_empty() {
                c.bible = tab.bible.clone();
            }
            c.parallel = tab.parallel.clone();
            c.beside_more = tab.more.clone();
            if !tab.commentary.is_empty() {
                c.commentary = tab.commentary.clone();
            }
        }
        let trail: Vec<Ref> = tab.trail.iter().filter_map(|s| bible_core::refs::parse_osis(s)).collect();
        self.ctx.set_trail(crate::trail::Trail::from_refs(trail));
        self.fill_versions();
        if self.par_toggle.is_active() != tab.side_by_side {
            self.filling.set(true);
            self.par_toggle.set_active(tab.side_by_side);
            self.filling.set(false);
        }
        // the books this tab's Bible has
        self.fill_books();
        let at = Ref::new(&tab.book, tab.chapter, tab.verse);
        if tab.trail.is_empty() {
            self.open(&at);
        } else {
            self.open_quietly(&at);
        }
    }

    /// As the app starts: side by side as it was left, and the front tab's
    /// trail, before anything is written back to the tab.
    pub(super) fn restore_front(&self) {
        let tab = {
            let t = self.tabs.borrow();
            t.items.get(t.active).cloned()
        };
        let side = match &tab {
            Some(t) => t.side_by_side,
            None => self.ctx.config.borrow().side_by_side,
        };
        self.par_toggle.set_active(side);
        self.clamp.set_maximum_size(if side { 1200 } else { 760 });
        if let Some(t) = tab {
            self.ctx.set_trail(crate::trail::Trail::from_refs(t.trail.iter().filter_map(|s| bible_core::refs::parse_osis(s)).collect()));
        }
    }

    /// A new tab beside this one, at the same passage, with a trail of its own.
    pub fn new_tab(&self) {
        let snap = self.snapshot();
        let mut fresh = snap.clone();
        fresh.beside = !self.ctx.config.borrow().current_study.is_empty();
        fresh.trail = vec![osis(&Ref::new(&snap.book, snap.chapter.max(1), snap.verse))];
        {
            let mut t = self.tabs.borrow_mut();
            if t.is_empty() {
                t.items.push(snap);
                t.active = 0;
            } else {
                let a = t.active;
                t.items[a] = snap;
            }
            t.open(fresh.clone());
        }
        self.apply(&fresh);
        self.save_tabs();
        self.fill_tabs();
    }

    /// Brings tab `i` to the front.
    pub fn select_tab(&self, i: usize) {
        let before = self.tabs.borrow().items.get(self.tabs.borrow().active).cloned();
        self.sync_tab();
        // (tabs pressed quickly: the page hasn't got where it's going, and
        // where it is on the way is no place of yours)
        let seen = if self.settled.get() == self.place_turn.get() {
            self.place_now().map(|(v, into)| (v, (into * 1000.0) as u16))
        } else {
            let st = self.state.borrow();
            before.filter(|b| b.book == st.book && b.chapter == st.chapter && b.verse == st.sel).and_then(|b| b.seen)
        };
        let tab = {
            let mut t = self.tabs.borrow_mut();
            let on = t.active;
            if let Some(was) = t.items.get_mut(on) {
                was.seen = seen;
            }
            if i == t.active || !t.select(i) {
                return;
            }
            t.items[i].clone()
        };
        self.apply(&tab);
        // as far down as you'd read, not at the verse you'd picked
        if let Some((v, into)) = tab.seen {
            self.back_to_place((v, into as f64 / 1000.0));
        }
        self.save_tabs();
        self.fill_tabs();
    }

    /// Closes tab `i`; back to one, the row of tabs goes away.
    pub fn close_tab(&self, i: usize) {
        self.sync_tab();
        let front = {
            let mut t = self.tabs.borrow_mut();
            let was = t.active;
            if !t.close(i) {
                return;
            }
            let front = (i == was).then(|| t.items[t.active].clone());
            if t.len() == 1 && self.ctx.config.borrow().current_study.is_empty() {
                // one tab is the reader as it always was
                *t = Tabs::default();
            }
            front
        };
        if let Some(tab) = front {
            self.apply(&tab);
        }
        self.save_tabs();
        self.fill_tabs();
    }

    /// The next tab (or the one before), round the end.
    pub fn step_tab(&self, d: i32) {
        if self.tabs.borrow().len() < 2 {
            return;
        }
        let next = self.tabs.borrow().clone().step(d);
        self.select_tab(next);
    }

    /// Draws the row of tabs.
    pub(super) fn fill_tabs(&self) {
        // (asked before the row is emptied: it can fill the row itself)
        let changed = self.changed_study().is_some();
        let row = &self.under.tabs_box;
        while let Some(c) = row.first_child() {
            row.remove(&c);
        }
        let t = self.tabs.borrow().clone();
        // a study shows its row with one tab too: its name starts it
        let study = self.current_study();
        if study.is_none() && !self.ctx.config.borrow().current_study.is_empty() {
            // removed on the Studies page: these tabs are no study's now
            self.ctx.config.borrow_mut().current_study.clear();
        }
        let shows = t.shows() || (study.is_some() && !t.is_empty());
        self.under.tabs_row.set_visible(shows);
        if !shows {
            self.player.set_short(false);
            return;
        }
        if let Some(s) = &study {
            row.append(&self.study_chip(s));
            // it shows something else than it was kept with: one press keeps
            // it as it is now (it was only in a menu, and not found)
            if changed {
                let b = gtk::Button::with_label(&crate::i18n::t("Save changes"));
                b.add_css_class("suggested-action");
                b.add_css_class("study-save");
                b.set_widget_name("study-save");
                b.set_tooltip_text(Some(&format!("{} “{}” (Ctrl+S)", crate::i18n::t("Keep these tabs in"), s.name)));
                let w = self.me.borrow().clone();
                b.connect_clicked(move |_| {
                    if let Some(r) = w.upgrade() {
                        glib::idle_add_local_once(move || r.update_study());
                    }
                });
                row.append(&b);
            }
            let sep = gtk::Separator::new(gtk::Orientation::Vertical);
            sep.set_margin_top(8);
            sep.set_margin_bottom(8);
            row.append(&sep);
        }
        // as many as fit beside the study's name, the player, "2 more" and +
        let studied = usize::from(study.is_some());
        let most = if self.player.is_shown() { (SHOWN_PLAYING - studied).max(1) } else { SHOWN };
        let wide = self.under.root.width();
        let room = if wide > 0 {
            let pill = if self.player.is_shown() { self.player.root.measure(gtk::Orientation::Horizontal, -1).1 } else { 0 };
            // (what's in the row already, as wide as it is, and the +)
            let left = wide - pill - 60 - row.measure(gtk::Orientation::Horizontal, -1).1;
            let fit = |left: i32| (left / TAB_WIDTH).max(1) as usize;
            let all = fit(left);
            // "2 more" takes room too, when there's need of it
            (if all >= t.len() { all } else { fit(left - 95) }).min(most)
        } else {
            most
        };
        let (shown, folded) = t.shown(room);
        for i in shown {
            row.append(&self.tab_widget(&t, i));
        }
        if !folded.is_empty() {
            let list = gtk::Box::new(gtk::Orientation::Vertical, 2);
            for i in &folded {
                let b = gtk::Button::with_label(&t.name(*i));
                b.add_css_class("flat");
                b.set_halign(gtk::Align::Fill);
                let (w, i) = (self.me.borrow().clone(), *i);
                b.connect_clicked(move |b| {
                    if let Some(p) = b.ancestor(gtk::Popover::static_type()).and_downcast::<gtk::Popover>() {
                        p.popdown();
                    }
                    if let Some(r) = w.upgrade() {
                        r.select_tab(i);
                    }
                });
                list.append(&b);
            }
            let more = gtk::MenuButton::builder()
                .label(format!("{} more", folded.len()))
                .tooltip_text(crate::i18n::t("The other tabs").as_str())
                .popover(&gtk::Popover::builder().child(&list).build())
                .css_classes(["flat"])
                .build();
            more.set_widget_name("tabs-more");
            row.append(&more);
        }
        let add = gtk::Button::from_icon_name("list-add-symbolic");
        add.add_css_class("flat");
        add.set_tooltip_text(Some(&crate::i18n::t("New Tab (Ctrl+T)")));
        add.update_property(&[gtk::accessible::Property::Label(&crate::i18n::t("New Tab"))]);
        add.set_widget_name("tab-new");
        let w = self.me.borrow().clone();
        add.connect_clicked(move |_| {
            if let Some(r) = w.upgrade() {
                r.new_tab();
            }
        });
        row.append(&add);
        self.fit_player();
        // the tab you're in is never behind the player or past the edge
        let row = row.clone();
        glib::timeout_add_local_once(std::time::Duration::from_millis(60), move || {
            let Some(front) = std::iter::successors(row.first_child(), |w| w.next_sibling()).find(|w| w.has_css_class("front")) else { return };
            let Some(sc) = row.ancestor(gtk::ScrolledWindow::static_type()).and_downcast::<gtk::ScrolledWindow>() else { return };
            if let Some(b) = front.compute_bounds(&row) {
                sc.hadjustment().clamp_page(b.x() as f64, (b.x() + b.width()) as f64);
            }
        });
    }

    /// The player's long words give way when the tabs beside it wouldn't fit:
    /// "2 more" ran under it (the owner's picture, 25 December).
    pub(super) fn fit_player(&self) {
        let wide = self.under.root.width();
        if wide == 0 || !self.player.is_shown() || !self.under.tabs_row.is_visible() {
            return;
        }
        self.player.set_short(false);
        let natural = |w: &gtk::Widget| w.measure(gtk::Orientation::Horizontal, -1).1;
        if natural(self.under.tabs_box.upcast_ref()) + natural(self.player.root.upcast_ref()) + 24 > wide {
            self.player.set_short(true);
        }
    }

    /// One tab: its passage (a click brings it forward, a middle click
    /// closes it) and × to close.
    fn tab_widget(&self, t: &Tabs, i: usize) -> gtk::Box {
        let front = i == t.active;
        let b = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        b.add_css_class("reader-tab");
        if front {
            b.add_css_class("front");
        }
        b.set_widget_name(&format!("tab-{i}"));
        let label = t.name(i);
        let go = gtk::Button::with_label(&label);
        go.add_css_class("flat");
        if let Some(l) = go.child().and_downcast::<gtk::Label>() {
            l.set_ellipsize(gtk::pango::EllipsizeMode::End);
            l.set_max_width_chars(16);
            l.set_width_chars(label.chars().count().min(12) as i32);
        }
        go.set_tooltip_text(Some(&label));
        go.update_property(&[gtk::accessible::Property::Label(&label)]);
        go.update_state(&[gtk::accessible::State::Selected(Some(front))]);
        let w = self.me.borrow().clone();
        go.connect_clicked(move |_| {
            if let Some(r) = w.upgrade() {
                r.select_tab(i);
            }
        });
        let close = gtk::Button::from_icon_name("window-close-symbolic");
        close.add_css_class("flat");
        close.add_css_class("circular");
        close.add_css_class("tab-close");
        close.set_valign(gtk::Align::Center);
        close.set_tooltip_text(Some(&crate::i18n::t("Close Tab (Ctrl+W)")));
        close.update_property(&[gtk::accessible::Property::Label(&format!("{} {label}", crate::i18n::t("Close")))]);
        let w = self.me.borrow().clone();
        close.connect_clicked(move |_| {
            if let Some(r) = w.upgrade() {
                r.close_tab(i);
            }
        });
        let middle = gtk::GestureClick::new();
        middle.set_button(2);
        let w = self.me.borrow().clone();
        middle.connect_released(move |_, _, _, _| {
            if let Some(r) = w.upgrade() {
                r.close_tab(i);
            }
        });
        b.add_controller(middle);
        b.append(&go);
        // a study's only tab stays: its × did nothing
        if t.len() > 1 {
            b.append(&close);
        }
        b
    }

    /// Tab in the text: into the verse's footnotes if it has any, else to what
    /// comes after the chapter (or before it). False when the keyboard isn't
    /// on a verse.
    pub(super) fn tab_past(&self, back: bool) -> bool {
        let way = if back { gtk::DirectionType::TabBackward } else { gtk::DirectionType::TabForward };
        let verse = |w: &gtk::Widget| w.widget_name().parse::<u16>().is_ok();
        let Some(row) = self.list.focus_child().filter(verse) else { return false };
        if row.child_focus(way) {
            return true;
        }
        // what's beside it, then beside what holds it, and so on outwards
        let mut at = row;
        loop {
            let mut next = if back { at.prev_sibling() } else { at.next_sibling() };
            while let Some(w) = next {
                if !verse(&w) && w.is_mapped() && w.child_focus(way) {
                    return true;
                }
                next = if back { w.prev_sibling() } else { w.next_sibling() };
            }
            match at.parent() {
                Some(p) => at = p,
                None => break,
            }
        }
        // the window's end: round to its other one
        let Some(win) = self.list.root().and_downcast::<gtk::Window>() else { return false };
        gtk::prelude::GtkWindowExt::set_focus(&win, None::<&gtk::Widget>);
        win.child_focus(way)
    }

    /// F6 into the text: the verse being read, or the first one in sight.
    pub(super) fn focus_text(&self) -> bool {
        let verse = self.state.borrow().sel;
        // back to the verse the arrows had reached, unless another was
        // picked since: coming back from the sidebar began again at the top
        if verse == 0 || self.picked.get() != verse {
            let at = self.key_row.upgrade().filter(|r| r.is_mapped() && r.widget_name().parse::<u16>().is_ok());
            let seen = |r: &gtk::Widget| {
                r.compute_bounds(&self.scroller).is_some_and(|b| b.y() + b.height() > 0.0 && (b.y() as i32) < self.scroller.height())
            };
            if let Some(r) = at.filter(seen) {
                return r.grab_focus();
            }
        }
        let mut first_seen = None;
        let top = self.scroller.vadjustment().value();
        let mut ch = self.list.first_child();
        while let Some(w) = ch {
            if let Ok(n) = w.widget_name().parse::<u16>() {
                if n == verse && verse > 0 {
                    return w.grab_focus();
                }
                let y = w.compute_point(&self.scroller, &gtk::graphene::Point::new(0.0, 0.0)).map(|p| p.y() as f64);
                if first_seen.is_none() && y.is_some_and(|y| y >= 0.0 || top == 0.0) {
                    first_seen = Some(w.clone());
                }
            }
            ch = w.next_sibling();
        }
        first_seen.is_some_and(|w| w.grab_focus())
    }

    /// Ctrl+L: the passage menu, ready to type "John 3:16".
    pub(super) fn go_to_passage(&self) {
        self.passage_btn.popup();
        if let Some(e) = self.passage_btn.popover().and_then(|p| crate::ctx::find_type::<gtk::SearchEntry>(p.upcast_ref())) {
            e.grab_focus();
        }
    }

    /// The box inside the header's ⋮ menu.
    pub(super) fn more_box(&self) -> Option<gtk::Box> {
        fn find(w: &gtk::Widget) -> Option<gtk::MenuButton> {
            if let Some(m) = w.downcast_ref::<gtk::MenuButton>() {
                if m.icon_name().as_deref() == Some("view-more-symbolic") {
                    return Some(m.clone());
                }
            }
            let mut c = w.first_child();
            while let Some(ch) = c {
                if let Some(m) = find(&ch) {
                    return Some(m);
                }
                c = ch.next_sibling();
            }
            None
        }
        find(self.root.upcast_ref())?.popover()?.child().and_downcast::<gtk::Box>()
    }

    /// The tabs row, its keys, and the player's room in it.
    pub(super) fn wire_tabs(self: &Rc<Self>) {
        self.fill_tabs();
        let keys = gtk::ShortcutController::new();
        keys.set_scope(gtk::ShortcutScope::Managed);
        let add = |accel: &str, f: Box<dyn Fn(&Reader)>| {
            let w = Rc::downgrade(self);
            keys.add_shortcut(gtk::Shortcut::new(
                gtk::ShortcutTrigger::parse_string(accel),
                Some(gtk::CallbackAction::new(move |_, _| {
                    if let Some(r) = w.upgrade() {
                        f(&r);
                    }
                    gtk::glib::Propagation::Stop
                })),
            ));
        };
        add("<Control>t", Box::new(|r| r.new_tab()));
        // reading by keyboard
        // (from any page: the app's own shortcut asks for it)
        let w = Rc::downgrade(self);
        self.ctx.set_ask_passage(move || {
            if let Some(r) = w.upgrade() {
                r.go_to_passage();
            }
        });
        let w = Rc::downgrade(self);
        self.ctx.set_focus_text(move || w.upgrade().is_some_and(|r| r.focus_text()));
        add("<Alt>Page_Down", Box::new(|r| r.step_chapter(1)));
        add("<Alt>Page_Up", Box::new(|r| r.step_chapter(-1)));
        add("<Control>w", Box::new(|r| {
            let a = r.tabs.borrow().active;
            if r.tabs.borrow().len() > 1 {
                r.close_tab(a);
            }
        }));
        add("<Control>Tab|<Control>Page_Down", Box::new(|r| r.step_tab(1)));
        add("<Control><Shift>Tab|<Control><Shift>ISO_Left_Tab|<Control>Page_Up", Box::new(|r| r.step_tab(-1)));
        self.root.add_controller(keys);
        // and for the mouse: first under the plus
        {
            let menu = &self.plus_box;
            let b = gtk::Button::new();
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            row.append(&gtk::Image::from_icon_name("tab-new-symbolic"));
            let l = gtk::Label::new(Some(&crate::i18n::t("New tab")));
            l.set_xalign(0.0);
            l.set_hexpand(true);
            row.append(&l);
            let k = gtk::ShortcutLabel::new("<Control>t");
            k.add_css_class("dim-label");
            row.append(&k);
            b.set_child(Some(&row));
            b.add_css_class("flat");
            b.set_widget_name("menu-new-tab");
            let w = Rc::downgrade(self);
            b.connect_clicked(move |b| {
                if let Some(p) = b.ancestor(gtk::Popover::static_type()).and_downcast::<gtk::Popover>() {
                    p.popdown();
                }
                if let Some(r) = w.upgrade() {
                    r.new_tab();
                }
            });
            menu.prepend(&b);
        }
        let w = Rc::downgrade(self);
        self.player.on_width(move || {
            if let Some(r) = w.upgrade() {
                r.fit_player();
            }
        });
        // fewer tabs show while something plays: the player shares the row
        let w = Rc::downgrade(self);
        self.player.root.connect_reveal_child_notify(move |_| {
            if let Some(r) = w.upgrade() {
                r.fill_tabs();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{ctx, find_named, gtk_test, pump};

    #[test]
    fn a_new_tab_shows_the_row_and_each_tab_keeps_its_passage() {
        gtk_test(|| {
            let c = ctx();
            // tabs or a study another test kept don't count here
            c.config.borrow_mut().tabs.clear();
            c.config.borrow_mut().current_study.clear();
            let r = Reader::new(&c);
            r.open(&Ref::new("John", 3, 0));
            assert!(!r.under.tabs_row.is_visible(), "one tab: no row");
            find_named(r.root.upcast_ref(), "menu-new-tab").and_downcast::<gtk::Button>().expect("New tab under the plus").emit_clicked();
            assert!(r.under.tabs_row.is_visible(), "two tabs: the row");
            r.open(&Ref::new("Num", 21, 0));
            assert_eq!(r.tabs.borrow().items.iter().map(Tab::label).collect::<Vec<_>>(), ["John 3", "Numbers 21"]);
            // each tab its own trail
            assert_eq!(c.trail.borrow().items().len(), 2, "John 3 › Numbers 21 in the new tab");
            r.select_tab(0);
            assert_eq!(r.state.borrow().book, "John");
            assert_eq!(c.trail.borrow().items().len(), 1, "the first tab's own trail");
            r.step_tab(1);
            assert_eq!(r.state.borrow().book, "Num");
            // kept in the settings, for next time
            assert_eq!(c.config.borrow().tabs.len(), 2);
            assert_eq!(c.config.borrow().active_tab, 1);
            // closing back to one: the row goes, the reader is as it was
            r.close_tab(1);
            assert!(!r.under.tabs_row.is_visible());
            assert_eq!(r.state.borrow().book, "John");
            assert!(c.config.borrow().tabs.is_empty());
        });
    }

    #[test]
    fn the_text_can_be_read_by_keyboard() {
        gtk_test(|| {
            // in a window, with a Bible, as the menus need
            let c = crate::testutil::ctx_with_books();
            c.config.borrow_mut().tabs.clear();
            if c.bible().is_none() {
                return;
            }
            let r = Reader::new(&c);
            let win = gtk::Window::builder().default_width(1280).default_height(800).child(&r.root).build();
            win.present();
            r.open(&Ref::new("John", 3, 0));
            for _ in 0..20 {
                pump();
            }
            // verse to verse with the arrows: each verse takes the focus
            let mut rows = 0;
            let mut ch = r.list.first_child();
            while let Some(w) = ch {
                if w.widget_name().parse::<u16>().is_ok() {
                    assert!(w.is_focusable(), "verse {} takes the focus", w.widget_name());
                    rows += 1;
                }
                ch = w.next_sibling();
            }
            assert!(rows > 0, "the chapter's verses");
            // F6 puts the focus on a verse
            assert!(r.focus_text(), "a verse takes the focus");
            let f = gtk::prelude::GtkWindowExt::focus(&win).expect("something has the focus");
            assert!(f.widget_name().parse::<u16>().is_ok(), "the focus is on a verse, not {}", f.type_().name());
            // Return or the Menu key: the verse's menu
            use gtk::gdk::{Key, ModifierType as M};
            assert!(super::signals::opens_verse_menu(Key::Return, M::empty()));
            assert!(super::signals::opens_verse_menu(Key::F10, M::SHIFT_MASK));
            assert!(!super::signals::opens_verse_menu(Key::F10, M::empty()));
            assert!(!super::signals::opens_verse_menu(Key::Down, M::empty()));
            // Ctrl+L: the passage menu, ready to type in
            r.go_to_passage();
            assert!(r.passage_btn.popover().is_some_and(|p| p.is_visible()));
            // Escape in the box closes it
            let entry = crate::ctx::find_type::<gtk::SearchEntry>(r.passage_popover.upcast_ref()).unwrap();
            entry.emit_by_name::<()>("stop-search", &[]);
            assert!(!r.passage_popover.is_visible(), "Escape closes the passage menu");
            // Alt+Page Down: the next chapter
            r.step_chapter(1);
            assert_eq!(r.state.borrow().chapter, 4);
            win.close();
        });
    }

    #[test]
    fn coming_back_to_a_tab_brings_back_its_trail_row() {
        gtk_test(|| {
            let c = ctx();
            c.config.borrow_mut().tabs.clear();
            let r = Reader::new(&c);
            for (b, ch) in [("Num", 21), ("John", 3), ("Isa", 53)] {
                r.open(&Ref::new(b, ch, 0));
            }
            assert!(r.under.trail_row.is_visible(), "three passages: the trail");
            r.new_tab();
            assert!(!r.under.trail_row.is_visible(), "a new tab: no trail yet");
            r.select_tab(0);
            assert_eq!(c.trail.borrow().items().len(), 3);
            assert!(r.under.trail_row.is_visible(), "back in the first tab: its trail again");
            c.config.borrow_mut().tabs.clear();
            c.save_config();
        });
    }

    #[test]
    fn many_tabs_fold_and_the_row_fits_half_a_screen() {
        gtk_test(|| {
            let c = ctx();
            // tabs another test kept don't count here
            c.config.borrow_mut().tabs.clear();
            let r = Reader::new(&c);
            r.open(&Ref::new("Rom", 1, 0));
            for ch in 2..=8 {
                r.new_tab();
                r.open(&Ref::new("Rom", ch, 0));
            }
            pump();
            let more = find_named(r.under.tabs_box.upcast_ref(), "tabs-more").and_downcast::<gtk::MenuButton>().expect("the fold");
            assert_eq!(more.label().as_deref(), Some("3 more"));
            assert!(find_named(r.under.tabs_box.upcast_ref(), "tab-7").is_some(), "the one in front shows");
            let (min, _, _, _) = r.under.root.measure(gtk::Orientation::Horizontal, -1);
            assert!(min <= 420, "the rows under the header need {min} px");
            // leave no tabs behind for the other tests
            c.config.borrow_mut().tabs.clear();
            c.save_config();
        });
    }
}
