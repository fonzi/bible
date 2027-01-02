//! The drawings of people, places, time and words, and two of passages, under
//! Connections: one page for them all. What a drawing is of is worked out off
//! the main loop (`make`), laid out as data and painted (marks.rs), and
//! everything it says is in the panel's list too, as buttons, so the keyboard
//! and a screen reader get it all.

mod back;
mod between;
mod links;
mod marks;
mod near;
mod people;
mod places;
mod quoted;
mod river;
mod time;

use crate::ctx::{page, Ctx, Section};
use crate::i18n::{t, with};
use adw::prelude::*;
use bible_core::Ref;
use bible_sword::{Library, Module};
use gtk::{gio, glib};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

/// What a drawing is asked for: who or what is in the middle, in its own
/// words ("" to begin with), and the Bible that's open.
#[derive(Clone)]
pub struct Ask {
    pub subject: String,
    pub bible: Option<Arc<Module>>,
    pub lib: Arc<Library>,
    /// the chapter you're reading
    pub here: Option<Ref>,
}

impl Ask {
    /// The Bible that's open if its names are English or the app's language's,
    /// else an English one.
    fn bible_with_names(&self) -> Option<Arc<Module>> {
        let fits = |m: &Arc<Module>| m.lang() == "en" || (m.lang() == "es" && bible_core::refs::in_spanish());
        self.bible.clone().filter(fits).or_else(|| self.lib.of_kind(bible_sword::Kind::Bible).into_iter().find(|m| m.is_readable() && fits(m)))
    }
}

/// What a press in the list opens.
#[derive(Clone, Debug, PartialEq)]
pub enum Opens {
    Verse(Ref),
    /// what's said of something, and the first verse of it
    Said(String, Ref),
    /// two verses a cross-reference joins
    Pair(Ref, Ref),
    /// where a church fathers' volume cites something, and what's said of it
    Volume(String, crate::fathers_data::Mention),
}

impl Opens {
    fn says(&self) -> String {
        match self {
            Opens::Verse(r) => r.to_string(),
            Opens::Said(s, _) => s.clone(),
            Opens::Pair(a, _) => a.to_string(),
            Opens::Volume(s, _) => s.clone(),
        }
    }
}

/// What the button under something picked does.
#[derive(Clone, Debug, PartialEq)]
pub enum Go {
    /// puts it in the middle
    Middle(String),
    Read(Ref),
    /// a Greek or Hebrew word, by its Strong's number
    Study(String),
}

/// Something in a drawing, as the panel's list has it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub name: String,
    pub detail: String,
    /// with it picked: what it is, and what's said of it
    pub title: String,
    pub says: String,
    pub opens: Vec<Opens>,
    pub go: Option<(String, Go)>,
}

pub enum Picture {
    Marks(Box<dyn marks::Lay + Send>),
    Way(between::Drawn),
    Map(places::Drawn),
}

/// A drawing worked out: the picture, and the same in words.
pub struct Scene {
    pub subject: String,
    pub title: String,
    pub says: String,
    /// what the list is of
    pub list: String,
    pub items: Vec<Item>,
    /// for the bar along the bottom
    pub bar: String,
    pub credit: String,
    pub picture: Picture,
}

