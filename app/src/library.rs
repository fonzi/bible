//! The Library: modules you have, and modules you can download from SWORD sources.

use crate::ctx::{sidebar_button, Ctx, Section};
mod more;

use adw::prelude::*;
use bible_sword::install::{self, RemoteModule};
use bible_sword::{Kind, Module};
use gtk::{gio, glib};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::Arc;

/// The catalogues being read, and how many are.
static SOURCES: AtomicUsize = AtomicUsize::new(0);
static SOURCES_DONE: AtomicUsize = AtomicUsize::new(0);

pub struct LibraryView {
    ctx: Rc<Ctx>,
    root: adw::ToolbarView,
    installed: adw::PreferencesPage,
    /// the Installed tab's categories, as in Browse, and the one picked
    inst_cats: gtk::ListBox,
    inst_cat: RefCell<Option<String>>,
    /// a category with nothing here: said, with the way to Browse
    inst_none: adw::PreferencesGroup,
    /// something came or went since Browse was drawn
    stale: std::cell::Cell<bool>,
    /// what was kept has been looked for, so an empty list may be fetched
    asked: std::cell::Cell<bool>,
    /// the downloads as last listed
    turn: std::cell::Cell<u64>,
    marks: RefCell<BTreeMap<String, (String, Option<usize>)>>,
    /// the saved articles, as last listed
    articles: RefCell<Vec<String>>,
    browse_box: gtk::Box,
    browse_list: gtk::Box,
    browse_stack: gtk::Stack,
    tabs: adw::ViewStack,
    browse_status: adw::StatusPage,
    search: gtk::SearchEntry,
    lang_dd: gtk::DropDown,
    langs: RefCell<Vec<String>>,
    /// None: Start here; Some(kind_order): one kind of work
    category: std::cell::Cell<Option<u8>>,
    cat_list: gtk::ListBox,
    catalogue: RefCell<Vec<RemoteModule>>,
    legal: gtk::Revealer,
    legal_seen: std::cell::Cell<bool>,
    errors: RefCell<Vec<String>>,
    /// the lists open in Browse, so they stay so as it's drawn again: how
    /// much of each shows, and what's looked for in it
    opened: RefCell<BTreeMap<String, (usize, String)>>,
    me: RefCell<std::rc::Weak<LibraryView>>,
}

/// Widely used free works, in the order we show them. Only those a source offers appear.
const POPULAR: &[(&str, &str)] = &[
    ("KJV", "King James Version"),
    ("BSB", "Berean Standard Bible"),
    ("engWEB2015eb", "World English Bible"),
    ("WEB", "World English Bible"),
    ("ASV", "American Standard Version"),
    ("NETfree", "NET Bible"),
    ("LEB", "Lexham English Bible"),
    ("YLT", "Young's Literal Translation"),
    ("Geneva1599", "Geneva Bible"),
    ("DRC", "Douay-Rheims"),
    ("KJVA", "KJV with Apocrypha"),
    ("SBLGNT", "SBL Greek New Testament"),
    ("TR", "Textus Receptus"),
    ("OSHB", "Open Scriptures Hebrew Bible"),
    ("WLC", "Westminster Leningrad Codex"),
    ("Vulgate", "Latin Vulgate"),
    ("SpaRV1909", "Reina-Valera 1909"),
    ("GerLut1545", "Luther 1545"),
    ("FreSegond1910", "Louis Segond"),
    ("MHCC", "Matthew Henry Concise"),
    ("MHC", "Matthew Henry Complete"),
    ("TSK", "Treasury of Scripture Knowledge"),
    ("Barnes", "Barnes' Notes"),
    ("Clarke", "Adam Clarke"),
    ("JFB", "Jamieson-Fausset-Brown"),
    ("CalvinCommentaries", "Calvin's Commentaries"),
    ("RWP", "Robertson's Word Pictures"),
    ("StrongsGreek", "Strong's Greek"),
    ("StrongsHebrew", "Strong's Hebrew"),
    ("Institutes", "Calvin's Institutes"),
    ("Pilgrim", "Pilgrim's Progress"),
    ("Daily", "Daily Light"),
    ("SME", "Spurgeon's Morning and Evening"),
];

/// "Strong’s word study · Footnotes · …" for a Bible's subtitle.
fn feature_line(conf: &bible_sword::conf::Conf) -> String {
    conf.features()
        .iter()
        .map(|f| crate::i18n::ts(f.label()))
        .collect::<Vec<_>>()
        .join(" · ")
}

/// The richest Bible among candidates; ties go to the more popular one.
fn best_bible<'a, T>(
    items: impl Iterator<Item = &'a T>,
    conf: impl Fn(&T) -> &bible_sword::conf::Conf,
    name: impl Fn(&T) -> String,
) -> Option<&'a T>
where
    T: 'a,
{
    let rank = |n: &str| {
        POPULAR
            .iter()
            .position(|(p, _)| p.eq_ignore_ascii_case(n))
            .unwrap_or(usize::MAX)
    };
    items
        .filter(|m| Kind::from_conf(conf(m)) == Kind::Bible && conf(m).feature_score() > 0)
        .max_by(|a, b| {
            conf(a)
                .feature_score()
                .cmp(&conf(b).feature_score())
                .then(rank(&name(b)).cmp(&rank(&name(a))))
        })
}

const RECOMMEND_NOTE: &str = "Turns on the most features: tap a word for its Greek or Hebrew and Strong’s entry, grammar, footnotes and cross-references, red letters and headings. Maps, the timeline, intros from commentaries and the interlinear work with every Bible.";

/// How literally a Bible translates, as Wikipedia's article "Dynamic and
/// formal equivalence" classifies it (matched on the translation's name).
/// None for translations that article doesn't list.
fn approach(description: &str) -> Option<&'static str> {
    let d = description.to_lowercase();
    let any = |names: &[&str]| names.iter().any(|n| d.contains(n));
    // the more specific names first
    if any(&["living bible", "the message", "the voice", "passion translation", "street bible"]) {
        return Some("Paraphrase");
    }
    if any(&["reader's version", "revised english bible", "new english bible", "new jerusalem", "jerusalem bible",
             "good news", "contemporary english", "new living", "god's word", "god’s word", "easy-to-read",
             "new english translation", "knox", "amplified", "complete jewish", "new life version",
             "christian community bible", "today's new international", "today’s new international"]) {
        return Some("Thought for thought");
    }
    if any(&["new world translation", "new international version", "christian standard", "common english bible",
             "new american bible", "modern language bible", "evangelical heritage", "new catholic"]) {
        return Some("Balanced");
    }
    if any(&["king james", "young's literal", "young’s literal", "douay", "revised version", "american standard",
             "revised standard", "world english", "english standard", "lexham", "literal standard", "concordant",
             "green's literal", "modern english version", "tree of life", "recovery version", "third millennium",
             "orthodox study"]) {
        return Some("Word for word");
    }
    None
}

/// The category a catalogue entry is listed under in Browse: the kinds of
/// work, then CrossWire's maps and pictures, and other traditions last.
fn browse_key(conf: &bible_sword::conf::Conf) -> u8 {
    let cat = conf.get_or("Category", "").to_ascii_lowercase();
    if is_topical(conf) {
        TOPICAL_KEY
    } else if cat.contains("cult") || cat.contains("unorthodox") || cat.contains("questionable") {
        7
    } else if cat.contains("map") || cat.contains("image") {
        6
    } else {
        kind_order(Kind::from_conf(conf))
    }
}

/// Topical indexes (Nave's, Torrey's): lists of verses by subject. They're
/// dictionaries in form, but the verse map's themes come from them.
const TOPICAL_KEY: u8 = 8;

fn is_topical(conf: &bible_sword::conf::Conf) -> bool {
    let name = conf.name.to_lowercase();
    let desc = conf.get_or("Description", "").to_lowercase();
    Kind::from_conf(conf) == Kind::Lexicon && (name.contains("nave") || name.contains("torrey") || desc.contains("topical"))
}

/// The kinds of work a catalogue has, in the order both lists have them.
/// (Works of no known kind come after, when there are any.)
const WORKS: [u8; 8] = [0, 1, 2, 3, 4, TOPICAL_KEY, 6, 7];
const UNKNOWN: u8 = 5;

fn browse_label(key: u8) -> &'static str {
    match key {
        0 => Kind::Bible.label(),
        1 => Kind::Commentary.label(),
        2 => Kind::Book.label(),
        3 => Kind::Devotional.label(),
        4 => Kind::Lexicon.label(),
        TOPICAL_KEY => "Topical indexes",
        6 => "Maps and pictures",
        7 => "Other traditions",
        _ => Kind::Other.label(),
    }
}

/// A category's name and icon: the same in Installed and in Browse.
fn named(key: u8) -> (String, &'static str) {
    if more::KINDS.contains(&key) {
        (more::name(key), more::icon(key))
    } else {
        (crate::i18n::t(browse_label(key)), browse_icon(key))
    }
}

/// A row of either tab's category list.
fn cat_row(list: &gtk::ListBox, id: &str, title: &str, icon: &str, n: Option<usize>) -> gtk::ListBoxRow {
    let b = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    b.append(&gtk::Image::from_icon_name(icon));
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
    row.set_widget_name(id);
    row.set_child(Some(&b));
    list.append(&row);
    row
}

/// How wide the list of categories is: the longest name and its count.
const CATS: i32 = 290;
/// What's coming down now, above Installed's categories.
const NOW: &str = "now";

fn kind_order(k: Kind) -> u8 {
    match k {
        Kind::Bible => 0,
        Kind::Commentary => 1,
        Kind::Book => 2,
        Kind::Devotional => 3,
        Kind::Lexicon => 4,
        Kind::Other => 5,
    }
}

/// A work that comes as many files says how many are here.
fn in_files(done: usize, of: usize) {
    if of > 2 {
        crate::jobs::parts(done as u64, of as u64);
    }
}

/// The icon of a kind of work, the same in both lists.
fn browse_icon(key: u8) -> &'static str {
    match key {
        0 => "bibleapp-book-symbolic",
        1 => "accessories-text-editor-symbolic",
        2 => "bibleapp-books-symbolic",
        3 => "x-office-calendar-symbolic",
        4 => "bibleapp-words-symbolic",
        6 => "image-x-generic-symbolic",
        7 => "system-users-symbolic",
        TOPICAL_KEY => "view-list-bullet-symbolic",
        _ => "view-more-horizontal-symbolic",
    }
}

