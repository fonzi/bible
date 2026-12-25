//! Nothing typed, picked or kept is lost: notes while you switch verse, tab
//! or page, side by side over a restart, studies and trails.

use super::*;
use crate::studies::{self, Study};
use crate::tabs::Tab;
use crate::testutil::{ctx_with_books, descendants, find_named, gtk_test, pump};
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
        assert_eq!(t, ["John 3"]);
    });
}
#[test]
fn turning_follow_on_catches_up() {
    gtk_test(|| {
        let (c, r) = fresh();
        let win = crate::testutil::in_window(&r.root);
        r.open(&Ref::new("John", 3, 1));
        r.study_btn.set_active(false);
        wait(400);
        let a = r.scroller.vadjustment();
        r.user_scrolled.set(true);
        a.set_value(a.upper() / 2.0);
        wait(400);
        let bar = r.away.reveals_child();
        r.study_btn.set_active(true);
        wait(100);
        let (sel, at) = (r.state.borrow().sel, r.reading_verse());
        let bar2 = r.away.reveals_child();
        r.open(&Ref::new("Gen", 1, 1));
        wait(300);
        let bar3 = r.away.reveals_child();
        win.close();
        clean(&c);
        assert_eq!(Some(sel), at, "away bar: off {bar}, after on {bar2}, after opening Genesis 1 {bar3} ({})", r.away_text.text());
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
fn the_switcher_opens_what_its_button_says_and_stay_stays() {
    gtk_test(|| {
        let (c, r) = fresh();
        let win = adw::Window::builder().default_width(1280).default_height(800).content(&r.root).build();
        win.present();
        r.open(&Ref::new("John", 3, 0));
        r.keep_study("Advent", studies::COLOURS[0].1).unwrap();
        r.keep_study("Romans", studies::COLOURS[1].1).unwrap();
        r.keep_study("Zech", studies::COLOURS[1].1).unwrap();
        r.open_switcher();
        wait(400);
        let d = descendants(win.upcast_ref()).into_iter().find(|w| w.widget_name() == "study-switcher").unwrap();
        let cards: Vec<gtk::Button> = descendants(&d).into_iter().filter(|w| w.has_css_class("study-switch-card")).filter_map(|w| w.downcast().ok()).collect();
        let open = find_named(&d, "study-open").and_downcast::<gtk::Button>().unwrap();
        cards[1].emit_clicked();
        let name = crate::testutil::label_texts(cards[1].upcast_ref())[0].clone();
        let says = open.label().unwrap().to_string();
        // Tab to Stay Here, then Return
        let stay = crate::testutil::button(&d, "Stay Here").unwrap();
        stay.grab_focus();
        let ctls = d.observe_controllers();
        let mut handled = None;
        for i in 0..ctls.n_items() {
            if let Some(k) = ctls.item(i).and_downcast::<gtk::EventControllerKey>() {
                if k.propagation_phase() == gtk::PropagationPhase::Capture {
                    use glib::translate::IntoGlib;
                    let h: bool = k.emit_by_name("key-pressed", &[&gdk::Key::Return.into_glib(), &36u32, &gdk::ModifierType::empty()]);
                    if h {
                        handled = Some(h);
                    }
                }
            }
        }
        wait(400);
        let now = c.config.borrow().current_study.clone();
        win.close();
        clean(&c);
        assert!(handled.is_none(), "Return on Stay Here is Stay Here's");
        assert_eq!(says, format!("Open {name}"));
        assert_eq!(now, "Zech");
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
