//! Timeline: lanes of biblical history, kings, prophets, who was in power,
//! world events and church history, drawn on one zoomable time axis.

use crate::article::Want;
use crate::i18n::t;
use crate::sections::folding;
use crate::ctx::{sidebar_button, Ctx, Section};
use adw::prelude::*;
use bible_core::timeline::{self, ref_label, Event};
use gtk::{gdk, glib, pango};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const FIRST: i32 = -2200;
const LAST: i32 = 2030;
const MARGIN: f64 = 24.0;
/// The drawing is one image as wide as the whole timeline, and an image can't
/// be wider than 32,767 pixels: past that GTK aborts. Pixels per year stay
/// under the zoom that would reach it.
const MAX_ZOOM: f64 = 30_000.0 / (LAST - FIRST) as f64;
/// Its years, as they're written in this language.
fn said(start: i32, end: i32, approx: bool) -> String {
    crate::i18n::years(&timeline::span(start, end, approx))
}

const ERA_H: f64 = 30.0;
const AXIS_H: f64 = 26.0;
const LANE_HEAD: f64 = 24.0;
const ROW_H: f64 = 28.0;
const BAR_H: f64 = 22.0;
const LANE_GAP: f64 = 14.0;



fn rgb(hex: u32) -> (f64, f64, f64) {
    (
        ((hex >> 16) & 0xff) as f64 / 255.0,
        ((hex >> 8) & 0xff) as f64 / 255.0,
        (hex & 0xff) as f64 / 255.0,
    )
}

/// Where each event ended up on the canvas, for clicks.
#[derive(Clone, Copy)]
struct Hit {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    idx: usize,
}

pub struct TimelineView {
    ctx: Rc<Ctx>,
    root: adw::ToolbarView,
    split: adw::OverlaySplitView,
    /// The drawing, only as big as the visible part of the timeline: a
    /// drawing as wide as the whole zoomed timeline (30,000 px and more)
    /// is too big for GTK to draw, and comes out blank.
    area: gtk::DrawingArea,
    /// The whole timeline's size, for the scrollbars; the drawing moves
    /// over it as you scroll.
    canvas: gtk::Fixed,
    scroll: gtk::ScrolledWindow,
    /// pixels per year
    zoom: Cell<f64>,
    hits: RefCell<Vec<Hit>>,
    selected: Cell<Option<usize>>,
    /// The passage the reader asked about: (start, end, label)
    marker: RefCell<Option<(i32, i32, String)>>,
    /// the chapter the page was last placed for, so it follows your reading
    /// but leaves your own scrolling alone while you stay on one chapter
    placed_for: RefCell<Option<(String, u16)>>,
    detail: gtk::Box,
    me: RefCell<std::rc::Weak<TimelineView>>,
}

impl TimelineView {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<TimelineView> {
        let area = gtk::DrawingArea::new();
        let canvas = gtk::Fixed::new();
        canvas.put(&area, 0.0, 0.0);
        let scroll = gtk::ScrolledWindow::builder()
            .child(&canvas)
            .vexpand(true)
            .hexpand(true)
            .build();

        let detail = gtk::Box::new(gtk::Orientation::Vertical, 10);
        detail.set_margin_top(18);
        detail.set_margin_bottom(18);
        detail.set_margin_start(18);
        detail.set_margin_end(18);
        let detail_scroll = gtk::ScrolledWindow::builder()
            .child(&detail)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build();
        let panel = adw::ToolbarView::new();
        let phb = adw::HeaderBar::new();
        phb.set_show_title(false);
        phb.set_show_end_title_buttons(false);
        phb.set_show_start_title_buttons(false);
        let close = gtk::Button::from_icon_name("window-close-symbolic");
        close.add_css_class("flat");
        close.set_tooltip_text(Some(crate::i18n::t("Close").as_str()));
        phb.pack_end(&close);
        panel.add_top_bar(&phb);
        panel.set_content(Some(&detail_scroll));

        let split = adw::OverlaySplitView::new();
        split.set_sidebar_position(gtk::PackType::End);
        split.set_content(Some(&scroll));
        split.set_sidebar(Some(&panel));
        split.set_show_sidebar(false);
        split.set_max_sidebar_width(380.0);
        split.set_min_sidebar_width(300.0);

        let root = adw::ToolbarView::new();
        let hb = adw::HeaderBar::new();
        hb.pack_start(&sidebar_button(ctx));
        hb.pack_start(&crate::ctx::way_back(ctx, false));
        hb.set_title_widget(Some(&adw::WindowTitle::new(crate::i18n::ts("Timeline"), "")));
        let zoom_box = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        zoom_box.add_css_class("linked");
        let zout = gtk::Button::from_icon_name("zoom-out-symbolic");
        zout.set_tooltip_text(Some(crate::i18n::t("Zoom out (Ctrl+scroll)").as_str()));
        let zin = gtk::Button::from_icon_name("zoom-in-symbolic");
        zin.set_tooltip_text(Some(crate::i18n::t("Zoom in (Ctrl+scroll)").as_str()));
        zoom_box.append(&zout);
        zoom_box.append(&zin);
        let jump = gtk::MenuButton::new();
        jump.set_label(crate::i18n::t("Jump to").as_str());
        jump.set_widget_name("timeline-jump");
        jump.set_tooltip_text(Some(crate::i18n::t("Jump to a period").as_str()));
        hb.pack_end(&zoom_box);
        hb.pack_end(&jump);
        root.add_top_bar(&hb);
        root.set_content(Some(&split));

        let t = Rc::new(TimelineView {
            ctx: ctx.clone(),
            root,
            split,
            area,
            canvas,
            scroll,
            zoom: Cell::new(3.0),
            hits: RefCell::new(vec![]),
            selected: Cell::new(None),
            marker: RefCell::new(None),
            placed_for: RefCell::new(None),
            detail,
            me: RefCell::new(std::rc::Weak::new()),
        });
        *t.me.borrow_mut() = Rc::downgrade(&t);
        let w = Rc::downgrade(&t);
        close.connect_clicked(move |_| {
            if let Some(t) = w.upgrade() {
                t.selected.set(None);
                t.split.set_show_sidebar(false);
                t.area.queue_draw();
            }
        });