/// Why there's nothing to draw, and how to get what's missing.
pub struct Sorry {
    pub title: String,
    pub says: String,
    pub get: Option<Get>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Get {
    Bible,
    /// a volume of the church fathers
    Volume,
}

impl Sorry {
    fn no_bible(says: &str) -> Sorry {
        Sorry { title: t("No Bible for this yet"), says: says.into(), get: Some(Get::Bible) }
    }
}

pub type Made = Result<Scene, Sorry>;

/// One of the drawings.
struct Kind {
    id: &'static str,
    /// what its search box asks for; "" has none
    find: &'static str,
    /// said where nothing by that name is found
    none: &'static str,
    /// said while it's worked out
    busy: &'static str,
    make: fn(&Ask) -> Made,
    suggest: fn(&Ask, &str) -> Vec<crate::suggest::Item>,
    /// what typed words mean, as a subject
    meant: fn(&Ask, &str) -> Option<String>,
}

const KINDS: &[Kind] = &[
    Kind { id: "people", find: "Find someone", none: "No one called “{name}” here", busy: "Reading the names…", make: people::make, suggest: people::suggest, meant: people::meant },
    Kind { id: "between", find: "", none: "", busy: "Finding the way…", make: between::make, suggest: |_, _| vec![], meant: |_, _| None },
    Kind { id: "back", find: "A New Testament chapter", none: "“{name}” isn’t a chapter of the New Testament", busy: "Reading the cross-references…", make: back::make, suggest: back::suggest, meant: back::meant },
    Kind { id: "near", find: "Find a word", none: "“{name}” isn’t in this Bible", busy: "Reading every word…", make: near::make, suggest: near::suggest, meant: near::meant },
    Kind { id: "river", find: "", none: "", busy: "Counting the words…", make: river::make, suggest: |_, _| vec![], meant: |_, _| None },
    Kind { id: "time", find: "Find a book", none: "“{name}” isn’t a book with dates", busy: "Reading the cross-references…", make: time::make, suggest: time::suggest, meant: time::meant },
    Kind { id: "places", find: "Find a place", none: "No place called “{name}” here", busy: "Reading the places…", make: places::make, suggest: places::suggest, meant: places::meant },
    Kind { id: "quoted", find: "Any father", none: "None of your volumes is by “{name}”", busy: "Counting what they quote…", make: quoted::make, suggest: quoted::suggest, meant: quoted::meant },
];

/// Every word above that's shown, for the check that it's all in Spanish.
#[cfg(test)]
fn said() -> Vec<&'static str> {
    KINDS.iter().flat_map(|k| [k.find, k.none, k.busy]).filter(|s| !s.is_empty()).collect()
}

/// How many verses or things a list shows at first, and adds.
const FIRST: usize = 7;
const MORE: usize = 50;

pub struct Drawings {
    ctx: Rc<Ctx>,
    root: adw::ToolbarView,
    switch: gtk::MenuButton,
    find: gtk::SearchEntry,
    suggest: RefCell<Option<Rc<crate::suggest::Suggest>>>,
    help: gtk::ToggleButton,
    revealer: gtk::Revealer,
    about: Rc<crate::drawing_panel::Panel>,
    side: gtk::Stack,
    to_about: gtk::Button,
    /// what's in the middle, what's picked, and the list
    told: gtk::Box,
    pics: gtk::Stack,
    area: gtk::DrawingArea,
    /// The Way Between's own page, made when it's first opened
    way: std::cell::OnceCell<Rc<between::Way>>,
    /// the app's own map, and which of the list each of its pins is
    map: std::cell::OnceCell<Rc<crate::map::MapView>>,
    pins: RefCell<Vec<Option<usize>>>,
    sorry: adw::StatusPage,
    get: gtk::Button,
    busy: gtk::Box,
    busy_says: gtk::Label,
    kind: Cell<usize>,
    /// what each drawing was last of
    subjects: RefCell<HashMap<&'static str, String>>,
    /// those worked out, and for which Bible
    scenes: RefCell<HashMap<&'static str, (Rc<Scene>, String)>>,
    scene: RefCell<Option<Rc<Scene>>>,
    picked: Cell<Option<usize>>,
    laid: RefCell<Option<((i32, i32), Vec<marks::Mark>)>>,
    wants: Cell<Option<Get>>,
    /// the work under way: an older one's answer is dropped
    gen: Cell<u64>,
    narrow: Cell<bool>,
    me: RefCell<std::rc::Weak<Drawings>>,
}

/// The panel is as you left it, on these and on the other drawings.
const PANEL_CLOSED: &str = "xref-panel-closed";
const PANEL_W: i32 = 340;

