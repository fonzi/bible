//! The church fathers: the Ante-Nicene and Nicene and Post-Nicene Fathers
//! (Schaff and Roberts–Donaldson, public domain), downloaded one volume at a
//! time from the Christian Classics Ethereal Library when asked, then read
//! offline.

use crate::ctx::{sidebar_button, Ctx, Section};
use adw::prelude::*;
use gtk::{gio, glib};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use crate::fathers_data::*;

pub struct FathersView {
    ctx: Rc<Ctx>,
    root: adw::ToolbarView,
    title: adw::WindowTitle,
    toc: gtk::ListBox,
    toc_pop: adw::OverlaySplitView,
    body: gtk::Box,
    scroll: gtk::ScrolledWindow,
    prev: gtk::Button,
    next: gtk::Button,
    stack: gtk::Stack,
    id: RefCell<String>,
    parts: RefCell<Vec<Part>>,
    at: Cell<usize>,
    about: gtk::Button,
    me: RefCell<Weak<FathersView>>,
}

impl FathersView {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<FathersView> {
        let root = adw::ToolbarView::new();
        let hb = adw::HeaderBar::new();
        hb.pack_start(&sidebar_button(ctx));
        hb.pack_start(&crate::ctx::way_back(ctx, true));
        let back = gtk::Button::from_icon_name("go-previous-symbolic");
        back.set_tooltip_text(Some(crate::i18n::t("Back to the Reading room").as_str()));
        let c = ctx.clone();
        back.connect_clicked(move |_| c.go("books"));
        hb.pack_start(&back);
        let title = adw::WindowTitle::new("", "");
        hb.set_title_widget(Some(&title));
        let prev = gtk::Button::from_icon_name("go-up-symbolic");
        prev.set_tooltip_text(Some(crate::i18n::t("Previous section").as_str()));
        let next = gtk::Button::from_icon_name("go-down-symbolic");
        next.set_tooltip_text(Some(crate::i18n::t("Next section").as_str()));
        let toc = gtk::ListBox::new();
        toc.add_css_class("navigation-sidebar");
        let toc_scroll = gtk::ScrolledWindow::builder()
            .child(&toc)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .build();
        toc.set_selection_mode(gtk::SelectionMode::Single);
        // the contents as a panel beside the text, open by default
        let toc_pop = adw::OverlaySplitView::new();
        toc_pop.set_sidebar(Some(&toc_scroll));
        toc_pop.set_min_sidebar_width(220.0);
        toc_pop.set_max_sidebar_width(300.0);
        toc_pop.set_show_sidebar(true);
        let toc_btn = gtk::ToggleButton::builder()
            .child(
                &adw::ButtonContent::builder()
                    .icon_name("view-list-symbolic")
                    .label(crate::i18n::t("Contents").as_str())
                    .build(),
            )
            .active(true)
            .tooltip_text(crate::i18n::t("Show or hide the contents").as_str())
            .build();
        toc_btn
            .bind_property("active", &toc_pop, "show-sidebar")
            .bidirectional()
            .build();
        hb.pack_end(&next);
        hb.pack_end(&prev);
        let about = gtk::Button::from_icon_name("avatar-default-symbolic");
        let tip = crate::i18n::t("About the author: Who wrote this volume, and when he lived");
        about.set_tooltip_text(Some(&tip));
        about.update_property(&[gtk::accessible::Property::Label(&tip)]);
        about.set_widget_name("volume-about");
        hb.pack_end(&about);
        hb.pack_end(&toc_btn);
        root.add_top_bar(&hb);