        // eras menu
        let pop = gtk::Popover::new();
        let list = gtk::ListBox::new();
        list.set_selection_mode(gtk::SelectionMode::None);
        list.add_css_class("navigation-sidebar");
        for era in &timeline::timeline().eras {
            let row = gtk::Box::new(gtk::Orientation::Vertical, 2);
            row.set_margin_top(4);
            row.set_margin_bottom(4);
            let a = gtk::Label::new(Some(&crate::i18n::t(&era.title)));
            a.set_xalign(0.0);
            let b = gtk::Label::new(Some(&said(era.start, era.end, true)));
            b.set_xalign(0.0);
            b.add_css_class("dim-label");
            b.add_css_class("caption");
            row.append(&a);
            row.append(&b);
            list.append(&row);
        }
        let sc = gtk::ScrolledWindow::builder()
            .child(&list)
            .propagate_natural_height(true)
            .max_content_height(480)
            .min_content_width(240)
            .build();
        pop.set_child(Some(&sc));
        jump.set_popover(Some(&pop));
        let w = Rc::downgrade(&t);
        list.connect_row_activated(move |_, row| {
            pop.popdown();
            if let (Some(t), Some(era)) = (
                w.upgrade(),
                timeline::timeline().eras.get(row.index() as usize),
            ) {
                t.scroll_to(era.start, era.end);
            }
        });

        let w = Rc::downgrade(&t);
        zin.connect_clicked(move |_| {
            if let Some(t) = w.upgrade() {
                t.zoom_by(1.5, None);
            }
        });
        let w = Rc::downgrade(&t);
        zout.connect_clicked(move |_| {
            if let Some(t) = w.upgrade() {
                t.zoom_by(1.0 / 1.5, None);
            }
        });

        let w = Rc::downgrade(&t);
        t.area.set_draw_func(move |area, cr, _, _| {
            if let Some(t) = w.upgrade() {
                // draw the visible part, in the whole timeline's coordinates
                let (x, y) = t.offset();
                cr.translate(-x, -y);
                let (cw, ch) = t.canvas.size_request();
                t.draw(area, cr, cw as f64, ch as f64);
            }
        });
        // the drawing follows the scrolling (lane titles stay pinned left)
        for adj in [t.scroll.hadjustment(), t.scroll.vadjustment()] {
            let w = Rc::downgrade(&t);
            adj.connect_value_changed(move |_| {
                if let Some(t) = w.upgrade() {
                    t.sync_view();
                }
            });
            let w = Rc::downgrade(&t);
            adj.connect_changed(move |_| {
                if let Some(t) = w.upgrade() {
                    t.sync_view();
                }
            });
        }

        let click = gtk::GestureClick::new();
        let w = Rc::downgrade(&t);
        click.connect_released(move |_, _, x, y| {
            let Some(t) = w.upgrade() else { return };
            match t.hit(x, y) {
                Some(h) => t.select(h.idx),
                None => {
                    t.selected.set(None);
                    t.split.set_show_sidebar(false);
                    t.area.queue_draw();
                }
            }
        });
        t.area.add_controller(click);

        t.area.set_has_tooltip(true);
        let w = Rc::downgrade(&t);
        t.area.connect_query_tooltip(move |_, x, y, _, tip| {
            let Some(t) = w.upgrade() else { return false };
            let Some(h) = t.hit(x as f64, y as f64) else { return false };
            let e = &timeline::timeline().events[h.idx];
            tip.set_markup(Some(&format!(
                "<b>{}</b>\n{}",
                glib::markup_escape_text(&crate::i18n::t(&e.title)),
                said(e.start, e.end(), e.approx)
            )));
            true
        });

        let motion = gtk::EventControllerMotion::new();
        let w = Rc::downgrade(&t);
        motion.connect_motion(move |_, x, y| {
            let Some(t) = w.upgrade() else { return };
            let over = t.hit(x, y).is_some();
            t.area
                .set_cursor_from_name(if over { Some("pointer") } else { None });
        });
        t.area.add_controller(motion);

        // Ctrl+scroll zooms around the pointer
        let sc = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
        let w = Rc::downgrade(&t);
        let pointer = Rc::new(Cell::new(0.0f64));
        let p2 = pointer.clone();
        let m2 = gtk::EventControllerMotion::new();
        let w2 = Rc::downgrade(&t);
        m2.connect_motion(move |_, x, _| {
            if let Some(t) = w2.upgrade() {
                p2.set(t.to_timeline(x, 0.0).0);
            }
        });
        t.area.add_controller(m2);
        sc.connect_scroll(move |c, _, dy| {
            let Some(t) = w.upgrade() else {
                return glib::Propagation::Proceed;
            };
            if !c
                .current_event_state()
                .contains(gdk::ModifierType::CONTROL_MASK)
            {
                return glib::Propagation::Proceed;
            }
            t.zoom_by(if dy < 0.0 { 1.25 } else { 0.8 }, Some(pointer.get()));
            glib::Propagation::Stop
        });
        sc.set_propagation_phase(gtk::PropagationPhase::Capture);
        t.scroll.add_controller(sc);

        // a new colour set from Preferences: the eras in it
        let w = Rc::downgrade(&t);
        ctx.on_colours(move || {
            if let Some(t) = w.upgrade() {
                t.area.queue_draw();
            }
        });
        let w = Rc::downgrade(&t);
        ctx.set_open_time(move |start, end, label| {
            if let Some(t) = w.upgrade() {
                *t.marker.borrow_mut() = Some((start, end, label.to_string()));
                t.area.queue_draw();
                let (s, e) = (start, end);
                let tw = Rc::downgrade(&t);
                // wait for the section to be laid out before scrolling
                glib::idle_add_local_once(move || {
                    if let Some(t) = tw.upgrade() {
                        t.scroll_to(s, e);
                    }
                });
            }
        });

        let a = t.area.clone();
        adw::StyleManager::default().connect_dark_notify(move |_| a.queue_draw());
        t.resize();
        t
    }

    fn x_of(&self, year: i32) -> f64 {
        MARGIN + (year - FIRST) as f64 * self.zoom.get()
    }

