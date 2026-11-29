//! The verse map: the whole Bible as one box, each book a bordered block of
//! its verses, zooming from the whole Bible down to readable text. Highlight
//! a word or phrase and see the cross-references between its verses as
//! threads in the accent colour; click a book to see its connections.
//! Design and limits: docs/ARCH-verse-map.md.

use crate::crossrefs_data::{chapters, load_or_compute, VLink};
use crate::ctx::{page, Ctx, Section};
use crate::versemap_data::{layout, layout_columns, links_between, links_of_range, locate, mark_refs, theme_refs, topical_sources, Block, MAP_H, MAP_W};
use adw::prelude::*;
use gtk::{gio, glib};
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::{Rc, Weak};

/// At most this many threads are drawn; the info line says how many more.
const MAX_WIRES: usize = 2000;
/// A verse's words show once its cell is this wide on screen.
const TEXT_FROM: f64 = 60.0;
/// Deepest zoom: a verse's cell is large enough to read.
const MAX_ZOOM: f64 = 400.0;

pub struct VerseMap {
    ctx: Rc<Ctx>,
    root: adw::ToolbarView,
    area: gtk::DrawingArea,
    search: gtk::SearchEntry,
    info: gtk::Label,
    /// a hidden label styled with the accent colour, read when drawing
    accent: gtk::Label,
    chapters: RefCell<Vec<(String, u16, u16)>>,
    blocks: RefCell<Vec<Block>>,
    links: RefCell<Vec<VLink>>,
    marked: RefCell<HashSet<(u16, u16)>>,
    wires: RefCell<Vec<VLink>>,
    picked: Cell<Option<usize>>,
    /// zoom (1 = whole Bible) and the map point at the centre of the view
    zoom: Cell<f64>,
    centre: Cell<(f64, f64)>,
    loaded_for: RefCell<String>,
    /// which Bible to map, as in the rainbow's header
    ver_dd: gtk::DropDown,
    ver_names: RefCell<Vec<String>>,
    ver_filling: Cell<bool>,
    /// themes from topical indexes: the source menu, the topic list and its filter
    theme_src: gtk::DropDown,
    theme_srcs: RefCell<Vec<std::sync::Arc<bible_sword::Module>>>,
    theme_find: gtk::SearchEntry,
    theme_list: gtk::ListBox,
    theme_keys: RefCell<Vec<String>>,
    theme_empty: gtk::Box,
    /// books as pages (blocks packed in rows) or as columns side by side
    columns: Cell<bool>,
    /// the theme shown now: (source description, topic)
    theme: RefCell<Option<(String, String)>>,
    me: RefCell<Weak<VerseMap>>,
}