        let body = gtk::Box::new(gtk::Orientation::Vertical, 14);
        body.set_margin_top(28);
        body.set_margin_bottom(48);
        body.set_margin_start(24);
        body.set_margin_end(24);
        let clamp = adw::Clamp::builder().maximum_size(720).child(&body).build();
        let scroll = gtk::ScrolledWindow::builder()
            .child(&clamp)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .build();
        let loading = gtk::Box::new(gtk::Orientation::Vertical, 14);
        loading.set_valign(gtk::Align::Center);
        loading.set_halign(gtk::Align::Center);
        loading.append(&crate::loader::new(96));
        let ll = gtk::Label::new(Some(crate::i18n::t("Opening the volume…").as_str()));
        ll.add_css_class("title-4");
        loading.append(&ll);
        // nothing open yet: say what this page is for and where to start
        let to_room = gtk::Button::builder()
            .label(crate::i18n::t("Open the Reading room").as_str())
            .halign(gtk::Align::Center)
            .css_classes(["pill", "suggested-action"])
            .build();
        let c = ctx.clone();
        to_room.connect_clicked(move |_| c.go("books"));
        let empty = adw::StatusPage::builder()
            .icon_name("accessories-dictionary-symbolic")
            .title(crate::i18n::t("Nothing open yet").as_str())
            .description(crate::i18n::t("Church fathers and the Quran open here. Pick a volume in the Reading room; volumes you haven't downloaded are in Downloads.").as_str())
            .child(&to_room)
            .build();
        let stack = gtk::Stack::new();
        stack.add_named(&empty, Some("empty"));
        stack.add_named(&scroll, Some("text"));
        stack.add_named(&loading, Some("loading"));
        stack.set_visible_child_name("empty");
        toc_btn.set_active(false);
        // the contents button and arrows only mean something once a volume is open
        stack
            .bind_property("visible-child-name", &toc_btn, "visible")
            .transform_to(|_, n: Option<String>| Some(n.as_deref() != Some("empty")))
            .sync_create()
            .build();
        for b in [&prev, &next] {
            stack
                .bind_property("visible-child-name", b, "visible")
                .transform_to(|_, n: Option<String>| Some(n.as_deref() != Some("empty")))
                .sync_create()
                .build();
        }
        toc_pop.set_content(Some(&stack));
        root.set_content(Some(&toc_pop));

        let v = Rc::new(FathersView {
            ctx: ctx.clone(),
            root,
            title,
            toc: toc.clone(),
            toc_pop,
            body,
            scroll,
            prev: prev.clone(),
            next: next.clone(),
            stack,
            id: RefCell::new(String::new()),
            parts: RefCell::new(vec![]),
            at: Cell::new(0),
            about: about.clone(),
            me: RefCell::new(Weak::new()),
        });
        let w = Rc::downgrade(&v);
        about.connect_clicked(move |_| {
            if let Some(v) = w.upgrade() {
                let id = v.id.borrow().clone();
                crate::authors::about(&v.ctx, &id, None);
            }
        });
        *v.me.borrow_mut() = Rc::downgrade(&v);
        // other pages open a volume through ctx, never this module directly
        let w = Rc::downgrade(&v);
        ctx.set_open_volume(move |id| {
            if let Some(v) = w.upgrade() {
                v.open(id);
                v.ctx.go("fathers");
            }
        });
        // open the contents at the section being read
        let w = Rc::downgrade(&v);
        v.toc_pop.connect_show_sidebar_notify(move |sv| {
            if !sv.shows_sidebar() {
                return;
            }
            if let Some(v) = w.upgrade() {
                if let Some(row) = v.toc.row_at_index(v.at.get() as i32) {
                    v.toc.select_row(Some(&row));
                    let r = row.clone();
                    glib::idle_add_local_once(move || {
                        r.grab_focus();
                    });
                }
            }
        });
        let w = Rc::downgrade(&v);
        toc.connect_row_activated(move |_, row| {
            if let Some(v) = w.upgrade() {
                if v.toc_pop.is_collapsed() {
                    v.toc_pop.set_show_sidebar(false);
                }
                v.show(row.index() as usize);
            }
        });
        for (b, step) in [(&prev, -1i64), (&next, 1)] {
            let w = Rc::downgrade(&v);
            b.connect_clicked(move |_| {
                if let Some(v) = w.upgrade() {
                    let i = v.at.get() as i64 + step;
                    if i >= 0 && (i as usize) < v.parts.borrow().len() {
                        v.show(i as usize);
                    }
                }
            });
        }
        v
    }