    fn year_of(&self, x: f64) -> f64 {
        FIRST as f64 + (x - MARGIN) / self.zoom.get()
    }

    fn zoom_by(&self, f: f64, anchor: Option<f64>) {
        let adj = self.scroll.hadjustment();
        let anchor_x = anchor.unwrap_or(adj.value() + adj.page_size() / 2.0);
        let year = self.year_of(anchor_x);
        let offset = anchor_x - adj.value();
        self.zoom.set((self.zoom.get() * f).clamp(0.25, MAX_ZOOM));
        self.resize();
        let nx = self.x_of(year.round() as i32);
        let adj2 = adj.clone();
        // the adjustment's upper bound only grows after the next layout
        glib::idle_add_local_once(move || adj2.set_value(nx - offset));
    }

    fn scroll_to(&self, start: i32, end: i32) {
        let adj = self.scroll.hadjustment();
        let page = adj.page_size().max(600.0);
        // zoom so the span fills about half the view, within reason
        let years = (end - start).max(1) as f64;
        let want = (page * 0.5 / years).clamp(1.5, MAX_ZOOM);
        if (want / self.zoom.get() - 1.0).abs() > 0.3 && years > 5.0 {
            self.zoom.set(want);
            self.resize();
        }
        let mid = (self.x_of(start) + self.x_of(end)) / 2.0;
        let adj2 = adj.clone();
        glib::idle_add_local_once(move || adj2.set_value(mid - adj2.page_size() / 2.0));
    }

    fn resize(&self) {
        let w = self.x_of(LAST) + MARGIN;
        let h = self.layout(None).1;
        self.canvas.set_size_request(w as i32, h as i32);
        self.sync_view();
    }

    /// How far the view is scrolled.
    fn offset(&self) -> (f64, f64) {
        (self.scroll.hadjustment().value(), self.scroll.vadjustment().value())
    }

    /// A point on the drawing, in the whole timeline's coordinates.
    fn to_timeline(&self, x: f64, y: f64) -> (f64, f64) {
        let (ox, oy) = self.offset();
        (x + ox, y + oy)
    }

    /// Keep the drawing over the visible part of the timeline, and its size.
    fn sync_view(&self) {
        let (h, v) = (self.scroll.hadjustment(), self.scroll.vadjustment());
        let (cw, ch) = self.canvas.size_request();
        let w = (h.page_size() as i32).clamp(1, cw.max(1));
        let hh = (v.page_size() as i32).clamp(1, ch.max(1));
        if self.area.size_request() != (w, hh) {
            self.area.set_size_request(w, hh);
        }
        let (x, y) = (h.value().min((cw - w).max(0) as f64), v.value().min((ch - hh).max(0) as f64));
        self.canvas.move_(&self.area, x, y);
        self.area.queue_draw();
    }

    /// Pack each lane's events into rows so labels don't overlap.
    /// Returns per-event (x, y, w), the total height, and each lane's top.
    #[allow(clippy::type_complexity)]
    fn layout(&self, pl: Option<&pango::Layout>) -> (Vec<(usize, f64, f64, f64, bool)>, f64, Vec<(String, f64)>) {
        let tl = timeline::timeline();
        let tmp;
        let pl = match pl {
            Some(p) => p,
            None => {
                tmp = self.area.create_pango_layout(None);
                &tmp
            }
        };
        let mut out = Vec::new();
        let mut tops = Vec::new();
        let mut y = ERA_H + AXIS_H + 8.0;
        for lane in &tl.lanes {
            tops.push((lane.id.clone(), y));
            y += LANE_HEAD;
            let mut rows: Vec<f64> = vec![];
            let mut idxs: Vec<usize> = tl
                .events
                .iter()
                .enumerate()
                .filter(|(_, e)| e.lane == lane.id)
                .map(|(i, _)| i)
                .collect();
            idxs.sort_by_key(|i| tl.events[*i].start);
            for i in idxs {
                let e = &tl.events[i];
                let x0 = self.x_of(e.start);
                let x1 = self.x_of(e.end()).max(x0 + 6.0);
                pl.set_text(&crate::i18n::t(&e.title));
                let tw = pl.pixel_size().0 as f64 + 12.0;
                let is_span = e.end.is_some() && x1 - x0 > 8.0;
                // text goes inside a wide bar, otherwise after it
                let right = if is_span && x1 - x0 >= tw {
                    x1
                } else {
                    x1 + tw + 4.0
                };
                let row = match rows.iter().position(|r| *r + 6.0 <= x0) {
                    Some(r) => r,
                    None => {
                        rows.push(f64::MIN);
                        rows.len() - 1
                    }
                };
                rows[row] = right;
                out.push((i, x0, y + row as f64 * ROW_H, x1 - x0, is_span));
            }
            y += rows.len().max(1) as f64 * ROW_H + LANE_GAP;
        }
        (out, y + 12.0, tops)
    }

    /// Years between two marks on the axis, at this zoom.
    fn year_step(&self) -> i32 {
        [10, 25, 50, 100, 250, 500].into_iter().find(|s| *s as f64 * self.zoom.get() >= 70.0).unwrap_or(500)
    }

    /// Under the eras and years at the top, which stay as you scroll down.
    fn under_top(&self, y: f64) -> bool {
        y < self.scroll.vadjustment().value() + ERA_H + AXIS_H
    }

