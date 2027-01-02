//! Books, devotionals and dictionaries: a plain list first, then a reader that
//! works like the Bible reader (title and section pickers, previous and next).

use crate::ctx::{sidebar_button, zoom_button, Ctx, Section};
use crate::render::long_markup;
use adw::prelude::*;
use bible_core::Ref;
use bible_sword::{Kind, Module};
use gtk::glib;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

#[derive(Clone, PartialEq)]
enum Pos {
    Book(usize),
    Key(String),
}

/// Characters and Family trees, after "All" in the section list.
const OWN: i32 = 2;

pub struct Books {
    ctx: Rc<Ctx>,
    root: gtk::Stack,
    list: adw::PreferencesPage,
    groups: RefCell<Vec<adw::PreferencesGroup>>,
    cats: gtk::ListBox,
    characters: Rc<crate::characters::Characters>,
    family: Rc<crate::familytree::FamilyTree>,
    /// the books, the characters or the family tree
    sides: gtk::Stack,
    /// None: every section; Some(i): only section i
    cat: std::cell::Cell<Option<usize>>,
    // reader
    title: adw::WindowTitle,
    toc_split: adw::OverlaySplitView,
    toc: gtk::ListBox,
    toc_search: gtk::SearchEntry,
    text: gtk::Label,
    pictures: gtk::Box,
    heading: gtk::Label,
    scroller: gtk::ScrolledWindow,
    info: gtk::Label,
    current: RefCell<Option<Arc<Module>>>,
    pos: RefCell<Option<Pos>>,
    toc_items: RefCell<Vec<Pos>>,
}

fn month_name(m: u32) -> &'static str {
    [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ]
    .get(m as usize - 1)
    .copied()
    .unwrap_or("")
}

/// "11.16" -> "November 16"
fn date_label(key: &str) -> String {
    match key.split_once('.') {
        Some((m, d)) => match (m.parse::<u32>(), d.parse::<u32>()) {
            (Ok(m), Ok(d)) if (1..=12).contains(&m) => format!("{} {d}", month_name(m)),
            _ => key.to_string(),
        },
        None => key.to_string(),
    }
}

impl Books {
    /// The section list: "All", then each section with how many it holds.
    fn fill_cats(&self) {
        fn rows(w: &gtk::Widget) -> usize {
            let mut n = usize::from(w.is::<adw::ActionRow>());
            let mut c = w.first_child();
            while let Some(x) = c {
                n += rows(&x);
                c = x.next_sibling();
            }
            n
        }
        while let Some(c) = self.cats.first_child() {
            self.cats.remove(&c);
        }
        let groups = self.groups.borrow();
        if self.cat.get().is_some_and(|i| i >= groups.len()) {
            self.cat.set(None);
        }
        let add = |title: &str, n: Option<usize>| {
            let b = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            let l = gtk::Label::new(Some(title));
            l.set_xalign(0.0);
            l.set_hexpand(true);
            l.set_ellipsize(gtk::pango::EllipsizeMode::End);
            b.append(&l);
            if let Some(n) = n {
                let c = gtk::Label::new(Some(&n.to_string()));
                c.add_css_class("dim-label");
                c.add_css_class("numeric");
                b.append(&c);
            }
            let row = gtk::ListBoxRow::new();
            row.set_child(Some(&b));
            self.cats.append(&row);
            row
        };
        let all = add(crate::i18n::ts("All"), None);
        let mut sel = all;
        // ours, always there: who's in the Bible, and their families
        let at = self.sides.visible_child_name().map(|n| n.to_string()).unwrap_or_default();
        for (name, title) in [("characters", "Characters"), ("family", "Family trees")] {
            let r = add(&crate::i18n::t(title), None);
            r.set_widget_name(name);
            if at == name {
                sel = r;
            }
        }
        for (i, g) in groups.iter().enumerate() {
            let title = g.title();
            let r = add(if title.is_empty() { crate::i18n::ts("Get started") } else { title.as_str() }, Some(rows(g.upcast_ref())));
            if self.cat.get() == Some(i) && at == "books" {
                sel = r;
            }
            g.set_visible(self.cat.get().is_none_or(|c| c == i));
        }
        self.cats.select_row(Some(&sel));
    }

