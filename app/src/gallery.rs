//! A row of live previews to pick from: the opening screens and the loading
//! animations, in Preferences and on a new install's setup.

use crate::ctx::Ctx;
use crate::i18n::t;
use adw::prelude::*;
use std::rc::Rc;

/// Every opening screen, the same wherever they're picked from; `picked`
/// hears that one was.
pub fn splashes(ctx: &Rc<Ctx>, picked: impl Fn() + 'static) -> adw::PreferencesRow {
    let (c, now) = (ctx.clone(), ctx.config.borrow().splash_style.clone());
    let row = gallery(
        &t("The opening picture"),
        &t("Pick one to see it full size"),
        crate::splash::STYLES.iter().map(|s| (s.0, s.1)).collect(),
        &now,
        |id| crate::splash::thumbnail(id, 132, 92).upcast(),
        move |id: &str| {
            c.config.borrow_mut().splash_style = id.to_string();
            picked();
            c.save_config();
            if let Some(app) = c.window.get().and_then(|w| w.application()).and_downcast::<adw::Application>() {
                crate::splash::preview(&app, id);
            }
        },
    );
    row.set_widget_name("splashes");
    row
}

/// Every loading animation.
pub fn loaders(ctx: &Rc<Ctx>, picked: impl Fn() + 'static) -> adw::PreferencesRow {
    let (c, now) = (ctx.clone(), ctx.config.borrow().loader.clone());
    let row = gallery(
        &t("Loading animation"),
        &t("Shown while the app is busy, such as drawing or downloading"),
        crate::loader::STYLES.iter().map(|s| (s.0, s.1)).collect(),
        &now,
        |id| crate::loader::new_with(56, crate::loader::STYLES.iter().position(|s| s.0 == id)).upcast(),
        move |id: &str| {
            crate::loader::set_style(id);
            c.config.borrow_mut().loader = id.to_string();
            picked();
            c.save_config();
        },
    );
    row.set_widget_name("loaders");
    row
}

/// `items` are (id, name); `preview` draws one, `on_pick` hears a choice.
pub fn gallery(
    title: &str,
    subtitle: &str,
    items: Vec<(&'static str, &'static str)>,
    current: &str,
    preview: impl Fn(&str) -> gtk::Widget,
    on_pick: impl Fn(&str) + 'static,
) -> adw::PreferencesRow {
    let row = adw::PreferencesRow::new();
    row.set_activatable(false);
    let v = gtk::Box::new(gtk::Orientation::Vertical, 10);
    v.set_margin_top(12);
    v.set_margin_bottom(12);
    v.set_margin_start(12);
    v.set_margin_end(12);
    let t = gtk::Label::new(Some(title));
    t.set_xalign(0.0);
    v.append(&t);
    let st = gtk::Label::new(Some(subtitle));
    st.set_xalign(0.0);
    st.set_wrap(true);
    st.add_css_class("dim-label");
    st.add_css_class("caption");
    v.append(&st);
    // wraps to two rows when the dialog is narrow, instead of pushing the
    // whole page wider than the window (which cut off the switches)
    let h = gtk::FlowBox::builder()
        .homogeneous(true)
        .min_children_per_line(2)
        .max_children_per_line(4)
        .column_spacing(8)
        .row_spacing(8)
        .selection_mode(gtk::SelectionMode::None)
        .build();
    let on_pick = std::rc::Rc::new(on_pick);
    let mut first: Option<gtk::ToggleButton> = None;
    for (id, name) in items {
        let b = gtk::ToggleButton::new();
        b.add_css_class("flat");
        b.add_css_class("gallery-choice");
        b.set_tooltip_text(Some(name));
        let inner = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let p = preview(id);
        p.set_halign(gtk::Align::Center);
        p.set_can_target(false);
        inner.append(&p);
        let l = gtk::Label::new(Some(name));
        l.add_css_class("caption");
        l.set_wrap(true);
        l.set_justify(gtk::Justification::Center);
        inner.append(&l);
        b.set_child(Some(&inner));
        match &first {
            Some(f) => b.set_group(Some(f)),
            None => first = Some(b.clone()),
        }
        b.set_active(id == current);
        let pick = on_pick.clone();
        b.connect_toggled(move |b| {
            if b.is_active() {
                pick(id);
            }
        });
        // clicking the chosen one again still plays it
        let pick = on_pick.clone();
        let click = gtk::GestureClick::new();
        click.connect_released(move |g, _, _, _| {
            if let Some(b) = g.widget().and_downcast::<gtk::ToggleButton>() {
                if b.is_active() {
                    pick(id);
                }
            }
        });
        b.add_controller(click);
        h.append(&b);
        if let Some(cell) = b.parent() {
            cell.set_focusable(false); // the button is what's reached
        }
    }
    v.append(&h);
    row.set_child(Some(&v));
    row
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "Can't see" pressed Tab twice for every look: once for the cell and
    /// once for the button in it.
    #[test]
    fn a_look_takes_one_tab() {
        crate::testutil::gtk_test(|| {
            let row = gallery("Looks", "", vec![("a", "A"), ("b", "B")], "a", |_| gtk::Label::new(None).upcast(), |_| {});
            let flow = crate::ctx::find_type::<gtk::FlowBox>(row.upcast_ref()).unwrap();
            for i in 0..2 {
                let cell = flow.child_at_index(i).unwrap();
                assert!(!cell.is_focusable(), "the cell");
                assert!(cell.child().unwrap().is_focusable(), "the button");
            }
        });
    }
}
