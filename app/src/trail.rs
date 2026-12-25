//! The reading trail: every passage opened this session, oldest first, shown
//! as a bar of chips under the reader's header. It starts fresh each time the
//! app opens and is never saved.

use crate::ctx::Ctx;
use adw::prelude::*;
use bible_core::refs::Ref;
use std::rc::Rc;

/// The most passages kept; older ones drop off the front.
pub const MAX: usize = 50;
/// Chips shown in the bar; older ones fold into the "… n more" menu.
pub const SHOWN: usize = 5;

#[derive(Default, Clone)]
pub struct Trail {
    items: Vec<Ref>,
}

impl Trail {
    /// Add a passage, unless it's the one already at the end.
    pub fn push(&mut self, r: &Ref) {
        if self.items.last() == Some(r) {
            return;
        }
        self.items.push(r.clone());
        if self.items.len() > MAX {
            self.items.remove(0);
        }
    }

    pub fn items(&self) -> &[Ref] {
        &self.items
    }

    /// A trail from these passages, oldest first.
    pub fn from_refs(items: Vec<Ref>) -> Trail {
        let mut t = Trail::default();
        for r in &items {
            t.push(r);
        }
        t
    }

    /// Takes off the last passage.
    pub fn pop(&mut self) -> Option<Ref> {
        self.items.pop()
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// The passages folded into the menu, and the ones shown as chips.
    pub fn split(&self) -> (&[Ref], &[Ref]) {
        self.items.split_at(self.items.len().saturating_sub(SHOWN))
    }
}

/// A trail bar for one page; it refreshes itself when the trail changes.
pub fn bar(ctx: &Rc<Ctx>) -> gtk::Box {
    let root = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    root.add_css_class("toolbar");
    root.set_visible(false);
    let w = root.downgrade();
    let c = Rc::downgrade(ctx);
    let fill = move || {
        let (Some(root), Some(ctx)) = (w.upgrade(), c.upgrade()) else { return };
        fill(&root, &ctx);
    };
    fill();
    ctx.on_trail(fill);
    root
}

fn fill(outer: &gtk::Box, ctx: &Rc<Ctx>) {
    while let Some(ch) = outer.first_child() {
        outer.remove(&ch);
    }
    let trail = ctx.trail.borrow().clone();
    // switched off in Preferences, or not yet two passages to go between
    outer.set_visible(ctx.trail_shows());
    // the chips scroll sideways rather than ever widening the window
    let root = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    let strip = gtk::ScrolledWindow::builder()
        .child(&root)
        .hscrollbar_policy(gtk::PolicyType::External)
        .vscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true)
        .hexpand(true)
        .build();
    // the passage you're on is the last chip: keep the strip scrolled to its
    // end whenever the chips don't all fit, so it stays in sight
    let adj = strip.hadjustment();
    adj.connect_changed(|a| {
        // after the strip has taken its new size (set now, it's undone)
        let a = a.clone();
        gtk::glib::idle_add_local_once(move || a.set_value(a.upper() - a.page_size()));
    });
    let icon = gtk::Image::from_icon_name("document-open-recent-symbolic");
    icon.set_tooltip_text(Some(crate::i18n::t("Reading trail: passages opened this time").as_str()));
    match trail.items().iter().rev().nth(1) {
        Some(before) => {
            let back = gtk::Button::new();
            let words = crate::i18n::t("Back");
            back.set_child(Some(&adw::ButtonContent::builder().icon_name("edit-undo-symbolic").label(words.as_str()).can_shrink(true).build()));
            back.add_css_class("flat");
            back.set_widget_name("trail-back");
            let tip = format!("{} {before} (Alt+←)", crate::i18n::t("Back to"));
            back.set_tooltip_text(Some(&tip));
            back.update_property(&[gtk::accessible::Property::Label(&tip)]);
            let c = ctx.clone();
            back.connect_clicked(move |_| {
                c.trail_back();
            });
            // before the strip, not in it: it never scrolls out of sight
            outer.append(&back);
        }
        None => outer.append(&icon),
    }
    outer.append(&strip);
    let (earlier, shown) = trail.split();
    if !earlier.is_empty() {
        let list = gtk::Box::new(gtk::Orientation::Vertical, 2);
        for r in earlier.iter().rev() {
            list.append(&chip(ctx, r, false, true));
        }
        let pop = gtk::Popover::builder().child(&list).build();
        let more = gtk::MenuButton::builder()
            .label(fold_label(earlier.len()))
            .tooltip_text(crate::i18n::t("Earlier passages").as_str())
            .popover(&pop)
            .css_classes(["flat"])
            .build();
        more.set_widget_name("trail-more");
        root.append(&more);
    }
    for (i, r) in shown.iter().enumerate() {
        if i > 0 || !earlier.is_empty() {
            let sep = gtk::Label::new(Some("›"));
            sep.add_css_class("dim-label");
            root.append(&sep);
        }
        root.append(&chip(ctx, r, i + 1 == shown.len(), false));
    }
    // while something plays its pill has this room: Keep Trail becomes
    // its icon, and Clear Trail waits
    let compact = outer.has_css_class("compact");
    let keep = keep_button(ctx, trail.items(), compact);
    outer.append(&keep);
    if !compact {
        let clear = gtk::Button::builder().label(crate::i18n::t("Clear Trail").as_str()).css_classes(["flat"]).build();
        clear.set_widget_name("trail-clear");
        let c = ctx.clone();
        clear.connect_clicked(move |_| c.clear_trail());
        outer.append(&clear);
        // in a narrow window it gives its room to the passage you're on, and
        // then Keep Trail's words do
        if let Some(here) = root.last_child() {
            let (here, clear, keep) = (here.downgrade(), clear.downgrade(), keep.downgrade());
            strip.hadjustment().connect_changed(move |a| {
                let (a, here, clear, keep) = (a.clone(), here.clone(), clear.clone(), keep.clone());
                gtk::glib::idle_add_local_once(move || {
                    let (Some(here), Some(clear), Some(keep)) = (here.upgrade(), clear.upgrade(), keep.upgrade()) else { return };
                    let (room, needs) = (a.page_size() as i32, here.measure(gtk::Orientation::Horizontal, -1).1);
                    if clear.is_visible() && room > 1 && room < needs {
                        clear.set_visible(false);
                    } else if room > 1 && room < needs && keep.icon_name().is_none() {
                        keep_as_icon(&keep);
                    } else if !clear.is_visible() && room >= needs + clear.measure(gtk::Orientation::Horizontal, -1).1.max(110) + 8 {
                        clear.set_visible(true);
                    }
                });
            });
        }
    }
}

