//! The Map tab: places named in the chapter, on real geography.

use crate::i18n::{t, with};
use crate::ctx::Ctx;
use adw::prelude::*;
use bible_core::places::{self, geography, Place, ShapeKind};
use bible_core::Ref;
use gtk::{glib, pango};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// The default view: the land of Israel.
const HOME: (f64, f64, f64, f64) = (33.6, 29.6, 36.9, 33.6);

#[derive(Clone)]
struct Pin {
    place: Place,
    verses: Vec<u16>,
    /// named in the selected verse
    hot: bool,
    /// verses naming it (book view)
    count: usize,
}

/// What the Map’s This Chapter draws on the map, in place of a chapter.
#[derive(Default, Clone)]
pub struct Route {
    /// the numbers of each pin's stops ("1, 8"); none: named, not joined
    pub numbers: Vec<Vec<usize>>,
    /// from pin to pin, and whether it leads to the stop picked
    pub legs: Vec<(usize, usize, bool)>,
    /// the pin of the stop picked
    pub picked: Option<usize>,
    /// legs still to come, drawn faintly
    pub ahead: Vec<(usize, usize)>,
    /// the names alone: a long way's numbers lie on one another
    pub plain: bool,
    /// bows from pin to pin, with no way to go: what joins them
    pub bows: Vec<Bow>,
}

/// A bow between two pins: how wide, in which of the themes' colours (none:
/// grey), and how strongly it shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Bow {
    pub from: usize,
    pub to: usize,
    pub width: f64,
    pub colour: Option<usize>,
    pub alpha: f64,
}

pub struct MapView {
    ctx: Rc<Ctx>,
    pub root: gtk::Box,
    frame: gtk::Frame,
    area: gtk::DrawingArea,
    /// Open on the Map again, for beside the panel's title
    pub order_icon: gtk::Button,
    route: RefCell<Option<Route>>,
    /// all in view till you move the map yourself, whatever size it becomes
    fitted: Cell<bool>,
    on_pin: RefCell<Option<Box<dyn Fn(usize)>>>,
    /// its own zoom buttons, for where the page has them elsewhere
    zooms: gtk::Box,
    list: gtk::ListBox,
    caption: gtk::Label,
    pins: RefCell<Vec<Pin>>,
    /// centre (lon, lat) and degrees of longitude per 100 px
    centre: Cell<(f64, f64)>,
    scale: Cell<f64>,
    book: RefCell<(String, u16)>,
    /// screen positions of pins, for clicks
    hits: RefCell<Vec<(f64, f64, usize)>>,
    me: RefCell<std::rc::Weak<MapView>>,
}

fn hex(c: u32) -> (f64, f64, f64) {
    (
        ((c >> 16) & 0xff) as f64 / 255.0,
        ((c >> 8) & 0xff) as f64 / 255.0,
        (c & 0xff) as f64 / 255.0,
    )
}

/// A line from one stop to the next, with an arrow past its middle; a little
/// to one side, so the way back doesn't lie on the way there.
fn draw_leg(cr: &gtk::cairo::Context, a: (f64, f64), b: (f64, f64), picked: bool, dark: bool) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let d = dx.hypot(dy);
    if d < 1.0 {
        return;
    }
    let (ux, uy) = (dx / d, dy / d);
    let (ox, oy) = (-uy * 4.0, ux * 4.0);
    let (r, g, bl) = hex(match (picked, dark) {
        (true, false) => 0x1a5fb4,
        (true, true) => 0x78aeed,
        (false, false) => 0x8a5a2b,
        (false, true) => 0xcd9a6b,
    });
    cr.set_source_rgb(r, g, bl);
    cr.set_line_width(if picked { 4.5 } else { 2.2 });
    cr.set_line_cap(gtk::cairo::LineCap::Round);
    cr.move_to(a.0 + ox, a.1 + oy);
    cr.line_to(b.0 + ox, b.1 + oy);
    if d > 24.0 {
        let (mx, my, z) = (a.0 + dx * 0.55 + ox, a.1 + dy * 0.55 + oy, 8.0);
        cr.move_to(mx - ux * z - uy * z * 0.7, my - uy * z + ux * z * 0.7);
        cr.line_to(mx, my);
        cr.line_to(mx - ux * z + uy * z * 0.7, my - uy * z - ux * z * 0.7);
    }
    cr.stroke().ok();
}

impl MapView {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<MapView> {
        let area = gtk::DrawingArea::new();
        area.set_content_height(340);
        area.set_vexpand(false);
        area.add_css_class("map-canvas");
        // zoom buttons over the map, so zooming never depends on a scroll
        // wheel or touchpad alone
        let zoom_in = gtk::Button::from_icon_name("zoom-in-symbolic");
        zoom_in.set_tooltip_text(Some(&crate::i18n::t("Zoom in")));
        let zoom_out = gtk::Button::from_icon_name("zoom-out-symbolic");
        zoom_out.set_tooltip_text(Some(&crate::i18n::t("Zoom out")));
        let zoom_fit = gtk::Button::from_icon_name("zoom-fit-best-symbolic");
        zoom_fit.set_tooltip_text(Some(&crate::i18n::t("Show all places")));
        let zoom_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
        zoom_box.add_css_class("linked");
        zoom_box.add_css_class("osd");
        zoom_box.add_css_class("map-zoom");
        zoom_box.set_halign(gtk::Align::End);
        zoom_box.set_valign(gtk::Align::Start);
        zoom_box.set_margin_top(8);
        zoom_box.set_margin_end(8);
        for b in [&zoom_in, &zoom_out, &zoom_fit] {
            zoom_box.append(b);
        }
        let over = gtk::Overlay::new();
        over.set_child(Some(&area));
        over.add_overlay(&zoom_box);
        let frame = gtk::Frame::new(None);
        frame.set_child(Some(&over));
        frame.add_css_class("map-frame");