impl VerseMap {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<VerseMap> {
        let area = gtk::DrawingArea::builder().hexpand(true).vexpand(true).build();
        let info = gtk::Label::builder().xalign(0.0).wrap(true).css_classes(["dim-label"]).build();
        let sources = gtk::Label::builder()
            .xalign(0.0)
            .wrap(true)
            .css_classes(["dim-label", "caption"])
            .label(crate::i18n::t("Text: your reading Bible · Cross-references: OpenBible.info, CC BY 4.0, from the Treasury of Scripture Knowledge · Themes: the topical index you choose").as_str())
            .build();
        let foot = gtk::Box::new(gtk::Orientation::Vertical, 2);
        foot.set_margin_start(12);
        foot.set_margin_end(12);
        foot.set_margin_bottom(8);
        foot.append(&info);
        foot.append(&sources);
        let accent = gtk::Label::new(None);
        accent.add_css_class("accent");
        accent.set_visible(false);
        let body = gtk::Box::new(gtk::Orientation::Vertical, 6);
        body.append(&area);
        body.append(&foot);
        body.append(&accent);
        let (root, hb) = page(ctx, "Verse map", "", &body);
        let search = gtk::SearchEntry::builder()
            .placeholder_text(crate::i18n::t("Highlight a word or phrase").as_str())
            .width_chars(22)
            .build();
        let back = gtk::Button::from_icon_name("go-previous-symbolic");
        back.set_tooltip_text(Some(crate::i18n::t("Back to the other cross-reference views").as_str()));
        let c = ctx.clone();
        back.connect_clicked(move |_| c.go("crossrefs"));
        hb.pack_start(&back);
        let ver_dd = gtk::DropDown::from_strings(&[]);
        ver_dd.set_tooltip_text(Some(crate::i18n::t("Bible version").as_str()));
        hb.pack_start(&ver_dd);
        hb.pack_start(&search);
        // themes: pick a topical index and a topic
        let theme_src = gtk::DropDown::from_strings(&[]);
        let theme_find = gtk::SearchEntry::builder().placeholder_text(crate::i18n::t("Find a theme").as_str()).build();
        let theme_list = gtk::ListBox::new();
        theme_list.add_css_class("navigation-sidebar");
        let theme_sc = gtk::ScrolledWindow::builder().child(&theme_list).min_content_height(320).hscrollbar_policy(gtk::PolicyType::Never).build();
        let theme_empty = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let note = gtk::Label::builder()
            .label(crate::i18n::t("Themes come from topical indexes such as Nave's Topical Bible and Torrey's Topical Textbook. Download one from Downloads, under Dictionaries.").as_str())
            .wrap(true)
            .max_width_chars(34)
            .xalign(0.0)
            .build();
        let to_dl = gtk::Button::builder().label(crate::i18n::t("Open Downloads").as_str()).css_classes(["pill"]).build();
        let c = ctx.clone();
        to_dl.connect_clicked(move |_| c.go("library"));
        theme_empty.append(&note);
        theme_empty.append(&to_dl);
        let tbox = gtk::Box::new(gtk::Orientation::Vertical, 8);
        tbox.set_size_request(300, -1);
        for w in [theme_src.clone().upcast::<gtk::Widget>(), theme_find.clone().upcast(), theme_sc.upcast(), theme_empty.clone().upcast()] {
            tbox.append(&w);
        }
        let themes_btn = gtk::MenuButton::builder()
            .label(crate::i18n::t("Themes").as_str())
            .popover(&gtk::Popover::builder().child(&tbox).build())
            .build();
        hb.pack_start(&themes_btn);
        let zout = gtk::Button::from_icon_name("zoom-out-symbolic");
        let zfit = gtk::Button::from_icon_name("zoom-fit-best-symbolic");
        let zin = gtk::Button::from_icon_name("zoom-in-symbolic");
        zfit.set_tooltip_text(Some(crate::i18n::t("Whole Bible").as_str()));
        let zoom_box = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        zoom_box.add_css_class("linked");
        for b in [&zout, &zfit, &zin] {
            zoom_box.append(b);
        }
        hb.pack_end(&zoom_box);
        let pages_b = gtk::ToggleButton::builder().label(crate::i18n::t("Pages").as_str()).active(true).build();
        let cols_b = gtk::ToggleButton::builder().label(crate::i18n::t("Columns").as_str()).group(&pages_b).build();
        let lay_box = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        lay_box.add_css_class("linked");
        lay_box.append(&pages_b);
        lay_box.append(&cols_b);
        hb.pack_end(&lay_box);
        let v = Rc::new(VerseMap {
            ctx: ctx.clone(),
            root,
            area,
            search,
            info,
            accent,
            chapters: RefCell::new(vec![]),
            blocks: RefCell::new(vec![]),
            links: RefCell::new(vec![]),
            marked: RefCell::new(HashSet::new()),
            wires: RefCell::new(vec![]),
            picked: Cell::new(None),
            zoom: Cell::new(1.0),
            centre: Cell::new((MAP_W / 2.0, MAP_H / 2.0)),
            loaded_for: RefCell::new(String::new()),
            ver_dd: ver_dd.clone(),
            ver_names: RefCell::new(vec![]),
            ver_filling: Cell::new(false),
            theme_src,
            theme_srcs: RefCell::new(vec![]),
            theme_find,
            theme_list,
            theme_keys: RefCell::new(vec![]),
            theme_empty,
            columns: Cell::new(false),
            theme: RefCell::new(None),
            me: RefCell::new(Weak::new()),
        });
        *v.me.borrow_mut() = Rc::downgrade(&v);
        let w = Rc::downgrade(&v);
        v.area.set_draw_func(move |_, cr, width, height| {
            if let Some(v) = w.upgrade() {
                v.draw(cr, width as f64, height as f64);
            }
        });
        for (b, f) in [(&zin, 2.0), (&zout, 0.5)] {
            let w = Rc::downgrade(&v);
            b.connect_clicked(move |_| {
                if let Some(v) = w.upgrade() {
                    v.zoom_by(f, None);
                }
            });
        }
        let w = Rc::downgrade(&v);
        zfit.connect_clicked(move |_| {
            if let Some(v) = w.upgrade() {
                v.reset();
            }
        });
        let w = Rc::downgrade(&v);
        v.search.connect_search_changed(move |_| {
            if let Some(v) = w.upgrade() {
                v.find();
            }
        });
        let w = Rc::downgrade(&v);
        v.ver_dd.connect_selected_notify(move |d| {
            let Some(v) = w.upgrade() else { return };
            if v.ver_filling.get() {
                return;
            }
            let Some(name) = v.ver_names.borrow().get(d.selected() as usize).cloned() else { return };
            v.ctx.config.borrow_mut().bible = name;
            v.ctx.save_config();
            // reload after the menu's own handler returns (changing things inside it can hang GTK)
            let w = Rc::downgrade(&v);
            glib::idle_add_local_once(move || {
                if let Some(v) = w.upgrade() {
                    v.load();
                }
            });
        });
        let w = Rc::downgrade(&v);
        cols_b.connect_toggled(move |b| {
            if let Some(v) = w.upgrade() {
                v.set_columns(b.is_active());
            }
        });
        let w = Rc::downgrade(&v);
        v.theme_src.connect_selected_notify(move |_| {
            if let Some(v) = w.upgrade() {
                v.fill_themes();
            }
        });
        let w = Rc::downgrade(&v);
        v.theme_find.connect_search_changed(move |_| {
            if let Some(v) = w.upgrade() {
                v.fill_themes();
            }
        });
        let w = Rc::downgrade(&v);
        v.theme_list.connect_row_activated(move |_, row| {
            let Some(v) = w.upgrade() else { return };
            let key = v.theme_keys.borrow().get(row.index() as usize).cloned();
            if let Some(k) = key {
                v.show_theme(&k);
            }
        });
        v.connect_input();
        v
    }

