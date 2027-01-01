//! The map through time: what the timeline says happened, year after year,
//! with the places its verses name; or one person, followed through the
//! places named with them. Being named with a place isn't being there, so
//! only the stops where the text says they went are joined, and the rest
//! wait for your tick.

use crate::ctx::{margins, page, Ctx, Section};
use crate::i18n::{t, with, years};
use crate::map::{MapView, Route};
use crate::placed::{place_in, same};
use adw::prelude::*;
use bible_core::people::{people, Kind};
use bible_core::places::{places, Place};
use bible_core::refs::parse_osis;
use bible_core::timeline::{ref_label, span, timeline, Event};
use bible_core::{v11n, Ref};
use gtk::glib;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

/// The years shown: Abraham to the last of the New Testament.
const FROM: i32 = -2200;
const TO: i32 = 110;
/// From here on the years are drawn wider: ten of the events are in the last
/// century of twenty-three, and lay on one another.
const TURN: f64 = -10.0;
const LATE: f64 = 0.24;

/// Where a year is on the line, 0 to 1, and back.
fn along(y: f64) -> f64 {
    if y < TURN {
        (y - FROM as f64) / (TURN - FROM as f64) * (1.0 - LATE)
    } else {
        1.0 - LATE + (y - TURN) / (TO as f64 - TURN) * LATE
    }
}

fn year_at(f: f64) -> f64 {
    if f < 1.0 - LATE {
        FROM as f64 + f / (1.0 - LATE) * (TURN - FROM as f64)
    } else {
        TURN + (f - 1.0 + LATE) / LATE * (TO as f64 - TURN)
    }
}

/// How long each event stays when it plays.
const HOLD: std::time::Duration = std::time::Duration::from_millis(3800);
/// More rows than this and the list is slow, and no one reads it.
const MOST: usize = 400;

/// Where the text says someone went, by the verse that says so, for the few
/// whose way it tells: (the person, their stops). Everyone else's you tick.
type Way = (&'static str, &'static [(&'static str, &'static str)]);
const WAYS: &[Way] = &[
    ("Abraham@Gen.11.26", &[
        ("Gen.11.31", "Ur"), ("Gen.11.31", "Haran"), ("Gen.12.6", "Shechem"), ("Gen.12.8", "Bethel"), ("Gen.12.10", "Egypt"), ("Gen.13.3", "Bethel"), ("Gen.13.18", "Hebron"),
        ("Gen.14.15", "Hobah"), ("Gen.18.1", "Mamre"), ("Gen.20.1", "Gerar"), ("Gen.21.33", "Beersheba"), ("Gen.22.2", "Moriah Mount"), ("Gen.22.19", "Beersheba"), ("Gen.23.2", "Hebron"),
    ]),
    ("Israel@Gen.25.26", &[
        ("Gen.28.10", "Beersheba"), ("Gen.28.19", "Bethel"), ("Gen.29.4", "Haran"), ("Gen.31.25", "Gilead"), ("Gen.32.2", "Mahanaim"), ("Gen.32.22", "Jabbok"), ("Gen.32.30", "Peniel"),
        ("Gen.33.17", "Succoth"), ("Gen.33.18", "Shechem"), ("Gen.35.6", "Bethel"), ("Gen.35.21", "Tower of Eder"), ("Gen.35.27", "Hebron"), ("Gen.46.1", "Beersheba"), ("Gen.46.28", "Goshen"),
    ]),
    // the camps of Numbers 33, "under the hand of Moses and Aaron", that
    // someone can place (the Red Sea's dot is the middle of the sea)
    ("Moses@Exo.2.10", &[
        ("Exod.2.15", "Midian"), ("Exod.3.1", "Sinai"), ("Exod.4.20", "Egypt"), ("Num.33.3", "Rameses"), ("Num.33.5", "Succoth"), ("Num.33.6", "Etham"), ("Num.33.7", "Migdol"),
        ("Num.33.8", "Marah"), ("Num.33.9", "Elim"), ("Num.33.11", "Sin"), ("Num.33.12", "Dophkah"), ("Num.33.14", "Rephidim"),
        ("Num.33.17", "Hazeroth"),
        ("Num.33.32", "Hor-haggidgad"),
        ("Num.33.35", "Ezion-geber"), ("Num.33.36", "Kadesh"), ("Num.33.37", "Hor Mount"), ("Num.33.42", "Punon"),
        ("Num.33.45", "Dibon"), ("Num.33.47", "Nebo Mount"),
    ]),
    ("Elijah@1Ki.17.1", &[
        ("1Kgs.17.5", "Cherith"), ("1Kgs.17.10", "Zarephath"), ("1Kgs.18.42", "Carmel Mount"), ("1Kgs.18.46", "Jezreel"), ("1Kgs.19.3", "Beersheba"), ("1Kgs.19.8", "Sinai"),
        ("2Kgs.2.1", "Gilgal"), ("2Kgs.2.2", "Bethel"), ("2Kgs.2.4", "Jericho"), ("2Kgs.2.7", "Jordan"),
    ]),
    ("Paul@Act.7.58", &[
        ("Acts.9.8", "Damascus"), ("Acts.9.26", "Jerusalem"), ("Acts.9.30", "Caesarea"), ("Acts.9.30", "Tarsus"), ("Acts.11.26", "Antioch"), ("Acts.12.25", "Jerusalem"),
        ("Acts.13.1", "Antioch"), ("Acts.13.4", "Seleucia"), ("Acts.13.5", "Salamis"), ("Acts.13.6", "Paphos"), ("Acts.13.13", "Perga"), ("Acts.13.14", "Antioch"), ("Acts.13.51", "Iconium"),
        ("Acts.14.8", "Lystra"), ("Acts.14.20", "Derbe"), ("Acts.14.21", "Lystra"), ("Acts.14.21", "Iconium"), ("Acts.14.21", "Antioch"), ("Acts.14.25", "Perga"), ("Acts.14.25", "Attalia"),
        ("Acts.14.26", "Antioch"), ("Acts.15.4", "Jerusalem"), ("Acts.15.35", "Antioch"),
        ("Acts.16.1", "Derbe"), ("Acts.16.1", "Lystra"), ("Acts.16.6", "Phrygia"), ("Acts.16.6", "Galatia"), ("Acts.16.8", "Troas"), ("Acts.16.11", "Samothrace"), ("Acts.16.11", "Neapolis"), ("Acts.16.12", "Philippi"), ("Acts.17.1", "Amphipolis"),
        ("Acts.17.1", "Apollonia"), ("Acts.17.1", "Thessalonica"), ("Acts.17.10", "Berea"), ("Acts.17.15", "Athens"), ("Acts.17.22", "Areopagus"), ("Acts.18.1", "Corinth"), ("Acts.18.18", "Cenchreae"), ("Acts.18.19", "Ephesus"),
        ("Acts.18.22", "Caesarea"), ("Acts.18.22", "Antioch"),
        ("Acts.19.1", "Ephesus"), ("Acts.20.2", "Greece"), ("Acts.20.6", "Philippi"), ("Acts.20.6", "Troas"), ("Acts.20.14", "Assos"), ("Acts.20.14", "Mitylene"), ("Acts.20.15", "Samos"),
        ("Acts.20.15", "Miletus"), ("Acts.21.1", "Cos"), ("Acts.21.1", "Rhodes"), ("Acts.21.1", "Patara"), ("Acts.21.3", "Tyre"), ("Acts.21.7", "Acco"), ("Acts.21.8", "Caesarea"),
        ("Acts.21.17", "Jerusalem"), ("Acts.23.31", "Antipatris"), ("Acts.23.33", "Caesarea"),
        ("Acts.27.3", "Sidon"), ("Acts.27.5", "Myra"), ("Acts.27.8", "Fair Havens"), ("Acts.28.1", "Malta"), ("Acts.28.12", "Syracuse"), ("Acts.28.13", "Rhegium"), ("Acts.28.13", "Puteoli"),
        ("Acts.28.15", "Forum of Appius"), ("Acts.28.15", "Three Taverns"), ("Acts.28.16", "Rome"),
    ]),
];
/// A part of someone's way with a name people know it by: who, and the verses
/// of `WAYS` it goes from and to. Nothing in it that isn't there.
type Journey = (&'static str, &'static str, &'static str, &'static str);
const JOURNEYS: &[Journey] = &[
    ("Abraham goes to Canaan", "Abraham@Gen.11.26", "Gen.11.31", "Gen.13.18"),
    ("Jacob goes to Haran and back", "Israel@Gen.25.26", "Gen.28.10", "Gen.35.27"),
    ("Moses leaves Egypt", "Moses@Exo.2.10", "Num.33.3", "Num.33.47"),
    ("Elijah flees to Horeb", "Elijah@1Ki.17.1", "1Kgs.18.46", "1Kgs.19.8"),
    ("Paul’s first journey", "Paul@Act.7.58", "Acts.13.1", "Acts.14.26"),
    ("Paul’s second journey", "Paul@Act.7.58", "Acts.15.35", "Acts.18.22"),
    ("Paul’s third journey", "Paul@Act.7.58", "Acts.19.1", "Acts.21.17"),
    ("Paul sails to Rome", "Paul@Act.7.58", "Acts.23.33", "Acts.28.16"),
];