        let caption = gtk::Label::new(None);
        caption.set_xalign(0.0);
        caption.set_wrap(true);
        caption.add_css_class("dim-label");
        caption.add_css_class("caption");

        let list = gtk::ListBox::new();
        list.add_css_class("boxed-list");
        list.set_selection_mode(gtk::SelectionMode::None);

        let credit = gtk::Label::new(Some(places::CREDIT));
        credit.set_xalign(0.0);
        credit.set_wrap(true);
        credit.add_css_class("dim-label");
        credit.add_css_class("caption");
        credit.set_margin_top(6);

        let body = gtk::Box::new(gtk::Orientation::Vertical, 10);
        body.set_margin_top(12);
        body.set_margin_bottom(18);
        body.set_margin_start(12);
        body.set_margin_end(12);
        let order = gtk::Button::with_label(&crate::i18n::t("Open on the Map"));
        order.set_widget_name("map-order");
        order.set_halign(gtk::Align::Start);
        order.set_tooltip_text(Some(&crate::i18n::t("These places in the order the text names them: tick the stops of a journey to join them")));
        let order_icon = gtk::Button::from_icon_name("adw-external-link-symbolic");
        order_icon.add_css_class("flat");
        let tip = crate::i18n::t("Open on the Map: these places in order, to join the stops of a journey");
        order_icon.set_tooltip_text(Some(&tip));
        order_icon.update_property(&[gtk::accessible::Property::Label(&tip)]);
        body.append(&frame);
        body.append(&caption);
        body.append(&order);
        body.append(&list);
        body.append(&credit);
        let scroll = gtk::ScrolledWindow::builder()
            .child(&body)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .propagate_natural_height(true)
            .build();
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.append(&scroll);

        let m = Rc::new(MapView {
            ctx: ctx.clone(),
            root,
            frame,
            area,
            order_icon,
            route: RefCell::default(),
            fitted: Cell::new(false),
            on_pin: RefCell::default(),
            zooms: zoom_box,
            list,
            caption,
            pins: RefCell::new(vec![]),
            centre: Cell::new(((HOME.0 + HOME.2) / 2.0, (HOME.1 + HOME.3) / 2.0)),
            scale: Cell::new(1.0),
            book: RefCell::new((String::new(), 0)),
            hits: RefCell::new(vec![]),
            me: RefCell::new(std::rc::Weak::new()),
        });
        *m.me.borrow_mut() = Rc::downgrade(&m);

        let w = Rc::downgrade(&m);
        let open = move |_: &gtk::Button| {
            if let Some(m) = w.upgrade() {
                let (book, chapter) = m.book.borrow().clone();
                m.ctx.open_journey(&book, chapter);
            }
        };
        order.connect_clicked(open.clone());
        m.order_icon.connect_clicked(open);
        // nothing to put in order in a chapter that names no place, or one
        let (o, i) = (order.downgrade(), m.order_icon.downgrade());
        m.list.connect_visible_notify(move |l| {
            if let (Some(o), Some(i)) = (o.upgrade(), i.upgrade()) {
                o.set_visible(l.get_visible());
                i.set_sensitive(l.get_visible());
            }
        });

        let w = Rc::downgrade(&m);
        m.area.set_draw_func(move |area, cr, wd, ht| {
            if let Some(m) = w.upgrade() {
                m.draw(area, cr, wd as f64, ht as f64);
            }
        });

        // drag to pan
        let drag = gtk::GestureDrag::new();
        let start = Rc::new(Cell::new((0.0, 0.0)));
        let w = Rc::downgrade(&m);
        let s2 = start.clone();
        drag.connect_drag_begin(move |_, _, _| {
            if let Some(m) = w.upgrade() {
                s2.set(m.centre.get());
                m.fitted.set(false);
            }
        });
        let w = Rc::downgrade(&m);
        drag.connect_drag_update(move |_, dx, dy| {
            if let Some(m) = w.upgrade() {
                let (lon, lat) = start.get();
                let k = m.scale.get() / 100.0;
                let coslat = lat.to_radians().cos();
                m.centre.set((lon - dx * k, lat + dy * k * coslat));
                m.area.queue_draw();
            }
        });
        m.area.add_controller(drag);