/// What a saved article is on, from where it's kept.
fn article_on(key: &str) -> String {
    let t = crate::i18n::t;
    match key.strip_prefix(crate::wiki::PERSON) {
        Some(k) if k.starts_with("bible-") => t("Characters"),
        Some(k) if k.starts_with("time-") => t("Timeline"),
        Some(_) => t("Writers"),
        None => format!("{} · {}", t("Book introductions"), bible_core::Ref::new(key.split('-').next().unwrap_or(key), 1, 0).book_name()),
    }
}

impl LibraryView {
    /// A group of the Installed tab's icon, and how many of it are here,
    /// where it lists what isn't here too.
    fn mark(&self, g: &adw::PreferencesGroup, id: String, here: Option<usize>) {
        self.marks.borrow_mut().insert(g.title().to_string(), (id, here));
    }

    /// The legal notice shows until it has been read once ("Understood").
    fn legal_due(&self) -> bool {
        !self.legal_seen.get() && self.ctx.config.borrow().warns()
    }

    pub fn new(ctx: &Rc<Ctx>) -> Rc<LibraryView> {
        let stack = adw::ViewStack::new();
        let installed = adw::PreferencesPage::new();
        installed.set_hexpand(true);
        let inst_cats = gtk::ListBox::new();
        inst_cats.add_css_class("navigation-sidebar");
        inst_cats.set_selection_mode(gtk::SelectionMode::Single);
        let inst_cat_scroll = gtk::ScrolledWindow::builder()
            .child(&inst_cats)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .width_request(CATS)
            .build();
        let inst_page = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        inst_page.append(&inst_cat_scroll);
        inst_page.append(&gtk::Separator::new(gtk::Orientation::Vertical));
        inst_page.append(&installed);
        stack.add_titled_with_icon(
            &inst_page,
            Some("installed"),
            crate::i18n::ts("Installed"),
            "emblem-ok-symbolic",
        );

        // browse page
        let search = gtk::SearchEntry::new();
        search.set_placeholder_text(Some(crate::i18n::t("Search Bibles, commentaries, books…").as_str()));
        search.set_hexpand(true);
        let lang_dd = gtk::DropDown::from_strings(&[crate::i18n::ts("All languages")]);
        lang_dd.set_enable_search(true);
        crate::ctx::escape_closes(&lang_dd);
        // every row the same width, so the list doesn't change size (and
        // shake) as longer names scroll into view
        let lf = gtk::SignalListItemFactory::new();
        lf.connect_setup(|_, item| {
            let l = gtk::Label::new(None);
            l.set_xalign(0.0);
            l.set_width_chars(26);
            l.set_max_width_chars(26);
            l.set_ellipsize(gtk::pango::EllipsizeMode::End);
            item.downcast_ref::<gtk::ListItem>().unwrap().set_child(Some(&l));
        });
        lf.connect_bind(|_, item| {
            let item = item.downcast_ref::<gtk::ListItem>().unwrap();
            let text = item.item().and_downcast::<gtk::StringObject>().map(|o| o.string()).unwrap_or_default();
            item.child().and_downcast::<gtk::Label>().unwrap().set_text(&text);
        });
        lang_dd.set_list_factory(Some(&lf));
        lang_dd.set_expression(Some(gtk::PropertyExpression::new(
            gtk::StringObject::static_type(),
            None::<&gtk::Expression>,
            "string",
        )));
        let refresh = gtk::Button::from_icon_name("view-refresh-symbolic");
        refresh.set_tooltip_text(Some(crate::i18n::t("Refresh catalogue").as_str()));
        let bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        bar.append(&search);
        bar.append(&lang_dd);
        bar.append(&refresh);
        let browse_list = gtk::Box::new(gtk::Orientation::Vertical, 18);
        let browse_status = adw::StatusPage::builder()
            .icon_name("folder-download-symbolic")
            .title(crate::i18n::t("Couldn’t load the catalogue").as_str())
            .build();
        let fetch = gtk::Button::with_label(crate::i18n::t("Try Again").as_str());
        fetch.add_css_class("pill");
        fetch.add_css_class("suggested-action");
        fetch.set_halign(gtk::Align::Center);
        browse_status.set_child(Some(&fetch));
        let spinner_page = gtk::Box::new(gtk::Orientation::Vertical, 12);
        spinner_page.set_valign(gtk::Align::Center);
        let spinner = crate::loader::new(72);
        let sp_label = gtk::Label::new(Some(crate::i18n::t("Loading catalogue…").as_str()));
        sp_label.add_css_class("dim-label");
        spinner_page.append(&spinner);
        spinner_page.append(&sp_label);
        let line = crate::loader::line(|| Some((SOURCES_DONE.load(Relaxed) as u64, SOURCES.load(Relaxed) as u64)));
        line.set_size_request(260, -1);
        line.set_halign(gtk::Align::Center);
        spinner_page.append(&line);
        let browse_stack = gtk::Stack::new();
        browse_stack.set_transition_type(gtk::StackTransitionType::Crossfade);
        browse_stack.add_named(&spinner_page, Some("loading"));
        let list_scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .build();
        let list_clamp = adw::Clamp::builder()
            .maximum_size(860)
            .child(&browse_list)
            .build();
        list_clamp.set_margin_top(12);
        list_clamp.set_margin_bottom(24);
        list_clamp.set_margin_start(12);
        list_clamp.set_margin_end(12);
        list_scroll.set_child(Some(&list_clamp));
        // categories down the left, so the long catalogue comes a kind at a time
        let cat_list = gtk::ListBox::new();
        cat_list.add_css_class("navigation-sidebar");
        cat_list.set_selection_mode(gtk::SelectionMode::Single);
        let cat_scroll = gtk::ScrolledWindow::builder()
            .child(&cat_list)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .width_request(CATS)
            .build();
        let list_page = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        list_page.append(&cat_scroll);
        list_page.append(&gtk::Separator::new(gtk::Orientation::Vertical));
        // the search is over the list, not over the categories: they stay
        // where they are from one tab to the other, and while it's loading
        browse_stack.add_named(&list_scroll, Some("list"));
        browse_stack.set_visible_child_name("list");
        browse_stack.set_vexpand(true);
        let bar_clamp = adw::Clamp::builder().maximum_size(860).child(&bar).build();
        bar_clamp.set_margin_top(12);
        bar_clamp.set_margin_start(12);
        bar_clamp.set_margin_end(12);
        let right = gtk::Box::new(gtk::Orientation::Vertical, 0);
        right.set_hexpand(true);
        right.append(&bar_clamp);
        right.append(&browse_stack);
        list_page.append(&right);
        let browse_box = list_page;
        stack.add_titled_with_icon(
            &browse_box,
            Some("browse"),
            crate::i18n::ts("Browse"),
            "folder-download-symbolic",
        );

        // legal notice
        let legal_label = gtk::Label::new(None);
        legal_label.set_markup(&format!("<b>{}</b> {}", crate::i18n::t("Before you download:"), crate::i18n::t("in some countries owning or reading religious texts is restricted or illegal. Please take precautions. Everything here works offline once installed. You can turn this notice off in Preferences.")));
        legal_label.set_wrap(true);
        legal_label.set_xalign(0.0);
        legal_label.set_hexpand(true);
        let legal_ok = gtk::Button::with_label(crate::i18n::t("Understood").as_str());
        legal_ok.set_valign(gtk::Align::Center);
        let legal_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        legal_row.add_css_class("warning-bar");
        legal_row.append(&legal_label);
        legal_row.append(&legal_ok);
        let legal = gtk::Revealer::builder()
            .child(&legal_row)
            .transition_type(gtk::RevealerTransitionType::SlideDown)
            .build();

        let header = adw::HeaderBar::new();
        header.pack_start(&sidebar_button(ctx));
        header.pack_start(&crate::ctx::way_back(ctx, false));
        let sw = adw::ViewSwitcher::new();
        sw.set_stack(Some(&stack));
        sw.set_policy(adw::ViewSwitcherPolicy::Wide);
        sw.set_widget_name("dl-switch");
        header.set_title_widget(Some(&sw));
        // where downloads come from is a setting: Preferences, open on it
        let sources = gtk::Button::from_icon_name("preferences-other-symbolic");
        sources.set_widget_name("dl-sources");
        sources.set_tooltip_text(Some(&crate::i18n::t("Where downloads come from")));
        sources.update_property(&[gtk::accessible::Property::Label(&crate::i18n::t("Where downloads come from"))]);
        let c = ctx.clone();
        sources.connect_clicked(move |_| {
            c.prefs_page.set(Some("downloads"));
            c.go("prefs");
        });
        header.pack_end(&sources);
        let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
        content.append(&legal);
        content.append(&stack);
        stack.set_vexpand(true);
        let root = adw::ToolbarView::new();
        root.add_top_bar(&header);
        root.set_content(Some(&content));

        let inst_none = adw::PreferencesGroup::new();
        inst_none.set_visible(false);
        let none = adw::ActionRow::builder().title(crate::i18n::t("None of these are here yet")).build();
        let browse = gtk::Button::builder().label(crate::i18n::t("Browse")).valign(gtk::Align::Center).build();
        browse.set_widget_name("browse-these");
        none.add_suffix(&browse);
        inst_none.add(&none);
        installed.add(&inst_none);

        let v = Rc::new(LibraryView {
            ctx: ctx.clone(),
            root,
            installed,
            inst_cats: inst_cats.clone(),
            inst_cat: RefCell::new(None),
            inst_none: inst_none.clone(),
            stale: std::cell::Cell::new(false),
            asked: std::cell::Cell::new(false),
            turn: std::cell::Cell::new(0),
            marks: RefCell::default(),
            articles: RefCell::default(),
            browse_box,
            browse_list,
            browse_stack,
            tabs: stack.clone(),
            browse_status,
            search,
            lang_dd,
            langs: RefCell::new(vec![]),
            category: std::cell::Cell::new(None),
            cat_list: cat_list.clone(),
            catalogue: RefCell::new(vec![]),
            legal,
            legal_seen: std::cell::Cell::new(false),
            errors: RefCell::new(vec![]),
            opened: RefCell::default(),
            me: RefCell::new(std::rc::Weak::new()),
        });
        *v.me.borrow_mut() = Rc::downgrade(&v);
        let w = Rc::downgrade(&v);
        v.tabs.connect_visible_child_name_notify(move |_| {
            if let Some(v) = w.upgrade() {
                v.catch_up();
                v.fetch_if_empty();
            }
        });
        let w = Rc::downgrade(&v);
        browse.connect_clicked(move |_| {
            let Some(v) = w.upgrade() else { return };
            v.category.set(v.inst_cat.borrow().as_ref().and_then(|c| c.strip_prefix('k')?.parse().ok()));
            v.render_browse();
            v.tabs.set_visible_child_name("browse");
        });
        let w = Rc::downgrade(&v);
        fetch.connect_clicked(move |_| {
            if let Some(v) = w.upgrade() {
                v.load_catalogue();
            }
        });
        let w = Rc::downgrade(&v);
        refresh.connect_clicked(move |_| {
            if let Some(v) = w.upgrade() {
                v.load_catalogue();
            }
        });
        let w = Rc::downgrade(&v);
        v.search.connect_search_changed(move |_| {
            if let Some(v) = w.upgrade() {
                v.render_browse();
            }
        });
        let w = Rc::downgrade(&v);
        v.lang_dd.connect_selected_notify(move |_| {
            if let Some(v) = w.upgrade() {
                v.render_browse();
            }
        });
        let w = Rc::downgrade(&v);
        // a download began, ended or failed while you look
        let w2 = Rc::downgrade(&v);
        glib::timeout_add_local(std::time::Duration::from_millis(400), move || {
            let Some(v) = w2.upgrade() else { return glib::ControlFlow::Break };
            if v.root.is_mapped() && v.turn.get() != crate::jobs::turn() {
                v.render_installed();
            }
            glib::ControlFlow::Continue
        });
        v.inst_cats.connect_row_activated(move |_, row| {
            let Some(v) = w.upgrade() else { return };
            let name = row.widget_name().to_string();
            *v.inst_cat.borrow_mut() = (!name.is_empty()).then_some(name);
            let w = Rc::downgrade(&v);
            // rebuilt after this click is handled, never inside it
            glib::idle_add_local_once(move || {
                if let Some(v) = w.upgrade() {
                    v.fill_installed_cats();
                }
            });
        });
        let w = Rc::downgrade(&v);
        v.cat_list.connect_row_activated(move |_, row| {
            let Some(v) = w.upgrade() else { return };
            let name = row.widget_name();
            let cat = name.strip_prefix('k').and_then(|n| n.parse::<u8>().ok());
            if v.category.get() == cat {
                return;
            }
            v.category.set(cat);
            // rebuilt after this click is handled, never inside it
            let w = Rc::downgrade(&v);
            glib::idle_add_local_once(move || {
                if let Some(v) = w.upgrade() {
                    v.render_browse();
                }
            });
        });
        let w = Rc::downgrade(&v);
        legal_ok.connect_clicked(move |_| {
            if let Some(v) = w.upgrade() {
                // read once is enough: it stays hidden, and Preferences can bring it back
                v.legal.set_reveal_child(false);
                v.legal_seen.set(true);
                let mut c = v.ctx.config.borrow_mut();
                c.warned();
                c.save();
            }
        });
        v.refresh();
        v
    }