impl Drawings {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<Drawings> {
        let area = gtk::DrawingArea::builder().hexpand(true).vexpand(true).has_tooltip(true).build();
        area.set_widget_name("drawing-area");
        let get = gtk::Button::builder().halign(gtk::Align::Center).css_classes(["pill", "suggested-action"]).build();
        get.set_widget_name("drawing-get");
        let sorry = adw::StatusPage::builder().icon_name("view-grid-symbolic").child(&get).build();
        let pics = gtk::Stack::builder().hhomogeneous(false).vhomogeneous(false).build();
        pics.add_named(&area, Some("marks"));
        pics.add_named(&sorry, Some("sorry"));
        let busy_says = gtk::Label::builder().css_classes(["title-4"]).build();
        let busy = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(14).halign(gtk::Align::Center).valign(gtk::Align::Center).css_classes(["osd", "busy-card"]).can_target(false).visible(false).build();
        busy.append(&crate::loader::new(96));
        busy.append(&busy_says);
        let over = gtk::Overlay::builder().child(&pics).hexpand(true).vexpand(true).build();
        over.add_overlay(&busy);

        let first = KINDS[0].id;
        let about = crate::drawing_panel::Panel::new(ctx, first);
        let to_about = gtk::Button::builder().css_classes(["flat"]).halign(gtk::Align::Start).margin_top(6).margin_start(6).build();
        to_about.set_widget_name("panel-to-about");
        let told = gtk::Box::new(gtk::Orientation::Vertical, 12);
        told.set_widget_name("drawing-told");
        crate::ctx::margins(&told, 18);
        told.set_margin_top(8);
        let pick = gtk::Box::new(gtk::Orientation::Vertical, 0);
        pick.append(&to_about);
        pick.append(&gtk::ScrolledWindow::builder().child(&told).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build());
        let side = gtk::Stack::builder().width_request(PANEL_W).hexpand(false).build();
        side.add_named(&about.root, Some("help"));
        side.add_named(&pick, Some("told"));
        let panel = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        panel.append(&gtk::Separator::new(gtk::Orientation::Vertical));
        panel.append(&side);
        let revealer = gtk::Revealer::builder().transition_type(gtk::RevealerTransitionType::SlideLeft).child(&panel).reveal_child(false).build();
        let content = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        content.append(&over);
        content.append(&revealer);

        // (named as the older drawings are: its way back is to Connections)
        let (root, hb) = page(ctx, "Cross-references", "", &content);
        let switch = crate::connections::switch(ctx, first);
        hb.set_title_widget(Some(&switch));
        hb.pack_start(&crate::connections::back(ctx));
        let help = gtk::ToggleButton::builder().name("drawing-help").icon_name("help-about-symbolic").tooltip_text(t("What this drawing is, and how to change it")).build();
        help.bind_property("active", &revealer, "reveal-child").sync_create().build();
        hb.pack_end(&help);
        let find = gtk::SearchEntry::builder().width_chars(16).valign(gtk::Align::Center).build();
        find.set_widget_name("drawing-find");
        hb.pack_end(&find);

        let d = Rc::new(Drawings {
            ctx: ctx.clone(),
            root,
            switch,
            find,
            suggest: RefCell::default(),
            help,
            revealer,
            about,
            side,
            to_about,
            told,
            pics,
            area,
            way: Default::default(),
            map: Default::default(),
            pins: RefCell::default(),
            sorry,
            get,
            busy,
            busy_says,
            kind: Cell::new(usize::MAX),
            subjects: RefCell::default(),
            scenes: RefCell::default(),
            scene: RefCell::default(),
            picked: Cell::new(None),
            laid: RefCell::default(),
            wants: Cell::new(None),
            gen: Cell::new(0),
            narrow: Cell::new(false),
            me: RefCell::default(),
        });
        *d.me.borrow_mut() = Rc::downgrade(&d);
        d.wire();
        d
    }