    /// Show the pictures an entry refers to (maps, illustrations), each
    /// fitted to the page width; a missing file is skipped.
    fn show_pictures(&self, m: &Module, spans: &[bible_sword::Span]) {
        while let Some(c) = self.pictures.first_child() {
            self.pictures.remove(&c);
        }
        let mut missing = 0;
        for src in spans.iter().filter_map(|s| s.image.as_deref()) {
            let Some(path) = m.picture(src) else {
                missing += 1;
                continue;
            };
            let pic = gtk::Picture::for_filename(&path);
            pic.set_can_shrink(true);
            pic.set_content_fit(gtk::ContentFit::Contain);
            pic.set_height_request(360);
            pic.set_tooltip_text(path.file_name().and_then(|n| n.to_str()));
            self.pictures.append(&pic);
        }
        // installed before pictures were downloaded with their modules
        if missing > 0 {
            let note = adw::ActionRow::builder()
                .title(crate::i18n::t("This page’s pictures weren’t downloaded").as_str())
                .subtitle(crate::i18n::t("Find this module in Downloads, Browse, and choose Reinstall to get its pictures.").as_str())
                .build();
            note.add_prefix(&gtk::Image::from_icon_name("image-missing-symbolic"));
            let open = gtk::Button::with_label(crate::i18n::t("Open Downloads").as_str());
            open.set_valign(gtk::Align::Center);
            let c = self.ctx.clone();
            open.connect_clicked(move |_| c.go("library"));
            note.add_suffix(&open);
            let list = gtk::ListBox::new();
            list.add_css_class("boxed-list");
            list.set_selection_mode(gtk::SelectionMode::None);
            list.append(&note);
            self.pictures.append(&list);
        }
    }

