//! Keeping your place: when the Original, the side panel or the app's
//! sidebar opens or closes, the text column changes width and the chapter
//! reflows. The verse at the top of the page stays at the top, the same
//! way into it, instead of the page jumping to other verses.

use super::*;

/// How long to hold the place: the panes slide for 280 ms, then the
/// text settles.
const HOLD: std::time::Duration = std::time::Duration::from_millis(700);

/// Where the page is: the verse crossing the top line, and how far into
/// it (0 at its top, 1 at its bottom). `rows` holds each verse with its
/// top and bottom, in page order.
pub(super) fn place_at(rows: &[(u16, f64, f64)], top: f64) -> Option<(u16, f64)> {
    let (v, t, b) = rows.iter().find(|(_, _, b)| *b > top).or(rows.last())?;
    Some((*v, ((top - t) / (b - t).max(1.0)).clamp(0.0, 1.0)))
}

/// The scroll offset that puts `place` back at the top line.
pub(super) fn offset_for(rows: &[(u16, f64, f64)], place: (u16, f64)) -> Option<f64> {
    let (_, t, b) = rows.iter().find(|(v, _, _)| *v == place.0)?;
    Some(t + (b - t) * place.1)
}

impl Reader {
    /// The side panel opening or closing beside the text (not over it)
    /// keeps the place too. The Original keeps it from its own toggle.
    pub(super) fn wire_place(self: &Rc<Self>) {
        // Something opened before the reader was in a window (the Original,
        // at start) couldn't make room then: make it as the reader is first
        // shown, before the window lays out its first frame.
        let w = Rc::downgrade(self);
        self.root.connect_map(move |_| {
            if let Some(r) = w.upgrade() {
                r.fit_width();
            }
        });
        let w = Rc::downgrade(self);
        self.split.connect_show_sidebar_notify(move |s| {
            if let Some(r) = w.upgrade() {
                r.mark_selected();
                if !s.is_collapsed() {
                    r.keep_place();
                }
            }
        });
    }

    /// One of the page's own moves is over.
    pub(super) fn arrived_at(&self, turn: u32) {
        if self.place_turn.get() == turn {
            self.settled.set(turn);
        }
    }

    /// Where the page is, unless it's at the chapter's top.
    pub(super) fn place_now(&self) -> Option<(u16, f64)> {
        let at = self.scroller.vadjustment().value();
        (at > 0.0 && self.state.borrow().chapter > 0).then(|| place_at(&self.verse_rows(), at)).flatten()
    }

    /// The page drawn anew: back to a place on it, as soon as it's laid out,
    /// unless you scroll or go elsewhere first.
    pub(super) fn back_to_place(&self, place: (u16, f64)) {
        self.user_scrolled.set(false);
        self.flick.set(None);
        let turn = self.place_turn.get() + 1;
        self.place_turn.set(turn);
        let (w, still, tries) = (self.me.borrow().clone(), Cell::new(0), Cell::new(0));
        glib::timeout_add_local(std::time::Duration::from_millis(20), move || {
            let Some(r) = w.upgrade().filter(|r| r.place_turn.get() == turn) else { return glib::ControlFlow::Break };
            if r.user_scrolled.get() {
                r.arrived_at(turn);
                return glib::ControlFlow::Break;
            }
            let adj = r.scroller.vadjustment();
            let rows = r.verse_rows();
            // (laid out: the last verse is below the first, and the page as long)
            let ready = rows.last().is_some_and(|l| l.2 > 1.0 && adj.upper() >= l.2);
            if let Some(y) = offset_for(&rows, place).filter(|_| ready) {
                let y = y.min(adj.upper() - adj.page_size()).max(0.0);
                if (adj.value() - y).abs() > 0.5 {
                    adj.set_value(y);
                    still.set(0);
                } else {
                    still.set(still.get() + 1);
                }
            }
            tries.set(tries.get() + 1);
            if still.get() > 15 || tries.get() > 500 {
                r.arrived_at(turn);
                return glib::ControlFlow::Break;
            }
            glib::ControlFlow::Continue
        });
    }

