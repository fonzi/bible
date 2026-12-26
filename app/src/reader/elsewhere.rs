//! Notes written in two places, a disk that refuses, and leaving a page at
//! once: nothing written is lost.

use super::*;
use crate::studies::{self, Study};
use crate::testutil::{ctx_with_books, descendants, find_named, gtk_test, pump};
use std::path::{Path, PathBuf};
use std::time::Duration;

fn wait(ms: u64) {
    let t = std::time::Instant::now();
    while t.elapsed() < Duration::from_millis(ms) {
        pump();
        std::thread::sleep(Duration::from_millis(5));
    }
}
fn clean(c: &Rc<Ctx>) -> PathBuf {
    let d = std::env::temp_dir().join(format!("bible-elsewhere-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let mut g = c.config.borrow_mut();
    g.notes_dir = d.clone();
    g.tabs.clear();
    g.active_tab = 0;
    g.current_study.clear();
    g.bookmarks.clear();
    g.bible = "engKJV2006eb".into();
    drop(g);
    c.save_config();
    d
}
fn fresh() -> (Rc<Ctx>, Rc<Reader>, PathBuf) {
    let c = ctx_with_books();
    let d = clean(&c);
    let r = Reader::new(&c);
    (c, r, d)
}
fn insert(r: &Reader, t: &str) {
    let b = r.note_view.buffer();
    b.insert(&mut b.end_iter(), t);
}
fn buf(r: &Reader) -> String {
    crate::note_format::all_text(&r.note_view.buffer())
}
/// Every file's text under a folder, together.
fn everything(d: &Path) -> String {
    let mut out = String::new();
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() { out += &everything(&p) } else { out += &std::fs::read_to_string(&p).unwrap_or_default() }
    }
    out
}

#[test]
fn a_note_written_elsewhere_shows_when_its_verse_is_picked_and_isnt_overwritten() {
    gtk_test(|| {
        let (c, r, d) = fresh();
        r.open(&Ref::new("John", 3, 16));
        // Obsidian, while the Bible page stays open
        c.notes().update("John", 3, |n| { n.notes.insert(17, "written in Obsidian".into()); }).unwrap();
        r.go_to_verse(17);
        let shown = buf(&r);
        insert(&r, "a word here");
        wait(900);
        let left = everything(&d);
        clean(&c);
        assert!(left.contains("written in Obsidian"), "the editor showed {shown:?}; the folder now holds:\n{left}");
    });
}
#[test]
fn the_open_verse_s_note_changed_elsewhere_isnt_overwritten() {
    gtk_test(|| {
        let (c, r, d) = fresh();
        c.notes().update("John", 3, |n| { n.notes.insert(16, "first".into()); }).unwrap();
        r.open(&Ref::new("John", 3, 16));
        c.notes().update("John", 3, |n| { n.notes.insert(16, "first, and an hour's work in Obsidian".into()); }).unwrap();
        insert(&r, "!");
        wait(900);
        let left = everything(&d);
        clean(&c);
        assert!(left.contains("an hour's work"), "{left}");
    });
}
#[test]
fn a_note_that_couldnt_be_saved_isnt_dropped() {
    gtk_test(|| {
        let (c, r, d) = fresh();
        r.open(&Ref::new("John", 3, 16));
        // the disk refuses for a moment (full, a sync folder locked)
        let block = c.notes().chapter_path("John", 3).with_extension("md.tmp");
        std::fs::create_dir_all(block.join("x")).unwrap();
        insert(&r, "a long thought");
        wait(900);
        let status = r.note_status.text().to_string();
        std::fs::remove_dir_all(&block).unwrap();
        // the disk is fine again: close the window, or pick another verse
        Section::keep(&*r);
        let after_keep = everything(&d);
        r.go_to_verse(17);
        r.go_to_verse(16);
        let back = buf(&r);
        clean(&c);
        assert!(after_keep.contains("a long thought") || back.contains("a long thought"), "status {status:?}; on disk {after_keep:?}; the editor, back on the verse: {back:?}");
    });
}
#[test]
fn a_note_just_typed_shows_on_the_notes_page() {
    gtk_test(|| {
        let (c, r, _d) = fresh();
        c.notes().update("John", 3, |n| { n.notes.insert(1, "older".into()); }).unwrap();
        let n = crate::notes_view::NotesView::new(&c);
        *c.sections.borrow_mut() = vec![r.clone() as Rc<dyn Section>, n.clone() as Rc<dyn Section>];
        r.open(&Ref::new("John", 3, 16));
        insert(&r, "typed just now");
        c.go("notes");
        wait(1000);
        let page = Section::widget(&*n);
        let t: Vec<String> = descendants(&page).into_iter().filter_map(|w| w.downcast::<gtk::TextView>().ok()).map(|v| crate::note_format::all_text(&v.buffer())).collect();
        c.sections.borrow_mut().clear();
        clean(&c);
        assert!(t.iter().any(|x| x.contains("typed just now")), "{t:?}");
    });
}
#[test]
fn a_note_typed_on_the_notes_page_survives_going_to_the_bible_at_once() {
    gtk_test(|| {
        let (c, r, d) = fresh();
        c.notes().update("John", 3, |n| { n.notes.insert(17, "older".into()); }).unwrap();
        let n = crate::notes_view::NotesView::new(&c);
        *c.sections.borrow_mut() = vec![r.clone() as Rc<dyn Section>, n.clone() as Rc<dyn Section>];
        r.open(&Ref::new("John", 3, 16));
        c.go("notes");
        let page = Section::widget(&*n);
        find_named(&page, "notes-as-text").and_downcast::<gtk::ToggleButton>().unwrap().set_active(true);
        let ed = descendants(&page).into_iter().find(|w| w.has_css_class("md-editor")).and_downcast::<gtk::TextView>().unwrap();
        ed.buffer().insert(&mut ed.buffer().end_iter(), "more on seventeen\n");
        c.go("bible");
        wait(1000);
        r.go_to_verse(17);
        let shown = buf(&r);
        insert(&r, " and here");
        wait(900);
        let left = everything(&d);
        c.sections.borrow_mut().clear();
        clean(&c);
        assert!(left.contains("more on seventeen"), "the reader showed {shown:?}; left:\n{left}");
    });
}
#[test]
fn return_right_after_typing_opens_the_study_typed() {
    gtk_test(|| {
        let (c, r, d) = fresh();
        let win = adw::Window::builder().default_width(1280).default_height(800).content(&r.root).build();
        win.present();
        r.open(&Ref::new("John", 3, 0));
        for (name, day) in [("Advent", "2026-12-24"), ("Romans", "2026-12-23"), ("Zechariah", "2026-12-22")] {
            studies::save(&d, &Study { name: name.into(), colour: studies::COLOURS[0].1.into(), tabs: vec![r.snapshot()], active: 0, opened: day.into() }).unwrap();
        }
        r.open_switcher();
        wait(400);
        let dlg = descendants(win.upcast_ref()).into_iter().find(|w| w.widget_name() == "study-switcher").unwrap();
        let find = find_named(&dlg, "study-find").and_downcast::<gtk::SearchEntry>().unwrap();
        find.set_text("zech");
        // Return at once, as the keys controller gets it
        let ctls = dlg.observe_controllers();
        for i in 0..ctls.n_items() {
            if let Some(k) = ctls.item(i).and_downcast::<gtk::EventControllerKey>() {
                if k.propagation_phase() == gtk::PropagationPhase::Capture {
                    use glib::translate::IntoGlib;
                    let _: bool = k.emit_by_name("key-pressed", &[&gdk::Key::Return.into_glib(), &36u32, &gdk::ModifierType::empty()]);
                }
            }
        }
        wait(300);
        let now = c.config.borrow().current_study.clone();
        win.close();
        clean(&c);
        assert_eq!(now, "Zechariah");
    });
}
#[test]
fn bookmarks_with_a_nested_tag_can_be_exported() {
    gtk_test(|| {
        let c = ctx_with_books();
        let d = clean(&c);
        c.config.borrow_mut().toggle_bookmark("John.3.16");
        c.config.borrow_mut().bookmarks[0].tags = vec!["prayer/family".into()];
        let v = crate::bookmarks::BookmarksView::new(&c);
        let w = Section::widget(&*v);
        let chip = descendants(&w).into_iter().filter_map(|x| x.downcast::<gtk::ToggleButton>().ok()).find(|b| b.label().as_deref() == Some("#prayer/family")).unwrap();
        chip.emit_clicked();
        wait(50);
        crate::testutil::button(&w, "Export").unwrap().emit_clicked();
        let out = everything(&d.join("Exports"));
        clean(&c);
        assert!(out.contains("John 3:16"), "nothing written: {out:?}");
    });
}
#[test]
fn a_verse_menu_is_freed_when_closed() {
    gtk_test(|| {
        let (c, r, _d) = fresh();
        let win = crate::testutil::in_window(&r.root);
        r.open(&Ref::new("John", 3, 16));
        wait(300);
        let mut weak = vec![];
        for _ in 0..5 {
            let row = r.row_for(16).unwrap();
            r.show_verse_popover(&row, 16);
            let p = r.menu.upgrade().unwrap();
            weak.push(p.downgrade());
            // on screen first, as when a person closes it
            for _ in 0..100 {
                if p.is_mapped() {
                    break;
                }
                wait(50);
            }
            p.popdown();
            drop(p);
            wait(300);
        }
        let left = || weak.iter().filter(|w| w.upgrade().is_some()).count();
        for _ in 0..300 {
            if left() == 0 {
                break;
            }
            wait(100); // a busy computer takes its time
        }
        let left = left();
        win.close();
        clean(&c);
        // (GTK can hold on to the last one shown; what matters is that they
        // don't pile up)
        assert!(left <= 1, "{left} of 5 closed menus still in memory");
    });
}
#[test]
fn part_verse_highlights_come_back_from_the_file_where_they_were() {
    gtk_test(|| {
        let c = ctx_with_books();
        clean(&c);
        let mut bad = vec![];
        for b in ["engKJV2006eb", "engWEB2015eb"] {
            let m = c.lib().get(b).unwrap();
            for (book, ch) in [("Ps", 23), ("Isa", 53), ("John", 3), ("Matt", 5), ("Exod", 15)] {
                for (v, spans) in m.chapter(book, ch) {
                    let plain = spans_to_markup(&spans, &Style { red_letters: false, highlight: None, dark: false, ranges: &[], module: b }).2;
                    let len = plain.chars().count();
                    if len < 6 { continue }
                    let h = bible_core::notes::RangeHighlight { verse: v, from: 2, to: len - 1, color: "x".into(), text: plain.chars().skip(2).take(len - 3).collect() };
                    let store = c.notes();
                    store.update("John", 1, |n| { n.ranges = vec![h.clone()]; }).unwrap();
                    let back = store.load("John", 1).ranges;
                    if back.first().and_then(|x| locate(&plain, x)) != Some((h.from, h.to)) {
                        bad.push(format!("{b} {book} {ch}:{v} {plain:?}"));
                    }
                }
            }
        }
        clean(&c);
        assert!(bad.is_empty(), "{} lost, e.g. {:?}", bad.len(), bad.first());
    });
}
