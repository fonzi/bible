//! Study mode: one toggle opens the commentary and the Original pane
//! beside the text, and both follow the verse in the middle of the page as
//! you scroll, not only the verse you click.

use super::*;

/// Where on the page a verse counts as the one being read: the middle, where
/// the eye rests, so the verse followed is never half scrolled away.
const READ_LINE: f64 = 0.5;

/// The verse being read: the first whose bottom is below the reading line.
/// `rows` holds each verse with its top and bottom, in page order.
pub(super) fn verse_at(rows: &[(u16, f64, f64)], line: f64) -> Option<u16> {
    rows.iter().find(|(_, _, bottom)| *bottom > line).or(rows.last()).map(|(v, _, _)| *v)
}

/// How long the page may glide after a flick.
const FLICK: std::time::Duration = std::time::Duration::from_millis(1500);

impl Reader {
    /// Each verse row's number, top and bottom, in page coordinates (the
    /// top of the chapter is 0), so they don't wait for a redraw to move.
    pub(super) fn verse_rows(&self) -> Vec<(u16, f64, f64)> {
        let mut out = vec![];
        let Some(page) = self.scroller.child() else { return out };
        let page = page.first_child().unwrap_or(page); // inside the viewport
        let mut child = self.list.first_child();
        while let Some(c) = child {
            if let (Ok(v), Some(p)) = (c.widget_name().parse::<u16>(), c.compute_point(&page, &gtk::graphene::Point::new(0.0, 0.0))) {
                out.push((v, p.y() as f64, p.y() as f64 + c.height() as f64));
            }
            child = c.next_sibling();
        }
        out
    }

    /// The verse in the middle of the page, as you read.
    pub(super) fn reading_verse(&self) -> Option<u16> {
        let adj = self.scroller.vadjustment();
        verse_at(&self.verse_rows(), adj.value() + adj.page_size() * READ_LINE)
    }

    /// With "Follow my reading" on, move the panel and the Original to the
    /// verse in the middle of the page; with it off, say which verse the
    /// panel shows while you read elsewhere. The page itself doesn't move.
    pub(super) fn follow_reading(&self) {
        // only scrolling you do: opening a passage scrolls the page too,
        // and mustn't move the verse you opened
        if !self.user_scrolled.replace(false) {
            return;
        }
        self.read_on.set(true);
        let Some(v) = self.reading_verse() else { return };
        let (sel, chapter, book) = {
            let st = self.state.borrow();
            (st.sel, st.chapter, st.book.clone())
        };
        if chapter == 0 {
            return;
        }
        if !self.study_btn.is_active() {
            // the button says where you are, the panel stays on its verse
            self.name_verse(v);
            self.show_away(sel, v, &book, chapter);
            return;
        }
        self.away.set_reveal_child(false);
        if v == sel {
            return;
        }
        self.state.borrow_mut().sel = v;
        self.mark_selected();
        self.update_panel();
    }

    /// The keyboard has come to a verse.
    fn arrived(&self) {
        let Some(v) = self.list.focus_child().and_then(|c| c.widget_name().parse::<u16>().ok()) else { return };
        let (sel, chapter, book) = {
            let st = self.state.borrow();
            (st.sel, st.chapter, st.book.clone())
        };
        if v == sel || chapter == 0 {
            return;
        }
        self.read_on.set(true);
        if !self.study_btn.is_active() {
            self.name_verse(v);
            self.show_away(sel, v, &book, chapter);
            return;
        }
        self.state.borrow_mut().sel = v;
        self.mark_selected();
        self.update_panel();
    }

    /// With Follow off: "Showing 1:16 · you're at 1:18", and a way back.
    fn show_away(&self, sel: u16, at: u16, book: &str, chapter: u16) {
        let away = sel > 0 && sel != at;
        if away {
            let name = |v| format!("{chapter}:{v}");
            self.away_text.set_text(&format!("{} {} · {}", crate::i18n::t("Showing"), name(sel), crate::i18n::t("you’re at").replace("{}", "") + " " + &name(at)));
            self.away_jump.set_label(&format!("{} {}", crate::i18n::t("Jump to"), name(at)));
            let _ = book;
        }
        self.away.set_reveal_child(away && self.split.shows_sidebar());
    }

