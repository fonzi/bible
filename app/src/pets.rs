//! A little friend: an animal from the Bible that sits over the app, for
//! children. It's dragged anywhere, going the way it would (the lamb walks,
//! the raven flies) as fast as it's dragged; a click makes it glad, a double
//! click says who it is and where to read of it. Left alone a minute it has
//! something to eat, lies down and sleeps. Off until it's switched on.
//!
//! The drawings and their movement are ours: scripts/pets/pets.py, turned
//! into data/pets.json by scripts/pets/export.py. This only plays them.

use crate::ctx::Ctx;
use crate::i18n::t;
use adw::prelude::*;
use bible_core::Ref;
use gtk::{cairo, gdk, glib};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};

/// id, name, what the Bible tells of it, and where: book, chapter, verse
pub const PETS: &[(&str, &str, &str, &str, u16, u16)] = &[
    ("lamb", "Lamb", "David rescued one from a lion", "1Sam", 17, 34),
    ("dove", "Dove", "She brought Noah an olive leaf", "Gen", 8, 11),
    ("raven", "Raven", "Ravens brought Elijah his bread", "1Kgs", 17, 6),
    ("donkey", "Donkey", "She spoke to Balaam", "Num", 22, 28),
    ("lion", "Lion", "The lions did Daniel no harm", "Dan", 6, 22),
    ("fish", "Great fish", "Jonah spent three days inside", "Jonah", 1, 17),
];

/// How big it is, and the room round it for a jump or a wing.
const SIZE: f64 = 84.0;
const ROOM: f64 = 40.0;
/// The drawings are 120 by 120.
const ART: f64 = 120.0;
/// Alone this long, it eats and then sleeps.
const ALONE_MS: f64 = 60_000.0;
/// The donkey has a mind of its own: every third time the pointer comes this
/// near it runs so far, so fast (in a second).
const NEAR: f64 = 105.0;
const RUN: f64 = 260.0;
const FAST: f64 = 340.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mood {
    Awake,
    Held,
    Joy,
    Eating,
    Asleep,
    Waking,
}

const MOODS: [(Mood, &str); 6] = [(Mood::Awake, "awake"), (Mood::Held, "held"), (Mood::Joy, "joy"), (Mood::Eating, "eating"), (Mood::Asleep, "asleep"), (Mood::Waking, "waking")];

/// Moved, turned and stretched: [x, y, degrees, wide, high].
type Turn = [f64; 5];
const STILL: Turn = [0.0, 0.0, 0.0, 1.0, 1.0];

#[derive(Debug, Clone, serde::Deserialize)]
struct Part {
    i: usize,
    #[serde(default)]
    d: Vec<serde_json::Value>,
    #[serde(skip)]
    path: Vec<(char, [f64; 6])>,
    fill: Option<String>,
    stroke: Option<String>,
    #[serde(default)]
    width: f64,
    #[serde(default = "whole")]
    alpha: f64,
    at: Option<[f64; 6]>,
    #[serde(rename = "in", default)]
    inside: Vec<Part>,
}

fn whole() -> f64 {
    1.0
}

/// How one part is in one mood: hidden, turned some way, or moving.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(default)]
struct Way {
    hide: bool,
    alpha: Option<f64>,
    to: Option<Turn>,
    o: [f64; 2],
    ms: f64,
    wait: f64,
    #[serde(rename = "loop")]
    again: bool,
    hold: bool,
    /// [when 0 to 1, easing, x, y, degrees, wide, high]
    turns: Vec<[f64; 7]>,
    /// [when 0 to 1, easing, how solid]
    fades: Vec<[f64; 3]>,
}

#[derive(Debug, Clone, serde::Deserialize)]
struct Animal {
    art: Part,
    moods: HashMap<String, HashMap<usize, Way>>,
}

fn animals() -> &'static HashMap<String, Animal> {
    static ALL: std::sync::OnceLock<HashMap<String, Animal>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        fn paths(p: &mut Part) {
            p.path = p
                .d
                .drain(..)
                .filter_map(|s| {
                    let a = s.as_array()?;
                    let mut n = [0.0; 6];
                    for (to, v) in n.iter_mut().zip(&a[1..]) {
                        *to = v.as_f64()?;
                    }
                    Some((a[0].as_str()?.chars().next()?, n))
                })
                .collect();
            p.inside.iter_mut().for_each(paths);
        }
        let mut all: HashMap<String, Animal> = serde_json::from_str(include_str!("../data/pets.json")).expect("data/pets.json, made by scripts/pets/export.py");
        all.values_mut().for_each(|a| paths(&mut a.art));
        all
    })
}

/// CSS's own curves, as the drawings were made with.
fn ease(kind: f64, x: f64) -> f64 {
    let (x1, y1, x2, y2) = match kind as i32 {
        1 => (0.25, 0.1, 0.25, 1.0),
        2 => (0.42, 0.0, 1.0, 1.0),
        3 => (0.0, 0.0, 0.58, 1.0),
        4 => (0.42, 0.0, 0.58, 1.0),
        5 => return 0.0, // one step, at the end
        _ => return x,
    };
    let at = |a: f64, b: f64, s: f64| 3.0 * a * s * (1.0 - s) * (1.0 - s) + 3.0 * b * s * s * (1.0 - s) + s * s * s;
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..18 {
        let mid = (lo + hi) / 2.0;
        if at(x1, x2, mid) < x { lo = mid } else { hi = mid }
    }
    at(y1, y2, (lo + hi) / 2.0)
}

/// Between two of a movement's frames: N numbers, after when and how.
fn between<const F: usize, const N: usize>(frames: &[[f64; F]], p: f64) -> [f64; N] {
    let take = |f: &[f64; F]| std::array::from_fn(|i| f[i + 2]);
    let next = frames.iter().position(|f| f[0] > p).unwrap_or(frames.len());
    if next == 0 {
        return take(&frames[0]);
    }
    let a = &frames[next - 1];
    let Some(b) = frames.get(next) else { return take(a) };
    let k = ease(a[1], (p - a[0]) / (b[0] - a[0]).max(1e-6));
    let (from, to): ([f64; N], [f64; N]) = (take(a), take(b));
    std::array::from_fn(|i| from[i] + (to[i] - from[i]) * k)
}