    fn wire(self: &Rc<Self>) {
        let w = Rc::downgrade(self);
        self.area.set_draw_func(move |a, cr, wd, ht| {
            if let Some(d) = w.upgrade() {
                d.draw(a, cr, wd, ht);
            }
        });
        let click = gtk::GestureClick::new();
        let w = Rc::downgrade(self);
        click.connect_released(move |_, _, x, y| {
            if let Some(d) = w.upgrade() {
                let on = d.under(x, y);
                d.pick(on);
            }
        });
        self.area.add_controller(click);
        let motion = gtk::EventControllerMotion::new();
        let w = Rc::downgrade(self);
        motion.connect_motion(move |_, x, y| {
            if let Some(d) = w.upgrade() {
                d.area.set_cursor_from_name(d.under(x, y).map(|_| "pointer"));
            }
        });
        self.area.add_controller(motion);
        let w = Rc::downgrade(self);
        self.area.connect_query_tooltip(move |_, x, y, _, tip| {
            let Some(d) = w.upgrade() else { return false };
            let (on, scene) = (d.under(x as f64, y as f64), d.scene.borrow().clone());
            let Some(i) = on.and_then(|i| scene.as_ref()?.items.get(i).cloned()) else { return false };
            tip.set_text(Some(&format!("{}: {}", i.name, i.detail)));
            true
        });
        for (b, to) in [(&self.to_about, "help"), (&self.about.to_pick, "told")] {
            let s = self.side.downgrade();
            b.connect_clicked(move |_| {
                if let Some(s) = s.upgrade() {
                    s.set_visible_child_name(to);
                }
            });
        }
        let w = Rc::downgrade(self);
        self.help.connect_active_notify(move |b| {
            let Some(d) = w.upgrade().filter(|d| !d.narrow.get()) else { return };
            let mut c = d.ctx.config.borrow_mut();
            c.dismissed_tips.retain(|t| t != PANEL_CLOSED);
            if !b.is_active() {
                c.dismissed_tips.push(PANEL_CLOSED.into());
            }
            c.save();
        });
        let w = Rc::downgrade(self);
        let s = crate::suggest::Suggest::attach(&self.find, move |typed| w.upgrade().map_or(vec![], |d| (d.now().suggest)(&d.asks(String::new()), typed)));
        *self.suggest.borrow_mut() = Some(s);
        let w = Rc::downgrade(self);
        self.find.connect_activate(move |e| {
            if let Some(d) = w.upgrade() {
                d.go_to(&e.text());
            }
        });
        let w = Rc::downgrade(self);
        self.find.connect_search_changed(move |e| {
            e.remove_css_class("error");
            // emptied: any of them again
            if let Some(d) = w.upgrade().filter(|d| e.text().is_empty() && d.now().id == "quoted" && d.root.is_mapped()) {
                if d.scene.borrow().as_ref().is_some_and(|s| !s.subject.is_empty()) {
                    d.ask(String::new());
                }
            }
        });
        let w = Rc::downgrade(self);
        self.get.connect_clicked(move |_| {
            let Some(d) = w.upgrade() else { return };
            match d.wants.get() {
                Some(Get::Bible) => d.ctx.open_downloads(bible_sword::Kind::Bible),
                Some(Get::Volume) => {
                    d.ctx.volumes_wanted.set(true);
                    d.ctx.go("library");
                }
                None => {}
            }
        });
        // left on the way: what's still being worked out is no use
        let w = Rc::downgrade(self);
        self.root.connect_unmap(move |_| {
            if let Some(d) = w.upgrade() {
                d.gen.set(d.gen.get() + 1);
                d.busy.set_visible(false);
            }
        });
        let a = self.area.downgrade();
        self.ctx.on_colours(move || {
            if let Some(a) = a.upgrade() {
                a.queue_draw();
            }
        });
        let a = self.area.clone();
        adw::StyleManager::default().connect_dark_notify(move |_| a.queue_draw());
    }