    fn render_installed(&self) {
        // PreferencesPage has no clear(); remove groups one by one
        let mut groups = Vec::new();
        let mut child = self.installed.first_child();
        while let Some(c) = child {
            // page -> scrolled window -> viewport -> clamp -> box -> groups
            groups.push(c.clone());
            child = c.next_sibling();
        }
        let lib = self.ctx.lib();
        let mut by_kind: BTreeMap<u8, Vec<Arc<Module>>> = BTreeMap::new();
        for m in &lib.modules {
            by_kind
                .entry(browse_key(&m.conf))
                .or_default()
                .push(m.clone());
        }
        // remove previously added groups we track via widget name
        for g in self.tracked_groups() {
            self.installed.remove(&g);
        }

        self.turn.set(crate::jobs::turn());
        if let Some((g, n)) = crate::jobs::list(&self.ctx) {
            g.set_widget_name("libgroup");
            self.mark(&g, NOW.into(), Some(n));
            self.installed.add(&g);
        }
        if lib.modules.is_empty() {
            let g = adw::PreferencesGroup::new();
            g.set_widget_name("libgroup");
            g.set_title(&crate::i18n::t(browse_label(0)));
            self.mark(&g, "k0".into(), Some(0));
            let row = adw::ActionRow::builder()
                .title(crate::i18n::t("Nothing installed yet").as_str())
                .subtitle(crate::i18n::t("Open Browse to download Bibles, commentaries and books.").as_str())
                .build();
            g.add(&row);
            self.installed.add(&g);
        }
        let best_installed =
            best_bible(lib.modules.iter(), |m| &m.conf, |m| m.name.clone()).map(|m| m.name.clone());
        for (_, mods) in by_kind {
            let g = adw::PreferencesGroup::new();
            g.set_widget_name("libgroup");
            let key = browse_key(&mods[0].conf);
            g.set_title(&crate::i18n::t(browse_label(key)));
            self.mark(&g, format!("k{key}"), None);
            for m in mods {
                let mut sub = vec![m.abbreviation(), crate::lang::lang_name(&m.lang()), m.license()];
                if !m.user_installed {
                    sub.push(crate::i18n::t("installed by your system"));
                }
                if m.is_locked() {
                    sub.push(crate::i18n::t("locked"));
                } else if !m.is_readable() && matches!(m.kind, Kind::Bible | Kind::Commentary) {
                    sub.push(crate::i18n::t("format not supported yet"));
                }
                let mut subtitle = sub.join(" · ");
                if m.kind == Kind::Bible {
                    let f = feature_line(&m.conf);
                    if !f.is_empty() {
                        subtitle = format!("{subtitle}\n{f}");
                    }
                }
                let row = adw::ActionRow::builder()
                    .title(glib::markup_escape_text(&m.description()).as_str())
                    .subtitle(glib::markup_escape_text(&subtitle).as_str())
                    .subtitle_lines(3)
                    .build();
                if best_installed.as_deref() == Some(m.name.as_str()) {
                    let badge = gtk::Label::new(Some(crate::i18n::t("Recommended").as_str()));
                    badge.add_css_class("recommended-badge");
                    badge.set_valign(gtk::Align::Center);
                    badge.set_tooltip_text(Some(RECOMMEND_NOTE));
                    row.add_suffix(&badge);
                }
                if crate::carry::may_pass_on(&m) {
                    let save = gtk::Button::from_icon_name("document-send-symbolic");
                    save.set_tooltip_text(Some(&crate::i18n::t("Save a copy to a file, for a computer without the internet")));
                    save.set_valign(gtk::Align::Center);
                    save.add_css_class("flat");
                    let (ctx, m) = (self.ctx.clone(), m.clone());
                    save.connect_clicked(move |b| crate::carry::save(&ctx, b.root().and_downcast::<gtk::Window>().as_ref(), &m));
                    row.add_suffix(&save);
                }
                if m.user_installed {
                    let rm = gtk::Button::with_label(crate::i18n::t("Remove").as_str());
                    rm.set_valign(gtk::Align::Center);
                    rm.add_css_class("flat");
                    let ctx = self.ctx.clone();
                    let mm = m.clone();
                    rm.connect_clicked(move |b| {
                        // two-step confirm instead of a dialog
                        if !b.has_css_class("destructive-action") {
                            b.set_label(crate::i18n::t("Confirm remove").as_str());
                            b.add_css_class("destructive-action");
                            b.remove_css_class("flat");
                            return;
                        }
                        match install::remove(&mm) {
                            Ok(_) => {
                                ctx.toast(&format!("Removed {}", mm.description()));
                                ctx.rescan();
                            }
                            Err(e) => ctx.toast(&e.to_string()),
                        }
                    });
                    row.add_suffix(&rm);
                }
                g.add(&row);
            }
            self.installed.add(&g);
        }
        self.have_words();
        self.have_fathers();
        self.have_articles();
        self.have_stories();
        self.have_audio();
        self.fill_installed_cats();
    }

    /// The Installed tab's category list: "All", then every category Browse
    /// has, with how much of it is here. Picking one shows only that.
    fn fill_installed_cats(&self) {
        // the rows a list shows: each expander row (a Church fathers series)
        // holds one ActionRow of its own for its header, which isn't an item
        fn rows(w: &gtk::Widget) -> usize {
            fn count(w: &gtk::Widget) -> (usize, usize) {
                let (mut a, mut e) = (usize::from(w.is::<adw::ActionRow>()), usize::from(w.is::<adw::ExpanderRow>()));
                let mut c = w.first_child();
                while let Some(x) = c {
                    let (ca, ce) = count(&x);
                    a += ca;
                    e += ce;
                    c = x.next_sibling();
                }
                (a, e)
            }
            let (actions, expanders) = count(w);
            actions.saturating_sub(expanders)
        }
        while let Some(c) = self.inst_cats.first_child() {
            self.inst_cats.remove(&c);
        }
        let marks = self.marks.borrow();
        let groups: Vec<_> = self.tracked_groups().into_iter().filter_map(|g| marks.get(g.title().as_str()).map(|(id, here)| (g.clone(), id.clone(), here.unwrap_or_else(|| rows(g.upcast_ref()))))).collect();
        let held = |id: &str| groups.iter().filter(|g| g.1 == id).map(|g| g.2).sum::<usize>();
        let coming = groups.iter().any(|g| g.1 == NOW);
        if self.inst_cat.borrow().as_deref() == Some(NOW) && !coming {
            *self.inst_cat.borrow_mut() = None;
        }
        let picked = self.inst_cat.borrow().clone();
        let mut sel = cat_row(&self.inst_cats, "", &crate::i18n::t("All"), "view-grid-symbolic", None);
        if coming {
            let r = cat_row(&self.inst_cats, NOW, &crate::i18n::t("Downloading now"), "folder-download-symbolic", Some(held(NOW)));
            if picked.as_deref() == Some(NOW) {
                sel = r;
            }
        }
        for k in self.kinds() {
            let id = format!("k{k}");
            let (title, icon) = named(k);
            let r = cat_row(&self.inst_cats, &id, &title, icon, Some(held(&id)));
            if picked.as_ref() == Some(&id) {
                sel = r;
            }
        }
        for (g, id, _) in &groups {
            g.set_visible(picked.as_ref().is_none_or(|p| p == id));
        }
        self.inst_none.set_visible(picked.as_ref().is_some_and(|p| !groups.iter().any(|g| g.1 == *p)));
        self.inst_cats.select_row(Some(&sel));
    }