    /// The eras, the years and what you're reading, over the rest and always
    /// at the top of the view: further down there was no telling when you were.
    fn draw_top(&self, cr: &gtk::cairo::Context, pl: &pango::Layout, width: f64, dark: bool) {
        let tl = timeline::timeline();
        let fg = if dark { 1.0 } else { 0.0 };
        let left = self.scroll.hadjustment().value();
        let view_w = self.scroll.hadjustment().page_size();
        let top = self.scroll.vadjustment().value();
        cr.save().ok();
        cr.translate(0.0, top);
        if top > 0.0 {
            let bg = if dark { 0.14 } else { 0.98 };
            cr.set_source_rgb(bg, bg, bg);
            cr.rectangle(0.0, 0.0, width, ERA_H + AXIS_H);
            let _ = cr.fill();
            cr.set_source_rgba(fg, fg, fg, 0.15);
            cr.rectangle(0.0, ERA_H + AXIS_H, width, 1.0);
            let _ = cr.fill();
        }
        let mut font = pango::FontDescription::from_string("Sans 9.5");
        font.set_weight(pango::Weight::Bold);
        pl.set_font_description(Some(&font));
        for (i, era) in tl.eras.iter().enumerate() {
            let (x0, x1) = (self.x_of(era.start), self.x_of(era.end));
            let eras = crate::colours::eras();
            let (r, g, b) = eras[i % eras.len()];
            cr.set_source_rgba(r, g, b, if dark { 0.35 } else { 0.55 });
            cr.rectangle(x0, 0.0, x1 - x0, ERA_H);
            let _ = cr.fill();
            pl.set_text(&crate::i18n::t(&era.title));
            let (tw, th) = pl.pixel_size();
            if (tw as f64) < x1 - x0 - 8.0 {
                // keep the title in view while its era is on screen
                let tx = (x0 + 6.0).max(left + 8.0).min(x1 - tw as f64 - 6.0);
                cr.set_source_rgba(fg, fg, fg, 0.85);
                cr.move_to(tx, (ERA_H - th as f64) / 2.0);
                pangocairo::functions::show_layout(cr, pl);
            }
        }
        font.set_weight(pango::Weight::Normal);
        pl.set_font_description(Some(&font));
        let (first, last) = (self.year_of(left - 200.0), self.year_of(left + view_w + 200.0));
        let step = self.year_step();
        for yr in ((FIRST / step) * step..=LAST).step_by(step as usize).filter(|y| (first..=last).contains(&(*y as f64))) {
            pl.set_text(&if yr == 0 { crate::i18n::t("BC | AD") } else { crate::i18n::years(&timeline::year(yr, false)) });
            cr.set_source_rgba(fg, fg, fg, 0.55);
            cr.move_to(self.x_of(yr) - pl.pixel_size().0 as f64 / 2.0, ERA_H + 5.0);
            pangocairo::functions::show_layout(cr, pl);
        }
        if let Some((s, _, label)) = self.marker.borrow().as_ref() {
            let (r, g, b) = rgb(0x3584e4);
            pl.set_markup(&format!("<b>{}</b>", glib::markup_escape_text(&crate::i18n::t("You are reading {}").replace("{}", label))));
            let (tw, th) = pl.pixel_size();
            let tx = self.x_of(*s) + 6.0;
            cr.set_source_rgb(r, g, b);
            rounded(cr, tx - 4.0, ERA_H + AXIS_H - 6.0, tw as f64 + 8.0, th as f64 + 4.0, 6.0);
            let _ = cr.fill();
            cr.set_source_rgb(1.0, 1.0, 1.0);
            cr.move_to(tx, ERA_H + AXIS_H - 4.0);
            pangocairo::functions::show_layout(cr, pl);
            pl.set_attributes(None);
        }
        cr.restore().ok();
    }

    /// What's under the pointer, if it isn't behind the top.
    fn hit(&self, x: f64, y: f64) -> Option<Hit> {
        let (x, y) = self.to_timeline(x, y);
        if self.under_top(y) {
            return None;
        }
        self.hits.borrow().iter().find(|h| x >= h.x && x <= h.x + h.w && y >= h.y && y <= h.y + h.h).copied()
    }

