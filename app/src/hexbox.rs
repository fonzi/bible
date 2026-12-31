//! A colour of your own: a box for its hex code, and a colour wheel beside
//! it. For the accent, the highlights and the studies.

use crate::i18n::t;
use crate::theme::{parse_hex, words_on};
use gtk::prelude::*;
use gtk::{gdk, glib};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

pub fn rgba(hex: &str) -> gdk::RGBA {
    gdk::RGBA::parse(hex).unwrap_or(gdk::RGBA::BLACK)
}

/// A round of colour, ticked when it's the one chosen.
pub fn dot(size: i32, colour: String, ticked: bool) -> gtk::DrawingArea {
    let a = gtk::DrawingArea::builder().content_width(size).content_height(size).valign(gtk::Align::Center).halign(gtk::Align::Center).build();
    a.set_draw_func(move |_, cr, w, h| {
        let (r, c) = (w.min(h) as f64 / 2.0, rgba(&colour));
        cr.set_source_rgb(c.red() as f64, c.green() as f64, c.blue() as f64);
        cr.arc(w as f64 / 2.0, h as f64 / 2.0, r - 1.0, 0.0, std::f64::consts::TAU);
        let _ = cr.fill_preserve();
        // a colour like the page's own still has an edge
        cr.set_source_rgba(0.5, 0.5, 0.5, 0.55);
        cr.set_line_width(1.0);
        let _ = cr.stroke();
        if ticked {
            let f = rgba(words_on(&colour));
            cr.set_source_rgb(f.red() as f64, f.green() as f64, f.blue() as f64);
            cr.set_line_width(r * 0.22);
            cr.set_line_cap(gtk::cairo::LineCap::Round);
            cr.set_line_join(gtk::cairo::LineJoin::Round);
            let at = |x: f64, y: f64| (w as f64 / 2.0 + x * r, h as f64 / 2.0 + y * r);
            let ((x0, y0), (x1, y1), (x2, y2)) = (at(-0.38, 0.04), at(-0.10, 0.32), at(0.40, -0.30));
            cr.move_to(x0, y0);
            cr.line_to(x1, y1);
            cr.line_to(x2, y2);
            let _ = cr.stroke();
        }
    });
    a
}

pub struct HexBox {
    code: gtk::Entry,
    wheel: gtk::Button,
    now: RefCell<String>,
    quiet: Cell<bool>,
}

impl HexBox {
    /// For a menu that closes once a colour is picked: a code waits for Enter
    /// or the tick beside it. Taken at its last letter, the menu was gone when
    /// the Enter came, and that opened whatever was next on the page.
    pub fn asking(name: &str, picked: impl Fn(&str) + 'static) -> (gtk::Box, Rc<HexBox>) {
        HexBox::make(name, true, picked)
    }

    /// `name` starts the names of its parts; `picked` hears each colour, as
    /// "#rrggbb", as soon as its code is whole. The box on the page owns
    /// the HexBox.
    pub fn new(name: &str, picked: impl Fn(&str) + 'static) -> (gtk::Box, Rc<HexBox>) {
        HexBox::make(name, false, picked)
    }