    /// Every category, in the order both tabs have them.
    fn kinds(&self) -> Vec<u8> {
        let unknown = self.ctx.lib().modules.iter().any(|m| browse_key(&m.conf) == UNKNOWN) || self.catalogue.borrow().iter().any(|m| browse_key(&m.conf) == UNKNOWN);
        WORKS.into_iter().chain(unknown.then_some(UNKNOWN)).chain(more::KINDS).collect()
    }

    fn tracked_groups(&self) -> Vec<adw::PreferencesGroup> {
        let mut out = Vec::new();
        fn walk(w: &gtk::Widget, out: &mut Vec<adw::PreferencesGroup>) {
            if let Ok(g) = w.clone().downcast::<adw::PreferencesGroup>() {
                if g.widget_name() == "libgroup" {
                    out.push(g);
                    return;
                }
            }
            let mut c = w.first_child();
            while let Some(ch) = c {
                walk(&ch, out);
                c = ch.next_sibling();
            }
        }
        walk(self.installed.upcast_ref(), &mut out);
        out
    }

    /// Browse as things are now, if it's from before.
    fn catch_up(&self) {
        if self.tabs.visible_child_name().as_deref() == Some("browse") && self.cat_list.first_child().is_some() && self.stale.take() {
            if let Some(v) = self.me.borrow().upgrade() {
                v.render_browse();
            }
        }
    }

    /// Browse opened with nothing kept from before: the list is fetched then,
    /// without a button to press first. Only Browse asks the internet.
    fn fetch_if_empty(self: &Rc<Self>) {
        if self.asked.get() && self.catalogue.borrow().is_empty() && self.tabs.visible_child_name().as_deref() == Some("browse") {
            self.asked.set(false);
            self.load_catalogue();
        }
    }

