//! "Guide Me": a few short steps, each pointing at the real thing on screen:
//! around the app from Today and the Bible, and around the page you're on from
//! the others. Skip ends it at any step; Escape does too. The first time on a
//! page, a small card says what it's for and offers the same.

use crate::ctx::{Ctx, Which};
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
        target: "drawer",
        title: "Beside the text",
        body: "Commentary, notes, cross-references and maps open in the side panel. This button opens and closes it.",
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

/// A page's own guide.
pub struct Guide {
    pub page: &'static str,
    pub title: &'static str,
    /// what it's for, in a line or two
    pub about: &'static str,
    pub steps: &'static [Step],
}

const fn step(page: &'static str, target: &'static str, title: &'static str, body: &'static str) -> Step {
    Step { page, target, title, body, beside: false }
}

pub const GUIDES: &[Guide] = &[
    Guide {
        page: "atlas",
        title: "The Map",
        about: "See where things happened, and follow people from place to place.",
        steps: &[
            step("atlas", "map-ways", "Three ways in", "Through the years, one person’s places, or the places in the chapter you’re reading."),
            step("atlas", "atlas-play", "Press Play", "The years go by, and the map stops at each event with its verses."),
            step("atlas", "atlas-find", "Follow someone", "Pick a name, like Paul, and their places are joined up in the order of the text."),
        ],
    },
    Guide {
        page: "connections",
        title: "Connections",
        about: "See what points to what in the Bible. Each picture is another way to look.",
        steps: &[
            step("connections", "drawing-rainbow", "Pick a picture", "It opens with what its lines and colours mean beside it."),
            step("connections", "drawing-versemap", "The whole Bible on one page", "Show a word or a theme on it, and see every verse that has it."),
        ],
    },
    Guide {
        page: "timeline",
        title: "The Timeline",
        about: "People, kings, prophets and the church after them, on one line of years.",
        steps: &[step("timeline", "timeline-jump", "Jump to a time", "Pick a period, or scroll along. The blue line is where you’re reading. Press anything to read about it.")],
    },
    Guide {
        page: "books",
        title: "The Reading Room",
        about: "Everything to read but the Bible itself: people, family trees, dictionaries and the church fathers.",
        steps: &[step("books", "books-kinds", "Pick a shelf", "Characters has everyone named in the Bible, and Family trees joins them up from Adam to Jesus.")],
    },
    Guide {
        page: "search",
        title: "Search",
        about: "Find any word in the Bible that’s open, or go straight to a passage.",
        steps: &[step("search", "search-entry", "Type and press Enter", "A word, a few words together, a passage like John 3:16, or the number of a Greek or Hebrew word.")],
    },
    Guide {
        page: "studies",
        title: "Studies",
        about: "Keep the tabs you have open under a name, and come back to them all at once.",
        steps: &[step("studies", "studies-keep", "Keep what’s open", "Your passages, the Bibles beside them and the trail you followed. Your notes stay in your notes folder.")],
    },
    Guide {
        page: "library",
        title: "Downloads",
        about: "More Bibles, commentaries, dictionaries, maps and audio. All free, and they work offline.",
        steps: &[step("library", "dl-switch", "Installed and Browse", "What you have, and everything there is, in the same order.")],
    },
];

pub fn guide(page: &str) -> Option<&'static Guide> {
    GUIDES.iter().find(|g| g.page == page)
}

fn steps_of(which: Which) -> Vec<&'static Step> {
    match which {
        Which::Basics => STEPS.iter().collect(),
        // (Search and Downloads come with their pages' own)
        Which::Everything => STEPS.iter().filter(|s| guide(s.page).is_none()).chain(GUIDES.iter().flat_map(|g| g.steps)).collect(),
    }
}

/// A page's tip, among those put away.
fn met(page: &str) -> String {
    format!("met-{page}")
}