    fn now(&self) -> &'static Kind {
        &KINDS[self.kind.get().min(KINDS.len() - 1)]
    }

    fn asks(&self, subject: String) -> Ask {
        Ask { subject, bible: self.ctx.bible(), lib: self.ctx.lib(), here: self.ctx.here.borrow().clone() }
    }

    /// What a drawing is made from: with another Bible open, or another
    /// volume here, it's worked out again.
    fn read_from(&self) -> String {
        if self.now().id == "quoted" {
            return quoted::volumes().join(" ");
        }
        self.ctx.bible().map(|m| m.name.clone()).unwrap_or_default()
    }

    /// Another drawing, as it was left.
    fn open(&self, id: &str) {
        let i = KINDS.iter().position(|k| k.id == id).unwrap_or(0);
        let k = &KINDS[i];
        if self.kind.replace(i) != i {
            crate::connections::switched(&self.ctx, &self.switch, k.id);
            self.about.show(k.id);
            while let Some(c) = self.about.change.first_child() {
                self.about.change.remove(&c);
            }
            if k.id == "river" {
                let w = self.me.borrow().clone();
                let subject = self.subjects.borrow().get(k.id).cloned().unwrap_or_default();
                self.about.change.append(&river::chips(&subject, move |s| {
                    if let Some(d) = w.upgrade() {
                        d.ask(s);
                    }
                }));
            }
            self.about.changes();
            let name = crate::connections::named(k.id).map_or_else(String::new, |d| t(d.name));
            self.to_about.set_child(Some(&adw::ButtonContent::builder().icon_name("go-previous-symbolic").label(with("About {name}", &[("name", &name)])).build()));
            self.find.set_text("");
            self.find.set_placeholder_text(Some(&t(k.find)));
            self.find.update_property(&[gtk::accessible::Property::Label(&t(k.find))]);
            self.find.set_visible(!k.find.is_empty());
            self.side.set_visible_child_name("help");
            self.scene.take();
            self.picked.set(None);
            self.laid.take();
        }
        let bible = self.read_from();
        let kept = self.scenes.borrow().get(k.id).filter(|(_, b)| *b == bible).map(|(s, _)| s.clone());
        match kept {
            Some(s) if self.scene.borrow().as_ref().is_some_and(|now| Rc::ptr_eq(now, &s)) => {}
            Some(s) => self.show(s),
            None => {
                let subject = self.subjects.borrow().get(k.id).cloned().unwrap_or_default();
                self.ask(subject);
            }
        }
    }

    /// Works it out, off the main loop: it may have a whole Bible to read.
    fn ask(&self, subject: String) {
        let k = self.now();
        let (gen, ask) = (self.gen.get() + 1, self.asks(subject));
        self.gen.set(gen);
        self.busy_says.set_text(&t(k.busy));
        self.busy.set_visible(true);
        let bible = self.read_from();
        let w = self.me.borrow().clone();
        glib::spawn_future_local(async move {
            let made = gio::spawn_blocking(move || (k.make)(&ask)).await;
            let Some(d) = w.upgrade().filter(|d| d.gen.get() == gen) else { return };
            d.busy.set_visible(false);
            match made {
                Ok(Ok(s)) => {
                    let s = Rc::new(s);
                    d.subjects.borrow_mut().insert(k.id, s.subject.clone());
                    d.scenes.borrow_mut().insert(k.id, (s.clone(), bible));
                    d.show(s);
                }
                Ok(Err(s)) => d.cannot(&s),
                Err(_) => d.cannot(&Sorry { title: t("This drawing didn’t work"), says: t("Try another, or open it again."), get: None }),
            }
        });
    }

    fn show(&self, s: Rc<Scene>) {
        self.about.to_pick.set_label(&s.title);
        self.about.to_pick.set_visible(true);
        self.pics.set_visible_child_name(match &s.picture {
            Picture::Marks(_) => "marks",
            Picture::Way(d) => {
                let way = self.way.get_or_init(|| {
                    let w = self.me.borrow().clone();
                    let way = between::Way::new(&self.ctx, move |s| {
                        if let Some(d) = w.upgrade() {
                            d.ask(s);
                        }
                    });
                    self.pics.add_named(&way.root, Some("way"));
                    way
                });
                way.show(d);
                "way"
            }
            Picture::Map(d) => {
                self.on_map(d, None, true);
                "map"
            }
        });
        self.to_bar(&s.bar, &s.credit);
        self.area.update_property(&[gtk::accessible::Property::Label(&s.bar)]);
        *self.scene.borrow_mut() = Some(s);
        self.picked.set(None);
        self.laid.take();
        self.tell();
        self.area.queue_draw();
    }

    /// Places and what joins them, on the map. `fit`: all in view.
    fn on_map(&self, d: &places::Drawn, picked: Option<usize>, fit: bool) {
        let map = self.map.get_or_init(|| {
            let w = self.me.borrow().clone();
            let (map, frame) = crate::map::MapView::alone(&self.ctx, move |pin| {
                if let Some(d) = w.upgrade() {
                    let on = d.pins.borrow().get(pin).copied().flatten();
                    d.pick(on);
                }
            });
            let (zoom, buttons) = crate::drawing_panel::zoom("Fit");
            map.zoomed_by(&buttons);
            let over = gtk::Overlay::builder().child(&frame).build();
            over.add_overlay(&zoom);
            self.pics.add_named(&over, Some("map"));
            map
        });
        let (places, pins, route) = d.route(picked);
        *self.pins.borrow_mut() = pins;
        map.set_route(&places, route, fit);
    }

    fn cannot(&self, s: &Sorry) {
        self.scene.take();
        self.scenes.borrow_mut().remove(self.now().id);
        self.sorry.set_title(&glib::markup_escape_text(&s.title));
        self.sorry.set_description(Some(&glib::markup_escape_text(&s.says)));
        self.wants.set(s.get);
        self.get.set_visible(s.get.is_some());
        self.get.set_label(&match s.get {
            Some(Get::Bible) => t("Get a Bible"),
            Some(Get::Volume) => t("Get a Volume"),
            None => String::new(),
        });
        self.pics.set_visible_child_name("sorry");
        self.about.to_pick.set_visible(false);
        self.side.set_visible_child_name("help");
        self.to_bar("", "");
    }

    fn to_bar(&self, left: &str, right: &str) {
        self.ctx.bar().page("drawing", glib::markup_escape_text(left).to_string(), glib::markup_escape_text(right).to_string());
    }

    /// What's typed in the search box, put in the middle.
    fn go_to(&self, typed: &str) {
        if typed.trim().is_empty() {
            return;
        }
        match (self.now().meant)(&self.asks(String::new()), typed) {
            Some(s) => {
                self.ask(s);
                self.turn_to_told();
            }
            None => {
                self.find.add_css_class("error");
                let says = with(self.now().none, &[("name", typed.trim())]);
                self.ctx.say(&says);
                self.to_bar(&says, self.scene.borrow().as_ref().map_or("", |s| &s.credit));
            }
        }
    }

    /// The panel turns to what's picked, and opens for it.
    fn turn_to_told(&self) {
        self.side.set_visible_child_name("told");
        if !self.narrow.get() {
            self.help.set_active(true);
        }
    }

    fn under(&self, x: f64, y: f64) -> Option<usize> {
        self.laid.borrow().as_ref().and_then(|(_, m)| marks::hit(m, (x, y)))
    }

    /// Something in the drawing, or its list: what it is, in the panel.
    fn pick(&self, i: Option<usize>) {
        let Some(s) = self.scene.borrow().clone() else { return };
        self.picked.set(i.filter(|i| *i < s.items.len()));
        if let Picture::Map(d) = &s.picture {
            self.on_map(d, self.picked.get(), false);
        }
        self.tell();
        self.turn_to_told();
        self.area.queue_draw();
        if let Some(i) = self.picked.get() {
            self.ctx.say(&format!("{}. {}", s.items[i].title, s.items[i].says));
        }
    }

    fn act(&self, go: &Go) {
        match go {
            Go::Middle(s) => self.ask(s.clone()),
            Go::Read(r) => self.ctx.open_ref(r),
            Go::Study(s) => self.ctx.open_word_study(s),
        }
    }

    /// The panel's side on what's in the middle: what's picked, its verses,
    /// and everything there is to pick.
    fn tell(&self) {
        let Some(s) = self.scene.borrow().clone() else { return };
        // (a button just pressed goes with the rest: the keyboard stays here)
        let typing = self.told.focus_child().is_some();
        while let Some(c) = self.told.first_child() {
            self.told.remove(&c);
        }
        let words = |x: &str, class: &[&str]| gtk::Label::builder().label(x).xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).max_width_chars(34).css_classes(class.iter().map(|c| c.to_string()).collect::<Vec<_>>()).build();
        let picked = self.picked.get().and_then(|i| s.items.get(i));
        let (title, says) = picked.map_or((&s.title, &s.says), |i| (&i.title, &i.says));
        let head = words(title, &["title-3"]);
        head.set_widget_name("drawing-title");
        self.told.append(&head);
        self.told.append(&words(says, &["body"]));
        if let Some(i) = picked {
            self.told.append(&self.opened(i.opens.clone()));
            if let Some((label, go)) = &i.go {
                let b = gtk::Button::builder().label(label).halign(gtk::Align::Start).build();
                b.set_widget_name("drawing-go");
                let (w, go) = (self.me.borrow().clone(), go.clone());
                b.connect_clicked(move |_| {
                    // (once the press is over: the button goes with the rest)
                    let (w, go) = (w.clone(), go.clone());
                    glib::idle_add_local_once(move || {
                        if let Some(d) = w.upgrade() {
                            d.act(&go);
                        }
                    });
                });
                self.told.append(&b);
            }
        }
        self.told.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        self.told.append(&words(&s.list, &["heading", "dim-label"]));
        if !s.items.is_empty() {
            self.told.append(&self.everything(&s));
        }
        if typing {
            self.to_about.grab_focus();
        }
    }

    /// Verses to open, a few at first.
    fn opened(&self, all: Vec<Opens>) -> gtk::Box {
        let ctx = self.ctx.clone();
        let verse = move |o: Opens| {
            let b = gtk::Button::builder().child(&gtk::Label::builder().label(o.says()).xalign(0.0).wrap(true).max_width_chars(32).build()).halign(gtk::Align::Start).css_classes(["link", "drawing-verse"]).build();
            let c = ctx.clone();
            b.connect_clicked(move |b| match &o {
                Opens::Verse(r) | Opens::Said(_, r) | Opens::Pair(r, _) => crate::peek::at(&c, b, r),
                Opens::Volume(_, m) => c.open_volume_at(m.id, m.part, m.para),
            });
            b
        };
        a_few(all.len(), FIRST, "drawing-opens", move |i| match &all[i] {
            Opens::Pair(a, z) => {
                let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                row.append(&verse(Opens::Verse(a.clone())));
                row.append(&gtk::Label::builder().label(t("and")).css_classes(["dim-label"]).build());
                row.append(&verse(Opens::Verse(z.clone())));
                row.upcast()
            }
            o => verse(o.clone()).upcast(),
        })
    }

    /// All that's in the drawing, to pick: the same as pressing it there.
    fn everything(&self, s: &Rc<Scene>) -> gtk::Box {
        let (me, s, picked) = (self.me.borrow().clone(), s.clone(), self.picked.get());
        let all = a_few(s.items.len(), 12.max(picked.map_or(0, |p| p + 1)), "drawing-item", move |i| {
            let it = &s.items[i];
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            row.append(&gtk::Label::builder().label(&it.name).xalign(0.0).hexpand(true).ellipsize(gtk::pango::EllipsizeMode::End).build());
            row.append(&gtk::Label::builder().label(&it.detail).css_classes(["dim-label", "caption", "numeric"]).build());
            if picked == Some(i) {
                row.append(&gtk::Image::from_icon_name("object-select-symbolic"));
            }
            let b = gtk::Button::builder().child(&row).css_classes(["flat", "drawing-row"]).build();
            b.update_property(&[gtk::accessible::Property::Label(&format!("{}, {}", it.name, it.detail))]);
            b.update_state(&[gtk::accessible::State::Selected(Some(picked == Some(i)))]);
            let w = me.clone();
            b.connect_clicked(move |_| {
                let w = w.clone();
                glib::idle_add_local_once(move || {
                    if let Some(d) = w.upgrade() {
                        d.pick(Some(i));
                    }
                });
            });
            b.upcast()
        });
        all.set_widget_name("drawing-list");
        all
    }

    fn draw(&self, a: &gtk::DrawingArea, cr: &gtk::cairo::Context, w: i32, h: i32) {
        let Some(s) = self.scene.borrow().clone() else { return };
        let Picture::Marks(p) = &s.picture else { return };
        let pl = a.create_pango_layout(None);
        if self.laid.borrow().as_ref().is_none_or(|(size, _)| *size != (w, h)) {
            let wide = |x: &str, size: f64, bold: bool, serif: bool| marks::measured(&pl, x, size, bold, serif);
            let all = p.lay(&marks::Room { w: w as f64, h: h as f64, wide: &wide });
            *self.laid.borrow_mut() = Some(((w, h), all));
        }
        let c = a.color();
        #[allow(deprecated)]
        let back = a.style_context().lookup_color("window_bg_color").unwrap_or(c);
        let rgb = |c: gtk::gdk::RGBA| (c.red() as f64, c.green() as f64, c.blue() as f64);
        let page = marks::Page { text: rgb(c), page: rgb(back) };
        if let Some((_, all)) = self.laid.borrow().as_ref() {
            marks::paint(cr, &pl, all, &page, self.picked.get());
        }
    }
}