impl Way {
    /// How it's turned, and how solid, this far into the mood.
    fn at(&self, ms: f64) -> (Turn, f64) {
        let still = (self.to.unwrap_or(STILL), self.alpha.unwrap_or(1.0));
        let since = ms - self.wait;
        if self.ms <= 0.0 || (since < 0.0 && !self.hold) || (since >= self.ms && !self.again && !self.hold) {
            return still;
        }
        let p = if self.again { (since.max(0.0) / self.ms).fract() } else { (since / self.ms).clamp(0.0, 1.0) };
        (if self.turns.is_empty() { still.0 } else { between(&self.turns, p) }, if self.fades.is_empty() { still.1 } else { between::<3, 1>(&self.fades, p)[0] })
    }
}

/// What it does, told by the time that passes and what's done to it.
#[derive(Debug, Clone)]
pub struct Life {
    pub mood: Mood,
    /// how far into the mood's movement
    ms: f64,
    /// how long nobody has touched it
    alone: f64,
    /// how fast it moves: as fast as it's dragged
    pace: f64,
    /// what it eats was given to it: it doesn't go to sleep on it
    snack: bool,
    /// nothing moves: the desktop has animations off
    pub quiet: bool,
}

impl Life {
    pub fn new() -> Life {
        Life { mood: Mood::Awake, ms: 0.0, alone: 0.0, pace: 1.0, snack: false, quiet: false }
    }

    fn turn_to(&mut self, m: Mood) {
        (self.mood, self.ms, self.alone, self.pace, self.snack) = (m, 0.0, 0.0, 1.0, false);
    }

    pub fn pass(&mut self, ms: f64) {
        self.alone += ms;
        if !self.quiet {
            self.ms += ms * self.pace;
        }
        match self.mood {
            Mood::Awake if self.alone >= ALONE_MS => self.turn_to(if self.quiet { Mood::Asleep } else { Mood::Eating }),
            Mood::Eating if self.alone >= 3_700.0 => self.turn_to(if self.snack { Mood::Joy } else { Mood::Asleep }),
            Mood::Joy | Mood::Waking if self.alone >= 1_100.0 => self.turn_to(Mood::Awake),
            Mood::Held => self.pace += (0.35 - self.pace) * (ms / 180.0).min(1.0),
            _ => {}
        }
    }

    /// Dragged this far in this time: it keeps up.
    pub fn carried(&mut self, px: f64, ms: f64) {
        if self.mood != Mood::Held {
            self.turn_to(Mood::Held);
        }
        let want = (0.35 + px / ms.max(1.0) * 1.6).min(3.0);
        self.pace += (want - self.pace) * 0.4;
    }

    pub fn put_down(&mut self) {
        self.turn_to(Mood::Awake);
    }

    pub fn clicked(&mut self) {
        let to = match self.mood {
            _ if self.quiet => Mood::Awake,
            Mood::Asleep => Mood::Waking,
            _ => Mood::Joy,
        };
        self.turn_to(to);
    }

    /// Given something to eat: it eats it, and then it's awake.
    pub fn fed(&mut self) {
        if !self.quiet {
            self.turn_to(Mood::Eating);
            self.snack = true;
        }
    }

    pub fn bothered(&mut self) {
        self.alone = 0.0;
        if matches!(self.mood, Mood::Eating | Mood::Asleep) {
            self.turn_to(Mood::Awake);
        }
    }
}

fn colour(cr: &cairo::Context, hex: &str, alpha: f64) {
    let c = gdk::RGBA::parse(hex).unwrap_or(gdk::RGBA::BLACK);
    cr.set_source_rgba(c.red() as f64, c.green() as f64, c.blue() as f64, alpha);
}

/// Each part's turn and how solid it is, by its number.
type Pose = HashMap<usize, (Turn, f64)>;

/// As `draw`'s solidity: not the part, but a white edge round it.
const EDGE: f64 = -1.0;

fn draw(cr: &cairo::Context, p: &Part, ways: &HashMap<usize, Way>, pose: &Pose, alpha: f64) {
    let way = ways.get(&p.i);
    if way.is_some_and(|w| w.hide) {
        return;
    }
    let (to, solid) = pose.get(&p.i).copied().unwrap_or((STILL, 1.0));
    let alpha = alpha * p.alpha * solid;
    let edge = alpha < 0.0;
    // (a shadow, a blush or what's fading has none)
    if alpha.abs() <= 0.003 || (edge && alpha > -0.99) {
        return;
    }
    let _ = cr.save();
    if let Some(m) = p.at {
        cr.transform(cairo::Matrix::new(m[0], m[1], m[2], m[3], m[4], m[5]));
    }
    if to != STILL {
        let o = way.map_or([0.0, 0.0], |w| w.o);
        cr.translate(o[0] + to[0], o[1] + to[1]);
        cr.rotate(to[2].to_radians());
        // (flat for a moment as it turns round: never nothing, which cairo refuses)
        let flat = |v: f64| if v.abs() < 0.002 { 0.002 } else { v };
        cr.scale(flat(to[3]), flat(to[4]));
        cr.translate(-o[0], -o[1]);
    }
    if !p.path.is_empty() {
        cr.new_path();
        for (c, n) in &p.path {
            match c {
                'M' => cr.move_to(n[0], n[1]),
                'L' => cr.line_to(n[0], n[1]),
                'C' => cr.curve_to(n[0], n[1], n[2], n[3], n[4], n[5]),
                _ => cr.close_path(),
            }
        }
        if edge {
            cr.set_source_rgb(1.0, 1.0, 1.0);
            cr.set_line_width(p.stroke.as_ref().map_or(0.0, |_| p.width) + 5.0);
            cr.set_line_join(cairo::LineJoin::Round);
            let _ = cr.stroke_preserve();
        } else if let Some(f) = &p.fill {
            colour(cr, f, alpha);
            let _ = cr.fill_preserve();
        }
        if let Some(s) = p.stroke.as_ref().filter(|_| !edge) {
            colour(cr, s, alpha);
            cr.set_line_width(p.width);
            cr.set_line_cap(cairo::LineCap::Round);
            cr.set_line_join(cairo::LineJoin::Round);
            let _ = cr.stroke_preserve();
        }
        cr.new_path();
    }
    for q in &p.inside {
        draw(cr, q, ways, pose, alpha);
    }
    let _ = cr.restore();
}