    fn open(self: &Rc<Self>, id: &str) {
        if *self.id.borrow() == id && !self.parts.borrow().is_empty() {
            // asked for a place in it: go there
            let to = self.ctx.config.borrow().fathers_place.get(id).copied().unwrap_or(0);
            if to != self.at.get() || self.ctx.volume_para.get().is_some() {
                self.show(to);
            }
            return;
        }
        *self.id.borrow_mut() = id.to_string();
        self.title.set_title(title_of(id));
        self.about.set_visible(!crate::authors::of_volume(id).is_empty());
        self.title.set_subtitle("");
        self.stack.set_visible_child_name("loading");
        if !self.toc_pop.is_collapsed() {
            self.toc_pop.set_show_sidebar(true);
        }
        let id2 = id.to_string();
        let w = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let parts = gio::spawn_blocking(move || load(&id2)).await.ok().flatten();
            let Some(v) = w.upgrade() else { return };
            let parts = parts.unwrap_or_default();
            while let Some(c) = v.toc.first_child() {
                v.toc.remove(&c);
            }
            for p in &parts {
                let l = gtk::Label::new(Some(&p.title));
                l.set_xalign(0.0);
                l.set_ellipsize(gtk::pango::EllipsizeMode::End);
                l.set_max_width_chars(48);
                l.set_tooltip_text(Some(&p.title));
                l.set_margin_start(((p.depth.max(1) - 1) as i32) * 14);
                if p.depth <= 1 {
                    l.add_css_class("heading");
                }
                v.toc.append(&l);
            }
            *v.parts.borrow_mut() = parts;
            let place = v
                .ctx
                .config
                .borrow()
                .fathers_place
                .get(&*v.id.borrow())
                .copied()
                .unwrap_or(0);
            v.stack.set_visible_child_name("text");
            v.show(place);
        });
    }

    /// A picture of the book, where it stands in the text, with its caption.
    fn picture(&self, src: &str, alt: &str) -> gtk::Box {
        let b = gtk::Box::new(gtk::Orientation::Vertical, 4);
        b.set_margin_top(10);
        b.set_margin_bottom(10);
        let file = picture_file(&self.id.borrow(), src).filter(|f| f.exists());
        let said = if alt.is_empty() { crate::i18n::t("A picture") } else { alt.to_string() };
        let l = gtk::Label::builder().wrap(true).justify(gtk::Justification::Center).css_classes(["caption", "dim-label"]).build();
        match file.and_then(|f| gtk::gdk::Texture::from_filename(&f).ok().map(|tx| (f, tx))) {
            Some((f, tx)) => {
                let p = gtk::Picture::for_paintable(&tx);
                p.set_can_shrink(true);
                p.set_content_fit(gtk::ContentFit::Contain);
                // as large as it is, up to a page's height: a small ornament stays small
                p.set_size_request(-1, tx.height().clamp(24, 420));
                p.set_alternative_text(Some(&said));
                p.set_widget_name("volume-picture");
                let (said, book) = (gtk::glib::markup_escape_text(alt), title_of(&self.id.borrow()));
                b.append(&crate::article::opens_large(&self.ctx, &p, &f, &said, book, crate::article::save_name(book, &said, "", &f)));
                l.set_text(alt);
                l.set_visible(!alt.is_empty());
            }
            None => l.set_text(&format!("[{said}: {}]", crate::i18n::t("not downloaded. Remove this volume in Downloads and get it again for its pictures"))),
        }
        b.append(&l);
        b
    }

    fn show(&self, i: usize) {
        let parts = self.parts.borrow();
        while let Some(c) = self.body.first_child() {
            self.body.remove(&c);
        }
        let Some(p) = parts.get(i) else {
            let l = gtk::Label::new(Some(crate::i18n::t("This volume couldn’t be read. Remove it in Downloads and download it again.").as_str()));
            l.set_wrap(true);
            self.body.append(&l);
            return;
        };
        self.at.set(i);
        self.title.set_subtitle(&p.title);
        let h = gtk::Label::new(Some(&p.title));
        h.set_wrap(true);
        h.set_xalign(0.0);
        h.add_css_class("title-1");
        h.add_css_class("serif");
        // focus rests on the heading, so no paragraph starts out selected
        h.set_focusable(true);
        self.body.append(&h);
        {
            let h = h.clone();
            glib::idle_add_local_once(move || {
                h.grab_focus();
            });
        }
        if p.paras.is_empty() {
            // a division that only holds others: list them to open
            let kids: Vec<(usize, &Part)> = parts
                .iter()
                .enumerate()
                .skip(i + 1)
                .take_while(|(_, q)| q.depth > p.depth)
                .filter(|(_, q)| q.depth == p.depth + 1)
                .collect();
            if !kids.is_empty() {
                let list = gtk::ListBox::new();
                list.add_css_class("boxed-list");
                list.set_selection_mode(gtk::SelectionMode::None);
                list.set_margin_top(8);
                let mut targets = Vec::new();
                for (j, q) in &kids {
                    let row = adw::ActionRow::builder()
                        .title(glib::markup_escape_text(&q.title).as_str())
                        .activatable(true)
                        .build();
                    row.set_title_lines(2);
                    row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
                    list.append(&row);
                    targets.push(*j);
                }
                let w = self.me.borrow().clone();
                list.connect_row_activated(move |_, row| {
                    if let (Some(v), Some(j)) = (w.upgrade(), targets.get(row.index() as usize)) {
                        let j = *j;
                        glib::idle_add_local_once(move || v.show(j));
                    }
                });
                self.body.append(&list);
            }
        }
        // asked for at a paragraph (a quoted verse): that one marked, in view
        let here = self.ctx.volume_para.take();
        for (n, t) in p.paras.iter().enumerate() {
            if let Some((src, alt)) = picture(t) {
                self.body.append(&self.picture(src, alt));
                continue;
            }
            let l = gtk::Label::new(Some(t));
            l.set_wrap(true);
            l.set_xalign(0.0);
            if let Some(t) = t.strip_prefix('\u{2063}') {
                // Tanzil underlines long and emphatic letters (<u>a</u>):
                // keep those few tags as formatting, escape everything else
                let mut m = glib::markup_escape_text(t).to_string();
                for tag in ["u", "b", "i"] {
                    m = m
                        .replace(&format!("&lt;{tag}&gt;"), &format!("<{tag}>"))
                        .replace(&format!("&lt;/{tag}&gt;"), &format!("</{tag}>"));
                }
                if gtk::pango::parse_markup(&m, '\0').is_ok() {
                    l.set_markup(&m);
                } else {
                    l.set_text(&t.replace(['<', '>'], ""));
                }
                l.remove_css_class("scripture");
                l.add_css_class("dim-label");
                l.add_css_class("translit");
                l.set_xalign(1.0);
                l.set_justify(gtk::Justification::Right);
            }
            // Arabic reads from the right
            if t.chars().next().is_some_and(|c| ('\u{0600}'..='\u{08FF}').contains(&c) || ('\u{FB50}'..='\u{FEFF}').contains(&c)) {
                l.set_xalign(1.0);
                l.set_justify(gtk::Justification::Right);
                l.add_css_class("arabic");
            }
            l.set_selectable(true);
            if here == Some(n) {
                l.add_css_class("fathers-here");
                l.set_widget_name("fathers-here");
                let (l, sc) = (l.clone(), self.scroll.clone());
                glib::timeout_add_local_once(std::time::Duration::from_millis(120), move || {
                    let adj = sc.vadjustment();
                    if let Some(y) = sc.child().and_then(|c| l.compute_point(&c, &gtk::graphene::Point::new(0.0, 0.0))) {
                        adj.set_value((adj.value() * 0.0 + y.y() as f64 - 80.0).max(0.0));
                    }
                });
            }
            l.add_css_class("scripture");
            l.add_css_class("book-text");
            self.body.append(&l);
        }
        // keep the panel's highlight on the part being read
        if let Some(r) = self.toc.row_at_index(i as i32) {
            self.toc.select_row(Some(&r));
        }
        self.prev.set_sensitive(i > 0);
        self.next.set_sensitive(i + 1 < parts.len());
        self.scroll.vadjustment().set_value(0.0);
        let id = self.id.borrow().clone();
        let mut cfg = self.ctx.config.borrow_mut();
        cfg.fathers_place.insert(id, i);
        cfg.save();
    }
}

