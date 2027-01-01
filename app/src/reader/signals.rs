//! The reader's signals: what each button, menu and list does once the
//! Reader exists.

use super::*;

/// The controls that act on the Reader but aren't kept in it.
#[derive(Clone)]
pub(super) struct Controls {
    pub arcs_b: gtk::Button,
    pub back: gtk::Button,
    pub com_get: gtk::Button,
    pub copy_ch_b: gtk::Button,
    pub empty_btn: gtk::Button,
    pub export_b: gtk::Button,
    pub go_entry: gtk::SearchEntry,
    pub il_dl_btn: gtk::Button,
    pub il_next: gtk::Button,
    pub il_prev: gtk::Button,
    pub il_toggle: gtk::ToggleButton,
    pub more_pop: gtk::Popover,
    pub next: gtk::Button,
    pub present_b: gtk::Button,
    pub prev: gtk::Button,
    pub tip_btn: gtk::Button,
    pub tip_close: gtk::Button,
    pub tip_label: gtk::Label,
    pub verse_pop: gtk::Popover,
    pub w_search: gtk::Button,
}

pub(super) fn connect(r: Rc<Reader>, ctx: &Rc<Ctx>, c: Controls) -> Rc<Reader> {
    *r.me.borrow_mut() = Rc::downgrade(&r);
    original_pane(&r, ctx, &c);
    navigation(&r, &c);
    panel_and_tips(&r, ctx, &c);
    menus(&r, ctx, &c);
    r.wire_find();
    // the words of Christ and the marks have a colour by day and one by night
    let w = Rc::downgrade(&r);
    adw::StyleManager::default().connect_dark_notify(move |_| {
        let Some(r) = w.upgrade().filter(|r| !r.state.borrow().book.is_empty()) else { return };
        if r.menu.upgrade().is_some() {
            r.redraw.set(true);
        } else {
            r.render_in_place();
        }
        r.update_panel();
    });
    // the bar at the bottom has the player wherever else you go
    let now = |r: &Rc<Reader>| Rc::downgrade(&r.player);
    let (a, b, c2) = (now(&r), now(&r), now(&r));
    ctx.bar().set_aloud("reader", crate::statusbar::Aloud {
        now: Box::new(move || a.upgrade().and_then(|p| p.now())),
        toggle: Box::new(move || {
            if let Some(p) = b.upgrade() {
                p.toggle();
            }
        }),
        stop: Box::new(move || {
            if let Some(p) = c2.upgrade() {
                p.quiet();
            }
        }),
    });
    test_hooks(&r);
    r
}

/// The Original pane: opening it, its verse arrows, its download, and word search.
fn original_pane(r: &Rc<Reader>, ctx: &Rc<Ctx>, c: &Controls) {
    let Controls { il_dl_btn, il_next, il_prev, il_toggle, w_search, .. } = c.clone();
    let w = Rc::downgrade(r);
    il_toggle.connect_toggled(move |t| {
        let Some(r) = w.upgrade() else { return };
        r.keep_place();
        if t.is_active() {
            // make room first, so the window never has to grow
            let shown = r.ctx.split.get().is_some_and(|s| s.shows_sidebar() && !s.is_collapsed());
            r.fit_width_with(380); // the Original pane's width (interlinear::pane)
            let still = r.ctx.split.get().is_some_and(|s| s.shows_sidebar());
            r.side_was.set(shown && !still);
            r.il_revealer.set_visible(true);
            r.il_revealer.set_reveal_child(true);
            r.update_interlinear();
            r.fit_soon();
        } else {
            r.il_revealer.set_reveal_child(false);
            if r.side_was.get() {
                r.ctx.set_sidebar(true);
            }
        }
    });
    // once the slide-out finishes, take the pane out of the layout so the text gets the room
    r.il_revealer.set_visible(false);
    r.il_revealer.connect_child_revealed_notify(|rv| {
        if !rv.is_child_revealed() && !rv.reveals_child() {
            rv.set_visible(false);
        }
    });
    let w = Rc::downgrade(r);
    il_prev.connect_clicked(move |_| {
        if let Some(r) = w.upgrade() {
            r.step_verse(-1);
        }
    });
    let w = Rc::downgrade(r);
    il_next.connect_clicked(move |_| {
        if let Some(r) = w.upgrade() {
            r.step_verse(1);
        }
    });
    let w = Rc::downgrade(r);
    il_dl_btn.connect_clicked(move |_| {
        if let Some(r) = w.upgrade() {
            r.download_pack();
        }
    });
    let c = ctx.clone();
    w_search.connect_clicked({
        let w = Rc::downgrade(r);
        move |_| {
            if let Some(r) = w.upgrade() {
                let q = r.w_query.borrow().clone();
                c.open_word_study(&q);
            }
        }
    });
    {
        let lbl = &r.w_def;
        let c = ctx.clone();
        lbl.connect_activate_link(move |l, uri| {
            if let Some(rf) = Ref::from_uri(uri) {
                crate::peek::at(&c, l, &rf);
            }
            glib::Propagation::Stop
        });
    }
}