fn pose_of(kind: &str, mood: Mood, ms: f64) -> Pose {
    let name = MOODS.iter().find(|m| m.0 == mood).map_or("awake", |m| m.1);
    animals().get(kind).and_then(|a| a.moods.get(name)).map(|w| w.iter().map(|(i, w)| (*i, w.at(ms))).collect()).unwrap_or_default()
}

fn ways_of(kind: &str, mood: Mood) -> Option<(&'static Part, &'static HashMap<usize, Way>)> {
    let name = MOODS.iter().find(|m| m.0 == mood)?.1;
    let a = animals().get(kind)?;
    Some((&a.art, a.moods.get(name)?))
}

/// One of them, still, to pick from.
pub fn still(kind: &'static str, size: i32) -> gtk::DrawingArea {
    let a = gtk::DrawingArea::builder().content_width(size).content_height(size).build();
    a.set_draw_func(move |_, cr, w, h| {
        let k = w.min(h) as f64 / ART;
        cr.scale(k, k);
        if let Some((art, ways)) = ways_of(kind, Mood::Awake) {
            draw(cr, art, ways, &pose_of(kind, Mood::Awake, 0.0), 1.0);
        }
    });
    a
}

struct Grab {
    /// from its corner to the pointer
    dx: f64,
    dy: f64,
    moved: bool,
    at: (f64, f64),
    when: std::time::Instant,
}

pub struct Friend {
    ctx: Rc<Ctx>,
    pub over: gtk::Overlay,
    area: gtk::DrawingArea,
    /// what's pressed, focused and read out: the drawing lies over it
    hit: gtk::Button,
    life: RefCell<Life>,
    kind: RefCell<String>,
    /// where its corner is in the window
    at: Cell<(f64, f64)>,
    /// how far it has stepped off a button it would stand on
    aside: Cell<(f64, f64)>,
    right: Cell<bool>,
    grab: RefCell<Option<Grab>>,
    clicked: Cell<Option<std::time::Instant>>,
    /// as it was when the mood changed, to go over from
    from: RefCell<(Pose, f64)>,
    info: RefCell<Option<gtk::Popover>>,
    ticks: Cell<u32>,
    /// its time has come round this often, in sight or not
    beats: Cell<u32>,
    /// the pointer is by it, and how often it has come
    near: Cell<bool>,
    came: Cell<u32>,
    /// where it's running to, from side to side
    run: Cell<Option<f64>>,
}

impl Friend {
    /// The app's window with the friend over it.
    pub fn over(ctx: &Rc<Ctx>, child: &impl IsA<gtk::Widget>) -> Rc<Friend> {
        let over = gtk::Overlay::new();
        over.set_child(Some(child));
        let hit = gtk::Button::builder().css_classes(["friend"]).visible(false).build();
        hit.set_widget_name("friend");
        hit.set_cursor_from_name(Some("grab"));
        let area = gtk::DrawingArea::builder().can_target(false).visible(false).accessible_role(gtk::AccessibleRole::Presentation).build();
        over.add_overlay(&hit);
        over.add_overlay(&area);
        let f = Rc::new(Friend {
            ctx: ctx.clone(),
            over,
            area,
            hit,
            life: RefCell::new(Life::new()),
            kind: RefCell::default(),
            at: Cell::new((0.0, 0.0)),
            aside: Cell::new((0.0, 0.0)),
            right: Cell::new(false),
            grab: RefCell::new(None),
            clicked: Cell::new(None),
            from: RefCell::new((Pose::new(), 1.0)),
            info: RefCell::new(None),
            ticks: Cell::new(0),
            beats: Cell::new(0),
            near: Cell::new(false),
            came: Cell::new(0),
            run: Cell::new(None),
        });
        let w = Rc::downgrade(&f);
        f.over.connect_get_child_position(move |o, c| {
            let f = w.upgrade()?;
            let (x, y) = f.place(o.width() as f64, o.height() as f64);
            let r = if c.is::<gtk::DrawingArea>() { (x - ROOM, y - ROOM, SIZE + 2.0 * ROOM) } else { (x, y, SIZE) };
            Some(gdk::Rectangle::new(r.0.round() as i32, r.1.round() as i32, r.2 as i32, r.2 as i32))
        });
        let w = Rc::downgrade(&f);
        f.area.set_draw_func(move |_, cr, _, _| {
            if let Some(f) = w.upgrade() {
                f.paint(cr);
            }
        });
        f.hands();
        f.keys();
        let w = Rc::downgrade(&f);
        *ctx.friend.borrow_mut() = Some(Box::new(move || {
            if let Some(f) = w.upgrade() {
                f.show_as_set();
            }
        }));
        f.show_as_set();
        f
    }

    /// There, or not, and which one, as Preferences has it.
    fn show_as_set(self: &Rc<Self>) {
        let (on, kind) = {
            let c = self.ctx.config.borrow();
            (c.friend, c.friend_is.clone())
        };
        let Some(p) = PETS.iter().find(|p| p.0 == kind).or(PETS.first()) else { return };
        let new = on && (!self.hit.get_visible() || *self.kind.borrow() != p.0);
        self.kind.replace(p.0.to_string());
        self.hit.update_property(&[
            gtk::accessible::Property::Label(&t(p.1)),
            gtk::accessible::Property::Description(&t("A little friend. Drag it, or move it with the arrow keys. Enter says who it is")),
        ]);
        let was = self.hit.get_visible();
        self.hit.set_visible(on);
        self.area.set_visible(on);
        if !on {
            self.shut();
            return;
        }
        if new {
            self.from.replace((Pose::new(), 1.0));
            self.life.replace(Life::new());
            self.life.borrow_mut().clicked();
        }
        if !was {
            self.live(Rc::downgrade(self));
        }
        self.over.queue_allocate();
        self.area.queue_draw();
    }