    /// Call just before something beside the text opens or closes: for
    /// the next moments, every frame scrolls back to the verse that was at
    /// the top, as the text reflows around it.
    pub(super) fn keep_place(&self) {
        let adj = self.scroller.vadjustment();
        if adj.value() <= 0.0 || self.state.borrow().chapter == 0 {
            return; // at the top of the chapter, the top it stays
        }
        // the verse you're on, if it's in sight, stays where it is on the
        // page; else the one at the top
        let rows = self.verse_rows();
        let sel = self.state.borrow().sel;
        let on = rows.iter().find(|(v, t, b)| *v == sel && *b > adj.value() && *t < adj.value() + adj.page_size()).map(|(v, t, _)| (*v, t - adj.value()));
        let Some(place) = place_at(&rows, adj.value()) else { return };
        // the text is about to move by itself: a wheel turned before that
        // (at the page's end, say, where it moved nothing) isn't you reading on
        self.user_scrolled.set(false);
        self.flick.set(None);
        let w = self.me.borrow().clone();
        // from the first frame, not from now: loading what opens (the links,
        // the first time) can take longer than the whole hold
        let start: Cell<Option<std::time::Instant>> = Cell::new(None);
        // Where we last left the scroll. A reflow moves the text under the
        // scroll, not the scroll itself; so if the scroll has moved, the
        // reader scrolled, and their scrolling wins.
        let ours = Rc::new(Cell::new(adj.value()));
        let done = Rc::new(Cell::new(false));
        let hold = {
            let (ours, done) = (ours.clone(), done.clone());
            move |r: &Reader| {
                if done.get() {
                    return;
                }
                let adj = r.scroller.vadjustment();
                // (a shorter page pulls the scroll up to its new bottom: that's
                // GTK, not the reader)
                let at_bottom = (adj.value() - (adj.upper() - adj.page_size())).abs() < 1.0;
                if (adj.value() - ours.get()).abs() > 1.0 && !at_bottom {
                    done.set(true);
                    return;
                }
                let rows = r.verse_rows();
                let y = match on {
                    Some((v, down)) => rows.iter().find(|(x, _, _)| *x == v).map(|(_, t, _)| t - down),
                    None => offset_for(&rows, place),
                };
                let Some(y) = y else { return };
                let y = y.min(adj.upper() - adj.page_size()).max(0.0);
                if (adj.value() - y).abs() > 0.5 {
                    adj.set_value(y);
                }
                ours.set(adj.value());
            }
        };
        let w2 = w.clone();
        // each frame while the panes slide, and once more after, in case no
        // frame was drawn at the end
        self.scroller.add_tick_callback(move |_, _| {
            let Some(r) = w2.upgrade() else { return glib::ControlFlow::Break };
            if start.get().is_none() {
                start.set(Some(std::time::Instant::now()));
                let (hold, w) = (hold.clone(), w.clone());
                glib::timeout_add_local_once(HOLD + std::time::Duration::from_millis(50), move || {
                    if let Some(r) = w.upgrade() {
                        hold(&r);
                    }
                });
            }
            hold(&r);
            if done.get() || start.get().is_some_and(|s| s.elapsed() > HOLD) {
                glib::ControlFlow::Break
            } else {
                glib::ControlFlow::Continue
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_place_is_the_verse_at_the_top_and_how_far_into_it() {
        let rows = [(1, 0.0, 100.0), (2, 100.0, 300.0), (3, 300.0, 400.0)];
        assert_eq!(place_at(&rows, 150.0), Some((2, 0.25)));
        assert_eq!(place_at(&rows, 100.0), Some((2, 0.0)), "1 ends on the line");
        assert_eq!(place_at(&rows, 900.0), Some((3, 1.0)), "past the end: the last verse");
        assert_eq!(place_at(&[], 10.0), None);
    }

    #[test]
    fn after_a_reflow_the_same_verse_comes_back_to_the_top() {
        let before = [(1, 0.0, 100.0), (2, 100.0, 300.0), (3, 300.0, 400.0)];
        let place = place_at(&before, 150.0).unwrap();
        // narrower column: every verse is taller, and further down
        let after = [(1, 0.0, 160.0), (2, 160.0, 480.0), (3, 480.0, 640.0)];
        assert_eq!(offset_for(&after, place), Some(240.0), "a quarter into verse 2 again");
        assert_eq!(offset_for(&after, (9, 0.0)), None, "a verse that isn't there");
    }

    /// Pump the main loop in real time, so frames are drawn and slides finish.
    fn run_for(ms: u64) {
        let end = std::time::Instant::now() + std::time::Duration::from_millis(ms);
        while std::time::Instant::now() < end {
            crate::testutil::pump();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    fn top_verse(r: &Reader) -> u16 {
        let adj = r.scroller.vadjustment();
        place_at(&r.verse_rows(), adj.value()).expect("a verse at the top").0
    }

    /// Open a chapter in a window, scrolled down to verse `v` at the top.
    fn reader_at(v: u16) -> Option<(Rc<Ctx>, Rc<Reader>, gtk::Window)> {
        let ctx = crate::testutil::ctx_with_books();
        ctx.bible()?;
        let r = Reader::new(&ctx);
        let win = gtk::Window::builder().default_width(1280).default_height(560).child(&r.root).build();
        win.present();
        r.il_toggle.set_active(false);
        // a long chapter, so any verse can come to the top whatever the
        // font (a short one can't scroll far enough where lines are shorter)
        r.open(&Ref { book: "Ps".into(), chapter: 119, verse: 1, verse_end: 0 });
        run_for(1200);
        let rows = r.verse_rows();
        let (_, t, _) = rows.iter().find(|(n, _, _)| *n == v).unwrap_or_else(|| panic!("verse {v} isn't on the page: {} rows", rows.len()));
        let adj = r.scroller.vadjustment();
        adj.set_value(*t + 1.0);
        run_for(200);
        assert_eq!(top_verse(&r), v, "the page starts at verse {v}");
        Some((ctx, r, win))
    }

    #[test]
    fn opening_and_closing_the_original_keeps_your_place() {
        crate::testutil::gtk_test(|| {
            let Some((_ctx, r, win)) = reader_at(16) else { return };
            let height = r.content_stack.height();
            r.il_toggle.set_active(true);
            run_for(1000);
            assert!(r.content_stack.height() < height, "the text got shorter, the Original under it: {} from {height}", r.content_stack.height());
            assert_eq!(top_verse(&r), 16, "still at 1:16 with the Original open");
            r.il_toggle.set_active(false);
            run_for(1000);
            assert_eq!(top_verse(&r), 16, "and with it closed again");
            win.close();
        });
    }

    #[test]
    fn scrolling_while_the_place_is_held_wins() {
        crate::testutil::gtk_test(|| {
            let Some((_ctx, r, win)) = reader_at(16) else { return };
            r.il_toggle.set_active(true); // starts holding verse 16 at the top
            run_for(60);
            // the reader scrolls back to the start straight away
            r.scroller.vadjustment().set_value(0.0);
            run_for(1000);
            assert_eq!(r.scroller.vadjustment().value(), 0.0, "not pulled back to 1:16");
            win.close();
        });
    }

    #[test]
    fn opening_and_closing_the_side_panel_keeps_your_place() {
        crate::testutil::gtk_test(|| {
            let Some((_ctx, r, win)) = reader_at(8) else { return };
            for open in [!r.split.shows_sidebar(), r.split.shows_sidebar()] {
                r.panel_toggle.set_active(open);
                run_for(1000);
                assert_eq!(top_verse(&r), 8, "panel open: {open}");
            }
            win.close();
        });
    }
}