/// The first time on a page, a small card in its corner.
pub fn greets(ctx: &Rc<Ctx>, stack: &gtk::Stack, over: &gtk::Overlay) {
    let here: Rc<RefCell<Option<gtk::Box>>> = Rc::default();
    let (c, over) = (ctx.clone(), over.downgrade());
    stack.connect_visible_child_name_notify(move |s| {
        let Some(over) = over.upgrade() else { return };
        if let Some(old) = here.borrow_mut().take() {
            over.remove_overlay(&old);
        }
        let page = s.visible_child_name().unwrap_or_default().to_string();
        let Some(g) = guide(&page) else { return };
        {
            let cfg = c.config.borrow();
            if !cfg.feature_tips || !cfg.welcomed || cfg.dismissed_tips.contains(&met(&page)) {
                return;
            }
        }
        // over the sea on the map, whose right side says what happened; low
        // and to the right on the others, off what they start with
        let (h, v) = if page == "atlas" { (gtk::Align::Start, gtk::Align::Start) } else { (gtk::Align::End, gtk::Align::End) };
        let b = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).halign(h).valign(v).margin_start(18).margin_end(18).margin_top(62).margin_bottom(18).css_classes(["card", "page-card"]).build();
        b.set_widget_name("page-card");
        b.set_accessible_role(gtk::AccessibleRole::Group);
        b.append(&gtk::Label::builder().label(crate::i18n::t(g.title)).xalign(0.0).css_classes(["title-4"]).build());
        b.append(&gtk::Label::builder().label(crate::i18n::t(g.about)).xalign(0.0).wrap(true).max_width_chars(36).build());
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        row.set_margin_top(6);
        let around = gtk::Button::builder().label(crate::i18n::t("Show Me Around")).css_classes(["pill", "suggested-action"]).build();
        around.set_widget_name("page-card-around");
        let not = gtk::Button::builder().label(crate::i18n::t("Not Now")).css_classes(["pill"]).build();
        not.set_widget_name("page-card-not");
        for (b, go) in [(&around, true), (&not, false)] {
            let (c, here, over, page) = (c.clone(), here.clone(), over.downgrade(), page.clone());
            b.connect_clicked(move |_| {
                c.config.borrow_mut().dismissed_tips.push(met(&page));
                c.save_config();
                if let (Some(card), Some(over)) = (here.borrow_mut().take(), over.upgrade()) {
                    over.remove_overlay(&card);
                }
                if go {
                    guide_me(&c);
                }
            });
            row.append(b);
        }
        b.append(&row);
        over.add_overlay(&b);
        *here.borrow_mut() = Some(b);
    });
}

/// "2 of 5"
pub fn counter(i: usize, of: usize) -> String {
    crate::i18n::t("{i} of {n}").replace("{i}", &(i + 1).to_string()).replace("{n}", &of.to_string())
}