    fn load_catalogue(self: &Rc<Self>) {
        self.browse_stack.set_visible_child_name("loading");
        let sources = self.ctx.config.borrow().sources();
        SOURCES.store(sources.len(), Relaxed);
        SOURCES_DONE.store(0, Relaxed);
        let w = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let res = gio::spawn_blocking(move || {
                let mut all = Vec::new();
                let mut errs = Vec::new();
                for s in sources {
                    match install::fetch_catalogue(&s) {
                        Ok(mut v) => all.append(&mut v),
                        Err(e) => {
                            errs.push(format!("{}: {e}", s.name));
                            // the one from last time will do
                            all.append(&mut install::kept_catalogue(&s).unwrap_or_default());
                        }
                    }
                    SOURCES_DONE.fetch_add(1, Relaxed);
                }
                (all, errs)
            })
            .await;
            let Some(v) = w.upgrade() else { return };
            let (all, errs) = res.unwrap_or_default();
            v.show_catalogue(all, errs);
        });
    }

    /// The catalogue as it was last fetched, so that Browse has its works
    /// as soon as it's opened. Nothing is asked of the internet.
    fn recall(self: &Rc<Self>) {
        let sources = self.ctx.config.borrow().sources();
        let w = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let all = gio::spawn_blocking(move || sources.iter().filter_map(install::kept_catalogue).flatten().collect::<Vec<_>>()).await.unwrap_or_default();
            let Some(v) = w.upgrade() else { return };
            if !v.catalogue.borrow().is_empty() {
                return;
            }
            if !all.is_empty() {
                v.show_catalogue(all, vec![]);
            }
            v.asked.set(true);
            v.fetch_if_empty();
        });
    }

    /// Show a fetched catalogue: the language menu with counts (English first
    /// chosen when there is any), then the list. With nothing fetched, say why.
    fn show_catalogue(self: &Rc<Self>, all: Vec<RemoteModule>, errs: Vec<String>) {
        if all.is_empty() {
            self.browse_status.set_title(crate::i18n::t("Couldn’t load the catalogue").as_str());
            // every source failed: one plain reason, the rest in the log
            let why: Vec<String> = errs.iter().map(|e| if e.contains("Work offline") { crate::i18n::t("Work offline is on. Turn it off in Preferences to download.") } else { crate::ctx::download_error(e) }).collect();
            let why = why.first().cloned().unwrap_or_else(|| crate::i18n::t("None of your sources has a catalogue. Look at them in Preferences."));
            self.browse_status.set_description(Some(&why));
            self.render_browse();
            self.browse_stack.set_visible_child_name("list");
            return;
        }
        let mut count: BTreeMap<String, usize> = BTreeMap::new();
        for m in all.iter() {
            *count.entry(m.lang()).or_default() += 1;
        }
        let mut named: Vec<(String, String)> =
            count.keys().map(|l| (crate::lang::lang_name(l), l.clone())).collect();
        named.sort_by_key(|(n, _)| n.to_lowercase());
        let mut labels = vec![format!("{} ({})", crate::i18n::t("All languages"), all.len())];
        labels.extend(named.iter().map(|(n, l)| format!("{n} ({})", count[l])));
        let langs: Vec<String> = named.into_iter().map(|(_, l)| l).collect();
        let lr: Vec<&str> = labels.iter().map(|s| s.as_str()).collect();
        self.lang_dd.set_model(Some(&gtk::StringList::new(&lr)));
        // default to English if available
        if let Some(i) = langs.iter().position(|l| l == "en") {
            self.lang_dd.set_selected(i as u32 + 1);
        }
        *self.langs.borrow_mut() = langs;
        *self.catalogue.borrow_mut() = all;
        *self.errors.borrow_mut() = errs;
        self.render_browse();
        self.browse_stack.set_visible_child_name("list");
    }

    /// "Download All" for those works in the list that aren't here. A locked
    /// one is left out: it can't be read without its key.
    fn offer_all(&self, g: &adw::PreferencesGroup, what: &str, icon: &'static str, mods: &[&RemoteModule]) {
        let lib = self.ctx.lib();
        let items = mods
            .iter()
            .filter(|m| lib.get(m.name()).is_none() && m.conf.get("CipherKey").is_none())
            .map(|m| {
                let mm = (*m).clone();
                crate::jobs::Item {
                    key: format!("module:{}", m.name()),
                    name: m.description(),
                    bytes: m.size(),
                    ask: None,
                    wait: 0,
                    get: Arc::new(move || install::install(&mm, in_files).map(|_| ()).map_err(|e| e.to_string())),
                }
            })
            .collect();
        crate::jobs::offer(&self.ctx, g, &crate::i18n::t(what), icon, items);
    }

    fn module_row(&self, m: &RemoteModule) -> adw::ActionRow {
        let lib = self.ctx.lib();
        let have = lib.get(m.name());
        let sub = format!(
            "{} · {} · {} · {}",
            m.name(),
            crate::lang::lang_name(&m.lang()),
            m.source.name,
            m.conf.get("DistributionLicense").unwrap_or("see details")
        ) + &m.size().map(|b| format!(" · {}", bible_core::audio::size(b))).unwrap_or_default();

        let row = adw::ActionRow::builder()
            .title(glib::markup_escape_text(&m.description()).as_str())
            .subtitle(glib::markup_escape_text(&sub).as_str())
            .subtitle_lines(3)
            .build();
        // a few short tags for what a Bible can do (at most three)
        if Kind::from_conf(&m.conf) == Kind::Bible {
            use bible_sword::conf::Feature as F;
            let have = m.conf.features();
            let mut tags: Vec<(&str, &str)> = approach(&m.description())
                .map(|a| (a, "How literally it translates, as classified in Wikipedia’s article “Dynamic and formal equivalence”"))
                .into_iter()
                .collect();
            let room = 3 - tags.len();
            tags.extend::<Vec<(&str, &str)>>([
                (F::CrossRefs, "Cross-references", "Comes with its own cross-references: the rainbow and the other cross-reference views use them"),
                (F::Strongs, "Word study", "Tap a word for its Greek or Hebrew and Strong’s entry"),
                (F::Footnotes, "Footnotes", "Translators’ notes on the text"),
                (F::RedLetters, "Red letters", "The words of Jesus in red"),
                (F::Headings, "Headings", "Section headings in the text"),
            ]
            .into_iter()
            .filter(|(f, _, _)| have.contains(f))
            .map(|(_, t, tip)| (t, tip))
            .take(room)
            .collect());
            let tag_box = gtk::Box::new(gtk::Orientation::Horizontal, 4);
            tag_box.set_valign(gtk::Align::Center);
            for (t, tip) in tags {
                let tag = gtk::Label::new(Some(t));
                tag.add_css_class("xref-tag");
                tag.add_css_class("caption");
                tag.set_tooltip_text(Some(tip));
                tag_box.append(&tag);
            }
            if tag_box.first_child().is_some() {
                row.add_suffix(&tag_box);
            }
        }
        let btn = match &have {
            Some(h) if h.conf.get("Version") != m.conf.get("Version") && h.user_installed => {
                let b = gtk::Button::with_label(crate::i18n::t("Update").as_str());
                b.add_css_class("suggested-action");
                b
            }
            // yours: download it again over the old copy, to repair it or to
            // get files an older download missed (such as a map's pictures)
            Some(h) if h.user_installed => {
                let b = gtk::Button::with_label(crate::i18n::t("Reinstall").as_str());
                b.add_css_class("flat");
                b.set_tooltip_text(Some(crate::i18n::t("Download it again, to repair it or get files that are missing").as_str()));
                b
            }
            // installed by the system's package manager: not ours to change
            Some(_) => {
                let b = gtk::Button::with_label(crate::i18n::t("Installed").as_str());
                b.set_sensitive(false);
                b.add_css_class("flat");
                b
            }
            None => gtk::Button::with_label(crate::i18n::t("Download").as_str()),
        };
        btn.set_valign(gtk::Align::Center);
        let ctx = self.ctx.clone();
        let mm = m.clone();
        row.add_suffix(&crate::jobs::strip(&format!("module:{}", m.name()), Some(&btn)));
        btn.connect_clicked(move |b| {
            b.set_sensitive(false);
            b.set_label(crate::i18n::t("Downloading").as_str());
            let mm = mm.clone();
            let ctx = ctx.clone();
            let b = b.clone();
            glib::spawn_future_local(async move {
                let res = gio::spawn_blocking(move || {
                    let icon = browse_icon(browse_key(&mm.conf));
                    crate::jobs::run(&format!("module:{}", mm.name()), &mm.description(), icon, None, || install::install(&mm, in_files)).map(|_| mm.description())
                })
                .await;
                match res {
                    Ok(Ok(name)) => {
                        b.set_label(crate::i18n::t("Installed").as_str());
                        ctx.toast(&format!("Installed {name}"));
                        ctx.rescan();
                    }
                    Ok(Err(e)) => {
                        b.set_label(crate::i18n::t("Try again").as_str());
                        b.set_sensitive(true);
                        ctx.toast_download_failed(&e.to_string());
                    }
                    Err(_) => {
                        b.set_label(crate::i18n::t("Try again").as_str());
                        b.set_sensitive(true);
                    }
                }
            });
        });
        row.add_suffix(&btn);
        row
    }

    /// Scriptures of groups outside historic creedal Christianity, kept apart
    /// at the bottom of the list with a plain note.
    /// A downloadable book (a church fathers volume, the Quran) with its
    /// Download / Remove button, updated in place.
    fn volume_row(&self, id: &'static str, title: &str) -> adw::ActionRow {
            let installed = crate::fathers_data::is_installed(id);
            let row = adw::ActionRow::builder()
                .title(glib::markup_escape_text(title).as_str())
                .subtitle(if installed { crate::i18n::ts("Downloaded · in the Reading room") } else { crate::i18n::ts("Not downloaded") })
                .build();
            row.set_title_lines(2);
            let btn = gtk::Button::with_label(if installed { crate::i18n::ts("Remove") } else { crate::i18n::ts("Download") });
            btn.set_valign(gtk::Align::Center);
            row.add_suffix(&crate::jobs::strip(&format!("volume:{id}"), Some(&btn)));
            if installed {
                let read = gtk::Button::builder().label(crate::i18n::t("Read")).tooltip_text(crate::i18n::t("Open it in the Reading room")).valign(gtk::Align::Center).build();
                let c = self.ctx.clone();
                read.connect_clicked(move |_| c.open_volume(id));
                row.add_suffix(&read);
                btn.add_css_class("flat");
            }
            let ctx = self.ctx.clone();
            let sub = row.clone();
            btn.connect_clicked(move |b| {
                if crate::fathers_data::is_installed(id) {
                    if !b.has_css_class("destructive-action") {
                        b.set_label(crate::i18n::t("Confirm remove").as_str());
                        b.add_css_class("destructive-action");
                        b.remove_css_class("flat");
                        return;
                    }
                    crate::fathers_data::remove(id);
                    ctx.toast(crate::i18n::t("Removed the volume").as_str());
                    // update this row in place, so the list stays open
                    b.set_label(crate::i18n::t("Download").as_str());
                    b.remove_css_class("destructive-action");
                    b.remove_css_class("flat");
                    sub.set_subtitle(crate::i18n::t("Not downloaded").as_str());
                    ctx.refresh_one("books");
                    // (not from inside the row: in Installed it goes)
                    let ctx = ctx.clone();
                    glib::idle_add_local_once(move || ctx.refresh_one("library"));
                    return;
                }
                if crate::fathers_data::is_downloading(id) {
                    // asked for in the Bible's side panel a moment ago
                    ctx.toast(crate::i18n::t("It’s downloading already").as_str());
                    return;
                }
                b.set_sensitive(false);
                b.set_label(crate::i18n::t("Downloading").as_str());
                let ctx = ctx.clone();
                let b = b.clone();
                let sub = sub.clone();
                glib::spawn_future_local(async move {
                    let res = gio::spawn_blocking(move || {
                        crate::jobs::run(&format!("volume:{id}"), crate::fathers_data::title_of(id), "bibleapp-books-symbolic", None, || crate::fathers_data::download(id, &mut |_, _| {}))
                    })
                    .await;
                    match res {
                        Ok(Ok(())) => {
                            ctx.toast(crate::i18n::t("Downloaded. It’s in the Reading room").as_str());
                            b.set_sensitive(true);
                            b.set_label(crate::i18n::t("Remove").as_str());
                            b.add_css_class("flat");
                            sub.set_subtitle(crate::i18n::t("Downloaded · in the Reading room").as_str());
                            ctx.refresh_one("books");
                        }
                        Ok(Err(e)) => {
                            b.set_sensitive(true);
                            b.set_label(crate::i18n::t("Try again").as_str());
                            ctx.toast_download_failed(&e.to_string());
                        }
                        Err(_) => {
                            b.set_sensitive(true);
                            b.set_label(crate::i18n::t("Try again").as_str());
                        }
                    }
                });
            });
            row.add_suffix(&btn);
            row
    }

    /// The Quran, last on Start here: for study and comparison.
    fn quran_group(&self) -> adw::PreferencesGroup {
        let g = adw::PreferencesGroup::new();
        g.set_title(crate::i18n::t("The Quran").as_str());
        g.set_description(Some(&format!(
            "For study and comparison: the Arabic text with an English translation, verse by verse, read in the Reading room. {}",
            crate::fathers_data::QURAN_CREDIT
        )));
        g.add(&self.volume_row(crate::fathers_data::QURAN, "The Quran, Arabic and English"));
        g
    }

    /// "Personal copies": texts the person already owns, added from a file.
    /// The app never hosts or shares them.
    fn personal_copies(&self) -> adw::PreferencesGroup {
        let g = adw::PreferencesGroup::new();
        g.set_title(crate::i18n::t("Personal copies").as_str());
        g.set_description(Some(&crate::i18n::t("Many modern translations are still under copyright, so we can’t offer them for download. We believe Scripture should be free for everyone to read; until it is, you can add a copy you already have, as a SWORD module (.zip). It stays on this computer and is never shared. Please only add texts you have the right to use.")));
        let row = adw::ActionRow::builder()
            .title(crate::i18n::t("Add a SWORD module from a file").as_str())
            .subtitle(crate::i18n::t("A .zip with mods.d and modules folders").as_str())
            .activatable(true)
            .build();
        row.add_prefix(&gtk::Image::from_icon_name("document-open-symbolic"));
        let btn = gtk::Button::with_label(crate::i18n::t("Choose file…").as_str());
        btn.set_valign(gtk::Align::Center);
        row.add_suffix(&btn);
        row.set_activatable_widget(Some(&btn));
        let ctx = self.ctx.clone();
        btn.connect_clicked(move |b| {
            let win = b.root().and_downcast::<gtk::Window>();
            let c = ctx.clone();
            crate::carry::ask(&ctx, win.as_ref(), move |came| match came {
                Ok(added) => {
                    let lib = c.lib();
                    let names: Vec<String> = added.names.iter().map(|n| lib.modules.iter().find(|m| m.name.eq_ignore_ascii_case(n)).map_or(n.clone(), |m| m.description())).collect();
                    drop(lib);
                    c.toast(&format!("{} {}", crate::i18n::t("Added:"), names.join(", ")));
                    if !added.not.is_empty() {
                        c.toast(&format!("{} {}", crate::i18n::t("Couldn’t add it:"), added.not.join("; ")));
                    }
                }
                Err(e) => c.toast(&format!("{} {e}", crate::i18n::t("Couldn’t add it:"))),
            });
        });
        g.add(&row);
        g
    }

    fn other_traditions(&self, cat: &[RemoteModule]) -> adw::PreferencesGroup {
        let g = adw::PreferencesGroup::new();
        g.set_title(crate::i18n::t("Other traditions").as_str());
        g.set_description(Some(&crate::i18n::t("Texts used by groups outside historic Christianity as defined by the ecumenical creeds, such as the Nicene Creed. They are listed for study and comparison.")));
        let link_row = |title: &str, sub: &str, url: &'static str, ctx: Rc<Ctx>| {
            let row = adw::ActionRow::builder()
                .title(title)
                .subtitle(sub)
                .subtitle_lines(3)
                .build();
            let b = gtk::Button::from_icon_name("adw-external-link-symbolic");
            b.set_tooltip_text(Some(url));
            b.add_css_class("flat");
            b.set_valign(gtk::Align::Center);
            b.connect_clicked(move |_| {
                let _ = gtk::gio::AppInfo::launch_default_for_uri(
                    url,
                    None::<&gtk::gio::AppLaunchContext>,
                );
            });
            row.add_suffix(&b);
            let _ = ctx;
            row
        };
        g.add(&link_row(
            "New World Translation · Jehovah’s Witnesses",
            "Copyrighted by the Watch Tower Society and not offered by any free source, so it can’t be downloaded here. It can be read online.",
            "https://www.jw.org/en/library/bible/",
            self.ctx.clone(),
        ));
        let mormon: Vec<&RemoteModule> = cat
            .iter()
            .filter(|m| m.description().to_lowercase().contains("mormon"))
            .collect();
        if mormon.is_empty() {
            g.add(&link_row(
                "Book of Mormon · The Church of Jesus Christ of Latter-day Saints",
                "Not offered by your download sources. Latter-day Saints read it alongside the King James Bible. It can be read online.",
                "https://www.churchofjesuschrist.org/study/scriptures/bofm",
                self.ctx.clone(),
            ));
        } else {
            for m in mormon {
                g.add(&self.module_row(m));
            }
        }
        g
    }

    pub(super) fn render_browse(self: &Rc<Self>) {
        while let Some(c) = self.browse_list.first_child() {
            self.browse_list.remove(&c);
        }
        let q = self.search.text().to_lowercase();
        let sel = self.lang_dd.selected() as usize;
        let lang = if sel == 0 {
            None
        } else {
            self.langs.borrow().get(sel - 1).cloned()
        };
        let cat = self.catalogue.borrow();
        let mut groups: BTreeMap<u8, Vec<&RemoteModule>> = BTreeMap::new();
        let mut seen = std::collections::HashSet::new();
        for m in cat.iter() {
            if let Some(l) = &lang {
                if &m.lang() != l {
                    continue;
                }
            }
            if !q.is_empty()
                && !m.description().to_lowercase().contains(&q)
                && !m.name().to_lowercase().contains(&q)
            {
                continue;
            }
            if !seen.insert(m.name().to_lowercase()) {
                continue;
            }
            groups
                .entry(browse_key(&m.conf))
                .or_default()
                .push(m);
        }
        // every category, with counts for this language; until the catalogue
        // is here, how many works there are isn't known
        while let Some(c) = self.cat_list.first_child() {
            self.cat_list.remove(&c);
        }
        let mut selected = cat_row(&self.cat_list, "start", &crate::i18n::t("Start here"), "starred-symbolic", None);
        for k in self.kinds() {
            let n = if more::KINDS.contains(&k) { Some(more::count(k)) } else { (!cat.is_empty()).then(|| groups.get(&k).map_or(0, Vec::len)) };
            let (title, icon) = named(k);
            let r = cat_row(&self.cat_list, &format!("k{k}"), &title, icon, n);
            if self.category.get() == Some(k) {
                selected = r;
            }
        }
        self.cat_list.select_row(Some(&selected));
        let category = self.category.get();

        let errs = self.errors.borrow();
        if !errs.is_empty() {
            let l = gtk::Label::new(Some(&format!(
                "Some sources didn’t respond: {}",
                errs.join("; ")
            )));
            l.set_wrap(true);
            l.set_xalign(0.0);
            l.add_css_class("dim-label");
            l.add_css_class("caption");
            self.browse_list.append(&l);
        }
        let mut shown = 0;
        if let Some(k) = category.filter(|k| q.is_empty() && more::KINDS.contains(k)) {
            for g in self.to_get(k) {
                self.browse_list.append(&g);
            }
            return;
        }
        // the works come from your sources' catalogue, once it's fetched
        if cat.is_empty() && q.is_empty() {
            self.browse_list.append(&self.browse_status);
            return;
        }
        if q.is_empty() && category.is_none() {
            // in "All languages", suggest an English Bible
            let want = lang.clone().unwrap_or_else(|| "en".to_string());
            if let Some(best) = best_bible(
                cat.iter().filter(|m| m.lang() == want),
                |m| &m.conf,
                |m| m.name().to_string(),
            ) {
                let g = adw::PreferencesGroup::new();
                g.set_title(crate::i18n::t("Recommended Bible").as_str());
                g.set_description(Some(RECOMMEND_NOTE));
                g.add(&self.module_row(best));
                self.browse_list.append(&g);
                shown += 1;
            }
            let popular: Vec<&RemoteModule> = POPULAR
                .iter()
                .filter_map(|(name, _)| cat.iter().find(|m| m.name().eq_ignore_ascii_case(name)))
                .filter(|m| lang.as_ref().is_none_or(|l| &m.lang() == l))
                .collect();
            // one row per work, even when two module names carry the same text
            let mut dup = std::collections::HashSet::new();
            let popular: Vec<&RemoteModule> = popular
                .into_iter()
                .filter(|m| dup.insert(m.description().to_lowercase()))
                .collect();
            if !popular.is_empty() {
                let g = adw::PreferencesGroup::new();
                g.set_title(crate::i18n::t("Most popular").as_str());
                g.set_description(Some(crate::i18n::t("The Bibles and study works most people start with. Many well-known modern translations (NIV, ESV, NKJV, NASB) are copyrighted and aren’t offered for free download.").as_str()));
                self.offer_all(&g, "Most popular", "starred-symbolic", &popular);
                for m in popular {
                    shown += 1;
                    g.add(&self.module_row(m));
                }
                self.browse_list.append(&g);
            }
        }
        for k in WORKS.into_iter().chain([UNKNOWN]) {
            let Some(mods) = groups.remove(&k) else { continue };
            // a search looks through every kind; otherwise only the chosen one
            if q.is_empty() && category != Some(k) {
                continue;
            }
            let g = adw::PreferencesGroup::new();
            g.set_title(&crate::i18n::t(browse_label(k)));
            if q.is_empty() {
                self.offer_all(&g, browse_label(k), browse_icon(k), &mods);
            }
            for m in mods.into_iter().take(400) {
                shown += 1;
                g.add(&self.module_row(m));
            }
            self.browse_list.append(&g);
        }
        if !q.is_empty() {
            for g in self.found(&q) {
                shown += 1;
                self.browse_list.append(&g);
            }
        }
        if q.is_empty() && category.is_none() {
            self.browse_list.append(&self.personal_copies());
            shown += 1;
        }
        if q.is_empty() && category.is_none() && lang.as_deref().is_none_or(|l| l == "en") {
            self.browse_list.append(&self.other_traditions(&cat));
        }
        if q.is_empty() && category.is_none() {
            self.browse_list.append(&self.quran_group());
        }
        if shown == 0 {
            let l = gtk::Label::new(Some(if q.is_empty() { crate::i18n::ts("There’s none in this language. Choose another language above, or a category on the left.") } else { crate::i18n::ts("Nothing matches your search.") }));
            l.set_wrap(true);
            l.add_css_class("dim-label");
            l.set_margin_top(24);
            self.browse_list.append(&l);
        }
    }
}

