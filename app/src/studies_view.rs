//! The Studies page: each study kept, with what it holds; Open, and its ⋮
//! to rename it, colour it or remove it.

use crate::ctx::{page, Ctx, Section};
use crate::studies::{self, Study};
use adw::prelude::*;
use std::rc::Rc;

pub struct StudiesView {
    ctx: Rc<Ctx>,
    /// the page with the list, and a study's notes
    outer: gtk::Stack,
    root: adw::ToolbarView,
    notes: Rc<crate::study_notes::Page>,
    stack: gtk::Stack,
    list: gtk::Box,
    me: std::cell::RefCell<std::rc::Weak<StudiesView>>,
}

const INTRO: &str = "A study keeps your tabs together: the passages, the Bibles beside them, the commentary and the notes. Open it, and everything is as you left it.";

impl StudiesView {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<StudiesView> {
        let list = gtk::Box::new(gtk::Orientation::Vertical, 12);
        let col = gtk::Box::new(gtk::Orientation::Vertical, 14);
        col.set_margin_top(24);
        col.set_margin_bottom(24);
        col.set_margin_start(18);
        col.set_margin_end(18);
        let intro = gtk::Label::new(Some(&crate::i18n::t(INTRO)));
        intro.set_wrap(true);
        intro.set_xalign(0.0);
        intro.add_css_class("dim-label");
        col.append(&intro);
        col.append(&list);
        let foot = gtk::Label::new(Some(&crate::i18n::t("Each study is a small file in your notes folder, under Studies, so it travels with your notes.")));
        foot.set_wrap(true);
        foot.set_xalign(0.0);
        foot.add_css_class("dim-label");
        foot.add_css_class("caption");
        col.append(&foot);
        let clamp = adw::Clamp::builder().maximum_size(760).child(&col).build();
        let scroll = gtk::ScrolledWindow::builder().child(&clamp).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build();
        let keep_empty = gtk::Button::with_label(&crate::i18n::t("Keep These Tabs as a Study"));
        keep_empty.add_css_class("suggested-action");
        keep_empty.add_css_class("pill");
        keep_empty.set_halign(gtk::Align::Center);
        keep_empty.set_widget_name("studies-keep-empty");
        let hint = gtk::Label::new(Some(&crate::i18n::t("Or, in the Bible, press Ctrl+Shift+S")));
        hint.add_css_class("dim-label");
        let empty_box = gtk::Box::new(gtk::Orientation::Vertical, 12);
        empty_box.append(&keep_empty);
        empty_box.append(&hint);
        let empty = adw::StatusPage::builder()
            .icon_name("view-paged-symbolic")
            .title(crate::i18n::t("No studies yet"))
            .description(crate::i18n::t("A study keeps your tabs together under a name: the passages, the Bibles beside them, the commentary and your notes. Open it later and everything is as you left it."))
            .child(&empty_box)
            .build();
        let stack = gtk::Stack::new();
        stack.add_named(&scroll, Some("list"));
        stack.add_named(&empty, Some("empty"));
        let (root, hb) = page(ctx, "Studies", "", &stack);
        let keep = gtk::Button::with_label(&crate::i18n::t("Keep These Tabs as a Study"));
        keep.set_widget_name("studies-keep");
        hb.pack_end(&keep);
        let outer = gtk::Stack::new();
        outer.add_named(&root, Some("all"));
        let o = outer.downgrade();
        let c = ctx.clone();
        let notes = crate::study_notes::Page::new(ctx, move || {
            if let Some(o) = o.upgrade() {
                o.set_visible_child_name("all");
                c.refresh_one("studies");
            }
        });
        outer.add_named(&notes.root, Some("notes"));
        let v = Rc::new(StudiesView { ctx: ctx.clone(), outer, root, notes, stack, list, me: Default::default() });
        *v.me.borrow_mut() = Rc::downgrade(&v);
        for b in [&keep, &keep_empty] {
            let c = ctx.clone();
            b.connect_clicked(move |_| c.keep_study());
        }
        let w = Rc::downgrade(&v);
        ctx.set_study_note(move |study, new| {
            if let Some(v) = w.upgrade() {
                v.outer.set_visible_child_name("notes");
                v.notes.show(study, new);
            }
        });
        v.fill();
        v
    }

    fn fill(self: &Rc<Self>) {
        while let Some(c) = self.list.first_child() {
            self.list.remove(&c);
        }
        let dir = self.ctx.config.borrow().notes_dir.clone();
        let all = studies::list(&dir);
        self.stack.set_visible_child_name(if all.is_empty() { "empty" } else { "list" });
        let today = crate::clock::today();
        for (i, s) in all.iter().enumerate() {
            self.list.append(&self.card(s, i == 0, today));
        }
    }

