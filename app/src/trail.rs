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
    outer.append(&strip);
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
    root.append(&icon);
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
    let clear = gtk::Button::builder().label(crate::i18n::t("Clear trail").as_str()).css_classes(["flat"]).build();
    let c = ctx.clone();
    clear.connect_clicked(move |_| c.clear_trail());
    outer.append(&clear);
}

/// The fold for older passages: "… 3 more".
pub fn fold_label(n: usize) -> String {
    format!("… {n} more")
}

fn chip(ctx: &Rc<Ctx>, r: &Ref, current: bool, in_menu: bool) -> gtk::Button {
    let b = gtk::Button::builder().label(r.to_string()).build();
    b.add_css_class(if current { "suggested-action" } else { "flat" });
    if in_menu {
        b.set_halign(gtk::Align::Fill);
    }
    let c = ctx.clone();
    let r = r.clone();
    b.connect_clicked(move |_| c.open_ref(&r));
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
            for width in [480, 720] {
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
                let strip = b.first_child().and_downcast::<gtk::ScrolledWindow>().expect("the chip strip");
                let bounds = current.compute_bounds(&strip).expect("laid out");
                let (left, right) = (bounds.x(), bounds.x() + bounds.width());
                assert!(left >= 0.0 && right <= strip.width() as f32 + 0.5, "{width} px: the current chip at {left}..{right} in a strip {} wide", strip.width());
                win.close();
            }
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
            crate::testutil::button(b.upcast_ref(), "Clear trail").unwrap().emit_clicked();
            assert!(!b.is_visible());
        });
    }
}