impl Section for LibraryView {
    fn id(&self) -> &'static str {
        "library"
    }
    fn title(&self) -> &'static str { crate::i18n::ts("Downloads") }
    fn icon(&self) -> &'static str {
        "folder-download-symbolic"
    }
    fn widget(&self) -> gtk::Widget {
        self.root.clone().upcast()
    }
    fn shown(&self) {
        if self.cat_list.first_child().is_none() {
            if let Some(v) = self.me.borrow().upgrade() {
                v.render_browse();
                v.recall();
            }
        }
        self.catch_up();
        // the bar at the bottom was pressed: what's coming
        if crate::jobs::wanted() {
            self.tabs.set_visible_child_name("installed");
            *self.inst_cat.borrow_mut() = Some(NOW.into());
            self.render_installed();
            return;
        }
        // an article downloaded elsewhere since
        if self.turn.get() != crate::jobs::turn() || *self.articles.borrow() != crate::wiki::keys() {
            self.render_installed();
        }
        self.legal.set_reveal_child(self.legal_due());
        // asked for the church fathers' volumes: that group, with what you have
        if self.ctx.volumes_wanted.take() {
            self.tabs.set_visible_child_name("browse");
            self.category.set(Some(more::FATHERS));
            if let Some(v) = self.me.borrow().upgrade() {
                v.render_browse();
            }
            return;
        }
        // asked for a kind of work ("Get commentaries"): straight to it
        if let Some(k) = self.ctx.downloads_at.take() {
            self.tabs.set_visible_child_name("browse");
            self.category.set(Some(kind_order(k)));
            if let Some(v) = self.me.borrow().upgrade() {
                if self.catalogue.borrow().is_empty() {
                    v.load_catalogue();
                } else {
                    v.render_browse();
                }
            }
            return;
        }
        // with no Bible yet, start where the recommended one is
        if self.ctx.lib().of_kind(Kind::Bible).is_empty() {
            self.tabs.set_visible_child_name("browse");
        }
    }
    fn refresh(&self) {
        self.render_installed();
        // Browse says what's here too: drawn again when you come to it
        self.stale.set(true);
        // (after one download its row says so, and the list keeps its place)
        if crate::jobs::ended() && self.cat_list.first_child().is_some() {
            if let Some(v) = self.me.borrow().upgrade() {
                v.render_browse();
            }
        }
        self.legal.set_reveal_child(self.legal_due());
        let _ = &self.browse_box;
    }
}

#[cfg(test)]
mod approach_tests {
    use super::approach;
    #[test]
    fn translations_by_approach() {
        assert_eq!(approach("King James Version (1769) with Strongs Numbers"), Some("Word for word"));
        assert_eq!(approach("Young's Literal Translation (1898)"), Some("Word for word"));
        assert_eq!(approach("World English Bible"), Some("Word for word"));
        assert_eq!(approach("New International Reader's Version"), Some("Thought for thought"));
        assert_eq!(approach("NET Bible® (New English Translation)"), Some("Thought for thought"));
        assert_eq!(approach("The Message"), Some("Paraphrase"));
        assert_eq!(approach("Bible in Basic English"), None);
    }
}

#[cfg(test)]
mod page_tests {
    use super::*;
    use crate::testutil::{descendants, gtk_test, has_text, label_texts};
    use bible_sword::conf::Conf;

    fn remote(conf: &str) -> RemoteModule {
        RemoteModule {
            source: bible_sword::install::Source { name: "CrossWire".into(), url: "https://example.org".into(), enabled: true },
            conf: Conf::parse(conf).unwrap(),
        }
    }

    /// A small catalogue with one of each kind, so no test needs the internet.
    fn catalogue() -> Vec<RemoteModule> {
        vec![
            remote("[KJV]\nDescription=King James Version (1769) with Strongs Numbers\nModDrv=zText\nLang=en\nFeature=StrongsNumbers\nGlobalOptionFilter=OSISFootnotes\nGlobalOptionFilter=OSISRedLetterWords\nGlobalOptionFilter=OSISScripref\n"),
            remote("[YLT]\nDescription=Young's Literal Translation (1898)\nModDrv=zText\nLang=en\n"),
            remote("[RV1909]\nDescription=Reina-Valera 1909\nModDrv=zText\nLang=es\n"),
            remote("[MHC]\nDescription=Matthew Henry's Concise Commentary\nModDrv=zCom\nLang=en\n"),
            remote("[Easton]\nDescription=Easton's Bible Dictionary\nModDrv=zLD\nLang=en\n"),
            remote("[Pilgrim]\nDescription=The Pilgrim's Progress\nModDrv=RawGenBook\nLang=en\n"),
            remote("[ABSMaps]\nDescription=Bible maps\nModDrv=RawGenBook\nCategory=Maps\nLang=en\n"),
            remote("[JosephSmith]\nDescription=Joseph Smith Translation\nModDrv=zText\nCategory=Cults / Unorthodox / Questionable Material\nLang=en\n"),
        ]
    }

    fn page() -> Rc<LibraryView> {
        let v = LibraryView::new(&crate::testutil::ctx());
        v.show_catalogue(catalogue(), vec![]);
        v
    }

    #[test]
    fn kinds_sort_into_the_right_categories() {
        let keys: Vec<u8> = catalogue().iter().map(|m| browse_key(&m.conf)).collect();
        assert_eq!(keys[0], keys[1], "two Bibles, one category");
        assert_eq!(browse_key(&catalogue()[6].conf), 6, "maps");
        assert_eq!(browse_key(&catalogue()[7].conf), 7, "other traditions");
        assert_eq!(browse_label(6), "Maps and pictures");
        assert_eq!(browse_label(7), "Other traditions");
        assert_eq!(browse_label(0), Kind::Bible.label());
    }