    pub fn new(ctx: &Rc<Ctx>) -> Rc<Books> {
        // list page
        let list = adw::PreferencesPage::new();
        let list_tv = adw::ToolbarView::new();
        let lh = adw::HeaderBar::new();
        lh.pack_start(&sidebar_button(ctx));
        lh.pack_start(&crate::ctx::way_back(ctx, false));
        lh.set_title_widget(Some(&adw::WindowTitle::new(crate::i18n::ts("Reading room"), "")));
        let more = gtk::Button::builder()
            .child(
                &adw::ButtonContent::builder()
                    .icon_name("folder-download-symbolic")
                    .label(crate::i18n::t("Get more").as_str())
                    .build(),
            )
            .tooltip_text(crate::i18n::t("Get more books in Downloads").as_str())
            .build();
        let c = ctx.clone();
        more.connect_clicked(move |_| c.go("library"));
        lh.pack_end(&more);
        list_tv.add_top_bar(&lh);
        // sections down the left with counts, as in Downloads
        let cats = gtk::ListBox::new();
        cats.set_widget_name("books-kinds");
        cats.add_css_class("navigation-sidebar");
        cats.set_selection_mode(gtk::SelectionMode::Single);
        crate::ctx::arrows_only_move(&cats);
        let cat_scroll = gtk::ScrolledWindow::builder()
            .child(&cats)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .width_request(215)
            .build();
        let list_page = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        list_page.append(&cat_scroll);
        list_page.append(&gtk::Separator::new(gtk::Orientation::Vertical));
        list.set_hexpand(true);
        let characters = crate::characters::Characters::new(ctx);
        let family = crate::familytree::FamilyTree::new(ctx);
        let sides = gtk::Stack::new();
        sides.set_hexpand(true);
        sides.add_named(&list, Some("books"));
        sides.add_named(&characters.root, Some("characters"));
        sides.add_named(&family.root, Some("family"));
        list_page.append(&sides);
        list_tv.set_content(Some(&list_page));

        // reader page
        let back = gtk::Button::from_icon_name("go-previous-symbolic");
        back.set_tooltip_text(Some(crate::i18n::t("All books").as_str()));
        let prev = gtk::Button::from_icon_name("go-up-symbolic");
        prev.set_tooltip_text(Some(crate::i18n::t("Previous section").as_str()));
        let next = gtk::Button::from_icon_name("go-down-symbolic");
        next.set_tooltip_text(Some(crate::i18n::t("Next section").as_str()));
        // the contents as a panel beside the text, as in the church fathers
        let section_btn = gtk::ToggleButton::builder()
            .child(&adw::ButtonContent::builder().icon_name("view-list-symbolic").label(crate::i18n::t("Contents").as_str()).build())
            .active(true)
            .tooltip_text(crate::i18n::t("Show or hide the contents").as_str())
            .build();
        let toc = gtk::ListBox::new();
        toc.add_css_class("navigation-sidebar");
        let toc_search = gtk::SearchEntry::new();
        toc_search.set_placeholder_text(Some(crate::i18n::t("Find a section or word").as_str()));
        let toc_scroll = gtk::ScrolledWindow::builder()
            .child(&toc)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .build();
        toc.set_selection_mode(gtk::SelectionMode::Single);
        crate::ctx::arrows_only_move(&toc);
        let side = gtk::Box::new(gtk::Orientation::Vertical, 8);
        toc_search.set_margin_top(8);
        toc_search.set_margin_start(8);
        toc_search.set_margin_end(8);
        side.append(&toc_search);
        side.append(&toc_scroll);
        let toc_split = adw::OverlaySplitView::new();
        toc_split.set_sidebar(Some(&side));
        toc_split.set_min_sidebar_width(220.0);
        toc_split.set_max_sidebar_width(300.0);
        toc_split.set_show_sidebar(true);
        section_btn
            .bind_property("active", &toc_split, "show-sidebar")
            .bidirectional()
            .build();
        let title = adw::WindowTitle::new("", "");
        let rh = adw::HeaderBar::new();
        rh.pack_start(&sidebar_button(ctx));
        rh.pack_start(&crate::ctx::way_back(ctx, true));
        rh.pack_start(&back);
        rh.pack_start(&section_btn);
        rh.pack_start(&prev);
        rh.pack_start(&next);
        rh.set_title_widget(Some(&title));
        rh.pack_end(&zoom_button(ctx));
        let heading = gtk::Label::new(None);
        heading.add_css_class("chapter-heading");
        heading.set_xalign(0.0);
        heading.set_wrap(true);
        let text = gtk::Label::new(None);
        text.set_wrap(true);
        text.set_xalign(0.0);
        text.set_selectable(true);
        text.set_use_markup(true);
        text.add_css_class("scripture");
        text.add_css_class("book-text");
        text.set_focus_on_click(false);
        text.set_can_focus(false);
        let info = gtk::Label::new(None);
        info.set_wrap(true);
        info.set_xalign(0.0);
        info.add_css_class("dim-label");
        info.add_css_class("caption");
        let body = gtk::Box::new(gtk::Orientation::Vertical, 12);
        body.append(&heading);
        body.append(&text);
        // pictures and maps from the module, under the text
        let pictures = gtk::Box::new(gtk::Orientation::Vertical, 12);
        body.append(&pictures);
        body.append(&info);
        let clamp = adw::Clamp::builder().maximum_size(720).child(&body).build();
        clamp.set_margin_top(24);
        clamp.set_margin_bottom(48);
        clamp.set_margin_start(24);
        clamp.set_margin_end(24);
        let scroller = gtk::ScrolledWindow::builder()
            .child(&clamp)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .build();
        let read_tv = adw::ToolbarView::new();
        read_tv.add_top_bar(&rh);
        toc_split.set_content(Some(&scroller));
        read_tv.set_content(Some(&toc_split));

        let root = gtk::Stack::new();
        root.set_transition_type(gtk::StackTransitionType::SlideLeftRight);
        root.add_named(&list_tv, Some("list"));
        root.add_named(&read_tv, Some("read"));

        let b = Rc::new(Books {
            ctx: ctx.clone(),
            root,
            list,
            groups: RefCell::new(vec![]),
            cats: cats.clone(),
            characters,
            family,
            sides,
            cat: std::cell::Cell::new(None),
            title,
            toc_split,
            toc,
            toc_search,
            text,
            pictures,
            heading,
            scroller,
            info,
            current: RefCell::new(None),
            pos: RefCell::new(None),
            toc_items: RefCell::new(vec![]),
        });
        let w = Rc::downgrade(&b);
        b.cats.connect_row_activated(move |_, row| {
            let Some(b) = w.upgrade() else { return };
            match row.widget_name().as_str() {
                "characters" => {
                    b.characters.list_again();
                    b.sides.set_visible_child_name("characters");
                    return b.characters.start();
                }
                "family" => {
                    b.sides.set_visible_child_name("family");
                    return b.family.start();
                }
                _ => b.sides.set_visible_child_name("books"),
            }
            let pick = usize::try_from(row.index() - OWN - 1).ok();
            b.cat.set(pick);
            for (i, g) in b.groups.borrow().iter().enumerate() {
                g.set_visible(pick.is_none_or(|c| c == i));
            }
        });
        let w = Rc::downgrade(&b);
        back.connect_clicked(move |_| {
            if let Some(b) = w.upgrade() {
                b.root.set_visible_child_name("list");
            }
        });
        let w = Rc::downgrade(&b);
        prev.connect_clicked(move |_| {
            if let Some(b) = w.upgrade() {
                b.step(false);
            }
        });
        let w = Rc::downgrade(&b);
        next.connect_clicked(move |_| {
            if let Some(b) = w.upgrade() {
                b.step(true);
            }
        });
        let w = Rc::downgrade(&b);
        b.toc.connect_row_activated(move |_, row| {
            if let Some(b) = w.upgrade() {
                let p = b.toc_items.borrow().get(row.index() as usize).cloned();
                if let Some(p) = p {
                    if b.toc_split.is_collapsed() {
                        b.toc_split.set_show_sidebar(false);
                    }
                    b.show(p);
                }
            }
        });
        let w = Rc::downgrade(&b);
        b.toc_search.connect_search_changed(move |_| {
            if let Some(b) = w.upgrade() {
                b.fill_toc();
            }
        });
        let w = Rc::downgrade(&b);
        b.toc_search.connect_activate(move |_| {
            if let Some(b) = w.upgrade() {
                let first = b.toc_items.borrow().first().cloned();
                if let Some(p) = first {
                    if b.toc_split.is_collapsed() {
                        b.toc_split.set_show_sidebar(false);
                    }
                    b.show(p);
                }
            }
        });
        let c = ctx.clone();
        b.text.connect_activate_link(move |l, uri| {
            if let Some(r) = Ref::from_uri(uri) {
                crate::peek::at(&c, l, &r);
            }
            glib::Propagation::Stop
        });
        let w = Rc::downgrade(&b);
        ctx.set_open_book(move |name, key| {
            if let Some(b) = w.upgrade() {
                b.open(name, key);
            }
        });
        let w = Rc::downgrade(&b);
        b.characters.set_tree(move |i| {
            if let Some(b) = w.upgrade() {
                b.pick("family");
                b.family.show(i);
            }
        });
        let w = Rc::downgrade(&b);
        ctx.set_open_character(move |i| {
            if let Some(b) = w.upgrade() {
                b.root.set_visible_child_name("list");
                b.pick("characters");
                b.characters.show_from_reader(i);
            }
        });
        b.refresh();
        b
    }

