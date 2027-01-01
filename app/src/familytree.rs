//! The whole family tree in one, over time: everyone with a line to Adam,
//! under God; the angels and demons beside them; and, when switched on, the
//! families without a line, the people named alone and the gods of the
//! nations. Drag to move, scroll or + and − to zoom, press a name to see who
//! it is.
//!
//! Where everyone stands is worked out once, by tools/mkpeople.py; this draws
//! it. The list of characters says the same in words, for a screen reader.

use crate::characters::{about, pair, told_apart, who, JESUS};
use crate::ctx::Ctx;
use crate::i18n::t;
use adw::prelude::*;
use bible_core::people::{people, Kind, Person, ERAS};
use gtk::{gdk, glib, pango};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

/// The drawing's units: a column (a generation) and a row.
const GX: f64 = 205.0;
const GY: f64 = 21.0;
/// The times at the top, which stay.
const HEAD: f64 = 30.0;
/// Dots of room before the first name: "should not have any space before God".
const ROOM: f64 = 16.0;
const LEAST: f64 = 0.02;
const MOST: f64 = 2.2;
const LAYERS: [&str; 3] = ["Families not linked to Adam", "People without family", "Other gods"];
const LAYER_HEADS: [&str; 3] = ["Families whose line to Adam isn’t given", "People named without a family", "Gods of the nations"];
/// The eras in a word, where the whole name doesn't fit.
const SHORT: [&str; 10] = ["", "Eden", "Flood", "Patriarchs", "Egypt", "Judges", "United", "Divided", "Exile", "NT"];
/// Named from afar, when the rest are dots.
const LANDMARKS: [&str; 19] = [
    "LORD@Gen.1.1", "Lucifer@Isa.14.12", "Adam@Gen.2.19", "Noah@Gen.5.29", "Shem@Gen.5.32", "Ham@Gen.5.32", "Japheth@Gen.5.32", "Abraham@Gen.11.26", "Israel@Gen.25.26", "Esau@Gen.25.25",
    "Judah@Gen.29.35", "Levi@Gen.29.34", "Moses@Exo.2.10", "Aaron@Exo.4.14", "Saul@1Sa.9.2", "David@Rut.4.17", "Hezekiah@2Ki.16.20", "Zerubbabel@1Ch.3.19", "Jesus@Isa.7.14",
];

/// Who is drawn in gold: God and Jesus, and the angels and demons.
fn golden(p: &Person) -> bool {
    p.kind != Kind::Person && p.kind != Kind::OtherGod || p.id == JESUS
}

/// Where the view is: the point at its top left, and its scale.
#[derive(Clone, Copy, Debug, PartialEq)]
struct View {
    x: f64,
    y: f64,
    s: f64,
}

pub struct FamilyTree {
    ctx: Rc<Ctx>,
    together: RefCell<(Option<usize>, HashMap<usize, usize>, HashMap<usize, usize>)>,
    pub root: gtk::Box,
    area: gtk::DrawingArea,
    search: gtk::SearchEntry,
    hits: gtk::ListBox,
    hits_pop: gtk::Popover,
    found: RefCell<Vec<usize>>,
    layers: Vec<gtk::CheckButton>,
    side: gtk::Revealer,
    side_scroll: gtk::ScrolledWindow,
    view: Rc<Cell<View>>,
    placed: Cell<bool>,
    selected: Cell<Option<usize>>,
    /// each layer's top and bottom row, as the data has it
    spans: Vec<(f64, f64)>,
    flight: RefCell<Option<adw::TimedAnimation>>,
    /// where each name was last written: what's pressed is the name there
    written: RefCell<Vec<(f64, f64, f64, f64, usize)>>,
    /// where each line was last drawn, and the two it joins: a press on one
    /// says how
    lines: RefCell<Vec<Drawn>>,
    /// the two whose line was pressed
    joined: Cell<Option<(usize, usize)>>,
}

enum Pressed {
    One(usize),
    Line(usize, usize),
}

/// A line on the drawing: who it joins, and points along it.
struct Drawn {
    ends: (usize, usize),
    along: Vec<(f64, f64)>,
}

/// Points along a curve, close enough together to press.
fn along(a: (f64, f64), b: (f64, f64), c: (f64, f64), d: (f64, f64)) -> Vec<(f64, f64)> {
    const N: usize = 28;
    (0..=N)
        .map(|i| {
            let k = i as f64 / N as f64;
            let j = 1.0 - k;
            let at = |a: f64, b: f64, c: f64, d: f64| j * j * j * a + 3.0 * j * j * k * b + 3.0 * j * k * k * c + k * k * k * d;
            (at(a.0, b.0, c.0, d.0), at(a.1, b.1, c.1, d.1))
        })
        .collect()
}

/// How far a point is from a line.
fn far_from(line: &[(f64, f64)], x: f64, y: f64) -> f64 {
    line.windows(2)
        .map(|w| {
            let ((ax, ay), (bx, by)) = (w[0], w[1]);
            let (dx, dy) = (bx - ax, by - ay);
            let k = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy).max(1e-9)).clamp(0.0, 1.0);
            (ax + k * dx - x).hypot(ay + k * dy - y)
        })
        .fold(f64::INFINITY, f64::min)
}

/// The most lines drawn from someone to those named with them: God is named
/// with nearly everyone, and a line to each was a wall.
const LINES: usize = 80;
/// and to those of another time, whom a verse names with them ("the law was
/// given by Moses, but grace and truth came by Jesus", John 1:17)
const FAR: usize = 30;

impl FamilyTree {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<FamilyTree> {
        let search = gtk::SearchEntry::builder().placeholder_text(t("Find someone in the tree")).hexpand(true).build();
        if let Some(words) = search.delegate() {
            words.set_property("width-chars", 6); // it grows; this is the least
        }
        search.set_widget_name("tree-search");
        crate::ctx::click_types(&search);
        search.update_property(&[gtk::accessible::Property::Label(&t("Find someone in the tree"))]);
        let hits = gtk::ListBox::builder().css_classes(["navigation-sidebar"]).selection_mode(gtk::SelectionMode::None).build();
        let hits_pop = gtk::Popover::builder()
            .child(&gtk::ScrolledWindow::builder().child(&hits).propagate_natural_height(true).max_content_height(420).min_content_width(320).hscrollbar_policy(gtk::PolicyType::Never).build())
            .autohide(false)
            .has_arrow(false)
            .position(gtk::PositionType::Bottom)
            .build();
        hits_pop.set_parent(&search);
        let whole = gtk::Button::with_label(&t("Whole Tree"));
        whole.set_widget_name("tree-whole");
        let zoom = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        zoom.add_css_class("linked");
        let out = gtk::Button::from_icon_name("zoom-out-symbolic");
        out.set_tooltip_text(Some(&t("Zoom out")));
        let inn = gtk::Button::from_icon_name("zoom-in-symbolic");
        inn.set_tooltip_text(Some(&t("Zoom in")));
        zoom.append(&out);
        zoom.append(&inn);
        let bar = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        bar.append(&search);
        bar.append(&whole);
        bar.append(&zoom);
        // ticks, so that it's plain which are on; they wrap on half a screen
        let chips = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).column_spacing(8).max_children_per_line(4).build();
        chips.set_widget_name("tree-layers");
        chips.append(&gtk::Label::builder().label(t("Also show")).xalign(0.0).css_classes(["dim-label"]).build());
        let layers: Vec<gtk::CheckButton> = LAYERS
            .iter()
            .map(|l| {
                let b = gtk::CheckButton::with_label(&t(l));
                chips.append(&b);
                if let Some(cell) = b.parent() {
                    cell.set_focusable(false); // the tick is what's reached
                }
                b
            })
            .collect();
        let top = gtk::Box::new(gtk::Orientation::Vertical, 8);
        top.set_margin_top(10);
        top.set_margin_bottom(10);
        top.set_margin_start(12);
        top.set_margin_end(12);
        top.append(&bar);
        top.append(&chips);