    /// Lay the books out as pages or as columns; what's marked stays marked.
    fn set_columns(&self, on: bool) {
        self.columns.set(on);
        let chs = self.chapters.borrow().clone();
        *self.blocks.borrow_mut() = if on { layout_columns(&chs) } else { layout(&chs) };
        self.reset();
    }

    /// The installed topical indexes in the source menu.
    fn fill_sources(&self) {
        let srcs = topical_sources(&self.ctx.lib());
        let labels: Vec<String> = srcs.iter().map(|m| m.description().to_string()).collect();
        let lab: Vec<&str> = labels.iter().map(|s| s.as_str()).collect();
        self.theme_src.set_model(Some(&gtk::StringList::new(&lab)));
        let none = srcs.is_empty();
        *self.theme_srcs.borrow_mut() = srcs;
        self.theme_empty.set_visible(none);
        self.theme_src.set_visible(!none);
        self.theme_find.set_visible(!none);
        self.fill_themes();
    }

    /// The chosen source's topics, filtered by the search, at most 300.
    fn fill_themes(&self) {
        while let Some(c) = self.theme_list.first_child() {
            self.theme_list.remove(&c);
        }
        let Some(m) = self.theme_srcs.borrow().get(self.theme_src.selected() as usize).cloned() else {
            self.theme_keys.borrow_mut().clear();
            return;
        };
        let Some(ld) = m.ld() else { return };
        let q = self.theme_find.text().to_lowercase();
        let keys: Vec<String> = ld.keys().filter(|k| q.is_empty() || k.to_lowercase().contains(&q)).take(300).map(String::from).collect();
        for k in &keys {
            let l = gtk::Label::builder().label(k).xalign(0.0).build();
            self.theme_list.append(&l);
        }
        *self.theme_keys.borrow_mut() = keys;
    }

    /// Highlight a topic's verses, from the chosen source, and thread them.
    fn show_theme(&self, key: &str) {
        let Some(m) = self.theme_srcs.borrow().get(self.theme_src.selected() as usize).cloned() else { return };
        let Some((_, raw)) = m.ld().and_then(|ld| ld.get(key)) else { return };
        let refs = theme_refs(&raw, m.source_type());
        let marked = mark_refs(&self.chapters.borrow(), &refs);
        *self.wires.borrow_mut() = links_between(&self.links.borrow(), &marked);
        *self.marked.borrow_mut() = marked;
        *self.theme.borrow_mut() = Some((m.description().to_string(), key.to_string()));
        self.picked.set(None);
        self.describe();
        self.area.queue_draw();
    }