/// The first step from `from`, going by `by`, whose target is on screen.
pub fn next_shown(len: usize, from: usize, by: isize, shown: impl Fn(usize) -> bool) -> Option<usize> {
    let mut i = from as isize;
    while (0..len as isize).contains(&i) {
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
    steps: Vec<&'static Step>,
    /// one page's, which ends on it
    own: bool,
    at: Cell<usize>,
    /// goes up when a bubble closes: one still on its way isn't shown then
    turn: Cell<u32>,
    pop: RefCell<Option<gtk::Popover>>,
    me: RefCell<std::rc::Weak<Tour>>,
}

impl Tour {
    /// Start at the first step: of the page you're on, or around the app.
    pub fn start(ctx: &Rc<Ctx>) -> Rc<Tour> {
        let page = ctx.stack.get().and_then(|s| s.visible_child_name()).unwrap_or_default();
        match guide(&page) {
            Some(g) => Tour::begin(ctx, g.steps.iter().collect(), true),
            None => Tour::begin(ctx, STEPS.iter().collect(), false),
        }
    }

    /// The one picked in the welcome.
    pub fn of(ctx: &Rc<Ctx>, which: Which) -> Rc<Tour> {
        Tour::begin(ctx, steps_of(which), false)
    }

    fn begin(ctx: &Rc<Ctx>, steps: Vec<&'static Step>, own: bool) -> Rc<Tour> {
        // (no page it goes to needs introducing again)
        {
            let mut c = ctx.config.borrow_mut();
            for m in steps.iter().filter(|s| guide(s.page).is_some()).map(|s| met(s.page)) {
                if !c.dismissed_tips.contains(&m) {
                    c.dismissed_tips.push(m);
                }
            }
        }
        ctx.save_config();
        let t = Rc::new(Tour { ctx: ctx.clone(), steps, own, at: Cell::new(0), turn: Cell::new(0), pop: RefCell::new(None), me: RefCell::new(std::rc::Weak::new()) });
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
        if let Some(class) = self.steps[i].target.strip_prefix('.') {
            let seen = |w: &gtk::Widget| {
                let page = w.ancestor(gtk::ScrolledWindow::static_type())?;
                let y = w.compute_point(&page, &gtk::graphene::Point::new(0.0, 0.0))?.y();
                Some(y >= 0.0 && y + 40.0 < page.height() as f32)
            };
            let first = find(win.upcast_ref(), self.steps[i].target)?;
            let mut row = Some(first.clone());
            while let Some(w) = row {
                if w.has_css_class(class) && seen(&w) == Some(true) {
                    return Some(w);
                }
                row = w.next_sibling();
            }
            return Some(first);
        }
        find(win.upcast_ref(), self.steps[i].target)
    }

    fn show(&self, from: usize, by: isize) {
        self.close();
        // each step goes to its page first, so its target is there to point at
        let ctx = self.ctx.clone();
        let shown = |i: usize| {
            ctx.go(self.steps[i].page);
            self.target(i).is_some_and(|w| w.is_drawable() || w.is_visible())
        };
        let Some(i) = next_shown(self.steps.len(), from, by, shown) else { return };
        self.at.set(i);
        // a verse: once the page it's on stands still
        if self.steps[i].target.starts_with('.') {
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
        if self.steps[i].beside {
            pop.set_position(gtk::PositionType::Right);
        } else if let Some(y) = target.root().and_then(|r| target.compute_point(&r, &gtk::graphene::Point::new(0.0, 0.0)).map(|p| p.y() / r.height().max(1) as f32)) {
            // low on the page: above it, or the window's edge cuts it
            pop.set_position(if y > 0.6 { gtk::PositionType::Top } else { gtk::PositionType::Bottom });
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
        let step = self.steps[i];
        let t = |s: &str| crate::i18n::t(s);
        let b = gtk::Box::new(gtk::Orientation::Vertical, 6);
        b.set_margin_top(6);
        b.set_margin_bottom(6);
        b.set_margin_start(6);
        b.set_margin_end(6);
        b.set_width_request(300);
        let count = gtk::Label::new(Some(&counter(i, self.steps.len())));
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
        let last = i + 1 == self.steps.len();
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
                    // (a page's own guide ends on it)
                    if t.own {
                        return;
                    }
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

/// Start the tour (again, if it's running): the one picked in the welcome, or
/// of the page you're on, or around the app.
pub fn guide_me(ctx: &Rc<Ctx>) {
    let picked = ctx.tour_next.take();
    RUNNING.with(|r| {
        if let Some(t) = r.borrow_mut().take() {
            t.close();
        }
        // after the dialog that asked has gone
        let ctx = ctx.clone();
        gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(250), move || {
            let t = picked.map_or_else(|| Tour::start(&ctx), |w| Tour::of(&ctx, w));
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
        assert_eq!(counter(1, 5), "2 of 5");
        // a step whose target isn't on screen is passed over, either way
        assert_eq!(next_shown(5, 1, 1, |i| i != 1), Some(2));
        assert_eq!(next_shown(5, 3, -1, |i| i != 3 && i != 2), Some(1));
        assert_eq!(next_shown(5, 4, 1, |_| false), None);
    }

    #[test]
    fn the_tour_points_at_each_thing_and_skip_ends_it() {
        gtk_test(|| {
            let app = crate::testutil::app("org.test.tour");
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
    fn each_page_has_its_own_guide_and_a_card_the_first_time() {
        gtk_test(|| {
            let app = crate::testutil::app("org.test.pageguides");
            let ctx = crate::window::build(&app, true);
            {
                let mut c = ctx.config.borrow_mut();
                (c.welcomed, c.feature_tips) = (true, true);
                c.dismissed_tips.clear();
            }
            let wait = |ms: u64| {
                let t = std::time::Instant::now();
                while t.elapsed().as_millis() < ms as u128 {
                    pump();
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            };
            let root: gtk::Widget = ctx.window.get().unwrap().clone().upcast();
            let card = || crate::ctx::find_named(&root, "page-card");
            let press = |n: &str| crate::ctx::find_named(&root, n).and_downcast::<gtk::Button>().unwrap().emit_clicked();
            ctx.go("today");
            assert!(card().is_none(), "the welcome has shown Today already");
            for g in GUIDES {
                assert!(g.about.len() < 110 && g.steps.iter().all(|s| s.body.len() < 130), "{} is short", g.title);
                ctx.go(g.page);
                wait(250);
                let c = card().unwrap_or_else(|| panic!("no card on {}", g.page));
                assert!(crate::testutil::has_text(&c, g.about));
                press("page-card-around");
                assert!(card().is_none(), "the card goes");
                wait(500);
                RUNNING.with(|r| {
                    let t = r.borrow().clone().unwrap();
                    for (i, s) in g.steps.iter().enumerate() {
                        t.show(i, 1);
                        assert_eq!(t.at(), Some(i), "{}: nothing to point at for “{}”", g.page, s.title);
                        assert!(t.pop.borrow().as_ref().unwrap().parent().unwrap().is_mapped(), "{}: “{}” is out of sight", g.page, s.title);
                        for (words, what) in [(s.title, "title"), (s.body, "words")] {
                            assert!(crate::i18n::in_spanish(words), "{what}: {words}");
                        }
                    }
                    t.close();
                });
                assert!(crate::i18n::in_spanish(g.title) && crate::i18n::in_spanish(g.about), "{}", g.about);
                ctx.go("today");
                ctx.go(g.page);
                assert!(card().is_none(), "{}: once is enough", g.page);
            }
            // every page in turn, from the welcome: no step is left out, and no
            // card comes up under it
            ctx.config.borrow_mut().dismissed_tips.clear();
            ctx.tour_next.set(Some(Which::Everything));
            guide_me(&ctx);
            wait(600);
            RUNNING.with(|r| {
                let t = r.borrow().clone().unwrap();
                let all = steps_of(Which::Everything);
                assert!(GUIDES.iter().all(|g| all.iter().any(|s| s.page == g.page)));
                for (i, s) in all.iter().enumerate().filter(|(_, s)| s.page != "bible") {
                    t.show(i, 1);
                    assert_eq!(t.at(), Some(i), "“{}” is left out", s.title);
                    assert!(card().is_none(), "{}", s.page);
                }
                t.close();
            });
            // the switch in Preferences turns them all off
            ctx.config.borrow_mut().dismissed_tips.clear();
            ctx.config.borrow_mut().feature_tips = false;
            ctx.go("today");
            ctx.go("atlas");
            assert!(card().is_none());
            ctx.window.get().unwrap().close();
        });
    }

    #[test]
    fn the_verse_it_points_at_can_go() {
        crate::testutil::gtk_test(|| {
            crate::testutil::ctx_with_books();
            let app = crate::testutil::app("org.test.tourgoes");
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