        let area = gtk::DrawingArea::builder().hexpand(true).vexpand(true).focusable(true).accessible_role(gtk::AccessibleRole::Img).build();
        area.set_widget_name("family-tree");
        area.update_property(&[gtk::accessible::Property::Label(&t("Family tree. Enter starts at Adam. Then Left goes to the parent, Right to the first child, Up and Down to brothers and sisters. Escape lets go."))]);
        let side_scroll = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).width_request(330).vexpand(true).css_classes(["view"]).build();
        let side = gtk::Revealer::builder().child(&side_scroll).transition_type(gtk::RevealerTransitionType::SlideLeft).halign(gtk::Align::End).build();
        let over = gtk::Overlay::builder().child(&area).build();
        over.add_overlay(&side);
        let note = gtk::Label::builder()
            .label(format!("{} {}", t("Each stands under the time they lived in or, with no date, where the text first names them. The thick line runs from Adam to Jesus, or to whoever you pick, and thin gold lines go from them to those named in the same verses, fainter to someone of another time: press a line to read how two are joined. A gold bracket joins husband and wife. Dotted isn’t certain, or isn’t by birth."), bible_core::people::CREDIT))
            .css_classes(["caption", "dim-label"])
            .wrap(true)
            .xalign(0.0)
            .margin_start(12)
            .margin_end(12)
            .margin_top(6)
            .margin_bottom(6)
            .build();
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.set_hexpand(true);
        root.append(&top);
        root.append(&over);
        root.append(&note);

        let spans = (0..4)
            .map(|l| people().list.iter().filter(|p| p.layer == l).fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.y), b.max(p.y))))
            .collect();
        let me = Rc::new(FamilyTree {
            ctx: ctx.clone(),
            root,
            area,
            search,
            hits,
            hits_pop,
            found: RefCell::new(vec![]),
            layers,
            together: RefCell::default(),
            lines: RefCell::default(),
            joined: Cell::new(None),
            side,
            side_scroll,
            view: Rc::new(Cell::new(View { x: 0.0, y: 0.0, s: 0.05 })),
            placed: Cell::new(false),
            selected: Cell::new(None),
            spans,
            flight: RefCell::new(None),
            written: RefCell::default(),
        });
        me.wire(&whole, &inn, &out);
        me
    }

    fn wire(self: &Rc<Self>, whole: &gtk::Button, inn: &gtk::Button, out: &gtk::Button) {
        let weak = Rc::downgrade(self);
        let with = move |f: fn(&Rc<FamilyTree>)| {
            let w = weak.clone();
            move || {
                if let Some(m) = w.upgrade() {
                    f(&m);
                }
            }
        };
        let f = with(|m| {
            m.close();
            m.fit(true);
        });
        whole.connect_clicked(move |_| f());
        let f = with(|m| m.zoom(1.25, None));
        inn.connect_clicked(move |_| f());
        let f = with(|m| m.zoom(0.8, None));
        out.connect_clicked(move |_| f());
        for b in &self.layers {
            let f = with(|m| {
                if m.selected.get().is_some_and(|i| !m.shows(&people().list[i])) {
                    m.close();
                }
                m.fit(true);
            });
            b.connect_toggled(move |_| f());
        }
        let w = Rc::downgrade(self);
        self.area.set_draw_func(move |area, cr, w_, h_| {
            if let Some(m) = w.upgrade() {
                m.draw(area, cr, w_ as f64, h_ as f64);
            }
        });
        let f = with(|m| {
            // whole at first; then where it was left
            if !m.placed.replace(true) {
                m.fit(false);
            }
        });
        self.area.connect_resize(move |_, w, h| {
            if w > 50 && h > 50 {
                f();
            }
        });
        // the pointer: move, zoom where it is, press a name
        let at = Rc::new(Cell::new((0.0, 0.0)));
        let motion = gtk::EventControllerMotion::new();
        let (w, a) = (Rc::downgrade(self), at.clone());
        motion.connect_motion(move |_, x, y| {
            a.set((x, y));
            if let Some(m) = w.upgrade() {
                m.area.set_cursor_from_name(Some(if m.pressed(x, y).is_some() { "pointer" } else { "grab" }));
            }
        });
        self.area.add_controller(motion);
        let wheel = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
        let (w, a) = (Rc::downgrade(self), at);
        wheel.connect_scroll(move |_, _, dy| {
            if let Some(m) = w.upgrade() {
                m.zoom((-dy * 0.18).exp(), Some(a.get()));
            }
            glib::Propagation::Stop
        });
        self.area.add_controller(wheel);
        let drag = gtk::GestureDrag::new();
        let from = Rc::new(Cell::new(self.view.get()));
        let (w, f) = (Rc::downgrade(self), from.clone());
        drag.connect_drag_begin(move |_, _, _| {
            if let Some(m) = w.upgrade() {
                m.land();
                f.set(m.view.get());
                m.area.grab_focus();
            }
        });
        let (w, f) = (Rc::downgrade(self), from);
        drag.connect_drag_update(move |g, dx, dy| {
            if let Some(m) = w.upgrade().filter(|_| dx.hypot(dy) > 4.0) {
                g.set_state(gtk::EventSequenceState::Claimed);
                let v = f.get();
                m.look(View { x: v.x - dx / v.s, y: v.y - dy / v.s, s: v.s });
            }
        });
        let w = Rc::downgrade(self);
        drag.connect_drag_end(move |g, dx, dy| {
            let (Some(m), Some((x, y))) = (w.upgrade(), g.start_point()) else { return };
            if dx.hypot(dy) <= 4.0 {
                match m.pressed(x, y) {
                    Some(Pressed::One(i)) => m.show(i),
                    Some(Pressed::Line(a, b)) => m.show_line(a, b),
                    None => m.close(),
                }
            }
        });
        self.area.add_controller(drag);
        let keys = gtk::EventControllerKey::new();
        let w = Rc::downgrade(self);
        keys.connect_key_pressed(move |_, k, _, _| {
            let Some(m) = w.upgrade() else { return glib::Propagation::Proceed };
            let v = m.view.get();
            let by = |dx: f64, dy: f64| m.look(View { x: v.x + dx / v.s, y: v.y + dy / v.s, s: v.s });
            // with someone picked the arrows walk the family; else they move
            // the drawing
            if let Some(i) = m.selected.get() {
                let step = match k {
                    gdk::Key::Left => Some(m.kin(i, -1, 0)),
                    gdk::Key::Right => Some(m.kin(i, 1, 0)),
                    gdk::Key::Up => Some(m.kin(i, 0, -1)),
                    gdk::Key::Down => Some(m.kin(i, 0, 1)),
                    _ => None,
                };
                if let Some(to) = step {
                    match to {
                        Some(to) => m.show(to),
                        None => m.ctx.say(&t("No one further that way")),
                    }
                    return glib::Propagation::Stop;
                }
            }
            match k {
                gdk::Key::Return | gdk::Key::KP_Enter if m.selected.get().is_none() => {
                    if let Some(adam) = people().find("Adam@Gen.2.19") {
                        m.show(adam);
                    }
                }
                gdk::Key::Left => by(-60.0, 0.0),
                gdk::Key::Right => by(60.0, 0.0),
                gdk::Key::Up => by(0.0, -60.0),
                gdk::Key::Down => by(0.0, 60.0),
                gdk::Key::plus | gdk::Key::equal | gdk::Key::KP_Add => m.zoom(1.3, None),
                gdk::Key::minus | gdk::Key::KP_Subtract => m.zoom(1.0 / 1.3, None),
                gdk::Key::Escape if m.selected.get().is_some() => m.close(),
                _ => return glib::Propagation::Proceed,
            }
            glib::Propagation::Stop
        });
        self.area.add_controller(keys);
        // find someone
        let w = Rc::downgrade(self);
        self.search.connect_search_changed(move |_| {
            if let Some(m) = w.upgrade() {
                m.look_for();
            }
        });
        let w = Rc::downgrade(self);
        // Down goes to who was found (it went on to the tree)
        let down = gtk::EventControllerKey::new();
        down.set_propagation_phase(gtk::PropagationPhase::Capture);
        down.connect_key_pressed(move |_, k, _, _| {
            let first = w.upgrade().filter(|m| k == gdk::Key::Down && m.hits_pop.is_visible()).and_then(|m| m.hits.row_at_index(0));
            if first.is_some_and(|r| r.grab_focus()) { glib::Propagation::Stop } else { glib::Propagation::Proceed }
        });
        self.search.add_controller(down);
        let w = Rc::downgrade(self);
        self.search.connect_activate(move |_| {
            let Some(m) = w.upgrade() else { return };
            m.look_for();
            let first = m.found.borrow().first().copied();
            if let Some(i) = first {
                m.show(i);
            }
        });
        let w = Rc::downgrade(self);
        self.search.connect_stop_search(move |_| {
            if let Some(m) = w.upgrade() {
                if !m.hits_pop.is_visible() {
                    m.close();
                }
                m.hits_pop.popdown();
            }
        });
        let w = Rc::downgrade(self);
        self.hits.connect_row_activated(move |_, r| {
            let Some(m) = w.upgrade() else { return };
            let i = m.found.borrow().get(r.index() as usize).copied();
            if let Some(i) = i {
                m.show(i);
            }
        });
        let pop = self.hits_pop.downgrade();
        self.search.connect_unmap(move |_| {
            if let Some(p) = pop.upgrade() {
                p.popdown();
            }
        });
        let pop = self.hits_pop.downgrade();
        self.search.connect_destroy(move |_| {
            if let Some(p) = pop.upgrade() {
                p.unparent();
            }
        });
        let a = self.area.downgrade();
        adw::StyleManager::default().connect_dark_notify(move |_| {
            if let Some(a) = a.upgrade() {
                a.queue_draw();
            }
        });
    }

    /// The keyboard goes to the tree, not on through every section.
    pub fn start(&self) {
        self.area.grab_focus();
    }

    fn look_for(&self) {
        while let Some(c) = self.hits.first_child() {
            self.hits.remove(&c);
        }
        let mut found = people().search(&self.search.text());
        found.truncate(40);
        for i in &found {
            let p = &people().list[*i];
            let b = gtk::Box::new(gtk::Orientation::Vertical, 0);
            b.append(&gtk::Label::builder().label(told_apart(p)).xalign(0.0).build());
            b.append(&gtk::Label::builder().label(who(p)).xalign(0.0).css_classes(["caption", "dim-label"]).build());
            self.hits.append(&b);
        }
        if self.search.is_mapped() && !self.search.text().trim().is_empty() {
            self.ctx.say(&match found.len() {
                0 => t("No one by that name"),
                1 => told_apart(&people().list[found[0]]),
                n => format!("{n} {}", t("found")),
            });
        }
        if found.is_empty() || !self.search.is_mapped() {
            self.hits_pop.popdown();
        } else {
            self.hits_pop.popup();
        }
        *self.found.borrow_mut() = found;
    }

    /// How two are joined, at the side: who they are to each other, and the
    /// verses that name them both.
    fn show_line(self: &Rc<Self>, a: usize, b: usize) {
        self.joined.set(Some((a, b)));
        let page = pair(&self.ctx, a, b, self.goer());
        self.beside(&page);
        self.area.queue_draw();
        let says: Vec<String> = ["pair-name", "pair-tie"].iter().filter_map(|n| std::iter::successors(page.first_child(), |w| w.next_sibling()).find(|w| w.widget_name() == *n)).filter_map(|w| w.downcast::<gtk::Label>().ok()).map(|l| l.text().to_string()).collect();
        self.ctx.say(&format!("{}. {}", says.join(". "), crate::characters::count(people().both(a, b).len())));
    }

    fn goer(self: &Rc<Self>) -> Rc<dyn Fn(usize)> {
        let w = Rc::downgrade(self);
        Rc::new(move |i| {
            if let Some(m) = w.upgrade() {
                m.show(i);
            }
        })
    }

    /// A page in the panel beside the tree.
    fn beside(self: &Rc<Self>, page: &gtk::Box) {
        let col = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let shut = gtk::Button::builder().icon_name("window-close-symbolic").css_classes(["flat", "circular"]).halign(gtk::Align::End).tooltip_text(t("Close")).build();
        shut.set_widget_name("tree-close");
        let w = Rc::downgrade(self);
        shut.connect_clicked(move |_| {
            if let Some(m) = w.upgrade() {
                m.close();
                m.area.grab_focus();
            }
        });
        col.append(&shut);
        col.append(page);
        col.set_margin_start(14);
        col.set_margin_end(14);
        col.set_margin_top(8);
        col.set_margin_bottom(18);
        self.side_scroll.set_child(Some(&col));
        self.side.set_reveal_child(true);
    }

    /// Go to someone, and say who they are at the side.
    pub fn show(self: &Rc<Self>, i: usize) {
        let p = &people().list[i];
        self.hits_pop.popdown();
        self.selected.set(Some(i));
        if p.layer > 0 && !self.layers[p.layer - 1].is_active() {
            self.layers[p.layer - 1].set_active(true);
        }
        self.joined.set(None);
        self.beside(&about(&self.ctx, i, true, self.goer(), None));
        self.placed.set(true);
        // (the panel came up in silence)
        let kin = crate::characters::family(p).iter().map(|(w, t)| format!("{w}: {}", t.iter().map(|x| if crate::characters::supposed(p, &people().list[x.who]) { format!("{} {}", people().list[x.who].name, crate::i18n::t("“as was supposed”, Luke 3:23")) } else if people().half(p, &people().list[x.who]) && p.siblings.iter().any(|s| s.who == x.who) { format!("{} ({})", people().list[x.who].name, crate::i18n::t("half")) } else if x.perhaps { format!("{} {}", crate::i18n::t("perhaps"), people().list[x.who].name) } else { people().list[x.who].name.clone() }).collect::<Vec<_>>().join(", "))).collect::<Vec<_>>().join(". ");
        self.ctx.say(&format!("{}. {}. {kin}", told_apart(p), who(p)));
        let s = self.view.get().s.max(0.95);
        let (w, h) = self.size();
        // to the left of the panel, with the family round it
        self.fly(View { x: p.x * GX + 45.0 - (w - 330.0).max(200.0) * 0.45 / s, y: self.row(p) * GY - h * 0.48 / s, s }, true);
    }

    /// The next in the family: a parent, the first child, or the brother or
    /// sister above or below on the drawing.
    fn kin(&self, i: usize, along: i32, down: i32) -> Option<usize> {
        let list = &people().list;
        let p = &list[i];
        if along < 0 {
            return p.up.or_else(|| p.parents.first().map(|t| t.who));
        }
        if along > 0 {
            // down the line to Jesus where it goes this way
            return p.children.iter().map(|t| t.who).find(|c| list[*c].spine).or_else(|| p.children.first().map(|t| t.who)).or_else(|| (0..list.len()).find(|c| list[*c].up == Some(i)));
        }
        let up = p.up?;
        let near = (0..list.len()).filter(|o| *o != i && list[*o].up == Some(up) && (list[*o].y - p.y) * down as f64 > 0.0);
        near.min_by(|a, b| (list[*a].y - p.y).abs().total_cmp(&(list[*b].y - p.y).abs()))
    }

    fn close(&self) {
        self.selected.set(None);
        self.joined.set(None);
        self.side.set_reveal_child(false);
        self.area.queue_draw();
    }

    fn size(&self) -> (f64, f64) {
        let (w, h) = (self.area.width() as f64, self.area.height() as f64);
        if w > 50.0 { (w, h) } else { (800.0, 600.0) }
    }

    fn shows(&self, p: &Person) -> bool {
        p.layer == 0 || self.layers[p.layer - 1].is_active()
    }

    /// Rows taken out above this layer, by the layers that are off.
    fn above(&self, layer: usize) -> f64 {
        (1..layer).filter(|l| !self.layers[l - 1].is_active()).map(|l| self.spans[l].1 - self.spans[l - 1].1).sum()
    }

    fn row(&self, p: &Person) -> f64 {
        p.y - self.above(p.layer)
    }

    /// The whole of what's on.
    fn fit(&self, fly: bool) {
        let shown = || people().list.iter().filter(|p| self.shows(p));
        let (a, b) = shown().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.x), b.max(p.x)));
        let (c, d) = shown().fold((f64::MAX, f64::MIN), |(c, d), p| (c.min(self.row(p)), d.max(self.row(p))));
        let (w, h) = self.size();
        let (tw, th) = ((b - a + 1.0) * GX, (d - c + 1.0) * GY);
        let s = ((w - 24.0) / tw).min((h - HEAD - 24.0) / th).clamp(LEAST, 1.0);
        self.fly(View { x: a * GX + tw / 2.0 - w / 2.0 / s, y: c * GY + th / 2.0 - (h + HEAD) / 2.0 / s, s }, fly);
    }

    /// The first column there is: God's (no one is before him, nor a time, so
    /// the columns to Adam have no name).
    fn first(&self) -> f64 {
        people().list.iter().filter(|p| self.shows(p)).map(|p| p.x).fold(0.0, f64::min)
    }

    /// The view, never with empty space before God, however it's moved.
    fn kept(&self, v: View) -> View {
        View { x: v.x.max(self.first() * GX - ROOM / v.s), ..v }
    }

    fn look(&self, v: View) {
        self.view.set(self.kept(v));
        self.area.queue_draw();
    }

    /// Stop a flight where it is.
    fn land(&self) {
        if let Some(f) = self.flight.take() {
            f.pause();
        }
    }

    fn fly(&self, to: View, fly: bool) {
        self.land();
        let to = self.kept(to);
        if !fly || !self.area.is_mapped() {
            return self.look(to);
        }
        let f = self.view.get();
        let (w, h) = self.size();
        let mid = |v: View| (v.x + w / 2.0 / v.s, v.y + h / 2.0 / v.s);
        let ((ax, ay), (bx, by)) = (mid(f), mid(to));
        let area = self.area.downgrade();
        let view = self.view.clone();
        let target = adw::CallbackAnimationTarget::new(move |e| {
            let s = (f.s.ln() + (to.s.ln() - f.s.ln()) * e).exp();
            view.set(View { s, x: ax + (bx - ax) * e - w / 2.0 / s, y: ay + (by - ay) * e - h / 2.0 / s });
            if let Some(a) = area.upgrade() {
                a.queue_draw();
            }
        });
        // (follows the desktop's "Reduce animation" by itself)
        let a = adw::TimedAnimation::new(&self.area, 0.0, 1.0, 600, target);
        a.set_easing(adw::Easing::EaseInOutCubic);
        a.play();
        *self.flight.borrow_mut() = Some(a);
    }

    fn zoom(&self, by: f64, at: Option<(f64, f64)>) {
        self.land();
        let v = self.view.get();
        let (w, h) = self.size();
        let (px, py) = at.unwrap_or((w / 2.0, h / 2.0));
        let s = (v.s * by).clamp(LEAST, MOST);
        self.look(View { s, x: v.x + px / v.s - px / s, y: v.y + py / v.s - py / s });
    }

    /// Where someone is in the view.
    fn at(&self, p: &Person) -> (f64, f64) {
        let v = self.view.get();
        ((p.x * GX - v.x) * v.s, (self.row(p) * GY - v.y) * v.s)
    }

    /// Close enough for names; else they're dots.
    fn named(&self) -> bool {
        self.view.get().s * GY >= 12.0
    }

    /// Who is at a point: the nearest name, or dot.
    fn hit(&self, x: f64, y: f64) -> Option<usize> {
        if y < HEAD {
            return None;
        }
        // a name first: from afar they're written over the dots, and pressing
        // Moses opened whoever's dot was nearest
        if let Some(b) = self.written.borrow().iter().rev().find(|b| (b.0..b.0 + b.2).contains(&x) && (b.1 - 3.0..b.1 + b.3 + 3.0).contains(&y)) {
            return Some(b.4);
        }
        let wide = if self.named() { 110.0 * self.view.get().s } else { 0.0 };
        let near = |p: &Person| {
            let (px, py) = self.at(p);
            let dx = if x < px { px - x } else { (x - px - wide).max(0.0) };
            dx.hypot(y - py)
        };
        people().list.iter().enumerate().filter(|(_, p)| self.shows(p)).map(|(i, p)| (near(p), i)).min_by(|a, b| a.0.total_cmp(&b.0)).filter(|(d, _)| *d < 12.0).map(|(_, i)| i)
    }

    /// What's at a point: a name, then a line, then whoever is near.
    fn pressed(&self, x: f64, y: f64) -> Option<Pressed> {
        let on_name = self.written.borrow().iter().any(|b| (b.0..b.0 + b.2).contains(&x) && (b.1..b.1 + b.3).contains(&y));
        let one = self.hit(x, y);
        // right on a dot, it's them: every line ends in one
        let on_dot = one.is_some_and(|i| {
            let (px, py) = self.at(&people().list[i]);
            (px - x).hypot(py - y) < 5.0
        });
        if y >= HEAD && !on_name && !on_dot {
            let lines = self.lines.borrow();
            let near = lines.iter().rev().map(|l| (far_from(&l.along, x, y), l)).filter(|(d, _)| *d < 6.0).min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, l)) = near {
                return Some(Pressed::Line(l.ends.0, l.ends.1));
            }
        }
        one.map(Pressed::One)
    }

    /// Everyone from this one back to where the line starts.
    fn line(&self, mut i: usize) -> Vec<usize> {
        let mut out = vec![i];
        while let Some(up) = people().list[i].up.filter(|u| !out.contains(u)) {
            out.push(up);
            i = up;
        }
        out
    }

    /// Who on the tree is named in the same verses as someone, and in how
    /// many. Kept for the one picked: it's asked at every frame.
    /// Those of another time are apart: `far`.
    fn with(&self, i: usize) -> HashMap<usize, usize> {
        self.look_up(i);
        self.most(&self.together.borrow().1, LINES)
    }

    fn far(&self, i: usize) -> HashMap<usize, usize> {
        self.look_up(i);
        self.most(&self.together.borrow().2, FAR)
    }

    fn look_up(&self, i: usize) {
        if self.together.borrow().0 != Some(i) {
            let count = |v: Vec<(usize, Vec<String>)>| v.into_iter().map(|(o, v)| (o, v.len())).collect();
            let (with, far) = people().together(i);
            *self.together.borrow_mut() = (Some(i), count(with), count(far));
        }
    }

    fn most(&self, of: &HashMap<usize, usize>, lines: usize) -> HashMap<usize, usize> {
        let mut all: Vec<(usize, usize)> = of.iter().filter(|(o, _)| self.shows(&people().list[**o])).map(|(o, n)| (*o, *n)).collect();
        all.sort_by_key(|(o, n)| (std::cmp::Reverse(*n), *o));
        all.truncate(lines);
        all.into_iter().collect()
    }

    fn draw(&self, area: &gtk::DrawingArea, cr: &gtk::cairo::Context, w: f64, h: f64) {
        self.written.borrow_mut().clear();
        let mut lines: Vec<Drawn> = vec![];
        let joined = |a: usize, b: usize| self.joined.get().is_some_and(|j| j == (a, b) || j == (b, a));
        let list = &people().list;
        let v = self.view.get();
        let dark = adw::StyleManager::default().is_dark();
        #[allow(deprecated)]
        let accent = area.style_context().lookup_color("accent_color").map(|c| (c.red() as f64, c.green() as f64, c.blue() as f64)).unwrap_or((0.2, 0.5, 0.9));
        let ink = if dark { (1.0, 1.0, 1.0) } else { (0.0, 0.0, 0.0) };
        // God, the angels and demons; and husband to wife
        let gold = if dark { (0.94, 0.76, 0.42) } else { (0.58, 0.38, 0.0) };
        let paper = if dark { (0.14, 0.14, 0.14) } else { (0.98, 0.98, 0.98) };
        let set = |c: (f64, f64, f64), a: f64| cr.set_source_rgba(c.0, c.1, c.2, a);
        let named = self.named();
        let pl = area.create_pango_layout(None);
        let font = |px: f64, bold: bool| {
            let mut f = area.pango_context().font_description().unwrap_or_default();
            f.set_absolute_size(px * pango::SCALE as f64);
            f.set_weight(if bold { pango::Weight::Semibold } else { pango::Weight::Normal });
            f
        };
        let cols = &people().columns;
        // each era: its first column, the next one's, and its name
        let eras: Vec<(f64, f64, String)> = std::iter::once((self.first(), 0.0, String::new())).chain(ERAS.iter().enumerate().map(|(i, e)| (cols[i], cols[i + 1], t(e)))).collect();
        let edge = |c: f64| (c * GX - 12.0 - v.x) * v.s;
        for (a, b, _) in eras.iter().step_by(2) {
            set(ink, 0.035);
            cr.rectangle(edge(*a), 0.0, edge(*b) - edge(*a), h);
            let _ = cr.fill();
        }
        // (never too small to read)
        let size = (v.s * GY * 0.7).clamp(11.0, 17.0);
        let sel = self.selected.get();
        let line = sel.map(|i| self.line(i));
        let holy = |p: &Person| [Kind::God, Kind::Angel, Kind::Demon].contains(&p.kind);
        let hot = |i: usize| line.as_ref().map_or(list[i].spine || holy(&list[i]), |l| l.contains(&i));
        let label = |p: &Person| if people().sharing(&p.name) > 1 && named { told_apart(p) } else { p.name.clone() };
        let wide = |p: &Person, bold: bool| {
            pl.set_font_description(Some(&font(size, bold)));
            pl.set_text(&label(p));
            pl.pixel_size().0 as f64
        };
        // a line from a parent to a child: a curve over the first gap, then
        // straight on to where the child stands
        let link = |lines: &mut Vec<Drawn>, a: &Person, ia: usize, b: &Person, ib: usize, strong: bool, dotted: bool| {
            // (TIPNR has a few parents in a later time than their child: a line
            // back across the tree says nothing; their pages say who they are)
            if b.x <= a.x {
                return;
            }
            let ((ax, y0), (bx, y1)) = (self.at(a), self.at(b));
            let far = bx - 3.0;
            let bend = if b.x > a.x + 1.0 { ((a.x + 1.0) * GX - v.x) * v.s - 3.0 } else { far };
            if ax.max(far) < -20.0 || ax.min(far) > w + 20.0 || y0.max(y1) < -20.0 || y0.min(y1) > h + 20.0 {
                return;
            }
            let x0 = if named { (ax + wide(a, hot(ia)) + 5.0).min(bend.max(ax)) } else { ax + 3.0 };
            cr.set_dash(if dotted { &[3.0, 4.0] } else { &[] }, 0.0);
            match (holy(b), strong) {
                (true, _) => set(gold, if strong || line.is_none() { 1.0 } else { 0.4 }),
                (_, true) => set(accent, 1.0),
                _ => set(ink, 0.3),
            }
            cr.set_line_width(if joined(ia, ib) { 3.5 } else if strong { 2.0 } else { (v.s * 1.6).clamp(0.5, 1.2) });
            if joined(ia, ib) {
                set(accent, 1.0);
            }
            let m = (x0 + bend) / 2.0;
            cr.move_to(x0, y0);
            cr.curve_to(m, y0, m, y1, bend, y1);
            if far > bend {
                cr.line_to(far, y1);
            }
            let _ = cr.stroke();
            let mut way = along((x0, y0), (m, y0), (m, y1), (bend, y1));
            way.push((far.max(bend), y1));
            lines.push(Drawn { ends: (ia, ib), along: way });
        };
        let shown: Vec<usize> = (0..list.len()).filter(|i| self.shows(&list[*i])).collect();
        for i in &shown {
            let p = &list[*i];
            if let Some(up) = p.up.filter(|_| !hot(*i)) {
                link(&mut lines, &list[up], up, p, *i, false, p.up_perhaps);
            }
            if let Some(o) = p.second.filter(|o| named && self.shows(&list[*o])) {
                link(&mut lines, &list[o], o, p, *i, false, p.second_perhaps);
            }
        }
        if named {
            // husband and wife, side by side in a column
            for i in &shown {
                let p = &list[*i];
                for m in p.mates.iter().filter(|m| m.who < *i && self.shows(&list[m.who]) && list[m.who].x == p.x) {
                    let o = &list[m.who];
                    let ((x, y), (_, oy)) = (self.at(p), self.at(o));
                    if !(-40.0..w + 40.0).contains(&x) || (y - oy).abs() > 500.0 || y.max(oy) < 0.0 || y.min(oy) > h {
                        continue;
                    }
                    let mine = sel == Some(*i) || sel == Some(m.who) || joined(*i, m.who);
                    set(gold, if mine { 1.0 } else { 0.5 });
                    cr.set_line_width(if mine { 2.0 } else { 1.0 });
                    cr.set_dash(if m.perhaps { &[3.0, 4.0] } else { &[] }, 0.0);
                    // (several wives: each its own rail, so the lines don't merge)
                    let rail = x - 9.0 - (if o.mates.len() > p.mates.len() { m.who } else { *i } % 4) as f64 * 5.0;
                    cr.move_to(x - 5.0, y);
                    cr.line_to(rail, y);
                    cr.line_to(rail, oy);
                    cr.line_to(x - 5.0, oy);
                    let _ = cr.stroke();
                    lines.push(Drawn { ends: (*i, m.who), along: vec![(x - 5.0, y), (rail, y), (rail, oy), (x - 5.0, oy)] });
                }
            }
        }
        for i in &shown {
            if let Some(up) = list[*i].up.filter(|_| hot(*i)) {
                link(&mut lines, &list[up], up, &list[*i], *i, true, list[*i].up_perhaps);
            }
        }
        cr.set_dash(&[], 0.0);
        // who's named in the same verses as the one picked: a thin gold curve
        // to each, stronger the more verses they share
        let with = sel.map(|i| self.with(i)).unwrap_or_default();
        // (fainter, to those of another time)
        let far = sel.map(|i| self.far(i)).unwrap_or_default();
        // Jesus and God: over the top of the tree, from one end to the other
        // ("the Son of God", Mark 1:1), whoever is picked
        let god = list.iter().position(|p| p.kind == Kind::God);
        let jesus = people().find(JESUS);
        if let (Some(g), Some(j)) = (god, jesus) {
            let ((gx, gy), (jx, jy)) = (self.at(&list[g]), self.at(&list[j]));
            let top = (self.spans[0].0 * GY - v.y) * v.s - 26.0;
            // (a curve reaches three quarters of the way to where it's pulled)
            let pull = gy + (top - gy) * 4.0 / 3.0;
            let mine = sel == Some(g) || sel == Some(j) || joined(g, j);
            set(gold, if mine { 1.0 } else { 0.55 });
            cr.set_line_width(if joined(g, j) { 3.5 } else if mine { 2.2 } else { 1.3 });
            let (b, c) = ((gx + (jx - gx) * 0.12, pull), (jx - (jx - gx) * 0.12, pull));
            cr.move_to(gx, gy - 6.0);
            cr.curve_to(b.0, b.1, c.0, c.1, jx, jy - 9.0);
            let _ = cr.stroke();
            lines.push(Drawn { ends: (g, j), along: along((gx, gy - 6.0), b, c, (jx, jy - 9.0)) });
        }
        if let Some(i) = sel {
            let (ax, ay) = self.at(&list[i]);
            for (o, n, far) in far.iter().map(|(o, n)| (o, n, true)).chain(with.iter().map(|(o, n)| (o, n, false))) {
                if (Some(i), Some(*o)) == (god, jesus) || (Some(i), Some(*o)) == (jesus, god) {
                    continue;
                }
                let (bx, by) = self.at(&list[*o]);
                let mine = joined(i, *o);
                set(if mine { accent } else { gold }, if mine { 1.0 } else if far { (0.16 + *n as f64 * 0.04).min(0.4) } else { (0.28 + *n as f64 * 0.06).min(0.85) });
                cr.set_line_width(if mine { 3.5 } else if *n > 4 && !far { 1.8 } else { 1.0 });
                // the text joins them by another name: not certain
                cr.set_dash(if people().by_another_name(i, *o) { &[3.0, 4.0] } else { &[] }, 0.0);
                // out to the side, so those in one column don't lie on each other
                let out = ((ay - by).abs() * 0.35).clamp(24.0, 260.0);
                cr.move_to(ax - 6.0, ay);
                cr.curve_to(ax - out, ay, bx - out, by, bx - 5.0, by);
                let _ = cr.stroke();
                lines.push(Drawn { ends: (i, *o), along: along((ax - 6.0, ay), (ax - out, ay), (bx - out, by), (bx - 5.0, by)) });
            }
            cr.set_dash(&[], 0.0);
        }
        *self.lines.borrow_mut() = lines;
        let write = |i: usize, x: f64, size: f64, bold: bool| -> f64 {
            let p = &list[i];
            let (_, y) = self.at(p);
            pl.set_font_description(Some(&font(size, bold)));
            pl.set_text(&label(p));
            let (tw, th) = pl.pixel_size();
            let (tw, th) = (tw as f64, th as f64);
            self.written.borrow_mut().push((x - 2.0, y - th / 2.0, tw + 5.0, th, i));
            set(paper, 0.86);
            cr.rectangle(x - 2.0, y - th / 2.0, tw + 5.0, th);
            let _ = cr.fill();
            if golden(p) || p.kind == Kind::OtherGod {
                set(gold, 1.0);
            } else if bold && sel != Some(i) {
                set(accent, 1.0);
            } else {
                set(ink, 0.92);
            }
            cr.move_to(x, y - th / 2.0);
            pangocairo::functions::show_layout(cr, &pl);
            if sel == Some(i) {
                set(accent, 1.0);
                cr.set_line_width(1.5);
                cr.rectangle(x - 5.0, y - th / 2.0 - 2.0, tw + 10.0, th + 4.0);
                let _ = cr.stroke();
            }
            tw
        };
        if named {
            for i in &shown {
                let (x, y) = self.at(&list[*i]);
                if (-260.0..w).contains(&x) && (-12.0..h + 12.0).contains(&y) {
                    write(*i, x, size, hot(*i) || sel == Some(*i) || with.contains_key(i));
                }
            }
        } else {
            for i in &shown {
                let p = &list[*i];
                let (x, y) = self.at(p);
                let strong = hot(*i) || holy(p) || with.contains_key(i);
                let r = if strong { 2.0 } else { 1.2 };
                if golden(p) {
                    set(gold, 1.0);
                } else if strong {
                    set(accent, 1.0);
                } else {
                    set(ink, 0.55);
                }
                cr.rectangle(x - r, y - r, 2.0 * r, 2.0 * r);
                let _ = cr.fill();
            }
            // the best known by name, where there's room
            let mut taken: Vec<(f64, f64, f64)> = vec![];
            let mut most: Vec<(&usize, &usize)> = with.iter().collect();
            most.sort_by_key(|(i, n)| (std::cmp::Reverse(**n), **i));
            for i in sel.into_iter().chain(most.into_iter().map(|(i, _)| *i)).chain(LANDMARKS.iter().filter_map(|l| people().find(l))) {
                let (x, y) = self.at(&list[i]);
                pl.set_font_description(Some(&font(13.0, true)));
                pl.set_text(&list[i].name);
                let tw = pl.pixel_size().0 as f64 + 8.0;
                let x = x.min(w - tw);
                if !(-20.0..w).contains(&x) || taken.iter().any(|(tx, ty, t)| x < tx + t && *tx < x + tw && (y - ty).abs() < 17.0) {
                    continue;
                }
                taken.push((x, y, tw));
                write(i, x, 13.0, true);
            }
        }
        // what each layer is
        pl.set_font_description(Some(&font(if named { 15.0 } else { 12.0 }, true)));
        for l in 1..=3 {
            if self.layers[l - 1].is_active() {
                let y = ((self.spans[l].0 - 3.0 - self.above(l)) * GY - v.y) * v.s;
                pl.set_text(&t(LAYER_HEADS[l - 1]));
                let (tw, th) = pl.pixel_size();
                let x = edge(self.first()).max(14.0);
                set(paper, 0.9);
                cr.rectangle(x - 3.0, y - th as f64 / 2.0, tw as f64 + 6.0, th as f64);
                let _ = cr.fill();
                set(ink, 0.9);
                cr.move_to(x, y - th as f64 / 2.0);
                pangocairo::functions::show_layout(cr, &pl);
            }
        }
        // the times stay at the top
        set(paper, 1.0);
        cr.rectangle(0.0, 0.0, w, HEAD);
        let _ = cr.fill();
        pl.set_font_description(Some(&font(12.0, true)));
        for (i, (a, b, name)) in eras.iter().enumerate() {
            let (a, b) = (edge(*a).max(0.0), edge(*b).min(w));
            if b - a < 8.0 {
                continue;
            }
            set(ink, if i % 2 == 0 { 0.13 } else { 0.07 });
            cr.rectangle(a, 0.0, b - a, HEAD);
            let _ = cr.fill();
            // whole, or cut short where it doesn't fit
            pl.set_width(-1);
            pl.set_text(name);
            if pl.pixel_size().0 as f64 > b - a - 8.0 {
                pl.set_text(&t(SHORT[i]));
            }
            pl.set_width(((b - a - 8.0) * pango::SCALE as f64) as i32);
            pl.set_ellipsize(pango::EllipsizeMode::End);
            if b - a > 24.0 {
                set(ink, 0.9);
                cr.move_to(a + 5.0, (HEAD - pl.pixel_size().1 as f64) / 2.0);
                pangocairo::functions::show_layout(cr, &pl);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{find_named, gtk_test, has_text, pump};

    fn page() -> (Rc<FamilyTree>, gtk::Window) {
        let ctx = crate::testutil::ctx();
        let tree = FamilyTree::new(&ctx);
        let win = crate::testutil::in_window(&tree.root);
        wait(200);
        (tree, win)
    }

    fn wait(ms: u64) {
        for _ in 0..ms / 10 {
            pump();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    fn id(s: &str) -> usize {
        people().find(s).unwrap()
    }

    #[test]
    fn it_opens_whole_and_someone_is_found_and_shown() {
        gtk_test(|| {
            let (tree, win) = page();
            let (w, h) = tree.size();
            for who in ["LORD@Gen.1.1", "Jesus@Isa.7.14", "Adam@Gen.2.19"] {
                let (x, y) = tree.at(&people().list[id(who)]);
                assert!((0.0..w).contains(&x) && (0.0..h).contains(&y), "{who} is in sight: {x}, {y} of {w}, {h}");
            }
            assert!(!tree.named(), "dots from afar");
            // a newcomer: the switches lay under the drawing
            let layers = find_named(tree.root.upcast_ref(), "tree-layers").unwrap();
            for b in &tree.layers {
                let b = b.compute_bounds(&tree.root).unwrap();
                let a = tree.area.compute_bounds(&tree.root).unwrap();
                assert!(b.y() + b.height() <= a.y(), "a switch is over the drawing: {b:?}, {a:?}");
            }
            assert!(layers.height() < 60, "one line where there's room: {}", layers.height());
            tree.search.set_text("ruth");
            tree.look_for();
            assert_eq!(tree.found.borrow()[0], id("Ruth@Rut.1.4"));
            tree.search.emit_activate();
            wait(900);
            assert!(tree.named(), "near enough to read");
            let (x, y) = tree.at(&people().list[id("Ruth@Rut.1.4")]);
            assert!((0.0..w - 330.0).contains(&x) && (HEAD..h).contains(&y), "beside the panel: {x}, {y}");
            assert_eq!(tree.hit(x + 5.0, y), Some(id("Ruth@Rut.1.4")));
            assert!(has_text(tree.side_scroll.upcast_ref(), "Mahlon") || find_named(tree.side_scroll.upcast_ref(), "character-family").is_some());
            win.close();
        });
    }

    /// "Can't see": the tree said nothing to the keyboard.
    /// The owner: "the family map should not have any space before God".
    #[test]
    fn nothing_is_before_god_however_it_s_moved() {
        gtk_test(|| {
            let (tree, _win) = page();
            let god = people().list.iter().find(|p| p.kind == Kind::God).unwrap();
            let room = |t: &FamilyTree| t.at(god).0;
            let ok = |t: &FamilyTree, when: &str| assert!(room(t) <= ROOM + 0.5, "{when}: {} before him", room(t));
            tree.fit(false);
            ok(&tree, "whole");
            let v = tree.view.get();
            tree.look(View { x: v.x - 5000.0, ..v });
            ok(&tree, "dragged past him");
            for by in [0.3, 1.25, 2.0, 0.1] {
                tree.zoom(by, Some((400.0, 300.0)));
                ok(&tree, "zoomed");
            }
        });
    }

    #[test]
    fn the_arrows_walk_the_family() {
        gtk_test(|| {
            let (tree, win) = page();
            let name = |i: Option<usize>| i.map(|i| people().list[i].name.as_str());
            let david = id("David@Rut.4.17");
            assert_eq!(name(tree.kin(david, -1, 0)), Some("Jesse"));
            assert_eq!(name(tree.kin(david, 1, 0)), Some("Solomon"));
            let below = tree.kin(david, 0, 1).expect("a brother");
            assert_eq!(people().list[below].up, people().list[david].up);
            assert_eq!(tree.kin(below, 0, -1), Some(david), "and back");
            assert_eq!(name(tree.kin(id("Adam@Gen.2.19"), -1, 0)), Some("God"));
            // Escape in the search lets go of who's shown
            tree.show(david);
            wait(50);
            tree.search.emit_by_name::<()>("stop-search", &[]);
            assert!(tree.selected.get().is_none() && !tree.side.reveals_child());
            win.close();
        });
    }

    #[test]
    fn the_layers_switch_on_below_and_the_rest_stays() {
        gtk_test(|| {
            let (tree, win) = page();
            let adam = tree.row(&people().list[id("Adam@Gen.2.19")]);
            let god = people().list.iter().find(|p| p.kind == Kind::OtherGod).unwrap();
            assert!(!tree.shows(god));
            tree.layers[2].set_active(true);
            assert!(tree.shows(god));
            let alone = tree.row(god);
            tree.layers[0].set_active(true);
            assert!(tree.row(god) > alone, "the families go in above");
            assert_eq!(tree.row(&people().list[id("Adam@Gen.2.19")]), adam);
            win.close();
        });
    }

    #[test]
    fn it_draws_near_and_far_and_zooms_where_the_pointer_is() {
        gtk_test(|| {
            let (tree, win) = page();
            for l in &tree.layers {
                l.set_active(true);
            }
            wait(700);
            for s in [LEAST, 0.2, 0.6, 1.0, MOST] {
                tree.look(View { s, ..tree.view.get() });
                let surface = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, 900, 700).unwrap();
                let cr = gtk::cairo::Context::new(&surface).unwrap();
                tree.draw(&tree.area, &cr, 900.0, 700.0);
                assert!(cr.status().is_ok(), "at {s}");
            }
            // from afar, a name pressed is that one (Moses opened Rehabiah)
            tree.look(View { s: LEAST, ..tree.view.get() });
            tree.fit(false);
            let surface = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, 900, 700).unwrap();
            tree.draw(&tree.area, &gtk::cairo::Context::new(&surface).unwrap(), 900.0, 700.0);
            let names = tree.written.borrow().clone();
            assert!(!tree.named() && names.len() > 4, "{}", names.len());
            for (x, y, w, h, i) in names.iter().filter(|n| n.1 > HEAD) {
                for along in [0.1, 0.5, 0.9] {
                    assert_eq!(tree.hit(x + w * along, y + h / 2.0), Some(*i), "{}", people().list[*i].name);
                }
            }
            tree.look(View { x: 0.0, y: 0.0, s: 0.5 });
            let under = |v: View| (v.x + 100.0 / v.s, v.y + 80.0 / v.s);
            let was = under(tree.view.get());
            tree.zoom(1.5, Some((100.0, 80.0)));
            let now = under(tree.view.get());
            assert!((was.0 - now.0).abs() < 0.01 && (was.1 - now.1).abs() < 0.01);
            win.close();
        });
    }

    /// The owner: "make Jesus golden like God", and "clicking Jesus should
    /// show a link to everyone".
    #[test]
    fn jesus_is_gold_and_picking_someone_links_who_they_re_named_with() {
        gtk_test(|| {
            let p = people();
            let at = |id: &str| p.find(id).unwrap();
            let jesus = at("Jesus@Isa.7.14");
            assert!(golden(&p.list[jesus]) && golden(&p.list[at("LORD@Gen.1.1")]));
            assert!(!golden(&p.list[at("Moses@Exo.2.10")]));
            let ctx = crate::testutil::ctx();
            let tree = FamilyTree::new(&ctx);
            let win = crate::testutil::in_window(&tree.root);
            tree.layers[0].set_active(true);
            tree.layers[1].set_active(true);
            tree.show(jesus);
            let with = tree.with(jesus);
            assert!(with.contains_key(&at("Nicodemus@Jhn.3.1")), "his own time");
            assert!(!with.contains_key(&at("Moses@Exo.2.10")), "another time");
            // the owner: "Jesus should point backwards". To whom a verse names
            // with him, and to nobody else
            let far = tree.far(jesus);
            for id in ["Moses@Exo.2.10", "Abraham@Gen.11.26", "David@Rut.4.17"] {
                assert!(far.contains_key(&at(id)), "{id}");
            }
            assert!(!far.contains_key(&at("Asaph@1Ch.6.39")) && far.keys().all(|o| !p.both(jesus, *o).is_empty()));
            // and in words beside the tree, each a press away
            let list = find_named(tree.root.upcast_ref(), "character-together").expect("who he's named with");
            assert!(crate::testutil::has_text(&list, "Peter") && crate::testutil::has_text(&list, "In the same verses, but of another time:"));
            win.close();
        });
    }

    /// The owner: "I want to see how they connect when I click in the line",
    /// "Jesus should connect to God too", "and Abraham lol, and Adam".
    #[test]
    fn a_press_on_a_line_says_how_two_are_joined() {
        gtk_test(|| {
            let (tree, win) = page();
            let (god, jesus) = (id("LORD@Gen.1.1"), id(JESUS));
            wait(100);
            let a = tree.lines.borrow().iter().filter(|l| l.ends == (god, jesus)).map(|l| l.along[14]).next().expect("God to Jesus, with no one picked");
            assert!(matches!(tree.pressed(a.0, a.1), Some(Pressed::Line(g, j)) if (g, j) == (god, jesus)));
            for (who, name) in [("Abraham@Gen.11.26", "Abraham"), ("Adam@Gen.2.19", "Adam"), ("Moses@Exo.2.10", "Moses")] {
                assert!(tree.with(god).contains_key(&id(who)), "God and {name}");
            }
            tree.show_line(jesus, id("Mary@Mat.1.16"));
            let side = tree.side.clone().upcast::<gtk::Widget>();
            let says = |n: &str| find_named(&side, n).and_downcast::<gtk::Label>().map(|l| l.text().to_string()).unwrap_or_default();
            assert_eq!(says("pair-name"), "Jesus and Mary");
            assert_eq!(says("pair-tie"), "Jesus is a son of Mary.");
            assert!(find_named(&side, "pair-verses").is_some());
            // the serpent is Satan by Revelation's word, not Genesis's
            tree.show_line(id("Satan@Deu.13.13"), id("Eve@Gen.3.20"));
            assert!(says("pair-tie").contains("only the serpent") && crate::testutil::has_text(&side, "Genesis 3:4"), "{}", says("pair-tie"));
            assert!(tree.with(id("Eve@Gen.3.20")).contains_key(&id("Satan@Deu.13.13")));
            // on to one of them, and closed
            tree.show(jesus);
            assert_eq!(tree.joined.get(), None);
            win.close();
        });
    }

    #[test]
    fn a_line_is_pressed_near_it_and_not_far_from_it() {
        let l = along((0.0, 0.0), (50.0, 0.0), (50.0, 100.0), (100.0, 100.0));
        assert!(far_from(&l, 50.0, 50.0) < 1.0 && far_from(&l, 50.0, 90.0) > 6.0);
    }
}