    /// The installed Bibles in the version menu, the reading one chosen.
    fn fill_versions(&self) {
        let lib = self.ctx.lib();
        let mut bibles: Vec<_> = lib.of_kind(bible_sword::Kind::Bible).into_iter().filter(|m| m.is_readable()).collect();
        bibles.sort_by_key(|m| m.abbreviation().to_lowercase());
        let names: Vec<String> = bibles.iter().map(|m| m.name.clone()).collect();
        let current = self.ctx.config.borrow().bible.clone();
        self.ver_filling.set(true);
        if *self.ver_names.borrow() != names {
            let labels: Vec<String> = bibles.iter().map(|m| m.abbreviation()).collect();
            let lab: Vec<&str> = labels.iter().map(|s| s.as_str()).collect();
            self.ver_dd.set_model(Some(&gtk::StringList::new(&lab)));
            *self.ver_names.borrow_mut() = names.clone();
        }
        if let Some(i) = names.iter().position(|n| *n == current) {
            self.ver_dd.set_selected(i as u32);
        }
        self.ver_filling.set(false);
    }

    fn connect_input(self: &Rc<Self>) {
        let scroll = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
        let w = Rc::downgrade(self);
        scroll.connect_scroll(move |c, _, dy| {
            let Some(v) = w.upgrade() else { return glib::Propagation::Proceed };
            let at = c.current_event().and_then(|e| e.position());
            // in proportion to the scroll, so touchpads' small steps zoom smoothly
            v.zoom_by(1.2f64.powf(-dy.clamp(-5.0, 5.0)), at);
            glib::Propagation::Stop
        });
        self.area.add_controller(scroll);
        let drag = gtk::GestureDrag::new();
        let start = Rc::new(Cell::new((0.0, 0.0)));
        let (w, s) = (Rc::downgrade(self), start.clone());
        drag.connect_drag_begin(move |_, _, _| {
            if let Some(v) = w.upgrade() {
                s.set(v.centre.get());
            }
        });
        let w = Rc::downgrade(self);
        drag.connect_drag_update(move |_, dx, dy| {
            let Some(v) = w.upgrade() else { return };
            let s = v.scale();
            let (cx, cy) = start.get();
            v.centre.set(v.clamp_centre(cx - dx / s, cy - dy / s));
            v.area.queue_draw();
        });
        self.area.add_controller(drag);
        let click = gtk::GestureClick::new();
        let w = Rc::downgrade(self);
        click.connect_released(move |_, n, x, y| {
            let Some(v) = w.upgrade() else { return };
            let (mx, my) = v.to_map(x, y);
            if n == 2 {
                v.open_at(mx, my);
            } else {
                v.pick_at(mx, my);
            }
        });
        self.area.add_controller(click);
    }

    /// Load this Bible's chapters and links off the main thread.
    fn load(&self) {
        let Some(m) = self.ctx.bible() else {
            self.info.set_text(&crate::i18n::t("Install a Bible in Downloads to see the verse map."));
            return;
        };
        if *self.loaded_for.borrow() == m.name {
            return;
        }
        *self.loaded_for.borrow_mut() = m.name.clone();
        self.info.set_text(&crate::i18n::t("Laying out every verse…"));
        let w = self.me.borrow().clone();
        glib::spawn_future_local(async move {
            let res = gio::spawn_blocking(move || {
                let chs = chapters(&m);
                let (links, _) = load_or_compute(&m);
                (chs, links)
            })
            .await;
            let (Some(v), Ok((chs, links))) = (w.upgrade(), res) else { return };
            v.set_data(chs, links);
        });
    }

    /// Use these chapters and links (also how tests fill the map).
    fn set_data(&self, chs: Vec<(String, u16, u16)>, links: Vec<VLink>) {
        *self.blocks.borrow_mut() = if self.columns.get() { layout_columns(&chs) } else { layout(&chs) };
        *self.chapters.borrow_mut() = chs;
        *self.links.borrow_mut() = links;
        // screenshots and tests: BIBLE_APP_VERSEMAP_FIND=<word>,
        // BIBLE_APP_VERSEMAP_ZOOM="<zoom> <x> <y>" (map units)
        if let Ok(q) = std::env::var("BIBLE_APP_VERSEMAP_FIND") {
            self.search.set_text(&q);
        }
        if let Ok(z) = std::env::var("BIBLE_APP_VERSEMAP_ZOOM") {
            let p: Vec<f64> = z.split_whitespace().filter_map(|x| x.parse().ok()).collect();
            if let [zz, x, y] = p[..] {
                self.zoom.set(zz.clamp(1.0, MAX_ZOOM));
                self.centre.set(self.clamp_centre(x, y));
            }
        }
        self.find();
    }