    #[test]
    fn languages_have_names() {
        assert_eq!(crate::lang::lang_name("en"), "English");
        assert_eq!(crate::lang::lang_name("es"), "Español", "each language in its own name");
        assert!(!crate::lang::lang_name("grc").is_empty());
    }

    #[test]
    fn start_here_lists_categories_with_counts() {
        gtk_test(|| {
            let v = page();
            let cats = label_texts(v.cat_list.upcast_ref()).join("|");
            for want in ["Start here", "Maps and pictures", "Other traditions"] {
                assert!(cats.contains(want), "{want} in {cats}");
            }
        });
    }

    #[test]
    fn each_category_shows_only_its_works() {
        gtk_test(|| {
            let v = page();
            let root: gtk::Widget = v.browse_list.clone().upcast();
            v.category.set(Some(1));
            v.render_browse();
            assert!(has_text(&root, "Matthew Henry"));
            assert!(!has_text(&root, "Young"));
            v.category.set(Some(7));
            v.render_browse();
            assert!(has_text(&root, "Joseph Smith"));
            v.category.set(Some(6));
            v.render_browse();
            assert!(has_text(&root, "Bible maps"));
        });
    }

    #[test]
    fn a_category_that_empties_says_so() {
        gtk_test(|| {
            let v = page();
            v.category.set(Some(5));
            v.catalogue.borrow_mut().retain(|m| m.name() == "KJV");
            v.render_browse();
            assert_eq!(v.category.get(), Some(5), "it's still the one you picked");
            assert!(has_text(v.browse_list.upcast_ref(), "There’s none in this language"));
        });
    }

    #[test]
    fn search_narrows_the_list() {
        gtk_test(|| {
            let v = page();
            let root: gtk::Widget = v.browse_list.clone().upcast();
            v.category.set(Some(0));
            v.search.set_text("young");
            v.render_browse();
            assert!(has_text(&root, "Young"));
            assert!(!has_text(&root, "Reina"));
        });
    }

    #[test]
    fn the_language_menu_lists_catalogue_languages() {
        gtk_test(|| {
            let v = page();
            let langs = v.langs.borrow().clone();
            assert!(langs.contains(&"en".to_string()) && langs.contains(&"es".to_string()), "{langs:?}");
            let es = langs.iter().position(|l| l == "es").unwrap();
            v.category.set(Some(0));
            v.lang_dd.set_selected(es as u32 + 1);
            v.render_browse();
            let root: gtk::Widget = v.browse_list.clone().upcast();
            assert!(has_text(&root, "Reina"));
            assert!(!has_text(&root, "Young"));
        });
    }

    #[test]
    fn a_catalogue_row_shows_name_language_and_tags() {
        gtk_test(|| {
            let v = page();
            let row = v.module_row(&catalogue()[0]);
            let all = label_texts(row.upcast_ref()).join("|") + &row.subtitle().map(|s| s.to_string()).unwrap_or_default();
            assert!(all.contains("KJV") && all.contains("English"), "{all}");
            assert!(all.contains("Word for word"), "{all}");
        });
    }

    #[test]
    fn installed_bibles_are_listed() {
        gtk_test(|| {
            let v = page();
            v.render_installed();
            if v.ctx.lib().of_kind(Kind::Bible).is_empty() {
                return;
            }
            assert!(has_text(v.installed.upcast_ref(), "Bibles") || has_text(v.installed.upcast_ref(), "Bible"));
        });
    }

    #[test]
    fn church_fathers_quran_and_personal_copies_have_groups() {
        gtk_test(|| {
            let v = page();
            assert!(has_text(v.quran_group().upcast_ref(), "Quran"));
            let mine = v.personal_copies();
            assert!(button(mine.upcast_ref(), "Import").is_some() || has_text(mine.upcast_ref(), "copy"));
            let other = v.other_traditions(&catalogue());
            assert!(has_text(other.upcast_ref(), "New World Translation"));
            assert!(has_text(other.upcast_ref(), "Book of Mormon"), "a link when no source has it");
            let row = v.volume_row("anf01", "The Apostolic Fathers");
            assert!(row.title().contains("Apostolic"));
        });
    }

    #[test]
    fn a_source_with_the_book_of_mormon_offers_it_for_download() {
        gtk_test(|| {
            let v = page();
            let mut cat = catalogue();
            cat.push(remote("[BoM]\nDescription=The Book of Mormon\nModDrv=RawGenBook\nLang=en\n"));
            let other = v.other_traditions(&cat);
            assert!(has_text(other.upcast_ref(), "BoM"), "{:?}", label_texts(other.upcast_ref()));
        });
    }

    #[test]
    fn english_is_chosen_first_when_offered() {
        gtk_test(|| {
            let v = page();
            let en = v.langs.borrow().iter().position(|l| l == "en").unwrap();
            assert_eq!(v.lang_dd.selected(), en as u32 + 1);
            assert_eq!(v.browse_stack.visible_child_name().as_deref(), Some("list"));
        });
    }

    #[test]
    fn an_empty_catalogue_says_what_went_wrong() {
        gtk_test(|| {
            let v = LibraryView::new(&crate::testutil::ctx());
            v.show_catalogue(vec![], vec!["CrossWire: timed out".into()]);
            assert_eq!(v.browse_stack.visible_child_name().as_deref(), Some("list"));
            let d = v.browse_status.description().unwrap_or_default();
            assert!(d.contains("not connected") && !d.contains("CrossWire: "), "in plain words: {d}");
        });
    }

    #[test]
    fn the_copyright_note_shows_until_read() {
        gtk_test(|| {
            let v = page();
            assert!(v.legal_due());
            v.legal_seen.set(true);
            assert!(!v.legal_due());
        });
    }

    use crate::testutil::button;

    #[test]
    fn topical_indexes_are_their_own_category() {
        let nave = remote("[Nave]\nDescription=Nave's Topical Bible\nModDrv=RawLD4\nLang=en\n");
        let torrey = remote("[Torrey]\nDescription=Torrey's New Topical Textbook\nModDrv=RawLD\nLang=en\n");
        let easton = remote("[Easton]\nDescription=Easton's Bible Dictionary\nModDrv=zLD\nLang=en\n");
        assert_eq!(browse_key(&nave.conf), TOPICAL_KEY);
        assert_eq!(browse_key(&torrey.conf), TOPICAL_KEY);
        assert_ne!(browse_key(&easton.conf), TOPICAL_KEY, "a dictionary stays a dictionary");
        assert_eq!(browse_label(TOPICAL_KEY), "Topical indexes");
    }

    /// Each category's id, name, icon and count, but for the first.
    fn cats(l: &gtk::ListBox) -> Vec<(String, String, String, Option<usize>)> {
        std::iter::successors(l.first_child(), |r| r.next_sibling())
            .skip(1)
            .map(|r| {
                let said = crate::testutil::label_texts(&r);
                let icon = descendants(&r).into_iter().find_map(|w| w.downcast::<gtk::Image>().ok()).unwrap().icon_name().unwrap();
                (r.widget_name().into(), said[0].clone(), icon.into(), said.get(1).and_then(|n| n.parse().ok()))
            })
            .collect()
    }

    /// The owner, of Installed and Browse: "it should be the EXACT SAME
    /// CATEGORIES". With a catalogue and without, with books and with none.
    #[test]
    fn installed_and_browse_have_the_very_same_categories() {
        gtk_test(|| {
            for ctx in [crate::testutil::ctx(), crate::testutil::ctx_with_books()] {
                let v = LibraryView::new(&ctx);
                let same = |when: &str| {
                    v.render_installed();
                    v.render_browse();
                    let names = |l: &gtk::ListBox| cats(l).into_iter().map(|c| (c.0, c.1, c.2)).collect::<Vec<_>>();
                    assert_eq!(names(&v.inst_cats), names(&v.cat_list), "{when}");
                    assert!(names(&v.cat_list).len() >= 14, "all of them, always");
                };
                same("no catalogue");
                assert_eq!(cats(&v.cat_list)[0].3, None, "how many Bibles there are isn't known yet");
                assert!(cats(&v.inst_cats).iter().all(|c| c.3.is_some()));
                v.show_catalogue(catalogue(), vec![]);
                same("a catalogue");
                assert_eq!(cats(&v.cat_list)[0].3, Some(2), "two in English");
                v.catalogue.borrow_mut().push(remote("[Odd]\nDescription=Odd\nModDrv=Strange\nLang=en\n"));
                same("a work of no known kind");
            }
        });
    }

    #[test]
    fn a_category_with_nothing_here_says_so_and_leads_to_browse() {
        gtk_test(|| {
            let v = LibraryView::new(&crate::testutil::ctx_with_books());
            let _w = crate::testutil::in_window(&v.widget());
            v.tabs.set_visible_child_name("installed");
            *v.inst_cat.borrow_mut() = Some("k101".into());
            v.fill_installed_cats();
            assert!(v.inst_none.is_visible() && v.tracked_groups().iter().all(|g| !g.is_visible()));
            button(v.inst_none.upcast_ref(), "Browse").unwrap().emit_clicked();
            assert_eq!(v.tabs.visible_child_name().as_deref(), Some("browse"));
            assert_eq!(v.category.get(), Some(more::FATHERS));
            assert!(has_text(v.browse_list.upcast_ref(), "Church fathers"));
        });
    }

    /// QA: Browse said "Downloaded" of what had just been removed.
    #[test]
    fn browse_knows_what_was_removed_when_you_come_back() {
        gtk_test(|| {
            crate::stories::put_samples();
            std::fs::create_dir_all(crate::stories::heard(3).parent().unwrap()).unwrap();
            std::fs::write(crate::stories::heard(3), b"x").unwrap();
            let v = LibraryView::new(&crate::testutil::ctx());
            v.category.set(Some(more::STORIES));
            v.tabs.set_visible_child_name("browse");
            v.render_browse();
            let here = || crate::testutil::label_texts(v.browse_list.upcast_ref()).iter().filter(|t| *t == "Downloaded").count();
            assert_eq!(here(), 1);
            v.tabs.set_visible_child_name("installed");
            crate::stories::remove().unwrap();
            v.refresh();
            v.tabs.set_visible_child_name("browse");
            assert_eq!(here(), 0);
        });
    }

