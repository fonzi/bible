//! "Guide Me": five short steps around the app, each pointing at the real
//! thing on screen. Skip ends it at any step; Escape does too.

use crate::ctx::Ctx;
use adw::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// One step: the page it shows, what it points at, and what it says.
pub struct Step {
    pub page: &'static str,
    /// a widget's name, or a css class with a leading dot
    pub target: &'static str,
    pub title: &'static str,
    pub body: &'static str,
    /// beside things in the sidebar, so it doesn't hide them
    pub beside: bool,
}

pub const STEPS: [Step; 5] = [
    Step {
        page: "today",
        target: "side-today",
        title: "Your pages",
        body: "Today, the Bible, your notes and the rest are down this side. Alt+1, Alt+2 and so on go straight to one.",
        beside: true,
    },
    Step {
        page: "bible",
        target: "passage-btn",
        title: "Go to any passage",
        body: "Pick a book and chapter, or type one: John 3:16, Ps 23, 1 Cor 13. Ctrl+L opens it from the keyboard.",
        beside: false,
    },
    Step {
        page: "bible",
        target: ".verse-row",
        title: "Click a verse",
        body: "Highlight it, write a note on it, read what the commentary says or copy it. Return opens the same menu.",
        beside: false,
    },
    Step {
        page: "bible",
        target: "view-switches",
        title: "Beside the text",
        body: "Commentary, notes, cross-references and maps open in the side panel. Turn on as many as you like.",
        beside: false,
    },
    Step {
        page: "library",
        target: "side-library",
        title: "More to read",
        body: "More Bibles, commentaries, dictionaries and audio, to download and keep. They work offline.",
        beside: true,
    },
];

/// "2 of 5"
pub fn counter(i: usize) -> String {
    format!("{} of {}", i + 1, STEPS.len())
}

/// The first step from `from`, going by `by`, whose target is on screen.
pub fn next_shown(from: usize, by: isize, shown: impl Fn(usize) -> bool) -> Option<usize> {
    let mut i = from as isize;
    while (0..STEPS.len() as isize).contains(&i) {
        if shown(i as usize) {
            return Some(i as usize);
        }
        i += by;
    }
    None
}

fn find(root: &gtk::Widget, target: &str) -> Option<gtk::Widget> {
    match target.strip_prefix('.') {
        Some(class) => find_class(root, class),
        None => crate::ctx::find_named(root, target),
    }
}

fn find_class(root: &gtk::Widget, class: &str) -> Option<gtk::Widget> {
    if root.has_css_class(class) && root.is_drawable() {
        return Some(root.clone());
    }
    let mut c = root.first_child();
    while let Some(w) = c {
        if w.is::<gtk::Popover>() {
            c = w.next_sibling();
            continue;
        }
        if let Some(f) = find_class(&w, class) {
            return Some(f);
        }
        c = w.next_sibling();
    }
    None
}

/// The tour while it runs.
pub struct Tour {
    ctx: Rc<Ctx>,
    at: Cell<usize>,
    /// goes up when a bubble closes: one still on its way isn't shown then
    turn: Cell<u32>,
    pop: RefCell<Option<gtk::Popover>>,
    me: RefCell<std::rc::Weak<Tour>>,
}

impl Tour {
    /// Start at the first step.
    pub fn start(ctx: &Rc<Ctx>) -> Rc<Tour> {
        let t = Rc::new(Tour { ctx: ctx.clone(), at: Cell::new(0), turn: Cell::new(0), pop: RefCell::new(None), me: RefCell::new(std::rc::Weak::new()) });
        *t.me.borrow_mut() = Rc::downgrade(&t);
        t.show(0, 1);
        t
    }

    /// The step shown now, if any.
    #[cfg(test)]
    pub fn at(&self) -> Option<usize> {
        self.pop.borrow().as_ref().map(|_| self.at.get())
    }

    fn target(&self, i: usize) -> Option<gtk::Widget> {
        let win = self.ctx.window.get()?;
        // a verse in sight: the first of the chapter had scrolled away, and
        // the bubble on it never showed
        if let Some(class) = STEPS[i].target.strip_prefix('.') {
            let seen = |w: &gtk::Widget| {
                let page = w.ancestor(gtk::ScrolledWindow::static_type())?;
                let y = w.compute_point(&page, &gtk::graphene::Point::new(0.0, 0.0))?.y();
                Some(y >= 0.0 && y + 40.0 < page.height() as f32)
            };
            let first = find(win.upcast_ref(), STEPS[i].target)?;
            let mut row = Some(first.clone());
            while let Some(w) = row {
                if w.has_css_class(class) && seen(&w) == Some(true) {
                    return Some(w);
                }
                row = w.next_sibling();
            }
            return Some(first);
        }
        find(win.upcast_ref(), STEPS[i].target)
    }