    /// Mark the verses containing the search text, and thread their links.
    fn find(&self) {
        *self.theme.borrow_mut() = None;
        let q = self.search.text().trim().to_lowercase();
        let mut marked = HashSet::new();
        if q.chars().count() >= 3 {
            if let Some(m) = self.ctx.bible() {
                for (i, (b, c, n)) in self.chapters.borrow().iter().enumerate() {
                    for vv in 1..=*n {
                        if m.verse_plain(b, *c, vv).is_some_and(|t| t.to_lowercase().contains(&q)) {
                            marked.insert((i as u16, vv));
                        }
                    }
                }
            }
        }
        *self.wires.borrow_mut() = links_between(&self.links.borrow(), &marked);
        *self.marked.borrow_mut() = marked;
        self.picked.set(None);
        self.describe();
        self.area.queue_draw();
    }

    fn describe(&self) {
        let blocks = self.blocks.borrow();
        let text = if let Some(i) = self.picked.get() {
            let b = &blocks[i];
            format!("{}: {} links to other books · click elsewhere to clear", bible_core::refs::Ref::new(&b.book, 1, 0).book_name(), self.wires.borrow().len())
        } else if let Some((src, key)) = self.theme.borrow().clone() {
            format!("{key} ({src}): {} verses, {} cross-references between them", self.marked.borrow().len(), self.wires.borrow().len())
        } else if !self.marked.borrow().is_empty() {
            let w = self.wires.borrow().len();
            let more = if w > MAX_WIRES { format!(" (showing {MAX_WIRES})") } else { String::new() };
            format!("“{}”: {} verses, {} cross-references between them{}", self.search.text(), self.marked.borrow().len(), w, more)
        } else if blocks.is_empty() {
            String::new()
        } else {
            crate::i18n::t("Scroll to zoom, drag to move. Type a word to highlight it, or click a book to see its connections; double-click a verse to read it.")
        };
        self.info.set_text(&text);
    }

    /// Map units to screen pixels.
    fn scale(&self) -> f64 {
        let (w, h) = (self.area.width().max(1) as f64, self.area.height().max(1) as f64);
        (w / MAP_W).min(h / MAP_H) * self.zoom.get()
    }

    fn origin(&self) -> (f64, f64) {
        let s = self.scale();
        let (cx, cy) = self.centre.get();
        (cx - self.area.width() as f64 / 2.0 / s, cy - self.area.height() as f64 / 2.0 / s)
    }

    fn to_map(&self, x: f64, y: f64) -> (f64, f64) {
        let (ox, oy) = self.origin();
        let s = self.scale();
        (ox + x / s, oy + y / s)
    }

    fn clamp_centre(&self, x: f64, y: f64) -> (f64, f64) {
        (x.clamp(0.0, MAP_W), y.clamp(0.0, MAP_H))
    }

    fn zoom_by(&self, f: f64, at: Option<(f64, f64)>) {
        let before = at.map(|(x, y)| self.to_map(x, y));
        self.zoom.set((self.zoom.get() * f).clamp(1.0, MAX_ZOOM));
        if let (Some((mx, my)), Some((x, y))) = (before, at) {
            // keep the point under the pointer where it was
            let s = self.scale();
            let (w, h) = (self.area.width() as f64, self.area.height() as f64);
            self.centre.set(self.clamp_centre(mx - (x - w / 2.0) / s, my - (y - h / 2.0) / s));
        }
        if self.zoom.get() == 1.0 {
            self.centre.set((MAP_W / 2.0, MAP_H / 2.0));
        }
        self.area.queue_draw();
    }

    fn reset(&self) {
        self.zoom.set(1.0);
        self.centre.set((MAP_W / 2.0, MAP_H / 2.0));
        self.area.queue_draw();
    }

    fn block_at(&self, mx: f64, my: f64) -> Option<usize> {
        self.blocks.borrow().iter().position(|b| mx >= b.x && mx < b.x + b.w && my >= b.y && my < b.y + b.h)
    }

    /// Click a book: show its links to other books; click it again or
    /// outside to go back to the search's threads.
    fn pick_at(&self, mx: f64, my: f64) {
        let hit = self.block_at(mx, my);
        if hit.is_none() || hit == self.picked.get() {
            self.find();
            return;
        }
        let i = hit.unwrap();
        let (from, to) = {
            let b = &self.blocks.borrow()[i];
            (b.first_ch as u16, (b.first_ch + b.verses.len() - 1) as u16)
        };
        let own = |c: u16| (from..=to).contains(&c);
        let wires: Vec<VLink> = links_of_range(&self.links.borrow(), from, to).into_iter().filter(|l| !(own(l[0]) && own(l[2]))).collect();
        *self.wires.borrow_mut() = wires;
        self.picked.set(Some(i));
        self.describe();
        self.area.queue_draw();
    }