/// A column of buttons, `first` of them, and a button for the next ones.
fn a_few(n: usize, first: usize, name: &'static str, each: impl Fn(usize) -> gtk::Widget + 'static) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 2);
    let list = gtk::Box::new(gtk::Orientation::Vertical, 2);
    let more = gtk::Button::builder().css_classes(["flat"]).halign(gtk::Align::Start).build();
    more.set_widget_name("drawing-more");
    let shown = Rc::new(Cell::new(0));
    let fill = {
        let (list, more, shown) = (list.downgrade(), more.downgrade(), shown.clone());
        move |by: usize| {
            let (Some(list), Some(more)) = (list.upgrade(), more.upgrade()) else { return };
            let (from, to) = (shown.get(), (shown.get() + by).min(n));
            let mut next = None;
            for i in from..to {
                let w = each(i);
                w.set_widget_name(name);
                list.append(&w);
                next.get_or_insert(w);
            }
            shown.set(to);
            // (the button that had the keyboard may go)
            if more.has_focus() {
                next.iter().for_each(|w| {
                    w.child_focus(gtk::DirectionType::TabForward);
                });
            }
            more.set_visible(to < n);
            more.set_label(&format!("{} ({})", t("Show More"), n - to));
        }
    };
    fill(first);
    more.connect_clicked(move |_| fill(MORE));
    b.append(&list);
    b.append(&more);
    b
}