    fn show(&self, from: usize, by: isize) {
        self.close();
        // each step goes to its page first, so its target is there to point at
        let ctx = self.ctx.clone();
        let shown = |i: usize| {
            ctx.go(STEPS[i].page);
            self.target(i).is_some_and(|w| w.is_drawable() || w.is_visible())
        };
        let Some(i) = next_shown(from, by, shown) else { return };
        self.at.set(i);
        // a verse: once the page it's on stands still
        if STEPS[i].target.starts_with('.') {
            let turn = self.turn.get();
            let w = self.me.borrow().clone();
            gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(180), move || {
                if let Some(t) = w.upgrade().filter(|t| t.turn.get() == turn) {
                    t.point(i);
                }
            });
            return;
        }
        self.point(i);
    }

    fn point(&self, i: usize) {
        let Some(target) = self.target(i) else { return };
        let pop = self.popover(i);
        if STEPS[i].beside {
            pop.set_position(gtk::PositionType::Right);
        }
        pop.set_parent(&target);
        // what it points at can go (another chapter opens): the bubble comes
        // off it first, then points at the new one
        let (w, p) = (self.me.borrow().clone(), pop.downgrade());
        target.connect_root_notify(move |t| {
            let Some(p) = p.upgrade().filter(|p| t.root().is_none() && p.parent().as_ref() == Some(t.upcast_ref())) else { return };
            p.unparent();
            let w = w.clone();
            gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(200), move || {
                let Some(t) = w.upgrade() else { return };
                if t.pop.borrow().as_ref() == Some(&p) {
                    *t.pop.borrow_mut() = None;
                    t.point(i);
                }
            });
        });
        pop.popup();
        *self.pop.borrow_mut() = Some(pop);
    }

    fn popover(&self, i: usize) -> gtk::Popover {
        let step = &STEPS[i];
        let t = |s: &str| crate::i18n::t(s);
        let b = gtk::Box::new(gtk::Orientation::Vertical, 6);
        b.set_margin_top(6);
        b.set_margin_bottom(6);
        b.set_margin_start(6);
        b.set_margin_end(6);
        b.set_width_request(300);
        let count = gtk::Label::new(Some(&counter(i)));
        count.add_css_class("dim-label");
        count.add_css_class("caption");
        count.set_xalign(0.0);
        let title = gtk::Label::new(Some(&t(step.title)));
        title.add_css_class("heading");
        title.set_xalign(0.0);
        let body = gtk::Label::new(Some(&t(step.body)));
        body.set_wrap(true);
        body.set_max_width_chars(40);
        body.set_xalign(0.0);
        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        buttons.set_margin_top(6);
        let skip = gtk::Button::with_label(&t("Skip Tour"));
        skip.add_css_class("flat");
        skip.set_widget_name("tour-skip");
        skip.set_hexpand(true);
        skip.set_halign(gtk::Align::Start);
        buttons.append(&skip);
        if i > 0 {
            let back = gtk::Button::with_label(&t("Back"));
            back.set_widget_name("tour-back");
            let w = self.me.borrow().clone();
            back.connect_clicked(move |_| {
                if let Some(t) = w.upgrade() {
                    t.show(t.at.get().saturating_sub(1), -1);
                }
            });
            buttons.append(&back);
        }
        let last = i + 1 == STEPS.len();
        let next = gtk::Button::with_label(&t(if last { "Done" } else { "Next" }));
        next.add_css_class("suggested-action");
        next.set_widget_name("tour-next");
        let w = self.me.borrow().clone();
        next.connect_clicked(move |_| {
            if let Some(t) = w.upgrade() {
                if last {
                    t.close();
                    // where it began, not on the page it last pointed at
                    // (once the click is over: the sidebar's row under the
                    // bubble took it too, and stayed lit)
                    let c = t.ctx.clone();
                    gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(60), move || c.go("today"));
                } else {
                    t.show(t.at.get() + 1, 1);
                }
            }
        });
        buttons.append(&next);
        let w = self.me.borrow().clone();
        skip.connect_clicked(move |_| {
            if let Some(t) = w.upgrade() {
                t.close();
            }
        });
        b.append(&count);
        b.append(&title);
        b.append(&body);
        b.append(&buttons);
        let pop = gtk::Popover::new();
        pop.set_child(Some(&b));
        // clicking elsewhere doesn't end the tour; Skip and Escape do
        pop.set_autohide(false);
        pop.add_css_class("tour");
        let keys = gtk::EventControllerKey::new();
        let w = self.me.borrow().clone();
        keys.connect_key_pressed(move |_, key, _, _| {
            if key == gtk::gdk::Key::Escape {
                if let Some(t) = w.upgrade() {
                    t.close();
                }
                return gtk::glib::Propagation::Stop;
            }
            gtk::glib::Propagation::Proceed
        });
        pop.add_controller(keys);
        let n = next.clone();
        pop.connect_map(move |_| {
            n.grab_focus();
        });
        pop
    }

    /// End the tour.
    pub fn close(&self) {
        self.turn.set(self.turn.get() + 1);
        if let Some(p) = self.pop.borrow_mut().take() {
            p.popdown();
            p.unparent();
        }
    }
}