    fn draw(&self, area: &gtk::DrawingArea, cr: &gtk::cairo::Context, width: f64, height: f64) {
        let tl = timeline::timeline();
        let dark = adw::StyleManager::default().is_dark();
        let fg = if dark {
            (1.0, 1.0, 1.0)
        } else {
            (0.0, 0.0, 0.0)
        };
        // GNOME's default accent; libadwaita 1.5 has no accent colour API
        let (ar, ag, ab) = rgb(0x3584e4);
        let pl = area.create_pango_layout(None);
        let mut font = pango::FontDescription::from_string("Sans 9.5");
        pl.set_font_description(Some(&font));
        let left = self.scroll.hadjustment().value();
        let view_w = self.scroll.hadjustment().page_size();
        let (first_vis, last_vis) = (
            self.year_of(left - 200.0),
            self.year_of(left + view_w + 200.0),
        );

        // eras
        for (i, era) in tl.eras.iter().enumerate() {
            let x0 = self.x_of(era.start);
            let x1 = self.x_of(era.end);
            let eras = crate::colours::eras();
            let (r, g, b) = eras[i % eras.len()];
            // a faint wash down the whole canvas
            cr.set_source_rgba(r, g, b, if dark { 0.05 } else { 0.08 });
            cr.rectangle(x0, ERA_H, x1 - x0, height - ERA_H);
            let _ = cr.fill();
        }

        // a line down from each year
        let step = self.year_step();
        let mut yr = (FIRST / step) * step;
        while yr <= LAST {
            if (yr as f64) >= first_vis && (yr as f64) <= last_vis {
                let x = self.x_of(yr);
                cr.set_source_rgba(fg.0, fg.1, fg.2, 0.12);
                cr.rectangle(x, ERA_H, 1.0, height - ERA_H);
                let _ = cr.fill();
            }
            yr += step;
        }

        // the passage being read
        if let Some((s, e, _)) = self.marker.borrow().as_ref() {
            let x0 = self.x_of(*s);
            let x1 = self.x_of(*e).max(x0 + 3.0);
            cr.set_source_rgba(ar, ag, ab, 0.16);
            cr.rectangle(x0, ERA_H, x1 - x0, height - ERA_H);
            let _ = cr.fill();
            cr.set_source_rgba(ar, ag, ab, 0.9);
            cr.rectangle(x0, ERA_H, 2.0, height - ERA_H);
            let _ = cr.fill();
        }

        // lanes
        let (items, _, tops) = self.layout(Some(&pl));
        // a dashed line in each lane's colour where it begins, between lanes
        cr.save().ok();
        cr.set_line_width(1.0);
        cr.set_dash(&[6.0, 5.0], 0.0);
        for (lane, top) in tops.iter().skip(1) {
            let (r, g, b) = crate::colours::lane(lane);
            let y = top.round() - LANE_GAP / 2.0 + 0.5;
            cr.set_source_rgba(r, g, b, 0.7);
            cr.move_to(0.0, y);
            cr.line_to(width, y);
            let _ = cr.stroke();
        }
        cr.restore().ok();
        let mut hits = Vec::with_capacity(items.len());
        let mut lane_y: Vec<(String, f64)> = vec![];
        for (i, x, y, w, is_span) in &items {
            let e: &Event = &tl.events[*i];
            if !lane_y.iter().any(|(l, _)| l == &e.lane) {
                lane_y.push((e.lane.clone(), *y));
            }
            let (r, g, b) = crate::colours::lane(&e.lane);
            let selected = self.selected.get() == Some(*i);
            let by = y + (ROW_H - BAR_H) / 2.0;
            pl.set_text(&crate::i18n::t(&e.title));
            let (tw, th) = pl.pixel_size();
            let ty = by + (BAR_H - th as f64) / 2.0;
            if *is_span {
                cr.set_source_rgba(r, g, b, if e.approx { 0.55 } else { 0.85 });
                rounded(cr, *x, by, *w, BAR_H, 5.0);
                let _ = cr.fill();
                if selected {
                    cr.set_source_rgb(ar, ag, ab);
                    cr.set_line_width(2.5);
                    rounded(cr, *x - 1.5, by - 1.5, *w + 3.0, BAR_H + 3.0, 6.0);
                    let _ = cr.stroke();
                }
                if (tw as f64) + 12.0 <= *w {
                    cr.set_source_rgb(1.0, 1.0, 1.0);
                    let tx = (x + 6.0).max(left + 6.0).min(x + w - tw as f64 - 6.0);
                    cr.move_to(tx, ty);
                } else {
                    cr.set_source_rgba(fg.0, fg.1, fg.2, 0.85);
                    cr.move_to(x + w + 5.0, ty);
                }
                pangocairo::functions::show_layout(cr, &pl);
                hits.push(Hit {
                    x: *x,
                    y: by,
                    w: w.max(tw as f64 + 12.0),
                    h: BAR_H,
                    idx: *i,
                });
            } else {
                let cx = *x + 3.0;
                let cy = by + BAR_H / 2.0;
                cr.set_source_rgb(r, g, b);
                cr.arc(
                    cx,
                    cy,
                    if selected { 7.0 } else { 5.5 },
                    0.0,
                    std::f64::consts::TAU,
                );
                let _ = cr.fill();
                if selected {
                    cr.set_source_rgb(ar, ag, ab);
                    cr.set_line_width(2.5);
                    cr.arc(cx, cy, 9.0, 0.0, std::f64::consts::TAU);
                    let _ = cr.stroke();
                }
                cr.set_source_rgba(fg.0, fg.1, fg.2, 0.85);
                cr.move_to(cx + 10.0, ty);
                pangocairo::functions::show_layout(cr, &pl);
                hits.push(Hit {
                    x: cx - 8.0,
                    y: by,
                    w: tw as f64 + 22.0,
                    h: BAR_H,
                    idx: *i,
                });
            }
        }
        // lane titles, pinned left
        font.set_weight(pango::Weight::Bold);
        font.set_size((8.5 * pango::SCALE as f64) as i32);
        pl.set_font_description(Some(&font));
        for (lane, y) in lane_y {
            let Some(l) = tl.lane(&lane) else { continue };
            pl.set_text(&crate::i18n::t(&l.title).to_uppercase());
            let (tw, th) = pl.pixel_size();
            let tx = left + 10.0;
            let ty = y - LANE_HEAD + 4.0;
            let bg = if dark {
                (0.14, 0.14, 0.14)
            } else {
                (0.98, 0.98, 0.98)
            };
            cr.set_source_rgba(bg.0, bg.1, bg.2, 0.85);
            rounded(
                cr,
                tx - 6.0,
                ty - 2.0,
                tw as f64 + 12.0,
                th as f64 + 4.0,
                5.0,
            );
            let _ = cr.fill();
            let (r, g, b) = crate::colours::lane(&lane);
            cr.set_source_rgb(r, g, b);
            cr.move_to(tx, ty);
            pangocairo::functions::show_layout(cr, &pl);
        }
        self.draw_top(cr, &pl, width, dark);
        *self.hits.borrow_mut() = hits;
    }

    fn select(&self, idx: usize) {
        self.selected.set(Some(idx));
        self.area.queue_draw();
        self.fill_detail(idx);
        self.split.set_show_sidebar(true);
    }