    fn card(self: &Rc<Self>, s: &Study, first: bool, today: chrono::NaiveDate) -> gtk::Box {
        let card = gtk::Box::new(gtk::Orientation::Horizontal, 16);
        card.add_css_class("card");
        card.add_css_class("study-card");
        card.set_widget_name("study-card");
        let text = gtk::Box::new(gtk::Orientation::Vertical, 8);
        text.set_hexpand(true);
        let head = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        head.append(&studies::swatch(&s.colour, 14));
        let name = gtk::Label::new(Some(&s.name));
        name.add_css_class("heading");
        name.set_xalign(0.0);
        name.set_ellipsize(gtk::pango::EllipsizeMode::End);
        head.append(&name);
        let when = gtk::Label::new(Some(&s.when(today)));
        when.add_css_class("dim-label");
        when.add_css_class("caption");
        head.append(&when);
        text.append(&head);
        // the passages, outlined; then the Bible and the commentary, grey
        let mut chips: Vec<(String, &str)> = s.passages().into_iter().map(|p| (p, "study-passage")).collect();
        chips.extend(s.summary(&|n| self.ctx.short_name(n)).split(" · ").skip(1).map(|r| (r.to_string(), "study-resource")));
        text.append(&studies::chip_rows(&chips, 7));
        card.append(&text);
        let notes = gtk::Button::with_label(&crate::i18n::t("Notes"));
        notes.set_valign(gtk::Align::Center);
        notes.set_widget_name("study-notes-open");
        let (c, n) = (self.ctx.clone(), s.name.clone());
        notes.connect_clicked(move |_| c.study_note(&n, false));
        card.append(&notes);
        let open = gtk::Button::with_label(&crate::i18n::t("Open"));
        open.set_valign(gtk::Align::Center);
        if first {
            open.add_css_class("suggested-action");
        }
        let (c, n) = (self.ctx.clone(), s.name.clone());
        open.connect_clicked(move |_| c.open_study(&n));
        card.append(&open);
        card.append(&self.card_menu(s));
        card
    }

    /// ⋮: Rename…, Colour, Remove Study…
    fn card_menu(self: &Rc<Self>, s: &Study) -> gtk::MenuButton {
        let col = gtk::Box::new(gtk::Orientation::Vertical, 10);
        col.set_margin_top(6);
        col.set_margin_bottom(6);
        col.set_margin_start(6);
        col.set_margin_end(6);
        let entry = gtk::Entry::builder().text(&s.name).build();
        entry.update_property(&[gtk::accessible::Property::Label("Name")]);
        let rename = gtk::Button::with_label(&crate::i18n::t("Rename"));
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        entry.set_hexpand(true);
        row.append(&entry);
        row.append(&rename);
        let colour_head = gtk::Label::new(Some(&crate::i18n::t("Colour")));
        colour_head.set_xalign(0.0);
        colour_head.add_css_class("heading");
        let (w, n) = (Rc::downgrade(self), s.name.clone());
        let picker = studies::colour_picker(&s.colour, &self.ctx.config.borrow().made_colours(), move |hex| {
            let Some(v) = w.upgrade() else { return };
            let dir = v.ctx.config.borrow().notes_dir.clone();
            if let Some(mut st) = studies::load(&dir, &n) {
                st.colour = hex.to_string();
                let _ = studies::save(&dir, &st);
                v.ctx.refresh_one("bible");
            }
        });
        let remove = gtk::Button::with_label(&crate::i18n::t("Remove Study…"));
        remove.add_css_class("destructive-action");
        remove.add_css_class("flat");
        col.append(&row);
        col.append(&colour_head);
        col.append(&picker);
        col.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        col.append(&remove);
        let pop = gtk::Popover::builder().child(&col).build();
        let more = gtk::MenuButton::builder().icon_name("view-more-symbolic").popover(&pop).valign(gtk::Align::Center).build();
        more.add_css_class("flat");
        let label = format!("{}: {}", crate::i18n::t("Rename, colour or remove"), s.name);
        more.set_tooltip_text(Some(&label));
        more.update_property(&[gtk::accessible::Property::Label(&label)]);
        // when the menu closes, the list redraws with the new colour
        let w = Rc::downgrade(self);
        pop.connect_closed(move |_| {
            if let Some(v) = w.upgrade() {
                gtk::glib::idle_add_local_once(move || v.fill());
            }
        });
        let (w, n, e, p) = (Rc::downgrade(self), s.name.clone(), entry.clone(), pop.clone());
        let do_rename = move || {
            let Some(v) = w.upgrade() else { return };
            let dir = v.ctx.config.borrow().notes_dir.clone();
            let new = e.text().trim().to_string();
            match studies::rename(&dir, &n, &new) {
                Ok(true) => {
                    let mut c = v.ctx.config.borrow_mut();
                    if c.current_study == n {
                        c.current_study = new.clone();
                    }
                    drop(c);
                    v.ctx.save_config();
                    v.ctx.refresh_one("bible");
                    p.popdown();
                }
                Ok(false) => v.ctx.toast(&format!("“{new}” can't be used: another study has that name, or it's empty")),
                Err(e) => v.ctx.toast(&format!("Couldn't rename it: {e}")),
            }
        };
        let r = std::rc::Rc::new(do_rename);
        let r2 = r.clone();
        rename.connect_clicked(move |_| r2());
        entry.connect_activate(move |_| r());
        let (w, n, p) = (Rc::downgrade(self), s.name.clone(), pop.clone());
        remove.connect_clicked(move |b| {
            p.popdown();
            let Some(v) = w.upgrade() else { return };
            let d = adw::AlertDialog::new(
                Some(&format!("{} “{n}”?", crate::i18n::t("Remove"))),
                Some(&crate::i18n::t("Its tabs close with it. Your notes stay as they are, in your notes folder.")),
            );
            d.add_response("cancel", &crate::i18n::t("Cancel"));
            d.add_response("remove", &crate::i18n::t("Remove"));
            d.set_response_appearance("remove", adw::ResponseAppearance::Destructive);
            d.set_default_response(Some("cancel"));
            let (w2, n2) = (Rc::downgrade(&v), n.clone());
            d.connect_response(None, move |_, r| {
                if r != "remove" {
                    return;
                }
                let Some(v) = w2.upgrade() else { return };
                v.remove(&n2);
            });
            d.present(Some(b));
        });
        more
    }

