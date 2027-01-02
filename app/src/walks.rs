//! Walks: the main paths through the app from one end to the other, in the
//! real window, the way a person takes them. Each began as something that
//! went wrong for the owner or a simulated user while every part's own test
//! passed (docs/USERS.md). A path isn't done until you're back where you
//! want to be, and what's on screen is in shape at every step.

use crate::ctx::Ctx;
use crate::testutil::{button, crooked, ctx_with_books, descendants, find_named, gtk_test, has_text, label_texts, pump};
use adw::prelude::*;
use bible_core::Ref;
use std::rc::Rc;
use std::time::Duration;

const KJV: &str = "engKJV2006eb";
const WEB: &str = "engWEB2015eb";

struct Walk {
    ctx: Rc<Ctx>,
    win: adw::ApplicationWindow,
    bad: std::cell::RefCell<Vec<String>>,
}

fn wait(ms: u64) {
    let t = std::time::Instant::now();
    while t.elapsed() < Duration::from_millis(ms) {
        pump();
        std::thread::sleep(Duration::from_millis(5));
    }
}

impl Walk {
    /// The whole window, as it opens; None without the two Bibles.
    fn start(name: &str, width: i32) -> Option<Walk> {
        Walk::start_in(name, width, KJV)
    }
    /// A newcomer, who never picked a Bible: the app shows the one it finds.
    fn start_new(name: &str, width: i32) -> Option<Walk> {
        Walk::start_in(name, width, "")
    }
    fn start_in(name: &str, width: i32, bible: &str) -> Option<Walk> {
        let c = ctx_with_books();
        if c.lib().get(KJV).is_none() || c.lib().get(WEB).is_none() {
            assert!(std::env::var_os("BIBLE_WALKS_MUST_RUN").is_none(), "the walks need the King James and World English Bibles installed");
            return None;
        }
        let mut cfg = crate::config::Config { welcomed: true, defaults_version: 3, side_panel: !bible.is_empty(), bible: bible.into(), book: "John".into(), chapter: 3, ..Default::default() };
        cfg.notes_dir = std::env::temp_dir().join(format!("bible-walk-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&cfg.notes_dir);
        cfg.save();
        let app = crate::testutil::app(&format!("org.test.walk.{name}"));
        let ctx = crate::window::build(&app, false);
        let win = ctx.window.get().unwrap().clone();
        win.set_default_size(width, 800);
        win.present();
        wait(300);
        Some(Walk { ctx, win, bad: Default::default() })
    }
    fn root(&self) -> gtk::Widget {
        self.win.clone().upcast()
    }
    /// The page in front, not the ones behind it.
    fn page(&self) -> gtk::Widget {
        self.ctx.stack.get().unwrap().visible_child().unwrap()
    }
    fn named(&self, n: &str) -> gtk::Widget {
        find_named(&self.root(), n).unwrap_or_else(|| panic!("no “{n}” in the window"))
    }
    /// Clicks a button that's on screen, by what it says or its tooltip.
    fn press(&self, what: &str) {
        let b = descendants(&self.page())
            .into_iter()
            .filter(|w| w.is_mapped())
            .find_map(|w| button(&w, what).filter(|b| b.is_mapped()))
            .unwrap_or_else(|| panic!("no “{what}” on the page: {:?}", label_texts(&self.page())));
        b.emit_clicked();
        wait(250);
    }
    /// A page by its name in the sidebar, as a click there does.
    fn side(&self, title: &str) {
        let row = descendants(&self.root())
            .into_iter()
            .filter_map(|w| w.downcast::<gtk::ListBoxRow>().ok())
            .find(|r| r.is_mapped() && label_texts(r.upcast_ref()).iter().any(|t| t == title))
            .unwrap_or_else(|| panic!("no “{title}” in the sidebar"));
        row.emit_activate();
        wait(300);
    }
    fn search(&self, q: &str) {
        self.ctx.go("search");
        let e = descendants(&self.page()).into_iter().find_map(|w| w.downcast::<gtk::SearchEntry>().ok()).unwrap();
        e.set_text(q);
        e.emit_activate();
        self.until(|w| !has_text(&w.page(), "Searching…"));
        wait(150);
    }
    fn until(&self, done: impl Fn(&Walk) -> bool) {
        // a search of every Bible in a debug build, on a machine busy with others
        let until = std::time::Instant::now() + Duration::from_secs(60);
        while std::time::Instant::now() < until {
            pump();
            if done(self) {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("still waiting: {:?}", label_texts(&self.page()));
    }
    /// The first result that names this passage.
    fn result(&self, at: &str) {
        let row = descendants(&self.page())
            .into_iter()
            .filter_map(|w| w.downcast::<adw::ActionRow>().ok())
            .find(|r| r.is_mapped() && r.title() == at)
            .unwrap_or_else(|| panic!("no result “{at}”: {:?}", label_texts(&self.page())));
        row.emit_activate();
        wait(500);
    }
    /// What the reader's header says: passage, verse, version.
    fn header(&self) -> Vec<String> {
        descendants(&self.page())
            .into_iter()
            .filter_map(|w| w.downcast::<gtk::MenuButton>().ok())
            .filter(|b| b.is_mapped())
            .take(3)
            .map(|b| label_texts(b.upcast_ref()).into_iter().find(|t| !t.is_empty()).unwrap_or_default())
            .collect()
    }
    /// The wheel, to this far down the chapter.
    fn wheel_to(&self, part: f64) {
        let text = descendants(&self.page()).into_iter().find(|x| x.has_css_class("verse-row")).unwrap();
        let scroll = text.ancestor(gtk::ScrolledWindow::static_type()).and_downcast::<gtk::ScrolledWindow>().unwrap();
        let ctls = scroll.observe_controllers();
        for i in 0..ctls.n_items() {
            if let Some(k) = ctls.item(i).and_downcast::<gtk::EventControllerScroll>().filter(|k| k.name().is_none()) {
                let _: bool = k.emit_by_name("scroll", &[&0f64, &1f64]);
            }
        }
        let adj = scroll.vadjustment();
        adj.set_value((adj.upper() - adj.page_size()) * part);
        wait(600);
    }
    /// The trail's chips, as they read.
    fn trail(&self) -> Vec<String> {
        match find_named(&self.page(), "trail-row").filter(|r| r.is_mapped()) {
            Some(r) => descendants(&r)
                .into_iter()
                .filter(|w| w.is_mapped() && w.ancestor(gtk::Popover::static_type()).is_none())
                .filter_map(|w| w.downcast::<gtk::Label>().ok())
                .filter(|l| l.ancestor(gtk::Revealer::static_type()).is_none_or(|a| !a.is_ancestor(&r)))
                .map(|l| l.text().to_string())
                .filter(|t| t.chars().any(|c| c.is_ascii_digit()) && !t.contains("more")).collect(),
            None => vec![],
        }
    }
    /// Is this step's page in shape? Kept, and all said together at the end.
    fn look(&self, step: &str) {
        wait(250);
        // panes slide: it's the page once it stands still that counts
        for _ in 0..12 {
            if crooked(&self.root()).is_empty() {
                return;
            }
            wait(100);
        }
        self.bad.borrow_mut().extend(crooked(&self.root()).into_iter().map(|b| format!("{step}: {b}")));
        self.bad.borrow_mut().extend(self.dead_buttons().into_iter().map(|b| format!("{step}: {b}")));
    }
    /// The window's own buttons (minimise, close) that a click wouldn't reach,
    /// or that would do nothing. The owner, 25 December: after a while they did.
    fn dead_buttons(&self) -> Vec<String> {
        let root = self.root();
        let mut bad = vec![];
        for c in descendants(&root).into_iter().filter(|w| w.type_().name() == "GtkWindowControls" && w.is_mapped() && w.width() > 0 && !put_away(w)) {
            for b in descendants(&c).into_iter().filter_map(|w| w.downcast::<gtk::Button>().ok()).filter(|b| b.is_mapped()) {
                let name = b.css_classes().join(" ");
                if !b.is_sensitive() {
                    bad.push(format!("the window's button “{name}” is off"));
                }
                let mid = b.compute_point(&root, &gtk::graphene::Point::new(b.width() as f32 / 2.0, b.height() as f32 / 2.0)).unwrap();
                let hit = root.pick(mid.x() as f64, mid.y() as f64, gtk::PickFlags::DEFAULT);
                if !hit.as_ref().is_some_and(|h| h == b.upcast_ref::<gtk::Widget>() || h.is_ancestor(&b)) {
                    bad.push(format!("the window's button “{name}”, at {:.0},{:.0} in {}×{}, is under {:?}", mid.x(), mid.y(), root.width(), root.height(), hit.map(|h| (h.type_().name().to_string(), h.widget_name().to_string()))));
                }
            }
        }
        bad
    }
    /// Closed as a person does it: with the X, which has to work after
    /// whatever the walk did.
    fn end(self) {
        let dir = self.ctx.config.borrow().notes_dir.clone();
        wait(600); // a panel sliding out takes its buttons with it
        self.bad.borrow_mut().extend(self.dead_buttons().into_iter().map(|b| format!("at the end: {b}")));
        let x = descendants(&self.root()).into_iter().filter_map(|w| w.downcast::<gtk::Button>().ok()).find(|b| b.is_mapped() && !put_away(b.upcast_ref()) && b.has_css_class("close") && b.ancestor(gtk::WindowControls::static_type()).is_some());
        match x {
            Some(x) => {
                x.emit_clicked();
                wait(100);
                if self.win.is_visible() {
                    self.bad.borrow_mut().push("at the end: X did nothing".into());
                }
            }
            None => self.bad.borrow_mut().push("at the end: no X to close with".into()),
        }
        self.win.close();
        wait(100);
        crate::config::Config::default().save();
        let _ = std::fs::remove_dir_all(dir);
        let bad = self.bad.take();
        assert!(bad.is_empty(), "out of shape:\n{}", bad.join("\n"));
    }
}

/// In a side panel that's closed: GTK keeps it, off the window's edge.
fn put_away(w: &gtk::Widget) -> bool {
    std::iter::successors(w.ancestor(adw::OverlaySplitView::static_type()), |x| x.parent().and_then(|p| p.ancestor(adw::OverlaySplitView::static_type())))
        .filter_map(|x| x.downcast::<adw::OverlaySplitView>().ok())
        .any(|s| !s.shows_sidebar() && s.sidebar().is_some_and(|b| w.is_ancestor(&b)))
}

/// The owner: "clicking x or min wont do anything", after a while. What's laid
/// out past the window's edge gets no clicks: it's made to fit, whatever
/// pushed it there.
#[test]
fn nothing_pushes_the_window_s_buttons_off_its_edge() {
    gtk_test(|| {
        let Some(w) = Walk::start("edge", 1000) else { return };
        w.ctx.go("bible");
        w.side("Bible");
        wait(500);
        let split = descendants(&w.page()).into_iter().find_map(|x| x.downcast::<adw::OverlaySplitView>().ok()).unwrap();
        w.ctx.set_sidebar(false);
        wait(500);
        split.set_show_sidebar(true);
        wait(600);
        assert!(split.shows_sidebar() && w.dead_buttons().is_empty());
        // something nobody planned for makes the panel too wide
        split.set_max_sidebar_width(700.0);
        split.set_min_sidebar_width(700.0);
        wait(900);
        assert_eq!(w.dead_buttons(), Vec::<String>::new());
        split.set_min_sidebar_width(260.0);
        w.end();
    });
}

/// noob: the words you search for are the words you get to read.
#[test]
fn from_a_half_remembered_verse_to_reading_it() {
    gtk_test(|| {
        let Some(w) = Walk::start("sense", 1280) else { return };
        w.side("Search");
        w.search("love is patient");
        assert!(has_text(&w.page(), "KJV"), "says where it looked");
        // the other Bible, picked from the menu: searched at once
        let dd = descendants(&w.page()).into_iter().find_map(|x| x.downcast::<gtk::DropDown>().ok()).unwrap();
        let web = (0..dd.model().unwrap().n_items()).find(|i| dd.model().unwrap().item(*i).and_downcast::<gtk::StringObject>().is_some_and(|s| s.string() == "WEB")).unwrap();
        dd.set_selected(web);
        w.until(|w| has_text(&w.page(), "in the WEB"));
        w.look("search");
        w.result("1 Corinthians 13:4");
        assert_eq!(w.header(), ["1 Corinthians 13", "v. 4", "WEB"], "the verse, in the Bible it was found in");
        assert!(has_text(&w.page(), "Love is patient"), "those very words");
        w.look("reading it");
        w.end();
    });
}

/// The owner: chips from the first passage on, and Back to the very verse.
#[test]
fn the_trail_shows_where_you_came_from_and_back_goes_there() {
    gtk_test(|| {
        let Some(w) = Walk::start("trail", 1280) else { return };
        w.side("Bible");
        w.ctx.move_to(&Ref::new("John", 3, 14));
        wait(400);
        w.search("H2617");
        w.result("Genesis 19:19");
        assert_eq!(w.trail(), ["John 3", "John 3:14", "Genesis 19:19"]);
        w.look("two chips");
        w.search("H2617");
        w.result("Genesis 20:13");
        assert_eq!(w.trail(), ["John 3", "John 3:14", "Genesis 19:19", "Genesis 20:13"]);
        w.press("Back");
        w.press("Back");
        assert_eq!(w.header()[..2], ["John 3", "v. 14"], "the verse, not the chapter's top");
        w.end();
    });
}

/// The owner: verse to verse is kept too, not only book to book.
#[test]
fn every_step_is_in_the_trail_verse_to_verse_too() {
    gtk_test(|| {
        let Some(w) = Walk::start("verses", 1280) else { return };
        w.side("Bible");
        // the verse menu, twice; then the next chapter's arrow; then a book
        for v in ["9", "16"] {
            let menu = descendants(&w.page()).into_iter().filter_map(|x| x.downcast::<gtk::MenuButton>().ok()).filter(|b| b.is_mapped()).nth(1).unwrap();
            menu.popup();
            wait(300);
            let pop = menu.popover().expect("the verse menu");
            let b = crate::testutil::buttons(pop.upcast_ref()).into_iter().find(|b| label_texts(b.upcast_ref()).iter().any(|t| t == v)).unwrap_or_else(|| panic!("verse {v}: {:?}", label_texts(pop.upcast_ref())));
            b.emit_clicked();
            wait(400);
        }
        assert_eq!(w.trail(), ["John 3", "John 3:9", "John 3:16"]);
        w.press("Next chapter");
        w.ctx.move_to(&Ref::new("Rev", 3, 9));
        wait(300);
        assert_eq!(w.trail(), ["John 3", "John 3:9", "John 3:16", "John 4", "Revelation 3:9"]);
        w.look("five chips");
        for back in ["John 4", "John 3:16", "John 3:9"] {
            w.press("Back");
            assert_eq!(w.trail().last().map(String::as_str), Some(back));
        }
        assert_eq!(w.header()[..2], ["John 3", "v. 9"]);
        w.end();
    });
}

/// The owner: a trail that's kept can be opened again.
#[test]
fn a_kept_trail_opens_again_as_it_was() {
    gtk_test(|| {
        let Some(w) = Walk::start("kept", 1280) else { return };
        w.side("Bible");
        for (b, c, v) in [("Isa", 26, 19), ("Rev", 3, 9), ("Lev", 10, 0)] {
            w.ctx.move_to(&Ref::new(b, c, v));
            wait(200);
        }
        let had = w.trail();
        assert_eq!(had, ["John 3", "Isaiah 26:19", "Revelation 3:9", "Leviticus 10"]);
        assert!(!label_texts(&w.page()).iter().any(|t| t.contains("Trail")), "Back and the chips, no buttons beside them");
        // kept with 0.20, when there was a button for it: its file, as it was
        let dir = w.ctx.config.borrow().notes_dir.join("Verse lists");
        std::fs::create_dir_all(&dir).unwrap();
        let list = "- [John 3](bible://John.3)\n- [Isaiah 26:19](bible://Isa.26.19)\n- [Revelation 3:9](bible://Rev.3.9)\n- [Leviticus 10](bible://Lev.10)\n";
        std::fs::write(dir.join("My path.md"), format!("# My path\n\nA reading trail: [John 3](bible://John.3) › [Isaiah 26:19](bible://Isa.26.19) › [Revelation 3:9](bible://Rev.3.9) › [Leviticus 10](bible://Lev.10)\n\n{list}")).unwrap();
        w.ctx.move_to(&Ref::new("Gen", 1, 1));
        wait(200);
        w.side("Notes and highlights");
        let row = descendants(&w.page()).into_iter().filter_map(|x| x.downcast::<gtk::ListBoxRow>().ok()).find(|r| r.is_mapped() && label_texts(r.upcast_ref()).iter().any(|t| t == "My path")).expect("listed in the notes");
        row.emit_activate();
        wait(400);
        w.look("the kept trail");
        let said = label_texts(&w.page()).join("|");
        assert_eq!(said.matches("Revelation 3:9").count(), 1, "listed once: {said}");
        w.press("Open This Trail");
        wait(300);
        assert_eq!(w.trail(), had, "the chips as they were");
        assert_eq!(w.header()[0], "Leviticus 10");
        w.press("Back");
        assert_eq!(w.header()[..2], ["Revelation 3", "v. 9"]);
        w.end();
    });
}

/// The owner: chips are for what you change yourself, never for scrolling.
#[test]
fn scrolling_adds_nothing_to_the_trail() {
    gtk_test(|| {
        let Some(w) = Walk::start("still", 1280) else { return };
        w.side("Bible");
        w.ctx.move_to(&Ref::new("John", 3, 5));
        wait(500);
        let had = w.trail();
        for to in [0.4, 1.0] {
            w.wheel_to(to);
        }
        let v = w.header()[1].clone();
        assert_ne!(v, "v. 5", "the header follows");
        let menu = descendants(&w.page()).into_iter().filter_map(|x| x.downcast::<gtk::MenuButton>().ok()).filter(|b| b.is_mapped()).nth(1).unwrap();
        menu.popup();
        wait(300);
        let menu = menu.popover().unwrap();
        let now: Vec<String> = descendants(menu.upcast_ref()).into_iter().filter(|x| x.has_css_class("suggested-action")).map(|x| format!("v. {}", label_texts(&x)[0])).collect();
        assert_eq!(now, [v], "and so does its menu");
        menu.popdown();
        wait(200);
        assert_eq!(w.trail(), had, "the trail doesn't");
        // and going on from there leaves the chip as it was
        w.ctx.move_to(&Ref::new("Rev", 3, 9));
        wait(300);
        assert_eq!(w.trail(), ["John 3", "John 3:5", "Revelation 3:9"]);
        w.press("Back");
        assert_eq!(w.header()[..2], ["John 3", "v. 5"]);
        w.end();
    });
}

/// The owner: opened where you left off, one passage on is already a trail.
#[test]
fn the_passage_you_left_off_at_begins_the_trail() {
    gtk_test(|| {
        let Some(w) = Walk::start("begin", 1280) else { return };
        w.side("Bible");
        w.search("H2617");
        w.result("Genesis 19:19");
        assert_eq!(w.trail(), ["John 3", "Genesis 19:19"], "where you were counts");
        // and a tab opened from here goes on from here
        w.press("Back");
        assert_eq!(w.header()[0], "John 3");
        w.end();
    });
}

/// The owner: tabs, the player and the trail in one row, all in shape.
#[test]
fn tabs_listening_and_a_study_keep_the_header_in_shape() {
    gtk_test(|| {
        for width in [1280, 1000, 700] {
            let Some(w) = Walk::start(&format!("tabs{width}"), width) else { return };
            w.ctx.go("bible");
            w.ctx.move_to(&Ref::new("Isa", 26, 14));
            w.look(&format!("{width}: one passage"));
            w.named("menu-new-tab").downcast::<gtk::Button>().expect("New tab, under the plus").emit_clicked();
            wait(200);
            button(&w.page(), "New Tab").expect("New Tab").emit_clicked();
            wait(200);
            wait(400);
            w.look(&format!("{width}: three tabs"));
            // told apart, though all three are Isaiah 26
            w.ctx.move_to(&Ref::new("Isa", 26, 3));
            wait(300);
            let row = w.named("tabs-row");
            let names: Vec<String> = descendants(&row).into_iter().filter(|x| x.has_css_class("reader-tab")).map(|x| label_texts(&x).concat()).collect();
            assert_eq!(names, ["Isaiah 26:14", "Isaiah 26:14", "Isaiah 26:3"], "{width}");
            // Listen, beside the tabs; then beside the trail. Nothing in the
            // row runs under the player
            let clear_of_player = |w: &Walk| {
                let more = descendants(&w.named("tabs-row")).into_iter().find(|x| x.widget_name() == "tab-new").unwrap();
                let pill = descendants(&w.named("tabs-row")).into_iter().find(|x| x.has_css_class("player-pill"));
                if let Some(pill) = pill.filter(|p| p.is_mapped()) {
                    let (a, b) = (more.compute_bounds(&w.win).unwrap(), pill.compute_bounds(&w.win).unwrap());
                    assert!(a.x() + a.width() <= b.x() + 1.0, "{width}: + ends at {} and the player begins at {}", a.x() + a.width(), b.x());
                }
            };
            let listen = descendants(&w.page()).into_iter().filter_map(|x| x.downcast::<gtk::ToggleButton>().ok()).find(|b| b.icon_name().is_some_and(|i| i.contains("headphones") || i.contains("audio")));
            if let Some(l) = listen.filter(|l| l.is_mapped()) {
                l.set_active(true);
                wait(700);
                w.look(&format!("{width}: listening, with tabs"));
                clear_of_player(&w);
                w.ctx.open_ref(&Ref::new("John", 3, 16));
                w.look(&format!("{width}: listening, with tabs and a trail"));
                l.set_active(false);
            }
            w.end();
        }
    });
}

/// The owner: the chapter is named once over the text, and the verse button
/// goes with you.
#[test]
fn reading_down_a_chapter_the_header_says_where_you_are() {
    gtk_test(|| {
        let Some(w) = Walk::start("scroll", 1280) else { return };
        w.ctx.go("bible");
        w.ctx.move_to(&Ref::new("Isa", 26, 14));
        wait(800);
        assert_eq!(w.header()[..2], ["Isaiah 26", "v. 14"]);
        w.wheel_to(1.0);
        let v: u16 = w.header()[1].trim_start_matches("v. ").parse().unwrap();
        assert!(v > 17, "at the chapter's end, not v. {v}");
        let named = descendants(&w.page()).into_iter().filter(|x| x.is_mapped()).filter_map(|x| x.downcast::<gtk::Label>().ok()).filter(|l| {
            let on = l.compute_bounds(&w.win).is_some_and(|b| b.y() >= 0.0 && b.y() + b.height() <= 800.0 && b.x() < 940.0);
            on && l.text() == "Isaiah 26"
        });
        assert_eq!(named.count(), 1, "once: in the passage button");
        w.look("down the chapter");
        w.end();
    });
}

/// loves it: a page's name opens that page, whatever you did before.
#[test]
fn the_sidebar_opens_what_it_says() {
    gtk_test(|| {
        let Some(w) = Walk::start("side", 1280) else { return };
        w.ctx.show_links_of(&Ref::new("John", 1, 5));
        w.ctx.go("crossrefs");
        wait(300);
        let showing = |w: &Walk| w.ctx.stack.get().unwrap().visible_child_name().unwrap().to_string();
        assert_eq!(showing(&w), "crossrefs");
        for (title, id) in [("Bible", "bible"), ("Connections", "connections"), ("Studies", "studies"), ("Search", "search"), ("Timeline", "timeline"), ("Reading room", "books"), ("Bookmarks", "bookmarks"), ("Downloads", "library"), ("Today", "today")] {
            w.side(title);
            assert_eq!(showing(&w), id, "“{title}”");
            w.look(title);
        }
        w.end();
    });
}

/// pastor: a study opened again is as it was kept, and nothing's lost.
#[test]
fn a_study_kept_changed_and_opened_again() {
    gtk_test(|| {
        let Some(w) = Walk::start("study", 1280) else { return };
        w.ctx.go("bible");
        w.ctx.move_to(&Ref::new("John", 3, 14));
        wait(300);
        button(&w.page(), "New study").expect("under the plus").emit_clicked();
        wait(300);
        w.named("study-name").downcast::<gtk::Entry>().unwrap().set_text("Sunday");
        w.named("study-keep-go").downcast::<gtk::Button>().unwrap().emit_clicked();
        wait(500);
        w.look("in a study");
        w.ctx.move_to(&Ref::new("1John", 4, 9));
        wait(300);
        w.side("Studies");
        w.look("the Studies page");
        w.press("Open");
        w.until(|w| w.header().first().is_some_and(|h| h == "John 3"));
        w.until(|w| button(&w.root(), "Bring Back My Changes").is_some());
        button(&w.root(), "Bring Back My Changes").unwrap().emit_clicked();
        w.until(|w| w.header().first().is_some_and(|h| h == "1 John 4"));
        w.ctx.config.borrow_mut().current_study.clear();
        w.end();
    });
}

/// Every page, in light and dark, wide and at half a screen: in shape.
#[test]
fn every_page_is_in_shape() {
    gtk_test(|| {
        for width in [1280, 700] {
            let Some(w) = Walk::start(&format!("shape{width}"), width) else { return };
            for id in ["today", "bible", "connections", "crossrefs", "versemap", "drawing", "library", "books", "studies", "notes", "timeline", "fasting", "search", "bookmarks", "plans", "wordstudy", "journey"] {
                w.ctx.go(id);
                w.look(&format!("{width} {id}"));
            }
            w.end();
        }
    });
}

/// The owner: a passage picked on the drawing, looked at, then read.
#[test]
fn from_a_drawing_to_reading_a_linked_verse() {
    gtk_test(|| {
        let Some(w) = Walk::start("drawing", 1280) else { return };
        w.ctx.show_links_of(&Ref::new("Prov", 15, 23));
        w.ctx.go("crossrefs");
        w.until(|w| label_texts(&w.page()).iter().any(|t| t.contains("Proverbs 15:23")));
        w.look("the drawing, a verse's links beside it");
        assert!(!w.named("xref-preview").is_visible(), "no empty box before one is picked");
        let list = w.named("links-list").downcast::<gtk::ListBox>().unwrap();
        w.until(|_| list.row_at_index(0).is_some());
        let row = list.row_at_index(1).unwrap();
        list.select_row(Some(&row));
        w.until(|w| w.named("xref-preview").is_visible());
        w.look("a linked verse picked");
        let read = button(&w.named("xref-preview"), "Read").unwrap();
        let to = read.label().unwrap().trim_start_matches("Read ").to_string();
        read.emit_clicked();
        wait(600);
        let h = w.header();
        assert_eq!(format!("{}:{}", h[0], h[1].trim_start_matches("v. ")), to);
        w.end();
    });
}

/// The owner: a long list goes on, page by page, to its last verse.
#[test]
fn every_link_of_a_chapter_can_be_reached() {
    gtk_test(|| {
        let Some(w) = Walk::start("pages", 1280) else { return };
        w.ctx.show_links_of(&Ref::new("Prov", 15, 0));
        w.ctx.go("crossrefs");
        let list = w.named("links-list").downcast::<gtk::ListBox>().unwrap();
        w.until(|_| list.row_at_index(99).is_some());
        let rows = || (0..).map_while(|i| list.row_at_index(i)).map(|r| label_texts(r.upcast_ref())[0].clone()).collect::<Vec<_>>();
        let title = label_texts(&w.page()).into_iter().find(|t| t.starts_with("Proverbs 15 · ")).unwrap();
        let total: usize = title.trim_start_matches("Proverbs 15 · ").trim_end_matches(" links").parse().unwrap();
        assert!(total > 400, "{title}");
        let pager = w.named("links-pager");
        let mut seen = std::collections::BTreeSet::new();
        w.look("the first page");
        for page in 0.. {
            seen.extend(rows());
            assert!(has_text(&pager, &format!("{}–", page * 100 + 1)) && has_text(&pager, &format!("of {total}")), "{:?}", label_texts(&pager));
            let next = button(&pager, "Next").unwrap();
            if !next.is_sensitive() {
                break;
            }
            next.emit_clicked();
            wait(150);
        }
        assert_eq!(seen.len(), total, "every one of them, once");
        assert!(!has_text(&pager.parent().unwrap(), "zoom in"), "nobody is sent away to narrow it");
        // another passage starts at its first page
        w.ctx.show_links_of(&Ref::new("John", 3, 16));
        w.ctx.go("crossrefs");
        w.until(|w| label_texts(&w.page()).iter().any(|t| t.starts_with("John 3:16 · ")));
        assert!(!button(&pager, "Previous").unwrap().is_sensitive() || !pager.is_visible());
        w.end();
    });
}

/// Found by a walk: at 1000 px the window's own buttons were cut off. Every
/// width, with more and more open, holds what's in it.
#[test]
fn the_reader_fits_every_width_with_everything_open() {
    gtk_test(|| {
        for width in (660..=1300).step_by(80) {
            let Some(w) = Walk::start(&format!("w{width}"), width) else { return };
            w.ctx.go("bible");
            w.ctx.move_to(&Ref::new("2Thess", 2, 13));
            w.look(&format!("{width}: as it opens"));
            let toggles: Vec<gtk::ToggleButton> = descendants(&w.page()).into_iter().filter_map(|x| x.downcast::<gtk::ToggleButton>().ok()).filter(|b| b.tooltip_text().is_some()).collect();
            for what in ["Side by side", "Original", "What the fathers said", "Notes", "Cross-references", "Map"] {
                let Some(t) = toggles.iter().find(|t| t.tooltip_text().is_some_and(|x| x.starts_with(what)) && t.is_mapped()) else { continue };
                t.set_active(true);
                w.look(&format!("{width}: with {what}"));
            }
            w.ctx.config.borrow_mut().side_by_side = false;
            w.end();
        }
    });
}

/// hates it: "I clicked verse 17 and the page threw me back to verse 1."
/// Someone who had never picked a Bible had the chapter drawn again, from
/// the top, each time the window came back to the front (a menu does that).
#[test]
fn a_newcomer_clicks_a_verse_and_the_page_stays() {
    gtk_test(|| {
        let Some(w) = Walk::start_new("newcomer", 1280) else { return };
        w.ctx.move_to(&Ref::new("John", 3, 16));
        wait(500);
        let row = |v: &str| descendants(&w.page()).into_iter().filter_map(|x| x.downcast::<gtk::ListBoxRow>().ok()).find(|r| r.has_css_class("verse-row") && r.widget_name() == v).unwrap();
        let scroll = row("16").ancestor(gtk::ScrolledWindow::static_type()).and_downcast::<gtk::ScrolledWindow>().unwrap();
        assert!(scroll.vadjustment().value() > 300.0);
        // where the verse is on the screen, whatever the text does around it
        let seen = |v: &str| row(v).compute_point(&scroll, &gtk::graphene::Point::new(0.0, 0.0)).unwrap().y();
        w.until(|_| seen("16") < 400.0); // drawn there, not only sent there
        let had = seen("17");
        let clicked = row("17");
        clicked.parent().and_downcast::<gtk::ListBox>().unwrap().emit_by_name::<()>("row-activated", &[&clicked]);
        wait(200);
        // the window is in front again
        w.ctx.sections.borrow().iter().find(|s| s.id() == "bible").unwrap().shown();
        wait(500);
        assert!((seen("17") - had).abs() < 60.0, "from {had} to {}", seen("17"));
        assert!(clicked.root().is_some(), "the chapter was drawn again");
        assert_eq!(w.header()[..2], ["John 3", "v. 17"]);
        w.look("a verse clicked");
        w.end();
    });
}

/// Drawn again for a good reason (a Bible added, the text made larger), the
/// chapter stays where you were reading.
#[test]
fn a_chapter_drawn_again_stays_at_your_verse() {
    gtk_test(|| {
        let Some(w) = Walk::start("again", 1280) else { return };
        w.ctx.move_to(&Ref::new("John", 3, 20));
        wait(500);
        let scroll = descendants(&w.page()).into_iter().find(|x| x.has_css_class("verse-row")).unwrap().ancestor(gtk::ScrolledWindow::static_type()).and_downcast::<gtk::ScrolledWindow>().unwrap();
        let had = scroll.vadjustment().value();
        assert!(had > 300.0);
        w.ctx.sections.borrow().iter().find(|s| s.id() == "bible").unwrap().refresh();
        wait(600);
        assert!((scroll.vadjustment().value() - had).abs() < 60.0, "from {had} to {}", scroll.vadjustment().value());
        w.end();
    });
}

/// pastor, noob, middle: the commentary opened partway down, or on another
/// verse's part. It opens at the part on your verse; where there is none,
/// it says so in words you can read to the end.
#[test]
fn the_commentary_opens_at_your_verse_or_says_there_is_no_part_on_it() {
    gtk_test(|| {
        let Some(w) = Walk::start("commentary", 1280) else { return };
        if w.ctx.lib().get("MHCC").is_none() {
            return w.end();
        }
        w.ctx.move_to(&Ref::new("John", 3, 16));
        wait(300);
        let shown = || descendants(&w.page()).into_iter().filter(|x| x.has_css_class("commentary") && x.is_mapped()).find_map(|x| x.downcast::<gtk::Label>().ok());
        if shown().is_none() {
            let b = descendants(&w.page()).into_iter().filter_map(|x| x.downcast::<gtk::ToggleButton>().ok()).find(|b| b.is_mapped() && b.tooltip_text().is_some_and(|t| t.starts_with("Commentary"))).expect("the commentary's button");
            b.set_active(true);
        }
        wait(1500);
        let text = shown().expect("the commentary");
        let said = find_named(&w.page(), "commentary-none").and_downcast::<gtk::Label>().expect("the note over the commentary");
        assert!(said.is_mapped(), "John 3:16 has no part of its own");
        assert!(said.text().contains("verse 16") && !said.layout().is_ellipsized(), "{}", said.text());
        // a simulated pastor: it's on verses 1 to 8, and doesn't go on to 16
        assert!(said.text().contains("on other verses"), "{}", said.text());
        w.look("John 3:16");
        let scroll = text.ancestor(gtk::ScrolledWindow::static_type()).and_downcast::<gtk::ScrolledWindow>().unwrap();
        // the first line of the text that's in sight
        let top = || {
            let y = scroll.child().and_then(|v| v.first_child()).unwrap().compute_point(&text, &gtk::graphene::Point::new(4.0, scroll.vadjustment().value() as f32 + 12.0)).unwrap().y();
            let (_, oy) = text.layout_offsets();
            let (_, at, _) = text.layout().xy_to_index(0, ((y - oy as f32).max(0.0) as i32) * gtk::pango::SCALE);
            text.text()[at as usize..].chars().take(40).collect::<String>()
        };
        for (b, c, v, part) in [("Rom", 8, 0, "Verses 1-9"), ("John", 3, 24, "Verses 22-36"), ("Rom", 8, 28, "Verses 28-31"), ("Num", 21, 8, "Verses 4-9")] {
            w.ctx.move_to(&Ref::new(b, c, v));
            wait(1500);
            assert!(!said.is_mapped(), "{b} {c}:{v} has its part");
            let seen = top();
            assert!(seen.contains(part) || text.text().find(part).is_some_and(|i| i < 200) && scroll.vadjustment().value() < 1.0, "{b} {c}:{v}: {seen:?} at {} of {}: {:.300}", scroll.vadjustment().value(), scroll.vadjustment().upper(), text.text());
        }
        w.end();
    });
}

/// noob: "love is patient" isn't in the King James's words, and the World
/// English Bible beside it has it. loves it: a word in quotes is that word.
#[test]
fn a_search_says_which_bible_has_your_words() {
    gtk_test(|| {
        let Some(w) = Walk::start("elsewhere", 1280) else { return };
        w.search("love is patient");
        w.until(|w| label_texts(&w.page()).iter().any(|t| t.starts_with("Found in the")));
        w.look("found in another Bible");
        let b = crate::testutil::buttons(&w.page()).into_iter().find(|b| b.is_mapped() && label_texts(b.upcast_ref()).iter().any(|t| t.starts_with("Found in the World English Bible:"))).expect("the WEB has it");
        b.emit_clicked();
        w.until(|w| !has_text(&w.page(), "Searching…"));
        wait(200);
        w.result("1 Corinthians 13:4");
        assert_eq!(w.header(), ["1 Corinthians 13", "v. 4", "WEB"]);
        w.ctx.go("search");
        w.search("\"light\"");
        let said = label_texts(&w.page()).join("|");
        assert!(!said.contains("word for word") && !said.contains("“\""), "{said:.300}");
        let rows: Vec<String> = descendants(&w.page()).into_iter().filter_map(|x| x.downcast::<adw::ActionRow>().ok()).filter(|r| r.has_css_class("search-hit")).filter_map(|r| r.subtitle()).map(|t| t.to_lowercase()).collect();
        assert!(rows.len() > 100 && rows.iter().all(|t| t.replace("<span background=", " ").split(|c: char| !c.is_alphabetic()).any(|x| x == "light")), "{} rows", rows.len());
        w.end();
    });
}

/// middle: a chip cut down to its last letter. The chips that show are whole.
#[test]
fn the_trails_chips_are_whole() {
    gtk_test(|| {
        let Some(w) = Walk::start("chips", 1280) else { return };
        w.side("Bible");
        for (b, c, v) in [("1Thess", 5, 16), ("2Thess", 2, 13), ("1Cor", 13, 4), ("Song", 8, 6), ("2Chr", 30, 9)] {
            w.ctx.move_to(&Ref::new(b, c, v));
            wait(250);
            w.look(&format!("at {b}"));
            assert!(w.trail().last().is_some_and(|t| t.contains(&format!("{c}:{v}"))), "{:?}", w.trail());
        }
        let strip = find_named(&w.page(), "trail-strip").and_downcast::<gtk::ScrolledWindow>().unwrap().hadjustment();
        assert!(strip.upper() <= strip.page_size() + 1.0, "{} in {}", strip.upper(), strip.page_size());
        assert!(find_named(&w.page(), "trail-more").is_some(), "the others are under “more”");
        w.end();
    });
}

/// The owner, on the six drawings: one page of help for all of them, and no
/// way to the page that shows them but the dropdown.
#[test]
fn each_drawing_says_what_it_is_and_leads_back_to_connections() {
    gtk_test(|| {
        let Some(w) = Walk::start("drawings", 1280) else { return };
        w.ctx.move_to(&Ref::new("John", 3, 16));
        let named = |n: &str| find_named(&w.page(), n).filter(|x| x.is_mapped());
        for d in crate::connections::ALL {
            w.side("Connections");
            wait(200);
            named(&format!("drawing-{}", d.id)).and_downcast::<gtk::Button>().unwrap_or_else(|| panic!("no card for {}", d.id)).emit_clicked();
            wait(500);
            let g = crate::drawing_panel::guide(d.id).unwrap();
            // (the first has every link to place, on a machine busy with others)
            w.until(|_| named("drawing-says").is_some_and(|l| l.downcast::<gtk::Label>().is_ok_and(|l| l.text() == g.says)) && named("zoom-buttons").is_some() == g.acts.iter().any(|a| a.0 == "Scroll"));
            w.look(d.id);
            let says = named("drawing-says").and_downcast::<gtk::Label>().unwrap_or_else(|| panic!("{}: its panel isn't open", d.id));
            assert_eq!(says.text(), g.says);
            let scrolls = g.acts.iter().any(|a| a.0 == "Scroll");
            assert_eq!(named("zoom-buttons").is_some(), scrolls, "{}: the zoom is there only where it does something", d.id);
            named("to-connections").and_downcast::<gtk::Button>().expect("the way back").emit_clicked();
            wait(200);
            assert!(named("drawing-rainbow").is_some(), "{}: back to them all", d.id);
        }
        w.end();
    });
}

/// The owner's wife: "it's a lot that you can get lost exploring". Every page
/// has one button back to the chapter, as it was left.
#[test]
fn every_page_has_a_way_back_to_the_chapter() {
    gtk_test(|| {
        let Some(w) = Walk::start("wayback", 1280) else { return };
        w.ctx.move_to(&Ref::new("John", 3, 16));
        wait(300);
        for page in ["Reading room", "Reading plans", "Timeline", "Map", "Connections", "Search", "Studies", "Notes and highlights", "Bookmarks", "Downloads"] {
            w.side(page);
            wait(200);
            w.look(page);
            let back = descendants(&w.page()).into_iter().filter_map(|x| x.downcast::<gtk::Button>().ok()).find(|b| b.is_mapped() && b.tooltip_text().is_some_and(|t| t == "Back to John 3" || t == "Back to the Bible"));
            back.unwrap_or_else(|| panic!("no way back from {page}")).emit_clicked();
            wait(200);
            assert_eq!(w.header()[..2], ["John 3".to_string(), "v. 16".to_string()], "back from {page}");
        }
        w.end();
    });
}

/// can't see: Return on a cross-reference did nothing, and a search result
/// opened with the keyboard left it behind on the sidebar's button.
#[test]
fn the_keyboard_follows_a_link_and_a_result_to_the_verse() {
    gtk_test(|| {
        let Some(w) = Walk::start("keys", 1280) else { return };
        w.ctx.move_to(&Ref::new("John", 3, 16));
        wait(400);
        let list = find_named(&w.page(), "xref-list").and_downcast::<gtk::ListBox>().expect("the links");
        if !list.is_mapped() {
            descendants(&w.page()).into_iter().filter_map(|x| x.downcast::<gtk::ToggleButton>().ok()).find(|b| b.is_mapped() && b.tooltip_text().is_some_and(|t| t.starts_with("Cross-references"))).expect("its button").set_active(true);
            wait(400);
        }
        let row = list.row_at_index(0).expect("a link");
        let to = row.widget_name().to_string();
        row.grab_focus();
        list.emit_by_name::<()>("activate-cursor-row", &[]);
        // those verses first, on a card; Return on its button goes to them
        find_named(&w.root(), "peek-open").and_downcast::<gtk::Button>().expect("the card").emit_clicked();
        wait(500);
        let at = |w: &Walk| gtk::prelude::GtkWindowExt::focus(&w.win).map(|f| (f.has_css_class("verse-row"), f.widget_name().to_string()));
        let r = bible_core::refs::parse_osis(&to).unwrap();
        assert_eq!(w.header()[..2], [Ref::new(&r.book, r.chapter, 0).to_string(), format!("v. {}", r.verse)]);
        w.until(|w| at(w) == Some((true, r.verse.to_string())));
        w.search("still waters");
        w.result("Psalms 23:2");
        w.until(|w| at(w) == Some((true, "2".to_string())));
        w.end();
    });
}

/// The lenses, one after another as a study goes: a word and how it's
/// translated, the church fathers beside the text, and a journey joined up.
#[test]
fn a_word_the_fathers_and_a_journey() {
    gtk_test(|| {
        let Some(w) = Walk::start("lenses", 1280) else { return };
        w.ctx.move_to(&Ref::new("Acts", 13, 4));
        wait(400);
        // the fathers: offered for this book, or what they said on the verse
        let toggles: Vec<gtk::ToggleButton> = descendants(&w.page()).into_iter().filter_map(|x| x.downcast::<gtk::ToggleButton>().ok()).filter(|b| b.is_mapped()).collect();
        let switch = |what: &str| toggles.iter().find(|b| b.tooltip_text().is_some_and(|t| t.starts_with(what))).unwrap_or_else(|| panic!("no {what} switch")).clone();
        switch("What the fathers said").set_active(true);
        w.until(|w| find_named(&w.page(), "fathers-panel").is_some_and(|p| p.is_mapped() && find_named(&p, "fathers-wait").is_none() && !label_texts(&p).is_empty()));
        w.look("the fathers");
        switch("What the fathers said").set_active(false);
        // the map, and its places in order
        switch("Map").set_active(true);
        wait(400);
        w.look("the map");
        w.press("Open on the Map");
        wait(400);
        w.look("places in order");
        assert!(has_text(&w.page(), "15 places, 18 times named"), "{:?}", label_texts(&w.page()));
        let ticks: Vec<gtk::CheckButton> = descendants(&w.page()).into_iter().filter_map(|x| x.downcast().ok()).collect();
        for i in [0, 2, 3] {
            ticks[i].set_active(true);
        }
        wait(200);
        assert!(has_text(&w.page(), "3 stops joined"));
        w.look("three stops");
        w.press("Previous");
        assert!(has_text(&w.page(), "2. Seleucia"), "{:?}", label_texts(&w.page()));
        w.named("journey-verse").downcast::<gtk::Button>().unwrap().emit_clicked();
        wait(500);
        assert_eq!(w.header()[..2], ["Acts 13", "v. 4"]);
        // back to it: the ticks are as they were
        w.press("Open on the Map");
        assert!(has_text(&w.page(), "3 stops joined"));
        w.press("Back to Acts 13");
        // a word, and every way the King James puts it
        w.ctx.open_word_study("G26");
        w.until(|w| find_named(&w.page(), "word-puts").is_some());
        w.look("how a word is translated");
        assert!(has_text(&w.page(), "charity"));
        w.end();
    });
}

/// noob: "Continue reading" put him at verse 1 of the chapter, not where he'd
/// stopped; and a search result changed his Bible without a word.
#[test]
fn continue_reading_goes_on_where_you_stopped() {
    gtk_test(|| {
        let Some(w) = Walk::start("continue", 1280) else { return };
        w.side("Bible");
        w.wheel_to(0.5);
        let list = descendants(&w.page()).into_iter().find(|x| x.has_css_class("verse-row")).unwrap();
        let scroll = list.ancestor(gtk::ScrolledWindow::static_type()).and_downcast::<gtk::ScrolledWindow>().unwrap();
        let had = scroll.vadjustment().value();
        assert!(had > 300.0);
        w.side("Today");
        let chips = w.ctx.trail.borrow().items().len();
        w.press("Continue reading");
        wait(500);
        assert!((scroll.vadjustment().value() - had).abs() < 40.0, "from {had} to {}", scroll.vadjustment().value());
        assert_eq!(w.ctx.trail.borrow().items().len(), chips, "carrying on isn't a step");
        // and the next day: the verse is remembered with the chapter
        let c = crate::config::Config::load();
        assert_eq!((c.book.as_str(), c.chapter), ("John", 3));
        assert!(c.verse > 5, "{}", c.verse);
        // a verse you picked is the one kept, not the one above it on the page
        w.ctx.move_to(&Ref::new("John", 3, 16));
        wait(800);
        // (it isn't always at the very top: beside the panel, say)
        scroll.vadjustment().set_value(scroll.vadjustment().value() - 130.0);
        wait(100);
        assert_eq!(w.header()[1], "v. 16");
        w.side("Today");
        assert_eq!(crate::config::Config::load().verse, 16);
        w.until(|w| has_text(&w.page(), "John 3:16"));
        w.side("Bible");
        // the Bible changed with a result: said, with the way back
        w.search("love is patient");
        w.until(|w| label_texts(&w.page()).iter().any(|t| t.starts_with("Found in the World English Bible")));
        crate::testutil::buttons(&w.page()).into_iter().find(|b| label_texts(b.upcast_ref()).iter().any(|t| t.starts_with("Found in the World"))).unwrap().emit_clicked();
        w.until(|w| !has_text(&w.page(), "Searching…"));
        wait(200);
        w.result("1 Corinthians 13:4");
        assert_eq!(w.header()[2], "WEB");
        w.until(|w| has_text(&w.root(), "Back to KJV"));
        let back = crate::testutil::button(&w.root(), "Back to KJV").unwrap();
        back.emit_clicked();
        wait(500);
        assert_eq!(w.header()[2], "KJV");
        w.end();
    });
}

/// pastor: at the foot of 1 Corinthians 13 he clicked verse 13, then
/// Commentary, and got verse 11. hates it: a verse looked up with the right
/// button wasn't the one Back returned to.
#[test]
fn the_verse_you_pick_is_the_one_you_get_and_go_back_to() {
    gtk_test(|| {
        let Some(w) = Walk::start("picked", 1280) else { return };
        w.ctx.move_to(&Ref::new("1Cor", 13, 0));
        wait(300);
        let toggle = |what: &str| descendants(&w.page()).into_iter().filter_map(|x| x.downcast::<gtk::ToggleButton>().ok()).find(|b| b.is_mapped() && b.tooltip_text().is_some_and(|t| t.starts_with(what))).unwrap_or_else(|| panic!("no {what}"));
        if toggle("Commentary").is_active() {
            toggle("Commentary").set_active(false);
            wait(600);
        }
        // down to the end, and the wheel turned once more where nothing moves
        w.wheel_to(1.0);
        w.wheel_to(1.0);
        let row = |v: &str| descendants(&w.page()).into_iter().filter_map(|x| x.downcast::<gtk::ListBoxRow>().ok()).find(|r| r.has_css_class("verse-row") && r.widget_name() == v).unwrap();
        let r = row("13");
        r.parent().and_downcast::<gtk::ListBox>().unwrap().emit_by_name::<()>("row-activated", &[&r]);
        wait(300);
        let menu = descendants(&w.root()).into_iter().filter_map(|x| x.downcast::<gtk::Popover>().ok()).find(|p| p.is_mapped()).expect("the verse's menu");
        // over it or under it, never on it
        assert!(menu.pointing_to().1.height() >= r.height() - 1, "{:?} for {}", menu.pointing_to(), r.height());
        button(menu.upcast_ref(), "Commentary").expect("its Commentary button").emit_clicked();
        wait(1500);
        assert_eq!(w.header()[..2], ["1 Corinthians 13", "v. 13"], "still the verse picked");
        // the arrows go from verse to verse, and the panel with them
        let list = row("5").parent().and_downcast::<gtk::ListBox>().unwrap();
        row("5").grab_focus();
        let keys = list.ancestor(gtk::ScrolledWindow::static_type()).unwrap().observe_controllers();
        let down = || {
            for i in 0..keys.n_items() {
                if let Some(k) = keys.item(i).and_downcast::<gtk::EventControllerKey>() {
                    let _: bool = k.emit_by_name("key-pressed", &[&gtk::glib::translate::IntoGlib::into_glib(gtk::gdk::Key::Down), &0u32, &gtk::gdk::ModifierType::empty()]);
                }
            }
            list.emit_by_name::<()>("move-cursor", &[&gtk::MovementStep::DisplayLines, &1i32, &false, &false]);
        };
        down();
        wait(400);
        assert_eq!(w.header()[1], "v. 6", "the verse the arrow came to");
        w.end();
    });
}

/// middle: "for the \\nd LORD your God", in the middle of Scripture.
#[test]
fn no_verse_shows_the_marks_it_was_made_with() {
    gtk_test(|| {
        let Some(w) = Walk::start("marks", 1280) else { return };
        for name in [KJV, WEB] {
            let m = w.ctx.lib().get(name).unwrap();
            for b in m.versification().books.iter() {
                for c in 1..=b.chapters() {
                    for v in 1..=b.verse_count(c) {
                        let t = m.verse_plain(&b.osis, c, v).unwrap_or_default();
                        assert!(!t.contains(['\\', '<', '>', '{', '}']), "{name} {} {c}:{v}: {t}", b.osis);
                    }
                }
            }
        }
        w.end();
    });
}

/// can't see: Back, the next chapter and "go to a passage" each left the
/// keyboard somewhere else, or nowhere, and said nothing.
#[test]
fn wherever_you_go_the_keyboard_is_on_the_text() {
    gtk_test(|| {
        let Some(w) = Walk::start("keyboard", 1280) else { return };
        w.side("Bible");
        let at = |w: &Walk| gtk::prelude::GtkWindowExt::focus(&w.win).map(|f| (f.has_css_class("verse-row"), f.widget_name().to_string()));
        w.ctx.move_to(&Ref::new("Rom", 8, 28));
        w.until(|w| at(w) == Some((true, "28".into()))); // to a passage
        w.ctx.open_ref(&Ref::new("Gen", 50, 20));
        w.until(|w| at(w) == Some((true, "20".into()))); // along a link
        w.ctx.trail_back();
        w.until(|w| at(w) == Some((true, "28".into()))); // and back
        w.press("Next chapter"); // as Alt+Page Down does
        wait(500);
        assert_eq!(w.header()[0], "Romans 9");
        w.until(|w| at(w) == Some((true, "1".into()))); // the next chapter begins at its first verse
        // one stop for each verse
        let row = descendants(&w.page()).into_iter().find(|x| x.has_css_class("verse-row")).unwrap();
        assert!(!descendants(&row).into_iter().any(|x| x.is::<gtk::Label>() && x.is_focusable() && !x.downcast_ref::<gtk::Label>().unwrap().label().contains("<a ")));
        w.end();
    });
}

/// "Can't see": no key reached the side panel. F6 goes round the sidebar,
/// the text and the panel, and Shift+F6 back.
#[test]
fn f6_goes_round_the_sidebar_the_text_and_the_panel() {
    gtk_test(|| {
        let Some(w) = Walk::start("regions", 1280) else { return };
        w.side("Bible");
        w.ctx.move_to(&Ref::new("John", 3, 16));
        wait(400);
        let split = crate::ctx::find_type::<adw::OverlaySplitView>(&w.page()).expect("the panel's split");
        split.set_show_sidebar(true);
        wait(300);
        let panel = split.sidebar().unwrap();
        let at = || {
            let f = gtk::prelude::GtkWindowExt::focus(&w.win).expect("somewhere");
            if f.is_ancestor(w.ctx.sidebar.get().unwrap()) {
                "sidebar"
            } else if f.is_ancestor(&panel) {
                "panel"
            } else if f.widget_name() == "16" {
                "verse"
            } else {
                "elsewhere"
            }
        };
        w.ctx.focus_text();
        let step = |back| {
            crate::window::next_region(&w.ctx, back);
            wait(100);
            at()
        };
        assert_eq!([step(false), step(false), step(false)], ["panel", "sidebar", "verse"]);
        assert_eq!([step(true), step(true), step(true)], ["sidebar", "panel", "verse"]);
        // the panel closed: only the two
        split.set_show_sidebar(false);
        wait(400);
        assert_eq!([step(false), step(false)], ["sidebar", "verse"]);
        w.end();
    });
}

/// The owner: the book list opened at Genesis, whatever he was reading.
#[test]
fn the_book_list_opens_on_your_book() {
    gtk_test(|| {
        let Some(w) = Walk::start("booklist", 1280) else { return };
        w.side("Bible");
        w.ctx.move_to(&Ref::new("Rev", 3, 9));
        wait(400);
        let menu = descendants(&w.page()).into_iter().filter_map(|x| x.downcast::<gtk::MenuButton>().ok()).find(|b| b.is_mapped()).unwrap();
        menu.popup();
        wait(500);
        let pop = menu.popover().unwrap();
        let row = find_named(pop.upcast_ref(), "Rev").and_downcast::<gtk::ListBoxRow>().expect("Revelation");
        assert!(row.is_selected());
        let view = row.ancestor(gtk::ScrolledWindow::static_type()).unwrap();
        let y = row.compute_point(&view, &gtk::graphene::Point::new(0.0, 0.0)).unwrap().y();
        assert!(y >= 0.0 && (y as i32) + row.height() <= view.height(), "in sight: {y} of {}", view.height());
        menu.popdown();
        wait(200);
        w.end();
    });
}

/// "Can't see": Preferences from the main menu, then Escape, and no key did
/// anything any more: the focus had gone back to an entry of the closed menu.
#[test]
fn the_keyboard_works_after_a_dialog_opened_from_the_menu() {
    gtk_test(|| {
        let Some(w) = Walk::start("menu-dialog", 1280) else { return };
        let menu = descendants(&w.root())
            .into_iter()
            .filter_map(|x| x.downcast::<gtk::MenuButton>().ok())
            .find(|b| b.is_primary())
            .expect("the main menu");
        menu.popup();
        wait(300);
        let entry = descendants(menu.popover().unwrap().upcast_ref()).into_iter().find(|x| x.css_name() == "modelbutton" && x.is_mapped()).expect("an entry");
        gtk::prelude::GtkWindowExt::set_focus(&w.win, Some(&entry));
        w.ctx.go("prefs");
        menu.popdown();
        wait(600);
        let dialog = descendants(w.win.upcast_ref()).into_iter().find_map(|x| x.downcast::<adw::PreferencesDialog>().ok()).expect("Preferences");
        dialog.close();
        wait(800);
        let f = gtk::prelude::GtkWindowExt::focus(&w.win);
        assert!(f.as_ref().is_none_or(|f| f.is_mapped()), "the keyboard is on {f:?}, which isn't on screen");
        // and a menu put away with Escape gives the keyboard back to the
        // verse: left on its button, the next space opened it again
        w.side("Bible");
        w.ctx.move_to(&Ref::new("John", 3, 16));
        wait(400);
        w.ctx.focus_text();
        wait(100);
        menu.popup();
        wait(300);
        gtk::prelude::GtkWindowExt::set_focus(&w.win, Some(&entry));
        wait(100);
        menu.child_focus(gtk::DirectionType::TabForward);
        menu.popdown();
        wait(400);
        let f = gtk::prelude::GtkWindowExt::focus(&w.win).map(|f| f.widget_name().to_string());
        assert_eq!(f.as_deref(), Some("16"));
        w.end();
    });
}

/// "Can't see": Alt and a number says where you've gone, and Escape comes out
/// of the side panel.
#[test]
fn alt_number_lands_on_the_page_and_escape_leaves_the_panel() {
    gtk_test(|| {
        let Some(w) = Walk::start("alt-escape", 1280) else { return };
        let at = |w: &Walk| gtk::prelude::GtkWindowExt::focus(&w.win);
        w.side("Bible");
        w.ctx.move_to(&Ref::new("John", 3, 16));
        wait(400);
        crate::window::arrive(&w.ctx);
        wait(200);
        assert_eq!(at(&w).map(|f| f.widget_name().to_string()).as_deref(), Some("16"));
        // (open whatever is installed: with no commentary it starts closed)
        crate::ctx::find_type::<adw::OverlaySplitView>(&w.page()).expect("the panel's split").set_show_sidebar(true);
        wait(300);
        crate::window::next_region(&w.ctx, false);
        wait(100);
        assert!(crate::window::in_panel(&w.ctx), "{:?}", at(&w));
        w.side("Today");
        crate::window::arrive(&w.ctx);
        wait(200);
        assert!(at(&w).is_some_and(|f| f.is::<gtk::ListBoxRow>()), "{:?}", at(&w));
        assert!(!crate::window::in_panel(&w.ctx));
        w.end();
    });
}

/// QA: someone found from Search, Back, and you were in the Bible.
#[test]
fn back_from_a_person_goes_where_you_asked() {
    gtk_test(|| {
        let Some(w) = Walk::start("personback", 1280) else { return };
        w.search("Nicodemus");
        let row = descendants(&w.named("search-people")).into_iter().find_map(|x| x.downcast::<adw::ActionRow>().ok()).expect("who is Nicodemus");
        adw::prelude::ActionRowExt::activate(&row);
        wait(400);
        let showing = |w: &Walk| w.ctx.stack.get().unwrap().visible_child_name().unwrap().to_string();
        assert_eq!(showing(&w), "books");
        w.press("Back");
        assert_eq!(showing(&w), "search", "the search, with its verses");
        // come to by the sidebar, Back stays among the people
        w.ctx.open_character(5);
        w.side("Today");
        w.side("Reading room");
        assert_eq!(showing(&w), "books");
        if descendants(&w.page()).iter().any(|x| x.is_mapped() && x.widget_name() == "character-back") {
            w.named("character-back").downcast::<gtk::Button>().unwrap().emit_clicked();
            wait(300);
            assert_eq!(showing(&w), "books");
        }
        w.end();
    });
}

/// Dev: "divorse" found nothing, and said to look in other Bibles.
#[test]
fn a_slip_of_the_spelling_is_offered_the_word() {
    gtk_test(|| {
        let Some(w) = Walk::start("spelling", 1280) else { return };
        w.search("divorsement");
        w.until(|w| find_named(&w.page(), "search-meant").is_some());
        let b = find_named(&w.page(), "search-meant").and_downcast::<gtk::Button>().unwrap();
        assert_eq!(b.label().unwrap(), "Did you mean “divorcement”?");
        w.look("did you mean");
        b.emit_clicked();
        w.until(|w| !has_text(&w.page(), "Searching…"));
        wait(300);
        assert!(find_named(&w.page(), "search-meant").is_none_or(|b| !b.is_mapped()), "asked once");
        w.result("Deuteronomy 24:1");
        w.end();
    });
}

/// Nikos: "Sirach 2" typed in Search opened in a Bible without it, with the
/// last search still written underneath.
#[test]
fn a_place_typed_in_search_opens_in_a_bible_that_has_it() {
    gtk_test(|| {
        let Some(w) = Walk::start("placetyped", 1280) else { return };
        let has = |n: &str| w.ctx.lib().get(n).is_some_and(|m| m.books().iter().any(|b| b == "Sir"));
        let Some(with) = w.ctx.lib().modules.iter().map(|m| m.name.clone()).find(|n| has(n)) else { return w.end() };
        w.search("shepherd");
        w.search("Sirach 2");
        w.until(|w| w.header().first().is_some_and(|h| h.starts_with("Sirach")));
        assert!(descendants(&w.page()).iter().any(|x| x.has_css_class("verse-row") && x.is_mapped()), "its text is there: {with} has it");
        w.ctx.go("search");
        wait(300);
        let said = label_texts(&w.page()).join("|");
        assert!(!said.contains("shepherd") && said.contains("Sirach 2"), "{said:.300}");
        w.end();
    });
}

/// Amara: Tab on a verse did nothing, however often, and nothing was said.
/// It goes on from the text to what comes after it, and Shift+Tab before it.
#[test]
fn tab_leaves_the_text() {
    gtk_test(|| {
        let Some(w) = Walk::start("tab", 1280) else { return };
        w.side("Bible");
        w.ctx.move_to(&Ref::new("John", 3, 2));
        wait(400);
        w.ctx.focus_text();
        wait(100);
        let text = {
            let f = gtk::prelude::GtkWindowExt::focus(&w.win).unwrap();
            assert_eq!(f.widget_name(), "2");
            f.parent().unwrap()
        };
        let on_text = || gtk::prelude::GtkWindowExt::focus(&w.win).is_some_and(|f| f.is_ancestor(&text));
        // from the sidebar, back to the verse the arrows had reached
        w.ctx.move_to(&Ref::new("John", 3, 0));
        wait(1500);
        w.ctx.focus_text();
        let two = descendants(&text).into_iter().find(|x| x.widget_name() == "3" && x.is::<gtk::ListBoxRow>()).expect("verse 3");
        two.grab_focus();
        crate::window::next_region(&w.ctx, true);
        wait(100);
        assert!(!on_text());
        crate::window::next_region(&w.ctx, false);
        wait(100);
        assert_eq!(gtk::prelude::GtkWindowExt::focus(&w.win).unwrap().widget_name(), "3");
        // on through what's after the text, round the window, back to it
        for d in [gtk::DirectionType::TabForward, gtk::DirectionType::TabBackward] {
            w.ctx.focus_text();
            wait(100);
            assert!(on_text());
            let mut n = 0;
            while on_text() && n < 60 {
                w.win.emit_by_name::<()>("move-focus", &[&d]);
                wait(30);
                n += 1;
            }
            assert!(!on_text(), "{d:?}: still in the text after {n}");
        }
        w.end();
    });
}

/// The owner, 1 January 2027: a verse pressed in the commentary or the
/// cross-references opens just those verses, with a button for the chapter.
#[test]
fn a_verse_pressed_opens_just_those_verses() {
    gtk_test(|| {
        let Some(w) = Walk::start("peek", 1280) else { return };
        w.side("Bible");
        w.ctx.move_to(&Ref::new("John", 3, 16));
        wait(1200);
        let com = descendants(&w.page()).into_iter().filter(|x| x.has_css_class("commentary") && x.is_mapped()).find_map(|x| x.downcast::<gtk::Label>().ok()).expect("the commentary");
        assert!(com.emit_by_name::<bool>("activate-link", &[&"bible://Jer.33.25-26"]));
        // (looked at once it's up: with no window manager here, GTK puts a
        // menu away again a moment later)
        let card = find_named(com.upcast_ref(), "peek").unwrap_or_else(|| panic!("no card: {:?}", label_texts(&w.page()).into_iter().take(40).collect::<Vec<_>>()));
        assert!(card.is_mapped() && has_text(&card, "Jeremiah 33:25-26") || has_text(&card, "Jeremiah 33:25–26"), "{:?}", label_texts(&card));
        let text = find_named(&card, "peek-text").and_downcast::<gtk::Label>().unwrap().text();
        assert_eq!(text.lines().count(), 2, "those two verses and no more: {text}");
        assert_eq!(w.ctx.config.borrow().book, "John", "the page behind is where it was");
        w.look("the card");
        find_named(&card, "peek-open").and_downcast::<gtk::Button>().unwrap().emit_clicked();
        wait(900);
        assert!(has_text(&w.page(), "Jeremiah 33"), "the chapter, asked for");
        // and the end of a chapter: the one before, the top, the one after
        for (name, at) in [("chapter-on", "Jeremiah 34"), ("chapter-back", "Jeremiah 33"), ("chapter-back", "Jeremiah 32")] {
            w.named(name).downcast::<gtk::Button>().unwrap().emit_clicked();
            wait(900);
            assert!(has_text(&w.page(), at), "{at}");
        }
        let scroll = w.named("chapter-ends").ancestor(gtk::ScrolledWindow::static_type()).and_downcast::<gtk::ScrolledWindow>().unwrap();
        scroll.vadjustment().set_value(scroll.vadjustment().upper());
        wait(200);
        w.named("chapter-top").downcast::<gtk::Button>().unwrap().emit_clicked();
        wait(300);
        assert!(scroll.vadjustment().value() < 40.0, "{}", scroll.vadjustment().value());
        w.end();
    });
}

/// The owner's wife, 1 January 2027: verses named in Easton's dictionary
/// couldn't be pressed, "and not just that one". On every page, and on the
/// pages of people everyone knows, with everything unfolded.
#[test]
fn every_verse_named_can_be_pressed() {
    gtk_test(|| {
        let Some(w) = Walk::start("deadverses", 1280) else { return };
        let mut dead = vec![];
        let mut look = |at: &str| dead.extend(crate::testutil::dead_verses(&w.page()).into_iter().map(|d| format!("{at}: {d}")));
        for id in crate::window::sidebar_ids(&w.ctx) {
            w.ctx.go(id);
            wait(500);
            look(id);
        }
        for who in ["Adam@Gen.2.19", "Moses@Exo.2.10", "David@Rut.4.17", "Mary@Mat.1.16", "Jesus@Isa.7.14", "Paul@Act.7.58"] {
            let i = bible_core::people::people().find(who).unwrap();
            w.ctx.open_character(i);
            wait(400);
            for e in descendants(&w.page()).into_iter().filter(|x| x.widget_name().starts_with("fold-") && x.is_mapped()) {
                let shut = find_named(&w.page(), "character-easton").is_some_and(|l| !l.is_mapped());
                if e.widget_name() == "fold-easton" && shut {
                    e.downcast::<gtk::Button>().unwrap().emit_clicked();
                }
            }
            wait(400);
            look(who);
        }
        dead.sort();
        dead.dedup();
        assert!(dead.is_empty(), "{dead:#?}");
        w.end();
    });
}

/// Ruben, 0.26: Tab went through a chapter verse by verse. It goes past the
/// chapter; a verse's footnotes are still reached from the verse.
#[test]
fn tab_goes_past_the_chapter() {
    gtk_test(|| {
        let Some(w) = Walk::start("tabpast", 1280) else { return };
        w.side("Bible");
        w.ctx.move_to(&Ref::new("John", 3, 16));
        wait(1500);
        for d in [gtk::DirectionType::TabForward, gtk::DirectionType::TabBackward] {
            let key = if d == gtk::DirectionType::TabForward { gtk::gdk::Key::Tab } else { gtk::gdk::Key::ISO_Left_Tab };
            w.ctx.focus_text();
            wait(100);
            let was = gtk::prelude::GtkWindowExt::focus(&w.win).expect("on a verse");
            let list = was.parent().unwrap();
            let verse = was.widget_name();
            assert!(verse.parse::<u16>().is_ok(), "{verse}");
            for _ in 0..8 {
                let heard = list.ancestor(gtk::ScrolledWindow::static_type()).unwrap().observe_controllers().iter::<gtk::glib::Object>().flatten().filter_map(|c| c.downcast::<gtk::EventControllerKey>().ok()).any(|k| k.emit_by_name::<bool>("key-pressed", &[&gtk::glib::translate::IntoGlib::into_glib(key), &0u32, &gtk::gdk::ModifierType::empty()]));
                assert!(heard, "Tab is the reader's to answer while in the text");
                wait(30);
                let on = gtk::prelude::GtkWindowExt::focus(&w.win).expect("somewhere");
                let row = on.ancestor(gtk::ListBoxRow::static_type()).unwrap_or(on.clone());
                if row.widget_name().parse::<u16>().is_err() {
                    break;
                }
                assert_eq!(row.widget_name(), verse, "never another verse");
            }
            let on = gtk::prelude::GtkWindowExt::focus(&w.win).unwrap();
            assert!(on.widget_name().parse::<u16>().is_err(), "still in the chapter: {}", on.widget_name());
        }
        w.end();
    });
}

/// The same in the side panel, with everything in it open, and on the pages
/// people read and look things up on.
#[test]
fn tab_is_never_stuck() {
    gtk_test(|| {
        let Some(w) = Walk::start("tabs", 1280) else { return };
        w.side("Bible");
        w.ctx.move_to(&Ref::new("John", 3, 16));
        wait(1500);
        for b in descendants(&w.page()).into_iter().filter_map(|x| x.downcast::<gtk::ToggleButton>().ok()).filter(|b| b.is_mapped() && b.tooltip_text().is_some_and(|t| ["Commentary", "Notes", "Cross-references", "Map"].iter().any(|n| t.starts_with(n)))) {
            b.set_active(true);
        }
        wait(800);
        let mut stuck = vec![];
        for id in ["bible", "today", "search", "books", "notes"] {
            w.ctx.go(id);
            wait(400);
            let start = if id == "bible" {
                crate::ctx::find_type::<adw::OverlaySplitView>(&w.page()).and_then(|s| s.sidebar()).unwrap()
            } else {
                w.page()
            };
            start.child_focus(gtk::DirectionType::TabForward);
            for n in 0..40 {
                let was = gtk::prelude::GtkWindowExt::focus(&w.win);
                w.win.emit_by_name::<()>("move-focus", &[&gtk::DirectionType::TabForward]);
                pump();
                let now = gtk::prelude::GtkWindowExt::focus(&w.win);
                if was == now {
                    stuck.push(format!("{id} after {n}: {:?} {:?}", now.as_ref().map(|f| (f.type_(), f.widget_name(), f.tooltip_text())), now.map(|f| label_texts(&f).into_iter().take(2).collect::<Vec<_>>())));
                    break;
                }
            }
        }
        assert!(stuck.is_empty(), "{stuck:#?}");
        w.end();
    });
}

/// GitHub's slower machine: F6 while a chapter was still coming in, and the
/// page took the keyboard back.
#[test]
fn f6_while_a_chapter_opens_stays_where_it_went() {
    gtk_test(|| {
        let Some(w) = Walk::start("f6early", 1280) else { return };
        w.side("Bible");
        w.ctx.move_to(&Ref::new("John", 3, 16));
        wait(1500);
        w.ctx.focus_text();
        w.ctx.move_to(&Ref::new("Rom", 8, 1));
        crate::window::next_region(&w.ctx, true);
        wait(1500);
        let f = gtk::prelude::GtkWindowExt::focus(&w.win).unwrap();
        assert!(f.is_ancestor(w.ctx.sidebar.get().unwrap()), "back in the text: {}", f.widget_name());
        w.end();
    });
}

/// A psalm's title is part of it, and "Song of degrees" found nothing.
#[test]
fn a_psalm_is_found_by_its_title() {
    gtk_test(|| {
        let Some(w) = Walk::start("psalmtitle", 1280) else { return };
        let m = w.ctx.lib().get(KJV).unwrap();
        let hits = m.search("song of degrees", 100, |_| {});
        assert_eq!(hits.len(), 15, "Psalms 120 to 134");
        assert!(hits.iter().all(|(r, t)| r.book == "Ps" && r.verse == 1 && t.contains("Song of degrees")));
        assert!(hits[0].1.contains("In my distress"), "with its verse: {}", hits[0].1);
        w.search("song of degrees");
        w.result("Psalms 121:1");
        assert_eq!(w.header()[0], "Psalms 121");
        w.end();
    });
}

/// By keyboard, every note in the list is reached.
#[test]
fn tab_reaches_every_note() {
    gtk_test(|| {
        let Some(w) = Walk::start("notestab", 1280) else { return };
        for c in 1..=5 {
            w.ctx.notes().update("John", c, |n| { n.notes.insert(1, format!("note {c}")); }).unwrap();
        }
        w.ctx.go("notes");
        wait(500);
        let list = descendants(&w.page()).into_iter().filter_map(|x| x.downcast::<gtk::ListBox>().ok()).find(|l| l.has_css_class("navigation-sidebar")).unwrap();
        list.row_at_index(0).unwrap().grab_focus();
        let mut seen = vec![];
        while let Some(r) = gtk::prelude::GtkWindowExt::focus(&w.win).and_then(|f| f.downcast::<gtk::ListBoxRow>().ok()).filter(|r| r.is_ancestor(&list) && seen.len() < 9) {
            seen.push(r.index());
            w.win.emit_by_name::<()>("move-focus", &[&gtk::DirectionType::TabForward]);
            wait(50);
        }
        assert_eq!(seen, [0, 1, 2, 3, 4]);
        w.end();
    });
}

/// The page behind is taller than the window: the bar at the bottom, and
/// Find in it, were off the window's edge.
#[test]
fn the_bar_stays_in_a_small_window() {
    gtk_test(|| {
        let Some(w) = Walk::start("small", 700) else { return };
        let stack = w.ctx.stack.get().unwrap().clone();
        let pages: Vec<String> = stack.pages().iter::<gtk::StackPage>().flatten().filter_map(|p| p.name().map(|n| n.to_string())).collect();
        for page in pages.iter().filter(|p| !["prefs", "about"].contains(&p.as_str())) {
            w.ctx.go(page);
            wait(200);
            let (least, now) = (w.page().measure(gtk::Orientation::Vertical, 700).0, stack.measure(gtk::Orientation::Vertical, 700).0);
            assert!(least <= 520, "{page} can't be lower than {least}");
            assert!(now <= 520, "on {page}, the page behind it holds the window at {now}");
        }
        w.ctx.go("bible");
        wait(200);
        w.end();
    });
}

/// The first golden pictures: the desktop goes dark in the evening, and the
/// words of Christ keep the day's red, too dark to read on it.
#[test]
fn the_words_of_christ_are_lighter_once_its_dark() {
    gtk_test(|| {
        let Some(w) = Walk::start("evening", 1280) else { return };
        let style = adw::StyleManager::default();
        style.set_color_scheme(adw::ColorScheme::ForceLight);
        w.side("Bible");
        w.ctx.move_to(&Ref::new("John", 3, 16));
        wait(500);
        let red = |w: &Walk| descendants(&w.page()).into_iter().filter(|l| l.has_css_class("scripture")).filter_map(|l| l.downcast::<gtk::Label>().ok()).map(|l| l.label().to_string()).collect::<String>();
        assert!(red(&w).contains("#c01c28"), "the test's Bible marks his words");
        style.set_color_scheme(adw::ColorScheme::ForceDark);
        wait(500);
        assert!(red(&w).contains("#f08a7e") && !red(&w).contains("#c01c28"), "the day's red by night");
        style.set_color_scheme(adw::ColorScheme::Default);
        w.end();
    });
}

/// The owner: "all the buttons moved to the bottom … it should stick to the
/// top like before".
#[test]
fn the_tabs_of_preferences_stay_at_the_top() {
    gtk_test(|| {
        for width in [1280, 1000, 700] {
            let Some(w) = Walk::start(&format!("prefs-top{width}"), width) else { return };
            w.ctx.go("prefs");
            wait(700);
            let d = descendants(w.win.upcast_ref()).into_iter().find_map(|x| x.downcast::<adw::PreferencesDialog>().ok()).expect("Preferences");
            let tabs: Vec<_> = descendants(d.upcast_ref()).into_iter().filter(|x| x.is_mapped() && x.type_().name() == "AdwViewSwitcherButton").collect();
            assert_eq!(tabs.len(), 7, "{width}: each once");
            let (dw, mut end) = (d.child().unwrap(), 0.0);
            for t in &tabs {
                let b = t.compute_bounds(&dw).unwrap();
                assert!(b.y() < 60.0 && b.x() >= end - 1.0 && b.x() + b.width() <= dw.width() as f32, "{width}: a tab at {},{} {}×{}", b.x(), b.y(), b.width(), b.height());
                end = b.x() + b.width();
                for l in descendants(t).into_iter().filter(|l| l.is_mapped()).filter_map(|l| l.downcast::<gtk::Label>().ok()) {
                    assert!(!l.layout().is_ellipsized(), "{width}: “{}” is cut", l.text());
                }
            }
            d.close();
            wait(500);
            w.end();
        }
    });
}

/// The owner: "easy bible should also have a selector no?" and "clicking the
/// pet should open it in the children's bible, not the normal bible".
#[test]
fn the_little_friend_opens_the_childrens_bible_which_has_its_selector() {
    gtk_test(|| {
        let Some(w) = Walk::start("kids", 1280) else { return };
        crate::children::EASY_IN_TESTS.with(|e| e.set(WEB));
        let raven = Ref::new("1Kgs", 17, 6);
        // without the children's pages, it's the reader
        w.ctx.open_for_kids(&raven);
        wait(300);
        assert_eq!(w.ctx.stack.get().unwrap().visible_child_name().as_deref(), Some("bible"));
        w.ctx.config.borrow_mut().children = true;
        w.ctx.children_changed();
        w.ctx.go("today");
        w.ctx.open_for_kids(&raven);
        wait(900);
        w.look("the raven's verse");
        assert_eq!(w.ctx.stack.get().unwrap().visible_child_name().as_deref(), Some("children"));
        let v = w.named("kid-v-6");
        assert!(v.has_css_class("kid-now"), "its verse is marked");
        let y = v.compute_bounds(&w.root()).unwrap().y();
        assert!(y > 40.0 && y < 700.0, "and in sight: {y}");
        // the selector's at the top, says where you are, and goes elsewhere
        let pick = w.named("kid-pick").downcast::<gtk::MenuButton>().unwrap();
        assert!(pick.is_mapped() && pick.compute_bounds(&w.root()).unwrap().y() < 50.0);
        assert_eq!(pick.label().as_deref(), Some("1 Kings 17"));
        pick.popup();
        wait(300);
        let menu: gtk::Widget = pick.popover().unwrap().upcast();
        button(&menu, "Jonah").expect("Jonah").emit_clicked();
        wait(200);
        descendants(&menu).into_iter().filter(|x| x.is_mapped()).filter_map(|x| x.downcast::<gtk::Button>().ok()).find(|b| b.label().as_deref() == Some("2")).expect("its chapters").emit_clicked();
        wait(500);
        let pick = w.named("kid-pick").downcast::<gtk::MenuButton>().unwrap();
        assert_eq!(pick.label().as_deref(), Some("Jonah 2"));
        w.look("Jonah 2");
        // back at the stories, their name is there again
        w.named("kid-stories").downcast::<gtk::ToggleButton>().unwrap().set_active(true);
        wait(300);
        assert!(!pick.is_mapped());
        crate::children::EASY_IN_TESTS.with(|e| e.set(""));
        w.end();
    });
}

/// A window between the narrow layout and the whole: no page is wider than
/// it (Today's right edge, with the window's buttons, was cut off at 1000).
#[test]
fn no_page_is_wider_than_its_window() {
    gtk_test(|| {
        for width in [1000, 900] {
            let Some(w) = Walk::start(&format!("wide{width}"), width) else { return };
            let stack = w.ctx.stack.get().unwrap().clone();
            let mut bad = vec![];
            for p in stack.pages().iter::<gtk::StackPage>().flatten().filter_map(|p| p.name()).filter(|p| p != "prefs" && p != "about") {
                w.ctx.go(&p);
                wait(400);
                let (whole, all) = (w.win.content().unwrap(), w.win.width());
                if whole.width() > all {
                    bad.push(format!("{p}: {} in {all}, itself {}", whole.width(), w.page().measure(gtk::Orientation::Horizontal, -1).0));
                }
            }
            assert!(bad.is_empty(), "{width}: {bad:#?}");
            w.end();
        }
    });
}

/// A simulated user who can't see: Home and End landed on the heading and
/// the button under the chapter, and said nothing. And Tab in a verse with
/// footnotes said the whole verse again.
#[test]
fn home_and_end_are_the_first_verse_and_the_last() {
    gtk_test(|| {
        let Some(w) = Walk::start("homeend", 1280) else { return };
        w.ctx.move_to(&Ref::new("John", 3, 16));
        wait(1200);
        w.ctx.focus_text();
        wait(100);
        let at = || gtk::prelude::GtkWindowExt::focus(&w.win).map(|f| f.widget_name().to_string()).unwrap_or_default();
        for (key, verse) in [(gtk::gdk::Key::End, "36"), (gtk::gdk::Key::Home, "1"), (gtk::gdk::Key::End, "36")] {
            press_key(&w, key);
            wait(400);
            assert_eq!(at(), verse, "{key:?}");
        }
        w.end();
    });
}

/// The same user: Listen from the keyboard left her on a button that said
/// nothing, with the player open under the text.
#[test]
fn listen_from_the_keyboard_goes_to_play() {
    gtk_test(|| {
        let Some(w) = Walk::start("listenkey", 1280) else { return };
        w.ctx.move_to(&Ref::new("John", 3, 16));
        wait(800);
        let listen = descendants(&w.page()).into_iter().filter_map(|x| x.downcast::<gtk::ToggleButton>().ok()).find(|b| b.icon_name().as_deref() == Some("audio-headphones-symbolic")).expect("Listen");
        listen.grab_focus();
        listen.set_active(true);
        wait(700);
        // (Play, or without a voice, as on GitHub, whatever the player has)
        let f = gtk::prelude::GtkWindowExt::focus(&w.win).expect("somewhere");
        let play = f.downcast_ref::<gtk::Button>().is_some_and(|b| b.icon_name().as_deref() == Some("media-playback-start-symbolic"));
        let player = std::iter::successors(listen.root().and_then(|r| find_named(r.upcast_ref(), "media-player")), |_| None).next();
        assert!(play || player.is_some_and(|p| f.is_ancestor(&p)), "{f:?}");
        w.end();
    });
}

/// A simulated catechist typed "Mt 5" in Search, and was told of no verse.
#[test]
fn a_chapter_by_its_short_name_opens_from_search() {
    gtk_test(|| {
        let Some(w) = Walk::start("mt5", 1280) else { return };
        w.search("Mt 5");
        wait(900);
        let c = w.ctx.config.borrow();
        assert_eq!((c.book.as_str(), c.chapter), ("Matt", 5));
        drop(c);
        w.end();
    });
}

/// A key given to whatever listens for keys round the one with the keyboard.
fn press_key(w: &Walk, key: gtk::gdk::Key) {
    let mut at = gtk::prelude::GtkWindowExt::focus(&w.win);
    while let Some(x) = at {
        for c in x.observe_controllers().iter::<gtk::glib::Object>().flatten() {
            if let Some(k) = c.downcast_ref::<gtk::EventControllerKey>() {
                if k.emit_by_name("key-pressed", &[&gtk::glib::translate::IntoGlib::into_glib(key), &0u32, &gtk::gdk::ModifierType::empty()]) {
                    return;
                }
            }
        }
        at = x.parent();
    }
}

/// The plus: a note on more verses, moved by its steppers, its line's ends and
/// Whole Chapter, and read beside each of its verses.
#[test]
fn a_note_on_more_than_a_verse_from_the_plus_to_the_file() {
    use bible_core::notes::About;
    gtk_test(|| {
        let Some(w) = Walk::start("passagenote", 1280) else { return };
        w.ctx.open_with.set(Some("notes"));
        w.ctx.open_ref(&Ref::new("John", 3, 16));
        wait(500);
        let click = |n: &str| {
            descendants(&w.page()).into_iter().filter(|x| x.widget_name() == n && x.is_mapped()).find_map(|x| x.downcast::<gtk::Button>().ok()).unwrap_or_else(|| panic!("no “{n}”")).emit_clicked();
            wait(300);
        };
        let plus = |n: &str| {
            let b = descendants(&w.page()).into_iter().filter(|x| x.widget_name() == "note-plus" && x.is_mapped()).find_map(|x| x.downcast::<gtk::MenuButton>().ok()).unwrap();
            b.popup();
            wait(200);
            click(n);
        };
        let editor = || descendants(&w.page()).into_iter().find(|x| x.has_css_class("note-editor")).and_downcast::<gtk::TextView>().unwrap();
        let marked = |class: &str| -> Vec<String> { descendants(&w.page()).into_iter().filter(|x| x.has_css_class(class) && x.has_css_class("verse-row")).map(|x| x.widget_name().to_string()).collect() };
        plus("new-on-verses");
        w.look("a new note on more verses");
        assert_eq!(marked("noted-now"), ["16", "17"]);
        editor().buffer().set_text("the gift, and why");
        wait(1000);
        let of = |a, b| w.ctx.notes().load("John", 3).of(About::Verses(a, b)).iter().map(|t| t.to_string()).collect::<Vec<_>>();
        assert_eq!(of(16, 17), ["the gift, and why"]);
        w.press("To: a verse later");
        assert_eq!((of(16, 17).len(), of(16, 18).len()), (0, 1), "moved, not copied");
        // its lower end dragged two verses down, and its upper end one up
        let list = descendants(&w.page()).into_iter().find(|x| x.has_css_class("verse-row")).and_then(|r| r.parent()).unwrap();
        let ctls = list.observe_controllers();
        let drag = (0..ctls.n_items()).filter_map(|i| ctls.item(i).and_downcast::<gtk::GestureDrag>()).find(|g| g.name().as_deref() == Some("note-ends")).unwrap();
        let row = |v: &str| descendants(&list).into_iter().find(|x| x.widget_name() == v && x.has_css_class("verse-row")).unwrap().compute_bounds(&list).unwrap();
        let pull = |from: f32, to: f32| {
            drag.emit_by_name::<()>("drag-begin", &[&5f64, &(from as f64)]);
            drag.emit_by_name::<()>("drag-update", &[&0f64, &((to - from) as f64)]);
            drag.emit_by_name::<()>("drag-end", &[&0f64, &((to - from) as f64)]);
            wait(300);
        };
        pull(row("18").y() + row("18").height() - 4.0, row("20").y() + 10.0);
        assert_eq!(of(16, 20), ["the gift, and why"]);
        pull(row("16").y() + 4.0, row("15").y() + 10.0);
        assert_eq!(of(15, 20).len(), 1);
        assert_eq!((marked("noted-from"), marked("noted-to")), (vec!["15".to_string()], vec!["20".to_string()]));
        // a press elsewhere moves nothing
        pull(row("17").y() + 30.0, row("19").y());
        assert_eq!(of(15, 20).len(), 1);
        click("note-range-done");
        assert_eq!(marked("noted").len(), 6);
        // another verse of it: its own note to write, and this one under it
        w.ctx.open_ref(&Ref::new("John", 3, 19));
        wait(400);
        assert_eq!(crate::note_format::all_text(&editor().buffer()), "");
        let cards = w.named("note-cards");
        assert!(has_text(&cards, "John 3:15–20") && has_text(&cards, "the gift, and why"), "{:?}", label_texts(&cards));
        // typed beside it, it's the verse's: the passage's stays as it was
        editor().buffer().set_text("on nineteen");
        wait(1000);
        let n = w.ctx.notes().load("John", 3);
        assert_eq!((n.notes[&19].as_str(), n.of(About::Verses(15, 20)).len()), ("on nineteen", 1));
        // a second on the verse, and one on the book
        plus("new-on-verse");
        editor().buffer().set_text("another on nineteen");
        wait(1000);
        assert_eq!(w.ctx.notes().load("John", 3).of(About::verse(19)), ["on nineteen", "another on nineteen"]);
        plus("new-on-book");
        editor().buffer().set_text("on all of it");
        wait(1000);
        assert_eq!(w.ctx.notes().load("John", 0).of(About::Book), ["on all of it"]);
        w.look("four notes on a verse");
        // that one is on the chapter after all: into the chapter's file
        click("note-about");
        w.press("Whole Chapter");
        assert!(w.ctx.notes().load("John", 0).of(About::Book).is_empty());
        assert_eq!(w.ctx.notes().load("John", 3).of(About::Chapter), ["on all of it"]);
        // removed
        let more = descendants(&w.page()).into_iter().filter(|x| x.widget_name() == "note-more" && x.is_mapped()).find_map(|x| x.downcast::<gtk::MenuButton>().ok()).unwrap();
        more.popup();
        wait(200);
        click("note-remove");
        assert!(w.ctx.notes().load("John", 3).of(About::Chapter).is_empty());
        let undo = button(&w.root(), "Undo").expect("a way to have it back");
        undo.emit_clicked();
        wait(300);
        assert_eq!(w.ctx.notes().load("John", 3).of(About::Chapter), ["on all of it"]);
        // found on the Search page and the Notes page
        w.ctx.go("search");
        w.search("why gift");
        w.until(|w| has_text(&w.page(), "Your note: John 3:15–20"));
        w.look("a note among the results");
        w.ctx.go("notes");
        w.look("the Notes page");
        w.end();
    });
}

/// Half a screen: the new pages and the panel's notes keep their shape.
#[test]
fn notes_in_a_small_window() {
    use bible_core::notes::About;
    gtk_test(|| {
        let Some(w) = Walk::start("notessmall", 700) else { return };
        let d = w.ctx.config.borrow().notes_dir.clone();
        let tab = crate::tabs::Tab { book: "John".into(), chapter: 3, bible: KJV.into(), ..Default::default() };
        crate::studies::save(&d, &crate::studies::Study { name: "Born from above, and what follows from it".into(), colour: "#3584e4".into(), tabs: vec![tab], ..Default::default() }).unwrap();
        w.ctx.notes().update("John", 3, |n| { n.add(About::Verses(14, 18), "lifted"); }).unwrap();
        w.ctx.ask_note(&crate::note_about::Ask { at: crate::note_about::At::new("John", 3, About::Verses(14, 18), 0), new: false, range: true });
        w.look("the panel's notes");
        w.ctx.go("notes");
        w.look("the Notes page");
        w.ctx.study_note("Born from above, and what follows from it", true);
        w.look("a study's notes");
        let p = crate::note_print::open(&w.ctx, crate::note_print::From { study: Some("Born from above, and what follows from it".into()), book: Some("John".into()), note: None });
        wait(600);
        w.look("Print Notes");
        p.close();
        wait(500);
        w.end();
    });
}

/// A study's own notes, from the plus in the Bible to its page and the print.
#[test]
fn a_study_has_notes_of_its_own() {
    gtk_test(|| {
        let Some(w) = Walk::start("studynote", 1280) else { return };
        let d = w.ctx.config.borrow().notes_dir.clone();
        let tab = crate::tabs::Tab { book: "John".into(), chapter: 3, bible: KJV.into(), ..Default::default() };
        crate::studies::save(&d, &crate::studies::Study { name: "Born from above".into(), colour: "#3584e4".into(), tabs: vec![tab], ..Default::default() }).unwrap();
        w.ctx.notes().update("John", 3, |n| { n.add(bible_core::notes::About::Chapter, "by night"); }).unwrap();
        w.ctx.config.borrow_mut().current_study = "Born from above".into();
        w.ctx.open_with.set(Some("notes"));
        w.ctx.open_ref(&Ref::new("John", 3, 3));
        wait(400);
        let named = |n: &str| descendants(&w.page()).into_iter().find(|x| x.widget_name() == n && x.is_mapped()).unwrap_or_else(|| panic!("no “{n}” in {:?}", label_texts(&w.page())));
        named("note-plus").downcast::<gtk::MenuButton>().unwrap().popup();
        wait(200);
        named("new-on-study").downcast::<gtk::Button>().unwrap().emit_clicked();
        wait(400);
        w.look("a study's new note");
        named("study-title").downcast::<gtk::Entry>().unwrap().set_text("Again, or from above?");
        named("study-text").downcast::<gtk::TextView>().unwrap().buffer().set_text("See John 3:31");
        // left at once: it's in its file all the same
        w.side("Studies");
        let f = d.join("Studies/Born from above/Again, or from above-.md");
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "# Again, or from above?\n\nSee [John 3:31](bible://John.3.31)\n");
        w.press("Notes");
        assert!(has_text(&w.page(), "Again, or from above?") && has_text(&w.page(), "John 3, whole chapter"));
        w.look("a study's notes");
        named("study-print").downcast::<gtk::Button>().unwrap().emit_clicked();
        wait(600);
        let dialog = descendants(&w.root()).into_iter().find_map(|x| x.downcast::<adw::Dialog>().ok().filter(|d| d.widget_name() == "print-notes")).expect("Print Notes");
        assert!(has_text(dialog.upcast_ref(), "2 notes") && has_text(dialog.upcast_ref(), "Everything I’ve written on John"));
        w.look("Print Notes");
        dialog.close();
        wait(500);
        named("study-back").downcast::<gtk::Button>().unwrap().emit_clicked();
        wait(300);
        assert!(button(&w.page(), "Keep These Tabs as a Study").is_some(), "the list again");
        w.end();
    });
}

/// Two copies of notes, in a small window too, from the notice to the end.
#[test]
fn notes_changed_on_two_computers_are_settled_on_a_page() {
    gtk_test(|| {
        for width in [1280, 700] {
            let Some(w) = Walk::start("twocopies", width) else { return };
            let d = w.ctx.config.borrow().notes_dir.join("Bible/43 John");
            std::fs::create_dir_all(&d).unwrap();
            for c in 3..6 {
                std::fs::write(d.join(format!("John 0{c}.md")), format!("## {c}:1\nfrom the desk\n\n## {c}:2\nthe same\n")).unwrap();
                std::fs::write(d.join(format!("John 0{c} (1).md")), format!("## {c}:1\nfrom the laptop\n\n## {c}:2\nthe same\n")).unwrap();
            }
            w.ctx.go("notes");
            wait(400);
            w.press("Look at Both");
            w.look(&format!("two copies at {width}"));
            w.press("All from the Other");
            w.press("Next: John 4");
            assert!(has_text(&w.page(), "2 left of 3") && has_text(&w.page(), "Done: the other"));
            w.press("Keep Both for All 2");
            wait(300);
            let (a, b) = (w.ctx.notes().load("John", 3), w.ctx.notes().load("John", 5));
            assert_eq!((a.notes[&1].as_str(), b.notes[&1].as_str()), ("from the laptop", "from the desk\n\nfrom the laptop"));
            assert!(crate::sync::copies(&w.ctx.config.borrow().notes_dir).is_empty());
            assert!(!w.named("two-list").is_mapped(), "the notes again");
            w.look(&format!("after them, at {width}"));
            w.end();
        }
    });
}

/// The move into one folder, in its own window: the steps, what's said when it's
/// done or can't be, and the way on. (The move itself: gather/profiles.rs.)
#[test]
fn the_pages_of_the_upgrade_are_in_shape_and_lead_on() {
    gtk_test(|| {
        let app = crate::testutil::app("org.test.upgrade");
        for (which, says, buttons) in [
            ("moving", "Nothing is deleted. If this stops halfway, it carries on next time.", vec![]),
            ("done", "Everything is in one folder", vec!["Show the Folder", "Continue"]),
            ("not", "Not moved yet: there isn’t enough room", vec!["Try Again", "Open Bible"]),
            ("gone", "Your Bible Notes folder isn’t there", vec!["Choose the Folder…", "Start Without It", "Try Again"]),
        ] {
            for width in [1000, 700] {
                let win = crate::upgrade::show(&app, which);
                win.set_default_size(width, 720);
                wait(400);
                let root: gtk::Widget = win.clone().upcast();
                assert!(has_text(&root, says), "{which}: {:?}", label_texts(&root));
                let mut bad = vec![];
                for _ in 0..10 {
                    bad = crooked(&root);
                    if bad.is_empty() {
                        break;
                    }
                    wait(100);
                }
                assert!(bad.is_empty(), "{which} at {width}: {bad:?}");
                for b in &buttons {
                    assert!(button(&root, b).is_some_and(|b| b.is_mapped() && b.is_focusable()), "{which}: {b}");
                }
                if which == "done" {
                    assert!(has_text(&root, "The colours are the rainbow again.") && has_text(&root, "Preferences, under Look"));
                    button(&root, "Continue").unwrap().emit_clicked();
                    wait(100);
                    assert!(!win.is_visible(), "it goes");
                }
                win.destroy();
            }
        }
    });
}

/// "I already have a Bible Notes folder", and the same things in Preferences.
#[test]
fn a_folder_from_another_computer_can_be_brought_from_the_first_page() {
    gtk_test(|| {
        let Some(w) = Walk::start("folder", 1280) else { return };
        crate::welcome::show_welcome(&w.ctx);
        wait(400);
        let b = button(&w.root(), "I already have a Bible Notes folder…").expect("on the first page");
        b.emit_clicked();
        wait(600);
        w.look("the folder's page");
        for n in ["folder-copy", "folder-stay", "folder-file"] {
            assert!(w.named(n).is_mapped(), "{n}");
        }
        // one on a stick, as another computer left it
        let stick = std::env::temp_dir().join(format!("bible-walk-stick-{}", std::process::id()));
        let there = crate::folder::Folder { root: stick.join("Bible Notes"), computer: "desk-1".into() };
        let note = there.root.join("Bible/08 Ruth/Ruth 01.md");
        for (p, t) in [(note, "---\nbook: Ruth\nchapter: 1\n---\n\n## 1:16\nwhither thou goest\n"), (there.mine().join("config.json"), r#"{"tradition": "Eastern", "defaults_version": 4, "bookmarks": [{"osis": "Ruth.1.16"}]}"#)] {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, t).unwrap();
        }
        let said = Rc::new(std::cell::RefCell::new(None));
        let s = said.clone();
        crate::takeaway::bring(&w.ctx, there.root.clone(), true, move |r| *s.borrow_mut() = r);
        w.until(|_| said.borrow().is_some());
        let here = crate::folder::whole().unwrap();
        assert!(here.root.join("Bible/08 Ruth/Ruth 01.md").exists());
        assert!(w.ctx.config.borrow().is_bookmarked("Ruth.1.16") && w.ctx.config.borrow().tradition == "Eastern", "its settings too");
        assert!(there.root.join("Bible/08 Ruth/Ruth 01.md").exists(), "and it stays as it was");
        let _ = std::fs::remove_dir_all(stick);
        assert!(w.bad.borrow().is_empty(), "{:?}", w.bad.borrow());
    });
}

/// Everything the app writes as it's used goes in the folder: nothing in the
/// places it had before 0.26, or anywhere else of the home folder.
#[test]
fn nothing_is_written_outside_the_folder() {
    gtk_test(|| {
        let c = ctx_with_books();
        let root = crate::folder::whole().expect("a new install has the folder").root;
        c.config.borrow_mut().notes_dir = root.clone();
        c.save_config();
        crate::log::init();
        c.notes().update("John", 3, |n| {
            n.notes.insert(16, "a note".into());
        }).unwrap();
        crate::studies::save(&root, &crate::studies::Study { name: "Outside?".into(), ..Default::default() }).unwrap();
        crate::versemap_data::save_theme(&crate::versemap_data::OwnTheme { name: "Hope".into(), source: String::new(), refs: vec!["Rom.15.13".into()] }).unwrap();
        crate::sounds::play(crate::sounds::SOUNDS[1].0);
        crate::sounds::play("off");
        crate::sync::run(&c);
        crate::stories::put_samples();
        for d in [crate::wiki::dir(), crate::fathers_data::dir(), bible_core::audio::root(), bible_step::data_dir(), crate::crossrefs_data::cache_dir(), crate::folder::import(), crate::folder::history(), crate::log::path()] {
            assert!(d.starts_with(&root), "{}", d.display());
        }
        fn all(d: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                if e.path().is_dir() && !e.path().is_symlink() { all(&e.path(), out) } else { out.push(e.path()) }
            }
        }
        let home = crate::folder::home();
        let mut out = vec![];
        for d in [".config", ".local", ".cache"] {
            all(&home.join(d), &mut out);
        }
        // (the desktop's own: fonts, the sound system)
        out.retain(|p| p.to_string_lossy().trim_start_matches(&*home.to_string_lossy()).to_lowercase().contains("bible"));
        assert!(out.is_empty(), "{out:?}");
        assert!(crate::folder::settings().join("config.json").exists() && crate::log::path().exists());
    });
}

impl Walk {
    /// Opens one of the newer drawings and waits for it.
    fn drawing(&self, id: &str) {
        crate::connections::open(&self.ctx, id);
        wait(100);
        self.drawn();
    }
    /// What was asked for is worked out.
    fn drawn(&self) {
        wait(100);
        self.until(|w| !descendants(&w.page()).iter().any(|x| x.is_mapped() && x.has_css_class("busy-card")));
        wait(200);
    }
    /// The panel's side on what's in the drawing: its heading.
    fn told(&self) -> String {
        let t = find_named(&self.page(), "drawing-title").and_downcast::<gtk::Label>().expect("nothing is told of it");
        t.text().to_string()
    }
    /// A row of the drawing's list, pressed.
    fn row(&self, name: &str) {
        let list = find_named(&self.page(), "drawing-list").expect("no list");
        let b = descendants(&list).into_iter().filter_map(|x| x.downcast::<gtk::Button>().ok()).find(|b| label_texts(b.upcast_ref()).first().is_some_and(|t| t.starts_with(name)));
        b.unwrap_or_else(|| panic!("no “{name}” in the list: {:?}", label_texts(&list))).emit_clicked();
        wait(250);
    }
    /// The verses under what's picked, and the button under them.
    fn opens(&self) -> Vec<String> {
        descendants(&self.page()).into_iter().filter(|x| x.widget_name() == "drawing-opens").flat_map(|x| label_texts(&x)).collect()
    }
    fn go(&self) {
        find_named(&self.page(), "drawing-go").and_downcast::<gtk::Button>().expect("no button under it").emit_clicked();
        self.drawn();
    }
    fn typed(&self, what: &str) {
        let e = find_named(&self.page(), "drawing-find").and_downcast::<gtk::SearchEntry>().unwrap();
        e.set_text(what);
        e.emit_activate();
        self.drawn();
    }
}

/// Peter in the middle, John pressed in the list, their verses, then John in
/// the middle; all of it with buttons, which the keyboard reaches.
#[test]
fn who_s_with_whom_goes_from_one_to_the_next() {
    gtk_test(|| {
        let Some(w) = Walk::start("people", 1280) else { return };
        w.drawing("people");
        assert!(w.ctx.bar().of_page("drawing").0.starts_with("Peter is named in "), "{:?}", w.ctx.bar().of_page("drawing"));
        find_named(&w.page(), "panel-to-pick").and_downcast::<gtk::Button>().unwrap().emit_clicked();
        wait(200);
        assert!(!has_text(&w.page(), "Judah"), "the verses say “Jews”");
        w.row("John (son of Zebedee)");
        w.look("someone picked");
        assert_eq!(w.told(), "Peter and John (son of Zebedee)");
        assert_eq!(w.opens()[0], "Matthew 10:2");
        w.go();
        assert_eq!(w.told(), "John (son of Zebedee)");
        w.look("in the middle");
        w.typed("Ruth");
        assert!(w.told().starts_with("Ruth") && has_text(&w.page(), "Boaz"), "{:?}", label_texts(&w.page()));
        w.typed("Zzyzx");
        assert!(w.told().starts_with("Ruth"), "she stays");
        assert_eq!(w.ctx.bar().of_page("drawing").0, "No one called “Zzyzx” here");
        w.end();
    });
}

/// From Exodus to Revelation a step at a time, by another way, and from a
/// passage picked in the menu.
#[test]
fn the_way_between_is_found_and_found_another_way() {
    gtk_test(|| {
        let Some(w) = Walk::start("between", 1280) else { return };
        w.drawing("between");
        let steps = || descendants(&w.page()).into_iter().filter(|x| x.widget_name() == "way-step").map(|x| label_texts(&x)[0].clone()).collect::<Vec<_>>();
        assert_eq!(steps(), ["Exodus 12:5", "1 Peter 1:19", "Revelation 13:8", "Revelation 5:12"]);
        w.look("the way");
        w.press("Find Another Way");
        w.drawn();
        let other = steps();
        assert!(other.len() >= 3 && other[1..other.len() - 1].iter().all(|v| *v != "1 Peter 1:19"), "{other:?}");
        let from = w.named("way-from").downcast::<gtk::DropDown>().unwrap();
        from.set_selected(21); // Genesis 22
        w.drawn();
        assert_eq!(steps()[0].split(':').next(), Some("Genesis 22"));
        // a step opens its verse, over the page
        find_named(&w.page(), "way-step").and_downcast::<gtk::Button>().unwrap().emit_clicked();
        wait(300);
        assert_eq!(w.named("peek-title").downcast::<gtk::Label>().unwrap().text(), steps()[0]);
        w.end();
    });
}

#[test]
fn what_a_chapter_points_back_to_and_a_word_s_neighbours() {
    gtk_test(|| {
        let Some(w) = Walk::start("back", 1280) else { return };
        // (reading John 3, it opens on John 3)
        w.ctx.move_to(&Ref::new("John", 3, 16));
        w.drawing("back");
        assert!(w.ctx.bar().of_page("drawing").0.ends_with("links in John 3."), "{:?}", w.ctx.bar().of_page("drawing"));
        w.typed("Hebrews 1");
        assert_eq!(w.told(), "Hebrews 1");
        w.row("Psalms 45:6");
        assert_eq!(w.opens(), ["Hebrews 1:8", "Psalms 45:6"]);
        w.look("a verse it points back to");
        w.typed("Genesis 1");
        assert_eq!(w.ctx.bar().of_page("drawing").0, "“Genesis 1” isn’t a chapter of the New Testament");
        w.drawing("near");
        assert!(w.ctx.bar().of_page("drawing").0.starts_with("“Shepherd” is in 74 verses of the "), "{:?}", w.ctx.bar().of_page("drawing"));
        find_named(&w.page(), "panel-to-pick").and_downcast::<gtk::Button>().unwrap().emit_clicked();
        w.row("flock");
        assert_eq!(w.told(), "shepherd and flock");
        assert_eq!(w.opens()[..2], ["Exodus 2:17", "Exodus 2:19"]);
        w.look("two words");
        w.go();
        assert_eq!(w.told(), "flock");
        // and back to the first drawing, as it was left
        w.drawing("back");
        assert!(w.ctx.bar().of_page("drawing").0.ends_with("links in Hebrews 1."));
        w.end();
    });
}

/// The words' river: one pressed, one left out, and the last one stays.
#[test]
fn the_word_river_tells_each_word_and_shows_those_ticked() {
    gtk_test(|| {
        let Some(w) = Walk::start("river", 1280) else { return };
        w.drawing("river");
        let tick = |id: &str| find_named(&w.page(), &format!("river-{id}")).and_downcast::<gtk::CheckButton>().unwrap();
        w.look("the river");
        for id in ["law", "faith", "grace"] {
            tick(id).set_active(false);
            w.drawn();
        }
        tick("love").set_active(false);
        assert!(tick("love").is_active(), "one at least");
        find_named(&w.page(), "panel-to-pick").and_downcast::<gtk::Button>().unwrap().emit_clicked();
        let list = || descendants(&w.page()).into_iter().filter(|x| x.widget_name() == "drawing-item").map(|x| label_texts(&x)[0].clone()).collect::<Vec<_>>();
        assert_eq!(list(), ["love, Hebrew", "love, Greek"]);
        w.row("love, Hebrew");
        assert!(w.opens()[0].starts_with("Hosea: 15, for each thousand verses "), "{:?}", w.opens());
        w.look("a word picked");
        w.end();
    });
}

/// A book's arches over the years, one of them pressed in the list, and a
/// book no one can date said so.
#[test]
fn through_time_joins_a_book_to_others() {
    gtk_test(|| {
        let Some(w) = Walk::start("time", 1280) else { return };
        w.drawing("time");
        assert!(w.ctx.bar().of_page("drawing").0.starts_with("Strongest from Isaiah: Jeremiah 3,462, Ezekiel 1,879"), "{:?}", w.ctx.bar().of_page("drawing"));
        find_named(&w.page(), "panel-to-pick").and_downcast::<gtk::Button>().unwrap().emit_clicked();
        assert!(has_text(&w.page(), "Job, Psalms"), "those with no dates are named");
        w.row("Revelation");
        assert_eq!(w.told(), "Isaiah and Revelation");
        let pair = w.opens();
        assert!(pair[0].starts_with("Isaiah ") && pair[2].starts_with("Revelation "), "{pair:?}");
        w.look("two books");
        w.go();
        assert_eq!(w.told(), "Revelation");
        w.typed("Psalms");
        assert_eq!(w.ctx.bar().of_page("drawing").0, "“Psalms” isn’t a book with dates");
        w.end();
    });
}

/// Babylon on the map, a place picked in the list, then that one's own.
#[test]
fn places_that_answer_each_other_are_on_the_map() {
    gtk_test(|| {
        let Some(w) = Walk::start("onmap", 1280) else { return };
        w.drawing("places");
        assert!(w.ctx.bar().of_page("drawing").0.starts_with("Babylon and Jerusalem: "), "{:?}", w.ctx.bar().of_page("drawing"));
        find_named(&w.page(), "panel-to-pick").and_downcast::<gtk::Button>().unwrap().emit_clicked();
        w.row("Egypt");
        assert_eq!(w.told(), "Babylon and Egypt");
        assert_eq!(w.opens().len(), 7 * 3, "pairs of verses: {:?}", w.opens());
        w.look("two places");
        w.press("Zoom in");
        w.press("Fit");
        w.go();
        assert_eq!(w.told(), "Egypt");
        w.typed("Nineveh");
        assert_eq!(w.told(), "Nineveh");
        w.end();
    });
}

/// With no volume: said so, and the way to get one. With one: its own
/// citations, and no others, down to the page that has them.
#[test]
fn what_the_fathers_quoted_is_counted_from_your_volumes_alone() {
    gtk_test(|| {
        let Some(w) = Walk::start("quoted", 1280) else { return };
        if crate::fathers_data::installed().is_empty() {
            w.drawing("quoted");
            assert!(has_text(&w.page(), "No church fathers here yet"));
            w.look("no volume yet");
            w.press("Get a Volume");
            assert_eq!(w.ctx.stack.get().unwrap().visible_child_name().as_deref(), Some("library"));
        }
        let (id, dir) = ("npnf209", crate::fathers_data::dir());
        std::fs::create_dir_all(&dir).unwrap();
        let cite = |v: &str| format!(r#"<p>These words stand in for the volume’s own <scripRef osisRef="Bible:{v}">there</scripRef>.</p>"#);
        std::fs::write(dir.join(format!("{id}.xml")), format!(r#"<ThML><ThML.body><div1 title="Book One"><div2 title="Chapter 1">{}{}</div2><div2 title="Chapter 2">{}</div2></div1></ThML.body></ThML>"#, cite("John.3.16"), cite("Ps.2.7"), cite("John.3.5"))).unwrap();
        w.drawing("quoted");
        w.typed("Hilary");
        assert_eq!(w.told(), "Hilary of Poitiers, John of Damascus");
        assert!(has_text(&w.page(), "3 quotations, from 2 chapters."), "{:?}", label_texts(&w.page()));
        w.row("John 3");
        assert_eq!(w.opens(), ["Hilary of Poitiers, John of Damascus, 2 times"]);
        w.look("a chapter quoted");
        find_named(&w.page(), "drawing-opens").and_downcast::<gtk::Button>().unwrap().emit_clicked();
        wait(600);
        assert_eq!(w.ctx.stack.get().unwrap().visible_child_name().as_deref(), Some("fathers"));
        crate::fathers_data::remove(id);
        w.end();
    });
}