/// Whether a verse is in a journey.
fn on_it(j: &Journey, r: &Ref) -> bool {
    let n = |r: &Ref| (v11n::kjv().books.iter().position(|b| b.osis == r.book), r.chapter, r.verse);
    let (Some(a), Some(z)) = (parse_osis(j.2), parse_osis(j.3)) else { return false };
    (n(&a)..=n(&z)).contains(&n(r))
}

/// The journeys these words are of: by any word of the name, or "journey".
fn journeys_by(typed: &str) -> Vec<usize> {
    let plain = bible_core::refs::plain;
    let q = plain(&typed.trim().to_lowercase());
    let all = [plain(&t("journey")), plain("journey")];
    (0..JOURNEYS.len())
        .filter(|i| {
            let name = plain(&t(JOURNEYS[*i].0).to_lowercase());
            let asked = all.iter().any(|a| q.len() > 2 && (a.starts_with(&q) || q.trim_end_matches('s') == a));
            asked || name.starts_with(&q) || name.split(|c: char| !c.is_alphanumeric()).any(|w| !w.is_empty() && w.starts_with(&q)) || (q.contains(' ') && name.contains(&q))
        })
        .collect()
}

/// Offered before you type, with those above.
const KNOWN: &[&str] = &["Joshua@Exo.17.9", "David@Rut.4.17", "Jesus@Isa.7.14", "Peter@Mat.4.18"];

/// A place where a verse names it with someone.
#[derive(Clone)]
struct Stop {
    place: &'static Place,
    at: Ref,
    /// the text says they went there
    went: bool,
}

impl Stop {
    fn key(&self) -> String {
        format!("{} {}", self.at.uri().trim_start_matches("bible://"), self.place.name)
    }
}

/// The places a verse names.
fn named_in(r: &Ref) -> Vec<&'static Place> {
    places().in_chapter(&r.book, r.chapter).into_iter().filter(|(_, vs)| vs.contains(&r.verse)).map(|(p, _)| p).collect()
}

/// Every place named with someone, in the Bible's order, and those where the
/// text says they went. `text` is a verse's words, for the order within it.
fn stops_of(who: usize, text: impl Fn(&Ref) -> Option<String>) -> Vec<Stop> {
    let p = &people().list[who];
    let way = WAYS.iter().find(|w| w.0 == p.id).map(|w| w.1).unwrap_or_default();
    let book = |r: &Ref| v11n::kjv().books.iter().position(|b| b.osis == r.book).unwrap_or(usize::MAX);
    // after Genesis "Israel" is the nation
    let man = |r: &Ref| p.id != "Israel@Gen.25.26" || r.book == "Gen";
    let mut verses: Vec<Ref> = p.refs.iter().filter_map(|r| parse_osis(r)).filter(man).chain(way.iter().filter_map(|w| parse_osis(w.0))).collect();
    verses.sort_by_key(|r| (book(r), r.chapter, r.verse));
    verses.dedup_by(|a, b| a.book == b.book && a.chapter == b.chapter && a.verse == b.verse);
    let mut out: Vec<Stop> = vec![];
    for r in verses {
        let osis = format!("{}.{}.{}", r.book, r.chapter, r.verse);
        let mut here = named_in(&r);
        let order = |p: &Place| way.iter().position(|w| w.0 == osis && w.1 == p.name);
        if here.len() > 1 {
            let words = text(&r).unwrap_or_default();
            // (where they went in the order they went, among the rest)
            here.sort_by_key(|p| (order(p).is_none(), order(p).unwrap_or(0), place_in(&words, &p.name)));
        }
        for place in here {
            let went = order(place).is_some();
            match out.last_mut() {
                // named again before another is: one stop
                Some(l) if same(l.place, place) => {
                    if went && !l.went {
                        l.went = true;
                        l.at = r.clone();
                    }
                }
                _ => out.push(Stop { place, at: r.clone(), went }),
            }
        }
    }
    out
}

/// The events of the Bible's own history, in order.
fn events() -> Vec<&'static Event> {
    let mut v: Vec<&Event> = timeline().events.iter().filter(|e| e.lane == "bible" && (FROM..=TO).contains(&e.start)).collect();
    v.sort_by_key(|e| (e.start, e.end()));
    v
}

/// The event to begin at for a chapter: one its verses tell of, else the one
/// nearest its time. None where it has no time (a Psalm) or is from after the
/// events (the letters are dated; they have one).
fn at_chapter(book: &str, chapter: u16) -> Option<usize> {
    let ev = events();
    let told = |e: &&Event| {
        e.refs.iter().any(|r| {
            let (a, z) = r.split_once('-').unwrap_or((r, r));
            matches!((parse_osis(a), parse_osis(z)), (Some(a), Some(z)) if a.book == book && (a.chapter..=z.chapter.max(a.chapter)).contains(&chapter))
        })
    };
    // (the shortest of them: the Council, and not the journeys it's within)
    if let Some((i, _)) = ev.iter().enumerate().filter(|(_, e)| told(e)).min_by_key(|(_, e)| e.end() - e.start) {
        return Some(i);
    }
    let (s, e) = timeline().when(book, chapter)?;
    let mid = (s + e) / 2;
    (0..ev.len()).min_by_key(|i| (ev[*i].start - mid).abs())
}

/// What else was so in an event's first year: who ruled, who prophesied.
fn meanwhile(e: &Event) -> Vec<&'static Event> {
    ["powers", "rulers", "united", "israel", "judah", "prophets"]
        .iter()
        .flat_map(|lane| timeline().events.iter().filter(move |x| x.lane == *lane && x.end() > x.start && (x.start..=x.end()).contains(&e.start)).take(2))
        .take(6)
        .collect()
}

/// The places an event's verses name, the most named first.
fn places_of(e: &Event) -> Vec<&'static Place> {
    let mut found: Vec<(&'static Place, usize)> = vec![];
    for r in &e.refs {
        let (a, b) = r.split_once('-').unwrap_or((r, r));
        let (Some(a), Some(b)) = (parse_osis(a), parse_osis(b)) else { continue };
        for c in a.chapter..=b.chapter {
            for (p, vs) in places().in_chapter(&a.book, c) {
                let n = vs.iter().filter(|v| (c > a.chapter || **v >= a.verse) && (c < b.chapter || b.verse == 0 || **v <= b.verse)).count();
                if n == 0 {
                    continue;
                }
                match found.iter_mut().find(|f| same(f.0, p)) {
                    Some(f) => f.1 += n,
                    None => found.push((p, n)),
                }
            }
        }
    }
    found.sort_by_key(|f| std::cmp::Reverse(f.1));
    found.into_iter().map(|f| f.0).take(12).collect()
}

/// What's looked at.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Look {
    Year,
    Who(usize),
    /// one of `JOURNEYS`
    Way(usize),
    At(usize),
}