    /// Where it is in a window this big: always whole inside it.
    fn place(&self, w: f64, h: f64) -> (f64, f64) {
        if self.grab.borrow().as_ref().is_none_or(|g| !g.moved) {
            let (x, y) = self.ctx.config.borrow().friend_at;
            self.at.set((x * (w - SIZE).max(0.0), y * (h - SIZE).max(0.0)));
        }
        let (x, y) = self.at.get();
        let (ax, ay) = if self.grab.borrow().is_some() { (0.0, 0.0) } else { self.aside.get() };
        ((x + ax).clamp(0.0, (w - SIZE).max(0.0)), (y + ay).clamp(0.0, (h - SIZE).max(0.0)))
    }

    /// Whether it would stand on something to press, here.
    fn in_the_way(&self, x: f64, y: f64) -> bool {
        let Some(page) = self.over.child() else { return false };
        [(0.2, 0.25), (0.8, 0.25), (0.5, 0.5), (0.2, 0.8), (0.8, 0.8)].iter().any(|(a, b)| {
            page.pick(x + a * SIZE, y + b * SIZE, gtk::PickFlags::DEFAULT).is_some_and(|w| w.is::<gtk::Button>() || w.ancestor(gtk::Button::static_type()).is_some() || w.is::<gtk::Switch>() || w.is::<gtk::Text>())
        })
    }

    /// It steps off a button it stands on, to the nearest free spot, and back
    /// once the button has gone: on Today it sat on "Read".
    fn step_aside(&self) {
        if self.grab.borrow().is_some() || self.run.get().is_some() {
            return;
        }
        let (w, h) = (self.over.width() as f64, self.over.height() as f64);
        let (x, y) = self.at.get();
        let inside = |x: f64, y: f64| (x.clamp(0.0, (w - SIZE).max(0.0)), y.clamp(0.0, (h - SIZE).max(0.0)));
        let mut to = (0.0, 0.0);
        if self.in_the_way(x, y) {
            let step = SIZE / 3.0;
            let free = (1..=9).flat_map(|n| [(0.0, -1.0), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0), (-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].map(|(a, b)| (a * n as f64 * step, b * n as f64 * step)));
            to = free
                .map(|(a, b)| {
                    let (nx, ny) = inside(x + a, y + b);
                    (nx - x, ny - y)
                })
                .find(|(a, b)| !self.in_the_way(x + a, y + b))
                .unwrap_or((0.0, 0.0));
        }
        if to != self.aside.get() {
            self.aside.set(to);
            self.over.queue_allocate();
            self.area.queue_draw();
        }
    }

    fn put(&self, x: f64, y: f64) {
        let (w, h) = (self.over.width() as f64, self.over.height() as f64);
        let (x, y) = (x.clamp(0.0, (w - SIZE).max(0.0)), y.clamp(0.0, (h - SIZE).max(0.0)));
        self.at.set((x, y));
        self.ctx.config.borrow_mut().friend_at = (x / (w - SIZE).max(1.0), y / (h - SIZE).max(1.0));
        self.over.queue_allocate();
        self.area.queue_draw();
    }

    /// Something happens to it: it goes over from how it is to how it'll be.
    fn change(&self, f: impl FnOnce(&mut Life)) {
        let mut l = self.life.borrow_mut();
        let (mood, ms) = (l.mood, l.ms);
        f(&mut l);
        if l.mood != mood {
            self.from.replace((pose_of(&self.kind.borrow(), mood, ms), 0.0));
        }
    }

    /// Its time passes: thirty times a second, ten asleep, and not at all
    /// while you're in another window.
    fn live(self: &Rc<Self>, w: Weak<Friend>) {
        const TICK: u64 = 33;
        glib::timeout_add_local(std::time::Duration::from_millis(TICK), move || {
            // (switched off, it ends; only not in sight yet, behind the splash or
            // while the window's away, it waits)
            let Some(f) = w.upgrade().filter(|f| f.hit.get_visible()) else {
                return glib::ControlFlow::Break;
            };
            f.beats.set(f.beats.get().wrapping_add(1));
            if f.beats.get().is_multiple_of(15) {
                f.step_aside();
            }
            let active = f.hit.is_mapped() && f.over.root().and_downcast::<gtk::Window>().is_none_or(|w| w.is_active());
            if !active && f.grab.borrow().is_none() {
                return glib::ControlFlow::Continue;
            }
            let quiet = !gtk::Settings::default().is_none_or(|s| s.is_gtk_enable_animations());
            let before = f.life.borrow().mood;
            f.change(|l| {
                l.quiet = quiet;
                l.pass(TICK as f64);
            });
            f.runs(TICK as f64);
            let l = f.life.borrow();
            {
                let mut from = f.from.borrow_mut();
                from.1 = if quiet { 1.0 } else { (from.1 + TICK as f64 / 320.0).min(1.0) };
            }
            f.ticks.set(f.ticks.get().wrapping_add(1));
            let settled = f.from.borrow().1 >= 1.0;
            if l.mood != before || !settled || (!quiet && f.ticks.get() % match l.mood { Mood::Asleep => 3, Mood::Awake => 2, _ => 1 } == 0) {
                f.area.queue_draw();
            }
            glib::ControlFlow::Continue
        });
    }

