//! The Library: modules you have, and modules you can download from SWORD sources.

use crate::ctx::{sidebar_button, Ctx, Section};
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
    /// the downloads as last listed
    turn: std::cell::Cell<u64>,
    marks: RefCell<BTreeMap<String, (&'static str, Option<usize>)>>,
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
        .map(|f| f.label())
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

fn browse_label(key: u8, conf: &bible_sword::conf::Conf) -> &'static str {
    match key {
        TOPICAL_KEY => "Topical indexes",
        6 => "Maps and pictures",
        7 => "Other traditions",
        _ => Kind::from_conf(conf).label(),
    }
}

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
    fn mark(&self, g: &adw::PreferencesGroup, icon: &'static str, here: Option<usize>) {
        self.marks.borrow_mut().insert(g.title().to_string(), (icon, here));
    }

    /// The church fathers, one volume at a time from CCEL.
    fn render_fathers(&self) {
        let g = adw::PreferencesGroup::builder()
            .title(crate::i18n::t("Church fathers").as_str())
            .description("The Ante-Nicene and Nicene and Post-Nicene Fathers (Roberts, Donaldson and Schaff, public domain), from the Christian Classics Ethereal Library. Each volume is about 3–10 MB and reads offline in the Reading room.")
            .build();
        g.set_widget_name("libgroup");
        let mut series: Vec<(&str, adw::ExpanderRow)> = Vec::new();
        for (id, ser, title) in crate::fathers_data::VOLUMES {
            let exp = match series.iter().find(|s| s.0 == ser) {
                Some(s) => s.1.clone(),
                None => {
                    let e = adw::ExpanderRow::builder().title(ser).build();
                    g.add(&e);
                    series.push((ser, e.clone()));
                    e
                }
            };
            let row = self.volume_row(id, title);
            exp.add_row(&row);
        }
        for (ser, e) in &series {
            let n = crate::fathers_data::VOLUMES
                .iter()
                .filter(|v| v.1 == *ser && crate::fathers_data::is_installed(v.0))
                .count();
            let total = crate::fathers_data::VOLUMES.iter().filter(|v| v.1 == *ser).count();
            e.set_subtitle(&format!("{n} of {total} volumes downloaded"));
        }
        let left: Vec<_> = crate::fathers_data::VOLUMES.iter().filter(|v| !crate::fathers_data::is_installed(v.0)).collect();
        self.mark(&g, "bibleapp-books-symbolic", Some(crate::fathers_data::VOLUMES.len() - left.len()));
        let items = left
            .into_iter()
            .map(|v| crate::jobs::Item {
                key: format!("volume:{}", v.0),
                name: v.2.to_string(),
                bytes: None,
                ask: Some(crate::fathers_data::url(v.0)),
                wait: 2,
                get: Arc::new(|| crate::fathers_data::download(v.0, &mut |_, _| {}).map_err(|e| e.to_string())),
            })
            .collect();
        crate::jobs::offer(&self.ctx, &g, &crate::i18n::t("Church fathers"), "bibleapp-books-symbolic", items);
        self.installed.add(&g);
    }

    /// The legal notice shows until it has been read once ("Understood").
    fn legal_due(&self) -> bool {
        let c = self.ctx.config.borrow();
        c.legal_notice && !self.legal_seen.get() && !c.dismissed_tips.iter().any(|t| t == "legal")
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
            .width_request(250)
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
        let lang_dd = gtk::DropDown::from_strings(&["All languages"]);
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
            .title(crate::i18n::t("Browse the library").as_str())
            .description(crate::i18n::t("Fetch the catalogue from your sources to see Bibles, commentaries and books you can download.").as_str())
            .build();
        let fetch = gtk::Button::with_label(crate::i18n::t("Load catalogue").as_str());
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
        browse_stack.add_named(&browse_status, Some("status"));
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
            .width_request(250)
            .build();
        let list_page = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        list_page.append(&cat_scroll);
        list_page.append(&gtk::Separator::new(gtk::Orientation::Vertical));
        list_scroll.set_hexpand(true);
        list_page.append(&list_scroll);
        browse_stack.add_named(&list_page, Some("list"));
        let browse_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let bar_clamp = adw::Clamp::builder().maximum_size(860).child(&bar).build();
        bar_clamp.set_margin_top(12);
        bar_clamp.set_margin_start(12);
        bar_clamp.set_margin_end(12);
        bar_clamp.set_margin_bottom(12);
        browse_box.append(&bar_clamp);
        browse_box.append(&browse_stack);
        stack.add_titled_with_icon(
            &browse_box,
            Some("browse"),
            crate::i18n::ts("Browse"),
            "folder-download-symbolic",
        );

        // legal notice
        let legal_label = gtk::Label::new(None);
        legal_label.set_markup("<b>Before you download:</b> in some countries owning or reading religious texts is restricted or illegal. Please take precautions. Everything here works offline once installed. You can turn this notice off in Preferences.");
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
        let sw = adw::ViewSwitcher::new();
        sw.set_stack(Some(&stack));
        sw.set_policy(adw::ViewSwitcherPolicy::Wide);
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

        let v = Rc::new(LibraryView {
            ctx: ctx.clone(),
            root,
            installed,
            inst_cats: inst_cats.clone(),
            inst_cat: RefCell::new(None),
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
            me: RefCell::new(std::rc::Weak::new()),
        });
        *v.me.borrow_mut() = Rc::downgrade(&v);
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
                if !c.dismissed_tips.iter().any(|t| t == "legal") {
                    c.dismissed_tips.push("legal".into());
                }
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
            self.mark(&g, "folder-download-symbolic", Some(n));
            self.installed.add(&g);
        }
        if lib.modules.is_empty() {
            let g = adw::PreferencesGroup::new();
            g.set_widget_name("libgroup");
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
            g.set_title(&crate::i18n::t(browse_label(key, &mods[0].conf)));
            self.mark(&g, browse_icon(key), None);
            for m in mods {
                let mut sub = vec![m.abbreviation(), crate::lang::lang_name(&m.lang()), m.license()];
                if !m.user_installed {
                    sub.push("installed by your system".into());
                }
                if m.is_locked() {
                    sub.push("locked".into());
                } else if !m.is_readable() && matches!(m.kind, Kind::Bible | Kind::Commentary) {
                    sub.push("format not supported yet".into());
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
                if m.user_installed {
                    let rm = gtk::Button::with_label(crate::i18n::t("Remove").as_str());
                    rm.set_valign(gtk::Align::Center);
                    rm.add_css_class("flat");
                    let ctx = self.ctx.clone();
                    let mm = m.clone();
                    rm.connect_clicked(move |b| {
                        // two-step confirm instead of a dialog
                        if b.label().as_deref() == Some("Remove") {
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
        // what you have comes first; study packs, church fathers and audio follow
        // interlinear data packs
        let g = adw::PreferencesGroup::builder()
            .title(crate::i18n::t("Interlinear · STEP Bible").as_str())
            .description(crate::i18n::t("Greek and Hebrew word by word, with glosses, grammar and a brief lexicon. Data from STEP Bible (Tyndale House, Cambridge), CC BY 4.0.").as_str())
            .build();
        g.set_widget_name("libgroup");
        for pack in bible_step::Pack::all() {
            let installed = bible_step::is_installed(pack);
            let row = adw::ActionRow::builder()
                .title(pack.title())
                .subtitle(if installed { crate::i18n::ts("Installed · works offline") } else {
                    pack.description()
                })
                .build();
            row.set_subtitle_lines(3);
            let btn = gtk::Button::with_label(if installed { crate::i18n::ts("Remove") } else { crate::i18n::ts("Download") });
            btn.set_valign(gtk::Align::Center);
            row.add_suffix(&crate::jobs::strip(&format!("pack:{}", pack.id()), Some(&btn)));
            if installed {
                btn.add_css_class("flat");
            }
            let ctx = self.ctx.clone();
            btn.connect_clicked(move |b| {
                if bible_step::is_installed(pack) {
                    if b.label().as_deref() == Some("Remove") {
                        b.set_label(crate::i18n::t("Confirm remove").as_str());
                        b.add_css_class("destructive-action");
                        b.remove_css_class("flat");
                        return;
                    }
                    let _ = bible_step::remove(pack);
                    ctx.toast(&format!("Removed: {}", pack.title()));
                    ctx.refresh_all();
                    return;
                }
                b.set_sensitive(false);
                b.set_label(crate::i18n::t("Downloading").as_str());
                let ctx = ctx.clone();
                let b = b.clone();
                glib::spawn_future_local(async move {
                    let res = gio::spawn_blocking(move || {
                        crate::jobs::run(&format!("pack:{}", pack.id()), pack.title(), "bibleapp-words-symbolic", Some(pack.bytes()), || bible_step::download(pack, &mut |_, _| {}))
                    })
                    .await;
                    match res {
                        Ok(Ok(())) => {
                            ctx.toast(&format!("Downloaded: {}", pack.title()));
                            ctx.refresh_all();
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
            g.add(&row);
        }
        let left: Vec<_> = bible_step::Pack::all().into_iter().filter(|p| !bible_step::is_installed(*p)).collect();
        self.mark(&g, "bibleapp-words-symbolic", Some(bible_step::Pack::all().len() - left.len()));
        let items = left
            .into_iter()
            .map(|p| crate::jobs::Item {
                key: format!("pack:{}", p.id()),
                name: p.title().to_string(),
                bytes: Some(p.bytes()),
                ask: None,
                wait: 0,
                get: Arc::new(move || bible_step::download(p, &mut |_, _| {}).map_err(|e| e.to_string())),
            })
            .collect();
        crate::jobs::offer(&self.ctx, &g, &crate::i18n::t("Interlinear · STEP Bible"), "bibleapp-words-symbolic", items);
        self.installed.add(&g);
        self.render_fathers();
        self.render_articles();
        self.render_stories();
        self.render_audio();
        self.fill_installed_cats();
    }

    /// The encyclopedia articles you've downloaded, wherever in the app that
    /// was, and the way to get those on the books.
    fn render_articles(&self) {
        use crate::i18n::t;
        use crate::wiki::From;
        *self.articles.borrow_mut() = crate::wiki::keys();
        let all = crate::wiki::all();
        for (from, title) in [From::Wikipedia, From::Britannica].map(|f| (f, crate::article::articles_of(f))) {
            let g = adw::PreferencesGroup::builder().title(&title).build();
            g.set_widget_name("libgroup");
            let mine: Vec<&crate::wiki::Saved> = all.iter().filter(|a| a.from == from).collect();
            self.mark(&g, "accessories-dictionary-symbolic", Some(mine.len()));
            let took: u64 = mine.iter().map(|a| a.bytes).sum();
            let about = t("On the books, people, writers and events of the Bible. Press one to read it.");
            g.set_description(Some(&if mine.is_empty() { about } else { format!("{about} {} · {}", mine.len(), bible_core::audio::size(took)) }));
            for a in &mine {
                let row = adw::ActionRow::builder()
                    .title(glib::markup_escape_text(&a.title).as_str())
                    .subtitle(glib::markup_escape_text(&format!("{} · {} · {}{}", article_on(&a.key), bible_core::audio::size(a.bytes), a.fetched, if a.checked.is_empty() { String::new() } else { format!(" · {} {}", t("still the newest on"), a.checked) })).as_str())
                    .activatable(true)
                    .build();
                let (c, k) = (self.ctx.clone(), a.key.clone());
                row.connect_activated(move |_| crate::article::open(&c, &k));
                let rm = gtk::Button::builder().icon_name("user-trash-symbolic").valign(gtk::Align::Center).css_classes(["flat"]).tooltip_text(t("Remove this article")).build();
                let (c, k) = (self.ctx.clone(), a.key.clone());
                rm.connect_clicked(move |_| {
                    crate::wiki::remove(&k);
                    c.refresh_all();
                });
                let up = gtk::Button::builder().icon_name("view-refresh-symbolic").valign(gtk::Align::Center).css_classes(["flat"]).tooltip_text(t("Get it again, if there’s a newer one")).build();
                up.set_widget_name("article-newer");
                let (c, k, ti) = (self.ctx.clone(), a.key.clone(), a.title.clone());
                up.connect_clicked(move |_| {
                    if c.config.borrow().offline {
                        return c.toast(&t("Work offline is on. Turn it off in Preferences to download."));
                    }
                    let (c, k, ti) = (c.clone(), k.clone(), ti.clone());
                    glib::spawn_future_local(async move {
                        match crate::article::get_newer(k, ti.clone()).await {
                            Ok(new) => c.toast(&format!("{ti}: {}", if new { t("updated") } else { t("already the newest") })),
                            Err(e) if crate::jobs::is_stopped(&e) || e == t("Stopped") => {}
                            Err(e) => c.toast(&format!("{ti}: {e}")),
                        }
                        c.refresh_one("library");
                    });
                });
                row.add_suffix(&crate::jobs::strip(&format!("article:{}", a.key), Some(&up)));
                row.add_suffix(&up);
                row.add_suffix(&rm);
                g.add(&row);
            }
            let typical = (!mine.is_empty()).then(|| took / mine.len() as u64);
            let items = bible_core::intros::books()
                .filter_map(|b| {
                    let i = bible_core::intros::intro(b)?;
                    let art = if from == From::Wikipedia { i.article.clone() } else { i.britannica.clone() };
                    (!art.is_empty() && crate::wiki::load(&crate::wiki::book_key(b, from)).is_none()).then(|| crate::article::book_article(b, from, &art, typical))
                })
                .collect();
            let head = crate::jobs::offer(&self.ctx, &g, &title, crate::article::ICON, items);
            if !mine.is_empty() {
                let what = format!("{title}, {}", t("updates"));
                let up = gtk::Button::with_label(&t("Check for Updates"));
                up.set_widget_name("articles-newer");
                let items: Vec<crate::jobs::Item> = mine
                    .iter()
                    .map(|a| {
                        let k = a.key.clone();
                        crate::jobs::Item {
                            key: format!("article:{k}"),
                            name: a.title.clone(),
                            // (most haven't changed: how much it takes isn't known)
                            bytes: None,
                            ask: None,
                            wait: 1,
                            get: Arc::new(move || crate::wiki::update(&k).map(|_| ()).map_err(|e| e.to_string())),
                        }
                    })
                    .collect();
                head.prepend(&up);
                head.prepend(&crate::jobs::strip(&format!("all:{what}"), Some(&up)));
                let c = self.ctx.clone();
                up.connect_clicked(move |_| crate::jobs::begin(&c, &what, crate::article::ICON, &t("all up to date"), items.clone()));
            }
            self.installed.add(&g);
        }
    }

    /// The children's stories, and their recordings.
    fn render_stories(&self) {
        use crate::i18n::t;
        use crate::stories;
        let (have, on) = (stories::have(), self.ctx.config.borrow().children);
        if !have && !on {
            return;
        }
        const ICON: &str = "starred-symbolic";
        let title = t("Stories for children");
        let g = adw::PreferencesGroup::builder().title(&title).description(stories::CREDIT).build();
        g.set_widget_name("libgroup");
        self.mark(&g, ICON, Some(if have { stories::TITLES.len() } else { 0 }));
        let mut items = vec![];
        if !stories::whole() {
            items.push(crate::jobs::Item { key: "stories".into(), name: title.clone(), bytes: Some(stories::BYTES), ask: None, wait: 0, get: Arc::new(stories::fetch) });
        }
        items.extend((1..=stories::TITLES.len()).filter(|n| !stories::heard(*n).exists()).map(|n| crate::jobs::Item {
            key: format!("story:{n}"),
            name: format!("{} {n}, {}", t("Story"), t("read aloud")),
            bytes: Some(1_900_000),
            ask: None,
            wait: 0,
            get: Arc::new(move || stories::fetch_heard(n).map(|_| ())),
        }));
        crate::jobs::offer(&self.ctx, &g, &title, ICON, items);
        if have {
            let heard = (1..=stories::TITLES.len()).filter(|n| stories::heard(*n).exists()).count();
            let row = adw::ActionRow::builder()
                .title("Open Bible Stories")
                .subtitle(format!("{} · {} · {heard} {}", bible_core::audio::size(stories::on_disk()), t("fifty stories with pictures"), t("read aloud")))
                .build();
            row.set_widget_name("stories-row");
            let rm = gtk::Button::builder().icon_name("user-trash-symbolic").valign(gtk::Align::Center).css_classes(["flat"]).tooltip_text(t("Remove the stories")).build();
            let c = self.ctx.clone();
            rm.connect_clicked(move |_| {
                if let Err(e) = stories::remove() {
                    c.toast(&e.to_string());
                }
                c.refresh_all();
            });
            row.add_suffix(&rm);
            g.add(&row);
        }
        self.installed.add(&g);
    }

    /// The Installed tab's category list: "All", then each group with how
    /// many it holds. Picking one shows only that group.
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
        let groups = self.tracked_groups();
        let titles: Vec<String> = groups.iter().map(|g| g.title().to_string()).filter(|t| !t.is_empty()).collect();
        if self.inst_cat.borrow().as_ref().is_some_and(|c| !titles.contains(c)) {
            *self.inst_cat.borrow_mut() = None;
        }
        let picked = self.inst_cat.borrow().clone();
        let add = |id: &str, title: &str, icon: &str, n: Option<String>| {
            let b = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            b.append(&gtk::Image::from_icon_name(icon));
            let l = gtk::Label::new(Some(title));
            l.set_xalign(0.0);
            l.set_hexpand(true);
            l.set_ellipsize(gtk::pango::EllipsizeMode::End);
            b.append(&l);
            if let Some(n) = n {
                let c = gtk::Label::new(Some(&n));
                c.add_css_class("dim-label");
                c.add_css_class("numeric");
                b.append(&c);
            }
            let row = gtk::ListBoxRow::new();
            row.set_widget_name(id);
            row.set_child(Some(&b));
            self.inst_cats.append(&row);
            row
        };
        let all = add("", &crate::i18n::t("All"), "view-grid-symbolic", None);
        let mut sel = all;
        for g in &groups {
            let t = g.title().to_string();
            if t.is_empty() {
                continue;
            }
            let (icon, here) = self.marks.borrow().get(&t).copied().unwrap_or(("view-more-horizontal-symbolic", None));
            // what's here, not what could be: "2 of 37"
            let n = rows(g.upcast_ref());
            let n = here.filter(|h| *h != n).map_or(n.to_string(), |h| if h == 0 || n == 0 { h.to_string() } else { format!("{h} {} {n}", crate::i18n::t("of")) });
            let r = add(&t, &t, icon, Some(n));
            if picked.as_deref() == Some(t.as_str()) {
                sel = r;
            }
            g.set_visible(picked.as_ref().is_none_or(|p| *p == t));
        }
        self.inst_cats.select_row(Some(&sel));
    }

    /// Downloaded chapter audio, by book, each chapter playable and removable.
    fn render_audio(&self) {
        use bible_core::audio;
        for src in audio::SOURCES {
            let g = adw::PreferencesGroup::new();
            g.set_widget_name("libgroup");
            g.set_title(&format!("Audio · {}", src.title));
            let items = audio::downloaded(src);
            self.mark(&g, "audio-headphones-symbolic", items.is_empty().then_some(0));
            let total: u64 = items.iter().map(|d| d.bytes).sum();
            g.set_description(Some(&if items.is_empty() {
                format!("Read by {}. {}", src.narrator, src.licence)
            } else {
                format!(
                    "Read by {} · {} chapter{} · {} · {}",
                    src.narrator,
                    items.len(),
                    if items.len() == 1 { "" } else { "s" },
                    audio::size(total),
                    src.licence
                )
            }));
            let typical = (!items.is_empty()).then(|| total / items.len() as u64);
            let left = bible_core::v11n::kjv()
                .books
                .iter()
                .flat_map(|b| (1..=b.chapters()).map(|c| (b.osis.clone(), c)))
                .filter(|(b, c)| !audio::is_downloaded(src, b, *c))
                .filter_map(|(b, c)| {
                    let url = src.url(&b, c)?;
                    Some(crate::jobs::Item {
                        key: format!("audio:{}:{b}:{c}", src.id),
                        name: format!("{} {c}", bible_core::Ref::new(&b, c, 0).book_name()),
                        bytes: typical,
                        ask: Some(url.clone()),
                        wait: 0,
                        get: Arc::new(move || bible_sword::install::download_file(&url, &audio::path(src, &b, c), &mut |_, _| {}).map(|_| ()).map_err(|e| e.to_string())),
                    })
                })
                .collect();
            crate::jobs::offer(&self.ctx, &g, &g.title(), "audio-headphones-symbolic", left);
            if items.is_empty() {
                let row = adw::ActionRow::builder()
                    .title(crate::i18n::t("No audio downloaded yet").as_str())
                    .subtitle(crate::i18n::t("Press the headphones button while reading to download a chapter or a whole book.").as_str())
                    .build();
                row.add_prefix(&gtk::Image::from_icon_name("audio-headphones-symbolic"));
                g.add(&row);
                self.installed.add(&g);
                continue;
            }
            let mut books: Vec<(String, Vec<audio::Downloaded>)> = vec![];
            for d in items {
                match books.last_mut() {
                    Some((b, v)) if *b == d.book => v.push(d),
                    _ => books.push((d.book.clone(), vec![d])),
                }
            }
            for (book, chapters) in books {
                let name = bible_core::Ref::new(&book, 1, 0).book_name();
                let bytes: u64 = chapters.iter().map(|d| d.bytes).sum();
                let exp = adw::ExpanderRow::builder()
                    .title(glib::markup_escape_text(&name).as_str())
                    .subtitle(format!(
                        "{} chapter{} · {}",
                        chapters.len(),
                        if chapters.len() == 1 { "" } else { "s" },
                        audio::size(bytes)
                    ))
                    .build();
                let rm_book = gtk::Button::with_label(crate::i18n::t("Remove").as_str());
                rm_book.add_css_class("flat");
                rm_book.set_valign(gtk::Align::Center);
                let ctx = self.ctx.clone();
                let b2 = book.clone();
                rm_book.connect_clicked(move |b| {
                    if b.label().as_deref() == Some("Remove") {
                        b.set_label(crate::i18n::t("Remove all").as_str());
                        b.add_css_class("destructive-action");
                        return;
                    }
                    let _ = audio::remove(src, &b2, None);
                    ctx.refresh_all();
                });
                exp.add_suffix(&rm_book);
                for d in chapters {
                    let row = adw::ActionRow::builder()
                        .title(format!("{name} {}", d.chapter))
                        .subtitle(audio::size(d.bytes))
                        .build();
                    let play = gtk::Button::from_icon_name("media-playback-start-symbolic");
                    play.add_css_class("flat");
                    play.add_css_class("circular");
                    play.set_valign(gtk::Align::Center);
                    play.set_tooltip_text(Some(crate::i18n::t("Play in the reader").as_str()));
                    let ctx = self.ctx.clone();
                    let (b, c) = (d.book.clone(), d.chapter);
                    play.connect_clicked(move |_| ctx.play_audio(&b, c));
                    row.add_prefix(&play);
                    let rm = gtk::Button::from_icon_name("user-trash-symbolic");
                    rm.add_css_class("flat");
                    rm.set_valign(gtk::Align::Center);
                    rm.set_tooltip_text(Some(crate::i18n::t("Remove this chapter's audio").as_str()));
                    let ctx = self.ctx.clone();
                    let (b, c) = (d.book.clone(), d.chapter);
                    rm.connect_clicked(move |_| {
                        let _ = audio::remove(src, &b, Some(c));
                        ctx.refresh_all();
                    });
                    row.add_suffix(&rm);
                    exp.add_row(&row);
                }
                g.add(&exp);
            }
            self.installed.add(&g);
        }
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
                        Err(e) => errs.push(format!("{}: {e}", s.name)),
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

    /// Show a fetched catalogue: the language menu with counts (English first
    /// chosen when there is any), then the list. With nothing fetched, say why.
    fn show_catalogue(self: &Rc<Self>, all: Vec<RemoteModule>, errs: Vec<String>) {
        if all.is_empty() {
            self.browse_status.set_title(crate::i18n::t("Couldn’t load the catalogue").as_str());
            // every source failed: one plain reason, the rest in the log
            let why: Vec<String> = errs.iter().map(|e| crate::ctx::download_error(e)).collect();
            let why = why.first().cloned().unwrap_or_else(|| crate::i18n::t("None of your sources has a catalogue. Look at them in Preferences."));
            self.browse_status.set_description(Some(&why));
            self.browse_stack.set_visible_child_name("status");
            return;
        }
        let mut count: BTreeMap<String, usize> = BTreeMap::new();
        for m in all.iter() {
            *count.entry(m.lang()).or_default() += 1;
        }
        let mut named: Vec<(String, String)> =
            count.keys().map(|l| (crate::lang::lang_name(l), l.clone())).collect();
        named.sort_by_key(|(n, _)| n.to_lowercase());
        let mut labels = vec![format!("All languages ({})", all.len())];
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
                btn.add_css_class("flat");
            }
            let ctx = self.ctx.clone();
            let sub = row.clone();
            btn.connect_clicked(move |b| {
                if crate::fathers_data::is_installed(id) {
                    if b.label().as_deref() == Some("Remove") {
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
        g.set_description(Some(
            "Many modern translations are still under copyright, so we can’t offer them for download. We believe Scripture should be free for everyone to read; until it is, you can add a copy you already have, as a SWORD module (.zip). It stays on this computer and is never shared. Please only add texts you have the right to use.",
        ));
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
            let filter = gtk::FileFilter::new();
            filter.set_name(Some("SWORD module (.zip)"));
            filter.add_pattern("*.zip");
            filter.add_pattern("*.ZIP");
            let filters = gio::ListStore::new::<gtk::FileFilter>();
            filters.append(&filter);
            let dialog = gtk::FileDialog::builder()
                .title(crate::i18n::t("Add a personal copy").as_str())
                .accept_label("Add")
                .filters(&filters)
                .build();
            let win = b.root().and_downcast::<gtk::Window>();
            let ctx = ctx.clone();
            dialog.open(win.as_ref(), gio::Cancellable::NONE, move |res| {
                let Ok(file) = res else { return };
                let Some(path) = file.path() else { return };
                match install::import_zip(&path, &bible_sword::module::user_root()) {
                    Ok(names) => {
                        ctx.rescan();
                        ctx.refresh_all();
                        ctx.toast(&format!("Added {}", names.join(", ")));
                    }
                    Err(e) => ctx.toast(&format!("Couldn’t add it: {e}")),
                }
            });
        });
        g.add(&row);
        g
    }

    fn other_traditions(&self, cat: &[RemoteModule]) -> adw::PreferencesGroup {
        let g = adw::PreferencesGroup::new();
        g.set_title(crate::i18n::t("Other traditions").as_str());
        g.set_description(Some(
            "Texts used by groups outside historic Christianity as defined by the ecumenical creeds, such as the Nicene Creed. They are listed for study and comparison.",
        ));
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

    fn render_browse(self: &Rc<Self>) {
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
        // the category list, with counts for this language
        if let Some(c) = self.category.get() {
            if !groups.contains_key(&c) {
                self.category.set(None);
            }
        }
        while let Some(c) = self.cat_list.first_child() {
            self.cat_list.remove(&c);
        }
        let cat_row = |id: &str, title: &str, icon: &str, n: Option<usize>| {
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
            self.cat_list.append(&row);
            row
        };
        let start = cat_row("start", "Start here", "starred-symbolic", None);
        let mut selected = start;
        for (k, mods) in &groups {
            let r = cat_row(&format!("k{k}"), browse_label(*k, &mods[0].conf), browse_icon(*k), Some(mods.len()));
            if self.category.get() == Some(*k) {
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
            if lang.as_deref().is_none_or(|l| l == "en") {
                let g = adw::PreferencesGroup::new();
                g.set_title(crate::i18n::t("Audio Bibles").as_str());
                g.set_description(Some(crate::i18n::t("Download audio a chapter or a whole book at a time with the headphones button while reading. Downloaded chapters are listed under Installed.").as_str()));
                for src in bible_core::audio::SOURCES {
                    let row = adw::ActionRow::builder()
                        .title(
                            glib::markup_escape_text(&format!(
                                "{}, read by {}",
                                src.title, src.narrator
                            ))
                            .as_str(),
                        )
                        .subtitle(glib::markup_escape_text(src.credit).as_str())
                        .subtitle_lines(2)
                        .build();
                    row.add_prefix(&gtk::Image::from_icon_name("audio-headphones-symbolic"));
                    g.add(&row);
                }
                self.browse_list.append(&g);
            }
        }
        for (k, mods) in groups {
            // a search looks through every kind; otherwise only the chosen one
            if q.is_empty() && category != Some(k) {
                continue;
            }
            let g = adw::PreferencesGroup::new();
            g.set_title(browse_label(k, &mods[0].conf));
            if q.is_empty() {
                self.offer_all(&g, browse_label(k, &mods[0].conf), browse_icon(k), &mods);
            }
            for m in mods.into_iter().take(400) {
                shown += 1;
                g.add(&self.module_row(m));
            }
            self.browse_list.append(&g);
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
            let l = gtk::Label::new(Some(if q.is_empty() { crate::i18n::ts("Nothing picked out in this language yet. Choose a category on the left.") } else { crate::i18n::ts("Nothing matches your search.") }));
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
        // the bar at the bottom was pressed: what's coming
        if crate::jobs::wanted() {
            self.tabs.set_visible_child_name("installed");
            *self.inst_cat.borrow_mut() = Some(crate::i18n::t("Downloading now"));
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
            self.tabs.set_visible_child_name("installed");
            *self.inst_cat.borrow_mut() = Some(crate::i18n::t("Church fathers"));
            self.fill_installed_cats();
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
        // (after one download its row says so, and the list keeps its place)
        if crate::jobs::ended() && !self.catalogue.borrow().is_empty() {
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
    use crate::testutil::{gtk_test, has_text, label_texts};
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
        assert_eq!(browse_label(6, &catalogue()[6].conf), "Maps and pictures");
        assert_eq!(browse_label(7, &catalogue()[7].conf), "Other traditions");
        assert_eq!(browse_label(0, &catalogue()[0].conf), Kind::Bible.label());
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
    fn a_category_that_empties_falls_back_to_start_here() {
        gtk_test(|| {
            let v = page();
            v.category.set(Some(5));
            v.catalogue.borrow_mut().retain(|m| m.name() == "KJV");
            v.render_browse();
            assert_eq!(v.category.get(), None);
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
            assert_eq!(v.browse_stack.visible_child_name().as_deref(), Some("status"));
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
        assert_eq!(browse_label(TOPICAL_KEY, &nave.conf), "Topical indexes");
    }

    /// The count beside each category in the Installed list.
    fn inst_count(v: &LibraryView, title: &str) -> Option<usize> {
        let mut row = v.inst_cats.first_child();
        while let Some(r) = row {
            if r.widget_name() == title {
                let texts = crate::testutil::label_texts(&r);
                return texts.get(1).and_then(|t| t.parse().ok());
            }
            row = r.next_sibling();
        }
        None
    }

    #[test]
    fn the_church_fathers_count_is_the_number_of_volumes() {
        crate::testutil::gtk_test(|| {
            let v = LibraryView::new(&crate::testutil::ctx_with_books());
            v.refresh();
            let t = crate::i18n::t("Church fathers").to_string();
            assert_eq!(crate::fathers_data::VOLUMES.len(), 37, "9 + 14 + 14, as the README says");
            assert_eq!(inst_count(&v, &t), Some(0), "none is here yet, and 37 would say they are");
            let mark = v.marks.borrow()[&t].0;
            v.marks.borrow_mut().insert(t.clone(), (mark, Some(2)));
            v.fill_installed_cats();
            assert!(crate::testutil::has_text(v.inst_cats.upcast_ref(), "2 of 37"), "volumes, not volumes plus the series headers");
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
            *v.inst_cat.borrow_mut() = Some("Topical indexes".into());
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
            assert_eq!(before, Some(0), "{:?}", crate::testutil::label_texts(v.inst_cats.upcast_ref()));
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
            assert_eq!(inst_count(&v, &title), Some(0));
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