        // scroll to zoom
        let sc = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
        let w = Rc::downgrade(&m);
        sc.connect_scroll(move |_, _, dy| {
            let Some(m) = w.upgrade() else {
                return glib::Propagation::Proceed;
            };
            // in proportion to how far you scroll: a wheel click is one step,
            // a touchpad's many small movements add up smoothly
            m.zoom_by(1.25f64.powf(dy.clamp(-3.0, 3.0)));
            glib::Propagation::Stop
        });
        m.area.add_controller(sc);
        for (b, f) in [(&zoom_in, 0.8), (&zoom_out, 1.25)] {
            let w = Rc::downgrade(&m);
            b.connect_clicked(move |_| {
                if let Some(m) = w.upgrade() {
                    m.zoom_by(f);
                }
            });
        }
        let w = Rc::downgrade(&m);
        zoom_fit.connect_clicked(move |_| {
            if let Some(m) = w.upgrade() {
                m.fit();
                m.fitted.set(m.route.borrow().is_some());
                m.area.queue_draw();
            }
        });

        // click a pin
        let click = gtk::GestureClick::new();
        let w = Rc::downgrade(&m);
        click.connect_released(move |g, n, x, y| {
            let Some(m) = w.upgrade() else { return };
            if n != 1 {
                return;
            }
            let hit = m
                .hits
                .borrow()
                .iter()
                .filter(|(px, py, _)| (px - x).hypot(py - y) < 12.0)
                .min_by(|a, b| {
                    (a.0 - x)
                        .hypot(a.1 - y)
                        .total_cmp(&(b.0 - x).hypot(b.1 - y))
                })
                .map(|h| h.2);
            if let Some(i) = hit {
                g.set_state(gtk::EventSequenceState::Claimed);
                if let Some(f) = m.on_pin.borrow().as_ref() {
                    return f(i);
                }
                m.show_pin(i, x, y);
            }
        });
        m.area.add_controller(click);

        let a = m.area.clone();
        adw::StyleManager::default().connect_dark_notify(move |_| a.queue_draw());
        m
    }

    /// The map alone, as tall as there's room for, telling `on_pin` which of
    /// its places is clicked: for the Map's This Chapter.
    pub fn alone(ctx: &Rc<Ctx>, on_pin: impl Fn(usize) + 'static) -> (Rc<MapView>, gtk::Frame) {
        let m = MapView::new(ctx);
        if let Some(b) = m.frame.parent().and_downcast::<gtk::Box>() {
            b.remove(&m.frame);
        }
        m.area.set_content_height(140);
        m.area.set_vexpand(true);
        m.frame.remove_css_class("map-frame");
        m.frame.add_css_class("map-edge");
        let w = Rc::downgrade(&m);
        m.area.connect_resize(move |_, _, _| {
            if let Some(m) = w.upgrade().filter(|m| m.fitted.get()) {
                m.fit();
            }
        });
        *m.on_pin.borrow_mut() = Some(Box::new(on_pin));
        let f = m.frame.clone();
        (m, f)
    }

    /// The page has the zoom buttons: these, and not the map's own.
    pub fn zoomed_by(self: &Rc<Self>, [out, all, on]: &[gtk::Button; 3]) {
        self.zooms.set_visible(false);
        for (b, f) in [(out, 1.25), (on, 0.8)] {
            let w = Rc::downgrade(self);
            b.connect_clicked(move |_| {
                if let Some(m) = w.upgrade() {
                    m.zoom_by(f);
                }
            });
        }
        let w = Rc::downgrade(self);
        all.connect_clicked(move |_| {
            if let Some(m) = w.upgrade() {
                m.fit();
                m.fitted.set(true);
                m.area.queue_draw();
            }
        });
    }

    /// Shows these places, joined as `route` says. `fit`: all in view.
    pub fn set_route(&self, places: &[&Place], route: Route, fit: bool) {
        let picked = route.picked;
        *self.pins.borrow_mut() = places.iter().enumerate().map(|(i, p)| Pin { place: (*p).clone(), verses: vec![], hot: picked == Some(i), count: 0 }).collect();
        *self.route.borrow_mut() = Some(route);
        if fit {
            self.fit();
            self.fitted.set(true);
        }
        self.area.queue_draw();
    }

    /// Moves the map, if need be, so this place isn't off its edge.
    pub fn bring_in(&self, i: usize) {
        let Some(p) = self.pins.borrow().get(i).cloned() else { return };
        let (w, h) = (self.area.width() as f64, self.area.height() as f64);
        let (x, y) = self.project(p.place.lon, p.place.lat, w, h);
        if self.fitted.get() || w <= 0.0 {
            return;
        }
        if x < 24.0 || y < 24.0 || x > w - 24.0 || y > h - 24.0 {
            self.centre.set((p.place.lon, p.place.lat));
            self.fitted.set(false);
            self.area.queue_draw();
        }
    }

    /// Show the places named across a whole book (for its introduction):
    /// the most-mentioned ones, without the list below the map.
    pub fn set_book(&self, book: &str) {
        let pins: Vec<Pin> = places::places()
            .in_book(book)
            .into_iter()
            .take(30)
            .map(|(p, n)| Pin {
                place: p.clone(),
                verses: vec![],
                hot: false,
                count: n,
            })
            .collect();
        let n = pins.len();
        *self.pins.borrow_mut() = pins;
        *self.book.borrow_mut() = (book.to_string(), 0);
        self.fit();
        self.list.set_visible(false);
        self.caption.set_text(&if n == 0 {
            t("No places are named in this book.")
        } else {
            with("The {n} places named most often in this book. Drag to move, scroll to zoom.", &[("n", &n.to_string())])
        });
        self.area.queue_draw();
    }