    /// The pointer is here now. The donkey sometimes won't have it.
    fn pointer(&self, x: f64, y: f64) {
        let ((px, py), (ax, ay)) = (self.at.get(), self.aside.get());
        let (px, py) = (px + ax, py + ay);
        let (dx, dy) = (px + SIZE / 2.0 - x, py + SIZE / 2.0 - y);
        let near = self.hit.is_visible() && dx.hypot(dy) < NEAR;
        if self.near.replace(near) || !near || *self.kind.borrow() != "donkey" {
            return;
        }
        let free = self.life.borrow().mood == Mood::Awake && !self.life.borrow().quiet && self.grab.borrow().is_none() && self.info.borrow().is_none() && self.run.get().is_none();
        if !free {
            return;
        }
        self.came.set(self.came.get() + 1);
        if self.came.get() % 3 != 0 {
            return;
        }
        // away from the pointer; with a wall there, past it
        let most = (self.over.width() as f64 - SIZE).max(0.0);
        let away = if dx >= 0.0 { 1.0 } else { -1.0 };
        let room = if away > 0.0 { most - px } else { px };
        let to = (px + if room < RUN / 2.0 { -away * RUN * 1.5 } else { away * RUN }).clamp(0.0, most);
        self.right.set(to > px);
        self.run.set(Some(to));
        self.change(|l| l.turn_to(Mood::Joy));
    }

    /// On its way, if it's running.
    fn runs(&self, ms: f64) {
        let Some(to) = self.run.get() else { return };
        let (x, y) = self.at.get();
        let step = FAST * ms / 1000.0;
        if (to - x).abs() <= step {
            self.run.set(None);
            self.put(to, y);
            self.ctx.save_config();
            return;
        }
        if self.life.borrow().mood == Mood::Awake {
            self.change(|l| l.turn_to(Mood::Joy));
        }
        self.put(x + step.copysign(to - x), y);
    }

    #[cfg(test)]
    fn ticking(self: &Rc<Self>) -> bool {
        let n = self.beats.get();
        let t = std::time::Instant::now();
        while self.beats.get() == n && t.elapsed() < std::time::Duration::from_secs(5) {
            pump_once();
        }
        self.beats.get() != n
    }

    fn paint(&self, cr: &cairo::Context) {
        let (kind, l) = (self.kind.borrow(), self.life.borrow());
        let Some((art, ways)) = ways_of(&kind, l.mood) else { return };
        let mut pose = pose_of(&kind, l.mood, l.ms);
        let from = self.from.borrow();
        if from.1 < 1.0 {
            let k = from.1 * from.1 * (3.0 - 2.0 * from.1);
            for (i, (to, a)) in pose.iter_mut() {
                let (was, wa) = from.0.get(i).copied().unwrap_or((STILL, 1.0));
                *to = std::array::from_fn(|n| was[n] + (to[n] - was[n]) * k);
                *a = wa + (*a - wa) * k;
            }
        }
        cr.translate(ROOM, ROOM);
        cr.scale(SIZE / ART, SIZE / ART);
        if self.right.get() {
            // drawn facing left
            cr.translate(ART, 0.0);
            cr.scale(-1.0, 1.0);
        }
        if adw::StyleManager::default().is_dark() {
            // a faint light edge: a raven by night can't be seen
            cr.push_group();
            draw(cr, art, ways, &pose, EDGE);
            if cr.pop_group_to_source().is_ok() {
                let _ = cr.paint_with_alpha(0.32);
            }
        }
        draw(cr, art, ways, &pose, 1.0);
    }

    fn is_on(&self, x: f64, y: f64) -> bool {
        let ((px, py), (ax, ay)) = (self.at.get(), self.aside.get());
        let (px, py) = (px + ax, py + ay);
        self.hit.is_visible() && (px..px + SIZE).contains(&x) && (py..py + SIZE).contains(&y)
    }

    /// Dragging and clicking, by the window's own places: its own move under
    /// the pointer.
    fn hands(self: &Rc<Self>) {
        let g = gtk::GestureDrag::new();
        g.set_propagation_phase(gtk::PropagationPhase::Capture);
        let w = Rc::downgrade(self);
        g.connect_drag_begin(move |g, x, y| {
            let Some(f) = w.upgrade().filter(|f| f.is_on(x, y)) else {
                g.set_state(gtk::EventSequenceState::Denied);
                return;
            };
            g.set_state(gtk::EventSequenceState::Claimed);
            let (px, py) = f.at.get();
            f.run.set(None); // caught
            f.grab.replace(Some(Grab { dx: x - px, dy: y - py, moved: false, at: (x, y), when: std::time::Instant::now() }));
            f.hit.set_cursor_from_name(Some("grabbing"));
        });
        let w = Rc::downgrade(self);
        g.connect_drag_update(move |g, ox, oy| {
            if let (Some(f), Some((x, y))) = (w.upgrade(), g.start_point()) {
                f.dragged(x + ox, y + oy, ox.hypot(oy));
            }
        });
        let w = Rc::downgrade(self);
        g.connect_drag_end(move |_, _, _| {
            if let Some(f) = w.upgrade() {
                f.let_go();
            }
        });
        self.over.add_controller(g);
        let m = gtk::EventControllerMotion::new();
        m.set_propagation_phase(gtk::PropagationPhase::Capture);
        let w = Rc::downgrade(self);
        m.connect_motion(move |_, x, y| {
            if let Some(f) = w.upgrade() {
                f.pointer(x, y);
            }
        });
        self.over.add_controller(m);
        // the other button: another friend, or none
        let g = gtk::GestureClick::builder().button(gdk::BUTTON_SECONDARY).propagation_phase(gtk::PropagationPhase::Capture).build();
        let w = Rc::downgrade(self);
        g.connect_pressed(move |g, _, x, y| {
            let Some(f) = w.upgrade().filter(|f| f.is_on(x, y)) else {
                g.set_state(gtk::EventSequenceState::Denied);
                return;
            };
            g.set_state(gtk::EventSequenceState::Claimed);
            f.choose();
        });
        self.over.add_controller(g);
    }