    /// The count beside each category in the Installed list; None when
    /// there's nothing.
    fn inst_count(v: &LibraryView, title: &str) -> Option<usize> {
        cats(&v.inst_cats).into_iter().find(|c| c.1 == title).and_then(|c| c.3).filter(|n| *n > 0)
    }

    /// The owner: "browse has less categories than installed that cannot be
    /// true", and "50 of 1" beside the children's stories.
    #[test]
    fn browse_has_all_there_is_and_installed_only_what_s_here() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx_with_books();
            let _ = crate::stories::remove();
            let v = LibraryView::new(&ctx);
            v.render_browse();
            let texts = |w: &gtk::ListBox| crate::testutil::label_texts(w.upcast_ref());
            for k in more::KINDS {
                let at = texts(&v.cat_list);
                let i = at.iter().position(|t| *t == more::name(k)).unwrap_or_else(|| panic!("{} is in Browse", more::name(k)));
                assert_eq!(at[i + 1], more::count(k).to_string());
                v.category.set(Some(k));
                v.render_browse();
                assert_eq!(v.category.get(), Some(k), "without a catalogue too");
                let gs: Vec<_> = descendants(v.browse_list.upcast_ref()).into_iter().filter(|w| w.is::<adw::PreferencesGroup>()).collect();
                assert!(!gs.is_empty() && descendants(&gs[0]).iter().any(|w| w.is::<adw::ActionRow>()), "{}", more::name(k));
                // (another test may be keeping an article just now)
                if [more::FATHERS, more::STORIES, more::AUDIO].contains(&k) {
                    assert_eq!(inst_count(&v, &more::name(k)), None, "none of it is here");
                }
            }
            assert_eq!(more::count(more::FATHERS), 37, "9 + 14 + 14, as the README says");
            // each story's recording is there to choose
            v.category.set(Some(more::STORIES));
            v.render_browse();
            let rows = || descendants(v.browse_list.upcast_ref()).into_iter().filter(|w| w.is::<adw::ActionRow>()).count();
            assert_eq!(rows(), 52);
            assert!(has_text(v.browse_list.upcast_ref(), "Bible in Basic English"), "the owner: the kids' Bible is in their section too");
            assert!(has_text(v.browse_list.upcast_ref(), "3. The Flood"));
            // one of them comes: it's in Installed, with a count of its own
            crate::stories::put_samples();
            std::fs::create_dir_all(crate::stories::heard(3).parent().unwrap()).unwrap();
            std::fs::write(crate::stories::heard(3), b"x").unwrap();
            v.refresh();
            assert_eq!(inst_count(&v, "Stories for children"), Some(2), "{:?}", texts(&v.inst_cats));
            assert!(!texts(&v.inst_cats).iter().any(|t| t.contains(" of ")), "{:?}", texts(&v.inst_cats));
            let _ = crate::stories::remove();
        });
    }

    #[test]
    fn articles_are_listed_by_what_they_re_about_and_found() {
        gtk_test(|| {
            let v = LibraryView::new(&crate::testutil::ctx_with_books());
            v.category.set(Some(more::BRITANNICA));
            v.render_browse();
            let _w = crate::testutil::in_window(&v.widget());
            let list = || v.browse_list.clone().upcast::<gtk::Widget>();
            for k in crate::shelf::KINDS {
                assert!(has_text(&list(), &k.name()), "{}", k.name());
            }
            let people = || crate::testutil::find_named(&list(), "Britannica-People").and_downcast::<adw::ExpanderRow>().unwrap();
            let rows = || descendants(people().upcast_ref()).into_iter().filter(|w| w.is::<adw::ActionRow>()).count() - 1;
            assert_eq!(rows(), 0, "made when it's opened");
            people().set_expanded(true);
            assert_eq!(rows(), 20);
            let look = crate::testutil::find_named(people().upcast_ref(), "find-one").and_downcast::<gtk::SearchEntry>().unwrap();
            look.set_text("jesus");
            look.emit_by_name::<()>("search-changed", &[]);
            assert!((1..20).contains(&rows()) && has_text(people().upcast_ref(), "Jesus"), "{}", rows());
            // drawn again, as after a download: it's as it was
            v.render_browse();
            assert!(people().is_expanded() && (1..20).contains(&rows()));
            // and Browse's own search goes through them too
            v.search.set_text("augustine");
            v.render_browse();
            assert!(has_text(&list(), "Articles · Wikipedia") && has_text(&list(), "Augustine"));
        });
    }

    #[test]
    fn every_installed_count_matches_the_rows_shown() {
        crate::testutil::gtk_test(|| {
            let v = LibraryView::new(&crate::testutil::ctx_with_books());
            v.refresh();
            for g in v.tracked_groups() {
                let t = g.title().to_string();
                if t.is_empty() {
                    continue;
                }
                // count by hand: rows in lists, an expander's header not included
                // an item is an ActionRow that isn't an expander's own header
                // (the header is the expander's first ActionRow inside it)
                let all = crate::testutil::descendants(g.upcast_ref());
                let headers: Vec<gtk::Widget> = all
                    .iter()
                    .filter(|w| w.is::<adw::ExpanderRow>())
                    .filter_map(|e| crate::testutil::descendants(e).into_iter().find(|w| w.is::<adw::ActionRow>()))
                    .collect();
                let listed = all.iter().filter(|w| w.is::<adw::ActionRow>() && !headers.contains(w)).count();
                let here = v.marks.borrow()[&t].1;
                assert_eq!(inst_count(&v, &t), Some(here.unwrap_or(listed)), "{t}");
            }
        });
    }

    #[test]
    fn installed_has_the_same_category_list_and_it_filters() {
        crate::testutil::gtk_test(|| {
            let v = LibraryView::new(&crate::testutil::ctx_with_books());
            v.refresh();
            let cats = crate::testutil::label_texts(v.inst_cats.upcast_ref());
            assert_eq!(cats.first().map(String::as_str), Some("All"));
            assert!(cats.iter().any(|c| c == "Topical indexes"), "the test index has its category: {cats:?}");
            // pick one: only that group shows
            *v.inst_cat.borrow_mut() = Some(format!("k{TOPICAL_KEY}"));
            v.fill_installed_cats();
            let shown: Vec<String> = v.tracked_groups().iter().filter(|g| g.is_visible()).map(|g| g.title().to_string()).collect();
            assert_eq!(shown, ["Topical indexes"]);
            // back to all
            *v.inst_cat.borrow_mut() = None;
            v.fill_installed_cats();
            assert!(v.tracked_groups().iter().all(|g| g.is_visible()));
        });
    }

    /// The owner: "give me a list of everything that has been downloaded
    /// (including Wikipedia and Britannica) … keep icons in both places".
    #[test]
    fn what_s_installed_lists_the_articles_and_every_kind_has_its_icon() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx_with_books();
            let v = LibraryView::new(&ctx);
            v.refresh();
            let title = crate::i18n::t("Articles · Britannica 1911");
            let before = inst_count(&v, &title);
            assert_eq!(before, None, "{:?}", crate::testutil::label_texts(v.inst_cats.upcast_ref()));
            let key = crate::wiki::book_key("Obad", crate::wiki::From::Britannica);
            let dir = crate::wiki::dir().join(&key);
            std::fs::create_dir_all(&dir).unwrap();
            let art = crate::wiki::Article { title: "Obadiah".into(), url: "https://en.wikisource.org/wiki/X".into(), fetched: "2026-12-30".into(), blocks: vec![crate::wiki::Block::Para { markup: "A prophet.".into() }], from: crate::wiki::From::Britannica, rev: 0, checked: String::new(), short: false };
            std::fs::write(dir.join("article.json"), serde_json::to_string(&art).unwrap()).unwrap();
            // downloaded elsewhere in the app: here as soon as the page is
            v.shown();
            assert_eq!(inst_count(&v, &title), Some(1));
            let g = v.tracked_groups().into_iter().find(|g| g.title() == title).unwrap();
            assert!(crate::testutil::has_text(g.upcast_ref(), "Obadiah"));
            assert!(crate::testutil::label_texts(g.upcast_ref()).iter().any(|t| t.starts_with("Book introductions · Obadiah")));
            // pressed, it's read here
            let win = adw::ApplicationWindow::builder().default_width(900).default_height(700).build();
            let _ = ctx.window.set(win.clone());
            win.present();
            crate::article::open(&ctx, &key);
            crate::testutil::pump();
            assert!(crate::testutil::has_text(win.visible_dialog().expect("the article").upcast_ref(), "A prophet."));
            crate::wiki::remove(&key);
            v.shown();
            assert_eq!(inst_count(&v, &title), None);
            // an icon beside every kind, and one the desktop has
            let theme = gtk::IconTheme::for_display(&gtk::gdk::Display::default().unwrap());
            let mut row = v.inst_cats.first_child();
            while let Some(r) = row {
                let i = crate::testutil::descendants(&r).into_iter().find_map(|w| w.downcast::<gtk::Image>().ok()).expect("an icon");
                let name = i.icon_name().unwrap();
                assert!(name.starts_with("bibleapp-") || theme.has_icon(&name), "{name}");
                row = r.next_sibling();
            }
        });
    }

    #[test]
    fn the_children_s_stories_are_listed_and_can_be_removed() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let _ = crate::stories::remove();
            let v = LibraryView::new(&ctx);
            v.refresh();
            assert!(!has_text(v.installed.upcast_ref(), "Stories for children"), "not without the page they're for");
            crate::stories::put_samples();
            v.refresh();
            let row = crate::testutil::find_named(v.installed.upcast_ref(), "stories-row").expect("listed");
            assert!(has_text(v.installed.upcast_ref(), "Stories for children"));
            crate::testutil::buttons(&row)[0].emit_clicked();
            assert!(!crate::stories::have(), "removed");
        });
    }

    /// The owner: "sources should be in the settings … it should open in the
    /// middle, not as a dropdown on the side".
    #[test]
    fn the_button_on_downloads_opens_preferences_on_its_sources() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let v = LibraryView::new(&ctx);
            let b = crate::testutil::find_named(&v.widget(), "dl-sources").and_downcast::<gtk::Button>().expect("the sources button");
            assert!(b.tooltip_text().is_some());
            let _ = ctx.stack.set(gtk::Stack::new());
            b.emit_clicked();
            assert_eq!(ctx.prefs_page.take(), Some("downloads"));
        });
    }
}