/// Moving around: chapter arrows, the version and side-by-side menus, the commentary choice, and the passage picker.
fn navigation(r: &Rc<Reader>, c: &Controls) {
    let Controls { back, go_entry, next, prev, .. } = c.clone();
    let w = Rc::downgrade(r);
    prev.connect_clicked(move |_| {
        if let Some(r) = w.upgrade() {
            r.step_chapter(-1)
        }
    });
    let w = Rc::downgrade(r);
    next.connect_clicked(move |_| {
        if let Some(r) = w.upgrade() {
            r.step_chapter(1)
        }
    });
    let w = Rc::downgrade(r);
    r.version_dd.connect_selected_notify(move |dd| {
        if let Some(r) = w.upgrade() {
            if r.filling.get() {
                return;
            }
            if let Some(name) = r.versions.borrow().get(dd.selected() as usize) {
                r.ctx.config.borrow_mut().bible = name.clone();
            }
            r.ctx.save_config();
            r.fill_books();
            r.render();
        }
    });
    let w = Rc::downgrade(r);
    r.par_toggle.connect_toggled(move |t| {
        if let Some(r) = w.upgrade() {
            r.par_dd.set_visible(t.is_active());
            // two versions need the width, so the study panel steps aside
            if t.is_active() {
                r.panel_toggle.set_active(false);
                r.fit_width_with(r.text_min());
            } else if r.squeezed.get().is_some() {
                r.squeezed.set(Some(0)); // it needs less now: measured again
            }
            r.clamp
                .set_maximum_size(if t.is_active() { 1200 } else { 760 });
            r.render();
            r.fit_soon();
            // kept at once, for the next start; a tab being brought in
            // front has its own choice already
            if !r.filling.get() {
                r.ctx.config.borrow_mut().side_by_side = t.is_active();
                r.sync_tab();
                r.ctx.save_config();
            }
        }
    });
    let w = Rc::downgrade(r);
    r.par_dd.connect_selected_notify(move |dd| {
        if let Some(r) = w.upgrade() {
            if r.filling.get() {
                return;
            }
            if let Some(name) = r.versions.borrow().get(dd.selected() as usize) {
                r.ctx.config.borrow_mut().parallel = name.clone();
            }
            r.ctx.save_config();
            r.render();
        }
    });
    let w = Rc::downgrade(r);
    r.com_dd.connect_selected_notify(move |dd| {
        if let Some(r) = w.upgrade() {
            if r.filling.get() {
                return;
            }
            if let Some(name) = r.coms.borrow().get(dd.selected() as usize) {
                r.ctx.config.borrow_mut().commentary = name.clone();
            }
            r.ctx.save_config();
            r.update_commentary();
        }
    });
    let w = Rc::downgrade(r);
    r.list.connect_row_activated(move |_, row| {
        if let Some(r) = w.upgrade() {
            r.verse_clicked(row);
        }
    });
    let w = Rc::downgrade(r);
    r.xref_list.connect_row_activated(move |_, row| {
        if let (Some(r), Some(to)) = (w.upgrade(), bible_core::refs::parse_osis(&row.widget_name())) {
            crate::peek::at(&r.ctx, row, &to);
        }
    });
    // Return (or the Menu key) on a verse: its menu, as a click does
    let keys = gtk::EventControllerKey::new();
    let w = Rc::downgrade(r);
    keys.connect_key_pressed(move |_, key, _, state| {
        let menu = opens_verse_menu(key, state);
        let Some(r) = w.upgrade() else { return gtk::glib::Propagation::Proceed };
        if !menu {
            return gtk::glib::Propagation::Proceed;
        }
        match r.list.focus_child().and_then(|c| c.downcast::<gtk::ListBoxRow>().ok()) {
            Some(row) if row.widget_name().parse::<u16>().is_ok() => {
                r.verse_clicked(&row);
                gtk::glib::Propagation::Stop
            }
            _ => gtk::glib::Propagation::Proceed,
        }
    });
    r.list.add_controller(keys);
    let w = Rc::downgrade(r);
    r.book_list.connect_row_activated(move |_, row| {
        if let Some(r) = w.upgrade() {
            let name = row.widget_name().to_string();
            r.show_chapters(&name);
        }
    });
    let ps = r.picker_stack.clone();
    back.connect_clicked(move |_| ps.set_visible_child_name("books"));
    let w = Rc::downgrade(r);
    r.passage_popover.connect_show(move |_| {
        if let Some(r) = w.upgrade() {
            r.picker_stack.set_visible_child_name("books");
            r.show_my_book();
        }
    });
    let w = Rc::downgrade(r);
    go_entry.connect_activate(move |e| {
        if let Some(r) = w.upgrade() {
            if let Some(rf) = bible_core::refs::parse(&e.text()) {
                r.passage_popover.popdown();
                e.set_text("");
                r.open(&rf);
            } else if !e.text().trim().is_empty() {
                // not a passage (a name, some words): looked for, not silence
                let q = e.text().to_string();
                r.passage_popover.popdown();
                e.set_text("");
                r.ctx.open_search(&q);
            }
        }
    });
    // Escape in the box closes the menu, as it does everywhere else
    let w = Rc::downgrade(r);
    go_entry.connect_stop_search(move |e| {
        if let Some(r) = w.upgrade() {
            e.set_text("");
            r.passage_popover.popdown();
        }
    });
}