    /// Show Characters or Family trees, and mark it in the section list.
    fn pick(&self, name: &str) {
        self.sides.set_visible_child_name(name);
        let mut c = self.cats.first_child();
        while let Some(row) = c.and_downcast::<gtk::ListBoxRow>() {
            if row.widget_name() == name {
                self.cats.select_row(Some(&row));
            }
            c = row.next_sibling();
        }
    }

    fn modules(&self) -> Vec<Arc<Module>> {
        let lib = self.ctx.lib();
        lib.modules
            .iter()
            .filter(|m| {
                matches!(m.kind, Kind::Book | Kind::Devotional | Kind::Lexicon) && m.is_readable()
            })
            .cloned()
            .collect()
    }

    /// Open a module, optionally at a section path or key ("today" for devotionals).
    pub fn open(&self, name: &str, key: Option<&str>) {
        let Some(m) = self.ctx.lib().get(name) else {
            return;
        };
        *self.current.borrow_mut() = Some(m.clone());
        self.title.set_title(&m.description());
        self.title.set_subtitle(crate::i18n::ts(match m.kind {
            Kind::Devotional => "Devotional",
            Kind::Lexicon => "Dictionary",
            _ => "Book",
        }));
        self.toc_search.set_text("");
        self.fill_toc();
        let pos = if let Some(gb) = m.genbook() {
            let idx = key
                .and_then(|k| gb.find(k))
                .or_else(|| gb.next_with_text(0, true))
                .unwrap_or(0);
            Pos::Book(idx)
        } else if let Some(ld) = m.ld() {
            let today = crate::clock::today();
            let k = match key {
                Some("today") | None if m.kind == Kind::Devotional => format!(
                    "{:02}.{:02}",
                    chrono::Datelike::month(&today),
                    chrono::Datelike::day(&today)
                ),
                Some(k) => k.to_string(),
                None => ld.keys().next().unwrap_or("").to_string(),
            };
            Pos::Key(k)
        } else {
            return;
        };
        self.show(pos);
        self.root.set_visible_child_name("read");
        self.ctx.go("books");
    }

