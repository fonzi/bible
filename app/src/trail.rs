//! The reading trail: every passage opened this session, oldest first, shown
//! as a bar of chips under the reader's header. It starts fresh each time the
//! app opens and is never saved.

use crate::ctx::Ctx;
use adw::prelude::*;
use bible_core::refs::Ref;
use std::cell::Cell;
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
    pub fn split(&self, most: usize) -> (&[Ref], &[Ref]) {
        self.items.split_at(self.items.len().saturating_sub(most))
    }
}

/// A trail bar for one page; it refreshes itself when the trail changes.
pub fn bar(ctx: &Rc<Ctx>) -> gtk::Box {
    let root = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    root.add_css_class("toolbar");
    root.set_visible(false);
    let (w, c) = (root.downgrade(), Rc::downgrade(ctx));
    let fill = move || {
        let (Some(root), Some(ctx)) = (w.upgrade(), c.upgrade()) else { return };
        fill(&root, &ctx, SHOWN);
    };
    fill();
    ctx.on_trail(fill);
    root
}

/// The bar with its `most` last passages as chips, the older ones under
/// "more". Fewer when those don't fit: a chip is whole or it isn't there.
fn fill(outer: &gtk::Box, ctx: &Rc<Ctx>, most: usize) {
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
    strip.set_widget_name("trail-strip");
    let adj = strip.hadjustment();
    let (o, c, had) = (outer.downgrade(), Rc::downgrade(ctx), Cell::new(0.0));
    let (all, asked) = (trail.items().len().min(SHOWN), Cell::new(false));
    adj.connect_changed(move |a| {
        if a.page_size() <= 1.0 || asked.get() {
            return;
        }
        let wider = had.get() > 0.0 && a.page_size() > had.get() + 1.0;
        had.set(a.page_size());
        let next = if a.upper() > a.page_size() + 1.0 && most > 1 {
            most.min(all) - 1
        } else if wider && most < all {
            SHOWN // more room now: as many as there can be, again
        } else {
            0
        };
        // after the strip has taken its new size (set now, it's undone)
        let (a, o, c) = (a.clone(), o.clone(), c.clone());
        asked.set(next > 0);
        gtk::glib::idle_add_local_once(move || match (o.upgrade(), c.upgrade()) {
            (Some(o), Some(c)) if next > 0 => fill(&o, &c, next),
            // the last chip, where you are, stays in sight whatever happens
            _ => a.set_value(a.upper() - a.page_size()),
        });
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
    let (earlier, shown) = trail.split(most);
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
}

/// What the file of a trail kept with 0.19 or 0.20 says it is.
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
        let (earlier, shown) = t.split(SHOWN);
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
            // Back and the chips, nothing else to wonder about
            let words = crate::testutil::label_texts(b.upcast_ref());
            assert_eq!(words, ["Back", "Numbers 21", "›", "John 3"]);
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
    fn the_bar_shows_once_there_are_two_passages() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let b = bar(&ctx);
            assert!(!b.is_visible());
            ctx.push_trail(&r("John", 1, 1));
            ctx.push_trail(&r("Rev", 5, 6));
            assert!(b.is_visible());
            assert!(crate::testutil::has_text(b.upcast_ref(), "Revelation 5:6") || crate::testutil::button(b.upcast_ref(), "5:6").is_some());
            ctx.clear_trail();
            assert!(!b.is_visible());
        });
    }
}