/// Return, Enter, the Menu key or Shift+F10 open a verse's menu.
pub(super) fn opens_verse_menu(key: gtk::gdk::Key, state: gtk::gdk::ModifierType) -> bool {
    use gtk::gdk::Key;
    matches!(key, Key::Return | Key::KP_Enter | Key::Menu) || (key == Key::F10 && state.contains(gtk::gdk::ModifierType::SHIFT_MASK))
}

/// The study panel's links and notes, the tip bar, and opening references from other pages.
fn panel_and_tips(r: &Rc<Reader>, ctx: &Rc<Ctx>, c: &Controls) {
    let Controls { com_get, empty_btn, tip_btn, tip_close, tip_label, .. } = c.clone();
    let c = ctx.clone();
    empty_btn.connect_clicked(move |_| c.go("library"));
    let c = ctx.clone();
    com_get.connect_clicked(move |_| c.open_downloads(bible_sword::Kind::Commentary));
    let c = ctx.clone();
    let tipr = r.tip.clone();
    tip_btn.connect_clicked(move |_| {
        tipr.set_reveal_child(false);
        c.config
            .borrow_mut()
            .dismissed_tips
            .push("commentary".into());
        c.save_config();
        c.go("library");
    });
    let c = ctx.clone();
    let tipr = r.tip.clone();
    tip_close.connect_clicked(move |_| {
        tipr.set_reveal_child(false);
        c.config
            .borrow_mut()
            .dismissed_tips
            .push("commentary".into());
        c.save_config();
    });
    tip_label.set_markup("<b>Commentaries can sit beside the text.</b> Download Calvin, Matthew Henry and others from Downloads when you want them.");
    let w = Rc::downgrade(r);
    r.note_files.connect_clicked(move |b| {
        let Some(r) = w.upgrade() else { return };
        let (book, chapter) = {
            let st = r.state.borrow();
            (st.book.clone(), st.chapter)
        };
        let path = r.ctx.notes().chapter_path(&book, chapter);
        // a chapter with no note yet has no file: show its folder
        let shown = if path.exists() { path } else { path.parent().map(|p| p.to_path_buf()).unwrap_or(path) };
        crate::note_format::show_in_files(&shown, b.root().and_downcast_ref::<gtk::Window>());
    });
    let w = Rc::downgrade(r);
    r.note_view.buffer().connect_changed(move |_| {
        if let Some(r) = w.upgrade() {
            r.schedule_note_save();
        }
    });
    let c = ctx.clone();
    // you scroll the commentary yourself: it stops finding your verse's part
    if let Some(s) = r.com_text.ancestor(gtk::ScrolledWindow::static_type()).and_downcast::<gtk::ScrolledWindow>() {
        let stop = {
            let w = Rc::downgrade(r);
            move || {
                if let Some(r) = w.upgrade() {
                    r.com_turn.set(r.com_turn.get() + 1);
                }
            }
        };
        let wheel = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
        wheel.set_propagation_phase(gtk::PropagationPhase::Capture);
        let f = stop.clone();
        wheel.connect_scroll(move |_, _, _| {
            f();
            gtk::glib::Propagation::Proceed
        });
        s.add_controller(wheel);
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let f = stop.clone();
        keys.connect_key_pressed(move |_, _, _, _| {
            f();
            gtk::glib::Propagation::Proceed
        });
        s.add_controller(keys);
        if let Some(bar) = s.vscrollbar().downcast_ref::<gtk::Scrollbar>() {
            let drag = gtk::GestureClick::new();
            drag.set_propagation_phase(gtk::PropagationPhase::Capture);
            drag.connect_pressed(move |_, _, _, _| stop());
            bar.add_controller(drag);
        }
    }
    r.com_text.connect_activate_link(move |l, uri| {
        if let Some(rf) = Ref::from_uri(uri) {
            crate::peek::at(&c, l, &rf);
        }
        glib::Propagation::Stop
    });

    // a new colour set from Preferences: the Cross-references dots follow
    let w = Rc::downgrade(r);
    ctx.on_colours(move || {
        if let Some(r) = w.upgrade() {
            r.update_panel();
        }
    });
    let w = Rc::downgrade(r);
    ctx.set_open_ref(move |rf| {
        if let Some(r) = w.upgrade() {
            r.open_asked(rf);
            // a page that sent you here may ask for a section of the panel:
            // the cross-reference page's links come along as Cross-references
            if let Some(section) = r.ctx.open_with.take() {
                r.panel_stack.set_visible_child_name(section);
                r.update_panel();
            }
        }
    });

}