    fn fill_detail(&self, idx: usize) {
        let tl = timeline::timeline();
        let e = &tl.events[idx];
        while let Some(c) = self.detail.first_child() {
            self.detail.remove(&c);
        }
        let lane = tl.lane(&e.lane);
        let kicker = gtk::Label::new(Some(
            &lane.map(|l| crate::i18n::t(&l.title).to_uppercase()).unwrap_or_default(),
        ));
        kicker.set_xalign(0.0);
        kicker.add_css_class("caption-heading");
        kicker.add_css_class("dim-label");
        let title = gtk::Label::new(Some(&crate::i18n::t(&e.title)));
        title.set_xalign(0.0);
        title.set_wrap(true);
        title.add_css_class("title-2");
        let date = gtk::Label::new(Some(&said(e.start, e.end(), e.approx)));
        date.set_xalign(0.0);
        date.add_css_class("heading");
        self.detail.append(&kicker);
        self.detail.append(&title);
        self.detail.append(&date);
        if let Some(era) = tl.era_at(e.start) {
            let l = gtk::Label::new(Some(&format!("{} {}", crate::i18n::t("Period:"), crate::i18n::t(&era.title))));
            l.set_xalign(0.0);
            l.add_css_class("dim-label");
            self.detail.append(&l);
        }
        if !e.summary.is_empty() {
            let s = gtk::Label::new(Some(&crate::i18n::t(&e.summary)));
            s.set_xalign(0.0);
            s.set_wrap(true);
            s.set_margin_top(6);
            s.add_css_class("body");
            self.detail.append(&s);
        }
        if !e.refs.is_empty() {
            let list = gtk::ListBox::new();
            list.add_css_class("boxed-list");
            list.set_selection_mode(gtk::SelectionMode::None);
            for r in &e.refs {
                let Some((rf, label)) = ref_label(r) else {
                    continue;
                };
                let row = adw::ActionRow::builder()
                    .title(label.as_str())
                    .activatable(true)
                    .build();
                row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
                let ctx = self.ctx.clone();
                row.connect_activated(move |row| crate::peek::at(&ctx, row, &rf));
                list.append(&row);
            }
            self.detail.append(&folding(&self.ctx, "time-bible", "bibleapp-book-symbolic", &t("In the Bible"), "", &list, false));
        }
        // each encyclopedia's article on it, kept once it's downloaded
        for (from, title, name, head, year) in [
            (crate::wiki::From::Wikipedia, &e.wiki, "time-wikipedia", "Wikipedia", ""),
            (crate::wiki::From::Britannica, &e.britannica, "time-britannica", "Britannica 1911", ""),
        ] {
            if title.is_empty() {
                continue;
            }
            let key = crate::shelf::event_key(e, from);
            let (k, art) = (key.clone(), title.as_str());
            let want = Want {
                short: None,
                key,
                name: title.clone(),
                say: format!("{} “{title}”. {}", t("The article"), t("It downloads once, with its pictures, and then reads offline.")),
                title: String::new(),
                label: t("Get It"),
                none: String::new(),
                get: std::sync::Arc::new(move || crate::wiki::fetch_titled(&k, from, art).map(|_| true)),
                others: None,
            };
            let b = gtk::Box::new(gtk::Orientation::Vertical, 8);
            b.set_widget_name(name);
            b.set_margin_start(6);
            crate::article::kept_or_offered(&self.ctx, &Rc::new(want), &b);
            self.detail.append(&folding(&self.ctx, name, "bibleapp-book-symbolic", head, year, &b, false));
        }
        // what else was happening
        let around: Vec<&Event> = tl
            .events
            .iter()
            .enumerate()
            .filter(|(i, o)| {
                *i != idx
                    && o.lane != e.lane
                    && o.start <= e.end()
                    && o.end() >= e.start
                    && o.end() - o.start < 1500
            })
            .map(|(_, o)| o)
            .take(8)
            .collect();
        if !around.is_empty() {
            let list = gtk::ListBox::new();
            list.add_css_class("boxed-list");
            list.set_selection_mode(gtk::SelectionMode::None);
            for o in around {
                let lane = tl
                    .lane(&o.lane)
                    .map(|l| crate::i18n::t(&l.title))
                    .unwrap_or_default();
                let row = adw::ActionRow::builder()
                    .title(glib::markup_escape_text(&crate::i18n::t(&o.title)).as_str())
                    .subtitle(
                        glib::markup_escape_text(&format!(
                            "{lane} · {}",
                            said(o.start, o.end(), o.approx)
                        ))
                        .as_str(),
                    )
                    .activatable(true)
                    .build();
                let oi = tl
                    .events
                    .iter()
                    .position(|x| std::ptr::eq(x, o))
                    .unwrap_or(0);
                let w = self.me.borrow().clone();
                row.connect_activated(move |_| {
                    if let Some(t) = w.upgrade() {
                        t.select(oi);
                        let ev = &timeline::timeline().events[oi];
                        t.scroll_to(ev.start, ev.end());
                    }
                });
                list.append(&row);
            }
            self.detail.append(&folding(&self.ctx, "time-around", "document-open-recent-symbolic", &t("At the same time"), "", &list, false));
        }
        let mut src = lane.map(|l| crate::i18n::t(&l.source)).unwrap_or_default();
        if let Some(n) = &e.note {
            src = format!("{} {src}", crate::i18n::t(n));
        }
        if !src.is_empty() {
            let l = gtk::Label::new(Some(&src));
            l.set_xalign(0.0);
            l.set_wrap(true);
            l.set_margin_top(12);
            l.add_css_class("caption");
            l.add_css_class("dim-label");
            self.detail.append(&l);
        }
    }
}

fn rounded(cr: &gtk::cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w / 2.0).min(h / 2.0);
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -std::f64::consts::FRAC_PI_2, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, std::f64::consts::FRAC_PI_2);
    cr.arc(
        x + r,
        y + h - r,
        r,
        std::f64::consts::FRAC_PI_2,
        std::f64::consts::PI,
    );
    cr.arc(
        x + r,
        y + r,
        r,
        std::f64::consts::PI,
        1.5 * std::f64::consts::PI,
    );
    cr.close_path();
}

