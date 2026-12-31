//! Presentation mode: verses full screen, one at a time, for a room or a
//! second display. Arrow keys, space or a click move on; Esc closes.

use crate::ctx::Ctx;
use adw::prelude::*;
use bible_core::Ref;
use gtk::{gdk, glib};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

/// What a key does in presentation mode.
#[derive(Debug, PartialEq)]
enum Key {
    Close,
    /// move by this many verses (far past either end: to that end)
    Move(i32),
}

fn key_action(key: gdk::Key) -> Option<Key> {
    Some(match key {
        gdk::Key::Escape | gdk::Key::q => Key::Close,
        gdk::Key::Right | gdk::Key::Down | gdk::Key::space | gdk::Key::Page_Down | gdk::Key::Return => Key::Move(1),
        gdk::Key::Left | gdk::Key::Up | gdk::Key::BackSpace | gdk::Key::Page_Up => Key::Move(-1),
        gdk::Key::Home => Key::Move(-10_000),
        gdk::Key::End => Key::Move(10_000),
        _ => return None,
    })
}

/// Move from verse `i` of `n` by `d`, staying within the chapter.
fn stepped(i: usize, n: usize, d: i32) -> usize {
    (i as i32 + d).clamp(0, n.max(1) as i32 - 1) as usize
}

/// Long verses get a smaller size so they still fit.
const LONG: usize = 260;

pub fn present(ctx: &Rc<Ctx>, m: Arc<bible_sword::Module>, book: &str, chapter: u16, verse: u16) {
    if let Some((win, _)) = build(ctx, m, book, chapter, verse) {
        // prefer a second display when there is one
        let display = gtk::prelude::WidgetExt::display(&win);
        let monitors = display.monitors();
        match monitors.item(monitors.n_items().saturating_sub(1)).and_downcast::<gdk::Monitor>() {
            Some(mon) if monitors.n_items() > 1 => win.fullscreen_on_monitor(&mon),
            _ => win.fullscreen(),
        }
        win.present();
    }
}