/// First fill, then the More menu, listening and the keyboard.
fn menus(r: &Rc<Reader>, ctx: &Rc<Ctx>, c: &Controls) {
    let Controls { arcs_b, copy_ch_b, export_b, more_pop, present_b, verse_pop, .. } = c.clone();
    r.fill_versions();
    r.fill_books();
    r.render();
    {
        let pl = r.player.clone();
        r.listen_toggle.connect_toggled(move |t| {
            if t.is_active() {
                pl.show();
                if t.is_focus() {
                    let pl = pl.clone();
                    glib::timeout_add_local_once(std::time::Duration::from_millis(150), move || pl.focus_play());
                }
            } else if pl.is_shown() {
                pl.hide();
            }
        });
        let lt = r.listen_toggle.clone();
        r.player
            .root
            .connect_reveal_child_notify(move |rv| lt.set_active(rv.reveals_child()));
        let w = Rc::downgrade(r);
        r.player.set_on_next(move || {
            if let Some(r) = w.upgrade() {
                r.step_chapter(1);
            }
        });
        let w = Rc::downgrade(r);
        r.player.set_on_prev(move || {
            if let Some(r) = w.upgrade() {
                r.step_chapter(-1);
            }
        });
        // the voice reads the chapter on screen, and follows along in it
        let w = Rc::downgrade(r);
        r.player.set_verses(move || {
            let Some(r) = w.upgrade() else { return (vec![], 0, String::new()) };
            let Some(m) = r.primary() else { return (vec![], 0, String::new()) };
            let (bk, c) = {
                let st = r.state.borrow();
                (st.book.clone(), st.chapter.max(1))
            };
            let verses: Vec<(u16, String)> = m.chapter(&bk, c).into_iter().filter_map(|(v, _)| m.verse_plain(&bk, c, v).map(|t| (v, t))).collect();
            // from where you are, not from the top; the last verse is the end
            let sel = r.state.borrow().sel;
            let from = if sel > 1 && verses.last().is_some_and(|l| l.0 > sel) { sel } else { 0 };
            (verses, from, m.lang())
        });
        let w = Rc::downgrade(r);
        r.player.set_on_verse(move |v| {
            // (it's marked, and the verse you're on stays yours: a note being
            // written went to the verse being read. The player knows where it
            // was, to go on from there)
            if let Some(r) = w.upgrade() {
                r.mark_reading(v);
            }
        });
        let w = Rc::downgrade(r);
        ctx.set_play_audio(move |book, chapter| {
            if let Some(r) = w.upgrade() {
                r.open(&Ref::new(book, chapter, 0));
                r.player.play_recording();
            }
        });
    }
    {
        let c = r.ctx.clone();
        let p = more_pop.clone();
        let w = Rc::downgrade(r);
        arcs_b.connect_clicked(move |_| {
            p.popdown();
            // the menu names the rainbow: open the drawing, not the verse
            // map, on the verse whose links these are
            if let Some(r) = w.upgrade() {
                let st = r.state.borrow();
                if st.chapter > 0 {
                    let at = Ref::new(&st.book, st.chapter, st.sel);
                    drop(st);
                    return c.show_links_of(&at);
                }
            }
            c.show_xref_view(None);
        });
        let w = Rc::downgrade(r);
        let p = more_pop.clone();
        present_b.connect_clicked(move |_| {
            p.popdown();
            if let Some(r) = w.upgrade() {
                if let Some(m) = r.primary() {
                    let st = r.state.borrow();
                    crate::present::present(&r.ctx, m, &st.book, st.chapter.max(1), st.sel);
                }
            }
        });
        let w = Rc::downgrade(r);
        let p = more_pop.clone();
        export_b.connect_clicked(move |_| {
            p.popdown();
            if let Some(r) = w.upgrade() {
                if let Some(m) = r.primary() {
                    let (b, c) = {
                        let st = r.state.borrow();
                        (st.book.clone(), st.chapter.max(1))
                    };
                    crate::export::export_chapter(&r.ctx, &m, &b, c);
                }
            }
        });
        let w = Rc::downgrade(r);
        let p = more_pop.clone();
        copy_ch_b.connect_clicked(move |b| {
            p.popdown();
            if let Some(r) = w.upgrade() {
                if let Some(m) = r.primary() {
                    let (bk, c) = {
                        let st = r.state.borrow();
                        (st.book.clone(), st.chapter.max(1))
                    };
                    let name = Ref::new(&bk, c, 0).named();
                    let mut text = format!("{name} {c} ({})\n\n", m.abbreviation());
                    for (v, _) in m.chapter(&bk, c) {
                        if let Some(t) = m.verse_plain(&bk, c, v) {
                            text.push_str(&format!("{v} {}\n", t.trim()));
                        }
                    }
                    b.clipboard().set_text(&text);
                    r.ctx.toast(crate::i18n::t("Chapter copied").as_str());
                }
            }
        });
    }
    {
        let w = Rc::downgrade(r);
        verse_pop.connect_show(move |_| {
            if let Some(r) = w.upgrade() {
                r.fill_verses();
                // the verse the button says, marked
                let at = r.verse_btn.label().and_then(|l| l.trim_start_matches("v. ").parse().ok()).unwrap_or(0);
                r.name_verse(at);
            }
        });
    }
}

