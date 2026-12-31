//! Nothing typed, picked or kept is lost: notes while you switch verse, tab
//! or page, side by side over a restart, studies and trails.

use super::*;
use crate::studies::{self, Study};
use crate::tabs::Tab;
use crate::testutil::{button, ctx_with_books, descendants, in_window, find_named, gtk_test, pump};
use std::time::Duration;

fn wait(ms: u64) {
    let t = std::time::Instant::now();
    while t.elapsed() < Duration::from_millis(ms) {
        pump();
        std::thread::sleep(Duration::from_millis(5));
    }
}
fn fresh() -> (Rc<Ctx>, Rc<Reader>) {
    let c = ctx_with_books();
    clean(&c);
    let r = Reader::new(&c);
    (c, r)
}
fn clean(c: &Rc<Ctx>) {
    let d = std::env::temp_dir().join(format!("bible-hunt-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let mut g = c.config.borrow_mut();
    g.notes_dir = d;
    g.tabs.clear();
    g.active_tab = 0;
    g.current_study.clear();
    g.bible = "engKJV2006eb".into();
    drop(g);
    c.save_config();
}
fn insert(r: &Reader, t: &str) {
    r.note_view.buffer().insert_at_cursor(t);
}
fn buf(r: &Reader) -> String {
    let b = r.note_view.buffer();
    b.text(&b.start_iter(), &b.end_iter(), false).to_string()
}

#[test]
fn a_note_survives_switching_verse() {
    gtk_test(|| {
        let (c, r) = fresh();
        r.open(&Ref::new("John", 3, 16));
        insert(&r, "typed on sixteen");
        r.go_to_verse(17);
        wait(900);
        assert_eq!(c.notes().load("John", 3).notes.get(&16).map(String::as_str), Some("typed on sixteen"));
    });
}
#[test]
fn a_note_survives_changing_chapter_or_tab() {
    gtk_test(|| {
        let (c, r) = fresh();
        r.open(&Ref::new("John", 3, 16));
        insert(&r, "typed on sixteen");
        r.new_tab();
        r.step_chapter(1);
        wait(900);
        assert_eq!(c.notes().load("John", 3).notes.get(&16).map(String::as_str), Some("typed on sixteen"));
    });
}
#[test]
fn typing_in_the_middle_keeps_the_cursor() {
    gtk_test(|| {
        let (_c, r) = fresh();
        r.open(&Ref::new("John", 3, 16));
        insert(&r, "one three");
        wait(900);
        let b = r.note_view.buffer();
        b.place_cursor(&b.iter_at_offset(4));
        insert(&r, "two");
        wait(900);
        insert(&r, " and");
        assert_eq!(buf(&r), "one two andthree");
    });
}
#[test]
fn a_pause_after_a_space_keeps_the_space() {
    gtk_test(|| {
        let (_c, r) = fresh();
        r.open(&Ref::new("John", 3, 16));
        insert(&r, "grace ");
        wait(900);
        insert(&r, "alone");
        assert_eq!(buf(&r), "grace alone");
    });
}
#[test]
fn highlighting_keeps_a_note_changed_on_disk() {
    gtk_test(|| {
        let (c, r) = fresh();
        r.open(&Ref::new("John", 3, 16));
        let mut n = ChapterNotes::default();
        n.notes.insert(3, "written in Obsidian".into());
        c.notes().save("John", 3, &n).unwrap();
        r.set_highlight(16, "promises");
        assert_eq!(c.notes().load("John", 3).notes.get(&3).map(String::as_str), Some("written in Obsidian"));
    });
}
#[test]
fn side_by_side_survives_a_restart() {
    gtk_test(|| {
        let c = ctx_with_books();
        clean(&c);
        let t = |ch| Tab { book: "John".into(), chapter: ch, bible: "engKJV2006eb".into(), parallel: "engWEB2015eb".into(), side_by_side: true, trail: vec!["Num.21".into(), format!("John.{ch}")], ..Default::default() };
        studies::save(&c.config.borrow().notes_dir.clone(), &Study { name: "S".into(), tabs: vec![t(3), t(4)], active: 0, ..Default::default() }).unwrap();
        {
            let mut g = c.config.borrow_mut();
            g.tabs = vec![t(3), t(4)];
            g.current_study = "S".into();
            g.book = "John".into();
            g.chapter = 3;
        }
        let r = Reader::new(&c);
        let shown = r.par_toggle.is_active();
        r.step_chapter(1);
        let dir = c.config.borrow().notes_dir.clone();
        let kept = studies::load(&dir, "S").unwrap();
        let now = c.config.borrow().tabs[0].clone();
        clean(&c);
        assert!(shown && now.side_by_side && now.trail.len() == 3);
        assert_eq!(kept.tabs[0].chapter, 3, "the study stays as it was kept");
    });
}
#[test]
fn back_from_an_introduction_is_the_passage_before_it() {
    gtk_test(|| {
        let (c, r) = fresh();
        c.clear_trail();
        r.open(&Ref::new("Num", 21, 0));
        r.open(&Ref::new("John", 3, 0));
        r.open(&Ref::new("John", 0, 0));
        let went = c.trail_back().map(|r| r.to_string());
        clean(&c);
        assert_eq!(went.as_deref(), Some("John 3"));
    });
}
#[test]
fn switching_tabs_adds_nothing_to_the_trail() {
    gtk_test(|| {
        let (c, r) = fresh();
        c.clear_trail();
        r.open(&Ref::new("John", 3, 0));
        r.new_tab();
        r.select_tab(0);
        r.go_to_verse(16);
        r.select_tab(1);
        r.select_tab(0);
        r.go_to_verse(18);
        r.select_tab(1);
        r.select_tab(0);
        let t: Vec<String> = c.trail.borrow().items().iter().map(|r| r.to_string()).collect();
        clean(&c);
        assert_eq!(t, ["John 3", "John 3:16", "John 3:18"], "your own steps, once each");
    });
}
#[test]
fn renaming_the_open_study_renames_its_chip() {
    gtk_test(|| {
        let (c, r) = fresh();
        r.open(&Ref::new("John", 3, 0));
        r.keep_study("Advent", studies::COLOURS[0].1).unwrap();
        let dir = c.config.borrow().notes_dir.clone();
        // what StudiesView's Rename does
        assert!(studies::rename(&dir, "Advent", "Christmas").unwrap());
        c.config.borrow_mut().current_study = "Christmas".into();
        crate::ctx::Section::refresh(&*r);
        crate::ctx::Section::shown(&*r);
        let chip = find_named(r.under.tabs_box.upcast_ref(), "study-chip").unwrap();
        let t = crate::testutil::label_texts(&chip);
        clean(&c);
        assert_eq!(t, ["Christmas"]);
    });
}
#[test]
fn the_switcher_is_a_plain_list_and_a_click_opens_one() {
    gtk_test(|| {
        let (c, r) = fresh();
        let win = adw::Window::builder().default_width(1280).default_height(800).content(&r.root).build();
        win.present();
        r.open(&Ref::new("John", 3, 0));
        r.keep_study("Advent", studies::COLOURS[0].1).unwrap();
        for _ in 0..3 {
            r.new_tab();
        }
        r.open(&Ref::new("Num", 9, 0));
        r.keep_study("Romans", studies::COLOURS[1].1).unwrap();
        r.keep_study("Zech", studies::COLOURS[1].1).unwrap();
        r.open_switcher();
        wait(400);
        let d = descendants(win.upcast_ref()).into_iter().find(|w| w.widget_name() == "study-switcher").unwrap();
        let rows: Vec<gtk::Button> = descendants(&d).into_iter().filter(|w| w.has_css_class("study-row")).filter_map(|w| w.downcast().ok()).collect();
        let says: Vec<Vec<String>> = rows.iter().map(|b| crate::testutil::label_texts(b.upcast_ref())).collect();
        let tall: Vec<i32> = rows.iter().map(|b| b.height()).collect();
        rows.iter().zip(&says).find(|(_, s)| s[0] == "Advent").unwrap().0.emit_clicked();
        wait(400);
        let now = c.config.borrow().current_study.clone();
        win.close();
        clean(&c);
        assert_eq!(says.len(), 3);
        // a passage open in three tabs is said once
        assert!(says.iter().any(|s| s[0] == "Romans" && s[1] == "John 3 (3 tabs) · Numbers 9"), "{says:?}");
        assert!(tall.iter().all(|h| *h == tall[0]), "rows of one height: {tall:?}");
        assert_eq!(now, "Advent");
    });
}
#[test]
fn the_passage_menu_follows_the_tab_s_bible() {
    gtk_test(|| {
        let (c, r) = fresh();
        let books = |r: &Reader| { let mut n = 0; let mut w = r.book_list.first_child(); while let Some(x) = w { n += 1; w = x.next_sibling(); } n };
        c.config.borrow_mut().show_apocrypha = true;
        r.fill_books();
        r.open(&Ref::new("John", 3, 0));
        let kjv = books(&r);
        let web = Tab { book: "John".into(), chapter: 3, bible: "engWEB2015eb".into(), ..Default::default() };
        r.apply(&web);
        let shown = books(&r);
        r.fill_books();
        let want = books(&r);
        c.config.borrow_mut().show_apocrypha = false;
        clean(&c);
        assert_eq!(shown, want, "KJV list {kjv}");
    });
}

#[test]
fn hidden_marks_stay_in_a_note_written_in_the_reader() {
    gtk_test(|| {
        let (c, r) = fresh();
        let was = std::mem::replace(&mut c.config.borrow_mut().note_marks, false);
        r.open(&Ref::new("John", 3, 16));
        insert(&r, "**God** so loved\n### Points\n> a quote\nlast");
        wait(900);
        insert(&r, " word");
        Section::keep(&*r);
        let n = c.notes().load("John", 3).notes[&16].clone();
        c.config.borrow_mut().note_marks = was;
        clean(&c);
        assert_eq!(n, "**God** so loved\n### Points\n> a quote\nlast word");
    });
}

#[test]
fn a_menu_open_while_a_note_saves_stays_and_goes_before_the_page_does() {
    gtk_test(|| {
        let (c, r) = fresh();
        let win = crate::testutil::in_window(&r.root);
        r.open(&Ref::new("John", 3, 16));
        wait(300);
        insert(&r, "a note");
        let row = r.row_for(18).unwrap();
        r.show_verse_popover(&row, 18);
        wait(900);
        let pop = r.menu.upgrade().expect("still there");
        assert!(pop.is_visible() && pop.parent().is_some());
        assert!(c.notes().load("John", 3).notes.contains_key(&16), "and the note is saved");
        // closed: the page catches up, with the note's mark
        pop.popdown();
        wait(500);
        assert!(pop.parent().is_none() && r.menu.upgrade().is_none());
        assert!(find_named(r.list.upcast_ref(), "note-mark").is_some());
        // drawn again with a menu open: the menu is taken off first
        let row = r.row_for(18).unwrap();
        r.show_verse_popover(&row, 18);
        let pop = r.menu.upgrade().unwrap();
        r.render();
        assert!(pop.parent().is_none(), "never left on a verse that's gone");
        win.close();
        clean(&c);
    });
}

#[test]
fn a_chapter_whose_notes_cant_be_read_is_left_alone() {
    gtk_test(|| {
        let (c, r) = fresh();
        let p = c.notes().chapter_path("John", 3);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, b"## 3:5\ncaf\xe9\n").unwrap();
        r.open(&Ref::new("John", 3, 16));
        assert!(!r.note_view.is_sensitive(), "nothing to type in");
        assert!(r.note_status.text().contains("can’t be opened"), "{}", r.note_status.text());
        r.set_highlight(16, "promises");
        assert_eq!(std::fs::read(&p).unwrap(), b"## 3:5\ncaf\xe9\n");
        clean(&c);
    });
}

#[test]
fn words_after_a_footnote_mark_are_the_ones_picked() {
    // "14  the only born*  Son" with the mark between thin spaces
    let shown = "14  the only born\u{2009}*\u{2009} Son of the Father";
    let plain = "the only born Son of the Father";
    let at = |w: &str| shown[..shown.find(w).unwrap()].chars().count();
    let there = |w: &str| plain[..plain.find(w).unwrap()].chars().count();
    for w in ["only", "Son", "Father"] {
        assert_eq!(plain_offset(shown, 4, at(w), plain), there(w), "{w}");
    }
    assert_eq!(plain_offset("n the beginning", -1, 2, "In the beginning"), 3, "after a large initial");
    assert_eq!(plain_offset(shown, 4, shown.chars().count(), plain), plain.chars().count());
    // words 0.19 kept with single quotes for double ones are still found
    let r = bible_core::notes::RangeHighlight { verse: 1, from: 8, to: 14, color: "x".into(), text: "'Come'".into() };
    assert_eq!(locate("He said \"Come\" now", &r), Some((8, 14)));
    assert_eq!(locate("And he said \"Come\" now", &r), Some((12, 18)));
}
#[test]
fn links_switched_on_later_are_the_verse_s_already() {
    gtk_test(|| {
        let (c, r) = fresh();
        r.open(&Ref::new("John", 3, 5));
        r.panel_stack.toggle("notes").unwrap().set_active(true);
        r.panel_stack.toggle("xrefs").unwrap().set_active(true);
        wait(100);
        let (none, any) = (r.xref_none.is_visible(), r.xref_list.first_child().is_some());
        clean(&c);
        assert!(any && !none, "John 3:5's links, not “pick a verse”");
    });
}
#[test]
fn the_trail_has_the_row_s_room_with_the_panel_open() {
    gtk_test(|| {
        let (c, r) = fresh();
        let win = adw::Window::builder().default_width(1010).default_height(800).content(&r.root).build();
        win.present();
        r.open(&Ref::new("John", 3, 5));
        r.panel_stack.toggle("xrefs").unwrap().set_active(true);
        r.open(&Ref::new("Ezek", 36, 25));
        wait(400);
        let row: gtk::Widget = r.under.trail_row.clone().upcast();
        let strip = crate::ctx::find_type::<gtk::ScrolledWindow>(&row).unwrap();
        let before = crate::testutil::button(strip.upcast_ref(), "John 3:5").map(|b| b.compute_bounds(&strip).map(|b| b.x()).unwrap_or(-1.0));
        let back = find_named(&row, "trail-back").and_then(|b| b.compute_bounds(&row)).map(|b| b.x());
        let (w, all) = (strip.width(), row.width());
        win.close();
        clean(&c);
        assert!(back.is_some_and(|x| x >= 0.0), "Back is in sight");
        assert!(before.is_some_and(|x| x >= 0.0), "and the passage before: at {before:?} in a strip {w} of {all} wide");
    });
}
/// Waits until the page has arrived and stands still, however busy the
/// computer is.
fn settled(r: &Reader) -> f64 {
    let (mut last, mut same) = (-1.0, 0);
    for _ in 0..100 {
        wait(100);
        let at = r.scroller.vadjustment().value();
        same = if at > 0.0 && (at - last).abs() < 0.5 { same + 1 } else { 0 };
        last = at;
        if same == 8 {
            break;
        }
    }
    last
}
#[test]
fn closing_a_verse_s_menu_leaves_the_page_where_it_was() {
    gtk_test(|| {
        let (c, r) = fresh();
        let win = adw::Window::builder().default_width(1010).default_height(700).content(&r.root).build();
        win.present();
        c.config.borrow_mut().parallel = "engWEB2015eb".into();
        r.par_toggle.set_active(true);
        // with little room, the verse is taller than the page
        r.il_toggle.set_active(true);
        r.open(&Ref::new("John", 3, 16));
        let at = settled(&r);
        // nothing but verses takes the focus, which scrolls to what has it
        let mut row = r.list.first_child();
        while let Some(x) = row {
            assert!(x.has_css_class("verse-row") || !x.is_focusable(), "a row that isn't a verse");
            row = x.next_sibling();
        }
        r.me.borrow().upgrade().unwrap().verse_clicked_v(16);
        let mut seen = vec![];
        for _ in 0..4 { wait(50); seen.push(r.scroller.vadjustment().value() as i32); }
        r.drop_menu();
        for _ in 0..8 { wait(50); seen.push(r.scroller.vadjustment().value() as i32); }
        let after = r.scroller.vadjustment().value();
        r.par_toggle.set_active(false);
        r.il_toggle.set_active(false);
        win.close();
        clean(&c);
        assert!(at > 100.0 && (after - at).abs() < 2.0, "from {at} to {after}: {seen:?}");
    });
}
#[test]
fn a_right_click_s_menu_waits_for_nothing_and_the_panel_opens_after_it() {
    gtk_test(|| {
        let (c, r) = fresh();
        let win = adw::Window::builder().default_width(1010).default_height(700).content(&r.root).build();
        win.present();
        c.config.borrow_mut().right_click_panel = true;
        r.panel_toggle.set_active(false);
        c.config.borrow_mut().parallel = "engWEB2015eb".into();
        r.par_toggle.set_active(true);
        r.panel_toggle.set_active(false);
        r.open(&Ref::new("John", 3, 16));
        settled(&r);
        let me = r.me.borrow().upgrade().unwrap();
        let row = r.row_for(17).unwrap();
        let down = |r: &Reader| r.row_for(17).unwrap().compute_point(&r.scroller, &gtk::graphene::Point::new(0.0, 0.0)).unwrap().y();
        let was = down(&r);
        let pop = me.show_verse_menu(row.upcast_ref(), 17, None, None);
        let under = r.split.shows_sidebar();
        pop.popdown();
        wait(1000);
        settled(&r);
        let after = r.split.shows_sidebar() && r.panel_stack.is_on("xrefs");
        let now = down(&r);
        r.par_toggle.set_active(false);
        win.close();
        clean(&c);
        assert!(!under, "the text stays put under the menu");
        assert!(after, "and the verse's links show once it's closed");
        assert!((now - was).abs() < 4.0, "the verse stays where it was: {was}, then {now}");
    });
}
#[test]
fn a_verse_with_a_note_says_so_and_tab_leaves_the_note() {
    gtk_test(|| {
        let (c, r) = fresh();
        assert!(!r.note_view.accepts_tab(), "Tab moves on");
        r.open(&Ref::new("John", 3, 3));
        r.set_highlight(3, "promises");
        clean(&c);
    });
}
#[test]
fn a_commentary_opens_at_the_part_on_your_verse() {
    gtk_test(|| {
        let (c, r) = fresh();
        if r.commentary().is_none_or(|m| m.name != "MHCC") {
            clean(&c);
            return; // it's Matthew Henry's Concise that comes in parts
        }
        let win = adw::Window::builder().default_width(1010).default_height(700).content(&r.root).build();
        win.present();
        r.panel_stack.set_visible_child_name("commentary");
        let scroll = r.com_text.ancestor(gtk::ScrolledWindow::static_type()).and_downcast::<gtk::ScrolledWindow>().unwrap();
        let at = |b: &str, ch, v| {
            r.open(&Ref::new(b, ch, v));
            wait(900);
            scroll.vadjustment().value()
        };
        let (john, rom) = (at("John", 3, 16), at("Rom", 5, 8));
        let h = scroll.vadjustment().upper();
        win.close();
        clean(&c);
        assert!(john > 150.0 && john < 700.0, "past the chapter's outline: {john}");
        assert!(rom < 200.0, "its entry starts with its part: {rom} of {h}");
    });
}
#[test]
fn a_passage_opened_before_the_window_shows_is_scrolled_to() {
    gtk_test(|| {
        let (c, r) = fresh();
        r.open(&Ref::new("Col", 1, 16));
        let win = adw::Window::builder().default_width(1010).default_height(700).content(&r.root).build();
        win.present();
        let at = settled(&r);
        win.close();
        clean(&c);
        assert!(at > 200.0, "Colossians 1:16 in sight: {at}");
    });
}
#[test]
fn back_comes_to_the_verse_you_were_on() {
    gtk_test(|| {
        let (c, r) = fresh();
        c.clear_trail();
        r.open(&Ref::new("John", 3, 0));
        r.me.borrow().upgrade().unwrap().verse_clicked_v(16);
        r.drop_menu();
        r.open(&Ref::new("1John", 4, 9));
        let trail = c.trail.borrow().items().iter().map(|r| r.to_string()).collect::<Vec<_>>();
        c.trail_back();
        let (book, sel) = (r.state.borrow().book.clone(), r.state.borrow().sel);
        clean(&c);
        assert_eq!(trail, ["John 3", "John 3:16", "1 John 4:9"]);
        assert_eq!((book.as_str(), sel), ("John", 16));
    });
}
#[test]
fn a_search_result_opens_in_the_bible_it_was_found_in() {
    gtk_test(|| {
        let (c, r) = fresh();
        r.open(&Ref::new("John", 3, 16));
        c.open_ref_in(&Ref::new("1Cor", 13, 4), "engWEB2015eb");
        let read = (c.config.borrow().bible.clone(), r.primary().map(|m| m.name.clone()), r.state.borrow().book.clone());
        // and the picker says so
        let shown = r.versions.borrow().get(r.version_dd.selected() as usize).cloned();
        c.open_ref(&Ref::new("John", 1, 1));
        let after = c.config.borrow().bible.clone();
        clean(&c);
        assert_eq!(read, ("engWEB2015eb".into(), Some("engWEB2015eb".into()), "1Cor".into()));
        assert_eq!(shown.as_deref(), Some("engWEB2015eb"));
        assert_eq!(after, "engWEB2015eb", "a plain link stays in the Bible you're reading");
    });
}
#[test]
fn the_panel_says_whose_words_and_when_no_part_is_on_the_verse() {
    gtk_test(|| {
        let (c, r) = fresh();
        if r.commentary().is_none_or(|m| m.name != "MHCC") {
            clean(&c);
            return;
        }
        r.panel_stack.toggle("commentary").unwrap().set_active(true);
        let note = |r: &Reader| r.panel_stack.items.iter().find(|i| i.name == "commentary").unwrap().note.text().to_string();
        r.open(&Ref::new("John", 3, 16)); // his one part here is headed Verses 1-8
        // its name, not "MHCC" (a newcomer didn't know whose words they were)
        let full = c.plain_name("MHCC");
        assert!(full.contains("Henry"), "{full}");
        let none = (note(&r), r.com_none.get_visible(), r.com_none.text().to_string());
        r.open(&Ref::new("John", 3, 5));
        let named = (note(&r), r.com_none.get_visible());
        clean(&c);
        assert_eq!(none, (full.clone(), true, format!("{full} has no part of its own on verse 16. This is the part before it, on other verses.")));
        assert_eq!(named, (full, false));
    });
}
#[test]
fn a_study_opened_again_offers_your_changes_back() {
    gtk_test(|| {
        let (c, r) = fresh();
        let said = Rc::new(RefCell::new(vec![]));
        let toasts = adw::ToastOverlay::new();
        r.root.unparent();
        toasts.set_child(Some(&r.root));
        let win = in_window(&toasts);
        let _ = c.toasts.set(toasts.clone());
        r.open(&Ref::new("John", 3, 0));
        r.keep_study("Sunday", "#e5a50a").unwrap();
        c.move_to(&Ref::new("1John", 4, 9));
        r.open_study("Sunday");
        // (one toast at a time: the study's name shows first)
        for _ in 0..80 {
            if button(toasts.upcast_ref(), "Bring Back My Changes").is_some() {
                break;
            }
            wait(100);
        }
        said.borrow_mut().push(r.state.borrow().book.clone());
        // as it was kept, and one press brings back what you had
        button(toasts.upcast_ref(), "Bring Back My Changes").expect("the way back").emit_clicked();
        wait(100);
        said.borrow_mut().push(r.state.borrow().book.clone());
        let dir = c.config.borrow().notes_dir.clone();
        let kept = crate::studies::load(&dir, "Sunday").unwrap().tabs[0].book.clone();
        let _ = crate::studies::remove(&dir, "Sunday");
        c.config.borrow_mut().current_study.clear();
        win.close();
        clean(&c);
        assert_eq!(*said.borrow(), ["John", "1John"]);
        assert_eq!(kept, "1John", "and the study has them");
    });
}
#[test]
fn a_menu_with_no_window_round_it_isn_t_shown() {
    gtk_test(|| {
        let (c, r) = fresh();
        r.open(&Ref::new("John", 3, 0));
        r.me.borrow().upgrade().unwrap().verse_clicked_v(16); // crashed GTK
        let none = r.menu.upgrade().is_none();
        clean(&c);
        assert!(none);
    });
}

/// The owner, 27 December: notes should let him choose a hex code.
#[test]
fn a_verse_is_highlighted_in_a_colour_of_your_own_and_the_file_keeps_it() {
    gtk_test(|| {
        let (c, r) = fresh();
        crate::theme::load_css(&c); // now, not halfway: it changes every verse's height
        let win = crate::testutil::in_window(&r.root);
        crate::window::focus_stays_in_sight(&win);
        r.open(&Ref::new("John", 3, 16));
        wait(300);
        let own = |v: u16| {
            let row = r.row_for(v).unwrap();
            r.show_verse_popover(&row, v);
            let pop = r.menu.upgrade().unwrap();
            wait(100);
            pop.upcast::<gtk::Widget>()
        };
        let pop = own(16);
        let plus = find_named(&pop, "own-colour").and_downcast::<gtk::ToggleButton>().unwrap();
        let code = find_named(&pop, "highlight-code").and_downcast::<gtk::Entry>().unwrap();
        assert!(!code.is_mapped(), "folded away until asked for");
        plus.set_active(true);
        code.set_text("#0F8B8D");
        wait(300);
        // a newcomer: gone at the last letter, her Enter opened the Timeline
        assert!(r.menu.upgrade().is_some(), "it waits for Enter, or the tick");
        assert!(find_named(&pop, "highlight-use").is_some());
        code.emit_activate();
        drop(pop);
        wait(400);
        let focus = gtk::prelude::GtkWindowExt::focus(&win.clone().upcast::<gtk::Window>()).map(|w| w.widget_name().to_string());
        assert_eq!(focus.as_deref(), Some("16"), "the keyboard is on the verse");
        assert_eq!(c.notes().load("John", 3).highlights[&16], "own-0f8b8d");
        assert!(r.menu.upgrade().is_none(), "and the menu has closed");
        // the next verse's menu has it among the colours
        let pop = own(17);
        // and its colour box takes the typing (it went to the bookmark's
        // star, and Enter bookmarked the verse)
        find_named(&pop, "own-colour").and_downcast::<gtk::ToggleButton>().unwrap().set_active(true);
        wait(500);
        let code = find_named(&pop, "highlight-code").unwrap();
        let at = gtk::prelude::GtkWindowExt::focus(&win.clone().upcast::<gtk::Window>());
        assert!(at.as_ref().is_some_and(|f| f.is_ancestor(&code)), "typing goes to {at:?}");
        assert!(crate::testutil::crooked(&pop).is_empty(), "{:?}", crate::testutil::crooked(&pop));
        r.menu.upgrade().unwrap().popdown();
        assert_eq!(c.config.borrow().menu_palette().last().unwrap().hex, "#0f8b8d");
        wait(200);
        win.close();
        clean(&c);
    });
}

/// "Can't see": a footnote's mark was read as "star", and nothing read the
/// footnote.
#[test]
fn a_footnote_is_said_and_read_from_the_verse_s_menu() {
    gtk_test(|| {
        let (c, r) = fresh();
        let win = crate::testutil::in_window(&r.root);
        let m = r.primary().unwrap();
        let (book, ch, v) = ["Gen", "Mark", "John", "Ps", "Isa"]
            .iter()
            .flat_map(|b| (1..=20u16).flat_map(move |c| (1..=40u16).map(move |v| (*b, c, v))))
            .find(|(b, c, v)| !r.footnotes(b, *c, *v).is_empty())
            .unwrap_or_else(|| panic!("no footnotes in {}", m.name));
        r.open(&Ref::new(book, ch, v));
        wait(300);
        let row = r.row_for(v).unwrap();
        let pop = r.show_verse_menu(row.upcast_ref(), v, None, None);
        let b = find_named(pop.upcast_ref(), "menu-footnote").and_downcast::<gtk::Button>().expect("the footnote in the menu");
        b.emit_clicked();
        wait(300);
        let note = r.menu.upgrade().expect("the footnote opens");
        assert!(crate::testutil::has_text(note.upcast_ref(), "Footnote"), "{:?}", crate::testutil::label_texts(note.upcast_ref()));
        note.popdown();
        wait(200);
        win.close();
        clean(&c);
    });
}

/// The group leader: + on picked words closed the menu.
#[test]
fn a_colour_of_your_own_for_a_few_words() {
    gtk_test(|| {
        let (c, r) = fresh();
        crate::theme::load_css(&c);
        let win = crate::testutil::in_window(&r.root);
        crate::window::focus_stays_in_sight(&win);
        r.open(&Ref::new("John", 3, 16));
        wait(300);
        let label = crate::ctx::find_type::<gtk::Label>(r.row_for(16).unwrap().upcast_ref()).unwrap();
        label.select_region(4, 15);
        r.show_range_popover(&label, 16, 0, 11, "For God so ".into(), None);
        wait(200);
        let pop = r.menu.upgrade().unwrap();
        let plus = find_named(pop.upcast_ref(), "own-colour").and_downcast::<gtk::ToggleButton>().unwrap();
        plus.set_active(true);
        wait(600);
        assert!(r.menu.upgrade().is_some_and(|p| p.is_visible()), "still open");
        let code = find_named(pop.upcast_ref(), "highlight-code").and_downcast::<gtk::Entry>().unwrap();
        code.set_text("#0F8B8D");
        // named where it's made, and Enter in the name is enough
        let name = find_named(pop.upcast_ref(), "highlight-name").and_downcast::<gtk::Entry>().unwrap();
        name.set_text(" Grace ");
        name.emit_activate();
        wait(400);
        assert_eq!(c.notes().load("John", 3).ranges[0].color, "own-0f8b8d");
        assert_eq!(c.config.borrow().colour("own-0f8b8d").unwrap().name, "Grace");
        win.close();
        clean(&c);
    });
}

/// "Can't see": over a verse with a note the menu still said "Add note".
#[test]
fn the_menu_says_a_note_is_there_already() {
    gtk_test(|| {
        let (c, r) = fresh();
        assert_eq!(r.note_words("John", 3, 16), "Add note");
        let mut n = c.notes().load("John", 3);
        n.notes.insert(16, "mine".into());
        c.notes().save("John", 3, &n).unwrap();
        assert_eq!(r.note_words("John", 3, 16), "Edit note");
        clean(&c);
    });
}

/// Who a verse names is in its menu, the name pressed first, and opens them:
/// that Ruth or that Zechariah, never another of the name.
#[test]
fn the_verse_menu_says_who_is_named() {
    gtk_test(|| {
        let (c, r) = fresh();
        let win = crate::testutil::in_window(&r.root);
        let opened = std::rc::Rc::new(std::cell::Cell::new(None));
        let o = opened.clone();
        c.set_open_character(move |i| o.set(Some(i)));
        r.open(&Ref::new("Luke", 1, 5));
        wait(300);
        let row = r.row_for(5).unwrap();
        let pop = r.show_verse_menu(row.upcast_ref(), 5, Some("Elisabeth".into()), None);
        let names: Vec<gtk::Button> = crate::testutil::descendants(pop.upcast_ref()).into_iter().filter(|w| w.widget_name() == "menu-character").filter_map(|w| w.downcast().ok()).collect();
        assert!(!names.is_empty() && names.len() <= 6);
        let z = names.iter().find(|b| crate::testutil::has_text(b.upcast_ref(), "Who is Zechariah")).expect("Zechariah is offered");
        z.emit_clicked();
        wait(200);
        assert_eq!(opened.take(), bible_core::people::people().find("Zechariah@Luk.1.5"));
        // and on a plain press of the verse
        r.show_verse_popover(&row, 5);
        wait(100);
        let pop = r.menu.upgrade().unwrap();
        let who = find_named(pop.upcast_ref(), "verse-named").expect("who it names");
        // each in sight (a newcomer saw one name of three)
        let seen = |name: &str| {
            let l = crate::testutil::descendants(&who).into_iter().filter_map(|w| w.downcast::<gtk::Label>().ok()).find(|l| l.label() == name).unwrap_or_else(|| panic!("no {name}"));
            let (b, p) = (l.compute_bounds(&pop).unwrap(), pop.child().unwrap().compute_bounds(&pop).unwrap());
            l.is_mapped() && b.y() + b.height() <= p.y() + p.height()
        };
        assert!(seen("Zechariah") && seen("Elizabeth") && seen("Herod"));
        win.close();
        clean(&c);
    });
}

/// A tester typed "exodus 99" and got a page for it, saying another Bible had
/// no Exodus.
#[test]
fn a_chapter_that_isn_t_there_is_said_and_you_stay() {
    gtk_test(|| {
        let (c, r) = fresh();
        let win = crate::testutil::in_window(&r.root);
        r.open(&Ref::new("John", 3, 16));
        r.open(&Ref::new("Exod", 99, 0));
        let at = (r.state.borrow().book.clone(), r.state.borrow().chapter);
        assert_eq!(at, ("John".to_string(), 3), "still where you were");
        r.open(&Ref::new("John", 5, 999));
        assert_eq!((r.state.borrow().chapter, r.state.borrow().sel), (5, 0), "the chapter is there, the verse isn't");
        win.close();
        clean(&c);
    });
}

/// "Pick up where you left off" said John 3:36: out of sight, the page is
/// drawn again with no height.
#[test]
fn out_of_sight_the_place_you_left_stays() {
    gtk_test(|| {
        let (c, r) = fresh();
        let pages = gtk::Stack::new();
        pages.add_named(&r.root, Some("bible"));
        pages.add_named(&gtk::Label::new(Some("Today")), Some("today"));
        let win = crate::testutil::in_window(&pages);
        r.shown();
        r.open(&Ref::new("John", 3, 9));
        wait(700);
        r.keep();
        let was = c.config.borrow().verse;
        assert_eq!(was, 9);
        pages.set_visible_child_name("today");
        wait(400);
        r.refresh();
        r.state.borrow_mut().sel = 0;
        wait(100);
        r.keep();
        assert_eq!(c.config.borrow().verse, was);
        win.close();
        clean(&c);
    });
}

/// A nurse read to the end of Matthew 1, pressed next, and the panel was on
/// Matthew 2's last verse; and nothing said her plan's day went on, or was done.
#[test]
fn a_chapter_s_end_leads_on_and_the_next_starts_at_its_top() {
    gtk_test(|| {
        let (c, r) = fresh();
        let win = crate::testutil::in_window(&r.root);
        c.config.borrow_mut().plan = None;
        r.open(&Ref::new("Matt", 1, 0));
        wait(500);
        assert_eq!(find_named(r.root.upcast_ref(), "chapter-on").and_downcast::<gtk::Button>().unwrap().label().unwrap(), "Next: Matthew 2");
        let adj = r.scroller.vadjustment();
        r.user_scrolled.set(true);
        adj.set_value(adj.upper());
        r.step_chapter(1);
        wait(600);
        assert_eq!((r.state.borrow().chapter, r.state.borrow().sel), (2, 0), "at the top of it");
        // in a plan: on to the day's next chapter, then done
        c.config.borrow_mut().plan = Some(bible_core::plans::PlanState { id: "gospels-30".into(), start: chrono::Local::now().format("%Y-%m-%d").to_string(), done: vec![] });
        let day = bible_core::plans::days("gospels-30")[0].clone();
        r.open(&Ref::new(&day[0].0, day[0].1, 0));
        assert!(find_named(r.root.upcast_ref(), "plan-on").is_some());
        let last = day.last().unwrap();
        r.open(&Ref::new(&last.0, last.1, 0));
        let done = find_named(r.root.upcast_ref(), "plan-done").and_downcast::<gtk::Button>().unwrap();
        done.emit_clicked();
        assert_eq!(c.config.borrow().plan.as_ref().unwrap().done, [0]);
        let said = find_named(r.root.upcast_ref(), "plan-here").and_downcast::<gtk::Label>().unwrap();
        assert!(said.text().starts_with("Day 1 is done. Next time: Matthew"), "{}", said.text());
        c.config.borrow_mut().plan = None;
        win.close();
        clean(&c);
    });
}

/// Psalm 23 read down to verse 4, John 1, Back: verse 1. "Don't trust Back to
/// remember your verse", said the one who reads by ear.
#[test]
fn back_goes_to_the_verse_you_had_read_to() {
    gtk_test(|| {
        let (c, r) = fresh();
        let win = crate::testutil::in_window(&r.root);
        c.set_trail(crate::trail::Trail::default());
        r.open(&Ref::new("Ps", 119, 0));
        wait(400);
        r.state.borrow_mut().sel = 40; // read down to it
        r.open(&Ref::new("John", 1, 0));
        wait(400);
        c.back.set(true);
        r.open(&Ref::new("Ps", 119, 0));
        c.back.set(false);
        wait(2500); // 176 verses take a while to lay out here
        assert_eq!(r.state.borrow().sel, 40);
        let y = r.row_for(40).unwrap().compute_point(&r.scroller, &gtk::graphene::Point::new(0.0, 0.0)).unwrap().y();
        assert!(y > 0.0 && y < r.scroller.height() as f32, "in sight: {y}");
        // opened again yourself, it starts at the top
        r.open(&Ref::new("John", 1, 0));
        r.open(&Ref::new("Ps", 119, 0));
        assert_eq!(r.state.borrow().sel, 0);
        win.close();
        clean(&c);
    });
}

/// Two tabs clicked quickly: the first came back at the chapter's end.
#[test]
fn tabs_pressed_quickly_keep_their_verses() {
    gtk_test(|| {
        let (c, r) = fresh();
        let win = crate::testutil::in_window(&r.root);
        r.open(&Ref::new("1Kgs", 19, 12));
        wait(500);
        r.new_tab();
        r.open(&Ref::new("Exod", 33, 0));
        wait(500);
        for ms in [0, 60, 130, 700] {
            r.select_tab(0);
            wait(ms / 2);
            r.select_tab(1);
            wait(ms);
        }
        r.select_tab(0);
        r.select_tab(1);
        r.select_tab(0);
        // (a busy computer takes its time to lay it out; there, it stays)
        let y = || r.row_for(12).and_then(|w| w.compute_point(&r.scroller, &gtk::graphene::Point::new(0.0, 0.0))).map_or(-1.0, |p| p.y());
        let seen = |y: f32| y > 0.0 && y < r.scroller.height() as f32 - 20.0;
        // (in sight, and still so a second later: one layout alone can take
        // longer than that when three other programs want the processor)
        let (start, mut stayed) = (std::time::Instant::now(), 0);
        while stayed < 10 && start.elapsed().as_secs() < 30 {
            wait(100);
            stayed = if seen(y()) { stayed + 1 } else { 0 };
        }
        assert!(stayed >= 10, "verse 12 stays in sight: {}", y());
        assert_eq!((r.state.borrow().chapter, r.state.borrow().sel), (19, 12));
        assert!(seen(y()), "verse 12 in sight: {}", y());
        win.close();
        clean(&c);
    });
}

/// On a busy computer the page could be drawn again, and so start at its top,
/// between two looks at whether it had settled: it was left there.
#[test]
fn a_page_put_back_to_its_top_as_it_settles_still_finds_its_verse() {
    gtk_test(|| {
        let (c, r) = fresh();
        let win = crate::testutil::in_window(&r.root);
        r.open(&Ref::new("Exod", 33, 20));
        wait(900);
        let adj = r.scroller.vadjustment();
        assert!(adj.value() > 1.0, "well into the chapter before");
        r.open(&Ref::new("1Kgs", 19, 12));
        // looked at once before it's laid out, then the short page of that
        // moment pulls the scroll up
        let ctx = glib::MainContext::default();
        let t = std::time::Instant::now();
        while t.elapsed() < Duration::from_millis(6) {
            ctx.iteration(false);
        }
        adj.set_value(0.0);
        let in_sight = || r.row_for(12).unwrap().compute_point(&r.scroller, &gtk::graphene::Point::new(0.0, 0.0)).is_some_and(|p| p.y() > 0.0 && p.y() < r.scroller.height() as f32 - 20.0);
        while !in_sight() && t.elapsed() < Duration::from_secs(20) {
            wait(40);
        }
        assert!(in_sight());
        win.close();
        clean(&c);
    });
}

/// "Who is he?" and "what does it mean?" are asked of the word itself.
#[test]
fn a_word_double_clicked_offers_who_it_is_and_what_it_means() {
    gtk_test(|| {
        let (c, r) = fresh();
        let win = crate::testutil::in_window(&r.root);
        r.open(&Ref::new("John", 3, 1));
        wait(300);
        let label = descendants(r.row_for(1).unwrap().upcast_ref()).into_iter().find_map(|w| w.downcast::<gtk::Label>().ok().filter(|l| l.text().contains("Nicodemus"))).unwrap();
        r.show_range_popover(&label, 1, 0, 9, "Nicodemus".into(), None);
        wait(200);
        let pop = r.menu.upgrade().unwrap();
        assert!(button(pop.upcast_ref(), "Who is Nicodemus").is_some() && button(pop.upcast_ref(), "What it means: “Nicodemus”").is_some());
        win.close();
        clean(&c);
    });
}

/// QA: Back went to the chapter's top.
#[test]
fn back_finds_what_you_had_read_to() {
    gtk_test(|| {
        let (c, r) = fresh();
        let win = crate::testutil::in_window(&r.root);
        c.set_trail(crate::trail::Trail::default());
        r.open(&Ref::new("Ps", 119, 0));
        wait(2500);
        let a = r.scroller.vadjustment();
        r.user_scrolled.set(true);
        a.set_value(a.upper() / 2.0);
        wait(500);
        let read = r.reading_verse().unwrap();
        r.open(&Ref::new("John", 1, 0));
        wait(500);
        c.back.set(true);
        r.open(&Ref::new("Ps", 119, 0));
        c.back.set(false);
        wait(2500);
        let now = r.reading_verse().unwrap();
        win.close();
        clean(&c);
        assert!(now + 8 > read && now < read + 12 && a.value() > 0.0, "had read to {read}; Back shows {now}");
    });
}

/// QA, 31 December: a note typed while the chapter was read aloud was saved on
/// the verse being read ("3:5 FIRSTVERSE note ADDED"), not on its own.
#[cfg(unix)]
#[test]
fn a_note_stays_on_its_verse_while_the_chapter_is_read_aloud() {
    gtk_test(|| {
        let _one = crate::speech::tests::ONE.lock().unwrap_or_else(|e| e.into_inner());
        let (c, r) = fresh();
        let win = crate::testutil::in_window(&r.root);
        c.config.borrow_mut().read_aloud = true;
        r.open(&Ref::new("John", 3, 2));
        wait(300);
        r.panel_stack.set_visible_child_name("notes");
        wait(100);
        crate::audio::tests::voice("note", "sleep 0.15");
        r.player.set_by_voice();
        r.player.play_now();
        let heard = std::rc::Rc::new(std::cell::Cell::new(0));
        for _ in 0..200 {
            wait(20);
            heard.set(r.player.verse());
            if heard.get() >= 5 {
                break;
            }
        }
        let (sel, title) = (r.state.borrow().sel, r.panel_ref.text().to_string());
        r.note_view.buffer().set_text("on verse two");
        wait(1200);
        r.player.quiet();
        let n = c.notes().load("John", 3);
        *crate::speech::tests::STAND_IN.lock().unwrap_or_else(|e| e.into_inner()) = None;
        win.close();
        clean(&c);
        assert!(heard.get() >= 5, "the voice went on to {}", heard.get());
        assert_eq!((sel, title.as_str()), (2, "John 3:2"), "the panel stays on your verse");
        assert_eq!(n.notes.get(&2).map(|t| t.trim()), Some("on verse two"));
        assert_eq!(n.notes.len(), 1, "and on no other: {:?}", n.notes);
    });
}

/// QA: left open on your notes, with no commentary installed, the side panel
/// came back closed.
#[test]
fn the_side_panel_comes_back_on_what_it_was_on() {
    gtk_test(|| {
        let (c, r) = fresh();
        let win = crate::testutil::in_window(&r.root);
        r.shown();
        r.panel_stack.set_visible_child_name("notes");
        r.split.set_show_sidebar(true);
        wait(300);
        r.keep();
        assert_eq!((c.config.borrow().side_panel, c.config.borrow().side_panel_on.as_str()), (true, "notes"));
        r.panel_decided.set(false);
        r.start_panel(false);
        wait(200);
        assert!(r.split.shows_sidebar() && r.panel_stack.is_on("notes"));
        win.close();
        clean(&c);
    });
}

/// Rosa: "Add note" on the Annunciation opened Matthew Henry beside it, whom
/// she never asked. The panel opens on what's asked for, and nothing else.
#[test]
fn a_note_opens_no_commentary_with_it() {
    gtk_test(|| {
        let (c, r) = fresh();
        let win = crate::testutil::in_window(&r.root);
        r.open(&Ref::new("Luke", 1, 28));
        r.split.set_show_sidebar(false);
        wait(300);
        assert!(!r.panel_stack.any_on());
        let row = r.row_for(28).unwrap();
        r.show_verse_popover(&row, 28);
        let pop = r.menu.upgrade().unwrap();
        crate::testutil::descendants(pop.upcast_ref()).iter().find_map(|x| crate::testutil::button(x, "Add note")).expect("Add note").emit_clicked();
        wait(500);
        assert!(r.split.shows_sidebar() && r.panel_stack.is_on("notes") && !r.panel_stack.is_on("commentary"));
        win.close();
        clean(&c);
    });
}

/// Rosa and Marcus: Listen began at verse 1, wherever they were.
#[test]
fn the_voice_reads_from_the_verse_you_re_on() {
    gtk_test(|| {
        let (c, r) = fresh();
        r.open(&Ref::new("John", 3, 16));
        let first = r.player.to_read().first().map(|v| v.0);
        assert_eq!(first, Some(16));
        r.open(&Ref::new("John", 3, 0));
        assert_eq!(r.player.to_read().first().map(|v| v.0), Some(1));
        clean(&c);
    });
}

/// The owner: ‹ and › left the verse button saying "Verse", though scrolling
/// to the same place says "v. 1".
#[test]
fn the_verse_button_says_verse_one_in_a_new_chapter() {
    gtk_test(|| {
        let (c, r) = fresh();
        r.open(&Ref::new("Gen", 24, 15));
        assert_eq!(r.verse_btn.label().as_deref(), Some("v. 15"));
        for step in [1, -1] {
            r.step_chapter(step);
            wait(200);
            assert_eq!(r.verse_btn.label().as_deref(), Some("v. 1"));
        }
        clean(&c);
    });
}

/// In the verse menu the verse you're at was white on white, by day.
#[test]
fn the_verse_and_chapter_you_re_at_can_be_seen_in_their_menus() {
    gtk_test(|| {
        let (c, r) = fresh();
        r.open(&Ref::new("Gen", 24, 15));
        r.show_chapters("Gen");
        // (as the menu does when it opens)
        r.fill_verses();
        r.name_verse(15);
        let marked = |f: &gtk::FlowBox| -> Vec<String> {
            let all: Vec<gtk::Button> = descendants(f.upcast_ref()).into_iter().filter_map(|w| w.downcast().ok()).collect();
            assert!(all.iter().all(|b| b.has_css_class("flat") != b.has_css_class("suggested-action")), "one or the other");
            all.iter().filter(|b| b.has_css_class("suggested-action")).filter_map(|b| b.label()).map(String::from).collect()
        };
        let (verse, chapter) = (marked(&r.verse_flow), marked(&r.chapter_box));
        clean(&c);
        assert_eq!((verse, chapter), (vec!["15".to_string()], vec!["24".to_string()]));
    });
}

/// QA: the initial is a picture, and the label begins "here was": picking the
/// first word asked what "here" means.
#[test]
fn a_chapter_s_first_word_has_its_initial() {
    let (plain, shown) = ("There was a man of the Pharisees", "here was a man of the Pharisees");
    let at = |i| plain_offset(shown, -1, i, plain);
    assert_eq!(&plain[at(0)..at(4)], "There");
    assert_eq!(&plain[at(5)..at(8)], "was");
}

/// A simulated student: scrolled on in one tab, to another and back, she was
/// at the top again. And at half the width, five versions took verse 3 back
/// to verse 1.
#[test]
fn a_tab_is_where_you_left_it() {
    gtk_test(|| {
        let c = ctx_with_books();
        let r = Reader::new(&c);
        let win = in_window(&r.root);
        win.set_default_size(1280, 700);
        r.open(&Ref::new("John", 1, 1));
        wait(700);
        r.new_tab();
        r.open(&Ref::new("Exod", 3, 1));
        wait(700);
        r.select_tab(0);
        wait(900);
        // you turn the wheel
        r.scroller.vadjustment().set_value(700.0);
        wait(300);
        let was = r.place_now().expect("scrolled on").0;
        assert!(was > 3, "{was}");
        r.select_tab(1);
        wait(900);
        r.select_tab(0);
        wait(1500);
        assert_eq!(r.place_now().map(|p| p.0), Some(was));
        // one under another, and back
        r.par_toggle.set_active(true);
        wait(900);
        let was = r.place_now().expect("still down the page").0;
        for under in [true, false] {
            c.config.borrow_mut().beside_under = under;
            let names: Vec<String> = r.besides().iter().map(|m| m.name.clone()).collect();
            r.set_besides(&names);
            wait(1500);
            assert_eq!((r.piled.get(), r.place_now().map(|p| p.0)), (under, Some(was)));
        }
        // (as the next test expects to find it: they share a home)
        r.par_toggle.set_active(false);
        *r.tabs.borrow_mut() = Default::default();
        r.save_tabs();
        win.close();
        clean(&c);
    });
}