    /// Another friend in its place, or none.
    fn choose(self: &Rc<Self>) {
        self.shut();
        let col = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).margin_top(6).margin_bottom(6).margin_start(6).margin_end(6).build();
        let grid = gtk::Grid::builder().row_spacing(4).column_spacing(4).column_homogeneous(true).build();
        let now = self.kind.borrow().clone();
        for (i, p) in PETS.iter().enumerate() {
            let one = gtk::Box::new(gtk::Orientation::Vertical, 2);
            one.append(&still(p.0, 52));
            one.append(&gtk::Label::builder().label(t(p.1)).css_classes(["caption"]).build());
            let b = gtk::ToggleButton::builder().child(&one).active(p.0 == now).css_classes(["flat"]).build();
            b.set_widget_name(&format!("friend-be-{}", p.0));
            b.update_property(&[gtk::accessible::Property::Label(&t(p.1))]);
            let w = Rc::downgrade(self);
            b.connect_clicked(move |_| {
                if let Some(f) = w.upgrade() {
                    f.set(true, p.0);
                }
            });
            grid.attach(&b, i as i32 % 3, i as i32 / 3, 1, 1);
        }
        col.append(&grid);
        col.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        let off = gtk::Button::builder().label(t("Turn Off")).css_classes(["flat"]).build();
        off.set_widget_name("friend-off");
        let w = Rc::downgrade(self);
        off.connect_clicked(move |_| {
            let Some(f) = w.upgrade() else { return };
            let kind = PETS.iter().find(|p| p.0 == *f.kind.borrow()).map_or(PETS[0].0, |p| p.0);
            f.set(false, kind);
            let w = Rc::downgrade(&f);
            f.ctx.toast_action(&t("Your little friend is off. It’s in Preferences if you want it back."), &t("Undo"), move || {
                if let Some(f) = w.upgrade() {
                    f.set(true, kind);
                }
            });
        });
        col.append(&off);
        let pop = gtk::Popover::builder().child(&col).position(gtk::PositionType::Top).build();
        pop.set_widget_name("friend-choose");
        pop.set_parent(&self.hit);
        self.info.replace(Some(pop.clone()));
        pop.popup();
    }

    /// As in Preferences, which says the same from now on.
    fn set(self: &Rc<Self>, on: bool, kind: &str) {
        self.shut();
        {
            let mut c = self.ctx.config.borrow_mut();
            c.friend = on;
            c.friend_is = kind.to_string();
        }
        self.ctx.save_config();
        self.show_as_set();
        self.ctx.refresh_one("prefs");
    }

    fn dragged(&self, x: f64, y: f64, far: f64) {
        let mut grab = self.grab.borrow_mut();
        let Some(g) = grab.as_mut() else { return };
        // a hand isn't still as it clicks
        if !g.moved && far < 6.0 {
            return;
        }
        if !g.moved {
            g.moved = true;
            self.shut();
        }
        let ms = g.when.elapsed().as_secs_f64() * 1000.0;
        let (dx, dy) = (x - g.at.0, y - g.at.1);
        let (cx, cy) = (x - g.dx, y - g.dy);
        g.at = (x, y);
        g.when = std::time::Instant::now();
        drop(grab);
        if dx.abs() > 1.5 {
            self.right.set(dx > 0.0);
        }
        self.change(|l| l.carried(dx.hypot(dy), ms));
        self.put(cx, cy);
    }

    fn let_go(self: &Rc<Self>) {
        let Some(g) = self.grab.take() else { return };
        self.hit.set_cursor_from_name(Some("grab"));
        if g.moved {
            self.change(Life::put_down);
            self.ctx.save_config();
            return;
        }
        let twice = gtk::Settings::default().map_or(400, |s| s.gtk_double_click_time()).max(250) as u128;
        if self.clicked.replace(Some(std::time::Instant::now())).is_some_and(|c| c.elapsed().as_millis() < twice) {
            self.clicked.set(None);
            self.tell();
        } else {
            self.change(Life::clicked);
        }
    }

    fn keys(self: &Rc<Self>) {
        let k = gtk::EventControllerKey::new();
        let w = Rc::downgrade(self);
        k.connect_key_pressed(move |_, key, _, held| {
            let Some(f) = w.upgrade() else { return glib::Propagation::Proceed };
            if key == gdk::Key::Menu || (key == gdk::Key::F10 && held.contains(gdk::ModifierType::SHIFT_MASK)) {
                f.choose();
                return glib::Propagation::Stop;
            }
            let (dx, dy) = match key {
                gdk::Key::Left => (-16.0, 0.0),
                gdk::Key::Right => (16.0, 0.0),
                gdk::Key::Up => (0.0, -16.0),
                gdk::Key::Down => (0.0, 16.0),
                _ => return glib::Propagation::Proceed,
            };
            f.shut();
            f.change(Life::bothered);
            if dx != 0.0 {
                f.right.set(dx > 0.0);
            }
            let (x, y) = f.at.get();
            f.put(x + dx, y + dy);
            f.ctx.save_config();
            glib::Propagation::Stop
        });
        self.hit.add_controller(k);
        // Enter: the pointer's clicks are the window's to take, above
        let w = Rc::downgrade(self);
        self.hit.connect_clicked(move |_| {
            if let Some(f) = w.upgrade() {
                f.tell();
            }
        });
    }

    fn shut(&self) {
        if let Some(p) = self.info.take() {
            p.popdown();
            if p.parent().is_some() {
                p.unparent();
            }
        }
    }

    /// Who it is, and its verse to read.
    fn tell(self: &Rc<Self>) {
        if self.info.borrow().as_ref().is_some_and(|p| p.is_visible()) {
            return self.shut();
        }
        self.shut();
        self.change(Life::bothered);
        let kind = self.kind.borrow().clone();
        let Some(&(_, name, tells, book, chapter, verse)) = PETS.iter().find(|p| p.0 == kind) else { return };
        let at = Ref::new(book, chapter, verse);
        let col = gtk::Box::new(gtk::Orientation::Vertical, 4);
        for (m, side) in [(8, true), (8, false)] {
            if side {
                col.set_margin_top(m);
                col.set_margin_bottom(m);
            } else {
                col.set_margin_start(m);
                col.set_margin_end(m);
            }
        }
        col.append(&gtk::Label::builder().label(t(name)).css_classes(["heading"]).build());
        col.append(&gtk::Label::builder().label(t(tells)).wrap(true).max_width_chars(26).justify(gtk::Justification::Center).build());
        let read = gtk::Button::builder().label(format!("{} {at}", t("Read"))).halign(gtk::Align::Center).css_classes(["pill", "suggested-action"]).margin_top(6).build();
        read.set_widget_name("friend-read");
        let w = Rc::downgrade(self);
        read.connect_clicked(move |_| {
            if let Some(f) = w.upgrade() {
                f.shut();
                f.ctx.open_for_kids(&at);
            }
        });
        col.append(&read);
        // (with animations off there's nothing to see)
        if gtk::Settings::default().is_none_or(|s| s.is_gtk_enable_animations()) {
            let feed = gtk::Button::builder().label(t("Give it a snack")).halign(gtk::Align::Center).css_classes(["pill"]).build();
            feed.set_widget_name("friend-feed");
            let w = Rc::downgrade(self);
            feed.connect_clicked(move |_| {
                if let Some(f) = w.upgrade() {
                    f.shut();
                    f.change(Life::fed);
                }
            });
            col.append(&feed);
        }
        let pop = gtk::Popover::builder().child(&col).position(gtk::PositionType::Top).build();
        pop.set_widget_name("friend-tells");
        pop.set_parent(&self.hit);
        self.info.replace(Some(pop.clone()));
        pop.popup();
    }
}