/// For screenshots and tests: BIBLE_APP_* variables open parts of the reader at start.
fn test_hooks(r: &Rc<Reader>) {
    if std::env::var("BIBLE_APP_PRESENT").is_ok() {
        let rr = r.clone();
        glib::timeout_add_local_once(std::time::Duration::from_millis(800), move || {
            if let Some(m) = rr.primary() {
                let st = rr.state.borrow();
                crate::present::present(&rr.ctx, m, &st.book, st.chapter.max(1), st.sel);
            }
        });
    }
    if std::env::var("BIBLE_APP_AUDIO").is_ok() {
        r.player.show();
    }
    if std::env::var("BIBLE_APP_PARALLEL").is_ok() {
        r.par_toggle.set_active(true);
    }
    if std::env::var("BIBLE_APP_INTERLINEAR").is_ok() {
        r.il_toggle.set_active(true);
    }
    if let Ok(t) = std::env::var("BIBLE_APP_TAB") {
        r.panel_stack.set_visible_child_name(&t);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reader_builds_and_wires_itself() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let r = Reader::new(&ctx);
            let me = r.me.borrow().upgrade().expect("the reader knows itself");
            assert!(Rc::ptr_eq(&me, &r));
            assert!(!r.il_revealer.is_visible(), "the Original pane is out of the layout until opened");
            // the picker's back button returns to the book list
            r.picker_stack.set_visible_child_name("chapters");
            let mut w = r.picker_stack.child_by_name("chapters").and_then(|p| p.first_child());
            while let Some(c) = w.clone() {
                if let Ok(b) = c.clone().downcast::<gtk::Box>() {
                    if let Some(btn) = b.first_child().and_then(|f| f.downcast::<gtk::Button>().ok()) {
                        btn.emit_clicked();
                        break;
                    }
                }
                w = c.next_sibling();
            }
            assert_eq!(r.picker_stack.visible_child_name().as_deref(), Some("books"));
        });
    }

    #[test]
    fn opening_the_original_never_overflows_the_window() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let r = Reader::new(&ctx);
            // a fixed 900 px, too narrow for the text, the Original and the panel
            // (with no window manager, a window may grow to fit)
            let win = gtk::Window::builder().default_width(900).default_height(700).resizable(false).child(&r.root).build();
            win.present();
            r.split.set_show_sidebar(true);
            r.il_revealer.set_transition_duration(0);
            r.il_revealer.set_visible(true);
            r.il_revealer.set_reveal_child(true);
            // as the app does: check the fit as the pane opens, before the window can grow
            r.fit_width();
            for _ in 0..20 {
                crate::testutil::pump();
            }
            let (app, reader, panel) = r.needed();
            assert!(app + reader + panel <= 900, "needs {app}+{reader}+{panel} px, has 900");
            assert!(r.split.shows_sidebar(), "the Original goes under the text, so the panel needn't step aside");
        });
    }
}