pub struct Atlas {
    ctx: Rc<Ctx>,
    root: adw::ToolbarView,
    title: adw::WindowTitle,
    split: gtk::Box,
    side: gtk::Box,
    map: Rc<MapView>,
    find: gtk::MenuButton,
    stop: gtk::Button,
    /// Through Time, A Person, This Chapter
    way: Vec<gtk::ToggleButton>,
    /// under the map: the years, or the verse of the stop picked
    under: gtk::Stack,
    line: gtk::DrawingArea,
    play: gtk::Button,
    year: gtk::Label,
    place: gtk::Label,
    verse: gtk::Button,
    words: gtk::Label,
    goes: gtk::Button,
    prev: gtk::Button,
    next: gtk::Button,
    look: Cell<Look>,
    /// which event
    now: Cell<usize>,
    /// where the marker is, on its way to the event's year
    marker: Cell<f64>,
    playing: Cell<u32>,
    plays: Cell<bool>,
    stops: RefCell<Vec<Stop>>,
    ticked: RefCell<Vec<String>>,
    /// one journey of theirs is shown, not all of their way
    journey: Cell<bool>,
    at: Cell<usize>,
    list: gtk::ListBox,
    count: gtk::Label,
    /// the chapter it was last opened from
    from: RefCell<(String, u16)>,
    /// what was said last
    said: RefCell<String>,
    filling: Cell<bool>,
    me: RefCell<Weak<Atlas>>,
}

fn quiet(s: &str) -> gtk::Label {
    gtk::Label::builder().label(s).wrap(true).xalign(0.0).max_width_chars(1).hexpand(true).css_classes(["dim-label", "caption"]).build()
}

fn head(s: &str) -> gtk::Label {
    gtk::Label::builder().label(s).wrap(true).xalign(0.0).css_classes(["heading"]).build()
}

impl Atlas {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<Atlas> {
        let split = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        let (root, hb) = page(ctx, "Map", "", &split);
        // what's shown, for the log and the tests: the page itself says it at
        // its side, and the header has the three ways in
        let title = adw::WindowTitle::new(&t("Map"), "");
        let (ways, way) = crate::map::ways(ctx, 0);
        hb.set_title_widget(Some(&ways));
        let find = gtk::MenuButton::builder().tooltip_text(t("Follow someone, or find a place")).build();
        find.set_widget_name("atlas-find");
        let b = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        b.append(&gtk::Image::from_icon_name("system-search-symbolic"));
        let says = gtk::Label::new(Some(&t("Follow Someone")));
        says.set_widget_name("atlas-find-words");
        b.append(&says);
        find.set_child(Some(&b));
        hb.pack_start(&find);
        let stop = gtk::Button::builder().label(t("Back to the Years")).css_classes(["flat"]).visible(false).build();
        stop.set_widget_name("atlas-years");

        // the years
        let play = gtk::Button::builder().icon_name("media-playback-start-symbolic").css_classes(["circular", "suggested-action"]).valign(gtk::Align::Center).build();
        play.set_widget_name("atlas-play");
        let back = gtk::Button::builder().icon_name("go-previous-symbolic").css_classes(["flat", "circular"]).valign(gtk::Align::Center).tooltip_text(t("What happened before")).build();
        let on = gtk::Button::builder().icon_name("go-next-symbolic").css_classes(["flat", "circular"]).valign(gtk::Align::Center).tooltip_text(t("What happened next")).build();
        on.set_widget_name("atlas-next");
        let year = gtk::Label::builder().css_classes(["title-3", "numeric"]).xalign(0.0).width_chars(12).build();
        year.set_widget_name("atlas-year");
        let line = gtk::DrawingArea::builder().hexpand(true).content_height(58).accessible_role(gtk::AccessibleRole::Img).build();
        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        for b in [&back, &play, &on] {
            buttons.append(b);
        }
        let first = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        first.append(&buttons);
        first.append(&year);
        let bar = gtk::Box::new(gtk::Orientation::Vertical, 4);
        margins(&bar, 10);
        bar.append(&first);
        bar.append(&line);

        // a stop's verse
        let place = gtk::Label::builder().xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["heading"]).build();
        let verse = gtk::Button::builder().css_classes(["flat"]).build();
        let gap = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        gap.set_hexpand(true);
        let prev = gtk::Button::builder().label(t("Previous")).tooltip_text(t("The stop before")).build();
        let next = gtk::Button::builder().label(t("Next")).tooltip_text(t("The stop after")).build();
        next.set_widget_name("atlas-stop-next");
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        top.append(&place);
        top.append(&verse);
        top.append(&gap);
        let goes = gtk::Button::builder().icon_name("media-playback-start-symbolic").css_classes(["circular", "suggested-action"]).valign(gtk::Align::Center).build();
        goes.set_widget_name("atlas-goes");
        top.append(&goes);
        top.append(&prev);
        top.append(&next);
        let words = gtk::Label::builder().xalign(0.0).yalign(0.0).wrap(true).css_classes(["scripture-snippet", "journey-text"]).build();
        let card = gtk::Box::new(gtk::Orientation::Vertical, 4);
        margins(&card, 10);
        card.append(&top);
        card.append(&gtk::ScrolledWindow::builder().focusable(false).child(&words).hscrollbar_policy(gtk::PolicyType::Never).height_request(66).build());
        let under = gtk::Stack::new();
        under.add_named(&bar, Some("years"));
        under.add_named(&card, Some("stop"));

        let side = gtk::Box::new(gtk::Orientation::Vertical, 0);
        side.set_size_request(310, -1);
        side.set_hexpand(false);
        let list = gtk::ListBox::new();
        list.add_css_class("navigation-sidebar");
        list.set_widget_name("atlas-stops");
        list.update_property(&[gtk::accessible::Property::Label(&t("Places, in the order the text names them"))]);