    /// Show the places of a chapter; `verse` marks those named in the selected verse.
    pub fn set_chapter(&self, book: &str, chapter: u16, verse: u16) {
        let same = { *self.book.borrow() == (book.to_string(), chapter) };
        let mut pins: Vec<Pin> = places::places()
            .in_chapter(book, chapter)
            .into_iter()
            .map(|(p, vs)| Pin {
                place: p.clone(),
                verses: vs.to_vec(),
                hot: verse > 0 && vs.contains(&verse),
                count: vs.len(),
            })
            .collect();
        pins.sort_by_key(|p| p.verses.first().copied().unwrap_or(0));
        *self.pins.borrow_mut() = pins;
        if !same {
            *self.book.borrow_mut() = (book.to_string(), chapter);
            self.fit();
        }
        self.fill_list(verse);
        self.area.queue_draw();
    }

    /// Zoom by a factor (below 1 zooms in), within sensible limits.
    fn zoom_by(&self, factor: f64) {
        self.fitted.set(false);
        self.scale.set((self.scale.get() * factor).clamp(0.05, 25.0));
        self.area.queue_draw();
    }

    fn fit(&self) {
        let pins = self.pins.borrow();
        // a way's own stops, where there are some: what's only named with it
        // may be on the other side of the sea
        let route = self.route.borrow();
        let stop = |i: usize| route.as_ref().is_some_and(|r| r.numbers.get(i).is_some_and(|n| !n.is_empty()));
        let some = route.as_ref().is_some_and(|r| r.plain) && (0..pins.len()).filter(|i| stop(*i)).count() > 1;
        let (mut x0, mut y0, mut x1, mut y1) = if pins.is_empty() {
            HOME
        } else {
            (f64::MAX, f64::MAX, f64::MIN, f64::MIN)
        };
        for (_, p) in pins.iter().enumerate().filter(|(i, _)| !some || stop(*i)) {
            x0 = x0.min(p.place.lon);
            x1 = x1.max(p.place.lon);
            y0 = y0.min(p.place.lat);
            y1 = y1.max(p.place.lat);
        }
        // never closer than about 150 km across, so there is context
        let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let w = (x1 - x0).max(1.6) * 1.35;
        let h = (y1 - y0).max(1.2) * 1.35;
        let width = self.area.width().max(380) as f64;
        let height = self.area.height().max(340) as f64;
        let coslat = cy.to_radians().cos();
        // degrees of longitude per 100 px that fit both directions
        let s = (w / width * 100.0).max(h / coslat / height * 100.0);
        self.centre.set((cx, cy));
        self.scale.set(s);
    }

    fn project(&self, lon: f64, lat: f64, w: f64, h: f64) -> (f64, f64) {
        let (cx, cy) = self.centre.get();
        let k = 100.0 / self.scale.get();
        let coslat = cy.to_radians().cos();
        (w / 2.0 + (lon - cx) * k, h / 2.0 - (lat - cy) * k / coslat)
    }