impl Section for Drawings {
    fn id(&self) -> &'static str {
        "drawing"
    }
    // (under Connections in the sidebar, which opens them all)
    fn title(&self) -> &'static str {
        crate::i18n::ts("Connections")
    }
    fn icon(&self) -> &'static str {
        "view-grid-symbolic"
    }
    fn in_sidebar(&self) -> bool {
        false
    }
    fn widget(&self) -> gtk::Widget {
        self.root.clone().upcast()
    }
    fn set_narrow(&self, on: bool) {
        // no room beside the drawing: the panel opens when asked for
        self.narrow.set(on);
        let open = !on && !self.ctx.config.borrow().dismissed_tips.iter().any(|t| t == PANEL_CLOSED);
        self.help.set_active(open);
        self.find.set_width_chars(if on { 8 } else { 16 });
    }
    fn shown(&self) {
        if !self.narrow.get() && !self.ctx.config.borrow().dismissed_tips.iter().any(|t| t == PANEL_CLOSED) {
            self.help.set_active(true);
        }
        let _ = &self.revealer;
        let id = self.ctx.drawing.get();
        self.open(id);
    }
    fn refresh(&self) {
        // a Bible or a volume came or went: worked out again when next shown
        self.scenes.borrow_mut().clear();
        if self.root.is_mapped() {
            self.open(self.now().id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_drawing_here_is_under_connections_and_speaks_spanish() {
        for k in KINDS {
            assert!(crate::connections::named(k.id).is_some(), "{}", k.id);
        }
        let left: Vec<&str> = said().into_iter().filter(|s| !crate::i18n::in_spanish(s)).collect();
        assert!(left.is_empty(), "not in Spanish: {left:#?}");
    }
}