    fn make(name: &str, ask: bool, picked: impl Fn(&str) + 'static) -> (gtk::Box, Rc<HexBox>) {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let l = gtk::Label::builder().label(t("Your own (its code, like #3584e4)")).xalign(0.0).css_classes(["caption", "dim-label"]).build();
        root.append(&l);
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let code = gtk::Entry::builder().placeholder_text("#0F8B8D").max_length(9).width_chars(10).hexpand(true).css_classes(["monospace"]).build();
        code.set_widget_name(&format!("{name}-code"));
        code.update_relation(&[gtk::accessible::Relation::LabelledBy(&[l.upcast_ref()])]);
        let wheel = gtk::Button::new();
        wheel.set_widget_name(&format!("{name}-wheel"));
        wheel.set_tooltip_text(Some(&t("Pick a colour")));
        wheel.update_property(&[gtk::accessible::Property::Label(&t("Pick a colour"))]);
        line.append(&code);
        line.append(&wheel);
        let tick = gtk::Button::from_icon_name("object-select-symbolic");
        if ask {
            tick.set_widget_name(&format!("{name}-use"));
            tick.set_tooltip_text(Some(&t("Use this colour")));
            tick.update_property(&[gtk::accessible::Property::Label(&t("Use this colour"))]);
            line.append(&tick);
        }
        root.append(&line);
        let wrong = gtk::Label::builder().label(t("A code is # and six digits, 0 to 9 and A to F, like #0F8B8D")).xalign(0.0).wrap(true).max_width_chars(34).visible(false).css_classes(["caption", "error"]).build();
        wrong.set_widget_name(&format!("{name}-wrong"));
        root.append(&wrong);
        let me = Rc::new(HexBox { code, wheel, now: RefCell::default(), quiet: Cell::new(false) });
        me.show(None, "#0f8b8d");

        let picked: Rc<dyn Fn(&str)> = Rc::new(picked);
        let right = {
            let wrong = wrong.clone();
            move |e: &gtk::Entry| {
                wrong.set_visible(false);
                e.remove_css_class("error");
            }
        };
        // (weak: the box owns the entry these are on)
        let (w, p, ok) = (Rc::downgrade(&me), picked.clone(), right.clone());
        let take = Rc::new(move |e: &gtk::Entry| {
            let Some(me) = w.upgrade() else { return };
            if me.quiet.get() || e.text().trim().is_empty() {
                return ok(e);
            }
            match parse_hex(&e.text()) {
                Some(hex) => {
                    ok(e);
                    me.took(&hex, &p);
                }
                None => {
                    wrong.set_visible(true);
                    e.add_css_class("error");
                    wrong.announce(&wrong.label(), gtk::AccessibleAnnouncementPriority::Medium);
                }
            }
        });
        let u = take.clone();
        me.code.connect_activate(move |e| u(e));
        let (u, e) = (take.clone(), me.code.downgrade());
        tick.connect_clicked(move |_| {
            if let Some(e) = e.upgrade() {
                u(&e);
            }
        });
        let w = Rc::downgrade(&me);
        me.code.connect_changed(move |e| {
            let Some(me) = w.upgrade().filter(|me| !me.quiet.get()) else { return };
            right(e);
            // a whole code, typed or pasted, needs no Enter
            let text = e.text();
            let whole = parse_hex(&text).filter(|_| text.trim().trim_start_matches('#').len() == 6);
            if let (true, Some(hex)) = (ask, &whole) {
                me.colour(hex);
            } else if whole.is_some() {
                let (u, e) = (take.clone(), e.clone());
                glib::idle_add_local_once(move || u(&e));
            }
        });
        let w = Rc::downgrade(&me);
        me.wheel.connect_clicked(move |b| {
            let Some(me) = w.upgrade() else { return };
            let dialog = gtk::ColorDialog::builder().with_alpha(false).title(t("Your own colour")).build();
            let parent = b.root().and_downcast::<gtk::Window>();
            // a menu stays on top of any window: it lay over the wheel
            if let Some(menu) = b.ancestor(gtk::Popover::static_type()).and_downcast::<gtk::Popover>().filter(|_| ask) {
                menu.popdown();
            }
            // the menu this is in closes under the dialog: what's picked is
            // still heard, as both are kept until then
            let (p, start) = (picked.clone(), rgba(&me.now.borrow()));
            dialog.choose_rgba(parent.as_ref(), Some(&start), None::<&gtk::gio::Cancellable>, move |r| {
                if let Ok(v) = r {
                    let two = |x: f32| (x * 255.0).round() as u8;
                    let hex = format!("#{:02x}{:02x}{:02x}", two(v.red()), two(v.green()), two(v.blue()));
                    me.show(Some(&hex), &hex);
                    p(&hex);
                }
            });
        });
        // it holds the entry and wheel, never the box: that goes with its page
        unsafe { root.set_data("hexbox", me.clone()) };
        (root, me)
    }

    /// As if Enter were pressed in it.
    pub fn use_it(&self) {
        self.code.emit_activate();
    }

    fn took(&self, hex: &str, picked: &Rc<dyn Fn(&str)>) {
        if *self.now.borrow() != hex || self.code.text().is_empty() {
            self.colour(hex);
        }
        picked(hex);
    }

    fn colour(&self, hex: &str) {
        *self.now.borrow_mut() = hex.to_string();
        self.wheel.set_child(Some(&dot(18, hex.to_string(), false)));
    }

    /// Shows `own` in the box (or leaves it empty) and `colour` on the wheel.
    pub fn show(&self, own: Option<&str>, colour: &str) {
        self.quiet.set(true);
        self.code.set_text(&own.unwrap_or("").to_uppercase());
        self.colour(colour);
        self.quiet.set(false);
    }

    pub fn grab_focus(&self) {
        self.code.grab_focus();
    }
}
