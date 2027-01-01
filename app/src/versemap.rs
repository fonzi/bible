//! The verse map: the whole Bible as one box, each book a bordered block of
//! its verses, zooming from the whole Bible down to readable text. Highlight
//! a word or phrase and see the cross-references between its verses as
//! threads in the accent colour; click a book to see its connections.
//! Design and limits: docs/ARCH-verse-map.md.

use crate::crossrefs_data::{chapters, load_or_compute, VLink};
use crate::ctx::{page, Ctx, Section};
use crate::versemap_data::{layout, layout_columns, links_between, links_of_range, locate, delete_theme, load_themes, mark_refs, save_theme, theme_refs, OwnTheme, topical_sources, Block, MAP_H, MAP_W};
use adw::prelude::*;
use gtk::{gio, glib};
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::{Rc, Weak};

/// At most this many threads are drawn; the info line says how many more.
const MAX_WIRES: usize = 2000;
/// A verse's words show once its cell is this wide on screen.
const TEXT_FROM: f64 = 60.0;
/// A drawing of the map kept for reuse: the image, and the view it shows.
struct Snap {
    surf: gtk::cairo::ImageSurface,
    size: (i32, i32),
    view: (f64, (f64, f64)),
    sig: u64,
    scale: f64,
    origin: (f64, f64),
}

/// How close a click must be to a line to pick it, in pixels.
const HIT_PX: f64 = 6.0;

/// The shortest distance from a point to a cubic curve, measured along 32
/// straight pieces of it.
fn dist_to_curve(c: &[(f64, f64); 4], p: (f64, f64)) -> f64 {
    let at = |t: f64| {
        let u = 1.0 - t;
        let (a, b, cc, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
        (a * c[0].0 + b * c[1].0 + cc * c[2].0 + d * c[3].0, a * c[0].1 + b * c[1].1 + cc * c[2].1 + d * c[3].1)
    };
    let seg = |a: (f64, f64), b: (f64, f64)| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = dx * dx + dy * dy;
        let t = if len == 0.0 { 0.0 } else { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len).clamp(0.0, 1.0) };
        let (x, y) = (a.0 + t * dx, a.1 + t * dy);
        ((p.0 - x).powi(2) + (p.1 - y).powi(2)).sqrt()
    };
    let n = 32;
    (0..n).map(|i| seg(at(i as f64 / n as f64), at((i + 1) as f64 / n as f64))).fold(f64::INFINITY, f64::min)
}

/// How long the view must hold still before the map is drawn sharp again.
const SETTLE_MS: u64 = 140;

/// How far out you can zoom: the whole Bible, with room around it.
const MIN_ZOOM: f64 = 0.5;

/// Deepest zoom: a verse's cell is large enough to read.
const MAX_ZOOM: f64 = 400.0;

/// One theme switched on: its topic, the source it came from and its verses.
struct Theme {
    key: String,
    source: String,
    verses: HashSet<(u16, u16)>,
}

/// Each theme takes the next colour; the word search is amber.
const WORD: usize = usize::MAX;
/// The source a theme of the reader's own carries, so it never mixes with an index's topics.
const OWN: &str = "own";

/// Topical indexes we can fetch from CrossWire with one click: (module, title).
/// The topical index offered for download. (Torrey's was dropped: its
/// entries don't carry references this app can place.)
const TOPICAL: [(&str, &str); 1] = [("Nave", "Nave's Topical Bible")];

/// The topical indexes still to offer for download, given the installed ones.
fn indexes_to_offer(installed: &[String]) -> Vec<&'static str> {
    TOPICAL.iter().map(|(n, _)| *n).filter(|n| !installed.iter().any(|i| i.eq_ignore_ascii_case(n))).collect()
}

/// What the panel says about a source, in our own words.
fn about_source(m: &bible_sword::Module) -> String {
    let n = m.name.to_lowercase();
    if n.contains("nave") {
        "Compiled by Orville J. Nave, an army chaplain, and first published in 1896: about 20,000 topics and subtopics, each a list of the verses that speak to it. Public domain.".into()
    } else {
        m.description().to_string()
    }
}

/// The Protestant canon's groups, for titles over the columns.
/// What the new-theme dialog says under the verses box.
fn own_count_text(n: usize) -> String {
    match n {
        0 => crate::i18n::t("No verses found yet. Write them like Ps 82:1 or John 3:16."),
        1 => crate::i18n::t("1 verse found"),
        n => format!("{n} {}", crate::i18n::t("verses found")),
    }
}

/// The file name a shared theme is offered under.
fn save_name(name: &str) -> String {
    let stem: String = name.trim().chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let stem = stem.trim_matches('-');
    format!("{}.json", if stem.is_empty() { "theme" } else { stem })
}

pub use crate::colours::group as group_colour;
pub use crate::crossrefs_data::group_of;

/// The key to the books' colours: each part of the Bible in its colour.
fn groups_markup() -> String {
    crate::colours::groups()
        .iter()
        .map(|(n, c)| format!("<span foreground=\"{}\">■</span> {}", crate::colours::css(*c), crate::i18n::t(n)))
        .collect::<Vec<_>>()
        .join("   ")
}

pub struct VerseMap {
    ctx: Rc<Ctx>,
    root: adw::ToolbarView,
    area: gtk::DrawingArea,
    /// the key to the books' colours, under the map
    groups_key: gtk::Label,
    search: gtk::SearchEntry,
    info: gtk::Label,
    /// a hidden label styled with the accent colour, read when drawing
    accent: gtk::Label,
    chapters: RefCell<Vec<(String, u16, u16)>>,
    blocks: RefCell<Vec<Block>>,
    links: RefCell<Vec<VLink>>,
    /// whose they are
    source: RefCell<String>,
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
    /// every topic of the chosen source, built only as rows scroll into view
    theme_list: gtk::ListView,
    theme_model: gtk::StringList,
    /// set while a row is being filled in, so its check box isn't taken as a click
    binding_row: Cell<bool>,
    theme_keys: RefCell<Vec<String>>,
    theme_empty: gtk::Box,
    /// the reader's own themes: saved lists of verses, shareable as .json
    own_list: gtk::ListBox,
    own: RefCell<Vec<OwnTheme>>,
    own_status: gtk::Label,
    /// books as pages (blocks packed in rows) or as columns side by side
    columns: Cell<bool>,
    /// themes switched on, each with its own colour, and the word search's verses
    themes: RefCell<Vec<Theme>>,
    word: RefCell<HashSet<(u16, u16)>>,
    /// which colour each marked verse takes (index into colours::themes(); WORD for the search)
    colour_of: RefCell<std::collections::HashMap<(u16, u16), usize>>,
    /// the side panel's switches
    bg_on: Cell<bool>,
    threads_on: Cell<bool>,
    /// while a theme is on, a click on a book only marks it
    lock_themes: Cell<bool>,
    /// what the header leaves out when the window is narrow
    narrow_hide: [gtk::Widget; 3],
    /// with a theme or book showing, leave out the books it doesn't reach
    hide_unlinked: Cell<bool>,
    /// the zoom level and how to zoom, in the map's corner
    zoom_hint: gtk::Label,
    /// a chip for each theme on the map
    on_box: gtk::ListBox,
    /// the line you clicked: drawn in its own colour, the others stay
    picked_wire: Cell<Option<VLink>>,
    legend: gtk::Label,
    about: gtk::Label,
    dl_status: gtk::Label,
    me: RefCell<Weak<VerseMap>>,
    /// suggestions under the search box (kept alive here)
    suggest: RefCell<Option<Rc<crate::suggest::Suggest>>>,
    /// the last drawing, moved while you zoom or drag
    snap: RefCell<Option<Snap>>,
    dirty: Cell<bool>,
    moving: Cell<bool>,
    settle: RefCell<Option<glib::SourceId>>,
    /// how many times the map has been drawn afresh (for tests)
    renders: Cell<u32>,
}