/// The presentation window (not yet shown) and its stepper; `None` if the
/// chapter has no text.
#[allow(clippy::type_complexity)]
fn build(ctx: &Rc<Ctx>, m: Arc<bible_sword::Module>, book: &str, chapter: u16, verse: u16) -> Option<(gtk::Window, Rc<dyn Fn(i32)>)> {
    let verses: Vec<(u16, String)> = m
        .chapter(book, chapter)
        .into_iter()
        .filter_map(|(v, _)| {
            m.verse_plain(book, chapter, v)
                .map(|t| (v, t.trim().to_string()))
        })
        .filter(|(_, t)| !t.is_empty())
        .collect();
    if verses.is_empty() {
        return None;
    }
    let start = verses.iter().position(|(v, _)| *v == verse).unwrap_or(0);
    let idx = Rc::new(Cell::new(start));

    let text = gtk::Label::new(None);
    text.set_wrap(true);
    text.set_justify(gtk::Justification::Center);
    text.set_max_width_chars(40);
    text.add_css_class("present-text");
    let reference = gtk::Label::new(None);
    reference.add_css_class("present-ref");
    let hint = gtk::Label::new(Some(&crate::i18n::t("← → or click to move · Esc to close")));
    hint.add_css_class("present-hint");
    let col = gtk::Box::new(gtk::Orientation::Vertical, 28);
    col.set_valign(gtk::Align::Center);
    col.set_halign(gtk::Align::Center);
    col.set_margin_start(64);
    col.set_margin_end(64);
    col.append(&text);
    col.append(&reference);
    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(&col));
    hint.set_valign(gtk::Align::End);
    hint.set_margin_bottom(24);
    overlay.add_overlay(&hint);
    overlay.add_css_class("present");

    let win = gtk::Window::builder()
        .title(crate::i18n::t("Presentation"))
        .decorated(false)
        .child(&overlay)
        .build();
    if let Some(parent) = ctx.window.get() {
        win.set_application(parent.application().as_ref());
    }
    let name = Ref::new(book, chapter, 0).book_name();
    let abbr = m.abbreviation();
    let show = {
        let (text, reference, idx) = (text.clone(), reference.clone(), idx.clone());
        let verses = verses.clone();
        move || {
            let (v, t) = &verses[idx.get()];
            text.set_text(t);
            // long verses get a smaller size so they still fit
            text.remove_css_class("present-long");
            if t.chars().count() > LONG {
                text.add_css_class("present-long");
            }
            reference.set_text(&format!("{name} {chapter}:{v} · {abbr}"));
        }
    };
    show();
    let step = {
        let idx = idx.clone();
        let n = verses.len();
        let show = show.clone();
        move |d: i32| {
            let i = stepped(idx.get(), n, d);
            if i != idx.get() {
                idx.set(i);
                show();
            }
        }
    };
    let keys = gtk::EventControllerKey::new();
    let w = win.downgrade();
    let s2 = step.clone();
    keys.connect_key_pressed(move |_, key, _, _| {
        match key_action(key) {
            Some(Key::Close) => {
                if let Some(w) = w.upgrade() {
                    w.close();
                }
            }
            Some(Key::Move(d)) => s2(d),
            None => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    });
    win.add_controller(keys);
    let click = gtk::GestureClick::new();
    click.set_button(0);
    let s3 = step.clone();
    click.connect_released(move |g, _, _, _| s3(if g.current_button() == 3 { -1 } else { 1 }));
    overlay.add_controller(click);
    // the hint fades after a few seconds
    let h = hint.clone();
    glib::timeout_add_local_once(std::time::Duration::from_secs(4), move || {
        h.set_opacity(0.0)
    });

    Some((win, Rc::new(step)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_move_close_or_pass_through() {
        assert_eq!(key_action(gdk::Key::Escape), Some(Key::Close));
        assert_eq!(key_action(gdk::Key::q), Some(Key::Close));
        for k in [gdk::Key::Right, gdk::Key::Down, gdk::Key::space, gdk::Key::Page_Down, gdk::Key::Return] {
            assert_eq!(key_action(k), Some(Key::Move(1)), "{k:?}");
        }
        for k in [gdk::Key::Left, gdk::Key::Up, gdk::Key::BackSpace, gdk::Key::Page_Up] {
            assert_eq!(key_action(k), Some(Key::Move(-1)), "{k:?}");
        }
        assert_eq!(key_action(gdk::Key::Home), Some(Key::Move(-10_000)));
        assert_eq!(key_action(gdk::Key::End), Some(Key::Move(10_000)));
        assert_eq!(key_action(gdk::Key::a), None, "other keys aren't taken");
    }

    #[test]
    fn stepping_stays_within_the_chapter() {
        assert_eq!(stepped(0, 36, 1), 1);
        assert_eq!(stepped(0, 36, -1), 0, "not before the first verse");
        assert_eq!(stepped(35, 36, 1), 35, "not past the last");
        assert_eq!(stepped(10, 36, -10_000), 0, "Home");
        assert_eq!(stepped(10, 36, 10_000), 35, "End");
        assert_eq!(stepped(0, 0, 1), 0, "an empty chapter doesn't panic");
    }

    /// The labels of the presentation: (verse text, reference).
    fn shown(win: &gtk::Window) -> (gtk::Label, String) {
        let labels: Vec<gtk::Label> = crate::testutil::descendants(win.upcast_ref()).into_iter().filter_map(|w| w.downcast().ok()).collect();
        let text = labels.iter().find(|l| l.has_css_class("present-text")).unwrap().clone();
        let r = labels.iter().find(|l| l.has_css_class("present-ref")).unwrap().text().to_string();
        (text, r)
    }

    #[test]
    fn it_opens_at_the_verse_and_moves_through_the_chapter() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx_with_books();
            let Some(m) = ctx.bible() else { return };
            let abbr = m.abbreviation();
            let (win, step) = build(&ctx, m.clone(), "John", 3, 16).expect("John 3 has text");
            assert_eq!(win.title().as_deref(), Some("Presentation"));
            assert!(!win.is_decorated(), "no title bar over the text");
            let (text, r) = shown(&win);
            assert_eq!(r, format!("John 3:16 · {abbr}"));
            assert_eq!(text.text().as_str(), m.verse_plain("John", 3, 16).unwrap().trim());
            step(1);
            assert_eq!(shown(&win).1, format!("John 3:17 · {abbr}"));
            step(-10_000);
            assert_eq!(shown(&win).1, format!("John 3:1 · {abbr}"));
            step(-1);
            assert_eq!(shown(&win).1, format!("John 3:1 · {abbr}"), "stays on the first");
            step(10_000);
            assert_eq!(shown(&win).1, format!("John 3:36 · {abbr}"));
            win.close();
        });
    }

    #[test]
    fn a_verse_not_in_the_chapter_starts_at_the_first_and_long_verses_shrink() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx_with_books();
            let Some(m) = ctx.bible() else { return };
            let (win, _) = build(&ctx, m.clone(), "John", 3, 99).unwrap();
            assert!(shown(&win).1.starts_with("John 3:1 "));
            win.close();
            // Esther 8:9 is the longest verse in the Bible
            let (win, _) = build(&ctx, m.clone(), "Esth", 8, 9).unwrap();
            let (text, _) = shown(&win);
            assert!(text.text().chars().count() > LONG);
            assert!(text.has_css_class("present-long"));
            win.close();
            let (win, _) = build(&ctx, m, "John", 11, 35).unwrap();
            assert!(!shown(&win).0.has_css_class("present-long"), "Jesus wept: full size");
            win.close();
        });
    }

    #[test]
    fn a_chapter_with_no_text_opens_nothing() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx_with_books();
            let Some(m) = ctx.bible() else { return };
            assert!(build(&ctx, m, "John", 99, 1).is_none());
        });
    }
}
