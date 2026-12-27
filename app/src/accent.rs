//! Choosing the accent colour: the presets as the colours themselves, and a
//! box for your own hex code under them. In Preferences it's the menu of a
//! row; on a new install's "Make it yours" page it lies open.

use crate::ctx::Ctx;
use crate::i18n::t;
use crate::theme::{self, ACCENTS};
use adw::prelude::*;
use gtk::{gdk, glib};
use std::rc::Rc;

fn rgba(hex: &str) -> gdk::RGBA {
    gdk::RGBA::parse(hex).unwrap_or(gdk::RGBA::BLACK)
}

/// The colour a choice has now, here: the church year's is today's.
fn colour_now(choice: &str, tradition: &str) -> String {
    let dark = adw::StyleManager::default().is_dark();
    match theme::accent_for(choice, theme::colour_today(tradition)) {
        Some(c) => theme::accent(&c, dark).0,
        None => theme::desktop_accent(),
    }
}

/// What a choice is called: a preset's name, or the code itself.
fn name_of(choice: &str) -> String {
    match ACCENTS.iter().find(|a| a.0 == choice) {
        Some(a) => t(a.1),
        None => choice.to_uppercase(),
    }
}

/// A round of colour, ticked when it's the one chosen.
fn dot(size: i32, colour: String, ticked: bool) -> gtk::DrawingArea {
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
            let f = rgba(theme::words_on(&colour));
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

/// The presets and the box for your own. `picked` hears each choice after
/// it's kept and the app is dressed in it.
pub fn chooser(ctx: &Rc<Ctx>, picked: impl Fn() + 'static) -> gtk::Box {
    let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
    root.set_widget_name("accent-chooser");
    let picked = Rc::new(picked);
    let presets = gtk::Box::new(gtk::Orientation::Vertical, 10);
    root.append(&presets);
    let own = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let l = gtk::Label::builder().label(t("Your own (hex code)")).xalign(0.0).css_classes(["caption", "dim-label"]).build();
    own.append(&l);
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let code = gtk::Entry::builder().placeholder_text("#0F8B8D").max_length(9).width_chars(10).hexpand(true).css_classes(["monospace"]).build();
    code.set_widget_name("accent-code");
    code.update_relation(&[gtk::accessible::Relation::LabelledBy(&[l.upcast_ref()])]);
    let wheel = gtk::ColorDialogButton::new(Some(gtk::ColorDialog::builder().with_alpha(false).title(t("Your own colour")).build()));
    wheel.set_tooltip_text(Some(&t("Pick a colour")));
    line.append(&code);
    line.append(&wheel);
    own.append(&line);
    let wrong = gtk::Label::builder().label(t("A code is # and six letters or digits, like #0F8B8D")).xalign(0.0).wrap(true).visible(false).css_classes(["caption", "error"]).build();
    wrong.set_widget_name("accent-wrong");
    own.append(&wrong);
    root.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    root.append(&own);

    // what's shown follows what's chosen
    let quiet = Rc::new(std::cell::Cell::new(false));
    let show: Rc<dyn Fn()> = {
        let (c, p, code, wheel, quiet) = (ctx.clone(), presets.downgrade(), code.downgrade(), wheel.downgrade(), quiet.clone());
        Rc::new(move || {
            let (Some(p), Some(code), Some(wheel)) = (p.upgrade(), code.upgrade(), wheel.upgrade()) else { return };
            let (now, trad) = (c.config.borrow().accent.clone(), c.config.borrow().tradition.clone());
            // the dots are drawn once and their colours change with the style
            let mut w = p.first_child();
            while let Some(x) = w {
                w = x.next_sibling();
                p.remove(&x);
            }
            let round = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            round.set_halign(gtk::Align::Start);
            for (id, name) in ACCENTS {
                let changes = id == "system" || id == "season";
                let b = gtk::Button::new();
                b.add_css_class("flat");
                b.set_widget_name(&format!("accent-{id}"));
                let col = colour_now(id, &trad);
                if changes {
                    // these two aren't one colour: they say what they follow
                    let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
                    row.append(&dot(24, col, id == now));
                    row.append(&gtk::Label::builder().label(t(name)).xalign(0.0).hexpand(true).build());
                    b.set_child(Some(&row));
                } else {
                    b.set_child(Some(&dot(28, col, id == now)));
                    b.add_css_class("circular");
                    b.add_css_class("accent-dot");
                    b.set_tooltip_text(Some(&t(name)));
                }
                b.update_property(&[gtk::accessible::Property::Label(&if id == now { format!("{}, {}", t(name), t("chosen")) } else { t(name) })]);
                let c = c.clone();
                b.connect_clicked(move |b| {
                    // the button is replaced by what this sets off
                    let _keep = b.clone();
                    keep(&c, id);
                });
                if changes { p.append(&b) } else { round.append(&b) }
            }
            p.append(&round);
            quiet.set(true);
            let own = now.starts_with('#');
            if own {
                code.set_text(&now.to_uppercase());
            } else {
                code.set_text("");
            }
            wheel.set_rgba(&rgba(&if own { now } else { colour_now(&now, &trad) }));
            quiet.set(false);
        })
    };
    show();
    // chosen here or in another chooser: both show it
    let (s, r) = (show.clone(), root.downgrade());
    ctx.on_accent(move || {
        if r.upgrade().is_none() {
            return false;
        }
        s();
        picked();
        true
    });
    let (c, w, q) = (ctx.clone(), wrong.clone(), quiet.clone());
    let use_code = Rc::new(move |e: &gtk::Entry| {
        if q.get() || e.text().trim().is_empty() {
            w.set_visible(false);
            e.remove_css_class("error");
            return;
        }
        match theme::parse_hex(&e.text()) {
            Some(hex) => {
                w.set_visible(false);
                e.remove_css_class("error");
                if c.config.borrow().accent != hex {
                    keep(&c, &hex);
                }
            }
            None => {
                w.set_visible(true);
                e.add_css_class("error");
                w.announce(&w.label(), gtk::AccessibleAnnouncementPriority::Medium);
            }
        }
    });
    let u = use_code.clone();
    code.connect_activate(move |e| u(e));
    let (w, q) = (wrong.clone(), quiet.clone());
    let u = use_code.clone();
    code.connect_changed(move |e| {
        if q.get() {
            return;
        }
        w.set_visible(false);
        e.remove_css_class("error");
        // a whole code, typed or pasted, needs no Enter
        let text = e.text();
        if text.trim().trim_start_matches('#').len() == 6 && theme::parse_hex(&text).is_some() {
            let (u, e) = (u.clone(), e.clone());
            glib::idle_add_local_once(move || u(&e));
        }
    });
    let (c, q) = (ctx.clone(), quiet);
    wheel.connect_rgba_notify(move |b| {
        if q.get() {
            return;
        }
        let v = b.rgba();
        let two = |x: f32| (x * 255.0).round() as u8;
        keep(&c, &format!("#{:02x}{:02x}{:02x}", two(v.red()), two(v.green()), two(v.blue())));
    });
    root
}

/// Keep a choice and dress the app in it.
fn keep(ctx: &Rc<Ctx>, choice: &str) {
    ctx.config.borrow_mut().accent = choice.to_string();
    ctx.save_config();
    theme::load_css(ctx);
    ctx.accent_changed();
}

/// The row in Preferences › Look, with the chooser as its menu.
pub fn row(ctx: &Rc<Ctx>) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(t("Accent colour"))
        .subtitle(t("The church year follows the liturgical colour of the day: violet in Advent and Lent, white at feasts, green in Ordinary Time, red at Pentecost"))
        .subtitle_lines(0)
        .build();
    let face = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let menu = gtk::MenuButton::builder().valign(gtk::Align::Center).css_classes(["flat"]).child(&face).always_show_arrow(true).build();
    menu.set_widget_name("accent-menu");
    let show = {
        let (c, face, menu) = (ctx.clone(), face.downgrade(), menu.downgrade());
        move || {
            let (Some(face), Some(menu)) = (face.upgrade(), menu.upgrade()) else { return };
            while let Some(w) = face.first_child() {
                face.remove(&w);
            }
            let (now, trad) = (c.config.borrow().accent.clone(), c.config.borrow().tradition.clone());
            face.append(&dot(18, colour_now(&now, &trad), false));
            face.append(&gtk::Label::new(Some(&name_of(&now))));
            menu.update_property(&[gtk::accessible::Property::Label(&format!("{}: {}", t("Accent colour"), name_of(&now)))]);
        }
    };
    show();
    let pick = chooser(ctx, show);
    for m in [gtk::Box::set_margin_start, gtk::Box::set_margin_end, gtk::Box::set_margin_top, gtk::Box::set_margin_bottom] {
        m(&pick, 8);
    }
    menu.set_popover(Some(&gtk::Popover::builder().child(&pick).build()));
    row.add_suffix(&menu);
    row.set_activatable_widget(Some(&menu));
    row
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{find_named, gtk_test, has_text, pump};

    #[test]
    fn a_colour_is_picked_by_its_dot_or_by_its_code() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let r = row(&ctx);
            let win = crate::testutil::in_window(&r);
            let menu = find_named(r.upcast_ref(), "accent-menu").and_downcast::<gtk::MenuButton>().unwrap();
            let pop = menu.popover().unwrap();
            let on: &gtk::Widget = pop.upcast_ref();
            assert!(has_text(r.upcast_ref(), "Desktop setting"));
            find_named(on, "accent-green").and_downcast::<gtk::Button>().unwrap().emit_clicked();
            pump();
            assert_eq!(ctx.config.borrow().accent, "green");
            assert!(has_text(r.upcast_ref(), "Green"));
            // a code, with or without #; a wrong one says so and changes nothing
            let code = find_named(on, "accent-code").and_downcast::<gtk::Entry>().unwrap();
            code.set_text("0f8b8d");
            pump();
            pump();
            assert_eq!(ctx.config.borrow().accent, "#0f8b8d");
            assert!(has_text(r.upcast_ref(), "#0F8B8D"));
            code.set_text("teal");
            code.emit_activate();
            pump();
            assert!(find_named(on, "accent-wrong").unwrap().get_visible());
            assert_eq!(ctx.config.borrow().accent, "#0f8b8d");
            find_named(on, "accent-season").and_downcast::<gtk::Button>().unwrap().emit_clicked();
            pump();
            assert_eq!(ctx.config.borrow().accent, "season");
            assert!(code.text().is_empty() && has_text(r.upcast_ref(), "Follow the church year"));
            win.close();
        });
    }
}