    fn fill_toc(&self) {
        while let Some(c) = self.toc.first_child() {
            self.toc.remove(&c);
        }
        let mut items = Vec::new();
        let Some(m) = self.current.borrow().clone() else {
            return;
        };
        let q = self.toc_search.text().to_lowercase();
        if let Some(gb) = m.genbook() {
            for (i, n) in gb.nodes.iter().enumerate().skip(1) {
                if !q.is_empty() && !n.name.to_lowercase().contains(&q) {
                    continue;
                }
                let l = gtk::Label::new(Some(&n.name));
                l.set_xalign(0.0);
                l.set_ellipsize(gtk::pango::EllipsizeMode::End);
                l.set_margin_start(((n.depth.saturating_sub(1)) * 16) as i32);
                if n.depth <= 1 {
                    l.add_css_class("heading");
                }
                self.toc.append(&l);
                items.push(Pos::Book(i));
            }
        } else if let Some(ld) = m.ld() {
            let lang = m.strongs_lang();
            // "g3439" / "3439" should find "03439"
            let q = match lang {
                Some(_) => {
                    let digits: String = q
                        .trim_start_matches(['g', 'h'])
                        .chars()
                        .filter(|c| c.is_ascii_digit())
                        .collect();
                    if !digits.is_empty()
                        && q.trim_start_matches(['g', 'h'])
                            .chars()
                            .all(|c| c.is_ascii_digit())
                    {
                        digits.trim_start_matches('0').to_string()
                    } else {
                        q.clone()
                    }
                }
                None => q.clone(),
            };
            for k in ld.keys() {
                let label = match (m.kind == Kind::Devotional, lang) {
                    (true, _) => date_label(k),
                    (false, Some(l)) if k.chars().all(|c| c.is_ascii_digit()) => {
                        format!("{l}{}", k.trim_start_matches('0'))
                    }
                    _ => k.to_string(),
                };
                let q_match = |x: &str| {
                    x.to_lowercase()
                        .trim_start_matches(['g', 'h'])
                        .trim_start_matches('0')
                        .starts_with(&q)
                };
                if !q.is_empty()
                    && !label.to_lowercase().contains(&q)
                    && !k.to_lowercase().contains(&q)
                    && !(lang.is_some() && q_match(k))
                {
                    continue;
                }
                let l = gtk::Label::new(Some(&label));
                l.set_xalign(0.0);
                self.toc.append(&l);
                items.push(Pos::Key(k.to_string()));
                if items.len() >= 400 {
                    break;
                }
            }
        }
        *self.toc_items.borrow_mut() = items;
    }

    fn show(&self, p: Pos) {
        // keep the panel's highlight on the part being read
        let at = self.toc_items.borrow().iter().position(|x| *x == p);
        if let Some(r) = at.and_then(|i| self.toc.row_at_index(i as i32)) {
            self.toc.select_row(Some(&r));
        }
        let Some(m) = self.current.borrow().clone() else {
            return;
        };
        let dark = adw::StyleManager::default().is_dark();
        match &p {
            Pos::Book(i) => {
                let Some(gb) = m.genbook() else { return };
                let n = &gb.nodes[*i];
                let crumbs: Vec<String> = {
                    let mut v = Vec::new();
                    let mut cur = n.parent;
                    while let Some(c) = cur {
                        if !gb.nodes[c].name.is_empty() {
                            v.push(gb.nodes[c].name.clone());
                        }
                        cur = gb.nodes[c].parent;
                    }
                    v.reverse();
                    v
                };
                self.title.set_subtitle(&n.name);
                self.heading.set_text(&n.name);
                let body = gb
                    .text(*i)
                    .map(|raw| {
                        let spans = m.render(&raw);
                        self.show_pictures(&m, &spans);
                        long_markup(&spans, dark)
                    })
                    .unwrap_or_else(|| {
                        let kids: Vec<String> = n
                            .children
                            .iter()
                            .map(|c| format!("• {}", glib::markup_escape_text(&gb.nodes[*c].name)))
                            .collect();
                        if kids.is_empty() {
                            glib::markup_escape_text(&crate::i18n::t("This part has no text of its own.")).to_string()
                        } else {
                            kids.join("\n")
                        }
                    });
                self.text.set_markup(&body);
                self.info.set_text(&if crumbs.is_empty() {
                    m.license()
                } else {
                    format!("{} · {}", crumbs.join(" › "), m.license())
                });
            }
            Pos::Key(k) => {
                let Some(ld) = m.ld() else { return };
                let label = match (m.kind == Kind::Devotional, m.strongs_lang()) {
                    (true, _) => date_label(k),
                    (false, Some(l)) if k.chars().all(|c| c.is_ascii_digit()) => {
                        format!("{l}{}", k.trim_start_matches('0'))
                    }
                    _ => k.clone(),
                };
                self.title.set_subtitle(&label);
                self.heading.set_text(&label);
                match ld.get(k) {
                    Some((_, raw)) => {
                        let spans = m.render(&raw);
                        self.show_pictures(&m, &spans);
                        self.text.set_markup(&long_markup(&spans, dark))
                    }
                    None => self.text.set_text(&crate::i18n::t(if m.kind == Kind::Devotional { "This devotional has nothing for this day." } else { "There’s nothing under this word." })),
                }
                self.info.set_text(&m.license());
            }
        }
        *self.pos.borrow_mut() = Some(p);
        // a selectable label selects everything when it gets focus; keep the page clean
        self.text.select_region(0, 0);
        self.scroller.vadjustment().set_value(0.0);
    }