impl Section for FathersView {
    fn id(&self) -> &'static str {
        "fathers"
    }
    fn title(&self) -> &'static str { crate::i18n::ts("Church fathers") }
    fn icon(&self) -> &'static str {
        "accessories-text-editor-symbolic"
    }
    fn widget(&self) -> gtk::Widget {
        self.root.clone().upcast()
    }
    fn in_sidebar(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{button, gtk_test, has_text};

    #[test]
    fn with_nothing_open_the_page_says_where_to_start() {
        gtk_test(|| {
            let v = FathersView::new(&crate::testutil::ctx());
            assert_eq!(v.stack.visible_child_name().as_deref(), Some("empty"));
            assert!(has_text(v.root.upcast_ref(), "Nothing open yet"));
            assert!(!v.prev.is_visible() && !v.next.is_visible(), "no arrows with nothing to step through");
            assert!(button(v.root.upcast_ref(), "Open the Reading room").is_some());
        });
    }

    #[test]
    fn opening_a_volume_leaves_the_empty_page() {
        gtk_test(|| {
            let v = FathersView::new(&crate::testutil::ctx());
            v.open("anf01");
            assert_ne!(v.stack.visible_child_name().as_deref(), Some("empty"));
            assert!(v.prev.is_visible());
        });
    }

    #[test]
    fn a_volume_opens_where_you_left_it_and_steps_through_its_parts() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let id = "anf03";
            let d = crate::fathers_data::dir();
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(
                d.join(format!("{id}.xml")),
                r#"<ThML><ThML.body><div1 title="Book One"><div2 title="Chapter 1"><p>In the beginning was the Word.</p></div2><div2 title="Chapter 2"><p>The second part.</p></div2></div1></ThML.body></ThML>"#,
            )
            .unwrap();
            let v = FathersView::new(&ctx);
            v.open(id);
            for _ in 0..200 {
                if v.stack.visible_child_name().as_deref() == Some("text") {
                    break;
                }
                crate::testutil::pump();
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            assert_eq!(v.stack.visible_child_name().as_deref(), Some("text"));
            assert!(v.parts.borrow().len() >= 3, "a book and its chapters");
            let ch1 = v.parts.borrow().iter().position(|p| p.title == "Chapter 1").unwrap();
            v.show(ch1);
            assert!(has_text(v.body.upcast_ref(), "In the beginning was the Word."));
            v.next.emit_clicked();
            assert!(has_text(v.body.upcast_ref(), "The second part."));
            v.prev.emit_clicked();
            assert!(has_text(v.body.upcast_ref(), "In the beginning was the Word."));
            // the contents open a part too
            let row = v.toc.row_at_index(ch1 as i32 + 1).unwrap();
            v.toc.emit_by_name::<()>("row-activated", &[&row]);
            assert!(has_text(v.body.upcast_ref(), "The second part."));
            v.toc_pop.set_show_sidebar(true);
            // past the end: says it couldn't be read, rather than nothing
            v.show(99);
            assert!(has_text(v.body.upcast_ref(), "couldn’t be read"));
            // opening it again changes nothing
            v.open(id);
            crate::fathers_data::remove(id);
        });
    }
}