    fn draw(&self, area: &gtk::DrawingArea, cr: &gtk::cairo::Context, w: f64, h: f64) {
        let dark = adw::StyleManager::default().is_dark();
        let (sea, land, river, ink) = if dark {
            (0x1c2633, 0x30302e, 0x3d5a7a, 0xffffff)
        } else {
            (0xcfe2f3, 0xf3efe4, 0x8db4dc, 0x241f31)
        };
        let (r, g, b) = hex(sea);
        cr.set_source_rgb(r, g, b);
        cr.paint().ok();

        let path = |pts: &[(f64, f64)]| {
            for (i, (lon, lat)) in pts.iter().enumerate() {
                let (x, y) = self.project(*lon, *lat, w, h);
                if i == 0 {
                    cr.move_to(x, y);
                } else {
                    cr.line_to(x, y);
                }
            }
        };
        let geo = geography();
        // land with its holes
        cr.set_fill_rule(gtk::cairo::FillRule::EvenOdd);
        let (r, g, b) = hex(land);
        cr.set_source_rgb(r, g, b);
        for s in geo
            .iter()
            .filter(|s| matches!(s.kind, ShapeKind::Land | ShapeKind::Hole))
        {
            path(&s.pts);
            cr.close_path();
        }
        cr.fill().ok();
        // coast line
        let (ir, ig, ib) = hex(ink);
        let (rr, rg, rb) = hex(river);
        let (sr, sg, sb) = hex(sea);
        for s in geo {
            match s.kind {
                ShapeKind::Water => {
                    path(&s.pts);
                    cr.close_path();
                    cr.set_source_rgb(sr, sg, sb);
                    cr.fill_preserve().ok();
                    cr.set_source_rgb(rr, rg, rb);
                    cr.set_line_width(0.8);
                    cr.stroke().ok();
                }
                ShapeKind::River => {
                    path(&s.pts);
                    cr.set_source_rgb(rr, rg, rb);
                    cr.set_line_width(1.4);
                    cr.stroke().ok();
                }
                _ => {}
            }
        }

        let pl = area.create_pango_layout(None);
        let mut font = pango::FontDescription::from_string("Sans 8.5");
        pl.set_font_description(Some(&font));
        let mut taken: Vec<(f64, f64, f64, f64)> = vec![];
        let free = |taken: &Vec<(f64, f64, f64, f64)>, r: (f64, f64, f64, f64)| {
            !taken
                .iter()
                .any(|t| r.0 < t.0 + t.2 && r.0 + r.2 > t.0 && r.1 < t.1 + t.3 && r.1 + r.3 > t.1)
        };

        let pins = self.pins.borrow();
        let route = self.route.borrow().clone();
        for (from, to) in route.iter().flat_map(|r| r.ahead.iter()) {
            let (Some(a), Some(b)) = (pins.get(*from), pins.get(*to)) else { continue };
            let (a, b) = (self.project(a.place.lon, a.place.lat, w, h), self.project(b.place.lon, b.place.lat, w, h));
            cr.push_group();
            draw_leg(cr, a, b, false, dark);
            cr.pop_group_to_source().ok();
            cr.paint_with_alpha(0.3).ok();
        }
        for (from, to, picked) in route.iter().flat_map(|r| r.legs.iter()) {
            let (Some(a), Some(b)) = (pins.get(*from), pins.get(*to)) else { continue };
            let (a, b) = (self.project(a.place.lon, a.place.lat, w, h), self.project(b.place.lon, b.place.lat, w, h));
            draw_leg(cr, a, b, *picked, dark);
        }
        for bow in route.iter().flat_map(|r| r.bows.iter()) {
            let (Some(a), Some(b)) = (pins.get(bow.from), pins.get(bow.to)) else { continue };
            let (a, b) = (self.project(a.place.lon, a.place.lat, w, h), self.project(b.place.lon, b.place.lat, w, h));
            // (up and over, whichever way it goes)
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let by = ((a.0 + b.0) / 2.0 + dy * 0.16 * dx.signum(), (a.1 + b.1) / 2.0 - dx.abs() * 0.16);
            let c = bow.colour.map_or((ir, ig, ib), |i| crate::colours::seen(crate::colours::themes()[i % 6], hex(land)));
            cr.set_source_rgba(c.0, c.1, c.2, bow.alpha);
            cr.set_line_width(bow.width);
            cr.move_to(a.0, a.1);
            cr.curve_to(a.0 + (by.0 - a.0) * 2.0 / 3.0, a.1 + (by.1 - a.1) * 2.0 / 3.0, b.0 + (by.0 - b.0) * 2.0 / 3.0, b.1 + (by.1 - b.1) * 2.0 / 3.0, b.0, b.1);
            cr.stroke().ok();
        }
        // well-known places for orientation, faint
        let mut landmarks: Vec<&Place> = places::places()
            .list
            .iter()
            .filter(|p| p.refs.len() >= 120)
            .collect();
        landmarks.sort_by_key(|p| std::cmp::Reverse(p.refs.len()));
        // reserve the pins' own spots first
        for p in pins.iter() {
            let (x, y) = self.project(p.place.lon, p.place.lat, w, h);
            taken.push((x - 5.0, y - 5.0, 10.0, 10.0));
        }
        for p in landmarks {
            if pins.iter().any(|q| q.place.name == p.name) {
                continue;
            }
            let (x, y) = self.project(p.lon, p.lat, w, h);
            if x < 0.0 || y < 0.0 || x > w || y > h {
                continue;
            }
            pl.set_text(p.said());
            let (tw, th) = pl.pixel_size();
            let rect = (x + 5.0, y - th as f64 / 2.0, tw as f64, th as f64);
            if !free(&taken, rect) {
                continue;
            }
            taken.push(rect);
            cr.set_source_rgba(ir, ig, ib, 0.35);
            cr.arc(x, y, 2.2, 0.0, std::f64::consts::TAU);
            cr.fill().ok();
            cr.move_to(rect.0, rect.1);
            pangocairo::functions::show_layout(cr, &pl);
        }

        // the chapter's places
        let mut hits = vec![];
        let accent = hex(0x3584e4);
        let hot = hex(0xe01b24);
        font.set_weight(pango::Weight::Bold);
        font.set_size((9.0 * pango::SCALE as f64) as i32);
        pl.set_font_description(Some(&font));
        // hot pins last, so they sit on top
        let mut order: Vec<usize> = (0..pins.len()).collect();
        // (a journey's stops choose their labels' places before the others)
        let stop = |i: usize| route.as_ref().is_some_and(|r| r.numbers.get(i).is_some_and(|n| !n.is_empty()));
        order.sort_by_key(|i| (pins[*i].hot, !stop(*i)));
        for i in order {
            let p = &pins[i];
            let (x, y) = self.project(p.place.lon, p.place.lat, w, h);
            hits.push((x, y, i));
            // on a journey: the stop picked in the accent, the others plain,
            // and what's named but isn't a stop faint
            let numbers = route.as_ref().and_then(|r| r.numbers.get(i));
            let faint = numbers.is_some_and(|n| n.is_empty()) && !p.hot && route.as_ref().is_some_and(|r| r.numbers.iter().any(|n| !n.is_empty()));
            let (r, g, b) = match &route {
                Some(_) if p.hot => accent,
                Some(_) => hex(if dark { 0xcd9a6b } else { 0x8a5a2b }),
                None if p.hot => hot,
                None => accent,
            };
            cr.push_group();
            cr.set_source_rgb(1.0, 1.0, 1.0);
            cr.arc(
                x,
                y,
                if p.hot { 7.0 } else { 5.5 },
                0.0,
                std::f64::consts::TAU,
            );
            cr.fill().ok();
            cr.set_source_rgb(r, g, b);
            cr.arc(
                x,
                y,
                if p.hot { 5.5 } else { 4.0 },
                0.0,
                std::f64::consts::TAU,
            );
            cr.fill().ok();
            let numbers = numbers.filter(|_| !route.as_ref().is_some_and(|r| r.plain)).map(|n| n.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(", ")).unwrap_or_default();
            pl.set_text(format!("{} {numbers}", p.place.said()).trim_end());
            let (tw, th) = pl.pixel_size();
            let (tw, th) = (tw as f64, th as f64);
            // try right, left, above, below
            let around = |tw: f64, th: f64| [(x + 8.0, y - th / 2.0), (x - 8.0 - tw, y - th / 2.0), (x - tw / 2.0, y - 8.0 - th), (x - tw / 2.0, y + 8.0)];
            let mut spot = around(tw, th).into_iter().find(|s| free(&taken, (s.0, s.1, tw, th)));
            let (mut tw, mut th) = (tw, th);
            if spot.is_none() && !numbers.is_empty() && !p.hot {
                // no room for the name: the stop's number at least
                pl.set_text(&numbers);
                let (nw, nh) = pl.pixel_size();
                (tw, th) = (nw as f64, nh as f64);
                let at = around(tw, th);
                spot = at.into_iter().find(|s| free(&taken, (s.0, s.1, tw, th))).or(Some(at[2]));
            }
            if let Some((tx, ty)) = spot.or(if p.hot { Some(around(tw, th)[0]) } else { None }) {
                taken.push((tx, ty, tw, th));
                // a halo so labels read over coastlines
                cr.move_to(tx, ty);
                pangocairo::functions::layout_path(cr, &pl);
                let (lr, lg, lb) = hex(land);
                cr.set_source_rgba(lr, lg, lb, 0.9);
                cr.set_line_width(3.0);
                cr.stroke().ok();
                cr.set_source_rgb(ir, ig, ib);
                cr.move_to(tx, ty);
                pangocairo::functions::show_layout(cr, &pl);
            }
            cr.pop_group_to_source().ok();
            cr.paint_with_alpha(if faint { 0.45 } else { 1.0 }).ok();
        }
        *self.hits.borrow_mut() = hits;

        // scale bar
        let km_per_px = self.scale.get() / 100.0 * 111.32 * self.centre.get().1.to_radians().cos();
        let nice = [5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0]
            .into_iter()
            .find(|k| k / km_per_px >= 60.0)
            .unwrap_or(1000.0);
        let len = nice / km_per_px;
        cr.set_source_rgba(ir, ig, ib, 0.7);
        cr.set_line_width(2.0);
        cr.move_to(12.0, h - 14.0);
        cr.line_to(12.0 + len, h - 14.0);
        cr.stroke().ok();
        font.set_weight(pango::Weight::Normal);
        font.set_size((8.0 * pango::SCALE as f64) as i32);
        pl.set_font_description(Some(&font));
        pl.set_text(&format!("{} km", nice as i32));
        cr.move_to(12.0, h - 30.0);
        pangocairo::functions::show_layout(cr, &pl);
    }

