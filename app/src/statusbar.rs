//! The thin bar along the bottom of the window. On its left, what goes on
//! while you're elsewhere: finding a word, downloads, reading aloud. On its
//! right, what you point at. It shows only when it has something to say, and
//! in the reader it stays, so the page never jumps under the pointer.

use crate::ctx::Ctx;
use crate::i18n::t;
use adw::prelude::*;
use gtk::glib;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// What the bar tells as you point or select, and its switch in Preferences.
pub const PARTS: &[(&str, &str, &str)] = &[
    ("words", "Words as you point at them", "The Greek or Hebrew behind a word, and what it means"),
    ("names", "Names and places", "Who someone is, or where a place is"),
    ("notes", "Footnotes", "Read where you are"),
    ("selected", "What you’ve selected", "Which verse, and how many words"),
];

/// What's being read aloud, for the bar.
pub struct Now {
    pub title: String,
    pub who: String,
    pub playing: bool,
    /// how far, where that's known
    pub far: Option<f64>,
}

/// The player, as the bar needs it.
pub struct Aloud {
    pub now: Box<dyn Fn() -> Option<Now>>,
    pub toggle: Box<dyn Fn()>,
    pub stop: Box<dyn Fn()>,
}

pub struct Bar {
    pub root: gtk::Revealer,
    left: gtk::Box,
    right: gtk::Label,
    /// what the page itself says, on the left
    says: gtk::Label,
    pages: RefCell<std::collections::HashMap<&'static str, (String, String)>>,
    /// everything that can read aloud, and the one that did last. Only one is
    /// ever heard: when one begins, the others stop
    aloud: RefCell<Vec<(&'static str, Rc<Aloud>)>>,
    heard: Cell<&'static str>,
    aloud_box: gtk::Box,
    play: gtk::Button,
    name: gtk::Label,
    line: gtk::ProgressBar,
    /// what the pointer is on now: a slower answer for a word you've left is dropped
    turn: Cell<u64>,
}

impl Bar {
    pub fn new() -> Rc<Bar> {
        let b = gtk::Box::new(gtk::Orientation::Horizontal, 18);
        b.add_css_class("download-bar");
        let left = gtk::Box::new(gtk::Orientation::Horizontal, 18);
        let right = gtk::Label::builder().hexpand(true).halign(gtk::Align::End).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["caption", "numeric"]).build();
        right.set_widget_name("bar-tells");
        right.set_margin_end(10);
        b.append(&left);
        b.append(&right);
        let small = |icon: &str, tip: &str, id: &str| {
            let b = gtk::Button::builder().icon_name(icon).tooltip_text(t(tip)).valign(gtk::Align::Center).css_classes(["flat", "circular"]).build();
            b.set_widget_name(id);
            b
        };
        let aloud_box = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        aloud_box.set_widget_name("bar-aloud");
        let play = small("media-playback-pause-symbolic", "Pause", "bar-play");
        let name = gtk::Label::builder().ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["caption"]).build();
        let line = gtk::ProgressBar::builder().valign(gtk::Align::Center).width_request(110).build();
        let stop = small("window-close-symbolic", "Stop reading aloud", "bar-quiet");
        aloud_box.append(&play);
        aloud_box.append(&name);
        aloud_box.append(&line);
        aloud_box.append(&stop);
        aloud_box.set_visible(false);
        left.append(&aloud_box);
        let says = gtk::Label::builder().xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).visible(false).css_classes(["caption", "numeric"]).build();
        says.set_widget_name("bar-says");
        says.set_margin_start(10);
        left.append(&says);
        let root = gtk::Revealer::builder().transition_type(gtk::RevealerTransitionType::SlideUp).child(&b).build();
        root.set_widget_name("status-bar");
        let bar = Rc::new(Bar { root, left, right, says, pages: RefCell::default(), aloud: RefCell::default(), heard: Cell::new("reader"), aloud_box, play, name, line, turn: Cell::new(0) });
        let w = Rc::downgrade(&bar);
        bar.play.connect_clicked(move |_| {
            if let Some(b) = w.upgrade() {
                if let Some(a) = b.now_heard() {
                    (a.toggle)();
                }
            }
        });
        let w = Rc::downgrade(&bar);
        stop.connect_clicked(move |_| {
            if let Some(b) = w.upgrade() {
                if let Some(a) = b.now_heard() {
                    (a.stop)();
                }
            }
        });
        bar
    }

    /// Something of its own on the left: it shows while it's visible.
    pub fn add(&self, w: &impl IsA<gtk::Widget>) {
        self.left.append(w);
    }

    /// What a page has to say of itself while it's shown, as markup: what
    /// it's at on the left, what there is of it all on the right. With
    /// something always said there, the bar stays.
    pub fn page(&self, id: &'static str, left: String, right: String) {
        self.pages.borrow_mut().insert(id, (left, right));
    }

    #[cfg(test)]
    pub fn of_page(&self, id: &str) -> (String, String) {
        self.pages.borrow().get(id).cloned().unwrap_or_default()
    }

    pub fn set_aloud(&self, who: &'static str, a: Aloud) {
        let mut all = self.aloud.borrow_mut();
        all.retain(|x| x.0 != who);
        all.push((who, Rc::new(a)));
    }

    fn now_heard(&self) -> Option<Rc<Aloud>> {
        self.aloud.borrow().iter().find(|a| a.0 == self.heard.get()).map(|a| a.1.clone())
    }

    /// This one is about to be heard: whatever else is, or is paused, stops.
    pub fn begin(&self, who: &'static str) {
        self.heard.set(who);
        self.hush(who);
    }

    fn hush(&self, but: &str) {
        let others: Vec<_> = self.aloud.borrow().iter().filter(|a| a.0 != but).map(|a| a.1.clone()).collect();
        for a in others.iter().filter(|a| (a.now)().is_some()) {
            (a.stop)();
        }
    }

    /// The app is closing: nothing goes on speaking after it.
    pub fn silence(&self) {
        self.hush("");
    }

    /// Something other than this is being heard.
    pub fn is_other(&self, than: &str) -> bool {
        self.heard.get() != than && self.now_heard().is_some_and(|a| (a.now)().is_some())
    }

    /// A media key is for whatever is being heard. True if that isn't `than`,
    /// and it's been done.
    pub fn other_than(&self, than: &str, cmd: &crate::mpris::Command) -> bool {
        if !self.is_other(than) {
            return false;
        }
        use crate::mpris::Command as C;
        if let Some(a) = self.now_heard().filter(|_| matches!(cmd, C::PlayPause | C::Pause)) {
            (a.toggle)();
        }
        true
    }

    /// A new thing pointed at: what's told of it later carries this number.
    pub fn turn(&self) -> u64 {
        self.turn.set(self.turn.get() + 1);
        self.turn.get()
    }

    pub fn is_turn(&self, turn: u64) -> bool {
        turn == self.turn.get()
    }

    /// Tells about what's pointed at, unless the pointer has moved on.
    pub fn tell(&self, turn: u64, markup: &str) {
        if self.is_turn(turn) {
            self.right.set_markup(markup);
        }
    }

    pub fn told(&self) -> String {
        self.right.text().to_string()
    }

    /// Keeps it in step with the window it's in.
    pub fn watch(self: &Rc<Self>, ctx: &Rc<Ctx>) {
        let (w, c) = (Rc::downgrade(self), Rc::downgrade(ctx));
        glib::timeout_add_local(std::time::Duration::from_millis(250), move || {
            let (Some(b), Some(c)) = (w.upgrade(), c.upgrade()) else { return glib::ControlFlow::Break };
            b.draw(&c);
            glib::ControlFlow::Continue
        });
    }

    pub fn draw(&self, ctx: &Ctx) {
        let at = ctx.stack.get().and_then(|s| s.visible_child_name()).unwrap_or_default();
        let reading = at == "bible";
        // (the reader has the player itself)
        // (and the children's page its button)
        let now = if reading || at == "children" { None } else { self.now_heard().and_then(|a| (a.now)()) };
        self.aloud_box.set_visible(now.is_some());
        if let Some(n) = now {
            self.name.set_markup(&format!("<b>{}</b>  {}", glib::markup_escape_text(&n.title), glib::markup_escape_text(&n.who)));
            self.play.set_icon_name(if n.playing { "media-playback-pause-symbolic" } else { "media-playback-start-symbolic" });
            self.play.set_tooltip_text(Some(&t(if n.playing { "Pause" } else { "Play" })));
            self.line.set_visible(n.far.is_some());
            self.line.set_fraction(n.far.unwrap_or(0.0));
        }
        let (left, right) = self.pages.borrow().get(at.as_str()).cloned().unwrap_or_default();
        if !reading && self.right.label() != right {
            self.right.set_markup(&right);
        }
        // back in the Bible: what a page said of itself stays with the page
        if reading && self.pages.borrow().values().any(|p| !p.1.is_empty() && self.right.label() == p.1) {
            self.right.set_markup("");
        }
        if self.says.label() != left {
            self.says.set_markup(&left);
            self.says.set_tooltip_text(Some(self.says.text().as_str()).filter(|t| !t.is_empty()));
        }
        self.says.set_visible(!left.is_empty());
        let any = std::iter::successors(self.left.first_child(), |w| w.next_sibling()).any(|w| w.is_visible());
        let points = reading && ctx.lib().of_kind(bible_sword::Kind::Bible).iter().any(|m| m.is_readable()) && ["words", "names", "notes"].iter().any(|p| ctx.config.borrow().bar_shows(p));
        self.root.set_reveal_child(any || points || !self.right.text().is_empty());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{ctx, gtk_test, has_text};

    /// The owner: "that way that bottom bar always has something and stays open".
    #[test]
    fn a_page_s_own_words_are_there_while_it_is() {
        gtk_test(|| {
            let c = ctx();
            let stack = gtk::Stack::new();
            for id in ["versemap", "today"] {
                stack.add_named(&gtk::Box::new(gtk::Orientation::Vertical, 0), Some(id));
            }
            stack.add_named(&gtk::Box::new(gtk::Orientation::Vertical, 0), Some("bible"));
            let _ = c.stack.set(stack.clone());
            let bar = Bar::new();
            bar.page("versemap", "Genesis: <b>12</b> links".into(), "344,799 cross-references".into());
            bar.draw(&c);
            assert!(bar.root.reveals_child() && bar.says.is_visible());
            assert_eq!((bar.says.text().as_str(), bar.told().as_str()), ("Genesis: 12 links", "344,799 cross-references"));
            // QA: the count went along into the Bible
            stack.set_visible_child_name("bible");
            bar.draw(&c);
            assert_eq!(bar.told(), "");
            bar.tell(bar.turn(), "Kidron");
            bar.draw(&c);
            assert_eq!(bar.told(), "Kidron", "what's pointed at stays told");
            stack.set_visible_child_name("versemap");
            bar.draw(&c);
            stack.set_visible_child_name("today");
            bar.draw(&c);
            assert!(!bar.root.reveals_child() && !bar.says.is_visible() && bar.told().is_empty());
        });
    }

    #[test]
    fn reading_aloud_follows_you_to_other_pages_and_can_be_stopped_there() {
        gtk_test(|| {
            let c = ctx();
            let stack = gtk::Stack::new();
            for id in ["bible", "today"] {
                stack.add_named(&gtk::Box::new(gtk::Orientation::Vertical, 0), Some(id));
            }
            let _ = c.stack.set(stack.clone());
            let bar = Bar::new();
            let on = Rc::new(Cell::new(0));
            let (o, o2, o3) = (on.clone(), on.clone(), on.clone());
            bar.set_aloud("reader", Aloud {
                now: Box::new(move || (o.get() < 2).then(|| Now { title: "John 3".into(), who: "a voice".into(), playing: o.get() == 0, far: Some(0.4) })),
                toggle: Box::new(move || o2.set(1)),
                stop: Box::new(move || o3.set(2)),
            });
            stack.set_visible_child_name("bible");
            bar.draw(&c);
            assert!(!bar.aloud_box.is_visible(), "the reader has the player itself");
            stack.set_visible_child_name("today");
            bar.draw(&c);
            assert!(bar.root.reveals_child() && has_text(bar.root.upcast_ref(), "John 3"));
            assert_eq!(bar.play.icon_name().as_deref(), Some("media-playback-pause-symbolic"));
            bar.play.emit_clicked();
            bar.draw(&c);
            assert_eq!(bar.play.icon_name().as_deref(), Some("media-playback-start-symbolic"), "paused, it's still there");
            crate::testutil::find_named(bar.root.upcast_ref(), "bar-quiet").and_downcast::<gtk::Button>().unwrap().emit_clicked();
            bar.draw(&c);
            assert!(!bar.root.reveals_child(), "stopped, the bar goes");
        });
    }
}