impl VerseMap {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<VerseMap> {
        let area = gtk::DrawingArea::builder().hexpand(true).vexpand(true).build();
        let zoom_hint = gtk::Label::builder()
            .halign(gtk::Align::End)
            .valign(gtk::Align::End)
            .margin_end(12)
            .margin_bottom(12)
            .can_target(false)
            .css_classes(["osd", "zoom-hint"])
            .build();
        let area_overlay = gtk::Overlay::new();
        area_overlay.set_child(Some(&area));
        area_overlay.add_overlay(&zoom_hint);
        let info = gtk::Label::builder().xalign(0.0).wrap(true).css_classes(["dim-label"]).build();
        // (what it says, and whose the links are, is in the window's bar)
        info.set_visible(false);
        let foot = gtk::Box::new(gtk::Orientation::Vertical, 2);
        foot.set_margin_start(12);
        foot.set_margin_end(12);
        foot.set_margin_bottom(8);
        foot.append(&info);
        let accent = gtk::Label::new(None);
        accent.add_css_class("accent");
        accent.set_visible(false);
        let side_slot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        row.append(&area_overlay);
        row.append(&side_slot);
        let legend = gtk::Label::builder().xalign(0.0).wrap(true).build();
        let groups_key = gtk::Label::builder().xalign(0.0).wrap(true).css_classes(["caption"]).build();
        groups_key.set_markup(&groups_markup());
        let body = gtk::Box::new(gtk::Orientation::Vertical, 6);
        body.append(&row);
        foot.prepend(&legend);
        foot.prepend(&groups_key);
        body.append(&foot);
        body.append(&accent);
        let (root, hb) = page(ctx, "Verse map", "", &body);
        // the views menu says where you are; the header needs the room
        hb.set_title_widget(Some(&gtk::Box::new(gtk::Orientation::Horizontal, 0)));
        root.add_top_bar(&crate::ctx::heavy_drawing_banner(ctx));
        let search = gtk::SearchEntry::builder()
            .placeholder_text(crate::i18n::t("Highlight a word or phrase").as_str())
            .width_chars(9)
            .build();
        let back = gtk::Button::from_icon_name("go-previous-symbolic");
        back.set_tooltip_text(Some(crate::i18n::t("Back to the other cross-reference views").as_str()));
        let c = ctx.clone();
        back.connect_clicked(move |_| c.show_xref_view(None));
        hb.pack_start(&back);
        // the same views menu as the cross-reference page, on "Verse map"
        let views = gtk::DropDown::from_strings(&crate::crossrefs_data::VIEWS);
        views.set_selected(crate::crossrefs_data::VERSE_MAP);
        views.set_tooltip_text(Some(crate::i18n::t("How to draw the cross-references").as_str()));
        let c = ctx.clone();
        views.connect_selected_notify(move |d| {
            let v = d.selected();
            if v == crate::crossrefs_data::VERSE_MAP {
                return;
            }
            let (c, d) = (c.clone(), d.clone());
            glib::idle_add_local_once(move || {
                c.show_xref_view(Some(v));
                d.set_selected(crate::crossrefs_data::VERSE_MAP);
            });
        });
        let ver_dd = gtk::DropDown::from_strings(&[]);
        ver_dd.set_tooltip_text(Some(crate::i18n::t("Bible version").as_str()));
        hb.pack_start(&ver_dd);
        hb.pack_start(&search);
        // themes: pick a topical index and a topic
        let theme_src = gtk::DropDown::from_strings(&[]);
        let theme_find = gtk::SearchEntry::builder().placeholder_text(crate::i18n::t("Find a theme").as_str()).build();
        let theme_model = gtk::StringList::new(&[]);
        let theme_list = gtk::ListView::new(Some(gtk::NoSelection::new(Some(theme_model.clone()))), Some(gtk::SignalListItemFactory::new()));
        theme_list.add_css_class("navigation-sidebar");
        let theme_sc = gtk::ScrolledWindow::builder().child(&theme_list).min_content_height(320).hscrollbar_policy(gtk::PolicyType::Never).build();
        // nothing to take themes from yet: offer the indexes we can fetch
        let theme_empty = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let note = gtk::Label::builder().max_width_chars(30)
            .label(crate::i18n::t("Themes come from topical indexes. Download one to start; they're free and public domain.").as_str())
            .wrap(true)
            .xalign(0.0)
            .build();
        note.set_widget_name("note");
        theme_empty.append(&note);
        let dl_status = gtk::Label::builder().max_width_chars(30).wrap(true).xalign(0.0).css_classes(["dim-label", "caption"]).build();
        let mut dl_buttons = vec![];
        for (name, title) in TOPICAL {
            let b = gtk::Button::builder().label(format!("{} {title}", crate::i18n::t("Download"))).css_classes(["pill"]).name(name).build();
            theme_empty.append(&crate::jobs::strip(&format!("module:{name}"), Some(&b)));
            theme_empty.append(&b);
            dl_buttons.push((b, name));
        }
        theme_empty.append(&dl_status);
        let bg_sw = gtk::Switch::builder().active(false).valign(gtk::Align::Center).build();
        let th_sw = gtk::Switch::builder().active(true).valign(gtk::Align::Center).build();
        let lock_sw = gtk::Switch::builder().active(true).valign(gtk::Align::Center).build();
        let hide_sw = gtk::Switch::builder().active(false).valign(gtk::Align::Center).build();
        let switch_row = |label: &str, sw: &gtk::Switch| {
            let r = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            r.append(&gtk::Label::builder().label(label).xalign(0.0).hexpand(true).build());
            r.append(sw);
            r
        };
        let about = gtk::Label::builder().max_width_chars(30).wrap(true).xalign(0.0).css_classes(["caption"]).build();
        let tbox = gtk::Box::new(gtk::Orientation::Vertical, 8);
        tbox.set_margin_top(12);
        tbox.set_margin_bottom(12);
        tbox.set_margin_start(12);
        tbox.set_margin_end(12);
        let src_label = gtk::Label::builder().label(crate::i18n::t("Source").as_str()).xalign(0.0).css_classes(["dim-label", "caption"]).build();
        theme_src.bind_property("visible", &src_label, "visible").sync_create().build();
        theme_src.bind_property("visible", &theme_sc, "visible").sync_create().build();
        theme_src.bind_property("visible", &theme_find, "visible").sync_create().build();
        // what's on, at a glance: a chip per theme, with a × to switch it off
        let on_box = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["boxed-list"]).visible(false).build();
        let on_title = gtk::Label::builder().label(crate::i18n::t("On the map").as_str()).xalign(0.0).css_classes(["dim-label", "caption"]).build();
        on_box.bind_property("visible", &on_title, "visible").sync_create().build();
        tbox.append(&on_title);
        tbox.append(&on_box);
        for w in [src_label.upcast::<gtk::Widget>(), theme_src.clone().upcast(), theme_find.clone().upcast(), theme_sc.upcast(), theme_empty.clone().upcast()] {
            tbox.append(&w);
        }
        tbox.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        let own_head = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        own_head.append(&gtk::Label::builder().label(crate::i18n::t("Your themes").as_str()).xalign(0.0).hexpand(true).css_classes(["heading"]).build());
        let own_new = gtk::Button::builder().icon_name("list-add-symbolic").tooltip_text(crate::i18n::t("New theme").as_str()).css_classes(["flat"]).build();
        let own_import = gtk::Button::builder().icon_name("document-open-symbolic").tooltip_text(crate::i18n::t("Import a theme").as_str()).css_classes(["flat"]).build();
        own_head.append(&own_new);
        own_head.append(&own_import);
        let own_list = gtk::ListBox::new();
        own_list.add_css_class("navigation-sidebar");
        own_list.set_selection_mode(gtk::SelectionMode::None);
        let own_status = gtk::Label::builder()
            .max_width_chars(30)
            .wrap(true)
            .xalign(0.0)
            .css_classes(["dim-label", "caption"])
            .label(crate::i18n::t("Make your own list of verses, or import one someone sent you. Each is a .json file you can share.").as_str())
            .build();
        tbox.append(&own_head);
        tbox.append(&own_list);
        tbox.append(&own_status);
        tbox.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        tbox.append(&switch_row(&crate::i18n::t("All cross-references, faintly"), &bg_sw));
        tbox.append(&switch_row(&crate::i18n::t("Threads between theme verses"), &th_sw));
        let lock_row = switch_row(&crate::i18n::t("Keep themes when clicking a book"), &lock_sw);
        lock_row.set_tooltip_text(Some(crate::i18n::t("While a theme is on, clicking a book only marks it: it won't switch the theme off or connect the book to everything. Clicks happen easily while zooming.").as_str()));
        lock_row.prepend(&gtk::Image::from_icon_name("changes-prevent-symbolic"));
        tbox.append(&lock_row);
        let hide_row = switch_row(&crate::i18n::t("Hide books with no links"), &hide_sw);
        hide_row.set_tooltip_text(Some(crate::i18n::t("While a theme or a book is showing, leave out the books it doesn't reach.").as_str()));
        tbox.append(&hide_row);
        tbox.append(&about);
        let panel_sc = gtk::ScrolledWindow::builder()
            .child(&tbox)
            .width_request(300)
            .hexpand(false)
            .propagate_natural_width(false)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build();
        let panel = gtk::Revealer::builder().transition_type(gtk::RevealerTransitionType::SlideLeft).child(&panel_sc).reveal_child(true).build();
        side_slot.append(&gtk::Separator::new(gtk::Orientation::Vertical));
        side_slot.append(&panel);
        let themes_btn = gtk::ToggleButton::builder().label(crate::i18n::t("Themes").as_str()).active(true).build();
        themes_btn.bind_property("active", &panel, "reveal-child").sync_create().build();
        hb.pack_end(&themes_btn);
        let zout = gtk::Button::from_icon_name("zoom-out-symbolic");
        let zfit = gtk::Button::from_icon_name("zoom-fit-best-symbolic");
        let zin = gtk::Button::from_icon_name("zoom-in-symbolic");
        zout.set_tooltip_text(Some(&crate::i18n::t("Zoom out")));
        zin.set_tooltip_text(Some(&crate::i18n::t("Zoom in")));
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
        let narrow_hide = [zoom_box.clone().upcast::<gtk::Widget>(), search.clone().upcast(), lay_box.clone().upcast()];
        hb.pack_end(&views);
        let v = Rc::new(VerseMap {
            ctx: ctx.clone(),
            root,
            area,
            groups_key: groups_key.clone(),
            search,
            info,
            accent,
            chapters: RefCell::new(vec![]),
            blocks: RefCell::new(vec![]),
            links: RefCell::new(vec![]),
            source: RefCell::default(),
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
            theme_model,
            binding_row: Cell::new(false),
            theme_keys: RefCell::new(vec![]),
            theme_empty,
            own_list,
            own: RefCell::new(vec![]),
            own_status,
            columns: Cell::new(false),
            themes: RefCell::new(vec![]),
            word: RefCell::new(HashSet::new()),
            colour_of: RefCell::new(Default::default()),
            bg_on: Cell::new(false),
            threads_on: Cell::new(true),
            lock_themes: Cell::new(true),
            narrow_hide,
            hide_unlinked: Cell::new(false),
            zoom_hint: zoom_hint.clone(),
            on_box,
            picked_wire: Cell::new(None),
            legend,
            about,
            dl_status,
            me: RefCell::new(Weak::new()),
            suggest: RefCell::default(),
            snap: RefCell::new(None),
            dirty: Cell::new(true),
            moving: Cell::new(false),
            settle: RefCell::new(None),
            renders: Cell::new(0),
        });
        *v.me.borrow_mut() = Rc::downgrade(&v);
        v.wire_theme_rows();
        v.update_zoom_hint();
        {
            let w = Rc::downgrade(&v);
            own_new.connect_clicked(move |b| {
                if let Some(v) = w.upgrade() {
                    v.new_theme_dialog(b.upcast_ref());
                }
            });
            let w = Rc::downgrade(&v);
            own_import.connect_clicked(move |b| {
                if let Some(v) = w.upgrade() {
                    v.import_dialog(b.upcast_ref());
                }
            });
        }
        v.fill_own();
        // a new colour set from Preferences: draw again in it
        let w = Rc::downgrade(&v);
        ctx.on_colours(move || {
            if let Some(v) = w.upgrade() {
                v.groups_key.set_markup(&groups_markup());
                v.area.queue_draw();
            }
        });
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
        // suggestions as you type: passages, then words of the open Bible
        let w = Rc::downgrade(&v);
        let sug = crate::suggest::Suggest::attach(&v.search, move |typed| {
            let Some(v) = w.upgrade() else { return vec![] };
            let chs = v.chapters.borrow().clone();
            let ix = v.ctx.bible().and_then(|m| crate::versemap_data::cached_words(&crate::versemap_data::words_key(&m.name, chs.len())));
            crate::suggest::suggestions(&chs, ix.as_deref(), typed)
        });
        *v.suggest.borrow_mut() = Some(sug);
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
        {
            let w = Rc::downgrade(&v);
            hide_sw.connect_active_notify(move |sw| {
                if let Some(v) = w.upgrade() {
                    v.hide_unlinked.set(sw.is_active());
                    v.redraw();
                }
            });
        }
        {
            let w = Rc::downgrade(&v);
            lock_sw.connect_active_notify(move |sw| {
                if let Some(v) = w.upgrade() {
                    v.lock_themes.set(sw.is_active());
                }
            });
        }
        for (sw, bg) in [(&bg_sw, true), (&th_sw, false)] {
            let w = Rc::downgrade(&v);
            sw.connect_active_notify(move |sw| {
                let Some(v) = w.upgrade() else { return };
                if bg { v.bg_on.set(sw.is_active()) } else { v.threads_on.set(sw.is_active()) }
                v.recompute();
            });
        }
        for (b, name) in dl_buttons {
            let w = Rc::downgrade(&v);
            b.connect_clicked(move |b| {
                if let Some(v) = w.upgrade() {
                    b.set_sensitive(false);
                    v.download_topical(name, b.clone());
                }
            });
        }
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
        // offer each index not yet installed, even once you have the other
        let have: Vec<String> = srcs.iter().map(|m| m.name.clone()).collect();
        let offer = indexes_to_offer(&have);
        let mut missing = 0;
        let mut c = self.theme_empty.first_child();
        while let Some(w) = c {
            if w.is::<gtk::Button>() {
                let want = offer.contains(&w.widget_name().as_str());
                w.set_visible(want);
                missing += usize::from(want);
            } else if w.widget_name() == "note" {
                w.set_visible(none);
            }
            c = w.next_sibling();
        }
        *self.theme_srcs.borrow_mut() = srcs;
        self.theme_empty.set_visible(none || missing > 0);
        self.theme_src.set_visible(!none);
        self.theme_find.set_visible(!none);
        self.fill_themes();
    }

    /// The chosen source's topics, filtered by the search.
    fn fill_themes(&self) {
        let Some(m) = self.theme_srcs.borrow().get(self.theme_src.selected() as usize).cloned() else {
            self.theme_model.splice(0, self.theme_model.n_items(), &[]);
            self.theme_keys.borrow_mut().clear();
            return;
        };
        let Some(ld) = m.ld() else { return };
        let q = self.theme_find.text().to_lowercase();
        // every topic, however many: the list builds only the rows on screen
        let keys: Vec<String> = ld.keys().filter(|k| q.is_empty() || k.to_lowercase().contains(&q)).map(String::from).collect();
        let refs: Vec<&str> = keys.iter().map(|k| k.as_str()).collect();
        self.theme_model.splice(0, self.theme_model.n_items(), &refs);
        self.about.set_markup(&format!("<b>{}</b>\n{}", glib::markup_escape_text(&m.description()), glib::markup_escape_text(&about_source(&m))));
        *self.theme_keys.borrow_mut() = keys;
    }

    /// The topic rows: a check box each, ticked when that topic is on the map.
    fn wire_theme_rows(&self) {
        let Some(f) = self.theme_list.factory().and_downcast::<gtk::SignalListItemFactory>() else { return };
        let w = self.me.borrow().clone();
        f.connect_setup(move |_, item| {
            let Some(item) = item.downcast_ref::<gtk::ListItem>() else { return };
            let cb = gtk::CheckButton::new();
            let w = w.clone();
            cb.connect_toggled(move |cb| {
                let Some(v) = w.upgrade() else { return };
                if v.binding_row.get() {
                    return;
                }
                v.toggle_theme(&cb.widget_name(), cb.is_active());
            });
            item.set_child(Some(&cb));
        });
        let w = self.me.borrow().clone();
        f.connect_bind(move |_, item| {
            let (Some(item), Some(v)) = (item.downcast_ref::<gtk::ListItem>(), w.upgrade()) else { return };
            let (Some(cb), Some(key)) = (item.child().and_downcast::<gtk::CheckButton>(), item.item().and_downcast::<gtk::StringObject>()) else { return };
            let key = key.string().to_string();
            let source = v.theme_srcs.borrow().get(v.theme_src.selected() as usize).map(|m| m.description().to_string()).unwrap_or_default();
            let on = v.themes.borrow().iter().any(|t| t.key == key && t.source == source);
            v.binding_row.set(true);
            cb.set_label(Some(&key));
            cb.set_widget_name(&key);
            cb.set_active(on);
            v.binding_row.set(false);
        });
    }

    /// Switch a topic on or off; each theme on takes its own colour.
    fn toggle_theme(&self, key: &str, on: bool) {
        let Some(m) = self.theme_srcs.borrow().get(self.theme_src.selected() as usize).cloned() else { return };
        let source = m.description().to_string();
        self.themes.borrow_mut().retain(|t| !(t.key == key && t.source == source));
        if on {
            let Some((_, raw)) = m.ld().and_then(|ld| ld.get(key)) else { return };
            let verses = mark_refs(&self.chapters.borrow(), &theme_refs(&raw, m.source_type()));
            self.themes.borrow_mut().push(Theme { key: key.to_string(), source, verses });
        }
        self.recompute();
    }

    /// "100% · scroll to zoom in to the words", in the map's corner.
    fn update_zoom_hint(&self) {
        let pct = (self.zoom.get() * 100.0).round() as i64;
        let how = if self.zoom.get() < 20.0 { crate::i18n::t("Scroll or pinch to zoom in to the words") } else { crate::i18n::t("Scroll to zoom, drag to move") };
        self.zoom_hint.set_text(&format!("{pct}% · {how}"));
    }

    /// The chips for what's on: colour, name and count, and × to switch it off.
    fn fill_on_box(&self) {
        while let Some(c) = self.on_box.first_child() {
            self.on_box.remove(&c);
        }
        let themes: Vec<(String, String, usize)> = self.themes.borrow().iter().map(|t| (t.key.clone(), t.source.clone(), t.verses.len())).collect();
        for (i, (key, source, n)) in themes.iter().enumerate() {
            let (r, g, b) = crate::colours::themes()[i % 6];
            // a compact row: the colour, the whole name with its count, and ×
            let chip = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            chip.set_margin_start(8);
            chip.set_margin_end(2);
            let dot = gtk::Label::new(None);
            dot.set_markup(&format!("<span foreground=\"#{:02x}{:02x}{:02x}\">●</span>", (r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8));
            let name = gtk::Label::builder().label(format!("{key} · {n}")).xalign(0.0).hexpand(true).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).max_width_chars(1).build();
            if source == OWN {
                name.set_tooltip_text(Some(crate::i18n::t("your list").as_str()));
            }
            let x = gtk::Button::builder().icon_name("window-close-symbolic").css_classes(["flat", "circular"]).tooltip_text(crate::i18n::t("Take off the map").as_str()).build();
            chip.append(&dot);
            chip.append(&name);
            chip.append(&x);
            let (w, key, source) = (self.me.borrow().clone(), key.clone(), source.clone());
            x.connect_clicked(move |_| {
                let (w, key, source) = (w.clone(), key.clone(), source.clone());
                // the chips are rebuilt, so not from inside the button's own handler
                glib::idle_add_local_once(move || {
                    if let Some(v) = w.upgrade() {
                        v.theme_off(&key, &source);
                    }
                });
            });
            self.on_box.append(&chip);
        }
        self.on_box.set_visible(!themes.is_empty());
    }

    /// Switch one theme off, from wherever it came, and untick it in the lists.
    fn theme_off(&self, key: &str, source: &str) {
        self.themes.borrow_mut().retain(|t| !(t.key == key && t.source == source));
        self.recompute();
        self.fill_themes();
        self.fill_own();
    }

    /// The reader's saved themes, each with a switch, share and delete.
    fn fill_own(&self) {
        while let Some(c) = self.own_list.first_child() {
            self.own_list.remove(&c);
        }
        let own = load_themes();
        for t in &own {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
            let on = self.themes.borrow().iter().any(|x| x.key == t.name && x.source == OWN);
            let cb = gtk::CheckButton::builder().label(format!("{} · {}", t.name, t.refs.len())).active(on).hexpand(true).build();
            if !t.source.is_empty() {
                cb.set_tooltip_text(Some(&t.source));
            }
            let share = gtk::Button::builder().icon_name("document-save-as-symbolic").tooltip_text(crate::i18n::t("Save a copy to share").as_str()).css_classes(["flat"]).build();
            let del = gtk::Button::builder().icon_name("user-trash-symbolic").tooltip_text(crate::i18n::t("Delete").as_str()).css_classes(["flat"]).build();
            row.append(&cb);
            row.append(&share);
            row.append(&del);
            let (w, th) = (self.me.borrow().clone(), t.clone());
            cb.connect_toggled(move |cb| {
                if let Some(v) = w.upgrade() {
                    v.toggle_own(&th, cb.is_active());
                }
            });
            let (w, th) = (self.me.borrow().clone(), t.clone());
            share.connect_clicked(move |b| {
                if let Some(v) = w.upgrade() {
                    v.export_dialog(b.upcast_ref(), &th);
                }
            });
            let (w, th) = (self.me.borrow().clone(), t.clone());
            del.connect_clicked(move |_| {
                let (w, th) = (w.clone(), th.clone());
                // the list is rebuilt, so not from inside the button's own handler
                glib::idle_add_local_once(move || {
                    if let Some(v) = w.upgrade() {
                        v.delete_own(&th);
                    }
                });
            });
            self.own_list.append(&row);
        }
        self.own_list.set_visible(!own.is_empty());
        *self.own.borrow_mut() = own;
    }

    /// Switch one of the reader's themes on or off on the map.
    fn toggle_own(&self, t: &OwnTheme, on: bool) {
        self.themes.borrow_mut().retain(|x| !(x.key == t.name && x.source == OWN));
        if on {
            let verses = mark_refs(&self.chapters.borrow(), &t.verses());
            self.themes.borrow_mut().push(Theme { key: t.name.clone(), source: OWN.into(), verses });
        }
        self.recompute();
    }

    /// Save a theme (replacing one of the same name), list it and show it.
    fn add_own(&self, t: OwnTheme) -> Result<(), String> {
        if t.name.trim().is_empty() {
            return Err(crate::i18n::t("Give the theme a name."));
        }
        if t.refs.is_empty() {
            return Err(crate::i18n::t("No verses found. Write them like Ps 82:1 or John 3:16."));
        }
        save_theme(&t).map_err(|e| e.to_string())?;
        self.toggle_own(&t, true);
        self.fill_own();
        self.own_status.set_text(&format!("{} · {}", t.name, crate::i18n::t("saved")));
        Ok(())
    }

    /// Read a shared .json theme and add it.
    fn import_file(&self, path: &std::path::Path) -> Result<OwnTheme, String> {
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let t = OwnTheme::from_json(&text)?;
        self.add_own(t.clone())?;
        Ok(t)
    }

    /// Take a theme off the map and out of the list.
    fn delete_own(&self, t: &OwnTheme) {
        let _ = delete_theme(t);
        self.themes.borrow_mut().retain(|x| !(x.key == t.name && x.source == OWN));
        self.fill_own();
        self.recompute();
    }

    fn new_theme_dialog(&self, parent: &gtk::Widget) {
        let name = gtk::Entry::builder().placeholder_text(crate::i18n::t("Divine council").as_str()).build();
        let source = gtk::Entry::builder().placeholder_text(crate::i18n::t("Where it comes from (optional)").as_str()).build();
        let refs = gtk::TextView::builder().wrap_mode(gtk::WrapMode::WordChar).monospace(true).top_margin(6).bottom_margin(6).left_margin(6).right_margin(6).build();
        let refs_sc = gtk::ScrolledWindow::builder().child(&refs).min_content_height(120).css_classes(["card"]).build();
        let count = gtk::Label::builder().xalign(0.0).css_classes(["dim-label", "caption"]).label(crate::i18n::t("Verses, like Ps 82:1, Deut 32:8-9").as_str()).build();
        let body = gtk::Box::new(gtk::Orientation::Vertical, 8);
        for w in [name.clone().upcast::<gtk::Widget>(), source.clone().upcast(), refs_sc.upcast(), count.clone().upcast()] {
            body.append(&w);
        }
        let d = adw::AlertDialog::new(Some(crate::i18n::t("New theme").as_str()), None);
        d.set_extra_child(Some(&body));
        d.add_response("cancel", crate::i18n::t("Cancel").as_str());
        d.add_response("add", crate::i18n::t("Add theme").as_str());
        d.set_response_appearance("add", adw::ResponseAppearance::Suggested);
        d.set_response_enabled("add", false);
        let check = {
            let (d, name, refs, count) = (d.clone(), name.clone(), refs.clone(), count.clone());
            move || {
                let b = refs.buffer();
                let n = OwnTheme::parse_refs(&b.text(&b.start_iter(), &b.end_iter(), false)).len();
                count.set_text(&own_count_text(n));
                d.set_response_enabled("add", n > 0 && !name.text().trim().is_empty());
            }
        };
        let c = check.clone();
        refs.buffer().connect_changed(move |_| c());
        name.connect_changed(move |_| check());
        let w = self.me.borrow().clone();
        d.connect_response(Some("add"), move |_, _| {
            let Some(v) = w.upgrade() else { return };
            let b = refs.buffer();
            let t = OwnTheme { name: name.text().trim().to_string(), source: source.text().trim().to_string(), refs: OwnTheme::parse_refs(&b.text(&b.start_iter(), &b.end_iter(), false)) };
            if let Err(e) = v.add_own(t) {
                v.own_status.set_text(&e);
            }
        });
        d.present(Some(parent));
    }

    fn json_filter() -> gio::ListStore {
        let f = gtk::FileFilter::new();
        f.set_name(Some(crate::i18n::t("Themes (.json)").as_str()));
        f.add_pattern("*.json");
        let l = gio::ListStore::new::<gtk::FileFilter>();
        l.append(&f);
        l
    }

    fn import_dialog(&self, parent: &gtk::Widget) {
        let dlg = gtk::FileDialog::builder().title(crate::i18n::t("Import a theme").as_str()).filters(&Self::json_filter()).build();
        let win = parent.root().and_downcast::<gtk::Window>();
        let w = self.me.borrow().clone();
        dlg.open(win.as_ref(), gio::Cancellable::NONE, move |r| {
            let (Ok(f), Some(v)) = (r, w.upgrade()) else { return };
            let Some(p) = f.path() else { return };
            if let Err(e) = v.import_file(&p) {
                v.own_status.set_text(&format!("{}: {e}", crate::i18n::t("Couldn't import")));
            }
        });
    }

    fn export_dialog(&self, parent: &gtk::Widget, t: &OwnTheme) {
        let file = save_name(&t.name);
        let dlg = gtk::FileDialog::builder().title(crate::i18n::t("Save a copy to share").as_str()).initial_name(file.as_str()).filters(&Self::json_filter()).build();
        let win = parent.root().and_downcast::<gtk::Window>();
        let (w, t) = (self.me.borrow().clone(), t.clone());
        dlg.save(win.as_ref(), gio::Cancellable::NONE, move |r| {
            let (Ok(f), Some(v)) = (r, w.upgrade()) else { return };
            let Some(p) = f.path() else { return };
            match std::fs::write(&p, t.to_json()) {
                Ok(()) => v.own_status.set_text(&format!("{} {}", crate::i18n::t("Saved to"), p.display())),
                Err(e) => v.own_status.set_text(&e.to_string()),
            }
        });
    }

    /// The marked verses (themes and the word search), their colours, the
    /// threads between them and the legend.
    fn recompute(&self) {
        let mut colour: std::collections::HashMap<(u16, u16), usize> = Default::default();
        for (i, t) in self.themes.borrow().iter().enumerate() {
            for v in &t.verses {
                colour.entry(*v).or_insert(i % 6);
            }
        }
        for v in self.word.borrow().iter() {
            colour.entry(*v).or_insert(WORD);
        }
        let marked: HashSet<(u16, u16)> = colour.keys().copied().collect();
        *self.wires.borrow_mut() = if self.threads_on.get() { links_between(&self.links.borrow(), &marked) } else { vec![] };
        *self.marked.borrow_mut() = marked;
        *self.colour_of.borrow_mut() = colour;
        self.picked.set(None);
        let mut parts: Vec<String> = self
            .themes
            .borrow()
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let (r, g, b) = crate::colours::themes()[i % 6];
                {
                    let mine = if t.source == OWN { format!(" ({})", crate::i18n::t("your list")) } else { String::new() };
                    format!("<span foreground=\"#{:02x}{:02x}{:02x}\">■</span> {}{} · {}", (r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8, glib::markup_escape_text(&t.key), mine, t.verses.len())
                }
            })
            .collect();
        if !self.word.borrow().is_empty() {
            let (r, g, b) = crate::colours::WORD_DOT;
            parts.push(format!("<span foreground=\"{}\">■</span> “{}” · {}", crate::colours::css(( r, g, b)), glib::markup_escape_text(&self.search.text()), self.word.borrow().len()));
        }
        self.legend.set_markup(&parts.join("    "));
        self.legend.set_visible(!parts.is_empty());
        self.fill_on_box();
        self.describe();
        self.redraw();
    }

    /// Fetch a topical index from CrossWire and install it, off the main thread.
    fn download_topical(&self, name: &'static str, asked: gtk::Button) {
        self.dl_status.set_text(&crate::i18n::t("Downloading…"));
        let w = self.me.borrow().clone();
        glib::spawn_future_local(async move {
            let res = gio::spawn_blocking(move || crate::jobs::run(&format!("module:{name}"), name, "view-list-bullet-symbolic", None, || -> Result<(), String> {
                let src = bible_sword::install::default_sources().into_iter().next().ok_or("no source")?;
                let cat = bible_sword::install::fetch_catalogue(&src).map_err(|e| e.to_string())?;
                let m = cat.iter().find(|m| m.name() == name).ok_or_else(|| format!("{name} isn't in the catalogue"))?;
                bible_sword::install::install(m, |_, _| {}).map(|_| ()).map_err(|e| e.to_string())
            }))
            .await;
            asked.set_sensitive(true); // to try again
            let Some(v) = w.upgrade() else { return };
            match res {
                Ok(Ok(())) => {
                    v.dl_status.set_text("");
                    v.ctx.rescan();
                    v.fill_sources();
                }
                Ok(Err(e)) => v.dl_status.set_text(&crate::ctx::download_error(&e.to_string())),
                Err(_) => v.dl_status.set_text(&crate::i18n::t("Couldn't download.")),
            }
        });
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
            let labels: Vec<String> = crate::ctx::module_labels(&bibles);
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
            v.moved();
        });
        self.area.add_controller(drag);
        let click = gtk::GestureClick::new();
        let w = Rc::downgrade(self);
        click.connect_released(move |_, n, x, y| {
            let Some(v) = w.upgrade() else { return };
            let (mx, my) = v.to_map(x, y);
            if n == 2 {
                v.open_at(mx, my);
            } else if let Some(i) = v.wire_at(x, y) {
                v.pick_wire(i);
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
                let (links, source) = load_or_compute(&m);
                (chs, links, source)
            })
            .await;
            let (Some(v), Ok((chs, links, source))) = (w.upgrade(), res) else { return };
            *v.source.borrow_mut() = source;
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
                self.zoom.set(zz.clamp(MIN_ZOOM, MAX_ZOOM));
                self.centre.set(self.clamp_centre(x, y));
            }
        }
        self.find();
    }

    /// Mark the verses containing the search text, and thread their links.
    fn find(&self) {
        let q = self.search.text().trim().to_lowercase();
        let mut marked = HashSet::new();
        // whole words only ("sin" isn't "sing"), from the Bible's word index:
        // made once in the background, then every search is a lookup
        if q.chars().count() >= 3 && !q.chars().any(|c| c.is_ascii_digit()) {
            if let Some(m) = self.ctx.bible() {
                let key = crate::versemap_data::words_key(&m.name, self.chapters.borrow().len());
                match crate::versemap_data::cached_words(&key) {
                    Some(ix) => marked.extend(crate::versemap_data::find_words(&ix, &q)),
                    None if cfg!(test) => marked.extend(crate::versemap_data::find_words(&crate::versemap_data::make_words(&m, &self.chapters.borrow()), &q)),
                    None => {
                        let w = self.me.borrow().clone();
                        crate::versemap_data::when_words(m, self.chapters.borrow().clone(), move |_| {
                            if let Some(v) = w.upgrade() {
                                v.find();
                            }
                        });
                    }
                }
            }
        }
        *self.word.borrow_mut() = marked;
        self.recompute();
    }

    fn describe(&self) {
        let blocks = self.blocks.borrow();
        let line = self.picked_wire.get();
        let text = if let Some(l) = line {
            format!("{} ↔ {} · double-click a verse to read it, click the line again to clear", self.ref_name(l[0], l[1]), self.ref_name(l[2], l[3]))
        } else if let Some(i) = self.picked.get() {
            let b = &blocks[i];
            format!("{}: {} links to other books · click elsewhere to clear", bible_core::refs::Ref::new(&b.book, 1, 0).book_name(), self.wires.borrow().len())
        } else if !self.marked.borrow().is_empty() {
            let w = self.wires.borrow().len();
            let more = if w > MAX_WIRES { format!(" (showing {MAX_WIRES})") } else { String::new() };
            let srcs: Vec<String> = self.themes.borrow().iter().map(|t| t.source.clone()).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
            let from = if srcs.is_empty() { String::new() } else { format!(" · themes from {}", srcs.join(", ")) };
            // threads switched off aren't none: they aren't counted
            let between = if self.threads_on.get() { format!(", {w} cross-references between them{more}") } else { String::new() };
            format!("{} verses marked{between}{from}", self.marked.borrow().len())
        } else if blocks.is_empty() {
            String::new()
        } else {
            crate::i18n::t("Scroll to zoom, drag to move. Type a word to highlight it, or click a book to see its connections; double-click a verse to read it.")
        };
        self.info.set_text(&text);
        let n = self.links.borrow().len();
        self.ctx.bar().page("versemap", glib::markup_escape_text(&text).to_string(), if n == 0 { String::new() } else { crate::crossrefs_data::in_all(n, &self.source.borrow()) });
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
        self.zoom.set((self.zoom.get() * f).clamp(MIN_ZOOM, MAX_ZOOM));
        if let (Some((mx, my)), Some((x, y))) = (before, at) {
            // keep the point under the pointer where it was
            let s = self.scale();
            let (w, h) = (self.area.width() as f64, self.area.height() as f64);
            self.centre.set(self.clamp_centre(mx - (x - w / 2.0) / s, my - (y - h / 2.0) / s));
        }
        if self.zoom.get() <= 1.0 {
            // the whole Bible fits: keep it centred
            self.centre.set((MAP_W / 2.0, MAP_H / 2.0));
        }
        self.update_zoom_hint();
        self.moved();
    }

    fn reset(&self) {
        self.zoom.set(1.0);
        self.centre.set((MAP_W / 2.0, MAP_H / 2.0));
        self.redraw();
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
        // locked: with a theme on, a click (easily made while zooming) only
        // marks the book; the theme and its threads stay
        if self.lock_themes.get() && !self.themes.borrow().is_empty() {
            self.picked.set(Some(i));
            self.describe();
            self.redraw();
            return;
        }
        // a book's connections take over the map: switch the themes off
        if !self.themes.borrow().is_empty() {
            self.themes.borrow_mut().clear();
            self.recompute();
            self.fill_themes();
            self.fill_own();
        }
        let own = |c: u16| (from..=to).contains(&c);
        let wires: Vec<VLink> = links_of_range(&self.links.borrow(), from, to).into_iter().filter(|l| !(own(l[0]) && own(l[2]))).collect();
        *self.wires.borrow_mut() = wires;
        self.picked.set(Some(i));
        self.describe();
        self.redraw();
    }

    fn open_at(&self, mx: f64, my: f64) {
        let Some(i) = self.block_at(mx, my) else { return };
        let b = self.blocks.borrow()[i].clone();
        if let Some((c, v)) = b.verse_at(mx, my) {
            self.ctx.open_ref(&bible_core::refs::Ref::new(&b.book, c as u16, v));
        }
    }

    /// The centre of a verse's cell, in map units.
    /// A line's curve on screen: start, two control points, end.
    fn wire_curve(&self, l: &VLink) -> Option<[(f64, f64); 4]> {
        let (s, (ox, oy)) = (self.scale(), self.origin());
        let (x1, y1) = self.spot(l[0], l[1])?;
        let (x2, y2) = self.spot(l[2], l[3])?;
        let (x1, y1, x2, y2) = ((x1 - ox) * s, (y1 - oy) * s, (x2 - ox) * s, (y2 - oy) * s);
        let dx = ((x2 - x1).abs() * 0.4).max(24.0);
        Some([(x1, y1), (x1 + dx, y1), (x2 - dx, y2), (x2, y2)])
    }

    /// The line under a click on screen, if one passes within a few pixels.
    fn wire_at(&self, x: f64, y: f64) -> Option<VLink> {
        // the highlighted line first, wherever it is, so a click clears it
        if let Some(l) = self.picked_wire.get() {
            if self.wire_curve(&l).is_some_and(|c| dist_to_curve(&c, (x, y)) <= HIT_PX) {
                return Some(l);
            }
        }
        let wires = self.wires.borrow();
        let mut best: Option<(VLink, f64)> = None;
        for l in wires.iter().take(MAX_WIRES) {
            let Some(c) = self.wire_curve(l) else { continue };
            let d = dist_to_curve(&c, (x, y));
            if d <= HIT_PX && best.is_none_or(|(_, b)| d < b) {
                best = Some((*l, d));
            }
        }
        best.map(|(l, _)| l)
    }

    /// Highlight a line (or clear it when clicked again) and name what it joins.
    fn pick_wire(&self, l: VLink) {
        // it stays until you click that same line again
        self.picked_wire.set(if self.picked_wire.get() == Some(l) { None } else { Some(l) });
        self.describe();
        self.redraw();
    }

    /// "Gen 1:26" for a chapter index and verse on the map.
    fn ref_name(&self, ch: u16, v: u16) -> String {
        self.chapters.borrow().get(ch as usize).map(|(b, c, _)| bible_core::refs::Ref::new(b, *c, v).to_string()).unwrap_or_default()
    }

    fn spot(&self, ch: u16, v: u16) -> Option<(f64, f64)> {
        let blocks = self.blocks.borrow();
        let (b, c) = locate(&blocks, ch as usize)?;
        let (x, y, w, h) = b.cell(c, v)?;
        Some((x + w / 2.0, y + h / 2.0))
    }

    /// Draw the map. While you zoom or drag, the last drawing is moved and
    /// scaled, which costs next to nothing; once you stop (or anything on
    /// the map changes) it's drawn afresh, sharp, and kept for next time.
    fn draw(&self, cr: &gtk::cairo::Context, w: f64, h: f64) {
        let (wi, hi) = (w.ceil() as i32, h.ceil() as i32);
        let view = (self.zoom.get(), self.centre.get());
        let sig = self.signature();
        let reuse = self.snap.borrow().as_ref().is_some_and(|sn| {
            sn.size == (wi, hi) && sn.sig == sig && !self.dirty.get() && (self.moving.get() || sn.view == view)
        });
        if !reuse {
            let f = self.area.scale_factor().max(1);
            if let Ok(mut surf) = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, (wi * f).max(1), (hi * f).max(1)) {
                surf.set_device_scale(f as f64, f as f64);
                if let Ok(c2) = gtk::cairo::Context::new(&surf) {
                    self.paint_map(&c2, w, h);
                }
                let _ = &mut surf;
                *self.snap.borrow_mut() = Some(Snap { surf, size: (wi, hi), view, sig, scale: self.scale(), origin: self.origin() });
                self.dirty.set(false);
                self.renders.set(self.renders.get() + 1);
            }
        }
        if let Some(sn) = self.snap.borrow().as_ref() {
            let (s, (ox, oy)) = (self.scale(), self.origin());
            let _ = cr.save();
            cr.translate((sn.origin.0 - ox) * s, (sn.origin.1 - oy) * s);
            cr.scale(s / sn.scale, s / sn.scale);
            let _ = cr.set_source_surface(&sn.surf, 0.0, 0.0);
            let _ = cr.paint();
            let _ = cr.restore();
        }
    }

    /// With "Hide books with no links" on and a theme or book showing: the
    /// books that hold a marked verse or an end of a line. None: show them all.
    fn linked_blocks(&self) -> Option<HashSet<usize>> {
        if !self.hide_unlinked.get() {
            return None;
        }
        let (marked, wires) = (self.marked.borrow(), self.wires.borrow());
        if marked.is_empty() && wires.is_empty() && self.picked.get().is_none() {
            return None;
        }
        let blocks = self.blocks.borrow();
        let of = |ch: u16| blocks.iter().position(|b| (b.first_ch..b.first_ch + b.verses.len()).contains(&(ch as usize)));
        let mut out: HashSet<usize> = marked.iter().filter_map(|(c, _)| of(*c)).collect();
        for l in wires.iter() {
            out.extend(of(l[0]));
            out.extend(of(l[2]));
        }
        out.extend(self.picked.get());
        Some(out)
    }

    /// What the drawing depends on besides the view: when this changes, the
    /// map is drawn afresh even mid-gesture.
    fn signature(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (self.columns.get(), self.bg_on.get(), self.threads_on.get(), self.hide_unlinked.get(), self.picked.get(), self.picked_wire.get(), self.marked.borrow().len(), self.wires.borrow().len(), self.blocks.borrow().len(), self.links.borrow().len(), adw::StyleManager::default().is_dark()).hash(&mut h);
        h.finish()
    }

    /// Something on the map changed: draw it afresh.
    fn redraw(&self) {
        self.dirty.set(true);
        self.area.queue_draw();
    }

    /// The view is moving (zoom or drag): move the last drawing until it
    /// settles, then draw sharp.
    fn moved(&self) {
        self.moving.set(true);
        self.area.queue_draw();
        if let Some(id) = self.settle.borrow_mut().take() {
            id.remove();
        }
        let w = self.me.borrow().clone();
        let id = glib::timeout_add_local_once(std::time::Duration::from_millis(SETTLE_MS), move || {
            if let Some(v) = w.upgrade() {
                v.settle.borrow_mut().take();
                v.moving.set(false);
                v.area.queue_draw();
            }
        });
        *self.settle.borrow_mut() = Some(id);
    }

    fn paint_map(&self, cr: &gtk::cairo::Context, w: f64, h: f64) {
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
        let linked = self.linked_blocks();
        for (bi, b) in blocks.iter().enumerate() {
            // only what's on screen
            if b.x > vx1 || b.x + b.w < vx0 || b.y > vy1 || b.y + b.h < vy0 {
                continue;
            }
            // leave out the books with no link to what's showing, when asked
            if linked.as_ref().is_some_and(|l| !l.contains(&bi)) {
                continue;
            }
            let (x, y, bw, bh) = (sx(b.x), sy(b.y), b.w * s, b.h * s);
            let (gr, gg, gb) = group_colour(group_of(&b.book));
            cr.set_source_rgba(gr, gg, gb, 0.16);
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
                cr.set_source_rgba(gr * 0.4 + fg.red() as f64 * 0.6, gg * 0.4 + fg.green() as f64 * 0.6, gb * 0.4 + fg.blue() as f64 * 0.6, 0.95);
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
                        let (r, g, b) = match self.colour_of.borrow().get(&(ch, vv)) {
                            Some(&i) if i != WORD => crate::colours::themes()[i],
                            _ => crate::colours::WORD_DOT,
                        };
                        cr.set_source_rgba(r, g, b, 0.85);
                        cr.rectangle(px, py, pw.max(1.5), ph.max(1.5));
                        let _ = cr.fill();
                    }
                    if cell_w >= TEXT_FROM {
                        self.verse_text(cr, &pango_ctx, &b.book, c as u16 + 1, vv, (px, py, pw, ph), &fg);
                    }
                }
            }
        }
        // every cross-reference, faintly: a fixed sample, so it stays light
        if self.bg_on.get() {
            let links = self.links.borrow();
            let step = (links.len() / 3000).max(1);
            cr.set_source_rgba(fg.red() as f64, fg.green() as f64, fg.blue() as f64, 0.05);
            cr.set_line_width(0.8);
            for l in links.iter().step_by(step) {
                let (Some((x1, y1)), Some((x2, y2))) = (self.spot(l[0], l[1]), self.spot(l[2], l[3])) else { continue };
                let (x1, y1, x2, y2) = (sx(x1), sy(y1), sx(x2), sy(y2));
                cr.move_to(x1, y1);
                cr.curve_to(x1, y1.min(y2) - (x2 - x1).abs() * 0.2, x2, y1.min(y2) - (x2 - x1).abs() * 0.2, x2, y2);
            }
            let _ = cr.stroke();
        }
        // group titles over the columns
        if self.columns.get() {
            let mut last = "";
            for b in blocks.iter() {
                let g = group_of(&b.book);
                if g != last && b.x >= vx0 - 50.0 && b.x <= vx1 {
                    cr.set_source_rgba(fg.red() as f64, fg.green() as f64, fg.blue() as f64, 0.95);
                    cr.set_font_size(13.0);
                    cr.move_to(sx(b.x), sy(b.y) - 6.0);
                    let _ = cr.show_text(g);
                }
                last = g;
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
        }
        // one stroke for all of them: thousands of separate strokes are what made it slow
        let _ = cr.stroke();
        // the line you clicked, in its own colour, over the rest
        if let Some(c) = self.picked_wire.get().and_then(|l| self.wire_curve(&l)) {
            cr.move_to(c[0].0, c[0].1);
            cr.curve_to(c[1].0, c[1].1, c[2].0, c[2].1, c[3].0, c[3].1);
            crate::colours::draw_current(cr, (fg.red() as f64, fg.green() as f64, fg.blue() as f64), false);
            for p in [c[0], c[3]] {
                cr.arc(p.0, p.1, 4.0, 0.0, std::f64::consts::TAU);
                let _ = cr.fill();
            }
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
    fn set_narrow(&self, on: bool) {
        // a narrow header: no search box, no zoom buttons (scroll and pinch
        // still zoom, and the corner says so), no Pages/Columns switch
        for w in &self.narrow_hide {
            w.set_visible(!on);
        }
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
            for _ in 0..4 {
                v.zoom_by(0.5, None);
            }
            assert_eq!(v.zoom.get(), MIN_ZOOM, "out past the whole Bible, to a limit");
            assert_eq!(v.centre.get(), (MAP_W / 2.0, MAP_H / 2.0), "kept in the middle");
            paint(&v);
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
                assert!(crate::testutil::button(v.theme_empty.upcast_ref(), "Download Nave").is_some());
                assert!(crate::testutil::button(v.theme_empty.upcast_ref(), "Download Torrey").is_none(), "Torrey's isn't offered");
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
            v.toggle_theme("TRINITY", true);
            assert_eq!(v.marked.borrow().len(), 3, "Gen 1:26, Matt 28:19, 2 Cor 13:14");
            assert!(v.legend.text().contains("TRINITY · 3"), "{}", v.legend.text());
            assert!(v.info.text().contains("Test Topical Bible"), "{}", v.info.text());
            assert!(v.about.text().contains("Test Topical Bible"));
            // a second theme takes the next colour
            v.toggle_theme("ANGELS", true);
            assert_eq!(v.themes.borrow().len(), 2);
            let colours: std::collections::BTreeSet<usize> = v.colour_of.borrow().values().copied().collect();
            assert_eq!(colours.len(), 2);
            // threads can be switched off, and a theme off again
            v.threads_on.set(false);
            v.recompute();
            assert!(v.wires.borrow().is_empty());
            v.toggle_theme("TRINITY", false);
            assert_eq!(v.themes.borrow().len(), 1);
            v.bg_on.set(true);
            v.set_columns(true);
            paint(&v);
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

    #[test]
    fn books_fall_into_the_canons_groups() {
        assert_eq!(group_of("Gen"), "Law");
        assert_eq!(group_of("Esth"), "History");
        assert_eq!(group_of("Song"), "Poetry");
        assert_eq!(group_of("Mal"), "Prophets");
        assert_eq!(group_of("John"), "Gospels");
        assert_eq!(group_of("Jude"), "Letters");
        assert_eq!(group_of("Rev"), "Revelation");
    }

    #[test]
    fn the_key_to_the_books_colours_follows_the_colours_setting() {
        gtk_test(|| {
            let _l = crate::colours::lock();
            let ctx = crate::testutil::ctx();
            ctx.set_colour_set(crate::colours::SAFE);
            let v = VerseMap::new(&ctx);
            let law = |v: &VerseMap| v.groups_key.text().contains("Law") && v.groups_key.label().contains(&crate::colours::css(crate::colours::group("Law")));
            assert!(v.groups_key.label().contains("#e69f00"), "{}", v.groups_key.label());
            ctx.set_colour_set(crate::colours::CLASSIC_SET);
            assert!(law(&v) && !v.groups_key.label().contains("#e69f00"), "redrawn in the classic set: {}", v.groups_key.label());
            ctx.set_colour_set(crate::colours::SAFE);
            assert!(law(&v));
        });
    }

    #[test]
    fn every_group_has_its_own_tint() {
        let groups = crate::colours::groups();
        let mut seen: Vec<String> = groups.iter().map(|(_, (r, g, b))| format!("{r}{g}{b}")).collect();
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), groups.len());
        for book in ["Gen", "Josh", "Ps", "Isa", "Matt", "Acts", "Rom", "Rev"] {
            assert!(groups.iter().any(|(n, _)| *n == group_of(book)), "{book}");
        }
    }

    fn council() -> OwnTheme {
        OwnTheme { name: "Divine council".into(), source: "my notes".into(), refs: OwnTheme::parse_refs("Ps 82:1, Deut 32:8; 1 Kgs 22:19") }
    }

    struct Scratch(std::path::PathBuf);
    impl Scratch {
        fn path(&self) -> &std::path::Path {
            &self.0
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn scratch(name: &str) -> Scratch {
        let p = std::env::temp_dir().join(format!("bible-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&p).unwrap();
        Scratch(p)
    }

    fn map_with_bible() -> Option<(Rc<Ctx>, Rc<VerseMap>)> {
        let ctx = crate::testutil::ctx_with_books();
        let m = ctx.bible()?;
        let v = VerseMap::new(&ctx);
        let (links, _) = load_or_compute(&m);
        v.set_data(chapters(&m), links);
        Some((ctx, v))
    }

    #[test]
    fn with_no_themes_of_your_own_the_panel_says_how_to_start() {
        gtk_test(|| {
            crate::versemap_data::fresh_themes("with_no_themes_of_your_own_the_panel_says_how_to_start");
            let v = VerseMap::new(&crate::testutil::ctx());
            assert!(v.own.borrow().is_empty());
            assert!(!v.own_list.is_visible());
            assert!(v.own_status.text().contains(".json"));
        });
    }

    #[test]
    fn a_theme_you_make_is_saved_listed_and_marked() {
        gtk_test(|| {
            crate::versemap_data::fresh_themes("a_theme_you_make_is_saved_listed_and_marked");
            let Some((_ctx, v)) = map_with_bible() else { return };
            v.add_own(council()).expect("saved");
            assert_eq!(v.own.borrow().len(), 1);
            assert!(v.own_list.is_visible());
            assert!(crate::testutil::has_text(v.own_list.upcast_ref(), "Divine council · 3"));
            assert_eq!(v.themes.borrow().len(), 1);
            assert_eq!(v.themes.borrow()[0].source, OWN);
            assert!(v.legend.text().contains("Divine council (your list)"), "{}", v.legend.text());
            assert!(!v.marked.borrow().is_empty(), "its verses are marked");
            // it's on disk, and comes back for a new map
            assert_eq!(load_themes(), vec![council()]);
            let again = VerseMap::new(&crate::testutil::ctx());
            assert_eq!(again.own.borrow().len(), 1);
            paint(&v);
        });
    }

    #[test]
    fn a_theme_needs_a_name_and_verses() {
        gtk_test(|| {
            crate::versemap_data::fresh_themes("a_theme_needs_a_name_and_verses");
            let v = VerseMap::new(&crate::testutil::ctx());
            let mut t = council();
            t.name = "  ".into();
            assert!(v.add_own(t).is_err());
            let mut t = council();
            t.refs.clear();
            assert!(v.add_own(t).unwrap_err().contains("No verses"));
            assert!(load_themes().is_empty(), "nothing saved");
        });
    }

    #[test]
    fn saving_under_the_same_name_replaces_the_theme() {
        gtk_test(|| {
            crate::versemap_data::fresh_themes("saving_under_the_same_name_replaces_the_theme");
            let v = VerseMap::new(&crate::testutil::ctx());
            v.add_own(council()).unwrap();
            let mut t = council();
            t.refs = OwnTheme::parse_refs("Job 1:6");
            v.add_own(t.clone()).unwrap();
            assert_eq!(v.own.borrow().as_slice(), [t]);
            assert_eq!(v.themes.borrow().len(), 1, "the old list is off the map");
        });
    }

    #[test]
    fn own_themes_switch_off_and_on_without_touching_index_topics() {
        gtk_test(|| {
            crate::versemap_data::fresh_themes("own_themes_switch_off_and_on_without_touching_index_topics");
            let Some((_ctx, v)) = map_with_bible() else { return };
            v.themes.borrow_mut().push(Theme { key: "Divine council".into(), source: "Some index".into(), verses: HashSet::new() });
            v.add_own(council()).unwrap();
            assert_eq!(v.themes.borrow().len(), 2);
            v.toggle_own(&council(), false);
            assert_eq!(v.themes.borrow().len(), 1);
            assert_eq!(v.themes.borrow()[0].source, "Some index", "the index topic of the same name stays");
            v.toggle_own(&council(), true);
            assert_eq!(v.themes.borrow().len(), 2);
        });
    }

    #[test]
    fn a_shared_file_imports_and_a_broken_one_is_refused() {
        gtk_test(|| {
            crate::versemap_data::fresh_themes("a_shared_file_imports_and_a_broken_one_is_refused");
            let v = VerseMap::new(&crate::testutil::ctx());
            let dir = scratch("import");
            let good = dir.path().join("council.json");
            std::fs::write(&good, council().to_json()).unwrap();
            assert_eq!(v.import_file(&good).unwrap(), council());
            assert_eq!(v.own.borrow().len(), 1);
            let bad = dir.path().join("bad.json");
            std::fs::write(&bad, "{ not json").unwrap();
            assert!(v.import_file(&bad).is_err());
            let empty = dir.path().join("empty.json");
            std::fs::write(&empty, r#"{"name":"x","refs":["nowhere"]}"#).unwrap();
            assert!(v.import_file(&empty).is_err());
            assert!(v.import_file(&dir.path().join("missing.json")).is_err());
            assert_eq!(v.own.borrow().len(), 1, "only the good one was added");
        });
    }

    #[test]
    fn a_theme_written_by_hand_imports_too() {
        gtk_test(|| {
            crate::versemap_data::fresh_themes("a_theme_written_by_hand_imports_too");
            let v = VerseMap::new(&crate::testutil::ctx());
            let dir = scratch("hand");
            let p = dir.path().join("hand.json");
            std::fs::write(&p, r#"{"name":"Sons of God","refs":["Gen.6.2","Job.1.6","Job.38.7"]}"#).unwrap();
            let t = v.import_file(&p).unwrap();
            assert_eq!(t.source, "", "source is optional");
            assert_eq!(t.refs.len(), 3);
        });
    }

    #[test]
    fn deleting_a_theme_takes_it_off_the_map_and_the_disk() {
        gtk_test(|| {
            crate::versemap_data::fresh_themes("deleting_a_theme_takes_it_off_the_map_and_the_disk");
            let Some((_ctx, v)) = map_with_bible() else { return };
            v.add_own(council()).unwrap();
            v.delete_own(&council());
            assert!(v.own.borrow().is_empty());
            assert!(v.themes.borrow().is_empty());
            assert!(v.marked.borrow().is_empty());
            assert!(!v.legend.is_visible());
            assert!(load_themes().is_empty());
        });
    }

    #[test]
    fn the_dialogs_open_without_trouble() {
        gtk_test(|| {
            crate::versemap_data::fresh_themes("the_dialogs_open_without_trouble");
            let v = VerseMap::new(&crate::testutil::ctx());
            let win = crate::testutil::in_window(&v.root);
            v.new_theme_dialog(v.root.upcast_ref());
            crate::testutil::pump();
            win.close();
        });
    }

    #[test]
    fn the_dialog_counts_what_it_reads() {
        assert!(own_count_text(0).contains("No verses"));
        assert_eq!(own_count_text(1), "1 verse found");
        assert_eq!(own_count_text(4), "4 verses found");
    }

    #[test]
    fn shared_files_get_a_plain_name() {
        assert_eq!(save_name("Divine council"), "divine-council.json");
        assert_eq!(save_name("  "), "theme.json");
        assert_eq!(save_name("Sons of God!"), "sons-of-god.json");
    }


    #[test]
    fn naves_is_offered_until_installed() {
        assert_eq!(indexes_to_offer(&[]), ["Nave"]);
        assert_eq!(indexes_to_offer(&["Easton".into()]), ["Nave"]);
        assert!(indexes_to_offer(&["nave".into()]).is_empty());
    }

    #[test]
    fn the_panel_shows_a_button_for_each_index_not_installed() {
        gtk_test(|| {
            let v = VerseMap::new(&crate::testutil::ctx_with_books());
            v.fill_sources();
            // the test library has its own topical index, but not Nave's
            assert!(!v.theme_srcs.borrow().is_empty());
            assert!(v.theme_empty.is_visible(), "Nave's is still offered");
            let nave = crate::testutil::button(v.theme_empty.upcast_ref(), "Download Nave").expect("Nave's button");
            assert!(nave.is_visible());
            assert!(crate::testutil::button(v.theme_empty.upcast_ref(), "Download Torrey").is_none());
        });
    }


    #[test]
    fn the_views_menu_and_back_leave_the_verse_map_for_the_right_view() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let asked = Rc::new(RefCell::new(vec![]));
            let a = asked.clone();
            ctx.set_show_xref_view(move |v| a.borrow_mut().push(v));
            let v = VerseMap::new(&ctx);
            let views: Vec<gtk::DropDown> = {
                fn walk(w: &gtk::Widget, out: &mut Vec<gtk::DropDown>) {
                    if let Ok(d) = w.clone().downcast::<gtk::DropDown>() {
                        out.push(d);
                    }
                    let mut c = w.first_child();
                    while let Some(x) = c {
                        walk(&x, out);
                        c = x.next_sibling();
                    }
                }
                let mut out = vec![];
                walk(v.root.upcast_ref(), &mut out);
                out.into_iter().filter(|d| d.model().is_some_and(|m| m.n_items() == crate::crossrefs_data::VIEWS.len() as u32)).collect()
            };
            let views = views.first().expect("a views menu in the header").clone();
            assert_eq!(views.selected(), crate::crossrefs_data::VERSE_MAP, "it says where you are");
            views.set_selected(1);
            for _ in 0..5 {
                crate::testutil::pump();
            }
            assert_eq!(asked.borrow().as_slice(), [Some(1)], "Circle asked for");
            assert_eq!(views.selected(), crate::crossrefs_data::VERSE_MAP, "and the menu is back on Verse map");
        });
    }


    #[test]
    fn every_topic_is_listed_not_only_the_first_few_hundred() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx_with_books();
            let v = VerseMap::new(&ctx);
            v.fill_sources();
            let Some(m) = v.theme_srcs.borrow().first().cloned() else { return };
            v.fill_themes();
            let all = m.ld().map(|ld| ld.keys().count()).unwrap_or(0);
            assert_eq!(v.theme_model.n_items() as usize, all, "all {all} topics");
            assert_eq!(v.theme_keys.borrow().len(), all);
            // and the filter still narrows it
            v.theme_find.set_text("trin");
            v.fill_themes();
            assert_eq!(v.theme_keys.borrow().as_slice(), ["TRINITY"]);
            assert_eq!(v.theme_model.string(0).as_deref(), Some("TRINITY"));
            // ticking the row puts the topic on the map, and a rebuilt list keeps the tick
            if let Some(b) = ctx.bible() {
                let (links, _) = load_or_compute(&b);
                v.set_data(chapters(&b), links);
            }
            let win = crate::testutil::in_window(&v.root);
            for _ in 0..20 {
                crate::testutil::pump();
            }
            let find = |v: &VerseMap| {
                fn walk(w: &gtk::Widget) -> Option<gtk::CheckButton> {
                    if let Ok(c) = w.clone().downcast::<gtk::CheckButton>() {
                        if c.label().as_deref() == Some("TRINITY") {
                            return Some(c);
                        }
                    }
                    let mut c = w.first_child();
                    while let Some(x) = c {
                        if let Some(f) = walk(&x) {
                            return Some(f);
                        }
                        c = x.next_sibling();
                    }
                    None
                }
                walk(v.theme_list.upcast_ref())
            };
            let cb = find(&v).expect("the TRINITY row is built");
            cb.set_active(true);
            assert_eq!(v.themes.borrow().len(), 1, "on the map");
            v.fill_themes();
            for _ in 0..20 {
                crate::testutil::pump();
            }
            assert!(find(&v).expect("still there").is_active(), "the tick survives a rebuild");
            assert_eq!(v.themes.borrow().len(), 1, "rebuilding the row didn't toggle it");
            win.close();
        });
    }


    /// Draw as GTK would, at the area's size.
    fn frame(v: &VerseMap) {
        // the area's own size when it has one, as GTK draws it
        let (w, h) = match (v.area.width(), v.area.height()) {
            (w, h) if w > 0 && h > 0 => (w, h),
            _ => (1000, 640),
        };
        let surface = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, w, h).unwrap();
        let cr = gtk::cairo::Context::new(&surface).unwrap();
        v.draw(&cr, w as f64, h as f64);
    }

    #[test]
    fn zooming_and_dragging_move_the_last_drawing_and_draw_sharp_once_settled() {
        gtk_test(|| {
            let Some(v) = map() else { return };
            frame(&v);
            let first = v.renders.get();
            assert!(first >= 1, "drawn once");
            frame(&v);
            assert_eq!(v.renders.get(), first, "nothing changed: the drawing is reused");
            // a burst of zoom steps, as a touchpad gives
            for _ in 0..30 {
                v.zoom_by(1.05, Some((300.0, 200.0)));
                frame(&v);
            }
            assert!(v.moving.get());
            assert_eq!(v.renders.get(), first, "while zooming, no fresh drawings at all");
            // and a drag
            v.centre.set(v.clamp_centre(400.0, 300.0));
            v.moved();
            frame(&v);
            assert_eq!(v.renders.get(), first);
            // it settles: one sharp drawing for the new view
            let start = std::time::Instant::now();
            while v.moving.get() && start.elapsed().as_secs() < 5 {
                crate::testutil::pump();
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            assert!(!v.moving.get(), "settled");
            frame(&v);
            let settled = v.renders.get();
            assert_eq!(settled, first + 1, "drawn sharp once");
            frame(&v);
            assert_eq!(v.renders.get(), settled, "and kept");
        });
    }

    #[test]
    fn a_change_on_the_map_is_drawn_at_once_even_mid_zoom() {
        gtk_test(|| {
            let Some(v) = map() else { return };
            frame(&v);
            let n = v.renders.get();
            v.zoom_by(1.1, None);
            v.search.set_text("love");
            v.find();
            frame(&v);
            assert_eq!(v.renders.get(), n + 1, "the highlighted word shows straight away");
            v.set_columns(true);
            frame(&v);
            assert_eq!(v.renders.get(), n + 2, "and a new layout too");
        });
    }

    #[test]
    fn picking_a_book_switches_the_themes_off() {
        gtk_test(|| {
            crate::versemap_data::fresh_themes("picking_a_book_switches_the_themes_off");
            let Some(v) = map() else { return };
            v.add_own(council()).unwrap();
            assert_eq!(v.themes.borrow().len(), 1);
            v.lock_themes.set(false);
            // click on Genesis
            let g = v.blocks.borrow().iter().position(|b| b.book == "Gen").expect("Genesis");
            let (mx, my) = { let b = &v.blocks.borrow()[g]; (b.x + b.w / 2.0, b.y + b.h / 2.0) };
            v.pick_at(mx, my);
            assert!(v.themes.borrow().is_empty(), "the themes are off");
            assert_eq!(v.picked.get(), Some(g));
            assert!(!v.wires.borrow().is_empty(), "Genesis's connections show instead");
            assert!(!crate::testutil::has_text(v.legend.upcast_ref(), "Divine council"));
        });
    }


    #[test]
    fn with_the_lock_on_a_click_on_a_book_keeps_the_theme() {
        gtk_test(|| {
            crate::versemap_data::fresh_themes("with_the_lock_on_a_click_on_a_book_keeps_the_theme");
            let Some(v) = map() else { return };
            assert!(v.lock_themes.get(), "locked by default");
            v.add_own(council()).unwrap();
            let threads = v.wires.borrow().clone();
            let g = v.blocks.borrow().iter().position(|b| b.book == "Gen").expect("Genesis");
            let (mx, my) = { let b = &v.blocks.borrow()[g]; (b.x + b.w / 2.0, b.y + b.h / 2.0) };
            v.pick_at(mx, my);
            assert_eq!(v.themes.borrow().len(), 1, "the theme stays on");
            assert_eq!(*v.wires.borrow(), threads, "no connections to everything else");
            assert_eq!(v.picked.get(), Some(g), "the book is only marked");
            // with no theme on, a click shows the book's connections as before
            v.delete_own(&council());
            v.picked.set(None);
            v.pick_at(mx, my);
            assert!(v.wires.borrow().len() > threads.len());
        });
    }


    #[test]
    fn a_point_on_a_curve_is_near_it_and_one_far_off_is_not() {
        let c = [(0.0, 0.0), (40.0, 0.0), (60.0, 100.0), (100.0, 100.0)];
        assert!(dist_to_curve(&c, (0.0, 0.0)) < 0.01, "its start");
        assert!(dist_to_curve(&c, (100.0, 100.0)) < 0.01, "its end");
        assert!(dist_to_curve(&c, (50.0, 50.0)) < 1.0, "its middle");
        assert!(dist_to_curve(&c, (0.0, 100.0)) > 30.0, "a corner it doesn't pass");
    }

    #[test]
    fn clicking_a_line_highlights_it_and_keeps_the_others() {
        gtk_test(|| {
            let Some(v) = map() else { return };
            // a book's connections: cross-references, not only themes
            let g = v.blocks.borrow().iter().position(|b| b.book == "Gen").expect("Genesis");
            let (mx, my) = { let b = &v.blocks.borrow()[g]; (b.x + b.w / 2.0, b.y + b.h / 2.0) };
            v.pick_at(mx, my);
            let n = v.wires.borrow().len();
            assert!(n > 1);
            // click the middle of one of its lines, on screen
            let c = v.wire_curve(&v.wires.borrow()[0]).expect("on the map");
            let u = 0.5;
            let mid = (
                (1.0 - u) * (1.0 - u) * (1.0 - u) * c[0].0 + 3.0 * (1.0 - u) * (1.0 - u) * u * c[1].0 + 3.0 * (1.0 - u) * u * u * c[2].0 + u * u * u * c[3].0,
                (1.0 - u) * (1.0 - u) * (1.0 - u) * c[0].1 + 3.0 * (1.0 - u) * (1.0 - u) * u * c[1].1 + 3.0 * (1.0 - u) * u * u * c[2].1 + u * u * u * c[3].1,
            );
            let hit = v.wire_at(mid.0, mid.1).expect("a line is there");
            v.pick_wire(hit);
            assert_eq!(v.picked_wire.get(), Some(hit));
            // it stays through other picks and zooming
            v.zoom_by(1.5, None);
            v.picked.set(None);
            v.find();
            assert_eq!(v.picked_wire.get(), Some(hit), "sticks until clicked again");
            v.pick_at(mx, my);
            assert_eq!(v.wires.borrow().len(), n, "the other connections stay");
            assert_eq!(v.picked.get(), Some(g), "and so does the book");
            assert!(v.info.text().contains('↔'), "it names what the line joins: {}", v.info.text());
            frame(&v);
            // clicked again: cleared
            v.pick_wire(hit);
            assert_eq!(v.picked_wire.get(), None);
            assert!(!v.info.text().contains('↔'));
            // nothing near: no line
            assert!(v.wire_at(-500.0, -500.0).is_none());
        });
    }


    #[test]
    fn faint_cross_references_start_off() {
        gtk_test(|| {
            let v = VerseMap::new(&crate::testutil::ctx());
            assert!(!v.bg_on.get(), "off by default: they're the slowest part to draw");
        });
    }


    #[test]
    fn what_is_on_shows_as_chips_that_switch_it_off() {
        gtk_test(|| {
            crate::versemap_data::fresh_themes("what_is_on_shows_as_chips_that_switch_it_off");
            let Some(v) = map() else { return };
            assert!(!v.on_box.is_visible(), "nothing on: no box");
            v.add_own(council()).unwrap();
            v.themes.borrow_mut().push(Theme { key: "TRINITY".into(), source: "Test".into(), verses: [(0u16, 1u16)].into_iter().collect() });
            v.recompute();
            assert!(v.on_box.is_visible());
            let texts = crate::testutil::label_texts(v.on_box.upcast_ref()).join("|");
            assert!(texts.contains("Divine council · 3") && texts.contains("TRINITY · 1"), "{texts}");
            v.theme_off("TRINITY", "Test");
            let texts = crate::testutil::label_texts(v.on_box.upcast_ref()).join("|");
            assert!(!texts.contains("TRINITY"), "{texts}");
            assert_eq!(v.themes.borrow().len(), 1);
            v.theme_off("Divine council", OWN);
            assert!(!v.on_box.is_visible(), "all off: the box goes");
        });
    }


    #[test]
    fn books_with_no_links_can_be_left_out() {
        gtk_test(|| {
            let Some(v) = map() else { return };
            assert!(v.linked_blocks().is_none(), "off by default: every book shows");
            v.hide_unlinked.set(true);
            assert!(v.linked_blocks().is_none(), "nothing showing yet: every book still shows");
            // a book picked: it and the books its lines reach
            let g = v.blocks.borrow().iter().position(|b| b.book == "Gen").expect("Genesis");
            let (mx, my) = { let b = &v.blocks.borrow()[g]; (b.x + b.w / 2.0, b.y + b.h / 2.0) };
            v.pick_at(mx, my);
            let linked = v.linked_blocks().expect("a set");
            assert!(linked.contains(&g));
            assert!(linked.len() < v.blocks.borrow().len() || v.wires.borrow().len() > 1, "{} of {}", linked.len(), v.blocks.borrow().len());
            frame(&v);
            v.hide_unlinked.set(false);
            assert!(v.linked_blocks().is_none());
        });
    }

    #[test]
    fn the_corner_says_how_far_in_you_are_and_how_to_zoom() {
        gtk_test(|| {
            let Some(v) = map() else { return };
            assert!(v.zoom_hint.text().starts_with("100%"), "{}", v.zoom_hint.text());
            assert!(v.zoom_hint.text().contains("zoom"));
            v.zoom_by(2.0, None);
            assert!(v.zoom_hint.text().starts_with("200%"));
            for _ in 0..10 {
                v.zoom_by(2.0, None);
            }
            assert!(v.zoom_hint.text().contains("drag"), "deep in: how to move about");
        });
    }


    // ---- hands-on flow: one session doing what a person does on the verse map

    fn wait_settled(v: &VerseMap, what: &str) {
        let start = std::time::Instant::now();
        while v.moving.get() || v.settle.borrow().is_some() {
            assert!(start.elapsed().as_secs() < 10, "{what}: never settled");
            pump();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        frame(v);
    }

    fn click_book(v: &VerseMap, book: &str) {
        let g = v.blocks.borrow().iter().position(|b| b.book == book).expect("book");
        let (mx, my) = { let b = &v.blocks.borrow()[g]; (b.x + b.w / 2.0, b.y + b.h / 2.0) };
        v.pick_at(mx, my);
    }

    #[test]
    fn flow_themes_lock_highlight_zoom_hide_and_switch_bible() {
        gtk_test(|| {
            crate::versemap_data::fresh_themes("flow_themes_lock_highlight_zoom_hide_and_switch_bible");
            let Some(v) = map() else { return };
            frame(&v);
            // a theme on from the index: a chip, a legend, threads
            v.fill_sources();
            let Some(i) = v.theme_srcs.borrow().iter().position(|m| m.name == "TestNave") else { return };
            v.theme_src.set_selected(i as u32);
            v.toggle_theme("TRINITY", true);
            assert!(v.on_box.is_visible(), "a chip for it");
            assert!(v.legend.is_visible());
            let threads = v.wires.borrow().clone();

            // locked: clicking a book (as happens while zooming) keeps the theme
            click_book(&v, "Gen");
            assert_eq!(v.themes.borrow().len(), 1);
            assert_eq!(*v.wires.borrow(), threads);

            // highlight a thread, then zoom, drag and search: it stays
            if let Some(l) = threads.first().copied() {
                v.pick_wire(l);
                for _ in 0..12 {
                    v.zoom_by(1.2, Some((400.0, 300.0)));
                    frame(&v);
                }
                v.centre.set(v.clamp_centre(300.0, 200.0));
                v.moved();
                wait_settled(&v, "zoom and drag");
                v.search.set_text("light");
                v.find();
                assert_eq!(v.picked_wire.get(), Some(l), "the highlight stays");
                v.search.set_text("");
                v.find();
            }

            // hide books with no links, then show them again
            v.hide_unlinked.set(true);
            v.redraw();
            frame(&v);
            assert!(v.linked_blocks().is_some_and(|l| !l.is_empty()));
            v.hide_unlinked.set(false);
            v.redraw();

            // all the way out and back in: drawn sharp only once settled
            for _ in 0..20 {
                v.zoom_by(0.7, None);
            }
            assert_eq!(v.zoom.get(), MIN_ZOOM);
            wait_settled(&v, "zoomed out");

            // unlocked: a book's connections take over, the chip goes
            v.lock_themes.set(false);
            click_book(&v, "John");
            assert!(v.themes.borrow().is_empty());
            assert!(!v.on_box.is_visible());
            assert!(!v.wires.borrow().is_empty(), "John's connections");

            // the theme back on, then another Bible: the map follows, the theme stays
            v.toggle_theme("TRINITY", true);
            v.fill_versions();
            let names = v.ver_names.borrow().clone();
            let cur = v.ctx.config.borrow().bible.clone();
            if let Some(other) = names.iter().position(|n| *n != cur) {
                v.ver_dd.set_selected(other as u32);
                let start = std::time::Instant::now();
                while v.ctx.config.borrow().bible == cur && start.elapsed().as_secs() < 10 {
                    pump();
                }
                for _ in 0..50 {
                    pump();
                }
                frame(&v);
                assert_eq!(v.themes.borrow().len(), 1, "the theme stays on with another Bible");
                assert!(v.on_box.is_visible());
                // and back
                if let Some(back) = names.iter().position(|n| *n == cur) {
                    v.ver_dd.set_selected(back as u32);
                    for _ in 0..50 {
                        pump();
                    }
                }
            }
            // the reading Bible is a saved setting: put it back for the other tests
            v.ctx.config.borrow_mut().bible = cur.clone();
            v.ctx.save_config();
            frame(&v);
        });
    }

}