    fn remove(self: &Rc<Self>, name: &str) {
        let dir = self.ctx.config.borrow().notes_dir.clone();
        if let Err(e) = studies::remove(&dir, name) {
            self.ctx.toast(&format!("Couldn't remove it: {e}"));
            return;
        }
        {
            let mut c = self.ctx.config.borrow_mut();
            if c.current_study == name {
                c.current_study.clear();
            }
        }
        self.ctx.save_config();
        self.ctx.refresh_one("bible");
        self.fill();
        self.ctx.toast(&format!("Removed “{name}”"));
    }
}

impl Section for StudiesView {
    fn id(&self) -> &'static str {
        "studies"
    }
    fn title(&self) -> &'static str {
        crate::i18n::ts("Studies")
    }
    fn icon(&self) -> &'static str {
        "view-paged-symbolic"
    }
    fn widget(&self) -> gtk::Widget {
        self.outer.clone().upcast()
    }
    fn shown(&self) {
        // from the sidebar it's the list; a study's notes are asked for after
        self.outer.set_visible_child_name("all");
        self.refill();
    }
    fn keep(&self) {
        self.notes.keep();
    }
    fn set_narrow(&self, on: bool) {
        self.notes.set_narrow(on);
    }
    fn refresh(&self) {
        self.refill();
    }
}

impl StudiesView {
    /// Redraws the list (the cards hold handles to the page).
    fn refill(&self) {
        if let Some(me) = self.me.borrow().upgrade() {
            me.fill();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{ctx, gtk_test};

    #[test]
    fn the_page_lists_studies_or_says_how_to_start() {
        gtk_test(|| {
            let c = ctx();
            let dir = std::env::temp_dir().join(format!("bible-studies-page-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            let was = std::mem::replace(&mut c.config.borrow_mut().notes_dir, dir.clone());
            let v = StudiesView::new(&c);
            assert_eq!(v.stack.visible_child_name().as_deref(), Some("empty"));
            assert!(crate::ctx::find_named(v.root.upcast_ref(), "studies-keep-empty").is_some());
            studies::save(&dir, &Study { name: "Sunday: so loved".into(), colour: "#E69F00".into(), tabs: vec![crate::tabs::Tab { book: "John".into(), chapter: 3, bible: "KJV".into(), ..Default::default() }], active: 0, opened: "2026-12-24".into() }).unwrap();
            v.fill();
            assert_eq!(v.stack.visible_child_name().as_deref(), Some("list"));
            assert!(crate::testutil::has_text(v.list.upcast_ref(), "Sunday: so loved"));
            assert!(crate::testutil::has_text(v.list.upcast_ref(), "John 3"));
            v.remove("Sunday: so loved");
            assert_eq!(v.stack.visible_child_name().as_deref(), Some("empty"));
            c.config.borrow_mut().notes_dir = was;
            let _ = std::fs::remove_dir_all(&dir);
        });
    }

    #[test]
    fn removing_a_study_clears_it_if_it_was_open() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let dir = std::env::temp_dir().join(format!("bible-studies-remove-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            ctx.config.borrow_mut().notes_dir = dir.clone();
            let s = studies::Study { name: "Advent".into(), colour: "#CC79A7".into(), tabs: vec![crate::tabs::Tab { book: "Isa".into(), chapter: 9, ..Default::default() }], active: 0, opened: "2026-12-01".into() };
            studies::save(&dir, &s).unwrap();
            ctx.config.borrow_mut().current_study = "Advent".into();
            let v = StudiesView::new(&ctx);
            v.refresh();
            assert_eq!((v.id(), v.title()), ("studies", "Studies"));
            v.remove("Advent");
            assert!(studies::list(&dir).is_empty());
            assert!(ctx.config.borrow().current_study.is_empty(), "the open study is closed with it");
            // one that isn't there: said, not a crash
            v.remove("Nothing");
            let _ = std::fs::remove_dir_all(&dir);
        });
    }
}