        let a = Rc::new_cyclic(|me: &Weak<Atlas>| {
            let w = me.clone();
            let (map, frame) = MapView::alone(ctx, move |pin| {
                if let Some(a) = w.upgrade() {
                    a.pin_picked(pin);
                }
            });
            frame.set_hexpand(true);
            let left = gtk::Box::new(gtk::Orientation::Vertical, 0);
            left.append(&frame);
            left.append(&under);
            left.append(&gtk::Label::builder().label(t(bible_core::places::CREDIT)).wrap(true).xalign(0.0).margin_start(12).margin_end(12).margin_bottom(6).css_classes(["dim-label", "caption"]).build());
            split.append(&left);
            split.append(&gtk::Separator::new(gtk::Orientation::Vertical));
            split.append(&side);
            Atlas {
                ctx: ctx.clone(),
                root,
                title,
                split,
                side,
                map,
                find,
                stop,
                under,
                line,
                play,
                year,
                place,
                verse,
                words,
                goes,
                prev,
                next,
                look: Cell::new(Look::Year),
                way,
                now: Cell::new(0),
                marker: Cell::new(FROM as f64),
                playing: Cell::new(0),
                plays: Cell::new(false),
                stops: RefCell::default(),
                ticked: RefCell::default(),
                journey: Cell::new(false),
                at: Cell::new(0),
                list,
                count: gtk::Label::builder().xalign(0.0).wrap(true).css_classes(["heading"]).build(),
                from: RefCell::default(),
                said: RefCell::default(),
                filling: Cell::new(false),
                me: RefCell::new(me.clone()),
            }
        });
        a.wire(&back, &on);
        a.find.set_popover(Some(&a.finder()));
        a
    }

    fn wire(self: &Rc<Self>, back: &gtk::Button, on: &gtk::Button) {
        let w = Rc::downgrade(self);
        self.line.set_draw_func(move |area, cr, wd, ht| {
            if let Some(a) = w.upgrade() {
                a.draw_line(area, cr, wd as f64, ht as f64);
            }
        });
        // a click on the years goes to what happened nearest
        let click = gtk::GestureClick::new();
        let w = Rc::downgrade(self);
        click.connect_released(move |_, _, x, _| {
            let Some(a) = w.upgrade() else { return };
            let y = year_at(((x - 8.0) / (a.line.width() as f64 - 16.0).max(1.0)).clamp(0.0, 1.0));
            let ev = events();
            let near = (0..ev.len()).min_by(|i, j| (ev[*i].start as f64 - y).abs().total_cmp(&(ev[*j].start as f64 - y).abs()));
            if let Some(i) = near {
                a.pause();
                a.go_to(i, false);
            }
        });
        self.line.add_controller(click);
        self.line.set_cursor_from_name(Some("pointer"));
        for (b, d) in [(back, -1i32), (on, 1)] {
            let w = Rc::downgrade(self);
            b.connect_clicked(move |_| {
                if let Some(a) = w.upgrade() {
                    a.pause();
                    let n = events().len() as i32;
                    a.go_to((a.now.get() as i32 + d).rem_euclid(n) as usize, false);
                }
            });
        }
        for b in [&self.play, &self.goes] {
            let w = Rc::downgrade(self);
            b.connect_clicked(move |_| {
                let Some(a) = w.upgrade() else { return };
                if a.plays.get() {
                    a.pause();
                } else {
                    a.start();
                }
            });
        }
        let w = Rc::downgrade(self);
        self.stop.connect_clicked(move |_| {
            if let Some(a) = w.upgrade() {
                a.show_years();
            }
        });
        let w = Rc::downgrade(self);
        self.ctx.set_map_way(move |way| {
            let Some(a) = w.upgrade() else { return };
            if way == 0 {
                a.show_years();
            } else if a.look.get() == Look::Year {
                // who? the list opens to say
                a.find.popup();
            }
            a.on_way(usize::from(a.look.get() != Look::Year));
        });
        for (b, step) in [(&self.prev, -1i32), (&self.next, 1)] {
            let w = Rc::downgrade(self);
            b.connect_clicked(move |_| {
                let Some(a) = w.upgrade() else { return };
                a.pause();
                if let Some(i) = a.beside(step) {
                    a.pick(i);
                }
            });
        }
        let w = Rc::downgrade(self);
        self.list.connect_row_selected(move |_, row| {
            if let (Some(a), Some(row)) = (w.upgrade().filter(|a| !a.filling.get()), row) {
                a.at.set(row.index() as usize);
                a.show_stop(false);
            }
        });
        let w = Rc::downgrade(self);
        self.verse.connect_clicked(move |_| {
            let Some(a) = w.upgrade() else { return };
            let to = a.stops.borrow().get(a.at.get()).map(|s| s.at.clone());
            if let Some(r) = to {
                a.ctx.open_ref(&r);
            }
        });
        let l = self.line.clone();
        adw::StyleManager::default().connect_dark_notify(move |_| l.queue_draw());
        self.play_says(false);
    }

    /// The menu to find someone, or a place.
    fn finder(self: &Rc<Self>) -> gtk::Popover {
        let col = gtk::Box::new(gtk::Orientation::Vertical, 8);
        col.set_size_request(300, -1);
        let entry = gtk::SearchEntry::builder().placeholder_text(t("Any name: a person or a place")).build();
        entry.set_widget_name("atlas-entry");
        entry.update_property(&[gtk::accessible::Property::Label(&t("Any name: a person or a place"))]);
        let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["navigation-sidebar"]).build();
        list.set_widget_name("atlas-found");
        col.append(&entry);
        col.append(&gtk::ScrolledWindow::builder().focusable(false).child(&list).hscrollbar_policy(gtk::PolicyType::Never).propagate_natural_height(true).max_content_height(380).build());
        let pop = gtk::Popover::builder().child(&col).build();
        let found: Rc<RefCell<Vec<Look>>> = Rc::default();
        let fill = {
            let (list, found, entry2) = (list.clone(), found.clone(), entry.clone());
            move |typed: &str| {
                while let Some(c) = list.first_child() {
                    list.remove(&c);
                }
                let q = typed.trim().to_lowercase();
                let all = people();
                let who: Vec<usize> = if q.is_empty() {
                    WAYS.iter().map(|w| w.0).chain(KNOWN.iter().copied()).filter_map(|id| all.find(id)).collect()
                } else {
                    all.search(&q).into_iter().filter(|i| all.list[*i].kind == Kind::Person && !all.list[*i].people).take(8).collect()
                };
                let mut at: Vec<usize> = if q.is_empty() { vec![] } else { (0..places().list.len()).filter(|i| [places().list[*i].said(), &places().list[*i].name].iter().any(|n| n.to_lowercase().starts_with(&q))).collect() };
                at.sort_by_key(|i| std::cmp::Reverse(places().list[*i].refs.len()));
                at.truncate(5);
                let mut f = found.borrow_mut();
                f.clear();
                let ways = if q.is_empty() { (0..JOURNEYS.len()).collect() } else { journeys_by(&q) };
                for l in ways.into_iter().map(Look::Way).chain(who.into_iter().map(Look::Who)).chain(at.into_iter().map(Look::At)) {
                    let (icon, name, note) = match l {
                        Look::Who(i) => ("avatar-default-symbolic", all.list[i].name.clone(), crate::characters::who(&all.list[i])),
                        Look::Way(i) => ("media-playlist-consecutive-symbolic", t(JOURNEYS[i].0), t("Journey")),
                        Look::At(i) => ("mark-location-symbolic", places().list[i].said().to_string(), t("Place")),
                        Look::Year => continue,
                    };
                    let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
                    row.append(&gtk::Image::from_icon_name(icon));
                    row.append(&gtk::Label::builder().label(&name).xalign(0.0).hexpand(true).build());
                    row.append(&gtk::Label::builder().label(&note).css_classes(["dim-label", "caption"]).ellipsize(gtk::pango::EllipsizeMode::End).max_width_chars(24).build());
                    let row = gtk::ListBoxRow::builder().child(&row).build();
                    row.update_property(&[gtk::accessible::Property::Label(&format!("{name}, {note}"))]);
                    list.append(&row);
                    f.push(l);
                }
                if f.is_empty() {
                    if !q.is_empty() {
                        entry2.announce(&t("No one and no place by that name"), gtk::AccessibleAnnouncementPriority::Medium);
                    }
                    let none = gtk::ListBoxRow::builder().child(&gtk::Label::builder().label(t("No one and no place by that name")).css_classes(["dim-label"]).build()).activatable(false).build();
                    list.append(&none);
                    // (a teacher typed "journey": whose journey the text tells)
                    let told: Vec<String> = WAYS.iter().filter_map(|w| all.find(w.0)).map(|i| all.list[i].name.clone()).collect();
                    let l = gtk::Label::builder().label(with("The text tells the way of {names}.", &[("names", &told.join(", "))])).wrap(true).xalign(0.0).max_width_chars(34).css_classes(["dim-label", "caption"]).build();
                    list.append(&gtk::ListBoxRow::builder().child(&l).activatable(false).focusable(false).build());
                } else if !q.is_empty() {
                    entry2.announce(&with("{n} found", &[("n", &f.len().to_string())]), gtk::AccessibleAnnouncementPriority::Medium);
                }
            }
        };
        let f = fill.clone();
        entry.connect_search_changed(move |e| f(&e.text()));
        let l = list.clone();
        entry.connect_activate(move |_| {
            if let Some(r) = l.row_at_index(0).filter(|r| r.is_activatable()) {
                r.emit_activate();
            }
        });
        let (w, p, fo) = (Rc::downgrade(self), pop.downgrade(), found.clone());
        list.connect_row_activated(move |_, row| {
            let look = fo.borrow().get(row.index() as usize).copied();
            if let Some(p) = p.upgrade() {
                p.popdown();
            }
            if let (Some(a), Some(l)) = (w.upgrade(), look) {
                match l {
                    Look::Who(i) => a.follow(i),
                    Look::Way(i) => a.go_along(i),
                    Look::At(i) => a.show_place(i),
                    Look::Year => {}
                }
            }
        });
        let e = entry.clone();
        pop.connect_show(move |_| {
            e.set_text("");
            fill("");
            e.grab_focus();
        });
        pop
    }

    fn clear_side(&self) {
        while let Some(c) = self.side.first_child() {
            self.side.remove(&c);
        }
        // (the list is used again: it's let go of by what scrolled it)
        if let Some(s) = self.list.ancestor(gtk::ScrolledWindow::static_type()).and_downcast::<gtk::ScrolledWindow>() {
            s.set_child(None::<&gtk::Widget>);
        }
        if self.count.parent().is_some() {
            self.count.unparent();
        }
    }

    /// For a screen reader: what a button changed is elsewhere on the page.
    fn say(&self, what: &str) {
        if self.root.is_mapped() {
            self.year.announce(what, gtk::AccessibleAnnouncementPriority::Medium);
        }
        self.said.replace(what.to_string());
    }

    /// Which of the three ways in this is.
    fn on_way(&self, n: usize) {
        for (i, w) in self.way.iter().enumerate() {
            w.set_active(i == n);
        }
    }

    // ---- year after year ----

    fn show_years(&self) {
        self.look.set(Look::Year);
        self.stop.set_visible(false);
        self.on_way(0);
        self.under.set_visible(true);
        self.under.set_visible_child_name("years");
        self.go_to(self.now.get(), false);
    }

    fn play_says(&self, on: bool) {
        for (b, off) in [(&self.play, "Play the years, stopping at what happened"), (&self.goes, "Play the way, from stop to stop")] {
            b.update_property(&[gtk::accessible::Property::Label(&t(if on { "Pause" } else { off }))]);
        }
        self.play.set_icon_name(if on { "media-playback-pause-symbolic" } else { "media-playback-start-symbolic" });
        self.play.set_tooltip_text(Some(&t(if on { "Pause" } else { "Play the years, stopping at what happened" })));
        self.goes.set_icon_name(if on { "media-playback-pause-symbolic" } else { "media-playback-start-symbolic" });
        self.goes.set_tooltip_text(Some(&t(if on { "Pause" } else { "Play the way, from stop to stop" })));
    }

    fn start(&self) {
        self.plays.set(true);
        self.play_says(true);
        let turn = self.playing.get() + 1;
        self.playing.set(turn);
        // at the end, from the beginning again
        if !self.can_go_on() {
            self.go_on(true);
        }
        let look = self.look.get();
        let w = self.me.borrow().clone();
        // a stop is a name and a verse; an event has more to read
        let hold = if look == Look::Year { HOLD } else { HOLD * 2 / 3 };
        glib::timeout_add_local(hold, move || {
            let Some(a) = w.upgrade().filter(|a| a.plays.get() && a.playing.get() == turn && a.look.get() == look) else { return glib::ControlFlow::Break };
            // (another page is in front: it waits for you)
            if !a.root.is_mapped() {
                a.pause();
                return glib::ControlFlow::Break;
            }
            a.go_on(false);
            if !a.can_go_on() {
                a.pause();
                return glib::ControlFlow::Break;
            }
            glib::ControlFlow::Continue
        });
    }

    fn can_go_on(&self) -> bool {
        match self.look.get() {
            Look::Year => self.now.get() + 1 < events().len(),
            _ => self.beside(1).is_some(),
        }
    }

    /// The next event or stop, or the first.
    fn go_on(&self, first: bool) {
        if self.look.get() == Look::Year {
            return self.go_to(if first { 0 } else { self.now.get() + 1 }, true);
        }
        let to = if first {
            let n = self.stops.borrow().len();
            (0..n).find(|i| self.is_on(*i)).or((n > 0).then_some(0))
        } else {
            self.beside(1)
        };
        if let Some(i) = to {
            self.pick(i);
        }
    }

    /// To a stop: its row picked and in sight, whoever has the keyboard.
    fn pick(&self, i: usize) {
        if let Some(s) = self.stops.borrow().get(i) {
            self.say(&format!("{}, {}: {}", s.place.said(), s.at, self.text(&s.at).unwrap_or_default()));
        }
        let Some(row) = self.list.row_at_index(i as i32) else { return };
        self.list.select_row(Some(&row));
        let adj = self.list.ancestor(gtk::ScrolledWindow::static_type()).and_downcast::<gtk::ScrolledWindow>().map(|s| s.vadjustment());
        if let (Some(adj), Some(p)) = (adj, row.compute_point(&self.list, &gtk::graphene::Point::new(0.0, 0.0))) {
            let (top, tall) = (p.y() as f64, row.height() as f64);
            if top < adj.value() || top + tall > adj.value() + adj.page_size() {
                adj.set_value(top - adj.page_size() / 3.0);
            }
        }
    }

    fn pause(&self) {
        self.plays.set(false);
        self.play_says(false);
    }

    /// To an event: the marker runs there, the map shows its places.
    fn go_to(&self, i: usize, playing: bool) {
        let ev = events();
        let i = i.min(ev.len() - 1);
        self.now.set(i);
        let e = ev[i];
        let when = years(&span(e.start, e.end(), e.approx));
        self.year.set_text(&when);
        let title = t(&e.title);
        self.title.set_subtitle(&format!("{title}, {when}"));
        self.line.update_property(&[gtk::accessible::Property::Label(&format!("{title}, {when}"))]);
        self.say(&format!("{title}, {when}"));
        let there = places_of(e);
        let route = Route { numbers: vec![vec![]; there.len()], legs: vec![], picked: None, ..Default::default() };
        self.map.set_route(&there, route, true);
        self.clear_side();
        let col = gtk::Box::new(gtk::Orientation::Vertical, 8);
        margins(&col, 14);
        let name = gtk::Label::builder().label(&title).wrap(true).xalign(0.0).css_classes(["title-3"]).build();
        name.set_widget_name("atlas-event");
        col.append(&name);
        col.append(&gtk::Label::builder().label(format!("{when}{}", timeline().era_at(e.start).map(|x| format!(" · {}", t(&x.title))).unwrap_or_default())).wrap(true).xalign(0.0).css_classes(["dim-label"]).build());
        if !e.summary.is_empty() {
            col.append(&gtk::Label::builder().label(t(&e.summary)).wrap(true).xalign(0.0).build());
        }
        if let Some(n) = &e.note {
            col.append(&quiet(&t(n)));
        }
        for r in &e.refs {
            let Some((r, label)) = ref_label(r) else { continue };
            let b = gtk::Button::builder().label(&label).css_classes(["flat", "accent"]).halign(gtk::Align::Start).tooltip_text(format!("{} {label}", t("Read"))).build();
            let ctx = self.ctx.clone();
            b.connect_clicked(move |b| crate::peek::at(&ctx, b, &r));
            col.append(&b);
        }
        col.append(&quiet(&if there.is_empty() { t("These verses name no place on the map.") } else { t("On the map: the places these verses name.") }));
        let also = meanwhile(e);
        if !also.is_empty() {
            let h = head(&t("Meanwhile"));
            h.set_margin_top(8);
            col.append(&h);
            for x in also {
                col.append(&gtk::Label::builder().label(format!("{}, {}", t(&x.title), years(&span(x.start, x.end(), x.approx)))).wrap(true).xalign(0.0).build());
            }
        }
        let more = gtk::Button::builder().label(t("Open the Timeline")).css_classes(["flat"]).halign(gtk::Align::Start).build();
        let (ctx, a, b) = (self.ctx.clone(), e.start, e.end());
        more.connect_clicked(move |_| ctx.open_time(a, b, &title));
        col.append(&more);
        self.side.append(&gtk::ScrolledWindow::builder().focusable(false).child(&col).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build());
        // the marker, sliding if things may move
        let to = e.start as f64;
        let moves = gtk::Settings::default().is_some_and(|g| g.is_gtk_enable_animations()) && !crate::clock::is_still() && self.line.is_mapped();
        if !moves {
            self.marker.set(to);
            return self.line.queue_draw();
        }
        let w = self.me.borrow().clone();
        let goes = adw::CallbackAnimationTarget::new(move |v| {
            if let Some(a) = w.upgrade() {
                a.marker.set(v);
                a.line.queue_draw();
            }
        });
        adw::TimedAnimation::builder().widget(&self.line).value_from(self.marker.get()).value_to(to).duration(if playing { 900 } else { 300 }).target(&goes).build().play();
    }

    /// The eras in their colours, a dot for each event, and the year.
    fn draw_line(&self, area: &gtk::DrawingArea, cr: &gtk::cairo::Context, w: f64, _h: f64) {
        let dark = adw::StyleManager::default().is_dark();
        let x = |y: f64| 8.0 + along(y) * (w - 16.0);
        let ink = if dark { (0.93, 0.93, 0.93) } else { (0.18, 0.18, 0.18) };
        const TINTS: [(u32, u32); 7] = [(0xd9c6ea, 0x5b4773), (0xf6d9b8, 0x7a5a33), (0xf3e3a5, 0x6f6126), (0xf0c3bd, 0x7d443d), (0xc9e2c0, 0x466a3a), (0xc5e7ef, 0x35626d), (0xdfe08d, 0x62631f)];
        let rgb = |c: u32| (((c >> 16) & 255) as f64 / 255.0, ((c >> 8) & 255) as f64 / 255.0, (c & 255) as f64 / 255.0);
        let pl = area.create_pango_layout(None);
        pl.set_font_description(Some(&gtk::pango::FontDescription::from_string("Sans 8.5")));
        for (i, e) in timeline().eras.iter().filter(|e| e.start < TO).enumerate() {
            let (a, b) = (x(e.start.max(FROM) as f64), x(e.end.min(TO) as f64));
            let c = TINTS[i % TINTS.len()];
            let (r, g, bl) = rgb(if dark { c.1 } else { c.0 });
            cr.set_source_rgb(r, g, bl);
            cr.rectangle(a, 6.0, (b - a).max(1.0), 18.0);
            cr.fill().ok();
            pl.set_text(&t(&e.title));
            let (tw, th) = pl.pixel_size();
            if (tw as f64) < b - a - 6.0 {
                cr.set_source_rgb(ink.0, ink.1, ink.2);
                cr.move_to((a + b - tw as f64) / 2.0, 15.0 - th as f64 / 2.0);
                pangocairo::functions::show_layout(cr, &pl);
            }
        }
        let (r, g, b) = rgb(if dark { 0x78aeed } else { 0x1a5fb4 });
        cr.set_source_rgb(r, g, b);
        for e in events() {
            cr.arc(x(e.start as f64), 32.0, 2.6, 0.0, std::f64::consts::TAU);
            cr.fill().ok();
        }
        let m = x(self.marker.get());
        cr.set_line_width(2.0);
        cr.move_to(m, 24.0);
        cr.line_to(m, 32.0);
        cr.stroke().ok();
        // (on the dots: over the eras it hid the first letter of one)
        cr.arc(m, 32.0, 5.5, 0.0, std::f64::consts::TAU);
        cr.set_source_rgb(1.0, 1.0, 1.0);
        cr.fill_preserve().ok();
        cr.set_source_rgb(r, g, b);
        cr.stroke().ok();
        cr.set_source_rgba(ink.0, ink.1, ink.2, 0.8);
        for y in [-2000, -1500, -1000, -500, 30, 70] {
            pl.set_text(&years(&bible_core::timeline::year(y, false)));
            let (tw, _) = pl.pixel_size();
            cr.move_to(x(y as f64) - tw as f64 / 2.0, 41.0);
            pangocairo::functions::show_layout(cr, &pl);
        }
    }

    // ---- someone ----

    fn text(&self, r: &Ref) -> Option<String> {
        self.ctx.bible()?.verse_plain(&r.book, r.chapter, r.verse).map(|t| t.trim().to_string())
    }

    /// Someone's places, in the order of the text.
    fn follow(&self, who: usize) {
        self.follow_on(who, None);
    }

    /// One journey of theirs, and only it.
    fn go_along(&self, i: usize) {
        if let Some(who) = people().find(JOURNEYS[i].1) {
            self.follow_on(who, Some(&JOURNEYS[i]));
        }
    }

    fn follow_on(&self, who: usize, journey: Option<&'static Journey>) {
        self.journey.set(journey.is_some());
        let name = journey.map_or(people().list[who].name.clone(), |j| t(j.0));
        self.pause();
        self.look.set(Look::Who(who));
        let p = &people().list[who];
        let mut stops = stops_of(who, |r| self.text(r));
        if let Some(j) = journey {
            stops.retain(|s| s.went && on_it(j, &s.at));
        }
        let all = stops.len();
        // (where they went is never what's left out)
        let mut room = MOST.saturating_sub(stops.iter().filter(|s| s.went).count());
        stops.retain(|s| {
            let keep = s.went || room > 0;
            if !s.went {
                room = room.saturating_sub(1);
            }
            keep
        });
        let kept = self.ctx.config.borrow().ways.get(&p.id).cloned().filter(|_| journey.is_none());
        *self.ticked.borrow_mut() = kept.unwrap_or_else(|| stops.iter().filter(|s| s.went).map(Stop::key).collect());
        let told = stops.iter().any(|s| s.went);
        self.at.set(stops.iter().position(|s| s.went).unwrap_or(0));
        *self.stops.borrow_mut() = stops;
        self.title.set_subtitle(&name);
        self.stop.set_visible(true);
        self.on_way(1);
        self.under.set_visible(true);
        self.under.set_visible_child_name("stop");
        self.clear_side();
        let top = gtk::Box::new(gtk::Orientation::Vertical, 6);
        margins(&top, 12);
        top.append(&gtk::Label::builder().label(&name).xalign(0.0).wrap(true).css_classes(["title-3"]).build());
        top.append(&self.count);
        top.append(&quiet(&if journey.is_some() {
            t("Each stop is in a verse that says they went there. The lines aren’t roads.")
        } else if told {
            with("Ticked and joined: where the text says {name} went. The others are only named with them. The lines aren’t roads.", &[("name", &p.name)])
        } else {
            t("Each place is in a verse that names them, which may speak of a place they aren’t in: tick where they went, to join it. The lines aren’t roads.")
        }));
        if all > MOST {
            top.append(&quiet(&with("The first {n} of {all}", &[("n", &MOST.to_string()), ("all", &all.to_string())])));
        }
        let more = gtk::Button::builder().label(with("Who is {}", &[]).replace("{}", &p.name)).css_classes(["flat"]).halign(gtk::Align::Start).build();
        let ctx = self.ctx.clone();
        more.connect_clicked(move |_| ctx.open_character(who));
        top.append(&more);
        self.side.append(&top);
        self.side.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        self.side.append(&gtk::ScrolledWindow::builder().focusable(false).child(&self.list).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build());
        self.fill();
        self.show_stop(true);
        self.say(&format!("{name}. {}", self.count.text()));
        // (once the menu has closed, which gives the keyboard back to its
        // button: to the stop shown)
        let w = self.me.borrow().clone();
        glib::timeout_add_local_once(std::time::Duration::from_millis(250), move || {
            let Some(a) = w.upgrade().filter(|a| a.look.get() == Look::Who(who) && a.find.is_ancestor(&a.root)) else { return };
            let on = gtk::prelude::GtkWindowExt::focus(&a.root.root().and_downcast::<gtk::Window>().unwrap_or_default());
            if on.is_none_or(|f| f.is_ancestor(&a.find) || f == a.find.clone().upcast::<gtk::Widget>()) {
                if let Some(row) = a.list.row_at_index(a.at.get() as i32) {
                    row.grab_focus();
                }
            }
        });
    }

    fn is_on(&self, i: usize) -> bool {
        self.stops.borrow().get(i).is_some_and(|s| self.ticked.borrow().contains(&s.key()))
    }

    fn fill(&self) {
        self.filling.set(true);
        while let Some(c) = self.list.first_child() {
            self.list.remove(&c);
        }
        for (i, s) in self.stops.borrow().iter().enumerate() {
            let at = s.at.to_string();
            let said = format!("{} {}, {at}", t("Join"), s.place.said());
            let tick = gtk::CheckButton::builder().active(self.ticked.borrow().contains(&s.key())).valign(gtk::Align::Center).tooltip_text(&said).build();
            tick.update_property(&[gtk::accessible::Property::Label(&said)]);
            let (w, key) = (self.me.borrow().clone(), s.key());
            tick.connect_toggled(move |b| {
                let Some(a) = w.upgrade().filter(|a| !a.filling.get()) else { return };
                {
                    let mut on = a.ticked.borrow_mut();
                    on.retain(|k| *k != key);
                    if b.is_active() {
                        on.push(key.clone());
                    }
                }
                // (a journey is as the text has it: what you untick in one isn't kept)
                if let (Look::Who(who), false) = (a.look.get(), a.journey.get()) {
                    a.ctx.config.borrow_mut().ways.insert(people().list[who].id.clone(), a.ticked.borrow().clone());
                    a.ctx.save_config();
                }
                a.at.set(i);
                a.list.select_row(a.list.row_at_index(i as i32).as_ref());
                a.show_stop(false);
            });
            let b = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            // (the two sizes of letter share no height by themselves)
            b.set_size_request(-1, 26);
            b.append(&tick);
            b.append(&gtk::Label::builder().label(s.place.said()).xalign(0.0).hexpand(true).ellipsize(gtk::pango::EllipsizeMode::End).build());
            b.append(&gtk::Label::builder().label(&at).css_classes(["dim-label", "numeric", "caption"]).build());
            let row = gtk::ListBoxRow::builder().child(&b).build();
            row.update_property(&[gtk::accessible::Property::Label(&format!("{}, {at}", s.place.said()))]);
            self.list.append(&row);
        }
        if self.stops.borrow().is_empty() {
            let none = gtk::Label::builder().label(t("No verse names them with a place.")).wrap(true).margin_top(12).margin_bottom(12).css_classes(["dim-label"]).build();
            self.list.append(&gtk::ListBoxRow::builder().child(&none).selectable(false).activatable(false).build());
        } else {
            self.list.select_row(self.list.row_at_index(self.at.get() as i32).as_ref());
        }
        self.filling.set(false);
    }

    /// The next stop joined, or the next of all while none is.
    fn beside(&self, step: i32) -> Option<usize> {
        let n = self.stops.borrow().len();
        let any = (0..n).any(|i| self.is_on(i));
        let ok = |i: &usize| !any || self.is_on(*i);
        let at = self.at.get();
        if step < 0 {
            (0..at.min(n)).rev().find(ok)
        } else {
            (at + 1..n).find(ok)
        }
    }

    fn pins(&self) -> (Vec<&'static Place>, Vec<usize>) {
        let mut pins: Vec<&'static Place> = vec![];
        let of = self.stops.borrow().iter().map(|s| pins.iter().position(|p| same(p, s.place)).unwrap_or_else(|| {
            pins.push(s.place);
            pins.len() - 1
        })).collect();
        (pins, of)
    }

    fn pin_picked(&self, pin: usize) {
        match self.look.get() {
            Look::Who(_) => {
                let (_, of) = self.pins();
                let n = of.len();
                let there: Vec<usize> = (1..=n).map(|d| (self.at.get() + d) % n).filter(|i| of[*i] == pin).collect();
                if let Some(i) = there.iter().find(|i| self.is_on(**i)).or(there.first()) {
                    self.pick(*i);
                }
            }
            Look::Year => {
                self.pause();
                let ev = events();
                if let Some(p) = places_of(ev[self.now.get()]).get(pin) {
                    if let Some(i) = places().list.iter().position(|x| same(x, p)) {
                        self.show_place(i);
                    }
                }
            }
            Look::At(_) | Look::Way(_) => {}
        }
    }

    fn show_stop(&self, fit: bool) {
        let stops = self.stops.borrow().clone();
        let (pins, of) = self.pins();
        let at = self.at.get();
        let mut route = Route { numbers: vec![vec![]; pins.len()], legs: vec![], picked: of.get(at).copied(), plain: true, ..Default::default() };
        let (mut n, mut last) = (0, None::<usize>);
        for i in 0..stops.len() {
            if !self.is_on(i) {
                continue;
            }
            if let Some(l) = last.filter(|l| of[*l] != of[i]) {
                if i > at {
                    route.ahead.push((of[l], of[i]));
                } else {
                    route.legs.push((of[l], of[i], i == at));
                }
            }
            if last.is_none_or(|l| of[l] != of[i]) {
                n += 1;
                route.numbers[of[i]].push(n);
            }
            last = Some(i);
        }
        route.legs.sort_by_key(|l| l.2);
        self.map.set_route(&pins, route, fit);
        if let Some(p) = of.get(at) {
            self.map.bring_in(*p);
        }
        let (on, all) = ((0..stops.len()).filter(|i| self.is_on(*i)).count(), stops.len());
        self.count.set_text(&match on {
            0 => with("{n} stops, none joined yet", &[("n", &all.to_string())]),
            n if n == all => with("{n} stops, all joined", &[("n", &n.to_string())]),
            n => with("{n} stops joined, {m} not", &[("n", &n.to_string()), ("m", &(all - n).to_string())]),
        });
        if let Some(s) = stops.get(at) {
            self.place.set_text(s.place.said());
            self.verse.set_label(&s.at.to_string());
            self.verse.set_tooltip_text(Some(&format!("{} {}", t("Read"), s.at)));
            self.words.set_text(&self.text(&s.at).unwrap_or_default());
        } else {
            self.place.set_text("");
            self.words.set_text("");
        }
        self.verse.set_visible(at < stops.len());
        self.prev.set_sensitive(self.beside(-1).is_some());
        self.next.set_sensitive(self.beside(1).is_some());
        self.goes.set_sensitive(n > 1 || self.beside(1).is_some());
    }

    // ---- a place ----

    /// One place, and every verse that names it.
    fn show_place(&self, i: usize) {
        self.pause();
        self.look.set(Look::At(i));
        let p = &places().list[i];
        self.title.set_subtitle(p.said());
        self.stop.set_visible(true);
        self.on_way(1);
        self.under.set_visible(false);
        self.map.set_route(&[p], Route { numbers: vec![vec![]], legs: vec![], picked: Some(0), ..Default::default() }, true);
        self.clear_side();
        let col = gtk::Box::new(gtk::Orientation::Vertical, 6);
        margins(&col, 14);
        col.append(&gtk::Label::builder().label(p.said()).xalign(0.0).wrap(true).css_classes(["title-3"]).build());
        col.append(&quiet(&t("Named in {} verses of the Bible").replace("{}", &p.refs.len().to_string())));
        let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["navigation-sidebar"]).build();
        list.set_widget_name("atlas-verses");
        let verses: Vec<Ref> = p.refs.iter().filter_map(|r| parse_osis(r)).take(120).collect();
        for r in &verses {
            let row = gtk::ListBoxRow::builder().child(&gtk::Label::builder().label(r.to_string()).xalign(0.0).build()).build();
            list.append(&row);
        }
        let ctx = self.ctx.clone();
        let (n, all) = (verses.len(), p.refs.len());
        list.connect_row_activated(move |_, row| {
            if let Some(r) = verses.get(row.index() as usize) {
                ctx.open_ref(r);
            }
        });
        if n < all {
            col.append(&quiet(&with("The first {n} of {all}", &[("n", &n.to_string()), ("all", &all.to_string())])));
        }
        self.side.append(&col);
        self.side.append(&gtk::ScrolledWindow::builder().focusable(false).child(&list).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build());
    }
}

