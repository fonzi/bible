//! Choosing the accent colour: the presets as the colours themselves, and a
//! box for your own hex code under them. In Preferences it's the menu of a
//! row; on a new install's "Make it yours" page it lies open.

use crate::ctx::Ctx;
use crate::hexbox::{dot, HexBox};
use crate::i18n::t;
use crate::theme::{self, ACCENTS};
use adw::prelude::*;
use std::rc::Rc;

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

/// The presets and the box for your own. `picked` hears each choice after
/// it's kept and the app is dressed in it.
pub fn chooser(ctx: &Rc<Ctx>, picked: impl Fn() + 'static) -> gtk::Box {
    let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
    root.set_widget_name("accent-chooser");
    let picked = Rc::new(picked);
    let presets = gtk::Box::new(gtk::Orientation::Vertical, 10);
    root.append(&presets);
    let c = ctx.clone();
    let (own_root, own) = HexBox::new("accent", move |hex| {
        if c.config.borrow().accent != hex {
            keep(&c, hex);
        }
    });
    root.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    root.append(&own_root);

    // what's shown follows what's chosen
    let show: Rc<dyn Fn()> = {
        let (c, p, own) = (ctx.clone(), presets.downgrade(), Rc::downgrade(&own));
        Rc::new(move || {
            let (Some(p), Some(own)) = (p.upgrade(), own.upgrade()) else { return };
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
            let code = now.starts_with('#').then_some(now.as_str());
            own.show(code, &code.map(str::to_string).unwrap_or_else(|| colour_now(&now, &trad)));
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