    fn fill_list(&self, verse: u16) {
        while let Some(c) = self.list.first_child() {
            self.list.remove(&c);
        }
        let pins = self.pins.borrow();
        let (book, chapter) = self.book.borrow().clone();
        if pins.is_empty() {
            self.caption.set_text(
                &t("No places are named in this chapter. Drag to move around, scroll to zoom."),
            );
            self.list.set_visible(false);
            return;
        }
        let hot = pins.iter().filter(|p| p.hot).count();
        self.caption.set_text(&match (pins.len(), hot) {
            (1, _) => t("1 place named in this chapter."),
            (n, 0) => with("{n} places named in this chapter.", &[("n", &n.to_string())]),
            (n, h) => with("{n} places named in this chapter, {h} in verse {verse} (red).", &[("n", &n.to_string()), ("h", &h.to_string()), ("verse", &verse.to_string())]),
        });
        self.list.set_visible(true);
        for (i, p) in pins.iter().enumerate() {
            let vs: Vec<String> = p.verses.iter().map(|v| v.to_string()).collect();
            let sub = format!("v. {}", vs.join(", "));
            let row = adw::ActionRow::builder()
                .title(glib::markup_escape_text(p.place.said()).as_str())
                .subtitle(glib::markup_escape_text(&sub).as_str())
                .subtitle_lines(2)
                .activatable(true)
                .build();
            let dot = gtk::Image::from_icon_name("mark-location-symbolic");
            if p.hot {
                dot.add_css_class("error");
            } else {
                dot.add_css_class("accent");
            }
            row.add_prefix(&dot);
            let w = self.me.borrow().clone();
            let first = p.verses.first().copied().unwrap_or(1);
            let (bk, ch) = (book.clone(), chapter);
            let goto = gtk::Button::with_label(&format!("v. {first}"));
            goto.add_css_class("flat");
            goto.set_valign(gtk::Align::Center);
            goto.set_tooltip_text(Some(&crate::i18n::t("Go to the verse")));
            let ctx = self.ctx.clone();
            goto.connect_clicked(move |_| ctx.open_ref(&Ref::new(&bk, ch, first)));
            row.add_suffix(&goto);
            row.connect_activated(move |_| {
                if let Some(m) = w.upgrade() {
                    m.focus(i);
                }
            });
            self.list.append(&row);
        }
    }