    fn open_at(&self, mx: f64, my: f64) {
        let Some(i) = self.block_at(mx, my) else { return };
        let b = self.blocks.borrow()[i].clone();
        if let Some((c, v)) = b.verse_at(mx, my) {
            self.ctx.open_ref(&bible_core::refs::Ref::new(&b.book, c as u16, v));
        }
    }

    /// The centre of a verse's cell, in map units.
    fn spot(&self, ch: u16, v: u16) -> Option<(f64, f64)> {
        let blocks = self.blocks.borrow();
        let (b, c) = locate(&blocks, ch as usize)?;
        let (x, y, w, h) = b.cell(c, v)?;
        Some((x + w / 2.0, y + h / 2.0))
    }

    fn draw(&self, cr: &gtk::cairo::Context, w: f64, h: f64) {
        let s = self.scale();
        let (ox, oy) = self.origin();
        let (vx0, vy0, vx1, vy1) = (ox, oy, ox + w / s, oy + h / s);
        let fg = self.area.color();
        let accent = self.accent.color();
        let sx = |x: f64| (x - ox) * s;
        let sy = |y: f64| (y - oy) * s;
        let blocks = self.blocks.borrow();
        let marked = self.marked.borrow();
        let pango_ctx = pangocairo::functions::create_context(cr);
        for (bi, b) in blocks.iter().enumerate() {
            // only what's on screen
            if b.x > vx1 || b.x + b.w < vx0 || b.y > vy1 || b.y + b.h < vy0 {
                continue;
            }
            let (x, y, bw, bh) = (sx(b.x), sy(b.y), b.w * s, b.h * s);
            cr.set_source_rgba(fg.red() as f64, fg.green() as f64, fg.blue() as f64, 0.07);
            cr.rectangle(x, y, bw, bh);
            let _ = cr.fill();
            let picked = self.picked.get() == Some(bi);
            cr.set_source_rgba(fg.red() as f64, fg.green() as f64, fg.blue() as f64, if picked { 0.9 } else { 0.35 });
            cr.set_line_width(if picked { 2.0 } else { 1.0 });
            cr.rectangle(x + 0.5, y + 0.5, bw - 1.0, bh - 1.0);
            let _ = cr.stroke();
            if bw >= 40.0 {
                let name = bible_core::refs::Ref::new(&b.book, 1, 0).book_name();
                let fs = (bw / name.chars().count().max(1) as f64 * 1.5).min(14.0 * s.sqrt().min(3.0)).max(7.0);
                cr.set_source_rgba(fg.red() as f64, fg.green() as f64, fg.blue() as f64, 0.95);
                cr.set_font_size(fs);
                cr.move_to(x + 4.0, y + fs + 1.0);
                let _ = cr.show_text(&name);
            } else if bw >= 6.0 {
                // narrow books: the short name runs up the block
                cr.save().ok();
                cr.set_source_rgba(fg.red() as f64, fg.green() as f64, fg.blue() as f64, 0.9);
                cr.set_font_size((bw - 2.0).min(11.0));
                cr.move_to(x + bw / 2.0 + (bw - 2.0).min(11.0) / 3.0, y + bh - 4.0);
                cr.rotate(-std::f64::consts::FRAC_PI_2);
                let _ = cr.show_text(&b.book);
                cr.restore().ok();
            }
            // the text: grey lines from afar, the words when a cell is big enough
            let (lines, per_line) = b.grid();
            let (ix, iy, iw, ih) = b.inner();
            let line_h = ih / lines as f64 * s;
            let cell_w = iw / per_line as f64 * s;
            if line_h >= 2.0 && cell_w < TEXT_FROM {
                cr.set_source_rgba(fg.red() as f64, fg.green() as f64, fg.blue() as f64, 0.18);
                for li in 0..lines {
                    let ly = sy(iy) + li as f64 * line_h;
                    if ly < -line_h || ly > h {
                        continue;
                    }
                    cr.rectangle(sx(ix), ly + line_h * 0.3, iw * s, (line_h * 0.4).max(0.6));
                }
                let _ = cr.fill();
            }
            for (c, &n) in b.verses.iter().enumerate() {
                let ch = (b.first_ch + c) as u16;
                for vv in 1..=n {
                    let hit = marked.contains(&(ch, vv));
                    if !hit && cell_w < TEXT_FROM {
                        continue;
                    }
                    let Some((cx, cy, cw, chh)) = b.cell(c + 1, vv) else { continue };
                    let (px, py, pw, ph) = (sx(cx), sy(cy), cw * s, chh * s);
                    if px > w || py > h || px + pw < 0.0 || py + ph < 0.0 {
                        continue;
                    }
                    if hit {
                        cr.set_source_rgba(0.95, 0.76, 0.31, 0.85);
                        cr.rectangle(px, py, pw.max(1.5), ph.max(1.5));
                        let _ = cr.fill();
                    }
                    if cell_w >= TEXT_FROM {
                        self.verse_text(cr, &pango_ctx, &b.book, c as u16 + 1, vv, (px, py, pw, ph), &fg);
                    }
                }
            }
        }
        // threads, in the accent colour
        let wires = self.wires.borrow();
        cr.set_source_rgba(accent.red() as f64, accent.green() as f64, accent.blue() as f64, if self.picked.get().is_some() { 0.25 } else { 0.7 });
        cr.set_line_width(1.2);
        for l in wires.iter().take(MAX_WIRES) {
            let (Some((x1, y1)), Some((x2, y2))) = (self.spot(l[0], l[1]), self.spot(l[2], l[3])) else { continue };
            let (x1, y1, x2, y2) = (sx(x1), sy(y1), sx(x2), sy(y2));
            let dx = ((x2 - x1).abs() * 0.4).max(24.0);
            cr.move_to(x1, y1);
            cr.curve_to(x1 + dx, y1, x2 - dx, y2, x2, y2);
            let _ = cr.stroke();
        }
    }