/// A name for a trail to start with: "Genesis 22 to John 3".
pub fn default_name(items: &[Ref]) -> String {
    match (items.first(), items.last()) {
        (Some(a), Some(b)) if a != b => format!("{a} to {b}"),
        (Some(a), _) => a.to_string(),
        _ => String::new(),
    }
}

/// The trail as a verse list: one passage a line, linked by the notes.
pub fn as_note(name: &str, items: &[Ref]) -> bible_import::TopicNote {
    let list = items.iter().map(|r| format!("- {r}")).collect::<Vec<_>>().join("\n");
    bible_import::TopicNote { title: name.trim().to_string(), text: format!("{KEPT}\n\n{list}") }
}

/// What a kept trail's file says it is.
pub const KEPT: &str = "A reading trail";

/// The passages of a kept trail, or of any list of verses, in order: its
/// list items that are links.
pub fn passages_in(text: &str) -> Vec<Ref> {
    text.lines()
        .filter_map(|l| l.trim_start().strip_prefix("- ["))
        .filter_map(|l| l.split_once("](").and_then(|(_, to)| to.split_once(')')).map(|x| x.0))
        .filter_map(Ref::from_uri)
        .collect()
}

/// Keeps the trail under a name, as a verse list in the notes folder.
pub fn keep(notes_dir: &std::path::Path, name: &str, items: &[Ref]) -> std::io::Result<std::path::PathBuf> {
    let w = bible_import::write::topic_notes(&notes_dir.join("Verse lists"), &[as_note(name, items)])?;
    Ok(w.files.into_iter().next().unwrap_or_else(|| notes_dir.join("Verse lists").join(bible_import::write::file_name(name) + ".md")))
}

