//! A verse named in some writing, pressed: just those verses, over the page
//! you're on, and a button for their whole chapter. You keep your place.

use crate::ctx::Ctx;
use crate::i18n::{t, with};
use bible_core::Ref;
use gtk::prelude::*;
use gtk::{gdk, glib};
use std::rc::Rc;

/// The most verses a card shows; the rest are in the chapter.
const MOST: u16 = 30;

/// Opens what was pressed on `from`: a card for verses, the chapter itself
/// for a whole chapter, or where no Bible here has the verse.
pub fn at(ctx: &Rc<Ctx>, from: &impl IsA<gtk::Widget>, r: &Ref) {
    match card(ctx, r) {
        Some(inside) if from.is_mapped() => show(ctx, from.upcast_ref(), r, &inside),
        _ => ctx.open_ref(r),
    }
}

/// The verses, as they're read: None if there are none to show.
fn card(ctx: &Ctx, r: &Ref) -> Option<gtk::Box> {
    let m = ctx.bible().filter(|_| r.verse > 0)?;
    let last = r.verse_end.max(r.verse).min(r.verse + MOST - 1);
    let many = last > r.verse;
    let verses: Vec<(u16, String)> = (r.verse..=last).filter_map(|v| Some((v, m.verse_plain(&r.book, r.chapter, v)?.trim().to_string()))).filter(|v| !v.1.is_empty()).collect();
    if verses.is_empty() {
        return None;
    }
    let b = gtk::Box::new(gtk::Orientation::Vertical, 8);
    b.set_margin_top(8);
    b.set_margin_bottom(8);
    b.set_margin_start(10);
    b.set_margin_end(10);
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let title = gtk::Label::builder().label(r.to_string()).xalign(0.0).hexpand(true).css_classes(["heading"]).build();
    title.set_widget_name("peek-title");
    head.append(&title);
    head.append(&gtk::Label::builder().label(ctx.short_name(&m.name)).css_classes(["caption", "dim-label"]).build());
    b.append(&head);
    let words = verses.iter().map(|(v, x)| if many { format!("{}{}", crate::render::verse_number(*v), glib::markup_escape_text(x)) } else { glib::markup_escape_text(x).to_string() }).collect::<Vec<_>>().join("\n");
    let text = gtk::Label::builder().use_markup(true).label(words).xalign(0.0).wrap(true).width_chars(38).max_width_chars(46).css_classes(["serif"]).build();
    text.set_widget_name("peek-text");
    b.append(&gtk::ScrolledWindow::builder().child(&text).focusable(false).hscrollbar_policy(gtk::PolicyType::Never).propagate_natural_height(true).propagate_natural_width(true).max_content_height(320).build());
    Some(b)
}

fn show(ctx: &Rc<Ctx>, from: &gtk::Widget, r: &Ref, inside: &gtk::Box) {
    let pop = gtk::Popover::builder().child(inside).build();
    // (a test's screen has no window manager, and there it closes by itself)
    pop.set_autohide(!cfg!(test));
    pop.set_widget_name("peek");
    pop.update_property(&[gtk::accessible::Property::Label(&r.to_string())]);
    let chapter = Ref::new(&r.book, r.chapter, 0);
    let open = gtk::Button::builder().label(with("Open {name}", &[("name", &chapter.to_string())])).halign(gtk::Align::End).build();
    open.set_widget_name("peek-open");
    open.set_tooltip_text(Some(&t("The whole chapter, in the Bible")));
    inside.append(&open);
    let (c, to, p) = (ctx.clone(), r.clone(), pop.downgrade());
    open.connect_clicked(move |_| {
        if let Some(p) = p.upgrade() {
            p.popdown();
        }
        let (c, to) = (c.clone(), to.clone());
        glib::idle_add_local_once(move || c.open_ref(&to));
    });
    pop.set_parent(from);
    // by the words pressed, not by the middle of a long entry
    if let Some((x, y)) = pointer(from) {
        pop.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
    }
    // (once it has closed: what it stands on may be gone first)
    pop.connect_closed(|p| {
        let p = p.clone();
        glib::idle_add_local_once(move || {
            if p.parent().is_some() {
                p.unparent();
            }
        });
    });
    let p = pop.downgrade();
    from.connect_unmap(move |_| {
        if let Some(p) = p.upgrade() {
            p.popdown();
        }
    });
    pop.popup();
    // heard as it opens: the verses, which nothing else would read
    let said = crate::ctx::find_named(inside.upcast_ref(), "peek-text").and_downcast::<gtk::Label>().map(|l| l.text().to_string()).unwrap_or_default();
    ctx.say(&format!("{r}. {said}"));
}

/// Where the pointer is on a widget, if it's over it.
fn pointer(w: &gtk::Widget) -> Option<(f64, f64)> {
    let native = w.native()?;
    let mouse = w.display().default_seat()?.pointer()?;
    let (x, y, _) = native.surface()?.device_position(&mouse)?;
    let (ox, oy) = native.surface_transform();
    let p = native.compute_point(w, &gtk::graphene::Point::new((x - ox) as f32, (y - oy) as f32))?;
    let (x, y) = (p.x() as f64, p.y() as f64);
    ((0.0..w.width() as f64).contains(&x) && (0.0..w.height() as f64).contains(&y)).then_some((x, y))
}