thread_local! {
    static RUNNING: RefCell<Option<Rc<Tour>>> = const { RefCell::new(None) };
}

/// Start the tour (again, if it's running).
pub fn guide_me(ctx: &Rc<Ctx>) {
    RUNNING.with(|r| {
        if let Some(t) = r.borrow_mut().take() {
            t.close();
        }
        // after the dialog that asked has gone
        let ctx = ctx.clone();
        gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(250), move || {
            let t = Tour::start(&ctx);
            RUNNING.with(|r| *r.borrow_mut() = Some(t));
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{descendants, gtk_test, pump};

    #[test]
    fn five_short_steps_each_on_its_page() {
        assert_eq!(STEPS.len(), 5);
        for s in &STEPS {
            assert!(s.body.len() < 130, "{} is short", s.title);
            assert!(!s.title.is_empty() && !s.target.is_empty());
        }
        assert_eq!(counter(1), "2 of 5");
        // a step whose target isn't on screen is passed over, either way
        assert_eq!(next_shown(1, 1, |i| i != 1), Some(2));
        assert_eq!(next_shown(3, -1, |i| i != 3 && i != 2), Some(1));
        assert_eq!(next_shown(4, 1, |_| false), None);
    }

    #[test]
    fn the_tour_points_at_each_thing_and_skip_ends_it() {
        gtk_test(|| {
            let app = adw::Application::builder().application_id("org.test.tour").build();
            let ctx = crate::window::build(&app, true);
            for _ in 0..20 {
                pump();
            }
            let t = Tour::start(&ctx);
            let mut seen = vec![];
            for _ in 0..STEPS.len() {
                for _ in 0..40 {
                    if t.pop.borrow().is_some() {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(10));
                    pump();
                }
                let Some(i) = t.at() else { break };
                seen.push(i);
                let pop = t.pop.borrow().clone().unwrap();
                assert!(pop.is_visible(), "step {} shows", i + 1);
                let target = pop.parent().unwrap();
                let step = &STEPS[i];
                match step.target.strip_prefix('.') {
                    Some(c) => assert!(target.has_css_class(c)),
                    None => assert_eq!(target.widget_name(), step.target),
                }
                let next = descendants(pop.upcast_ref()).into_iter().find(|w| w.widget_name() == "tour-next").unwrap();
                next.downcast::<gtk::Button>().unwrap().emit_clicked();
                pump();
            }
            assert_eq!(seen[0], 0, "it starts at the beginning");
            assert!(seen.windows(2).all(|w| w[0] < w[1]), "and goes forward: {seen:?}");
            assert_eq!(t.at(), None, "Done ends it");
            // Skip ends it at any step
            let t = Tour::start(&ctx);
            let pop = t.pop.borrow().clone().unwrap();
            let skip = descendants(pop.upcast_ref()).into_iter().find(|w| w.widget_name() == "tour-skip").unwrap();
            skip.downcast::<gtk::Button>().unwrap().emit_clicked();
            assert_eq!(t.at(), None);
            ctx.window.get().unwrap().close();
        });
    }

    #[test]
    fn the_verse_it_points_at_can_go() {
        crate::testutil::gtk_test(|| {
            crate::testutil::ctx_with_books();
            let app = adw::Application::builder().application_id("org.test.tourgoes").build();
            let ctx = crate::window::build(&app, true);
            let wait = |ms: u64| {
                let t = std::time::Instant::now();
                while t.elapsed().as_millis() < ms as u128 {
                    crate::testutil::pump();
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            };
            wait(600);
            let t = Tour::start(&ctx);
            let i = STEPS.iter().position(|s| s.target == ".verse-row").unwrap();
            t.show(i, 1);
            wait(500);
            if t.at() != Some(i) {
                return; // no Bible here to show a verse of
            }
            // partway down a chapter it points at a verse you can see
            t.close();
            ctx.open_ref(&bible_core::Ref::new("Ps", 119, 90));
            wait(900);
            t.show(i, 1);
            wait(500);
            let pop2 = t.pop.borrow().clone().unwrap();
            let (on, page) = (pop2.parent().unwrap(), pop2.parent().unwrap().ancestor(gtk::ScrolledWindow::static_type()).unwrap());
            let y = on.compute_point(&page, &gtk::graphene::Point::new(0.0, 0.0)).unwrap().y();
            assert!(pop2.is_mapped() && y >= 0.0 && y < page.height() as f32, "verse {} at {y}", on.widget_name());
            let (row, pop) = (on.downgrade(), pop2);
            drop(on);
            ctx.open_ref(&bible_core::Ref::new("Gen", 2, 0));
            assert!(row.upgrade().is_none_or(|r| pop.parent().as_ref() != Some(&r)), "off the verse that went");
            wait(500);
            assert_eq!(t.at(), Some(i), "and on one of the new chapter");
            t.close();
            ctx.window.get().unwrap().close();
        });
    }
}