impl Section for Atlas {
    fn id(&self) -> &'static str {
        "atlas"
    }
    fn title(&self) -> &'static str {
        crate::i18n::ts("Map")
    }
    fn icon(&self) -> &'static str {
        "mark-location-symbolic"
    }
    fn widget(&self) -> gtk::Widget {
        self.root.clone().upcast()
    }
    fn shown(&self) {
        // at the time of what you're reading; gone back to from the same
        // chapter, as you left it
        let at = {
            let c = self.ctx.config.borrow();
            (c.book.clone(), c.chapter.max(1))
        };
        if self.look.get() == Look::Year && *self.from.borrow() != at {
            if let Some(i) = at_chapter(&at.0, at.1) {
                self.now.set(i);
            }
            self.from.replace(at);
            self.show_years();
        } else if let Look::Who(_) = self.look.get() {
            // the verse in the Bible you read now
            self.show_stop(false);
        }
    }
    fn set_narrow(&self, on: bool) {
        self.split.set_orientation(if on { gtk::Orientation::Vertical } else { gtk::Orientation::Horizontal });
        self.side.set_size_request(if on { -1 } else { 310 }, if on { 150 } else { -1 });
        // the three ways in need the room: a magnifying glass will do
        if let Some(l) = crate::ctx::find_named(self.find.upcast_ref(), "atlas-find-words") {
            l.set_visible(!on);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{ctx_with_books, find_named, gtk_test, in_window, pump};

    fn wait(ms: u64) {
        let t = std::time::Instant::now();
        while t.elapsed() < std::time::Duration::from_millis(ms) {
            pump();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    /// Opened from Jeremiah 33 it began with Abraham.
    #[test]
    fn the_years_begin_at_the_chapter_you_are_reading() {
        let ev = events();
        let title = |b: &str, c: u16| at_chapter(b, c).map(|i| ev[i].title.as_str());
        assert_eq!(title("Gen", 12), Some("Call of Abraham"));
        assert_eq!(title("Acts", 15), Some("Council of Jerusalem"));
        let jer = at_chapter("Jer", 33).map(|i| ev[i].start).unwrap();
        assert!((-630..=-580).contains(&jer), "{jer}");
        assert_eq!(title("Ps", 23), None, "a Psalm has no year: it stays where it was");
    }

    /// Nothing invented: each stop is a place its verse names, and the
    /// person is one the data knows.
    #[test]
    fn every_stop_of_a_way_is_named_in_its_verse() {
        for (id, way) in WAYS {
            let who = people().find(id).unwrap_or_else(|| panic!("{id}"));
            for (at, name) in *way {
                let r = parse_osis(at).unwrap();
                assert!(named_in(&r).iter().any(|p| p.name == *name), "{id}: {at} doesn't name {name}: {:?}", named_in(&r).iter().map(|p| &p.name).collect::<Vec<_>>());
            }
            // all of them are in what's shown, in their order
            let went: Vec<String> = stops_of(who, |_| None).into_iter().filter(|s| s.went).map(|s| s.place.name.clone()).collect();
            let mut want: Vec<String> = way.iter().map(|w| w.1.to_string()).collect();
            want.dedup();
            let mut had = went.clone();
            had.dedup();
            assert_eq!(had, want, "{id}");
        }
        for id in KNOWN {
            assert!(people().find(id).is_some(), "{id}");
        }
    }

    /// A teacher typed "journey", and a newcomer "Exodus": nothing by that name.
    #[test]
    fn journeys_are_found_by_name_and_are_only_what_the_text_says() {
        let named = |q: &str| journeys_by(q).into_iter().map(|i| JOURNEYS[i].0).collect::<Vec<_>>();
        assert_eq!(named("journey").len(), JOURNEYS.len());
        assert_eq!(named("journeys").len(), JOURNEYS.len());
        assert_eq!(named("egypt"), ["Moses leaves Egypt"]);
        assert_eq!(named("paul").len(), 4);
        assert_eq!(named("first"), ["Paul’s first journey"]);
        assert!(named("zebra").is_empty());
        for j in JOURNEYS {
            let who = people().find(j.1).expect(j.1);
            let stops: Vec<Stop> = stops_of(who, |_| None).into_iter().filter(|s| s.went && on_it(j, &s.at)).collect();
            assert!(stops.len() >= 3, "{}: {} stops", j.0, stops.len());
        }
        let first: Vec<&str> = {
            let who = people().find("Paul@Act.7.58").unwrap();
            stops_of(who, |_| None).into_iter().filter(|s| s.went && on_it(&JOURNEYS[4], &s.at)).map(|s| s.place.name.as_str()).collect()
        };
        assert!(first.contains(&"Lystra") && !first.contains(&"Corinth") && !first.contains(&"Rome"), "{first:?}");
    }

    #[test]
    fn a_click_on_the_years_is_the_year_under_it() {
        for y in [-2200.0, -1446.0, -10.0, 0.0, 49.0, 110.0] {
            assert!((year_at(along(y)) - y).abs() < 0.001, "{y}");
        }
        assert!(along(60.0) - along(49.0) > 0.015, "Paul's years stand apart");
    }

    /// A simulated history teacher: "Moses never crossed the Jordan".
    #[test]
    fn moses_stays_out_of_canaan() {
        for s in stops_of(people().find("Moses@Exo.2.10").unwrap(), |_| None).iter().filter(|s| s.went) {
            let canaan = s.place.lat > 31.0 && s.place.lon < 35.4 && s.place.lon > 34.2;
            assert!(!canaan, "{} {}", s.place.name, s.at);
        }
    }

    /// The two Antiochs are two places.
    #[test]
    fn pauls_antioch_in_pisidia_isnt_the_one_in_syria() {
        let s = stops_of(people().find("Paul@Act.7.58").unwrap(), |_| None);
        let at = |v: u16, c: u16| s.iter().find(|s| s.went && s.at.chapter == c && s.at.verse == v && s.place.name == "Antioch").unwrap().place.lon;
        assert!((at(1, 13) - at(14, 13)).abs() > 2.0);
        assert!(s.iter().any(|s| !s.went), "and the places only named are there, not joined");
    }

    #[test]
    fn every_event_is_in_the_years_and_says_its_places() {
        let ev = events();
        assert!(ev.len() > 25 && ev.windows(2).all(|p| p[0].start <= p[1].start));
        let of = |t: &str| places_of(ev.iter().find(|e| e.title == t).unwrap()).iter().map(|p| p.name.clone()).collect::<Vec<_>>();
        assert!(of("Council of Jerusalem").contains(&"Jerusalem".to_string()));
        assert!(of("Paul's conversion").iter().any(|p| p == "Damascus"));
        assert!(meanwhile(ev.iter().find(|e| e.title == "Council of Jerusalem").unwrap()).iter().any(|e| e.title.contains("Claudius")));
    }

    #[test]
    fn the_years_play_and_someone_is_followed() {
        gtk_test(|| {
            let c = ctx_with_books();
            {
                // (it opens at the time of what's being read)
                let mut cfg = c.config.borrow_mut();
                cfg.book = "Gen".into();
                cfg.chapter = 12;
            }
            let a = Atlas::new(&c);
            let win = in_window(&a.root);
            win.set_default_size(1100, 760);
            a.shown();
            wait(200);
            let root: gtk::Widget = a.root.clone().upcast();
            let event = || find_named(&root, "atlas-event").and_downcast::<gtk::Label>().unwrap().text().to_string();
            assert_eq!(event(), "Call of Abraham");
            find_named(&root, "atlas-next").and_downcast::<gtk::Button>().unwrap().emit_clicked();
            assert_eq!(event(), "Jacob's family settles in Egypt");
            assert!(a.said.borrow().starts_with("Jacob's family settles in Egypt, "), "and it's said");
            a.play.emit_clicked();
            assert!(a.plays.get());
            wait(HOLD.as_millis() as u64 + 700);
            assert_eq!(event(), "The Exodus", "it goes on by itself");
            // Paul: joined where he went, and a stop's verse under the map
            a.follow(people().find("Paul@Act.7.58").unwrap());
            wait(300);
            assert!(!a.plays.get() && a.stop.is_visible());
            assert_eq!(a.place.text(), "Damascus");
            assert!(a.words.text().contains("Damascus"));
            a.next.emit_clicked();
            assert_eq!(a.place.text(), "Jerusalem");
            assert!(a.count.text().contains("stops joined"));
            assert!(a.said.borrow().starts_with("Jerusalem, Acts 9:26: And when Saul"), "a stop is said: {}", a.said.borrow());
            a.goes.emit_clicked();
            wait(HOLD.as_millis() as u64 * 2 / 3 + 500);
            assert_eq!(a.place.text(), "Caesarea", "it plays from stop to stop");
            // someone whose way isn't told: nothing's joined
            a.follow(people().find("David@Rut.4.17").unwrap());
            wait(200);
            assert!(a.ticked.borrow().is_empty() && a.stops.borrow().len() > 50);
            // your ticks are kept
            let row = a.list.row_at_index(0).unwrap();
            crate::testutil::descendants(row.upcast_ref()).into_iter().find_map(|w| w.downcast::<gtk::CheckButton>().ok()).unwrap().set_active(true);
            assert_eq!(c.config.borrow().ways["David@Rut.4.17"].len(), 1);
            // a place, and back to the years
            a.show_place(places().list.iter().position(|p| p.name == "Corinth").unwrap());
            wait(200);
            assert!(find_named(&root, "atlas-verses").is_some());
            a.stop.emit_clicked();
            assert_eq!(event(), "The Exodus");
            c.config.borrow_mut().ways.clear();
            win.close();
        });
    }
}