#[cfg(test)]
fn pump_once() {
    crate::testutil::pump();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{ctx, find_named, gtk_test, has_text, pump};

    fn pixels(kind: &str, mood: Mood, ms: f64) -> Vec<u8> {
        let mut s = cairo::ImageSurface::create(cairo::Format::ARgb32, 200, 200).unwrap();
        {
            let cr = cairo::Context::new(&s).unwrap();
            cr.translate(40.0, 40.0);
            let (art, ways) = ways_of(kind, mood).unwrap();
            draw(&cr, art, ways, &pose_of(kind, mood, ms), 1.0);
            cr.status().expect("drawn without a fault");
        }
        s.flush();
        let d = s.data().unwrap().to_vec();
        d
    }

    #[test]
    fn every_animal_is_drawn_and_moves_its_own_way_in_every_mood() {
        let ink = |p: &[u8]| p.chunks(4).filter(|c| c[3] > 40).count();
        for (kind, ..) in PETS {
            for (mood, name) in MOODS {
                for ms in [0.0, 350.0, 900.0, 2_000.0, 3_500.0] {
                    assert!(ink(&pixels(kind, mood, ms)) > 1_500, "{kind}, {name}, at {ms}: there's something to see");
                }
                assert!([200.0, 500.0, 850.0, 1_300.0, 1_700.0].iter().any(|ms| pixels(kind, mood, *ms) != pixels(kind, mood, 0.0)), "{kind} moves, {name}");
            }
        }
        // carried, no two go alike
        let held = |k: &str| {
            let mut w: Vec<_> = animals()[k].moods["held"].values().filter(|w| !w.turns.is_empty()).map(|w| format!("{:?}{:?}", w.ms, w.turns)).collect();
            w.sort();
            w
        };
        for (i, a) in PETS.iter().enumerate() {
            for b in &PETS[i + 1..] {
                assert_ne!(held(a.0), held(b.0), "{} and {}", a.0, b.0);
            }
        }
    }

    #[test]
    fn left_alone_it_eats_then_sleeps_and_a_click_wakes_it() {
        let mut l = Life::new();
        l.pass(59_000.0);
        assert_eq!(l.mood, Mood::Awake);
        l.pass(1_100.0);
        assert_eq!(l.mood, Mood::Eating);
        l.pass(3_800.0);
        assert_eq!(l.mood, Mood::Asleep);
        l.pass(600_000.0);
        assert_eq!(l.mood, Mood::Asleep, "it sleeps till it's touched");
        l.clicked();
        assert_eq!(l.mood, Mood::Waking, "the raven has his bread to pick up");
        l.pass(1_200.0);
        assert_eq!(l.mood, Mood::Awake);
        l.clicked();
        assert_eq!(l.mood, Mood::Joy);
    }

    /// The owner: "animals are not eating … i don't see it let me watch them".
    #[test]
    fn given_a_snack_it_eats_there_and_then_and_is_glad() {
        let mut l = Life::new();
        l.fed();
        assert_eq!(l.mood, Mood::Eating);
        l.pass(3_600.0);
        assert_eq!(l.mood, Mood::Eating);
        l.pass(200.0);
        assert_eq!(l.mood, Mood::Joy, "not asleep on it");
        l.pass(1_200.0);
        assert_eq!(l.mood, Mood::Awake);
    }

    #[test]
    fn it_goes_as_fast_as_it_s_dragged_and_slows_when_the_hand_does() {
        let mut l = Life::new();
        for _ in 0..10 {
            l.carried(2.0, 16.0);
        }
        let slow = l.pace;
        for _ in 0..10 {
            l.carried(40.0, 16.0);
        }
        assert!(l.pace > 2.0 * slow && l.pace <= 3.0, "{slow} then {}", l.pace);
        for _ in 0..30 {
            l.pass(33.0);
        }
        assert!(l.pace < 0.5, "held still, it all but stops: {}", l.pace);
        l.put_down();
        assert_eq!((l.mood, l.pace), (Mood::Awake, 1.0));
    }

    #[test]
    fn with_animations_off_nothing_moves_and_it_still_sleeps() {
        let mut l = Life { quiet: true, ..Life::new() };
        l.pass(61_000.0);
        assert_eq!((l.mood, l.ms), (Mood::Asleep, 0.0), "no snack: that's all movement");
        l.clicked();
        assert_eq!(l.mood, Mood::Awake);
    }

    #[test]
    fn it_s_off_until_asked_for_stays_in_the_window_and_says_who_it_is() {
        gtk_test(|| {
            let c = ctx();
            let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
            let f = Friend::over(&c, &page);
            assert!(!f.hit.is_visible() && !f.area.is_visible(), "off until it's switched on");
            f.over.set_size_request(600, 400);
            let _w = crate::testutil::in_window(&f.over);
            {
                let mut g = c.config.borrow_mut();
                g.friend = true;
                g.friend_is = "raven".into();
            }
            c.friend_changed();
            pump();
            assert!(f.hit.is_visible() && f.area.is_visible());
            // out of sight a while, as behind the splash: it's alive after
            f.over.set_visible(false);
            let t = std::time::Instant::now();
            while t.elapsed() < std::time::Duration::from_millis(150) {
                pump();
            }
            f.over.set_visible(true);
            f.change(Life::clicked);
            let t = std::time::Instant::now();
            while f.life.borrow().ms == 0.0 && f.over.root().and_downcast::<gtk::Window>().is_some_and(|w| w.is_active()) && t.elapsed() < std::time::Duration::from_secs(5) {
                pump();
            }
            assert!(f.ticking(), "its time still passes");
            // dragged past the edge, it stays whole inside
            let (x, y) = f.at.get();
            f.grab.replace(Some(Grab { dx: 10.0, dy: 10.0, moved: false, at: (x + 10.0, y + 10.0), when: std::time::Instant::now() }));
            f.dragged(x + 12.0, y + 11.0, 2.0);
            assert_eq!(f.at.get(), (x, y), "a hand that shakes isn't a drag");
            f.dragged(5_000.0, 5_000.0, 4_000.0);
            assert_eq!(f.life.borrow().mood, Mood::Held);
            assert!(f.right.get(), "it faces where it goes");
            f.let_go();
            let (w, h) = (f.over.width() as f64, f.over.height() as f64);
            assert_eq!(f.at.get(), (w - SIZE, h - SIZE));
            assert_eq!(crate::config::Config::load().friend_at, (1.0, 1.0), "and is there next time");
            // a double click: who it is, and where to read of it
            f.tell();
            pump();
            let pop = find_named(f.hit.upcast_ref(), "friend-tells").expect("who it is");
            assert!(has_text(&pop, "Ravens brought Elijah his bread") && has_text(&pop, "Read 1 Kings 17:6"));
            if let Some(b) = find_named(&pop, "friend-feed").and_downcast::<gtk::Button>() {
                f.change(|l| l.quiet = false);
                b.emit_clicked();
                assert!(f.life.borrow().mood == Mood::Eating && f.info.borrow().is_none());
                f.tell();
            }
            f.tell();
            assert!(f.info.borrow().is_none(), "again: it closes");
            // the owner: "right click on the pet allows me to change him or
            // turn him off"
            f.choose();
            pump();
            let pop = find_named(f.hit.upcast_ref(), "friend-choose").expect("the others");
            assert!(PETS.iter().all(|p| has_text(&pop, p.1)));
            let press = |id: &str| find_named(f.hit.upcast_ref(), id).and_downcast::<gtk::Button>().unwrap().emit_clicked();
            press("friend-be-donkey");
            assert!(*f.kind.borrow() == "donkey" && c.config.borrow().friend_is == "donkey" && f.info.borrow().is_none());
            // and the donkey "should sometimes get away from the mouse":
            // the third time it comes near
            f.change(|l| {
                l.quiet = false;
                l.turn_to(Mood::Awake);
            });
            f.put(400.0, 200.0);
            let mut bolts = vec![];
            for _ in 0..3 {
                f.pointer(0.0, 0.0);
                f.pointer(390.0, 240.0);
                bolts.push(f.run.get().is_some());
            }
            assert_eq!(bolts, [false, false, true]);
            assert!(f.right.get() && f.run.get().unwrap() > 400.0, "away from it");
            for _ in 0..60 {
                f.runs(33.0);
            }
            assert!(f.run.get().is_none() && f.at.get().0 > 500.0, "and there it stands: {:?}", f.at.get());
            // off, from there too, and Preferences has it so
            f.choose();
            press("friend-off");
            assert!(!f.hit.is_visible() && !c.config.borrow().friend, "and it goes when it's switched off");
            c.config.borrow_mut().friend_at = (0.94, 0.86);
            c.save_config();
        });
    }

    /// The newcomer couldn't press "Read" on Today: it sat on it.
    #[test]
    fn it_doesn_t_stand_on_a_button() {
        gtk_test(|| {
            let c = ctx();
            let page = gtk::Fixed::new();
            let read = gtk::Button::with_label("Read");
            read.set_size_request(120, 40);
            page.put(&read, 400.0, 300.0);
            let f = Friend::over(&c, &page);
            f.over.set_size_request(800, 600);
            let _w = crate::testutil::in_window(&f.over);
            c.config.borrow_mut().friend = true;
            c.friend_changed();
            pump();
            f.put(410.0, 290.0);
            pump();
            f.step_aside();
            let (x, y) = f.place(f.over.width() as f64, f.over.height() as f64);
            assert!(!f.in_the_way(x, y), "at {x},{y}");
            assert!((x - 410.0).hypot(y - 290.0) < SIZE * 2.0, "not far off");
            read.set_visible(false);
            pump();
            f.step_aside();
            assert_eq!(f.aside.get(), (0.0, 0.0), "and back, once there's nothing there");
        });
    }

    #[test]
    fn what_each_tells_is_in_its_verse() {
        let c = crate::testutil::ctx();
        let Some(m) = c.lib().get("engKJV2006eb") else { return }; // (none on this computer)
        for ((_, name, _, book, ch, v), word) in PETS.iter().zip(["lamb", "olive", "bread", "ass", "lions", "fish"]) {
            let said = m.verse_plain(book, *ch, *v).unwrap_or_default().to_lowercase();
            assert!(said.contains(word), "{name}: {said}");
        }
    }
}