/// Keep Trail with its icon in place of its words, where room is short.
fn keep_as_icon(b: &gtk::MenuButton) {
    b.set_icon_name("bookmark-new-symbolic");
    b.update_property(&[gtk::accessible::Property::Label(&crate::i18n::t("Keep Trail"))]);
}

/// "Keep Trail…": name the trail and keep it.
fn keep_button(ctx: &Rc<Ctx>, items: &[Ref], compact: bool) -> gtk::MenuButton {
    let items = items.to_vec();
    let col = gtk::Box::new(gtk::Orientation::Vertical, 10);
    col.set_margin_top(6);
    col.set_margin_bottom(6);
    col.set_margin_start(6);
    col.set_margin_end(6);
    col.set_width_request(300);
    let head = gtk::Label::new(Some(&crate::i18n::t("Keep this trail")));
    head.add_css_class("heading");
    head.set_xalign(0.0);
    let path = items.iter().map(|r| r.to_string()).collect::<Vec<_>>().join(" › ");
    let what = gtk::Label::new(Some(&format!("{path}, kept as a verse list in your notes (Verse lists).")));
    what.set_wrap(true);
    what.set_xalign(0.0);
    what.add_css_class("dim-label");
    let name = gtk::Entry::builder().text(default_name(&items)).activates_default(true).build();
    name.set_widget_name("trail-name");
    name.update_property(&[gtk::accessible::Property::Label("Name")]);
    let go = gtk::Button::with_label(&crate::i18n::t("Keep Trail"));
    go.add_css_class("suggested-action");
    go.set_halign(gtk::Align::End);
    go.set_widget_name("trail-keep-go");
    col.append(&head);
    col.append(&what);
    col.append(&name);
    col.append(&go);
    let pop = gtk::Popover::builder().child(&col).build();
    let b = gtk::MenuButton::builder()
        .tooltip_text(crate::i18n::t("Keep Trail: name this trail and keep it, as a verse list in your notes").as_str())
        .popover(&pop)
        .always_show_arrow(false)
        .css_classes(["flat"])
        .build();
    if compact {
        keep_as_icon(&b);
    } else {
        b.set_label(&crate::i18n::t("Keep Trail…"));
    }
    b.set_widget_name("trail-keep");
    let c = ctx.clone();
    let p = pop.clone();
    let n = name.clone();
    go.connect_clicked(move |_| {
        let title = n.text().trim().to_string();
        if title.is_empty() {
            n.grab_focus();
            return;
        }
        let dir = c.config.borrow().notes_dir.clone();
        match keep(&dir, &title, &items) {
            Ok(_) => {
                p.popdown();
                let c2 = c.clone();
                c.toast_action(&format!("Kept “{title}” in Verse lists"), "Open", move || c2.go("notes"));
                c.refresh_one("notes");
            }
            Err(e) => c.toast(&format!("Couldn't keep the trail: {e}")),
        }
    });
    let g = go.clone();
    name.connect_activate(move |_| g.emit_clicked());
    b
}

/// The fold for older passages: "… 3 more".
pub fn fold_label(n: usize) -> String {
    format!("… {n} more")
}