    /// Centre on a pin and open its card.
    fn focus(&self, i: usize) {
        let Some(p) = self.pins.borrow().get(i).cloned() else {
            return;
        };
        self.centre.set((p.place.lon, p.place.lat));
        self.scale.set(self.scale.get().min(1.2));
        self.area.queue_draw();
        let (w, h) = (self.area.width() as f64, self.area.height() as f64);
        self.show_pin(i, w / 2.0, h / 2.0);
    }

    fn show_pin(&self, i: usize, x: f64, y: f64) {
        let Some(p) = self.pins.borrow().get(i).cloned() else {
            return;
        };
        let (book, chapter) = self.book.borrow().clone();
        let pop = gtk::Popover::new();
        pop.set_parent(&self.area);
        pop.set_pointing_to(Some(&gtk::gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
        let b = gtk::Box::new(gtk::Orientation::Vertical, 6);
        b.set_margin_top(6);
        b.set_margin_bottom(6);
        b.set_margin_start(6);
        b.set_margin_end(6);
        b.set_size_request(240, -1);
        let t = gtk::Label::new(Some(p.place.said()));
        t.add_css_class("heading");
        t.set_xalign(0.0);
        b.append(&t);
        if let Some(first) = p.place.first() {
            let d = gtk::Label::new(Some(&format!("{} {}", crate::i18n::t("First named in"), first)));
            d.set_wrap(true);
            d.set_xalign(0.0);
            d.set_max_width_chars(34);
            b.append(&d);
        }
        let n = gtk::Label::new(Some(&crate::i18n::t("Named in {} verses of the Bible").replace("{}", &p.place.refs.len().to_string())));
        n.add_css_class("dim-label");
        n.add_css_class("caption");
        n.set_xalign(0.0);
        b.append(&n);
        if chapter == 0 && p.count > 0 {
            let c = gtk::Label::new(Some(&format!(
                "{} verse{} in this book",
                p.count,
                if p.count == 1 { "" } else { "s" }
            )));
            c.add_css_class("caption");
            c.set_xalign(0.0);
            b.append(&c);
        }
        let flow = gtk::FlowBox::new();
        flow.set_selection_mode(gtk::SelectionMode::None);
        flow.set_max_children_per_line(6);
        for v in &p.verses {
            let btn = gtk::Button::with_label(&format!("{chapter}:{v}"));
            btn.add_css_class("flat");
            let ctx = self.ctx.clone();
            let (bk, v) = (book.clone(), *v);
            let popw = pop.downgrade();
            btn.connect_clicked(move |_| {
                if let Some(p) = popw.upgrade() {
                    p.popdown();
                }
                ctx.open_ref(&Ref::new(&bk, chapter, v));
            });
            flow.insert(&btn, -1);
        }
        b.append(&flow);
        let search = gtk::Button::with_label(&crate::i18n::t("Every mention"));
        search.add_css_class("pill");
        let ctx = self.ctx.clone();
        let name = p.place.name.clone();
        let popw = pop.downgrade();
        search.connect_clicked(move |_| {
            if let Some(p) = popw.upgrade() {
                p.popdown();
            }
            ctx.open_search(&name);
        });
        b.append(&search);
        pop.set_child(Some(&b));
        pop.connect_closed(|p| {
            let p = p.clone();
            glib::idle_add_local_once(move || p.unparent());
        });
        pop.popup();
    }
}

/// The three ways into the Map, at the top of it: through the years, after a
/// person, or the places of the chapter you're in. One page to look at, though
/// the last has a list of its own (journey.rs).
pub fn ways(ctx: &Rc<Ctx>, on: usize) -> (gtk::Box, Vec<gtk::ToggleButton>) {
    let b = gtk::Box::builder().css_classes(["linked"]).build();
    b.set_widget_name("map-ways");
    let all: Vec<gtk::ToggleButton> = [
        ("Through Time", "The years, from Abraham to Revelation, and what happened where"),
        ("A Person", "Where someone went, stop by stop"),
        ("This Chapter", "The places your chapter names, in order: tick the stops of a journey to join them"),
    ]
    .iter()
    .enumerate()
    .map(|(i, (name, says))| {
        let w = gtk::ToggleButton::builder().label(crate::i18n::t(name)).tooltip_text(crate::i18n::t(says)).active(i == on).build();
        w.set_widget_name(&format!("map-way-{i}"));
        b.append(&w);
        w
    })
    .collect();
    for (i, w) in all.iter().enumerate() {
        let (c, was) = (ctx.clone(), w.is_active());
        w.connect_clicked(move |w| {
            // (this page's own goes on saying which it is)
            w.set_active(was);
            if i == 2 {
                let (book, chapter) = {
                    let g = c.config.borrow();
                    (g.book.clone(), g.chapter.max(1))
                };
                c.open_journey(&book, chapter);
            } else {
                c.map_way(i);
            }
        });
    }
    (b, all)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{descendants, gtk_test, has_text, pump};

    fn draw_both(m: &MapView) {
        let surf = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, 600, 400).unwrap();
        let sm = adw::StyleManager::default();
        for scheme in [adw::ColorScheme::ForceLight, adw::ColorScheme::ForceDark] {
            sm.set_color_scheme(scheme);
            let cr = gtk::cairo::Context::new(&surf).unwrap();
            m.draw(&m.area, &cr, 600.0, 400.0);
        }
        sm.set_color_scheme(adw::ColorScheme::Default);
    }

    #[test]
    fn a_chapter_s_places_are_listed_pinned_and_open_their_card() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let m = MapView::new(&ctx);
            let win = crate::testutil::in_window(&m.root);
            let opened = std::rc::Rc::new(RefCell::new(None));
            let o = opened.clone();
            ctx.set_open_ref(move |r| *o.borrow_mut() = Some(r.to_string()));
            // John 4: Samaria, Sychar and others; verse 5 names some
            m.set_chapter("John", 4, 5);
            let n = m.pins.borrow().len();
            assert!(n > 1, "John 4 names places");
            assert!(m.caption.text().contains(&format!("{n} places named in this chapter")), "{}", m.caption.text());
            assert!(m.list.is_visible());
            draw_both(&m);
            // a row centres its place and opens its card
            let row = m.list.row_at_index(0).unwrap().downcast::<adw::ActionRow>().unwrap();
            row.emit_by_name::<()>("activated", &[]);
            for _ in 0..10 {
                pump();
            }
            let pop = descendants(m.area.upcast_ref()).into_iter().find_map(|w| w.downcast::<gtk::Popover>().ok()).expect("the place's card");
            assert!(has_text(pop.upcast_ref(), "Named in"));
            let verse = descendants(pop.upcast_ref()).into_iter().filter_map(|w| w.downcast::<gtk::Button>().ok()).find(|b| b.label().is_some_and(|l| l.starts_with("4:"))).unwrap();
            verse.emit_clicked();
            assert!(opened.borrow().as_deref().is_some_and(|r| r.starts_with("John 4:")), "{:?}", opened.borrow());
            // the row's own button goes to the verse too
            let go = descendants(row.upcast_ref()).into_iter().filter_map(|w| w.downcast::<gtk::Button>().ok()).find(|b| b.label().is_some_and(|l| l.starts_with("v. "))).unwrap();
            go.emit_clicked();
            // zoom: in, out, and fit again
            let s = m.scale.get();
            m.zoom_by(0.5);
            assert!(m.scale.get() < s);
            m.zoom_by(1000.0);
            assert_eq!(m.scale.get(), 25.0, "never further out than the world");
            m.fit();
            // the same chapter again keeps the view; another verse marks its places
            m.zoom_by(0.5);
            let zoomed = m.scale.get();
            m.set_chapter("John", 4, 0);
            assert_eq!(m.scale.get(), zoomed);
            assert!(m.pins.borrow().iter().all(|p| !p.hot));
            win.close();
        });
    }

    #[test]
    fn a_book_shows_its_most_named_places_and_an_empty_chapter_says_so() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let m = MapView::new(&ctx);
            let win = crate::testutil::in_window(&m.root);
            m.set_book("Gen");
            assert!(m.caption.text().contains("places named most often in this book"));
            assert!(!m.list.is_visible(), "no list for a whole book");
            draw_both(&m);
            m.focus(0);
            for _ in 0..10 {
                pump();
            }
            let pop = descendants(m.area.upcast_ref()).into_iter().find_map(|w| w.downcast::<gtk::Popover>().ok()).unwrap();
            assert!(has_text(pop.upcast_ref(), "in this book"));
            // a chapter with no places
            m.set_chapter("Ps", 117, 0);
            assert!(m.caption.text().starts_with("No places are named in this chapter"));
            assert!(!m.order_icon.is_sensitive(), "nothing to put in order");
            assert!(!m.list.is_visible());
            draw_both(&m);
            m.focus(5);
            assert_eq!(hex(0x3d5a7a), (0x3d as f64 / 255.0, 0x5a as f64 / 255.0, 0x7a as f64 / 255.0));
            win.close();
        });
    }
}