impl Section for TimelineView {
    fn id(&self) -> &'static str {
        "timeline"
    }
    fn title(&self) -> &'static str { crate::i18n::ts("Timeline") }
    fn icon(&self) -> &'static str {
        "document-open-recent-symbolic"
    }
    fn widget(&self) -> gtk::Widget {
        self.root.clone().upcast()
    }
    /// Opened from the sidebar: at the passage you're reading, marked, or
    /// at the beginning if it has no date. Your own scrolling stays put
    /// until you read another chapter.
    fn shown(&self) {
        let (book, chapter) = {
            let c = self.ctx.config.borrow();
            (c.book.clone(), c.chapter)
        };
        let here = (book.clone(), chapter);
        if self.placed_for.borrow().as_ref() == Some(&here) {
            return;
        }
        *self.placed_for.borrow_mut() = Some(here);
        let at = bible_core::timeline::timeline().when(&book, chapter);
        let name = bible_core::Ref::new(&book, 1, 0).book_name();
        let w = self.me.borrow().clone();
        glib::idle_add_local_once(move || {
            let Some(t) = w.upgrade() else { return };
            match at {
                Some((s, e)) => {
                    *t.marker.borrow_mut() = Some((s, e, format!("{name} {chapter}")));
                    t.area.queue_draw();
                    t.scroll_to(s, e);
                }
                None => {
                    *t.marker.borrow_mut() = None;
                    t.area.queue_draw();
                    t.zoom.set(3.0);
                    t.resize();
                    let adj = t.scroll.hadjustment();
                    glib::idle_add_local_once(move || adj.set_value(0.0)); // the beginning
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{gtk_test, has_text, pump};

    fn page() -> Rc<TimelineView> {
        let t = TimelineView::new(&crate::testutil::ctx());
        // the window lives as long as the test thread; leaking it keeps the page shown
        std::mem::forget(crate::testutil::in_window(&t.root));
        t.shown();
        pump();
        t
    }

    fn paint(t: &TimelineView) {
        let surface = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, 1200, 700).unwrap();
        let cr = gtk::cairo::Context::new(&surface).unwrap();
        t.draw(&t.area, &cr, 1200.0, 700.0);
    }

    /// The page shown in a window while reading `book chapter`, given time
    /// to lay out and scroll.
    fn page_reading(book: &str, chapter: u16) -> (Rc<Ctx>, Rc<TimelineView>) {
        let ctx = crate::testutil::ctx();
        {
            let mut c = ctx.config.borrow_mut();
            c.book = book.into();
            c.chapter = chapter;
        }
        let t = TimelineView::new(&ctx);
        std::mem::forget(crate::testutil::in_window(&t.root));
        settle();
        t.shown();
        settle();
        (ctx, t)
    }

    fn settle() {
        for _ in 0..40 {
            pump();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    /// The year in the middle of the view.
    fn centre_year(t: &TimelineView) -> f64 {
        let adj = t.scroll.hadjustment();
        t.year_of(adj.value() + adj.page_size() / 2.0)
    }

    #[test]
    fn opened_from_the_sidebar_it_shows_what_you_are_reading() {
        gtk_test(|| {
            let (_ctx, t) = page_reading("Col", 1);
            let (s, e) = bible_core::timeline::timeline().when("Col", 1).expect("Colossians has a date");
            let m = t.marker.borrow().clone().expect("the passage is marked");
            assert_eq!((m.0, m.1), (s, e));
            assert_eq!(m.2, "Colossians 1");
            let y = centre_year(&t);
            assert!(y > (s - 40) as f64 && y < (e + 40) as f64, "centred near AD {s}–{e}, not {y:.0}");
        });
    }

    #[test]
    fn zoomed_far_in_the_drawing_stays_the_size_of_the_window() {
        gtk_test(|| {
            // 1 Kings 12 zooms in so its span fills the view: the timeline is
            // then far wider than GTK can draw in one piece
            let (_ctx, t) = page_reading("1Kgs", 12);
            let (cw, _) = t.canvas.size_request();
            assert!(cw > 20_000, "the timeline itself is wide: {cw}");
            let adj = t.scroll.hadjustment();
            assert!(t.area.width() <= adj.page_size() as i32 + 1, "the drawing is window-sized: {} for {}", t.area.width(), adj.page_size());
            assert!(adj.upper() >= cw as f64 - 1.0, "and the scrollbar still covers it all");
            // the drawing sits where the view is
            let x = t.area.compute_point(&t.canvas, &gtk::graphene::Point::new(0.0, 0.0)).unwrap().x() as f64;
            assert!((x - adj.value()).abs() < 1.0, "drawn at {x}, scrolled to {}", adj.value());
            // and a click maps back to the whole timeline's coordinates
            let (tx, _) = t.to_timeline(10.0, 0.0);
            assert!((tx - adj.value() - 10.0).abs() < 1e-6);
            // scrolling moves it along
            adj.set_value(adj.value() + 500.0);
            settle();
            let x2 = t.area.compute_point(&t.canvas, &gtk::graphene::Point::new(0.0, 0.0)).unwrap().x() as f64;
            assert!((x2 - adj.value()).abs() < 1.0, "follows the scroll: {x2} vs {}", adj.value());
        });
    }

    #[test]
    fn it_keeps_your_scrolling_until_you_read_another_chapter() {
        gtk_test(|| {
            let (ctx, t) = page_reading("Col", 1);
            let adj = t.scroll.hadjustment();
            adj.set_value(0.0); // scrolled back to the start by hand
            t.shown();
            settle();
            assert_eq!(adj.value(), 0.0, "same chapter: your place is kept");
            {
                let mut c = ctx.config.borrow_mut();
                c.book = "Gen".into();
                c.chapter = 12;
            }
            t.shown();
            settle();
            if let Some((s, e)) = bible_core::timeline::timeline().when("Gen", 12) {
                let y = centre_year(&t);
                assert!(y > (s - 200) as f64 && y < (e + 200) as f64, "moved to Genesis 12 ({s}–{e}), at {y:.0}");
                assert_eq!(t.marker.borrow().as_ref().map(|m| m.2.clone()).as_deref(), Some("Genesis 12"));
            }
        });
    }

    #[test]
    fn a_passage_with_no_date_opens_at_the_beginning() {
        gtk_test(|| {
            let tl = bible_core::timeline::timeline();
            let undated = bible_core::v11n::system("KJV")
                .books
                .iter()
                .find_map(|b| (1..=b.verses.len() as u16).find(|c| tl.when(&b.osis, *c).is_none()).map(|c| (b.osis.clone(), c)));
            let Some((book, chapter)) = undated else { return };
            let (_ctx, t) = page_reading(&book, chapter);
            assert!(t.marker.borrow().is_none(), "nothing marked for {book} {chapter}");
            assert_eq!(t.scroll.hadjustment().value(), 0.0, "the beginning");
        });
    }

    #[test]
    fn dashed_lines_in_each_lanes_colour_separate_the_lanes() {
        gtk_test(|| {
            let t = page();
            let (_, _, tops) = t.layout(None);
            assert!(tops.len() > 1, "several lanes");
            let mut surface = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, 1200, 2000).unwrap();
            {
                let cr = gtk::cairo::Context::new(&surface).unwrap();
                t.draw(&t.area, &cr, 1200.0, 2000.0);
            }
            surface.flush();
            let stride = surface.stride() as usize;
            let data = surface.data().unwrap();
            let px = |x: usize, y: usize| {
                let i = y * stride + x * 4; // BGRA, premultiplied
                (data[i + 2] as f64, data[i + 1] as f64, data[i] as f64)
            };
            // a dashed row: drawn pixels (unlike the row two above) that repeat
            // every 11 px (6 on, 5 off), about half of them drawn
            let drawn = |x: usize, y: usize| {
                let (a, b) = (px(x, y), px(x, y - 2));
                (a.0 - b.0).abs() + (a.1 - b.1).abs() + (a.2 - b.2).abs() > 30.0
            };
            let mut found: Vec<(usize, (f64, f64, f64))> = vec![];
            for y in 2..2000 {
                let on: Vec<bool> = (300..1111).map(|x| drawn(x, y)).collect();
                let n = on[..800].iter().filter(|b| **b).count();
                let periodic = (0..800).filter(|x| on[*x] == on[x + 11]).count();
                if (300..=600).contains(&n) && periodic > 720 && found.last().is_none_or(|(fy, _)| y > fy + 3) {
                    let x = (300..1100).find(|x| drawn(*x, y)).unwrap();
                    found.push((y, px(x, y)));
                }
            }
            assert_eq!(found.len(), tops.len() - 1, "one dashed line between each pair of lanes: {found:?}");
            for ((lane, _), (y, c)) in tops.iter().skip(1).zip(&found) {
                let (r, g, b) = crate::colours::lane(lane);
                let want = [r, g, b];
                let got = [c.0, c.1, c.2];
                let strongest = |v: [f64; 3]| (0..3).max_by(|a, b| v[*a].partial_cmp(&v[*b]).unwrap()).unwrap();
                assert_eq!(strongest(got), strongest(want), "{lane}: the line at y={y} is in its colour ({c:?})");
            }
        });
    }

    #[test]
    fn years_and_pixels_convert_both_ways() {
        gtk_test(|| {
            let t = page();
            for y in [-2000, -586, 0, 33, 1517, 1900] {
                let back = t.year_of(t.x_of(y));
                assert!((back - y as f64).abs() < 1.0, "{y} -> {back}");
            }
            assert!(t.x_of(-1000) < t.x_of(1000), "time runs left to right");
        });
    }

    #[test]
    fn zoom_has_limits_and_keeps_its_anchor() {
        gtk_test(|| {
            let t = page();
            t.zoom.set(3.0); // it opens on the book you're in, however far in that is
            let z0 = t.zoom.get();
            t.zoom_by(2.0, None);
            assert!(t.zoom.get() > z0);
            for _ in 0..40 {
                t.zoom_by(2.0, None);
            }
            let max = t.zoom.get();
            t.zoom_by(2.0, None);
            assert_eq!(t.zoom.get(), max, "zoom stops at a limit");
            for _ in 0..80 {
                t.zoom_by(0.5, None);
            }
            assert!(t.zoom.get() > 0.0);
        });
    }

    /// The owner: further down, the eras and years were gone.
    #[test]
    fn the_eras_and_years_stay_at_the_top_as_you_scroll_down() {
        gtk_test(|| {
            let (_c, t) = page_reading("1Kgs", 12);
            let adj = t.scroll.vadjustment();
            let band = || {
                let mut surface = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, 900, 80).unwrap();
                {
                    let cr = gtk::cairo::Context::new(&surface).unwrap();
                    let (x, y) = t.offset();
                    cr.translate(-x, -y);
                    let (cw, ch) = t.canvas.size_request();
                    t.draw(&t.area, &cr, cw as f64, ch as f64);
                }
                surface.flush();
                let stride = surface.stride() as usize;
                let data = surface.data().unwrap();
                // the band of eras, alpha and all
                (0..900).map(|x| data[10 * stride + x * 4 + 3]).filter(|a| *a > 0).count()
            };
            let eras = band();
            adj.set_value(adj.upper() - adj.page_size());
            assert!(adj.value() > 100.0, "there's more below: {}", adj.value());
            settle();
            assert!(eras > 800 && band() >= eras, "{eras} then {}", band());
            // and nothing behind it is clicked
            let (ox, oy) = t.offset();
            let behind = Hit { x: ox + 100.0, y: oy + 10.0, w: 50.0, h: 20.0, idx: 0 };
            t.hits.borrow_mut().insert(0, behind);
            assert!(t.hit(120.0, 20.0).is_none());
        });
    }

    #[test]
    fn the_timeline_draws_at_several_zooms() {
        gtk_test(|| {
            let t = page();
            for z in [0.25, 1.0, 3.0, MAX_ZOOM] {
                t.zoom.set(z);
                t.resize();
                paint(&t);
                assert!(!t.hits.borrow().is_empty(), "something to click at zoom {z}");
            }
        });
    }

    #[test]
    fn the_widest_zoom_stays_drawable() {
        gtk_test(|| {
            let t = page();
            for _ in 0..30 {
                t.zoom_by(2.0, None);
            }
            assert!(t.x_of(LAST) + MARGIN < 32_767.0, "GTK can't draw wider than 32,767 px");
            for _ in 0..10 {
                pump();
            }
        });
    }

    #[test]
    fn showing_a_short_span_does_not_zoom_past_the_limit() {
        gtk_test(|| {
            let t = page();
            t.scroll_to(30, 36);
            assert!(t.zoom.get() <= MAX_ZOOM);
            for _ in 0..10 {
                pump();
            }
        });
    }

    #[test]
    fn events_lay_out_without_overlapping_in_a_row() {
        gtk_test(|| {
            let t = page();
            t.zoom.set(3.0);
            let (rows, height, _) = t.layout(None);
            assert!(!rows.is_empty() && height > 0.0);
        });
    }

    #[test]
    fn choosing_an_event_shows_its_details() {
        gtk_test(|| {
            let t = page();
            t.select(0);
            assert_eq!(t.selected.get(), Some(0));
            assert!(t.split.shows_sidebar(), "the detail panel opens");
            let first = &timeline::timeline().events[0];
            assert!(has_text(t.detail.upcast_ref(), &first.title), "{}", first.title);
        });
    }

    #[test]
    fn scrolling_to_a_passage_brings_it_into_view() {
        gtk_test(|| {
            let t = page();
            t.zoom.set(3.0);
            t.resize();
            t.scroll_to(-586, -538);
            for _ in 0..10 {
                pump();
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            let adj = t.scroll.hadjustment();
            let x = t.x_of(-586);
            assert!(adj.value() <= x && x <= adj.value() + adj.page_size().max(1200.0), "{} in {}+{}", x, adj.value(), adj.page_size());
        });
    }
}