    /// One verse's words, wrapped inside its cell.
    #[allow(clippy::too_many_arguments)]
    fn verse_text(&self, cr: &gtk::cairo::Context, pc: &gtk::pango::Context, book: &str, c: u16, v: u16, r: (f64, f64, f64, f64), fg: &gtk::gdk::RGBA) {
        let Some(m) = self.ctx.bible() else { return };
        let text = m.verse_plain(book, c, v).unwrap_or_default();
        let layout = gtk::pango::Layout::new(pc);
        let mut font = gtk::pango::FontDescription::from_string("Serif");
        // a size that fills the cell with this verse's words
        // one size for every verse (a typical verse's length), so the page reads evenly
        let chars = 150.0;
        let size = ((r.2 - 8.0).max(1.0) * (r.3 - 6.0).max(1.0) / (chars * 0.5 * 1.35)).sqrt();
        font.set_absolute_size(size.clamp(4.0, 22.0) * gtk::pango::SCALE as f64);
        layout.set_font_description(Some(&font));
        layout.set_width(((r.2 - 8.0).max(10.0) * gtk::pango::SCALE as f64) as i32);
        layout.set_height(((r.3 - 6.0).max(10.0) * gtk::pango::SCALE as f64) as i32);
        layout.set_ellipsize(gtk::pango::EllipsizeMode::End);
        layout.set_text(&format!("{v} {}", text.trim()));
        cr.set_source_rgba(fg.red() as f64, fg.green() as f64, fg.blue() as f64, 0.9);
        cr.move_to(r.0 + 4.0, r.1 + 3.0);
        pangocairo::functions::show_layout(cr, &layout);
    }
}