    /// Follow my reading on or off: on, the panel catches up with your
    /// place at once; the choice is kept.
    pub(super) fn set_study(&self, on: bool) {
        if self.ctx.config.borrow().follow_verse != on {
            self.ctx.config.borrow_mut().follow_verse = on;
            self.ctx.save_config();
        }
        // only if you've read on from the verse you opened or picked
        if on && self.read_on.get() {
            self.user_scrolled.set(true);
        }
        self.follow_reading();
    }

    /// Wire the switch, and follow the page as it scrolls (at most once per
    /// frame's worth of idle time, so scrolling stays smooth).
    pub(super) fn wire_study(self: &Rc<Self>) {
        self.study_btn.set_active(self.ctx.config.borrow().follow_verse);
        // for screenshots: BIBLE_APP_STUDY=1 starts following
        if std::env::var_os("BIBLE_APP_STUDY").is_some() {
            self.study_btn.set_active(true);
        }
        let w = Rc::downgrade(self);
        self.study_btn.connect_active_notify(move |b| {
            if let Some(r) = w.upgrade() {
                r.set_study(b.is_active());
            }
        });
        let w = Rc::downgrade(self);
        self.away_jump.connect_clicked(move |_| {
            let Some(r) = w.upgrade() else { return };
            if let Some(v) = r.reading_verse() {
                r.user_scrolled.set(false);
                r.state.borrow_mut().sel = v;
                r.mark_selected();
                r.update_panel();
                r.away.set_reveal_child(false);
            }
        });
        // what counts as your scrolling: the wheel or touchpad, the
        // scrollbar, and the keys that scroll
        let mark = {
            let w = Rc::downgrade(self);
            move || {
                if let Some(r) = w.upgrade() {
                    r.user_scrolled.set(true);
                }
            }
        };
        let wheel = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL | gtk::EventControllerScrollFlags::KINETIC);
        let w = Rc::downgrade(self);
        wheel.connect_decelerate(move |_, _, _| {
            if let Some(r) = w.upgrade() {
                r.flick.set(Some(std::time::Instant::now()));
            }
        });
        let m = mark.clone();
        wheel.connect_scroll(move |_, _, _| {
            m();
            glib::Propagation::Proceed
        });
        self.scroller.add_controller(wheel);
        let keys = gtk::EventControllerKey::new();
        let m = mark.clone();
        let w = Rc::downgrade(self);
        keys.connect_key_pressed(move |_, k, _, held| {
            use gtk::gdk::Key;
            // Alt+Page Down is the next chapter, not a scroll: taken for one,
            // the keyboard was left on the last verse, and nothing was said
            if held.intersects(gtk::gdk::ModifierType::ALT_MASK | gtk::gdk::ModifierType::CONTROL_MASK) {
                return glib::Propagation::Proceed;
            }
            // from verse to verse with the arrows: the verse you come to is
            // the one you're on, whatever the page does to show it
            if [Key::Down, Key::Up].contains(&k) {
                if let Some(r) = w.upgrade().filter(|r| r.list.focus_child().is_some()) {
                    r.user_scrolled.set(false);
                    r.flick.set(None);
                    let w = Rc::downgrade(&r);
                    glib::idle_add_local_once(move || {
                        if let Some(r) = w.upgrade() {
                            r.arrived();
                        }
                    });
                    return glib::Propagation::Proceed;
                }
            }
            if [Key::Page_Down, Key::Page_Up, Key::Down, Key::Up, Key::space, Key::Home, Key::End].contains(&k) {
                m();
            }
            glib::Propagation::Proceed
        });
        self.scroller.add_controller(keys);
        if let Some(bar) = self.scroller.vscrollbar().downcast_ref::<gtk::Scrollbar>() {
            let drag = gtk::GestureDrag::new();
            let m = mark.clone();
            drag.connect_drag_update(move |_, _, _| m());
            bar.add_controller(drag);
        }
        let w = Rc::downgrade(self);
        self.scroller.vadjustment().connect_value_changed(move |_| {
            let Some(r) = w.upgrade() else { return };
            if r.follow_pending.replace(true) {
                return;
            }
            let w = Rc::downgrade(&r);
            glib::timeout_add_local_once(std::time::Duration::from_millis(120), move || {
                if let Some(r) = w.upgrade() {
                    r.follow_pending.set(false);
                    // a flick of the touchpad goes on after your fingers leave
                    if r.flick.get().is_some_and(|t| t.elapsed() < FLICK) {
                        r.user_scrolled.set(true);
                    }
                    r.follow_reading();
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_verse_being_read_is_the_first_still_below_the_line() {
        let rows = [(1, -120.0, -10.0), (2, -10.0, 70.0), (3, 70.0, 150.0), (4, 150.0, 230.0)];
        assert_eq!(verse_at(&rows, 80.0), Some(3), "2 ends above the line");
        assert_eq!(verse_at(&rows, 60.0), Some(2), "2 is still crossing it");
        assert_eq!(verse_at(&rows, 0.0), Some(2));
        assert_eq!(verse_at(&rows, 500.0), Some(4), "past the end: the last verse");
        assert_eq!(verse_at(&[], 80.0), None);
    }

    fn reader_in_window() -> Option<(Rc<Ctx>, Rc<Reader>, gtk::Window)> {
        let ctx = crate::testutil::ctx_with_books();
        ctx.bible()?;
        let r = Reader::new(&ctx);
        let win = gtk::Window::builder().default_width(1280).default_height(800).child(&r.root).build();
        win.present();
        r.open(&Ref { book: "John".into(), chapter: 3, verse: 1, verse_end: 0 });
        for _ in 0..30 {
            crate::testutil::pump();
        }
        Some((ctx, r, win))
    }

    #[test]
    fn the_panel_s_sections_switch_on_together_from_the_header() {
        crate::testutil::gtk_test(|| {
            let Some((_ctx, r, win)) = reader_in_window() else { return };
            let side = r.split.sidebar().expect("the side panel");
            assert!(r.study_btn.is_ancestor(&side), "Follow my reading is at the top of the panel");
            r.panel_stack.set_open(false);
            assert!(!r.panel_toggle.is_active() && !r.split.shows_sidebar(), "nothing on: no panel");
            r.panel_stack.set_visible_child_name("commentary");
            r.panel_stack.toggle("xrefs").unwrap().set_active(true);
            assert!(r.split.shows_sidebar(), "a section on opens the panel");
            assert!(r.panel_stack.is_on("commentary") && r.panel_stack.is_on("xrefs"), "two at once");
            // closing the panel (as a narrow window's overlay does) switches them off
            r.panel_toggle.set_active(false);
            assert!(!r.panel_stack.any_on());
            r.panel_toggle.set_active(true);
            assert!(r.panel_stack.is_on("xrefs"), "opening brings the last one back");
            win.close();
        });
    }

    #[test]
    fn the_panel_follows_only_your_own_scrolling() {
        crate::testutil::gtk_test(|| {
            let Some((_ctx, r, win)) = reader_in_window() else { return };
            r.study_btn.set_active(true);
            r.state.borrow_mut().sel = 16;
            let adj = r.scroller.vadjustment();
            adj.set_value((adj.upper() - adj.page_size()) / 3.0); // the app scrolling, as opening a passage does
            // past the short wait before the panel follows a scroll
            for _ in 0..30 {
                crate::testutil::pump();
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            assert_eq!(r.state.borrow().sel, 16, "the app's own scrolling doesn't move you");
            r.follow_reading();
            assert_eq!(r.state.borrow().sel, 16, "the verse you opened stays picked");
            r.user_scrolled.set(true); // you scrolling
            r.follow_reading();
            assert_eq!(Some(r.state.borrow().sel), r.reading_verse(), "then it follows");
            win.close();
        });
    }

    #[test]
    fn a_passage_opened_after_you_scrolled_keeps_its_verse() {
        crate::testutil::gtk_test(|| {
            let Some((ctx, r, win)) = reader_in_window() else { return };
            r.study_btn.set_active(true);
            // the wheel turned where the page can't move, or a flick just before
            r.user_scrolled.set(true);
            r.flick.set(Some(std::time::Instant::now()));
            ctx.open_ref(&bible_core::Ref::new("Heb", 11, 17));
            for _ in 0..60 {
                crate::testutil::pump();
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            assert_eq!((r.state.borrow().book.clone(), r.state.borrow().sel), ("Heb".to_string(), 17));
            win.close();
        });
    }

    #[test]
    fn coming_from_the_cross_references_the_bible_opens_with_their_links() {
        crate::testutil::gtk_test(|| {
            let Some((ctx, r, win)) = reader_in_window() else { return };
            r.panel_stack.set_open(false);
            ctx.open_with.set(Some("xrefs"));
            ctx.open_ref(&Ref::new("1Kgs", 8, 54));
            assert!(r.split.shows_sidebar() && r.panel_stack.is_on("xrefs"), "Cross-references showing");
            assert_eq!(r.panel_ref.text(), "1 Kings 8:54");
            let rows = crate::testutil::descendants(r.xref_list.upcast_ref()).into_iter().filter(|w| w.is::<gtk::ListBoxRow>()).count();
            assert!(rows > 0, "the same verse's links");
            assert_eq!(ctx.open_with.get(), None, "asked once");
            win.close();
        });
    }

    #[test]
    fn a_right_click_opens_the_verse_menu_and_its_cross_references() {
        crate::testutil::gtk_test(|| {
            let Some((ctx, r, win)) = reader_in_window() else { return };
            r.panel_stack.set_open(false);
            assert!(!crate::config::Config::default().right_click_panel, "only if you asked for it");
            ctx.config.borrow_mut().right_click_panel = true;
            let row = r.row_for(16).expect("John 3:16 on the page");
            let pop = r.show_verse_menu(row.upcast_ref(), 16, Some("loved".into()), None);
            assert_eq!(r.state.borrow().sel, 16, "the verse is picked");
            let labels: Vec<String> = crate::testutil::descendants(pop.upcast_ref())
                .into_iter()
                .filter_map(|w| w.downcast::<gtk::Button>().ok())
                .filter_map(|b| b.label().map(|l| l.to_string()))
                .collect();
            for want in ["Copy with reference", "Copy the text", "Highlight…", "Add note", "Bookmark", "Cross-references", "Commentary", "Word study: “loved”", "Search the Bible for “loved”"] {
                // (another test may have left a note on the verse)
                assert!(labels.iter().any(|l| l == want || (want == "Add note" && l == "Edit note")), "{want} in {labels:?}");
            }
            assert!(!labels.iter().any(|l| ["Cut", "Paste", "Delete"].contains(&l.as_str())), "no text-editing items");
            pop.popdown();
            // the panel waits for the menu to close, so the text stays under it
            for _ in 0..60 {
                crate::testutil::pump();
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            assert!(r.panel_stack.is_on("xrefs") && r.split.shows_sidebar(), "its cross-references beside the text");
            // switched off in Preferences: the menu alone
            ctx.config.borrow_mut().right_click_panel = false;
            r.panel_stack.set_open(false);
            let pop = r.show_verse_menu(row.upcast_ref(), 17, None, None);
            assert!(!r.panel_stack.any_on(), "the panel stays closed");
            let labels = crate::testutil::descendants(pop.upcast_ref()).into_iter().filter_map(|w| w.downcast::<gtk::Button>().ok()).filter_map(|b| b.label()).count();
            assert!(labels >= 6, "no word under the pointer: no word items, the rest still there");
            pop.popdown();
            win.close();
        });
    }

    #[test]
    fn the_word_under_the_pointer_and_its_original() {
        assert_eq!(super::super::word_around("For God so loved the world", 13).as_deref(), Some("loved"));
        assert_eq!(super::super::word_around("For God so loved the world", 0).as_deref(), Some("For"));
        assert_eq!(super::super::word_around("the Lord’s house", 6).as_deref(), Some("Lord’s"));
        assert_eq!(super::super::word_around("a, b", 1), None, "punctuation, or one letter, isn't a word");
        let w = |gloss: &str, strong: &str| bible_step::Word { gloss: gloss.into(), strong: strong.into(), ..Default::default() };
        let words = [w("For", "G1063"), w("so", "G3779"), w("loved", "G0025"), w("God", "G2316")];
        assert_eq!(super::super::strong_for(&words, "Loved").as_deref(), Some("G0025"), "any case");
        assert_eq!(super::super::strong_for(&words, "love"), None, "whole words");
    }

    #[test]
    fn follow_my_reading_follows_preferences() {
        crate::testutil::gtk_test(|| {
            let Some((ctx, r, win)) = reader_in_window() else { return };
            ctx.config.borrow_mut().follow_verse = false;
            crate::ctx::Section::shown(&*r);
            assert!(!r.study_btn.is_active(), "switched off in Preferences, off in the reader");
            ctx.config.borrow_mut().follow_verse = true;
            crate::ctx::Section::shown(&*r);
            assert!(r.study_btn.is_active());
            win.close();
        });
    }

    #[test]
    fn the_verse_button_goes_with_you_as_you_scroll() {
        crate::testutil::gtk_test(|| {
            let Some((ctx, r, win)) = reader_in_window() else { return };
            r.open(&bible_core::refs::Ref::new("Isa", 26, 14));
            assert_eq!(r.verse_btn.label().as_deref(), Some("v. 14"));
            for follow in [true, false] {
                r.study_btn.set_active(follow);
                r.go_to_verse(1);
                for _ in 0..40 {
                    crate::testutil::pump();
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                let adj = r.scroller.vadjustment();
                adj.set_value(adj.upper() - adj.page_size());
                r.user_scrolled.set(true);
                r.follow_reading();
                let at = r.reading_verse().unwrap();
                assert!(at > 10, "at the chapter's end: {at}");
                assert_eq!(r.verse_btn.label().as_deref(), Some(format!("v. {at}").as_str()), "following: {follow}");
            }
            ctx.config.borrow_mut().follow_verse = true;
            // the chapter is named once over the text, by the passage button
            assert!(crate::testutil::descendants(r.content_stack.upcast_ref()).iter().all(|w| !w.has_css_class("sticky-heading")));
            win.close();
        });
    }

    #[test]
    fn the_drawer_opens_and_closes_from_one_place() {
        crate::testutil::gtk_test(|| {
            let Some((_ctx, r, win)) = reader_in_window() else { return };
            let side = r.split.sidebar().unwrap();
            r.panel_stack.set_visible_child_name("notes");
            assert!(r.panel_stack.switches.is_ancestor(&side), "open: over the panel");
            r.panel_stack.set_open(false);
            assert!(r.panel_toggle.property::<bool>("visible"), "closed: the text's header has the drawer");
            // opened again, it's as it was left: both of them
            r.panel_stack.toggle("xrefs").unwrap().set_active(true);
            r.panel_stack.toggle("notes").unwrap().set_active(true);
            r.panel_toggle.set_active(false);
            assert!(!r.panel_stack.any_on());
            r.panel_toggle.set_active(true);
            assert!(r.panel_stack.is_on("notes") && r.panel_stack.is_on("xrefs") && !r.panel_toggle.property::<bool>("visible"));
            win.close();
        });
    }

    #[test]
    fn the_cross_references_section_lists_the_verse_s_links() {
        crate::testutil::gtk_test(|| {
            let Some((_ctx, r, win)) = reader_in_window() else { return };
            r.panel_stack.set_visible_child_name("xrefs");
            r.state.borrow_mut().sel = 16;
            r.update_panel();
            assert_eq!(r.panel_ref.text(), "John 3:16");
            let rows = crate::testutil::descendants(r.xref_list.upcast_ref()).into_iter().filter(|w| w.is::<gtk::ListBoxRow>()).count();
            assert_eq!(rows, 5, "a few, most votes first");
            assert!(r.xref_more.is_visible() && r.xref_more.label().is_some_and(|l| l.starts_with("Show all")));
            r.xref_more.emit_clicked();
            let all = crate::testutil::descendants(r.xref_list.upcast_ref()).into_iter().filter(|w| w.is::<gtk::ListBoxRow>()).count();
            assert_eq!(all, super::panel::links_of("John", 3, 16).len(), "then all of them");
            // no verse picked: says what to do
            r.state.borrow_mut().sel = 0;
            r.update_panel();
            assert!(r.xref_none.is_visible());
            win.close();
        });
    }

    #[test]
    fn with_follow_off_the_panel_says_which_verse_it_shows() {
        crate::testutil::gtk_test(|| {
            let Some((ctx, r, win)) = reader_in_window() else { return };
            r.panel_stack.set_visible_child_name("commentary");
            r.study_btn.set_active(false);
            assert!(!ctx.config.borrow().follow_verse, "the choice is kept");
            r.state.borrow_mut().sel = 1;
            let adj = r.scroller.vadjustment();
            adj.set_value((adj.upper() - adj.page_size()) / 2.0);
            for _ in 0..30 {
                crate::testutil::pump();
            }
            r.user_scrolled.set(true); // as your scrolling does
            r.follow_reading();
            let at = r.reading_verse().unwrap();
            assert_eq!(r.state.borrow().sel, 1, "it stays on the verse you picked");
            assert!(at != 1 && r.away.reveals_child(), "and says you're elsewhere");
            assert!(r.away_text.text().contains("3:1") && r.away_text.text().contains(&format!("3:{at}")), "{}", r.away_text.text());
            r.away_jump.emit_clicked();
            assert_eq!(r.state.borrow().sel, at, "Jump goes to where you are");
            assert!(!r.away.reveals_child());
            r.study_btn.set_active(true);
            assert!(ctx.config.borrow().follow_verse);
            win.close();
        });
    }

    #[test]
    fn in_study_mode_the_panel_follows_the_page_as_it_scrolls() {
        crate::testutil::gtk_test(|| {
            let Some((_ctx, r, win)) = reader_in_window() else { return };
            r.study_btn.set_active(true);
            for _ in 0..30 {
                crate::testutil::pump();
            }
            let first = r.state.borrow().sel;
            let adj = r.scroller.vadjustment();
            adj.set_value((adj.upper() - adj.page_size()) / 2.0);
            for _ in 0..30 {
                crate::testutil::pump();
            }
            r.user_scrolled.set(true); // as your scrolling does
            r.follow_reading();
            let now = r.state.borrow().sel;
            assert_eq!(Some(now), r.reading_verse(), "the panel is on the verse in the middle");
            let adj2 = r.scroller.vadjustment();
            let mid = adj2.value() + adj2.page_size() / 2.0;
            let row = r.verse_rows().into_iter().find(|(v, _, _)| *v == now).expect("its row");
            assert!(row.2 > mid && row.1 <= mid + 20.0, "verse {now} sits on the middle line: {row:?} vs {mid}");
            assert!(now > first, "moved on from {first} to {now}");
            // off again: scrolling no longer moves it
            r.study_btn.set_active(false);
            adj.set_value(0.0);
            for _ in 0..30 {
                crate::testutil::pump();
            }
            r.user_scrolled.set(true); // as your scrolling does
            r.follow_reading();
            assert_eq!(r.state.borrow().sel, now);
            win.close();
        });
    }

    #[test]
    fn the_pencil_on_a_verse_opens_its_note() {
        crate::testutil::gtk_test(|| {
            let Some((ctx, r, win)) = reader_in_window() else { return };
            // a note on John 3:5, then the chapter drawn again
            let mut notes = ctx.notes().load("John", 3);
            notes.notes.insert(5, "born of water and the Spirit".into());
            ctx.notes().save("John", 3, &notes).unwrap();
            r.open(&Ref { book: "John".into(), chapter: 3, verse: 1, verse_end: 0 });
            for _ in 0..10 {
                crate::testutil::pump();
            }
            r.panel_stack.set_visible_child_name("commentary");
            let mark = crate::testutil::descendants(r.list.upcast_ref())
                .into_iter()
                .find_map(|w| w.downcast::<gtk::Button>().ok().filter(|b| b.widget_name() == "note-mark"))
                .expect("a pencil on the verse with a note");
            mark.emit_clicked();
            assert_eq!(r.state.borrow().sel, 5, "its verse is selected");
            assert_eq!(r.panel_stack.visible_child_name().as_deref(), Some("notes"), "the Notes tab, from Commentary");
            assert!(r.split.shows_sidebar());
            let buf = r.note_view.buffer();
            assert!(buf.text(&buf.start_iter(), &buf.end_iter(), false).contains("born of water"), "its note");
            notes.notes.remove(&5);
            ctx.notes().save("John", 3, &notes).unwrap();
            win.close();
        });
    }

    #[test]
    fn a_note_can_be_formatted_without_knowing_markdown() {
        crate::testutil::gtk_test(|| {
            let Some((ctx, r, win)) = reader_in_window() else { return };
            r.open(&Ref { book: "John".into(), chapter: 3, verse: 16, verse_end: 0 });
            for _ in 0..10 {
                crate::testutil::pump();
            }
            r.panel_stack.set_visible_child_name("notes");
            let page: gtk::Widget = r.split.sidebar().unwrap();
            let bar = crate::ctx::find_named(&page, "note-format-bar").expect("a formatting bar above the note");
            let bold: gtk::Button = crate::ctx::find_named(&bar, "note-bold").and_downcast().unwrap();
            let buf = r.note_view.buffer();
            buf.set_text("so loved");
            buf.select_range(&buf.start_iter(), &buf.end_iter());
            bold.emit_clicked();
            assert_eq!(buf.text(&buf.start_iter(), &buf.end_iter(), false), "**so loved**");
            assert!(r.note_files.is_visible(), "Show in Files, beside where it's saved");
            let marks: adw::SwitchRow = crate::ctx::find_named(&page, "note-marks").and_downcast().expect("a switch for the marks");
            marks.set_active(false);
            assert!(!ctx.config.borrow().note_marks, "saved");
            marks.set_active(true);
            buf.set_text("");
            for _ in 0..10 {
                crate::testutil::pump();
            }
            win.close();
        });
    }


    #[test]
    fn narrow_with_the_original_and_the_panel_open_still_fits() {
        crate::testutil::gtk_test(|| {
            let r = Reader::new(&crate::testutil::ctx_with_books());
            r.split.set_show_sidebar(true);
            r.il_revealer.set_transition_duration(0);
            r.il_revealer.set_visible(true);
            r.il_revealer.set_reveal_child(true);
            r.set_narrow(true);
            let (min, _, _, _) = r.root.measure(gtk::Orientation::Horizontal, -1);
            assert!(min <= 640, "needs {min} px with the Original and the panel open");
            assert!(r.split.is_collapsed(), "the panel slides over the text");
            let area = r.il_revealer.parent().and_downcast::<gtk::Box>().expect("the text and the Original");
            assert_eq!(area.orientation(), gtk::Orientation::Vertical, "the Original under the text");
            r.set_narrow(false);
            assert!(!r.split.is_collapsed(), "the panel sits beside the text again when wide");
            assert_eq!(area.orientation(), gtk::Orientation::Vertical, "the Original stays under the text");
        });
    }

}