fn chip(ctx: &Rc<Ctx>, r: &Ref, current: bool, in_menu: bool) -> gtk::Button {
    let b = gtk::Button::builder().label(r.to_string()).build();
    // where you are: outlined, so it doesn't outshout the text; the others
    // go back there
    b.add_css_class(if current { "trail-here" } else { "flat" });
    b.set_tooltip_text(Some(&if current { crate::i18n::t("You are here") } else { format!("{} {r} (Alt+←)", crate::i18n::t("Back to")) }));
    if in_menu {
        b.set_halign(gtk::Align::Fill);
    }
    let c = ctx.clone();
    let r = r.clone();
    b.connect_clicked(move |_| c.move_to(&r));
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(b: &str, c: u16, v: u16) -> Ref {
        Ref::new(b, c, v)
    }

    #[test]
    fn the_same_passage_twice_in_a_row_counts_once() {
        let mut t = Trail::default();
        t.push(&r("John", 3, 16));
        t.push(&r("John", 3, 16));
        t.push(&r("Rom", 8, 28));
        t.push(&r("John", 3, 16));
        assert_eq!(t.items().len(), 3);
    }

    #[test]
    fn the_trail_keeps_the_newest_fifty() {
        let mut t = Trail::default();
        for v in 1..=60 {
            t.push(&r("Ps", 119, v));
        }
        assert_eq!(t.items().len(), MAX);
        assert_eq!(t.items()[0], r("Ps", 119, 11));
    }

    #[test]
    fn older_passages_fold_into_the_menu() {
        let mut t = Trail::default();
        for v in 1..=8 {
            t.push(&r("Gen", 1, v));
        }
        let (earlier, shown) = t.split();
        assert_eq!((earlier.len(), shown.len()), (3, SHOWN));
        assert_eq!(shown.last(), Some(&r("Gen", 1, 8)));
        t.clear();
        assert!(t.items().is_empty());
    }

    #[test]
    fn a_long_trail_folds_its_older_passages_into_n_more() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let b = bar(&ctx);
            for v in 1..=8 {
                ctx.push_trail(&r("Gen", 1, v));
            }
            let more = crate::testutil::find_named(b.upcast_ref(), "trail-more").and_downcast::<gtk::MenuButton>().expect("the fold");
            assert_eq!(more.label().as_deref(), Some("… 3 more"));
            assert!(more.tooltip_text().is_some(), "it says what it holds");
            let chips = crate::testutil::buttons(b.upcast_ref()).into_iter().filter(|x| x.label().is_some_and(|l| l.starts_with("Genesis")) && x.ancestor(gtk::Popover::static_type()).is_none()).count();
            assert_eq!(chips, SHOWN, "only the newest show as chips");
            for _ in 0..3 {
                ctx.push_trail(&r("Gen", 2, 1));
            }
            assert!(crate::testutil::find_named(b.upcast_ref(), "trail-more").is_some());
            ctx.clear_trail();
            for v in 1..=SHOWN as u16 {
                ctx.push_trail(&r("Gen", 1, v));
            }
            assert!(crate::testutil::find_named(b.upcast_ref(), "trail-more").is_none(), "a short trail has no fold");
        });
    }

    #[test]
    fn the_current_chip_stays_in_sight_in_a_narrow_window() {
        crate::testutil::gtk_test(|| {
            let settings = gtk::Settings::default().unwrap();
            let font = settings.gtk_font_name();
            // (some systems' fonts are wider than others')
            for (width, size) in [(480, "Sans 11"), (480, "Sans 14"), (480, "DejaVu Sans 11"), (480, "DejaVu Sans 14"), (720, "Sans 11")] {
                settings.set_gtk_font_name(Some(size));
                let ctx = crate::testutil::ctx();
                let b = bar(&ctx);
                let win = gtk::Window::new();
                win.set_default_size(width, 80);
                win.set_child(Some(&b));
                win.present();
                for (bk, c, v) in [("1Chr", 29, 11), ("Song", 8, 6), ("2Thess", 2, 13), ("Lam", 3, 22), ("1Cor", 15, 54), ("Rev", 22, 21)] {
                    ctx.push_trail(&r(bk, c, v));
                }
                for _ in 0..40 {
                    crate::testutil::pump();
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                let current = crate::testutil::button(b.upcast_ref(), "Revelation 22:21").expect("the current chip");
                let strip = crate::ctx::find_type::<gtk::ScrolledWindow>(b.upcast_ref()).expect("the chip strip");
                let back = crate::testutil::find_named(b.upcast_ref(), "trail-back").expect("Back").compute_bounds(&b).expect("laid out");
                let clear = crate::testutil::find_named(b.upcast_ref(), "trail-clear").expect("Clear Trail");
                assert!(width < 700 || clear.is_visible(), "with room, Clear Trail is there");
                settings.set_gtk_font_name(font.as_deref());
                assert!(back.x() >= 0.0 && back.width() > 40.0, "{width} px: Back is all in sight, {back:?}");
                let bounds = current.compute_bounds(&strip).expect("laid out");
                let (left, right) = (bounds.x(), bounds.x() + bounds.width());
                assert!(left >= 0.0 && right <= strip.width() as f32 + 0.5, "{width} px, size {size}: the current chip at {left}..{right} in a strip {} wide", strip.width());
                win.close();
            }
        });
    }

    #[test]
    fn a_trail_can_be_named_and_kept_as_a_verse_list() {
        crate::testutil::isolate();
        let items = [r("Gen", 22, 0), r("Num", 21, 0), r("1John", 4, 9), r("John", 3, 0)];
        assert_eq!(default_name(&items), "Genesis 22 to John 3");
        assert_eq!(default_name(&items[..1]), "Genesis 22");
        let dir = std::env::temp_dir().join(format!("bible-trail-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let f = keep(&dir, "Lifted up", &items).unwrap();
        assert_eq!(f, dir.join("Verse lists/Lifted up.md"));
        let text = std::fs::read_to_string(&f).unwrap();
        assert!(text.starts_with("# Lifted up\n"), "{text}");
        assert!(text.contains("](bible://John.3"), "linked, for the app and Obsidian: {text}");
        // kept twice, it's there once
        keep(&dir, "Lifted up", &items).unwrap();
        assert_eq!(std::fs::read_dir(dir.join("Verse lists")).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn where_you_are_is_outlined_and_back_is_on_alt_left() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let b = bar(&ctx);
            ctx.push_trail(&r("Num", 21, 0));
            ctx.push_trail(&r("John", 3, 0));
            let here = crate::testutil::button(b.upcast_ref(), "John 3").expect("the chip for where you are");
            assert!(here.has_css_class("trail-here") && !here.has_css_class("suggested-action"));
            let back = crate::testutil::button(b.upcast_ref(), "Numbers 21").unwrap();
            assert!(back.tooltip_text().is_some_and(|t| t.contains("Alt+←")));
            assert!(crate::testutil::find_named(b.upcast_ref(), "trail-keep").is_some(), "Keep Trail…");
            // back: the trail loses where you were, and goes to the one before
            assert_eq!(ctx.trail_back(), Some(r("Num", 21, 0)));
            assert_eq!(ctx.trail.borrow().items().len(), 1);
            assert_eq!(ctx.trail_back(), None, "nowhere further back");
        });
    }

    #[test]
    fn the_trail_can_be_switched_off_and_on() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let b = bar(&ctx);
            ctx.push_trail(&r("John", 1, 1));
            ctx.push_trail(&r("Rev", 5, 6));
            assert!(b.is_visible());
            ctx.config.borrow_mut().show_trail = false;
            ctx.refresh_trail();
            assert!(!b.is_visible(), "hidden when switched off");
            ctx.push_trail(&r("Gen", 1, 1));
            assert!(!b.is_visible(), "and stays hidden as you read");
            assert_eq!(ctx.trail.borrow().items().len(), 3, "the trail is still kept");
            ctx.config.borrow_mut().show_trail = true;
            ctx.refresh_trail();
            assert!(b.is_visible(), "back when switched on");
        });
    }

    #[test]
    fn the_bar_shows_once_there_are_two_passages_and_clears() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let b = bar(&ctx);
            assert!(!b.is_visible());
            ctx.push_trail(&r("John", 1, 1));
            ctx.push_trail(&r("Rev", 5, 6));
            assert!(b.is_visible());
            assert!(crate::testutil::has_text(b.upcast_ref(), "Revelation 5:6") || crate::testutil::button(b.upcast_ref(), "5:6").is_some());
            crate::testutil::button(b.upcast_ref(), "Clear Trail").unwrap().emit_clicked();
            assert!(!b.is_visible());
        });
    }
}