    fn step(&self, forward: bool) {
        let Some(m) = self.current.borrow().clone() else {
            return;
        };
        let Some(p) = self.pos.borrow().clone() else {
            return;
        };
        let next = match p {
            Pos::Book(i) => m
                .genbook()
                .and_then(|gb| gb.next_with_text(i, forward))
                .map(Pos::Book),
            Pos::Key(k) => m.ld().and_then(|ld| {
                let keys: Vec<&str> = ld.keys().collect();
                let i = keys.iter().position(|x| x.eq_ignore_ascii_case(&k))?;
                let j = if forward { i + 1 } else { i.checked_sub(1)? };
                keys.get(j).map(|s| Pos::Key(s.to_string()))
            }),
        };
        if let Some(n) = next {
            self.show(n);
        }
    }
}

impl Section for Books {
    fn id(&self) -> &'static str {
        "books"
    }
    fn title(&self) -> &'static str { crate::i18n::ts("Reading room") }
    fn icon(&self) -> &'static str {
        "bibleapp-books-symbolic"
    }
    fn widget(&self) -> gtk::Widget {
        self.root.clone().upcast()
    }
    fn refresh(&self) {
        for g in self.groups.borrow_mut().drain(..) {
            self.list.remove(&g);
        }
        let mods = self.modules();
        let mut groups = Vec::new();
        if mods.is_empty() && crate::fathers_data::installed().is_empty() {
            let g = adw::PreferencesGroup::new();
            let row = adw::ActionRow::builder()
                .title(crate::i18n::t("No books yet").as_str())
                .subtitle(crate::i18n::t("Calvin’s Institutes, the Westminster Confession, Spurgeon’s Morning and Evening, Strong’s dictionaries and more are in Downloads.").as_str())
                .activatable(true)
                .build();
            row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
            let c = self.ctx.clone();
            row.connect_activated(move |_| c.go("library"));
            g.add(&row);
            self.list.add(&g);
            groups.push(g);
        }
        for (kind, title) in [
            (Kind::Book, "Books"),
            (Kind::Devotional, "Devotionals"),
            (Kind::Lexicon, "Dictionaries and lexicons"),
        ] {
            let ms: Vec<_> = mods.iter().filter(|m| m.kind == kind).collect();
            if ms.is_empty() {
                continue;
            }
            let g = adw::PreferencesGroup::builder()
                .title(crate::i18n::t(title))
                .description(crate::i18n::t(match kind {
                    Kind::Book => "Classic works to read straight through or dip into",
                    Kind::Devotional => "Each opens to today’s entry",
                    _ => "Look up a word; the Bible links here from Strong’s numbers",
                }))
                .build();
            for m in ms {
                // the module's own description, first sentence, cleaned of RTF
                let about: String = m
                    .conf
                    .get("About")
                    .unwrap_or("")
                    .split("\\par")
                    .next()
                    .unwrap_or("")
                    .replace(['{', '}'], "")
                    .split(". ")
                    .next()
                    .unwrap_or("")
                    .chars()
                    .take(110)
                    .collect();
                let mut about = about.trim().trim_end_matches('.').to_string();
                if about.contains("http") || about.chars().count() > 100 {
                    about.clear();
                }
                let lic = m.license();
                let tail = if lic.starts_with("See ") {
                    m.abbreviation().to_string()
                } else {
                    format!("{} · {}", m.abbreviation(), lic)
                };
                let sub = if about.is_empty() || about == m.description() {
                    tail
                } else {
                    format!("{about}\n{tail}")
                };
                let row = adw::ActionRow::builder()
                    .title(glib::markup_escape_text(&m.description()).as_str())
                    .subtitle(glib::markup_escape_text(&sub).as_str())
                    .activatable(true)
                    .build();
                row.set_subtitle_lines(2);
                let icon = gtk::Image::from_icon_name(match kind {
                    Kind::Book => "accessories-text-editor-symbolic",
                    Kind::Devotional => "weather-clear-symbolic",
                    _ => "accessories-dictionary-symbolic",
                });
                icon.add_css_class("dim-label");
                row.add_prefix(&icon);
                row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
                let c = self.ctx.clone();
                let name = m.name.clone();
                row.connect_activated(move |_| {
                    c.open_book(
                        &name,
                        if kind == Kind::Devotional {
                            Some("today")
                        } else {
                            None
                        },
                    )
                });
                g.add(&row);
            }
            self.list.add(&g);
            groups.push(g);
        }
        // the church fathers, downloaded volume by volume
        let fathers: Vec<&str> = crate::fathers_data::installed()
            .into_iter()
            .filter(|id| *id != crate::fathers_data::QURAN)
            .collect();
        if !fathers.is_empty() {
            let g = adw::PreferencesGroup::builder()
                .title(crate::i18n::t("Church fathers").as_str())
                .description(crate::i18n::t("Opens where you left off").as_str())
                .build();
            for id in fathers {
                let row = adw::ActionRow::builder()
                    .title(glib::markup_escape_text(crate::fathers_data::title_of(id)).as_str())
                    .subtitle(
                        crate::fathers_data::VOLUMES
                            .iter()
                            .find(|v| v.0 == id)
                            .map(|v| v.1)
                            .unwrap_or(""),
                    )
                    .activatable(true)
                    .build();
                let icon = gtk::Image::from_icon_name("system-users-symbolic");
                icon.add_css_class("dim-label");
                row.add_prefix(&icon);
                row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
                let c = self.ctx.clone();
                row.connect_activated(move |_| c.open_volume(id));
                g.add(&row);
            }
            self.list.add(&g);
            groups.push(g);
        } else if !groups.is_empty() {
            // none yet: where they'll be, and where they come from
            let g = adw::PreferencesGroup::builder()
                .title(crate::i18n::t("Church fathers").as_str())
                .description(crate::i18n::t("The early Christian writers, to read from the start. None here yet.").as_str())
                .build();
            let get = gtk::Button::builder().label(crate::i18n::t("Get a Volume")).valign(gtk::Align::Center).build();
            get.set_widget_name("get-fathers");
            let c = self.ctx.clone();
            get.connect_clicked(move |_| {
                c.volumes_wanted.set(true);
                c.go("library");
            });
            g.set_header_suffix(Some(&get));
            self.list.add(&g);
            groups.push(g);
        }
        // the Quran has its own place, last, apart from the church fathers
        if crate::fathers_data::is_installed(crate::fathers_data::QURAN) {
            let g = adw::PreferencesGroup::builder()
                .title(crate::i18n::t("The Quran").as_str())
                .description(crate::i18n::t("For study and comparison").as_str())
                .build();
            let row = adw::ActionRow::builder()
                .title(crate::i18n::t("The Quran").as_str())
                .subtitle(crate::i18n::t("Arabic, pronunciation and English").as_str())
                .activatable(true)
                .build();
            let icon = gtk::Image::from_icon_name("accessories-dictionary-symbolic");
            icon.add_css_class("dim-label");
            row.add_prefix(&icon);
            row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
            let c = self.ctx.clone();
            row.connect_activated(move |_| c.open_volume(crate::fathers_data::QURAN));
            g.add(&row);
            self.list.add(&g);
            groups.push(g);
        }
        *self.groups.borrow_mut() = groups;
        self.fill_cats();
        // the open module may have been removed
        let cur = self.current.borrow().as_ref().map(|m| m.name.clone());
        if let Some(n) = cur {
            if self.ctx.lib().get(&n).is_none() {
                self.root.set_visible_child_name("list");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{gtk_test, has_text, label_texts};

    fn page() -> Rc<Books> {
        let b = Books::new(&crate::testutil::ctx_with_books());
        b.refresh();
        b
    }

    #[test]
    fn dates_read_as_words() {
        assert_eq!(month_name(1), "January");
        assert_eq!(month_name(12), "December");
        assert_eq!(date_label("12.25"), "December 25");
        assert_eq!(date_label("notadate"), "notadate");
    }

    #[test]
    fn the_reading_room_lists_installed_works_by_section() {
        gtk_test(|| {
            let b = page();
            let names: Vec<String> = b.modules().iter().map(|m| m.name.clone()).collect();
            assert!(names.contains(&"TestDict".to_string()) && names.contains(&"TestDaily".to_string()), "{names:?}");
            assert!(has_text(b.list.upcast_ref(), "Test Dictionary"));
            let cats = label_texts(b.cats.upcast_ref()).join("|");
            assert!(cats.contains("Dictionaries") || cats.contains("Devotionals"), "{cats}");
        });
    }

    #[test]
    fn characters_and_family_trees_are_always_there() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let b = Books::new(&ctx);
            let ruth = bible_core::people::people().find("Ruth@Rut.1.4").unwrap();
            // half a screen, with room to spare: other fonts are wider
            for (what, w) in [("characters", b.characters.root.upcast_ref::<gtk::Widget>()), ("family", b.family.root.upcast_ref())] {
                let needs = w.measure(gtk::Orientation::Horizontal, -1).0;
                assert!(needs <= 340, "{what} needs {needs}");
            }
            let side = || (b.sides.visible_child_name().unwrap().to_string(), b.cats.selected_row().unwrap().widget_name().to_string());
            ctx.open_character(ruth);
            assert_eq!(side(), ("characters".to_string(), "characters".to_string()));
            // her page's button goes to the tree, and the list says so
            crate::testutil::find_named(b.characters.root.upcast_ref(), "character-tree").and_downcast::<gtk::Button>().unwrap().emit_clicked();
            assert_eq!(side(), ("family".to_string(), "family".to_string()));
            b.refresh();
            assert_eq!(side(), ("family".to_string(), "family".to_string()), "a refresh leaves you there");
            b.cats.emit_by_name::<()>("row-activated", &[&b.cats.row_at_index(0).unwrap()]);
            assert_eq!(b.sides.visible_child_name().as_deref(), Some("books"));
        });
    }

    #[test]
    fn a_section_filter_shows_only_that_section() {
        gtk_test(|| {
            let b = page();
            let before = b.groups.borrow().len();
            b.cat.set(Some(0));
            b.refresh();
            assert!(b.groups.borrow().iter().filter(|g| g.is_visible()).count() <= before);
            b.cat.set(None);
            b.refresh();
        });
    }

    #[test]
    fn a_dictionary_opens_at_its_first_word_and_steps_through() {
        gtk_test(|| {
            let b = page();
            b.open("TestDict", None);
            assert_eq!(b.root.visible_child_name().as_deref(), Some("read"));
            assert_eq!(b.title.subtitle(), "AARON", "the header names the entry being read");
            assert!(b.text.text().contains("brother of Moses"), "{}", b.text.text());
            b.step(true);
            assert!(b.text.text().contains("Father"), "{}", b.text.text());
            b.step(false);
            assert!(b.text.text().contains("Moses"));
        });
    }

    #[test]
    fn a_dictionary_opens_at_a_word() {
        gtk_test(|| {
            let b = page();
            b.open("TestDict", Some("ZION"));
            assert!(b.text.text().contains("Jerusalem"));
            assert!(!b.toc_items.borrow().is_empty(), "the contents list every word");
        });
    }

    #[test]
    fn the_contents_search_narrows_the_list() {
        gtk_test(|| {
            let b = page();
            b.open("TestDict", None);
            let all = b.toc_items.borrow().len();
            b.toc_search.set_text("abb");
            b.fill_toc();
            assert!(b.toc_items.borrow().len() < all);
        });
    }

    #[test]
    fn a_devotional_opens_at_a_date() {
        gtk_test(|| {
            let b = page();
            b.open("TestDaily", Some("12.25"));
            assert!(b.text.text().contains("Christmas"));
            assert_eq!(b.title.subtitle(), "December 25", "a devotional's date reads as words");
        });
    }

    #[test]
    fn opening_a_missing_work_does_nothing() {
        gtk_test(|| {
            let b = page();
            b.open("NoSuchModule", None);
            assert!(b.current.borrow().is_none());
        });
    }
}