impl Section for VerseMap {
    fn id(&self) -> &'static str {
        "versemap"
    }
    fn title(&self) -> &'static str {
        crate::i18n::ts("Verse map")
    }
    fn icon(&self) -> &'static str {
        "view-grid-symbolic"
    }
    fn widget(&self) -> gtk::Widget {
        self.root.clone().upcast()
    }
    fn shown(&self) {
        self.fill_versions();
        self.fill_sources();
        self.load();
    }
    /// Opened from the cross-reference views' menu, not the sidebar.
    fn in_sidebar(&self) -> bool {
        false
    }
    fn refresh(&self) {
        self.loaded_for.borrow_mut().clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{gtk_test, in_window, pump};

    fn map() -> Option<Rc<VerseMap>> {
        let ctx = crate::testutil::ctx();
        let m = ctx.bible()?;
        let v = VerseMap::new(&ctx);
        std::mem::forget(in_window(&v.root));
        let (links, _) = load_or_compute(&m);
        v.set_data(chapters(&m), links);
        pump();
        Some(v)
    }

    fn paint(v: &VerseMap) {
        let surface = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, 1000, 640).unwrap();
        let cr = gtk::cairo::Context::new(&surface).unwrap();
        v.draw(&cr, 1000.0, 640.0);
    }

    #[test]
    fn the_whole_bible_lays_out_and_draws() {
        gtk_test(|| {
            let Some(v) = map() else { return };
            assert_eq!(v.blocks.borrow().len(), 66);
            paint(&v);
        });
    }

    #[test]
    fn a_word_marks_its_verses_and_threads_their_links() {
        gtk_test(|| {
            let Some(v) = map() else { return };
            v.search.set_text("lamb");
            v.find();
            assert!(v.marked.borrow().len() > 50, "{}", v.marked.borrow().len());
            assert!(!v.wires.borrow().is_empty());
            assert!(v.info.text().contains("verses"));
            paint(&v);
        });
    }

    #[test]
    fn zoom_goes_from_the_whole_bible_to_readable_verses_and_back() {
        gtk_test(|| {
            let Some(v) = map() else { return };
            for _ in 0..12 {
                v.zoom_by(2.0, None);
            }
            assert_eq!(v.zoom.get(), MAX_ZOOM);
            paint(&v); // draws verse text, only for what's on screen
            v.reset();
            assert_eq!(v.zoom.get(), 1.0);
            v.zoom_by(0.5, None);
            assert_eq!(v.zoom.get(), 1.0, "never smaller than the whole Bible");
        });
    }

    #[test]
    fn clicking_a_book_shows_its_connections() {
        gtk_test(|| {
            let Some(v) = map() else { return };
            let (x, y) = {
                let b = v.blocks.borrow().iter().find(|b| b.book == "Isa").cloned().unwrap();
                (b.x + b.w / 2.0, b.y + b.h / 2.0)
            };
            v.pick_at(x, y);
            assert!(v.picked.get().is_some());
            assert!(v.wires.borrow().len() > 100);
            v.pick_at(x, y);
            assert!(v.picked.get().is_none(), "clicking it again clears");
        });
    }

    #[test]
    fn screen_and_map_points_convert_both_ways() {
        gtk_test(|| {
            let Some(v) = map() else { return };
            v.zoom_by(3.0, Some((200.0, 150.0)));
            let (mx, my) = v.to_map(200.0, 150.0);
            let (ox, oy) = v.origin();
            let s = v.scale();
            assert!(((mx - ox) * s - 200.0).abs() < 0.01 && ((my - oy) * s - 150.0).abs() < 0.01);
        });
    }

    #[test]
    fn it_opens_from_the_cross_reference_views_not_the_sidebar() {
        gtk_test(|| {
            let v = VerseMap::new(&crate::testutil::ctx());
            assert!(!v.in_sidebar());
            assert!(crate::testutil::button(v.root.upcast_ref(), "Back to the other").is_some());
        });
    }

    #[test]
    fn the_version_menu_lists_bibles_and_switches_the_map() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let v = VerseMap::new(&ctx);
            v.fill_versions();
            let names = v.ver_names.borrow().clone();
            if names.len() < 2 {
                return;
            }
            let other = (v.ver_dd.selected() as usize + 1) % names.len();
            v.ver_dd.set_selected(other as u32);
            assert_eq!(ctx.config.borrow().bible, names[other]);
        });
    }

    #[test]
    fn without_a_topical_index_themes_point_to_downloads() {
        gtk_test(|| {
            let v = VerseMap::new(&crate::testutil::ctx());
            v.fill_sources();
            if v.theme_srcs.borrow().is_empty() {
                assert!(v.theme_empty.is_visible());
                assert!(crate::testutil::button(v.theme_empty.upcast_ref(), "Open Downloads").is_some());
            }
        });
    }

    #[test]
    fn a_theme_from_a_topical_index_marks_its_verses() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx_with_books();
            let Some(m) = ctx.bible() else { return };
            let v = VerseMap::new(&ctx);
            let (links, _) = load_or_compute(&m);
            v.set_data(chapters(&m), links);
            v.fill_sources();
            let i = v.theme_srcs.borrow().iter().position(|m| m.name == "TestNave").expect("the test index is offered");
            v.theme_src.set_selected(i as u32);
            v.theme_find.set_text("trin");
            v.fill_themes();
            assert_eq!(v.theme_keys.borrow().as_slice(), ["TRINITY"]);
            v.show_theme("TRINITY");
            assert_eq!(v.marked.borrow().len(), 3, "Gen 1:26, Matt 28:19, 2 Cor 13:14");
            assert!(v.info.text().starts_with("TRINITY (Test Topical Bible)"), "{}", v.info.text());
        });
    }

    #[test]
    fn pages_and_columns_both_draw_and_keep_what_is_marked() {
        gtk_test(|| {
            let Some(v) = map() else { return };
            v.search.set_text("lamb");
            v.find();
            let marked = v.marked.borrow().len();
            v.set_columns(true);
            assert!(v.blocks.borrow().windows(2).all(|w| w[0].x < w[1].x), "side by side");
            assert_eq!(v.marked.borrow().len(), marked);
            paint(&v);
            v.set_columns(false);
            paint(&v);
        });
    }
}

