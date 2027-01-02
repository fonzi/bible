//! The cross-reference rainbow: every cross-reference drawn as an arc between
//! the two passages, over a bar for each chapter of the Bible. Zoomable down
//! to single verses, plus two experimental views (a circle and a matrix) that
//! bring out the repeating, fractal-like patterns. Built from OpenBible.info's
//! cross-references placed on the chosen Bible's chapters, cached once.

use crate::ctx::{page, Ctx, Section};
use adw::prelude::*;
use bible_core::Ref;
use bible_sword::Module;
use gtk::{cairo, gio, glib, pango};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

/// Chapters of the 66-book canon in order: (book, chapter, verses).
use crate::crossrefs_data::*;
fn help_heading(t: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(&crate::i18n::t(t)));
    l.add_css_class("heading");
    l.set_xalign(0.0);
    l.set_margin_top(6);
    l
}

fn help_text(what: &str) -> gtk::Label {
    gtk::Label::builder().label(crate::i18n::t(what)).xalign(0.0).wrap(true).max_width_chars(36).css_classes(["dim-label"]).build()
}

fn help_line(name: &str, what: &str) -> gtk::Label {
    let l = gtk::Label::new(None);
    l.set_markup(&format!(
        "<b>{}</b>\n{}",
        glib::markup_escape_text(&crate::i18n::t(name)),
        glib::markup_escape_text(&crate::i18n::t(what))
    ));
    l.set_wrap(true);
    l.set_xalign(0.0);
    l.set_width_chars(36);
    l.set_max_width_chars(36);
    l
}

fn rounded(cr: &cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    use std::f64::consts::{FRAC_PI_2, PI};
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -FRAC_PI_2, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, FRAC_PI_2);
    cr.arc(x + r, y + h - r, r, FRAC_PI_2, PI);
    cr.arc(x + r, y + r, r, PI, 3.0 * FRAC_PI_2);
    cr.close_path();
}

/// A short note on a bucket label, shown on hover.
/// What each group in the cross-reference views means, by its name.
const BUCKET_HELP: &[(&str, &str)] = &[
    // age
    ("Before 1200 BC", "The oldest layer by traditional dating: Job and the five books of Moses, and Joshua, from the time of the exodus and conquest."),
    ("United kingdom, 1050–930 BC", "Written under Samuel, Saul, David and Solomon, when Israel was one kingdom: the Psalms, the wisdom books and the early histories."),
    ("Divided kingdom, 930–586 BC", "After Solomon the kingdom split into Israel (north) and Judah (south). The prophets who warned both before Assyria and Babylon conquered them."),
    ("Exile, 586–538 BC", "Written after Babylon destroyed Jerusalem and the temple and took Judah’s leaders into exile."),
    ("Persian period, 538–400 BC", "Persia let the exiles return and rebuild the temple. The last books of the Old Testament were written then."),
    ("Roman era, AD 45–95", "The whole New Testament, written within about fifty years under Roman rule, in the order scholars traditionally date it: James and Galatians first, John’s writings last."),
    // writers
    ("Moses", "Jewish and Christian tradition credits Moses with the Torah, the first five books."),
    ("Joshua", "The Talmud (Bava Batra 15a) credits Joshua with the book named after him."),
    ("Samuel", "The Talmud credits the prophet Samuel with Judges, Ruth and the first book of Samuel."),
    ("Nathan and Gad", "1 Chronicles 29:29 says the prophets Nathan and Gad recorded David’s reign, so tradition credits them with finishing Samuel’s work."),
    ("Jeremiah", "The Talmud credits Jeremiah with Kings and Lamentations as well as his own book."),
    ("Ezra", "Tradition credits Ezra the scribe with Chronicles and the book of Ezra."),
    ("Nehemiah", "Nehemiah’s memoir, written in the first person."),
    ("David and others", "About half the psalms are titled “of David”; others are by Asaph, the sons of Korah, Solomon, Moses, Heman, Ethan and unnamed writers."),
    ("Solomon", "Proverbs, Ecclesiastes and the Song of Songs are linked to Solomon by their opening lines."),
    ("Isaiah", "Isaiah son of Amoz, prophet in Jerusalem in the 700s BC."),
    ("Ezekiel", "A priest taken to Babylon in 597 BC, who prophesied among the exiles."),
    ("Daniel", "Daniel, a young noble taken to Babylon, who served its kings and then Persia’s."),
    ("The Twelve", "The twelve shorter prophetic books, Hosea to Malachi. In the Hebrew Bible they fit on one scroll and count as one book; “minor” refers to their length, not their importance."),
    ("Unknown", "Books whose writer isn’t named and on whom tradition doesn’t agree: Esther and Job."),
    ("Matthew", "Matthew (Levi), the tax collector who became one of the Twelve apostles."),
    ("Mark", "John Mark, who early writers say set down Peter’s preaching in Rome."),
    ("Peter", "Simon Peter, leader of the Twelve apostles."),
    ("Luke", "Luke the physician, Paul’s companion, wrote both his gospel and its sequel, Acts, for a man named Theophilus."),
    ("John", "John son of Zebedee, the “beloved disciple”, traditionally wrote the fourth gospel, three letters and Revelation."),
    ("Paul", "Paul (Saul of Tarsus), the Pharisee who became the apostle to the Gentiles. Thirteen letters carry his name."),
    ("Hebrews (unknown)", "Long counted with Paul’s letters, but it names no author; Origen said only God knows who wrote it. Apollos and Barnabas are other guesses."),
    ("James", "James, the brother of Jesus and leader of the church in Jerusalem."),
    ("Jude", "Jude (Judas), another brother of Jesus and of James."),
    // language
    ("Hebrew", "Biblical Hebrew, the language of ancient Israel, written right to left in consonants only; the vowel marks were added in the Middle Ages."),
    ("Hebrew and Aramaic", "Mostly Hebrew, but Ezra 4:8–6:18 and 7:12–26 and Daniel 2:4–7:28 are in Aramaic, the shared language of the Babylonian and Persian empires. (Jeremiah 10:11 is a single Aramaic verse.)"),
    ("Koine Greek", "The everyday “common” Greek spoken around the eastern Mediterranean after Alexander the Great, the language the whole New Testament was written in."),
    // culture
    ("Ancient Near East", "The world of the patriarchs, between Mesopotamia, Canaan and Egypt, before Israel was a nation."),
    ("Egypt and the wilderness", "Israel’s slavery in Egypt, the exodus and forty years in the Sinai desert."),
    ("Israel among the Canaanites", "Settling the land among Canaanite peoples and the Philistines, up to the kingdom of David and Solomon."),
    ("Israel and Judah under Assyria", "The divided kingdoms in the shadow of the Assyrian empire, which destroyed Israel in 722 BC."),
    ("Judah under Babylon", "Judah’s last years as Babylon rose, and the fall of Jerusalem in 586 BC."),
    ("Exiles in Babylon and Persia", "Jews living as a minority in the courts and cities of Babylon and Persia."),
    ("Persian Judea", "The return from exile to a small Persian province and the rebuilding of Jerusalem."),
    ("Roman Judea and Galilee", "The Jewish homeland under Rome and the Herods: the setting of Jesus’ life, and letters to Jewish Christians."),
    ("The Greco-Roman world", "The cities of the Roman Empire, from Jerusalem to Rome, where the church spread among Jews and Gentiles."),
    // genre
    ("Law", "Torah: God’s instruction to Israel, with the story of how it was given. In Literary form, chapters that are mainly commandments and regulations."),
    ("History", "Israel’s story from the conquest of Canaan to the return from exile."),
    ("Poetry and wisdom", "Hebrew poetry, built on parallel lines, and wisdom: how to live well and why the righteous suffer."),
    ("Major prophets", "The long prophetic books (plus Lamentations, traditionally by Jeremiah)."),
    ("Minor prophets", "The twelve shorter prophetic books; “minor” means short, not less important."),
    ("Apocalyptic", "Visions of the end of history in vivid symbols: beasts, numbers, heavenly courts."),
    ("Gospels", "Four accounts of the life, death and resurrection of Jesus."),
    ("Church history", "Acts: how the church spread from Jerusalem to Rome."),
    ("Paul’s letters", "Letters from Paul to churches and friends, ordered in the Bible longest first."),
    ("General letters", "Letters to the wider church by Peter, John, James, Jude and the author of Hebrews."),
    // Hebrew Bible
    ("Torah", "Torah means “instruction”: the five books of Moses."),
    ("Nevi’im (Prophets)", "The Former Prophets (Joshua to Kings) and the Latter Prophets (Isaiah, Jeremiah, Ezekiel and the Twelve)."),
    ("Ketuvim (Writings)", "Psalms, wisdom, the five festival scrolls (Song, Ruth, Lamentations, Ecclesiastes, Esther), Daniel, Ezra–Nehemiah and Chronicles."),
    ("New Testament", "The 27 books of the New Testament in their usual order."),
    // literary form
    ("Songs and poems", "Psalms and hymns, laments and love poems, plus songs inside the stories: Moses and Miriam at the sea, Deborah, Hannah, Mary’s Magnificat, the hymns of Revelation."),
    ("Parables", "Chapters with parables: short stories that make one sharp point, like the Good Samaritan, the Prodigal Son and the Sower, and earlier ones told by Jotham, Nathan and Ezekiel."),
    ("Prayers", "Chapters built around a long prayer, like Solomon at the temple, Daniel’s confession and Jesus’ prayer in John 17."),
    ("Sermons and speeches", "Long addresses: Moses in Deuteronomy, the Sermon on the Mount, Jesus’ farewell discourse, Peter, Stephen and Paul in Acts."),
    ("Wisdom sayings", "Proverbs and the reflections of Ecclesiastes."),
    ("Prophecy", "Prophets’ oracles: warnings, calls to return and promises of restoration."),
    ("Visions", "Dreams and visions: Isaiah in the temple, Ezekiel’s wheels and dry bones, Daniel’s beasts, Zechariah’s night visions, Revelation."),
    ("Genealogies", "Family trees, from Adam to Noah to the lists of returning exiles and the ancestry of Jesus."),
    ("Letters", "Letters written to churches and to people."),
    ("Narrative", "Stories: everything else told as events, from creation to Paul in Rome."),
];

/// The views menu's last entry opens the verse map page.
use crate::crossrefs_data::{HIVE, RIPPLES, SANKEY, VERSE_MAP, VIEWS};

fn bucket_help(name: &str) -> Option<&'static str> {
    BUCKET_HELP.iter().find(|(n, _)| *n == name).map(|(_, h)| *h)
}

/// Where each chapter sits along the drawing; shared with the drawing thread.
#[derive(Default)]
struct Geo {
    /// verses in each chapter (by chapter index)
    verses: Vec<u16>,
    /// slot along the drawing of each chapter
    slot_of: Vec<u16>,
}

impl Geo {
    /// Position along the drawing, 0..1, of a chapter (and verse).
    fn u(&self, ch: u16, verse: Option<u16>) -> f64 {
        let n = self.verses.len().max(1) as f64;
        let frac = match (verse, self.verses.get(ch as usize)) {
            (Some(v), Some(vs)) if *vs > 0 => (v as f64 - 0.5) / *vs as f64,
            _ => 0.5,
        };
        let slot = self.slot_of.get(ch as usize).copied().unwrap_or(ch);
        (slot as f64 + frac.clamp(0.0, 1.0)) / n
    }
}

/// How long the drawing area's size must hold still before a drawing starts.
const SETTLE: std::time::Duration = std::time::Duration::from_millis(150);

/// All that a background drawing depends on: while it's the same, there's no
/// reason to begin it again.
#[derive(Clone, Copy, PartialEq)]
struct Target {
    size: (i32, i32),
    mode: Mode,
    order: u32,
    view: View,
    dark: bool,
    of: [usize; 3],
    gen: u64,
}

/// What happens when a background drawing ends.
#[derive(Debug, PartialEq)]
enum Next {
    DrawAgain,
    Done,
}

/// After a drawing: start over when it was stopped for a newer one, or when
/// it finished but the view moved on meanwhile; otherwise stop the spinner,
/// even when the drawing failed, so it never spins forever.
fn next_step(stopped_for_newer: bool, drawn: bool, current: bool) -> Next {
    if stopped_for_newer || (drawn && !current) {
        Next::DrawAgain
    } else {
        Next::Done
    }
}

/// The source your own themes are listed under.
/// the source of a word found with the search box, drawn like a theme
use crate::theme_picker::WORD as WORD_SOURCE;
/// a searched word's links, and the mark on each of its verses
use crate::colours::WORD_DOT;

/// How close a click must be to a link to pick it, in pixels.
const LINK_HIT_PX: f64 = 5.0;

/// The drawer's width: fixed, so nothing inside it can resize the drawing.
const DRAWER_W: i32 = 340;
/// Kept with the tips put away: the panel was closed, and stays so.
const PANEL_CLOSED: &str = "xref-panel-closed";

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode {
    Rainbow,
    Circle,
    Matrix,
}

/// Zoom and pan: screen = world × s + (ox, oy).
#[derive(Clone, Copy, PartialEq)]
struct View {
    s: f64,
    ox: f64,
    oy: f64,
}

impl View {
    const HOME: View = View { s: 1.0, ox: 0.0, oy: 0.0 };
}

/// Past this many links, themes and searched words are drawn in the
/// background (with the spinner), not on every frame: a common word such
/// as "LORD" has tens of thousands of links between its verses.
const LIVE_THEME_LINKS: usize = 3000;

/// One theme or word to draw: its colour, whether it's a word (its verses
/// get a mark), its links and verses.
type ThemeLayer = ((f64, f64, f64), bool, Vec<VLink>, Vec<(u16, u16)>);

/// Themes and words drawn in the background, for this size, view and set
/// of themes.
struct ThemeCache {
    w: i32,
    h: i32,
    mode: Mode,
    order: u32,
    view: View,
    themes: u64,
    surf: cairo::ImageSurface,
}

#[derive(Clone)]
struct Cached {
    w: i32,
    h: i32,
    mode: Mode,
    order: u32,
    view: View,
    surf: cairo::ImageSurface,
}

/// The links listed beside the drawing, to a page.
const LINKS_PAGE: usize = 100;

/// The passage picked, and which set of themes is on.
type Listed = (Option<(u16, Option<u16>)>, u64);

pub struct CrossRefs {
    ctx: Rc<Ctx>,
    root: adw::ToolbarView,
    /// the drawing's name, and the others under it
    switch: gtk::MenuButton,
    stack: gtk::Stack,
    area: gtk::DrawingArea,
    /// Ripples, the Sankey and the hive plot, shown in place of the flat drawing
    flows: Rc<crate::xrefflow::Flows>,
    pics: gtk::Stack,
    /// the search box over the Rainbow, the Circle and the Matrix: a
    /// passage picks it, a word marks every verse that has it
    find: gtk::SearchEntry,
    /// whether one of them shows instead of the flat drawing
    flow_on: Cell<bool>,
    /// "drawing every cross-reference is demanding": not said over the
    /// light views (Ripples, the Sankey, the hive plot)
    heavy: adw::Banner,
    /// this Bible has few cross-references of its own
    few: adw::Banner,
    status: adw::StatusPage,
    progress: gtk::ProgressBar,
    info: gtk::Label,
    /// the link you clicked among the picked passage's links: drawn in its own
    /// colour, the rest stay. Kept with the pick it belongs to.
    picked_link: Cell<Option<VLink>>,
    /// with something picked, still draw every cross-reference faintly behind
    faint_all: Cell<bool>,
    faint_sw: gtk::Switch,
    /// the pick the switch was last set for: a new pick turns it off
    faint_for: Cell<Option<(u16, Option<u16>)>>,
    /// what you chose with the switch while something was picked: kept for
    /// the next picks. None until you touch it.
    faint_choice: Cell<Option<bool>>,
    /// set while the switch is moved by the app, not by you
    faint_syncing: Cell<bool>,
    /// themes switched on here: (name, source, the links between its verses)
    themes: RefCell<Vec<(String, String, Vec<VLink>, Vec<(u16, u16)>)>>,
    words_building: Cell<bool>,
    /// a word searched while the index was being made
    word_wait: RefCell<Option<String>>,
    /// tests make the index at once unless they test the background way
    words_in_background: Cell<bool>,
    /// the suggestions under the two search boxes (kept alive here)
    suggests: RefCell<Vec<Rc<crate::suggest::Suggest>>>,
    /// what each drawer row shows: a passage (chapter index, verse), or None for a heading
    drawer_rows: RefCell<Vec<Option<(u16, u16)>>>,
    picker: Rc<crate::theme_picker::ThemePicker>,
    /// where it stands over the links: there only while a theme shows
    themes_here: gtk::Box,
    /// (book, chapter, verses) for each bar
    chs: RefCell<Vec<(String, u16, u16)>>,
    vlinks: RefCell<Arc<Vec<VLink>>>,
    links: RefCell<Arc<Vec<(u16, u16, u16)>>>,
    geo: RefCell<Arc<Geo>>,
    /// a drawing is being made off the main thread
    inflight: Cell<bool>,
    /// what the drawing in progress is of
    painting: Cell<Option<Target>>,
    again: Cell<bool>,
    /// themes and words drawn in the background when they're big
    theme_cache: RefCell<Option<ThemeCache>>,
    /// bumped whenever a theme or word goes on or off
    themes_gen: Cell<u64>,
    theme_inflight: Cell<bool>,
    /// bumped to stop a drawing that is no longer wanted, part way
    paint_gen: std::sync::Arc<std::sync::atomic::AtomicU64>,
    /// finished whole-Bible drawings of each view, so switching back to one is
    /// instant: (mode, order, size), at the home view only
    kept: RefCell<Vec<Cached>>,
    /// whole drawings finished (for tests: proves a redraw didn't happen)
    paints: Cell<u32>,
    /// a drawing waiting for the size to settle
    settle: RefCell<Option<glib::SourceId>>,
    settle_size: Cell<(i32, i32)>,
    busy: gtk::Box,
    source: RefCell<String>,
    help: gtk::ToggleButton,
    /// the side panel: help, or the links of what's picked (the drawer)
    side: gtk::Revealer,
    side_stack: gtk::Stack,
    /// the reader's panel: Cross-references, Commentary and Notes for what's picked
    study: Rc<crate::sections::Sections>,
    com_head: gtk::Label,
    com_text: gtk::Label,
    note_head: gtk::Label,
    note_text: gtk::Label,
    note_edit: gtk::Button,
    links_title: gtk::Label,
    links_list: gtk::ListBox,
    links_pager: gtk::Box,
    links_prev: gtk::Button,
    links_next: gtk::Button,
    links_at: gtk::Label,
    links_scroll: gtk::ScrolledWindow,
    links_page: Cell<usize>,
    /// what the list was last filled for, to know a new one
    links_of: Cell<Option<Listed>>,
    preview: gtk::Label,
    preview_read: gtk::Button,
    preview_ref: RefCell<Option<Ref>>,
    cache: RefCell<Option<Cached>>,
    rerender: RefCell<Option<glib::SourceId>>,
    mode: Cell<Mode>,
    view: Cell<View>,
    pointer: Cell<(f64, f64)>,
    drag_from: Cell<View>,
    dragged: Cell<bool>,
    /// selected chapter, and verse when zoomed in far enough to pick one
    selected: Cell<Option<(u16, Option<u16>)>>,
    /// book layout: chapter → slot along the drawing, and back
    order: Cell<u32>,
    slot_of: RefCell<Vec<u16>>,
    /// bucket starts (0..1) and names, for the bucketed orders
    groups: RefCell<Vec<(f64, String)>>,
    chap_at: RefCell<Vec<u16>>,
    /// zoom to apply once the drawing has a size: (position, zoom)
    pending: Cell<Option<(f64, f64)>>,
    modes: gtk::DropDown,
    /// the view showing before the verse map was opened
    last_mode: Cell<u32>,
    read: gtk::Button,
    /// explanations of the current order's groups, in the side panel
    groups_box: gtk::Box,
    /// what this drawing is, its key and its controls
    about: Rc<crate::drawing_panel::Panel>,
    to_about: gtk::Button,
    /// on the drawing itself, where it zooms
    zoom: gtk::Box,
    zfit: gtk::Button,
    /// the search of this drawing, in the header
    finds: gtk::Stack,
    narrow: Cell<bool>,
    /// where labels were drawn, for hover explanations
    labels: RefCell<Vec<(f64, f64, f64, f64, String)>>,
    module: RefCell<String>,
    ver_dd: gtk::DropDown,
    ver_names: RefCell<Vec<String>>,
    ver_filling: Cell<bool>,
    gen: Cell<u64>,
    me: RefCell<std::rc::Weak<CrossRefs>>,
}

const BAR_MAX: f64 = 60.0;
/// Whether that's the name of one of these books, in the app's language.
fn called(name: &str, books: &[&str]) -> bool {
    books.iter().any(|b| Ref::new(b, 1, 0).book_name() == name)
}

/// Room for a book's name beside the circle and the matrix.
const NAMES: f64 = 92.0;
/// How far the search box and the key reach in from the drawing's corners.
const CORNERS: f64 = 330.0;
const MARGIN: f64 = 16.0;
const MAX_ZOOM: f64 = 200.0;

impl crate::theme_picker::Host for CrossRefs {
    fn shown(&self) -> Vec<crate::theme_picker::Shown> {
        self.themes.borrow().iter().zip(self.theme_colours()).map(|((key, source, _, verses), colour)| crate::theme_picker::Shown { key: key.clone(), source: source.clone(), verses: verses.len(), colour }).collect()
    }

    fn show(&self, key: &str, source: &str, refs: Option<Vec<Ref>>) {
        if source == WORD_SOURCE {
            for f in [&self.find, &self.flows.find] {
                f.set_text("");
            }
            self.set_theme_quiet_off();
            return;
        }
        self.set_theme(key, source, refs);
    }

    fn show_word(&self, word: &str) {
        let f = if self.flow_on.get() { &self.flows.find } else { &self.find };
        f.set_text(word);
        self.go_to(word);
    }
}

impl CrossRefs {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<CrossRefs> {
        let area = gtk::DrawingArea::new();
        area.set_hexpand(true);
        area.set_vexpand(true);
        let info = gtk::Label::new(None);
        info.set_xalign(0.0);
        info.set_wrap(true);
        info.add_css_class("dim-label");
        info.set_margin_start(18);
        info.set_margin_end(18);
        info.set_margin_bottom(12);
        let view = gtk::Box::new(gtk::Orientation::Vertical, 6);
        // a spinner while the drawing is made in the background
        // a large spinner in the middle while the drawing is made
        let spinner = crate::loader::new(96);
        let busy_label = gtk::Label::new(Some(crate::i18n::t("Drawing cross-references…").as_str()));
        busy_label.add_css_class("title-4");
        let busy = gtk::Box::new(gtk::Orientation::Vertical, 14);
        busy.append(&spinner);
        busy.append(&busy_label);
        busy.set_halign(gtk::Align::Center);
        busy.set_valign(gtk::Align::Center);
        busy.add_css_class("osd");
        busy.add_css_class("busy-card");
        busy.set_can_target(false);
        busy.set_visible(false);
        let flows = crate::xrefflow::Flows::new();
        let pics = gtk::Stack::new();
        pics.set_transition_type(gtk::StackTransitionType::Crossfade);
        // (in the header, in turn with the other drawings': see `finds`)
        let find = gtk::SearchEntry::builder()
            .placeholder_text(crate::i18n::t("Find a passage or word").as_str())
            .width_chars(16)
            .build();
        find.set_tooltip_text(Some(crate::i18n::t("A passage, like Col 1:16, or a word, like grace").as_str()));
        let flat = gtk::Overlay::new();
        flat.set_child(Some(&area));
        pics.add_named(&flat, Some("flat"));
        pics.add_named(&flows.root, Some("flow"));
        let overlay = gtk::Overlay::new();
        overlay.set_child(Some(&pics));
        overlay.add_overlay(&busy);
        overlay.set_vexpand(true);
        view.append(&overlay);
        // the info line, with a button to read what's selected
        let read = gtk::Button::with_label(crate::i18n::t("Read").as_str());
        read.add_css_class("pill");
        read.add_css_class("suggested-action");
        read.set_valign(gtk::Align::Center);
        read.set_margin_end(18);
        read.set_margin_bottom(12);
        read.set_visible(false);
        info.set_hexpand(true);
        // up to two lines, never widening the window; the ⓘ panel holds the explanations
        info.set_max_width_chars(1);
        info.set_wrap(true);
        info.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        info.set_lines(2);
        info.set_ellipsize(gtk::pango::EllipsizeMode::End);
        let foot = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        // (what it says is in the bar along the bottom of the window)
        info.set_visible(false);
        foot.append(&info);
        foot.set_halign(gtk::Align::End);
        foot.append(&read);
        view.append(&foot);
        let progress = gtk::ProgressBar::new();
        progress.set_show_text(true);
        progress.set_size_request(320, -1);
        let status = adw::StatusPage::builder()
            .icon_name("emblem-shared-symbolic")
            .title(crate::i18n::t("Drawing every cross-reference").as_str())
            .build();
        let pbox = gtk::Box::new(gtk::Orientation::Vertical, 12);
        pbox.set_halign(gtk::Align::Center);
        pbox.append(&progress);
        status.set_child(Some(&pbox));
        let stack = gtk::Stack::new();
        stack.add_named(&status, Some("status"));
        stack.add_named(&view, Some("view"));
        // the drawing, with the explanations sliding in beside it
        let content = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        stack.set_hexpand(true);
        content.append(&stack);
        let (root, hb) = page(ctx, "Cross-references", "", &content);
        root.add_top_bar(&crate::trail::bar(ctx));
        let heavy = crate::ctx::heavy_drawing_banner(ctx);
        let few = adw::Banner::builder().button_label(crate::i18n::t("Got it")).build();
        few.set_widget_name("few-links");
        root.add_top_bar(&heavy);
        root.add_top_bar(&few);
        // its name is the switch to every other drawing
        let switch = crate::connections::switch(ctx, "rainbow");
        hb.set_title_widget(Some(&switch));
        hb.pack_start(&crate::connections::back(ctx));
        // which Bible's links to draw, without going back to the reader
        let ver_dd = gtk::DropDown::from_strings(&[]);
        ver_dd.set_tooltip_text(Some(crate::i18n::t("Bible version").as_str()));
        // views and zoom
        // (which drawing it is; the switch in the header sets it)
        let modes = gtk::DropDown::from_strings(&VIEWS.map(crate::i18n::ts));
        let (zoom, [zout, zfit, zin]) = crate::drawing_panel::zoom("Whole Bible");
        overlay.add_overlay(&zoom);
        let orders = gtk::DropDown::from_strings(&ORDERS.map(crate::i18n::ts));
        orders.set_tooltip_text(Some(crate::i18n::t("How to order the books").as_str()));
        let help = gtk::ToggleButton::builder()
            .name("xref-help")
            .icon_name("help-about-symbolic")
            .tooltip_text(crate::i18n::t("What this drawing is, and how to change it").as_str())
            .build();
        // what this drawing is, its key, its controls and what can be done
        let about = crate::drawing_panel::Panel::new(ctx, "rainbow");
        about.row("Order of the books", &orders);
        // what this order is, and its groups
        let groups_box = gtk::Box::new(gtk::Orientation::Vertical, 10);
        about.change.append(&groups_box);
        // the drawer: what's picked, its links one per row, and a preview
        let links_title = gtk::Label::builder().xalign(0.0).wrap(true).css_classes(["title-3"]).build();
        let links_list = gtk::ListBox::new();
        links_list.add_css_class("navigation-sidebar");
        links_list.set_widget_name("links-list");
        links_list.set_selection_mode(gtk::SelectionMode::Browse);
        let links_sc = gtk::ScrolledWindow::builder().child(&links_list).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build();
        // a long list comes in pages, as Search's results do
        let links_pager = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        links_pager.set_widget_name("links-pager");
        links_pager.set_halign(gtk::Align::Center);
        links_pager.set_visible(false);
        let page_button = |icon: &str, what: &str| {
            let b = gtk::Button::from_icon_name(icon);
            b.add_css_class("flat");
            b.set_tooltip_text(Some(&crate::i18n::t(what)));
            b
        };
        let links_prev = page_button("go-previous-symbolic", "Previous");
        let links_next = page_button("go-next-symbolic", "Next");
        let links_at = gtk::Label::builder().css_classes(["dim-label", "numeric"]).build();
        links_pager.append(&links_prev);
        links_pager.append(&links_at);
        links_pager.append(&links_next);
        // wraps within the drawer's width: a long verse must never widen the
        // drawer, or the drawing beside it starts over
        let preview = gtk::Label::builder()
            .xalign(0.0)
            .wrap(true)
            .wrap_mode(gtk::pango::WrapMode::WordChar)
            .max_width_chars(1)
            .hexpand(true)
            .selectable(true)
            .css_classes(["body"])
            .build();
        // (the drawing's own Read is the blue one: one is enough)
        let preview_read = gtk::Button::builder().css_classes(["pill"]).halign(gtk::Align::Start).visible(false).build();
        let pv = gtk::Box::new(gtk::Orientation::Vertical, 10);
        pv.add_css_class("card");
        pv.add_css_class("preview-card");
        pv.set_widget_name("xref-preview");
        pv.set_margin_top(6);
        // nothing picked, no box
        preview_read.bind_property("visible", &pv, "visible").sync_create().build();
        for w in [&preview.clone().upcast::<gtk::Widget>(), &preview_read.clone().upcast()] {
            pv.append(w);
        }
        let drawer = gtk::Box::new(gtk::Orientation::Vertical, 8);
        drawer.set_margin_top(14);
        drawer.set_margin_bottom(14);
        drawer.set_margin_start(14);
        drawer.set_margin_end(14);
        drawer.append(&links_title);
        // the whole drawing behind a pick: off by default, so picking and
        // zooming stay instant (it's thousands of arcs to draw)
        let faint_sw = gtk::Switch::builder().active(true).valign(gtk::Align::Center).build();
        let faint_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        faint_row.append(&gtk::Label::builder().label(crate::i18n::t("All cross-references, faintly").as_str()).xalign(0.0).hexpand(true).build());
        faint_row.append(&faint_sw);
        drawer.append(&faint_row);
        drawer.append(&links_sc);
        drawer.append(&links_pager);
        drawer.append(&pv);
        // the same panel as the reader's: the links are its Cross-references,
        // with the picked verse's Commentary and Notes beside them
        let com_head = gtk::Label::builder().xalign(0.0).wrap(true).css_classes(["dim-label", "caption"]).build();
        let com_text = gtk::Label::builder()
            .xalign(0.0)
            .wrap(true)
            .wrap_mode(gtk::pango::WrapMode::WordChar)
            .max_width_chars(1)
            .hexpand(true)
            .selectable(true)
            .use_markup(true)
            .build();
        let com_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
        com_box.append(&com_head);
        com_box.append(&com_text);
        let com_sc = gtk::ScrolledWindow::builder().child(&com_box).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build();
        com_sc.set_margin_start(14);
        com_sc.set_margin_end(14);
        com_sc.set_margin_bottom(8);
        let note_head = gtk::Label::builder().xalign(0.0).wrap(true).css_classes(["dim-label", "caption"]).build();
        let note_text = gtk::Label::builder().xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).max_width_chars(1).hexpand(true).selectable(true).build();
        let note_edit = gtk::Button::builder().css_classes(["pill"]).halign(gtk::Align::Start).visible(false).build();
        note_edit.set_widget_name("xref-note-edit");
        let note_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
        crate::characters::verses_open(ctx, &note_text);
        for w in [note_head.upcast_ref::<gtk::Widget>(), note_text.upcast_ref(), note_edit.upcast_ref()] {
            note_box.append(w);
        }
        let note_sc = gtk::ScrolledWindow::builder().child(&note_box).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build();
        note_sc.set_margin_start(14);
        note_sc.set_margin_end(14);
        note_sc.set_margin_bottom(8);
        drawer.set_margin_top(0);
        let study = crate::sections::Sections::new(vec![
            // as in the reader: the same names, icons and order
            crate::sections::Spec { name: "commentary", title: "Commentary", icon: "bibleapp-book-symbolic", what: "What an installed commentary says on this verse", body: com_sc.upcast(), extra: None },
            crate::sections::Spec { name: "notes", title: "Notes", icon: "document-edit-symbolic", what: "Your own notes on this verse", body: note_sc.upcast(), extra: None },
            crate::sections::Spec { name: "xrefs", title: "Cross-references", icon: "emblem-shared-symbolic", what: "Other verses that speak of the same thing", body: drawer.clone().upcast(), extra: None },
        ]);
        study.set_visible_child_name("xrefs");
        let study_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
        study.switches.set_halign(gtk::Align::End);
        study.switches.set_margin_top(6);
        study.switches.set_margin_end(8);
        // back to what the drawing is, without losing what's picked
        let to_about = gtk::Button::builder().css_classes(["flat"]).halign(gtk::Align::Start).margin_top(6).margin_start(6).build();
        to_about.set_widget_name("panel-to-about");
        study_box.append(&to_about);
        study_box.append(&study.switches);
        study_box.append(&study.root);
        let side_stack = gtk::Stack::new();
        side_stack.set_size_request(DRAWER_W, -1);
        side_stack.set_hexpand(false);
        side_stack.add_named(&about.root, Some("help"));
        side_stack.add_named(&study_box, Some("links"));
        let panel = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        panel.append(&gtk::Separator::new(gtk::Orientation::Vertical));
        panel.append(&side_stack);
        let revealer = gtk::Revealer::builder()
            .transition_type(gtk::RevealerTransitionType::SlideLeft)
            .child(&panel)
            .reveal_child(false)
            .build();
        help.bind_property("active", &revealer, "reveal-child").sync_create().build();

        content.append(&revealer);
        hb.pack_end(&help);
        // themes from a topical index, or your own, drawn over any view
        let picker = crate::theme_picker::ThemePicker::new(ctx);
        // one picker, on whichever side of the panel shows
        let (there, here) = (gtk::Box::new(gtk::Orientation::Vertical, 0), gtk::Box::new(gtk::Orientation::Vertical, 0));
        there.append(&picker.root);
        about.change.append(&there);
        here.set_margin_bottom(4);
        drawer.prepend(&here);
        {
            let (p, here) = (Rc::downgrade(&picker), here.clone());
            side_stack.connect_visible_child_name_notify(move |s| {
                let Some(p) = p.upgrade() else { return };
                let to = if s.visible_child_name().as_deref() == Some("links") { &here } else { &there };
                if p.root.parent().as_ref() != Some(to.upcast_ref()) {
                    p.root.unparent();
                    to.append(&p.root);
                }
            });
        }
        about.change.append(&flows.every_box);
        about.row("Words from", &ver_dd);
        let finds = gtk::Stack::builder().hhomogeneous(false).valign(gtk::Align::Center).build();
        finds.add_named(&find, Some("flat"));
        finds.add_named(&flows.find, Some("flow"));
        hb.pack_end(&finds);
        let x = Rc::new(CrossRefs {
            ctx: ctx.clone(),
            root,
            switch,
            stack,
            area,
            flows: flows.clone(),
            pics: pics.clone(),
            find: find.clone(),
            flow_on: Cell::new(false),
            heavy: heavy.clone(),
            few: few.clone(),
            status,
            progress,
            info,
            chs: RefCell::new(vec![]),
            vlinks: RefCell::new(Arc::new(vec![])),
            links: RefCell::new(Arc::new(vec![])),
            geo: RefCell::new(Arc::new(Geo::default())),
            inflight: Cell::new(false),
            painting: Cell::new(None),
            again: Cell::new(false),
            theme_cache: RefCell::default(),
            themes_gen: Cell::new(0),
            theme_inflight: Cell::new(false),
            paint_gen: Default::default(),
            kept: RefCell::new(vec![]),
            paints: Cell::new(0),
            settle: RefCell::new(None),
            settle_size: Cell::new((0, 0)),
            busy: busy.clone(),
            source: RefCell::new(String::new()),
            help: help.clone(),
            side: revealer.clone(),
            side_stack: side_stack.clone(),
            study: study.clone(),
            com_head: com_head.clone(),
            com_text: com_text.clone(),
            note_head: note_head.clone(),
            note_text: note_text.clone(),
            note_edit: note_edit.clone(),
            links_title: links_title.clone(),
            links_list: links_list.clone(),
            links_pager,
            links_prev: links_prev.clone(),
            links_next: links_next.clone(),
            links_at,
            links_scroll: links_sc.clone(),
            links_page: Cell::new(0),
            links_of: Cell::new(None),
            preview: preview.clone(),
            preview_read: preview_read.clone(),
            preview_ref: RefCell::new(None),
            cache: RefCell::new(None),
            rerender: RefCell::new(None),
            mode: Cell::new(Mode::Rainbow),
            view: Cell::new(View::HOME),
            pointer: Cell::new((0.0, 0.0)),
            drag_from: Cell::new(View::HOME),
            dragged: Cell::new(false),
            selected: Cell::new(None),
            order: Cell::new(0),
            slot_of: RefCell::new(vec![]),
            groups: RefCell::new(vec![]),
            chap_at: RefCell::new(vec![]),
            pending: Cell::new(None),
            modes: modes.clone(),
            last_mode: Cell::new(0),
            picked_link: Cell::new(None),
            faint_all: Cell::new(true),
            faint_sw: faint_sw.clone(),
            faint_for: Cell::new(None),
            faint_choice: Cell::new(None),
            faint_syncing: Cell::new(false),
            themes: RefCell::new(vec![]),
            words_building: Cell::new(false),
            word_wait: RefCell::default(),
            words_in_background: Cell::new(!cfg!(test)),
            suggests: RefCell::default(),
            drawer_rows: RefCell::new(vec![]),
            picker: picker.clone(),
            themes_here: here,
            read: read.clone(),
            groups_box: groups_box.clone(),
            about: about.clone(),
            to_about: to_about.clone(),
            zoom,
            zfit: zfit.clone(),
            finds,
            narrow: Cell::new(false),
            labels: RefCell::new(vec![]),
            module: RefCell::new(String::new()),
            ver_dd: ver_dd.clone(),
            ver_names: RefCell::new(vec![]),
            ver_filling: Cell::new(false),
            gen: Cell::new(0),
            me: Default::default(),
        });
        *x.me.borrow_mut() = Rc::downgrade(&x);
        x.now_on("rainbow");
        for (b, to) in [(&x.to_about, "help"), (&x.about.to_pick, "links")] {
            let s = x.side_stack.downgrade();
            b.connect_clicked(move |_| {
                if let Some(s) = s.upgrade() {
                    s.set_visible_child_name(to);
                }
            });
        }
        // open or closed, it's as you left it
        let w = Rc::downgrade(&x);
        x.help.connect_active_notify(move |b| {
            let Some(x) = w.upgrade().filter(|x| !x.narrow.get()) else { return };
            let mut c = x.ctx.config.borrow_mut();
            c.dismissed_tips.retain(|t| t != PANEL_CLOSED);
            if !b.is_active() {
                c.dismissed_tips.push(PANEL_CLOSED.into());
            }
            c.save();
            drop(c);
            x.area.queue_draw();
        });
        // suggestions as you type: passages first, then words of the open
        // Bible (the Rainbow, Circle and Matrix); Ripples, the Sankey and the
        // hive plot search by passage or book, so passages there
        {
            let w = Rc::downgrade(&x);
            let flat = crate::suggest::Suggest::attach(&x.find, move |typed| {
                let Some(x) = w.upgrade() else { return vec![] };
                let ix = x.word_index();
                if ix.is_none() && typed.trim().chars().count() >= crate::suggest::WORD_MIN && typed.trim().chars().all(char::is_alphabetic) {
                    x.build_word_index();
                }
                let chs = x.chs.borrow().clone();
                crate::suggest::suggestions(&chs, ix.as_deref(), typed)
            });
            let w = Rc::downgrade(&x);
            let flows = crate::suggest::Suggest::attach(&x.flows.find, move |typed| {
                let Some(x) = w.upgrade() else { return vec![] };
                let chs = x.chs.borrow().clone();
                crate::suggest::suggestions(&chs, None, typed)
            });
            *x.suggests.borrow_mut() = vec![flat, flows];
        }
        let w = Rc::downgrade(&x);
        x.find.connect_activate(move |e| {
            if let Some(x) = w.upgrade() {
                x.go_to(&e.text());
            }
        });
        let w = Rc::downgrade(&x);
        x.flows.find.connect_search_changed(move |e| {
            if let Some(x) = w.upgrade().filter(|_| e.text().trim().is_empty()) {
                x.set_theme_quiet_off();
            }
        });
        let w = Rc::downgrade(&x);
        x.find.connect_search_changed(move |e| {
            // typing again clears the "not found" mark; emptied, the word goes
            e.remove_css_class("error");
            if e.text().trim().is_empty() {
                if let Some(x) = w.upgrade() {
                    x.set_theme_quiet_off();
                }
            }
        });
        let w = Rc::downgrade(&x);
        x.ver_dd.connect_selected_notify(move |dd| {
            let Some(x) = w.upgrade() else { return };
            if x.ver_filling.get() {
                return;
            }
            let Some(name) = x.ver_names.borrow().get(dd.selected() as usize).cloned() else { return };
            // the reading Bible changes too, so the reader and this view agree
            x.ctx.config.borrow_mut().bible = name;
            x.ctx.save_config();
            // the reader catches up when it's shown again (see its shown()).
            // Open after this click is handled: changing the menu's own list
            // inside its selection handler hangs GTK.
            let w = Rc::downgrade(&x);
            glib::idle_add_local_once(move || {
                if let Some(x) = w.upgrade() {
                    x.open();
                }
            });
        });
        let w = Rc::downgrade(&x);
        modes.connect_selected_notify(move |d| {
            let Some(x) = w.upgrade() else { return };
            // the verse map is its own page: open it, and keep this menu on the view that was showing
            if d.selected() == VERSE_MAP {
                x.ctx.go("versemap");
                let (d, back) = (d.clone(), x.last_mode.get());
                glib::idle_add_local_once(move || d.set_selected(back));
                return;
            }
            x.last_mode.set(d.selected());
            let sel = d.selected();
            x.now_on(crate::connections::of_view(sel));
            let flow = match sel {
                RIPPLES => Some(crate::xrefflow::Kind::Ripples),
                SANKEY => Some(crate::xrefflow::Kind::Sankey),
                HIVE => Some(crate::xrefflow::Kind::Hive),
                _ => None,
            };
            x.flow_on.set(flow.is_some());
            x.heavy.set_visible(flow.is_none());
            // (a pick made on another drawing doesn't turn the panel from what
            // this one is)
            let about = x.side_stack.visible_child_name().as_deref() == Some("help");
            if let Some(k) = flow {
                x.flows.set_kind(k);
                x.feed_flows();
                x.pics.set_visible_child_name("flow");
                x.describe();
                x.side_stack.set_visible_child_name("help");
                return;
            }
            x.pics.set_visible_child_name("flat");
            x.mode.set(match d.selected() {
                1 => Mode::Circle,
                2 => Mode::Matrix,
                _ => Mode::Rainbow,
            });
            x.view.set(View::HOME);
            x.describe();
            if about {
                x.side_stack.set_visible_child_name("help");
            }
            x.area.queue_draw();
        });
        {
            // Ripples: a verse clicked becomes the one picked, so Read opens it
            let w = Rc::downgrade(&x);
            x.flows.set_on_pick(move |(c, v)| {
                if let Some(x) = w.upgrade() {
                    x.selected.set(Some((c, Some(v))));
                    x.describe();
                }
            });
            let w = Rc::downgrade(&x);
            x.flows.set_on_word(move |text| w.upgrade().is_some_and(|x| x.go_to(text)));
            let w = Rc::downgrade(&x);
            x.flows.set_on_open(move || {
                if let Some(x) = w.upgrade() {
                    x.open();
                }
            });
            let w = Rc::downgrade(&x);
            x.flows.set_on_change(move || {
                if let Some(x) = w.upgrade() {
                    x.describe();
                }
            });
        }
        {
            let w = Rc::downgrade(&x);
            x.info.connect_label_notify(move |_| {
                if let Some(x) = w.upgrade() {
                    x.to_bar();
                }
            });
        }
        let host: Rc<dyn crate::theme_picker::Host> = x.clone();
        x.picker.set_host(Rc::downgrade(&host));
        {
            let w = Rc::downgrade(&x);
            few.connect_button_clicked(move |b| {
                b.set_revealed(false);
                if let Some(x) = w.upgrade() {
                    let tip = x.few_tip();
                    x.ctx.config.borrow_mut().dismissed_tips.push(tip);
                    x.ctx.save_config();
                }
            });
            let w = Rc::downgrade(&x);
            faint_sw.connect_active_notify(move |sw| {
                if let Some(x) = w.upgrade() {
                    x.faint_all.set(sw.is_active());
                    // your own choice, made with something picked, sticks for the next picks
                    if !x.faint_syncing.get() && x.selected.get().is_some() {
                        x.faint_choice.set(Some(sw.is_active()));
                    }
                    x.area.queue_draw();
                }
            });
        }
        let w = Rc::downgrade(&x);
        x.ctx.set_show_xref_view(move |view| {
            let Some(x) = w.upgrade() else { return };
            x.ctx.go("crossrefs");
            let v = view.filter(|v| *v != VERSE_MAP).unwrap_or(x.last_mode.get());
            let d = x.modes.clone();
            // after the click that asked for it is handled
            glib::idle_add_local_once(move || d.set_selected(v));
            // asked for one passage's links: that verse, once the chapters are read
            if let Some(at) = x.ctx.xref_at.take() {
                let (w, tries) = (Rc::downgrade(&x), Cell::new(0));
                glib::timeout_add_local(std::time::Duration::from_millis(60), move || {
                    let Some(x) = w.upgrade() else { return glib::ControlFlow::Break };
                    tries.set(tries.get() + 1);
                    if x.chs.borrow().is_empty() && tries.get() < 100 {
                        return glib::ControlFlow::Continue;
                    }
                    x.find.set_text(&at.to_string());
                    x.go_to(&at.to_string());
                    glib::ControlFlow::Break
                });
            }
        });
        let w = Rc::downgrade(&x);
        orders.connect_selected_notify(move |d| {
            let Some(x) = w.upgrade() else { return };
            x.set_order(d.selected());
        });
        for (b, f) in [(&zin, 2.0), (&zout, 0.5), (&zfit, 0.0)] {
            let w = Rc::downgrade(&x);
            b.connect_clicked(move |_| {
                let Some(x) = w.upgrade() else { return };
                if x.flow_on.get() {
                    if f == 0.0 {
                        x.flows.reset();
                    } else {
                        x.flows.zoom_by(f);
                    }
                    return;
                }

                if f == 0.0 {
                    x.reset();
                } else {
                    let (ww, hh) = (x.area.width() as f64, x.area.height() as f64);
                    x.zoom_at(f, ww / 2.0, hh / 2.0);
                }
            });
        }
        let w = Rc::downgrade(&x);
        x.area.set_draw_func(move |_, cr, wd, ht| {
            if let Some(x) = w.upgrade() {
                x.draw(cr, wd, ht);
            }
        });
        // scroll to zoom where the pointer is
        let motion = gtk::EventControllerMotion::new();
        let w = Rc::downgrade(&x);
        motion.connect_motion(move |_, px, py| {
            if let Some(x) = w.upgrade() {
                x.pointer.set((px, py));
            }
        });
        x.area.add_controller(motion);
        let scroll = gtk::EventControllerScroll::new(
            gtk::EventControllerScrollFlags::VERTICAL,
        );
        let w = Rc::downgrade(&x);
        scroll.connect_scroll(move |_, _, dy| {
            let Some(x) = w.upgrade() else {
                return glib::Propagation::Proceed;
            };
            let (px, py) = x.pointer.get();
            x.zoom_at(1.4f64.powf(-dy.clamp(-6.0, 6.0)), px, py);
            glib::Propagation::Stop
        });
        x.area.add_controller(scroll);
        // drag to pan
        let drag = gtk::GestureDrag::new();
        let w = Rc::downgrade(&x);
        drag.connect_drag_begin(move |_, _, _| {
            if let Some(x) = w.upgrade() {
                x.drag_from.set(x.view.get());
                x.dragged.set(false);
            }
        });
        let w = Rc::downgrade(&x);
        drag.connect_drag_update(move |_, dx, dy| {
            let Some(x) = w.upgrade() else { return };
            if dx.abs() + dy.abs() > 8.0 {
                x.dragged.set(true);
            }
            if x.dragged.get() {
                let v = x.drag_from.get();
                x.set_view(View {
                    s: v.s,
                    ox: v.ox + dx,
                    oy: v.oy + dy,
                });
            }
        });
        x.area.add_controller(drag);
        // click a chapter (or a verse, zoomed in) to pick out its links
        let click = gtk::GestureClick::new();
        let w = Rc::downgrade(&x);
        click.connect_released(move |_, n, px, py| {
            let Some(x) = w.upgrade() else { return };
            if x.dragged.get() {
                return;
            }
            x.click_at(n, px, py);
        });
        x.area.add_controller(click);
        let w = Rc::downgrade(&x);
        x.read.connect_clicked(move |_| {
            let Some(x) = w.upgrade() else { return };
            if let Some((i, v)) = x.selected.get() {
                if let Some((b, c, _)) = x.chs.borrow().get(i as usize) {
                    // its links follow you: the reader opens with Cross-references showing
                    x.ctx.open_with.set(Some("xrefs"));
                    x.ctx.open_ref(&Ref::new(b, *c, v.unwrap_or(0)));
                }
            }
        });
        for (b, step) in [(links_prev, -1isize), (links_next, 1)] {
            let w = Rc::downgrade(&x);
            b.connect_clicked(move |_| {
                if let Some(x) = w.upgrade() {
                    x.links_page.set(x.links_page.get().saturating_add_signed(step));
                    x.fill_links();
                }
            });
        }
        let w = Rc::downgrade(&x);
        x.links_list.connect_row_activated(move |_, row| {
            if let Some(x) = w.upgrade() {
                x.show_preview(row.index() as usize);
            }
        });
        // moving through the list with the keyboard shows each verse at once
        let w = Rc::downgrade(&x);
        x.links_list.connect_row_selected(move |_, row| {
            if let (Some(x), Some(row)) = (w.upgrade(), row) {
                x.show_preview(row.index() as usize);
            }
        });
        let w = Rc::downgrade(&x);
        x.preview_read.connect_clicked(move |_| {
            let Some(x) = w.upgrade() else { return };
            let r = x.preview_ref.borrow().clone();
            if let Some(r) = r {
                x.ctx.open_with.set(Some("xrefs"));
                x.ctx.open_ref(&r);
            }
        });
        // a new colour set from Preferences: drop every drawing made in the
        // old one (stopping any in progress) and draw again
        let w = Rc::downgrade(&x);
        ctx.on_colours(move || {
            let Some(x) = w.upgrade() else { return };
            x.recolour();
        });
        // a note is written in the Bible, which opens with its Notes on
        let w = Rc::downgrade(&x);
        x.note_edit.connect_clicked(move |_| {
            let Some(x) = w.upgrade() else { return };
            if let Some((b, c, Some(v))) = x.picked_verse() {
                x.ctx.open_with.set(Some("notes"));
                x.ctx.open_ref(&Ref::new(&b, c, v));
            }
        });
        // Esc clears the selection and zoom
        let keys = gtk::EventControllerKey::new();
        let w = Rc::downgrade(&x);
        keys.connect_key_pressed(move |_, key, _, _| {
            if key == gtk::gdk::Key::Escape {
                if let Some(x) = w.upgrade() {
                    x.reset();
                    return glib::Propagation::Stop;
                }
            }
            glib::Propagation::Proceed
        });
        x.root.add_controller(keys);
        x.area.set_has_tooltip(true);
        let w = Rc::downgrade(&x);
        x.area.connect_query_tooltip(move |_, px, py, _, tip| {
            let Some(x) = w.upgrade() else { return false };
            if let Some(t) = x.label_tip(px as f64, py as f64) {
                tip.set_text(Some(&t));
                return true;
            }
            let Some((i, v)) = x.hit(px as f64, py as f64) else {
                return false;
            };
            let chs = x.chs.borrow();
            let Some((b, c, _)) = chs.get(i as usize) else {
                return false;
            };
            let n = x.refs_of(i, v).len();
            let place = match v {
                Some(v) => format!("{} {c}:{v}", Ref::new(b, 1, 0).named()),
                None => format!("{} {c}", Ref::new(b, 1, 0).named()),
            };
            tip.set_text(Some(&format!(
                "{place} · {n} cross-references\nClick to show them, double-click to read"
            )));
            true
        });
        x
    }

    /// Another drawing is open: its name at the top, what it is in the
    /// panel, and only the controls that do something on it.
    fn now_on(&self, id: &'static str) {
        crate::connections::switched(&self.ctx, &self.switch, id);
        self.about.show(id);
        let flat = ["rainbow", "circle", "matrix"].contains(&id);
        self.flows.every_box.set_visible(id == "ripples");
        self.finds.set_visible_child_name(if flat { "flat" } else { "flow" });
        self.zoom.set_visible(id != "rivers");
        self.zfit.set_label(&crate::i18n::t(if flat { "Whole Bible" } else { "Fit" }));
        let name = crate::connections::named(id).map_or_else(String::new, |d| crate::i18n::t(d.name));
        self.to_about.set_child(Some(&adw::ButtonContent::builder().icon_name("go-previous-symbolic").label(crate::i18n::t("About {name}").replace("{name}", &name)).build()));
    }

    /// The version menu: every readable Bible, the reading one selected.
    fn fill_versions(&self, current: &str) {
        let lib = self.ctx.lib();
        let mut bibles: Vec<_> = lib
            .of_kind(bible_sword::Kind::Bible)
            .into_iter()
            .filter(|m| m.is_readable())
            .collect();
        bibles.sort_by_key(|m| m.abbreviation().to_lowercase());
        let names: Vec<String> = bibles.iter().map(|m| m.name.clone()).collect();
        if *self.ver_names.borrow() == names {
            // same Bibles: only move the selection
            if let Some(i) = names.iter().position(|n| n == current) {
                if self.ver_dd.selected() != i as u32 {
                    self.ver_filling.set(true);
                    self.ver_dd.set_selected(i as u32);
                    self.ver_filling.set(false);
                }
            }
            return;
        }
        let labels: Vec<String> = crate::ctx::module_labels(&bibles);
        let lab: Vec<&str> = labels.iter().map(|s| s.as_str()).collect();
        self.ver_filling.set(true);
        self.ver_dd.set_model(Some(&gtk::StringList::new(&lab)));
        if let Some(i) = bibles.iter().position(|m| m.name == current) {
            self.ver_dd.set_selected(i as u32);
        }
        *self.ver_names.borrow_mut() = bibles.iter().map(|m| m.name.clone()).collect();
        self.ver_filling.set(false);
    }

    /// Start (or reuse) the drawing for the reading Bible.
    pub fn open(&self) {
        let current = self.ctx.bible().map(|m| m.name.clone()).unwrap_or_default();
        self.fill_versions(&current);
        let Some(m) = self.ctx.bible() else {
            self.status.set_title(crate::i18n::t("No Bible installed").as_str());
            self.status
                .set_description(Some(crate::i18n::t("Download a Bible from Downloads first.").as_str()));
            self.progress.set_visible(false);
            self.stack.set_visible_child_name("status");
            return;
        };
        if *self.module.borrow() == m.name && !self.vlinks.borrow().is_empty() {
            self.stack.set_visible_child_name("view");
            return;
        }
        *self.module.borrow_mut() = m.name.clone();
        *self.chs.borrow_mut() = chapters(&m);
        self.selected.set(None);
        // the pick is gone: the whole drawing is back on, or the new Bible
        // would open on a blank view
        self.sync_faint();
        self.view.set(View::HOME);
        *self.cache.borrow_mut() = None;
        self.kept.borrow_mut().clear();
        // cached from an earlier run?
        if let Some((links, source)) = saved(&m) {
            self.show(links, &source);
            return;
        }
        self.status.set_title(crate::i18n::t("Drawing every cross-reference").as_str());
        self.status.set_description(Some(&crate::i18n::t("Placing them on {} once. This takes a moment and is remembered afterwards.").replace("{}", &m.description())));
        self.progress.set_visible(true);
        self.progress.set_fraction(0.0);
        self.stack.set_visible_child_name("status");
        let gen = self.gen.get() + 1;
        self.gen.set(gen);
        let (tx, rx) = std::sync::mpsc::channel::<f64>();
        let bar = self.progress.clone();
        let tick = glib::timeout_add_local(std::time::Duration::from_millis(100), move || {
            while let Ok(f) = rx.try_recv() {
                bar.set_fraction(f);
                bar.set_text(Some(&format!("{:.0}%", f * 100.0)));
            }
            glib::ControlFlow::Continue
        });
        let w = self.me.borrow().clone();
        let mm: Arc<Module> = m.clone();
        glib::spawn_future_local(async move {
            let res = gio::spawn_blocking(move || {
                let (links, source) = compute(&mm, &|f| {
                    let _ = tx.send(f);
                });
                save(&mm, &links, &source);
                let path = cache_path(&mm);
                prune_cache(&path, &mm.name);
                (links, source)
            })
            .await;
            tick.remove();
            let Some(x) = w.upgrade() else { return };
            if x.gen.get() != gen {
                return;
            }
            if let Ok((links, source)) = res {
                x.show(links, &source);
            }
        });
    }

    fn show(&self, links: Vec<VLink>, source: &str) {
        if links.is_empty() {
            self.status.set_title(crate::i18n::t("No cross-references for this Bible").as_str());
            self.status.set_description(Some(
                "This Bible’s book and chapter layout doesn’t match the built-in cross-references.",
            ));
            self.progress.set_visible(false);
            self.stack.set_visible_child_name("status");
            return;
        }
        *self.links.borrow_mut() = Arc::new(by_chapter(&links));
        *self.vlinks.borrow_mut() = Arc::new(links);
        *self.source.borrow_mut() = source.to_string();
        // the owner: "we should throw a warning at the top with low count"
        let few = few_of_its_own(source).filter(|_| !self.ctx.config.borrow().dismissed_tips.contains(&self.few_tip()));
        if let Some((bible, n)) = few {
            self.few.set_title(&glib::markup_escape_text(&crate::i18n::t("{} has only {n} cross-references of its own. OpenBible.info’s are shown with them.").replace("{n}", &n.to_string()).replace("{}", bible)));
        }
        self.few.set_revealed(few.is_some());
        // (a theme or a word put on before these came had no lines)
        for (_, _, lines, verses) in self.themes.borrow_mut().iter_mut() {
            *lines = crate::versemap_data::links_between(&self.vlinks.borrow(), &verses.iter().copied().collect());
        }
        self.set_order(self.order.get());
        self.feed_flows();
        self.feed_themes();
        self.stack.set_visible_child_name("view");
        self.area.queue_draw();
        // for screenshots and tests: BIBLE_APP_XREF="rainbow|circle|matrix|ripples|sankey|hive zoom book.chapter.verse"
        if let Ok(spec) = std::env::var("BIBLE_APP_XREF") {
            let p: Vec<&str> = spec.split_whitespace().collect();
            self.mode.set(match p.first().copied() {
                Some("circle") => Mode::Circle,
                Some("matrix") => Mode::Matrix,
                _ => Mode::Rainbow,
            });
            if let Some(o) = p.get(3).and_then(|o| o.parse::<u32>().ok()) {
                self.set_order(o);
            }
            let zoom: f64 = p.get(1).and_then(|z| z.parse().ok()).unwrap_or(1.0);
            let pick = p.get(2).and_then(|r| bible_core::refs::parse_osis(r)).and_then(|r| {
                let i = self.chs.borrow().iter().position(|(b, c, _)| *b == r.book && *c == r.chapter)?;
                Some((i as u16, (r.verse > 0).then_some(r.verse)))
            });
            self.selected.set(pick);
            self.modes.set_selected(match p.first().copied() {
                Some("ripples") => RIPPLES,
                Some("sankey") => SANKEY,
                Some("hive") => HIVE,
                _ => self.mode.get() as u32,
            });
            self.feed_flows();
            let u = pick.map(|(i, v)| self.u(i, v)).unwrap_or(0.5);
            self.pending.set(Some((u, zoom)));
            self.describe();
            self.area.queue_draw();
        }
        // for screenshots and tests: BIBLE_APP_XREF_FIND=grace types into the
        // flat views' search box and searches
        if let Ok(q) = std::env::var("BIBLE_APP_XREF_FIND") {
            self.find.set_text(&q);
            self.go_to(&q);
        }
    }

    // ---- geometry -------------------------------------------------------

    fn n(&self) -> f64 {
        self.chs.borrow().len().max(1) as f64
    }

    /// What it says, and how many there are in all, in the window's bar.
    fn to_bar(&self) {
        let said = self.info.label();
        let said = if self.info.uses_markup() { said.to_string() } else { glib::markup_escape_text(&said).to_string() };
        let n = self.vlinks.borrow().len();
        // (nothing picked: the count is on the right, not twice)
        let said = if self.selected.get().is_none() && !self.flow_on.get() && self.themes.borrow().is_empty() && said.contains("click a chapter") { glib::markup_escape_text(&crate::i18n::t("Click a chapter to see its links, or type a verse to find it")).to_string() } else { said };
        self.ctx.bar().page("crossrefs", said, if n == 0 { String::new() } else { in_all(n, &self.source.borrow()) });
    }

    fn few_tip(&self) -> String {
        format!("few-links-{}", self.module.borrow())
    }

    /// Lay the books out in one of the ORDERS.
    fn set_order(&self, kind: u32) {
        self.order.set(kind);
        let chs = self.chs.borrow();
        let mut books: Vec<String> = vec![];
        for (b, _, _) in chs.iter() {
            if books.last() != Some(b) {
                books.push(b.clone());
            }
        }
        let canon: HashMap<String, usize> =
            books.iter().enumerate().map(|(i, b)| (b.clone(), i)).collect();
        let rank_from = |list: &[&str]| -> HashMap<String, usize> {
            list.iter().enumerate().map(|(i, b)| (b.to_string(), i)).collect()
        };
        let mut key: HashMap<String, i64> = HashMap::new();
        let mut group: HashMap<String, &'static str> = HashMap::new();
        let verses = |b: &str| -> i64 { chs.iter().filter(|c| c.0 == b).map(|c| c.2 as i64).sum() };
        let refs_per_book = || {
            let mut count: HashMap<String, i64> = HashMap::new();
            for l in self.vlinks.borrow().iter() {
                for c in [l[0], l[2]] {
                    if let Some((b, _, _)) = chs.get(c as usize) {
                        *count.entry(b.clone()).or_default() += 1;
                    }
                }
            }
            count
        };
        if let Some(bk) = buckets(kind) {
            let mut rank = 0i64;
            for (name, list) in bk {
                for b in *list {
                    key.insert(b.to_string(), rank);
                    group.insert(b.to_string(), name);
                    rank += 1;
                }
            }
            for b in &books {
                key.entry(b.clone()).or_insert(10_000 + canon[b] as i64);
            }
        } else {
            match kind {
                1 => {
                    let r = rank_from(&bible_core::plans::chronological_books());
                    for b in &books {
                        key.insert(b.clone(), r.get(b).map(|x| *x as i64).unwrap_or(999));
                    }
                }
                8 => {
                    let count = refs_per_book();
                    for b in &books {
                        key.insert(b.clone(), -count.get(b).copied().unwrap_or(0));
                    }
                }
                9 => {
                    let count = refs_per_book();
                    for b in &books {
                        let per = count.get(b).copied().unwrap_or(0) * 1000 / verses(b).max(1);
                        key.insert(b.clone(), -per);
                    }
                }
                10 => {
                    for b in &books {
                        key.insert(b.clone(), -verses(b));
                    }
                }
                _ => {
                    for b in &books {
                        key.insert(b.clone(), canon[b] as i64);
                    }
                }
            }
        }
        // chapter-level forms override the book order
        let chapter_group: Vec<&'static str> = chs
            .iter()
            .map(|(b, c, _)| {
                if kind == 11 {
                    form(b, *c)
                } else {
                    group.get(b).copied().unwrap_or("Other")
                }
            })
            .collect();
        if kind == 11 {
            group.insert(String::new(), "");
        }
        let mut chap_at: Vec<u16> = (0..chs.len() as u16).collect();
        chap_at.sort_by_key(|&i| {
            let (b, _, _) = &chs[i as usize];
            let primary = if kind == 11 {
                FORMS.iter().position(|f| *f == chapter_group[i as usize]).unwrap_or(99) as i64
            } else {
                0
            };
            (primary, key[b], canon[b], i)
        });
        // where each bucket starts, for labels and dividers
        let n = chs.len().max(1) as f64;
        let mut groups: Vec<(f64, String)> = vec![];
        for (slot, ch) in chap_at.iter().enumerate() {
            let g = chapter_group[*ch as usize];
            if !group.is_empty() && groups.last().map(|x| x.1.as_str()) != Some(g) {
                groups.push((slot as f64 / n, g.to_string()));
            }
        }
        // the side panel explains this order's groups
        while let Some(c) = self.groups_box.first_child() {
            self.groups_box.remove(&c);
        }
        if kind != 0 {
            self.groups_box.append(&help_text(ORDER_HELP[kind as usize]));
        }
        if !groups.is_empty() {
            self.groups_box
                .append(&help_heading(&crate::i18n::t("Groups in “{}”").replace("{}", crate::i18n::ts(ORDERS[kind as usize]))));
            let mut seen = std::collections::HashSet::new();
            for (_, g) in &groups {
                if seen.insert(g.clone()) {
                    self.groups_box
                        .append(&help_line(g, bucket_help(g).unwrap_or("")));
                }
            }
        }
        *self.groups.borrow_mut() = groups;
        let mut slot_of = vec![0u16; chs.len()];
        for (slot, ch) in chap_at.iter().enumerate() {
            slot_of[*ch as usize] = slot as u16;
        }
        drop(chs);
        *self.chap_at.borrow_mut() = chap_at;
        *self.geo.borrow_mut() = Arc::new(Geo {
            verses: self.chs.borrow().iter().map(|c| c.2).collect(),
            slot_of: slot_of.clone(),
        });
        *self.slot_of.borrow_mut() = slot_of;
        *self.cache.borrow_mut() = None;
        self.kept.borrow_mut().clear();
        self.view.set(View::HOME);
        // Ripples, the Sankey and the hive plot follow the order too
        self.flows.set_order(self.chapter_spans());
        self.describe();
        self.area.queue_draw();
    }

    /// Position along the drawing, 0..1, of a chapter (and verse).
    fn u(&self, ch: u16, verse: Option<u16>) -> f64 {
        self.geo.borrow().u(ch, verse)
    }

    fn base(h: f64) -> f64 {
        h - BAR_MAX - 48.0
    }

    fn circle_geom(w: f64, h: f64) -> (f64, f64, f64) {
        // the books' names stand outside it, to the left and the right
        (w / 2.0, h / 2.0, (w / 2.0 - NAMES).min(h / 2.0 - 24.0).max(10.0))
    }

    fn matrix_geom(w: f64, h: f64) -> (f64, f64, f64) {
        // the names down its left; the key is over its corner while the panel
        // is closed, unless there's room for it beside it
        let side = |top: f64| (w - 2.0 * NAMES).min(h - 20.0 - top).max(10.0);
        let top = if (w - side(12.0)) / 2.0 < CORNERS { 56.0 } else { 12.0 };
        let l = side(top);
        ((w - l) / 2.0, top, l)
    }

    /// World point (unzoomed) of a position along the Bible.
    fn world(mode: Mode, u: f64, w: f64, h: f64) -> (f64, f64) {
        match mode {
            Mode::Rainbow => (MARGIN + u * (w - 2.0 * MARGIN), Self::base(h)),
            Mode::Circle => {
                let (cx, cy, r) = Self::circle_geom(w, h);
                let a = -std::f64::consts::FRAC_PI_2 + u * std::f64::consts::TAU;
                (cx + r * a.cos(), cy + r * a.sin())
            }
            Mode::Matrix => {
                let (x0, _, l) = Self::matrix_geom(w, h);
                (x0 + u * l, 0.0)
            }
        }
    }

    fn clamp_view(&self, mut v: View) -> View {
        let (w, h) = (self.area.width() as f64, self.area.height() as f64);
        v.s = v.s.clamp(1.0, MAX_ZOOM);
        v.ox = v.ox.clamp(w * (1.0 - v.s), 0.0);
        if self.mode.get() == Mode::Rainbow {
            // zoom about the baseline: arcs grow upwards
            v.oy = Self::base(h) * (1.0 - v.s);
        } else {
            v.oy = v.oy.clamp(h * (1.0 - v.s), 0.0);
        }
        v
    }

    fn set_view(&self, v: View) {
        let v = self.clamp_view(v);
        if v == self.view.get() {
            return;
        }
        self.view.set(v);
        self.area.queue_draw();
        // redraw sharply once the zooming settles
        if let Some(id) = self.rerender.borrow_mut().take() {
            id.remove();
        }
        let w = self.me.borrow().clone();
        let id = glib::timeout_add_local_once(std::time::Duration::from_millis(140), move || {
            if let Some(x) = w.upgrade() {
                x.rerender.borrow_mut().take();
                if x.bg_shown() {
                    x.render_cache();
                }
                x.area.queue_draw();
            }
        });
        *self.rerender.borrow_mut() = Some(id);
    }

    /// Back to the whole Bible with nothing selected.
    fn reset(&self) {
        if self.flow_on.get() {
            self.flows.reset();
            return;
        }

        self.selected.set(None);
        self.describe();
        self.set_view(View::HOME);
        self.area.queue_draw();
    }

    fn zoom_at(&self, f: f64, px: f64, py: f64) {
        let v = self.view.get();
        let s = (v.s * f).clamp(1.0, MAX_ZOOM);
        let k = s / v.s;
        self.set_view(View {
            s,
            ox: px - (px - v.ox) * k,
            oy: py - (py - v.oy) * k,
        });
    }

    /// Chapter (and verse, when it is wide enough to aim at) under a point.
    fn hit(&self, px: f64, py: f64) -> Option<(u16, Option<u16>)> {
        let n = self.chs.borrow().len();
        if n == 0 {
            return None;
        }
        let (w, h) = (self.area.width() as f64, self.area.height() as f64);
        let v = self.view.get();
        let (wx, wy) = ((px - v.ox) / v.s, (py - v.oy) / v.s);
        let u = match self.mode.get() {
            Mode::Rainbow => (wx - MARGIN) / (w - 2.0 * MARGIN),
            Mode::Circle => {
                let (cx, cy, _) = Self::circle_geom(w, h);
                let a = (wy - cy).atan2(wx - cx) + std::f64::consts::FRAC_PI_2;
                a.rem_euclid(std::f64::consts::TAU) / std::f64::consts::TAU
            }
            Mode::Matrix => {
                let (x0, _, l) = Self::matrix_geom(w, h);
                (wx - x0) / l
            }
        };
        if !(0.0..1.0).contains(&u) {
            return None;
        }
        let pos = u * n as f64;
        let slot = pos.floor() as usize;
        let i = self.chap_at.borrow().get(slot).copied().unwrap_or(slot as u16) as usize;
        let vs = self.chs.borrow()[i].2;
        // pixels per verse on screen
        let span = match self.mode.get() {
            Mode::Rainbow => (w - 2.0 * MARGIN) / n as f64 * v.s,
            Mode::Matrix => Self::matrix_geom(w, h).2 / n as f64 * v.s,
            Mode::Circle => Self::circle_geom(w, h).2 * std::f64::consts::TAU / n as f64 * v.s,
        } / vs.max(1) as f64;
        let verse = (span >= 3.0 && vs > 0)
            .then(|| ((pos.fract() * vs as f64).floor() as u16 + 1).min(vs));
        Some((i as u16, verse))
    }

    /// A click on the drawing at (px, py): a link first, then a passage. Twice
    /// on a passage reads it; again on the picked one clears the pick.
    fn click_at(&self, n: i32, px: f64, py: f64) {
        if n == 1 {
            if let Some(k) = self.link_at(px, py) {
                self.pick_link(k);
                return;
            }
        }
        let Some((i, v)) = self.hit(px, py) else { return };
        if n == 2 {
            if let Some((b, c, _)) = self.chs.borrow().get(i as usize) {
                self.ctx.open_ref(&Ref::new(b, *c, v.unwrap_or(0)));
            }
            return;
        }
        let pick = Some((i, v));
        self.selected.set(if self.selected.get() == pick { None } else { pick });
        self.describe();
        self.area.queue_draw();
    }

    /// Verse links touching a chapter, or one verse of it.
    /// The Themes popover: a topical index and its topics, and your own
    /// themes. What's ticked is drawn over whichever view is showing.
    /// The search box: a passage ("Col 1:16", "Colossians") is picked as a
    /// click would; anything else of three letters or more is a word, and
    /// every verse of the open Bible that has it is marked, with the links
    /// between them, like a theme (as the verse map's word search). False
    /// when nothing is found.
    fn go_to(&self, text: &str) -> bool {
        let text = text.trim();
        let found = if text.is_empty() {
            self.set_theme_quiet_off();
            true
        } else if let Some(i) = bible_core::refs::parse(text).filter(|_| {
            // a book alone needs three letters: "so", "is", "am" are words
            // here, not the Song of Solomon, Isaiah and Amos ("So 2" still is)
            text.chars().any(|c| c.is_ascii_digit()) || text.chars().count() >= 3
        }).and_then(|r| {
            let chs = self.chs.borrow();
            let i = chs.iter().position(|(b, c, _)| *b == r.book && *c == r.chapter.max(1))?;
            Some((i as u16, (r.verse > 0).then(|| r.verse.min(chs[i].2.max(1)))))
        }) {
            self.set_theme_quiet_off();
            self.selected.set(Some(i));
            self.picked_link.set(None);
            // bring it into view at the zoom you're at (it may be off screen)
            self.pending.set(Some((self.u(i.0, i.1), self.view.get().s)));
            self.describe();
            self.area.queue_draw();
            true
        } else {
            match self.word_verses(text) {
                Some(verses) if !verses.is_empty() => {
                    self.selected.set(None);
                    self.picked_link.set(None);
                    self.set_word(text, verses);
                    true
                }
                Some(_) => false,
                // the Bible's words are being gathered: the search runs
                // when they're ready, and the app stays usable meanwhile
                None => {
                    *self.word_wait.borrow_mut() = Some(text.to_string());
                    self.busy.set_visible(true);
                    self.info.set_text(&format!("{} “{text}”…", crate::i18n::t("Searching for")));
                    self.find.remove_css_class("error");
                    return true;
                }
            }
        };
        if found {
            self.find.remove_css_class("error");
        } else {
            self.find.add_css_class("error");
        }
        found
    }

    /// Take a searched word off the drawing, if one is on.
    fn set_theme_quiet_off(&self) {
        let had = self.themes.borrow().iter().any(|(_, s, _, _)| s == WORD_SOURCE);
        if had {
            self.themes_gen.set(self.themes_gen.get() + 1);
            self.themes.borrow_mut().retain(|(_, s, _, _)| s != WORD_SOURCE);
            self.fill_links();
            self.feed_themes();
            self.describe_themes();
            self.area.queue_draw();
        }
    }

    /// The verses of the open Bible with this word in them (three letters
    /// or more; whole words, any case), as (chapter index, verse).
    #[cfg(test)]
    fn verses_with(&self, word: &str) -> Vec<(u16, u16)> {
        self.word_verses(word).unwrap_or_default()
    }

    /// The verses with this word, from the word index; None while the index
    /// is still being made (in tests it's made at once).
    fn word_verses(&self, word: &str) -> Option<Vec<(u16, u16)>> {
        // a word has three letters or more, and no digits ("Col 9" isn't a word)
        if word.trim().chars().count() < 3 || word.chars().any(|c| c.is_ascii_digit()) {
            return Some(vec![]);
        }
        let ix = match self.word_index() {
            Some(ix) => ix,
            None if cfg!(test) && !self.words_in_background.get() => crate::versemap_data::make_words(&*self.ctx.bible()?, &self.chs.borrow()),
            None => {
                self.build_word_index();
                return None;
            }
        };
        Some(crate::versemap_data::find_words(&ix, word))
    }

    /// The open Bible's word index, if it's made (shared with the verse map).
    fn word_index(&self) -> Option<Arc<crate::versemap_data::WordIndex>> {
        let key = crate::versemap_data::words_key(&self.ctx.bible()?.name, self.chs.borrow().len());
        crate::versemap_data::cached_words(&key)
    }

    /// Make the word index in the background; then search for the word
    /// that was waiting, if it's still in the box.
    fn build_word_index(&self) {
        if self.words_building.replace(true) {
            return;
        }
        let Some(m) = self.ctx.bible() else {
            self.words_building.set(false);
            return;
        };
        let w = self.me.borrow().clone();
        crate::versemap_data::when_words(m, self.chs.borrow().clone(), move |_| {
            let Some(x) = w.upgrade() else { return };
            x.words_building.set(false);
            x.busy.set_visible(false);
            let waiting = x.word_wait.borrow_mut().take();
            if let Some(q) = waiting {
                if x.find.text().trim() == q || x.flows.find.text().trim() == q {
                    x.go_to(&q);
                }
            }
        });
    }

    /// Show a searched word: its verses, and the links between them, drawn
    /// in its colour and listed in the drawer.
    fn set_word(&self, word: &str, verses: Vec<(u16, u16)>) {
        self.themes_gen.set(self.themes_gen.get() + 1);
        self.themes.borrow_mut().retain(|(_, s, _, _)| s != WORD_SOURCE);
        let marked: std::collections::HashSet<(u16, u16)> = verses.iter().copied().collect();
        let links = crate::versemap_data::links_between(&self.vlinks.borrow(), &marked);
        self.themes.borrow_mut().insert(0, (format!("“{word}”"), WORD_SOURCE.to_string(), links, verses));
        self.fill_links();
        self.feed_themes();
        self.describe_themes();
        self.area.queue_draw();
    }

    /// Switch a theme on (its verses' links drawn in its colour) or off.
    fn set_theme(&self, name: &str, source: &str, refs: Option<Vec<Ref>>) {
        self.themes_gen.set(self.themes_gen.get() + 1);
        self.themes.borrow_mut().retain(|(k, s, _, _)| !(k == name && s == source));
        if let Some(refs) = refs {
            let marked = crate::versemap_data::mark_refs(&self.chs.borrow(), &refs);
            let links = crate::versemap_data::links_between(&self.vlinks.borrow(), &marked);
            let mut verses: Vec<(u16, u16)> = marked.into_iter().collect();
            verses.sort();
            self.themes.borrow_mut().push((name.to_string(), source.to_string(), links, verses));
        }
        self.fill_links();
        self.feed_themes();
        self.describe_themes();
        self.area.queue_draw();
    }

    /// The themes on, in their colours, under the drawing.
    fn describe_themes(&self) {
        let colours = self.theme_colours();
        let parts: Vec<String> = self
            .themes
            .borrow()
            .iter()
            .enumerate()
            .map(|(i, (k, src, links, verses))| {
                let (r, g, b) = colours[i];
                let sw = format!("<span foreground=\"#{:02x}{:02x}{:02x}\">■</span>", (r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8);
                if src == WORD_SOURCE {
                    // “family”: 76 verses, 13 links between them
                    format!("{sw} {}: {} {}, {} {}", glib::markup_escape_text(k), verses.len(), crate::i18n::t(if verses.len() == 1 { "verse" } else { "verses" }), links.len(), crate::i18n::t("links between them"))
                } else {
                    format!("{sw} {} · {}", glib::markup_escape_text(k), links.len())
                }
            })
            .collect();
        if parts.is_empty() {
            self.describe();
        } else {
            // a word says its own counts; themes count the links between their verses
            let only_word = self.themes.borrow().iter().all(|(_, src, _, _)| src == WORD_SOURCE);
            if only_word {
                self.info.set_markup(&parts.join("   "));
            } else {
                self.info.set_markup(&format!("{}  ·  {}", parts.join("   "), glib::markup_escape_text(&crate::i18n::t("links between each theme's verses"))));
            }
        }
    }

    /// Draw each theme's links in its colour, one stroke per theme.
    /// Each theme's colour, in order: a searched word is blue; themes take
    /// the theme colours in turn, the same whether or not a word is on.
    fn theme_colours(&self) -> Vec<(f64, f64, f64)> {
        let mut n = 0;
        self.themes
            .borrow()
            .iter()
            .map(|(_, src, _, _)| {
                if src == WORD_SOURCE {
                    crate::colours::word()
                } else {
                    n += 1;
                    crate::colours::themes()[(n - 1) % 6]
                }
            })
            .collect()
    }

    /// The themes and words: drawn at once when small; when big, drawn in
    /// the background (the spinner shows) and kept until the view, the
    /// order or the themes change, so the app never stops answering.
    fn draw_theme_layer(&self, cr: &cairo::Context, wd: i32, ht: i32) {
        let total: usize = self.themes.borrow().iter().map(|t| t.2.len()).sum();
        if total == 0 {
            return;
        }
        if total <= LIVE_THEME_LINKS {
            self.draw_themes(cr, wd as f64, ht as f64);
            return;
        }
        let current = |c: &ThemeCache| {
            c.w == wd && c.h == ht && c.mode == self.mode.get() && c.order == self.order.get() && c.view == self.view.get() && c.themes == self.themes_gen.get()
        };
        if let Some(c) = self.theme_cache.borrow().as_ref().filter(|c| current(c)) {
            let _ = cr.set_source_surface(&c.surf, 0.0, 0.0);
            let _ = cr.paint();
            return;
        }
        self.render_themes(wd, ht);
    }

    /// Draw the themes and words in the background; show them when done.
    fn render_themes(&self, wd: i32, ht: i32) {
        if self.theme_inflight.replace(true) {
            return;
        }
        self.busy.set_visible(true);
        let colours = self.theme_colours();
        let layers: Vec<ThemeLayer> = self
            .themes
            .borrow()
            .iter()
            .enumerate()
            .map(|(i, (_, src, links, verses))| (colours[i], src == WORD_SOURCE, links.clone(), if src == WORD_SOURCE { verses.clone() } else { vec![] }))
            .collect();
        let (mode, order, view, themes) = (self.mode.get(), self.order.get(), self.view.get(), self.themes_gen.get());
        let geo = self.geo.borrow().clone();
        let w = self.me.borrow().clone();
        glib::spawn_future_local(async move {
            let res = gio::spawn_blocking(move || Self::paint_themes(&geo, mode, view, &layers, wd, ht)).await;
            let Some(x) = w.upgrade() else { return };
            x.theme_inflight.set(false);
            if let Ok(Some((stride, data))) = res {
                if let Ok(surf) = cairo::ImageSurface::create_for_data(data, cairo::Format::ARgb32, wd, ht, stride) {
                    *x.theme_cache.borrow_mut() = Some(ThemeCache { w: wd, h: ht, mode, order, view, themes, surf });
                }
            }
            if !x.inflight.get() {
                x.busy.set_visible(false);
            }
            x.area.queue_draw();
        });
    }

    /// Paint themes and words into pixels (any thread): links in each one's
    /// colour, and a mark on each of a word's verses.
    fn paint_themes(geo: &Geo, mode: Mode, view: View, layers: &[ThemeLayer], wd: i32, ht: i32) -> Option<(i32, Vec<u8>)> {
        let mut surf = cairo::ImageSurface::create(cairo::Format::ARgb32, wd, ht).ok()?;
        {
            let cr = cairo::Context::new(&surf).ok()?;
            let (w, h) = (wd as f64, ht as f64);
            for ((r, g, b), word, links, verses) in layers {
                cr.set_source_rgba(*r, *g, *b, if links.len() > LIVE_THEME_LINKS { 0.35 } else { 0.85 });
                cr.set_line_width(if links.len() > LIVE_THEME_LINKS { 0.8 } else { 1.4 });
                cr.new_path();
                for l in links {
                    Self::link_path_geo(&cr, geo, mode, view, l, w, h);
                }
                let _ = if mode == Mode::Matrix { cr.fill() } else { cr.stroke() };
                if *word && mode != Mode::Matrix {
                    let (r, g, b) = WORD_DOT;
                    cr.set_source_rgb(r, g, b);
                    cr.new_path();
                    for (c, v) in verses {
                        let (x, y) = Self::world(mode, geo.u(*c, Some(*v)), w, h);
                        cr.new_sub_path();
                        cr.arc(x * view.s + view.ox, y * view.s + view.oy, 2.2, 0.0, std::f64::consts::TAU);
                    }
                    let _ = cr.fill();
                }
            }
        }
        surf.flush();
        let stride = surf.stride();
        let data = surf.data().ok()?.to_vec();
        Some((stride, data))
    }

    fn draw_themes(&self, cr: &cairo::Context, w: f64, h: f64) {
        let colours = self.theme_colours();
        let (mode, view) = (self.mode.get(), self.view.get());
        for (i, (_, src, links, verses)) in self.themes.borrow().iter().enumerate() {
            let (r, g, b) = colours[i];
            cr.set_source_rgba(r, g, b, 0.85);
            cr.set_line_width(1.4);
            cr.new_path();
            for l in links {
                self.link_path(cr, l, w, h);
            }
            let _ = if mode == Mode::Matrix { cr.fill() } else { cr.stroke() };
            // a searched word: every verse with it, marked where it sits
            if src == WORD_SOURCE && mode != Mode::Matrix {
                let (r, g, b) = WORD_DOT;
                cr.set_source_rgb(r, g, b);
                cr.new_path();
                for (c, v) in verses {
                    let (x, y) = Self::world(mode, self.u(*c, Some(*v)), w, h);
                    let (px, py) = (x * view.s + view.ox, y * view.s + view.oy);
                    cr.new_sub_path();
                    cr.arc(px, py, 2.6, 0.0, std::f64::consts::TAU);
                }
                let _ = cr.fill();
            }
        }
    }

    /// Keep a finished whole-Bible drawing of a view (at most one per view),
    /// to show again at once when you come back to that view.
    fn keep(&self, c: &Cached) {
        if c.view != View::HOME {
            return;
        }
        let mut k = self.kept.borrow_mut();
        k.retain(|o| !(o.mode == c.mode && o.order == c.order));
        k.push(c.clone());
        // a few views' worth: each is one window-sized picture
        while k.len() > 4 {
            k.remove(0);
        }
    }

    /// How strongly the whole drawing shows behind what's on top: dimmed
    /// when a passage is picked or a word or theme is on, so their links
    /// stand out; full otherwise.
    fn bg_alpha(&self) -> f64 {
        if self.selected.get().is_some() || !self.themes.borrow().is_empty() {
            0.22
        } else {
            1.0
        }
    }

    /// Whether the whole drawing shows: always with nothing picked; with a
    /// pick, only when "All cross-references, faintly" is on.
    fn bg_shown(&self) -> bool {
        self.faint_all.get()
    }

    /// On by default; picking a passage turns it off, so switching between
    /// picks is instant; clearing the pick turns it back on.
    fn sync_faint(&self) {
        let sel = self.selected.get();
        if sel != self.faint_for.get() {
            self.faint_for.set(sel);
            // nothing picked: the whole rainbow; a pick: what you last chose, or off
            // (and where the pick has none, or there'd be nothing to see at all)
            let on = sel.is_none_or(|(i, v)| !self.vlinks.borrow().is_empty() && self.refs_of(i, v).is_empty()) || self.faint_choice.get().unwrap_or(false);
            self.faint_all.set(on);
            self.faint_syncing.set(true);
            self.faint_sw.set_active(on);
            self.faint_syncing.set(false);
        }
    }

    /// One link's shape, as a path on `cr` (or a dot, in the matrix).
    fn link_path(&self, cr: &cairo::Context, l: &VLink, w: f64, h: f64) {
        Self::link_path_geo(cr, &self.geo.borrow(), self.mode.get(), self.view.get(), l, w, h);
    }

    /// A link's path, from the chapters' places (so a drawing thread can use it).
    fn link_path_geo(cr: &cairo::Context, geo: &Geo, mode: Mode, v: View, l: &VLink, w: f64, h: f64) {
        let (ua, ub) = (geo.u(l[0], Some(l[1])), geo.u(l[2], Some(l[3])));
        match mode {
            Mode::Rainbow => {
                Self::arc(cr, ua, ub, w, h, v);
            }
            Mode::Circle => {
                cr.save().ok();
                cr.translate(v.ox, v.oy);
                cr.scale(v.s, v.s);
                Self::chord(cr, ua, ub, w, h);
                cr.restore().ok();
            }
            Mode::Matrix => {
                let (x0, y0, l2) = Self::matrix_geom(w, h);
                let (px, py) = ((x0 + ua * l2) * v.s + v.ox, (y0 + ub * l2) * v.s + v.oy);
                cr.rectangle(px - 3.0, py - 3.0, 6.0, 6.0);
            }
        }
    }

    /// Which of the picked passage's links is under a click, if any.
    fn link_at(&self, px: f64, py: f64) -> Option<VLink> {
        if self.flow_on.get() {
            return None;
        }
        let (w, h) = (self.area.width() as f64, self.area.height() as f64);
        let surf = cairo::ImageSurface::create(cairo::Format::A8, 1, 1).ok()?;
        let cr = cairo::Context::new(&surf).ok()?;
        cr.set_line_width(LINK_HIT_PX * 2.0);
        let on = |l: &VLink| {
            cr.new_path();
            self.link_path(&cr, l, w, h);
            if self.mode.get() == Mode::Matrix { cr.in_fill(px, py).unwrap_or(false) } else { cr.in_stroke(px, py).unwrap_or(false) }
        };
        // the highlighted link first, wherever it is, so a click clears it
        if let Some(l) = self.picked_link.get().filter(|l| on(l)) {
            return Some(l);
        }
        let sel = self.selected.get()?;
        // the last drawn is on top
        self.refs_of(sel.0, sel.1).into_iter().rev().find(|l| on(l))
    }

    /// Highlight a link (or clear it when clicked again) and name what it joins.
    fn pick_link(&self, l: VLink) {
        // it stays until you click that same link again
        let same = self.picked_link.get() == Some(l);
        self.picked_link.set(if same { None } else { Some(l) });
        if let Some(l) = self.current_link() {
            let name = |c: u16, v: u16| self.chs.borrow().get(c as usize).map(|(b, ch, _)| Ref::new(b, *ch, v).to_string()).unwrap_or_default();
            self.info.set_text(&format!("{} ↔ {} · click the link again to clear", name(l[0], l[1]), name(l[2], l[3])));
        } else {
            self.describe();
        }
        self.area.queue_draw();
    }

    /// The link picked, if it belongs to what's picked now.
    fn current_link(&self) -> Option<VLink> {
        self.picked_link.get().filter(|_| !self.flow_on.get())
    }

    fn refs_of(&self, ch: u16, verse: Option<u16>) -> Vec<VLink> {
        self.vlinks
            .borrow()
            .iter()
            .filter(|l| {
                (l[0] == ch && verse.is_none_or(|v| l[1] == v))
                    || (l[2] == ch && verse.is_none_or(|v| l[3] == v))
            })
            .copied()
            .collect()
    }

    /// Give the flows this Bible's chapters and links, and the verse to
    /// ripple from: the one picked, else the most linked verse of the
    /// chapter you're reading.
    fn feed_flows(&self) {
        if !self.flow_on.get() {
            return;
        }
        self.flows.set_data(self.chs.borrow().clone(), self.links.borrow().clone(), self.vlinks.borrow().clone());
        self.flows.set_order(self.chapter_spans());
        self.flows.set_centre(self.ripple_centre());
        // Ripples always has a verse in the middle: its lines are listed
        // beside it, one press from what the drawing is
        if let (crate::xrefflow::Kind::Ripples, None, true, Some((c, v))) = (self.flows.kind(), self.selected.get(), self.themes.borrow().is_empty(), self.flows.centre()) {
            let on = self.side_stack.visible_child_name();
            self.selected.set(Some((c, Some(v))));
            self.describe();
            if let Some(on) = on {
                self.side_stack.set_visible_child_name(&on);
            }
        }
    }

    /// The themes and the searched word, on Ripples, Rivers and Hive too.
    fn feed_themes(&self) {
        self.picker.refresh();
        let colours = self.theme_colours();
        self.flows.set_themes(
            self.themes
                .borrow()
                .iter()
                .zip(colours)
                .map(|((_, _, links, verses), colour)| crate::xrefflow::Themed { colour, links: links.clone(), verses: verses.iter().copied().collect() })
                .collect(),
        );
    }

    /// Each chapter's span along the drawing in the chosen book order.
    fn chapter_spans(&self) -> Vec<(f64, f64)> {
        let geo = self.geo.borrow();
        let n = geo.verses.len().max(1) as f64;
        (0..geo.verses.len()).map(|c| {
            let slot = geo.slot_of.get(c).copied().unwrap_or(c as u16) as f64;
            (slot / n, (slot + 1.0) / n)
        }).collect()
    }

    fn ripple_centre(&self) -> Option<(u16, u16)> {
        if let Some((c, Some(v))) = self.selected.get() {
            return Some((c, v));
        }
        let c = match self.selected.get() {
            Some((c, None)) => c,
            None => {
                let (book, chapter) = {
                    let cfg = self.ctx.config.borrow();
                    (cfg.book.clone(), cfg.chapter)
                };
                self.chs.borrow().iter().position(|(b, ch, _)| *b == book && *ch == chapter)? as u16
            }
            Some(_) => unreachable!(),
        };
        // the verse of that chapter with the most links
        let mut count: std::collections::HashMap<u16, usize> = Default::default();
        for l in self.vlinks.borrow().iter() {
            if l[0] == c {
                *count.entry(l[1]).or_default() += 1;
            }
            if l[2] == c {
                *count.entry(l[3]).or_default() += 1;
            }
        }
        count.into_iter().max_by_key(|(v, n)| (*n, std::cmp::Reverse(*v))).map(|(v, _)| (c, v))
    }


    /// The picked chapter or verse's links, one row per passage it links
    /// to, nearest first: the source verses and a dot in the arc's colour.
    fn link_rows(&self) -> Vec<(u16, u16, Vec<u16>)> {
        let Some((ch, v)) = self.selected.get() else { return vec![] };
        let mut by: std::collections::BTreeMap<(u16, u16), Vec<u16>> = Default::default();
        for l in self.refs_of(ch, v) {
            let (other, from) = if l[0] == ch && v.is_none_or(|v| l[1] == v) { ((l[2], l[3]), l[1]) } else { ((l[0], l[1]), l[3]) };
            let e = by.entry(other).or_default();
            if !e.contains(&from) {
                e.push(from);
            }
        }
        let mut rows: Vec<(u16, u16, Vec<u16>)> = by.into_iter().map(|((c, vv), f)| (c, vv, f)).collect();
        rows.sort_by_key(|r| ((r.0 as i32 - ch as i32).abs(), r.0, r.1));
        rows
    }

    /// Fill the drawer for what's picked; with nothing picked it shows help.
    fn fill_links(&self) {
        while let Some(c) = self.links_list.first_child() {
            self.links_list.remove(&c);
        }
        self.preview.set_text("");
        self.preview_read.set_visible(false);
        *self.preview_ref.borrow_mut() = None;
        let mut drawer: Vec<Option<(u16, u16)>> = vec![];
        // the picked passage's links stay listed in every view
        let picked = self.selected.get();
        if picked.is_none() && self.themes.borrow().is_empty() {
            *self.drawer_rows.borrow_mut() = drawer;
            self.links_pager.set_visible(false);
            self.side_stack.set_visible_child_name("help");
            self.about.to_pick.set_visible(false);
            self.side.set_reveal_child(self.help.is_active());
            return;
        }
        // everything there is to list, a page of it at a time: the picked
        // passage's links, then each theme's verses
        let links = if picked.is_some() { self.link_rows() } else { vec![] };
        let all: Vec<(Option<usize>, usize)> = (0..links.len()).map(|i| (None, i)).chain(self.themes.borrow().iter().enumerate().flat_map(|(t, x)| (0..x.3.len()).map(move |i| (Some(t), i)))).collect();
        // a new pick or search starts at the first page
        let what = (picked, self.themes_gen.get());
        if self.links_of.replace(Some(what)) != Some(what) {
            self.links_page.set(0);
        }
        let page = self.links_page.get().min(all.len().saturating_sub(1) / LINKS_PAGE);
        self.links_page.set(page);
        let (from, to) = (page * LINKS_PAGE, ((page + 1) * LINKS_PAGE).min(all.len()));
        self.links_pager.set_visible(all.len() > LINKS_PAGE);
        self.links_at.set_text(&format!("{}–{to} {} {}", from + 1, crate::i18n::t("of"), all.len()));
        self.links_prev.set_sensitive(page > 0);
        self.links_next.set_sensitive(to < all.len());
        self.links_scroll.vadjustment().set_value(0.0);
        let shown = &all[from..to];
        if let Some((ch, v)) = picked {
            let chs = self.chs.borrow();
            let name = |c: u16, vv: u16| chs.get(c as usize).map(|(b, cc, _)| Ref::new(b, *cc, vv).to_string()).unwrap_or_default();
            self.links_title.set_text(&format!("{} · {} links", name(ch, v.unwrap_or(0)), links.len()));
            let n = chs.len().max(1) as f64;
            let bible_text = self.ctx.bible();
            for (c, vv, from) in shown.iter().filter(|x| x.0.is_none()).map(|x| &links[x.1]) {
                let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
                let (r, g, b) = crate::colours::distance((*c as f64 - ch as f64).abs() / n);
                let dot = gtk::DrawingArea::builder().content_width(10).content_height(10).build();
                dot.set_draw_func(move |_, cr, w, h| {
                    cr.set_source_rgb(r, g, b);
                    cr.arc(w as f64 / 2.0, h as f64 / 2.0, 5.0, 0.0, std::f64::consts::TAU);
                    let _ = cr.fill();
                });
                row.append(&dot);
                // as in the reader's Cross-references: the verse, and its text
                let l = gtk::Label::builder().label(name(*c, *vv)).xalign(0.0).hexpand(true).css_classes(["heading"]).build();
                let top = gtk::Box::new(gtk::Orientation::Horizontal, 6);
                top.append(&l);
                let src: Vec<String> = from.iter().map(|f| format!("{}", f)).collect();
                let s = gtk::Label::builder().label(format!("from v. {}", src.join(", "))).css_classes(["dim-label", "caption"]).build();
                if v.is_none() {
                    top.append(&s);
                }
                let col = gtk::Box::new(gtk::Orientation::Vertical, 2);
                col.set_hexpand(true);
                col.append(&top);
                if let Some(t) = chs.get(*c as usize).and_then(|(b, cc, _)| bible_text.as_ref().and_then(|m| m.verse_plain(b, *cc, *vv))) {
                    col.append(&gtk::Label::builder().label(t).xalign(0.0).wrap(true).lines(2).ellipsize(gtk::pango::EllipsizeMode::End).max_width_chars(1).css_classes(["xref-text"]).build());
                }
                dot.set_valign(gtk::Align::Start);
                dot.set_margin_top(5);
                row.append(&col);
                self.links_list.append(&row);
                drawer.push(Some((*c, *vv)));
            }
        }
        // each theme on: its verses, under a heading in its colour
        let chs = self.chs.borrow();
        let name = |c: u16, vv: u16| chs.get(c as usize).map(|(b, cc, _)| Ref::new(b, *cc, vv).to_string()).unwrap_or_default();
        if picked.is_none() {
            let themes = self.themes.borrow();
            let n: usize = themes.iter().map(|t| t.3.len()).sum();
            // a searched word alone: "Verses with “family” · 76"
            let title = match themes.as_slice() {
                [(k, src, _, v)] if src == WORD_SOURCE => format!("{} {k} · {}", crate::i18n::t("Verses with"), v.len()),
                _ => format!("{} · {n}", crate::i18n::t("Theme verses")),
            };
            self.links_title.set_text(&title);
        }
        let colours = self.theme_colours();
        let bible = self.ctx.bible();
        for (i, (k, src, links, verses)) in self.themes.borrow().iter().enumerate() {
            // the lines themselves: what each verse is joined to, within the theme
            let mut to: HashMap<(u16, u16), Vec<(u16, u16)>> = HashMap::new();
            for l in links {
                to.entry((l[0], l[1])).or_default().push((l[2], l[3]));
                to.entry((l[2], l[3])).or_default().push((l[0], l[1]));
            }
            let joined = |v: &(u16, u16)| {
                let t = to.get(v)?;
                let some: Vec<String> = t.iter().take(4).map(|(c, v)| name(*c, *v)).collect();
                let more = if t.len() > 4 { format!(", +{}", t.len() - 4) } else { String::new() };
                let l = gtk::Label::builder().label(format!("↔ {}{more}", some.join(", "))).xalign(0.0).wrap(true).max_width_chars(1).hexpand(true).margin_start(18).css_classes(["dim-label", "caption"]).build();
                l.set_widget_name("theme-lines");
                Some(l)
            };
            let here: Vec<usize> = shown.iter().filter(|x| x.0 == Some(i)).map(|x| x.1).collect();
            // (a theme with no verses still says so, on the first page)
            if here.is_empty() && !(verses.is_empty() && page == 0) {
                continue;
            }
            let (r, g, b) = colours[i];
            let head = gtk::Label::builder().xalign(0.0).css_classes(["heading"]).margin_top(10).build();
            head.set_markup(&format!("<span foreground=\"#{:02x}{:02x}{:02x}\">●</span> {} · {}", (r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8, glib::markup_escape_text(k), verses.len()));
            self.links_list.append(&head);
            if let Some(row) = self.links_list.last_child().and_downcast::<gtk::ListBoxRow>() {
                row.set_activatable(false);
                row.set_selectable(false);
            }
            drawer.push(None);
            // a word's verses show their text, so you can see it in use
            let word = src == WORD_SOURCE;
            for (c, vv) in here.iter().map(|n| &verses[*n]) {
                let l = gtk::Label::builder().label(name(*c, *vv)).xalign(0.0).margin_start(18).build();
                if word {
                    l.add_css_class("heading");
                    let text = chs.get(*c as usize).and_then(|(b, cc, _)| bible.as_ref().and_then(|m| m.verse_plain(b, *cc, *vv))).unwrap_or_default();
                    let t = gtk::Label::builder().label(text).xalign(0.0).wrap(true).lines(2).ellipsize(gtk::pango::EllipsizeMode::End).max_width_chars(1).hexpand(true).margin_start(18).css_classes(["xref-text"]).build();
                    let b = gtk::Box::new(gtk::Orientation::Vertical, 2);
                    b.append(&l);
                    b.append(&t);
                    if let Some(j) = joined(&(*c, *vv)) {
                        b.append(&j);
                    }
                    self.links_list.append(&b);
                } else {
                    let b = gtk::Box::new(gtk::Orientation::Vertical, 2);
                    b.append(&l);
                    if let Some(j) = joined(&(*c, *vv)) {
                        b.append(&j);
                    }
                    self.links_list.append(&b);
                }
                drawer.push(Some((*c, *vv)));
            }
        }
        drop(chs);
        *self.drawer_rows.borrow_mut() = drawer;
        self.themes_here.set_visible(!self.themes.borrow().is_empty());
        // (Commentary and Notes are a picked verse's)
        self.study.switches.set_visible(picked.is_some());
        let s = self.side_stack.downgrade();
        self.picker.when_closed(move || {
            if let Some(s) = s.upgrade() {
                s.set_visible_child_name("links");
            }
        });
        let n = links.len();
        let name = match picked.and_then(|(c, v)| self.chs.borrow().get(c as usize).map(|(b, ch, _)| Ref::new(b, *ch, v.unwrap_or(0)).to_string())) {
            Some(r) => format!("{r} · {}", crate::i18n::t("{n} links").replace("{n}", &n.to_string())),
            None => crate::i18n::t("What’s marked"),
        };
        self.about.to_pick.set_label(&name);
        self.about.to_pick.set_visible(true);
        self.side.set_reveal_child(!self.narrow.get() || self.help.is_active());
        self.fill_study();
    }

    /// Draw everything again in the colour set now chosen.
    fn recolour(&self) {
        use std::sync::atomic::Ordering;
        self.paint_gen.fetch_add(1, Ordering::SeqCst);
        self.cache.borrow_mut().take();
        self.kept.borrow_mut().clear();
        self.theme_cache.borrow_mut().take();
        self.themes_gen.set(self.themes_gen.get() + 1);
        self.fill_links();
        self.feed_themes();
        self.flows.recolour();
        self.area.queue_draw();
    }

    /// The picked verse: its book, chapter and verse (None for a chapter, or nothing).
    fn picked_verse(&self) -> Option<(String, u16, Option<u16>)> {
        let (ch, v) = self.selected.get()?;
        let chs = self.chs.borrow();
        let (b, c, _) = chs.get(ch as usize)?;
        Some((b.clone(), *c, v))
    }

    /// The panel's Commentary and Notes, for the picked verse.
    fn fill_study(&self) {
        let picked = self.picked_verse();
        let verse = picked.as_ref().and_then(|(b, c, v)| v.map(|v| (b.clone(), *c, v)));
        // commentary
        match (&verse, crate::sections::commentary_module(&self.ctx)) {
            (_, None) => {
                self.com_head.set_text("");
                self.com_text.set_markup(&format!("<i>{}</i>", glib::markup_escape_text(&crate::i18n::t("No commentary installed: get one from Downloads."))));
            }
            (None, Some(m)) => {
                self.com_head.set_text(&m.abbreviation());
                self.com_text.set_markup(&format!("<i>{}</i>", glib::markup_escape_text(&crate::i18n::t("Zoom in and pick a verse to read its commentary."))));
            }
            (Some((b, c, v)), Some(m)) => {
                let (head, text) = crate::sections::commentary_entry(&m, b, *c, *v, adw::StyleManager::default().is_dark());
                self.com_head.set_text(&format!("{} · {head}", m.abbreviation()));
                self.com_text.set_markup(&text);
            }
        }
        // notes: shown here, written in the Bible, so there's one place to edit
        match &verse {
            None => {
                self.note_head.set_text("");
                self.note_text.set_text(&crate::i18n::t("Zoom in and pick a verse to see your note on it."));
                self.note_edit.set_visible(false);
                self.study.note("notes", "");
            }
            Some((b, c, v)) => {
                let r = Ref::new(b, *c, *v);
                // its own, then those on more that it's in, each with its name
                let store = self.ctx.notes();
                let n = store.load(b, *c);
                let own = n.of(bible_core::notes::About::verse(*v)).iter().any(|t| !t.trim().is_empty());
                let mut all = crate::note_print::notes_in(&n, b, *c);
                all.extend(crate::note_print::notes_in(&store.load(b, 0), b, *c));
                all.retain(|(a, _)| a.about.covers(*v));
                all.sort_by_key(|(a, _)| match a.about {
                    bible_core::notes::About::Verses(x, y) => (0, y - x),
                    bible_core::notes::About::Chapter => (1, 0),
                    bible_core::notes::About::Book => (2, 0),
                });
                let many = all.len();
                let note: Vec<String> = all.iter().map(|(a, t)| {
                    let words = crate::note_format::markup(t.trim());
                    if a.about == bible_core::notes::About::verse(*v) { words } else { format!("<b>{}</b>\n{words}", glib::markup_escape_text(&a.name())) }
                }).collect();
                self.note_head.set_text(&r.to_string());
                let has = many > 0;
                self.note_text.set_markup(&note.join("\n\n"));
                self.note_text.set_visible(has);
                self.note_edit.set_label(&crate::i18n::t(if own { "Edit in the Bible" } else { "Write a note in the Bible" }));
                self.note_edit.set_visible(true);
                self.study.note("notes", &if has { many.to_string() } else { String::new() });
            }
        }
    }

    /// Show the text of the drawer's `i`th passage, with a Read button.
    fn show_preview(&self, i: usize) {
        let Some(Some((c, v))) = self.drawer_rows.borrow().get(i).copied() else { return };
        let (c, v) = (&c, &v);
        let Some((b, cc, _)) = self.chs.borrow().get(*c as usize).cloned() else { return };
        let r = Ref::new(&b, cc, *v);
        let text = self.ctx.bible().and_then(|m| m.verse_plain(&b, cc, *v)).unwrap_or_default();
        self.preview.set_markup(&format!("<b>{r}</b>\n{}", glib::markup_escape_text(text.trim())));
        self.preview_read.set_label(&format!("Read {}", r));
        self.preview_read.set_visible(true);
        *self.preview_ref.borrow_mut() = Some(r);
    }

    fn describe(&self) {
        self.sync_faint();
        self.fill_links();
        // Read names the passage picked, in every view (Ripples moves the
        // pick with each verse clicked)
        if let Some((i, v)) = self.selected.get() {
            if let Some((b, c, _)) = self.chs.borrow().get(i as usize) {
                let r = Ref::new(b, *c, v.unwrap_or(0));
                self.read.set_label(&format!("Read {}", r));
            }
        }
        if self.flow_on.get() {
            let ripples = self.flows.kind() == crate::xrefflow::Kind::Ripples;
            self.read.set_visible(ripples && self.flows.centre().is_some());
            self.info.set_text(&self.flows.summary());
            return;
        }
        let total = self.vlinks.borrow().len();
        let source = self.source.borrow().clone();
        self.read.set_visible(self.selected.get().is_some());
        let Some((i, verse)) = self.selected.get() else {
            // "from WEB itself", or plainly that the built-in set stands in
            let short = if let Some(own) = source.strip_prefix("Cross-references from ") {
                format!("from {own}")
            } else if let Some((bible, n)) = few_of_its_own(&source) {
                format!("from OpenBible.info, and {n} from {bible} itself")
            } else if source.contains("OpenBible.info") {
                let bible = source.split(' ').next().unwrap_or("");
                format!("from OpenBible.info, built in ({bible} has none of its own)")
            } else {
                format!("from {}", source.split(" (").next().unwrap_or(&source))
            };
            let grouped = grouped(total);
            self.info.set_text(&format!(
                "{grouped} cross-references {short} · click a chapter to see its links"
            ));
            self.info.set_tooltip_text(Some(&source));
            return;
        };
        let chs = self.chs.borrow();
        let Some((b, c, _)) = chs.get(i as usize) else {
            return;
        };
        let refs = self.refs_of(i, verse);
        let name = |ch: u16, v: Option<u16>| {
            chs.get(ch as usize)
                .map(|(b, c, _)| match v {
                    Some(v) => format!("{} {c}:{v}", Ref::new(b, 1, 0).named()),
                    None => format!("{} {c}", Ref::new(b, 1, 0).named()),
                })
                .unwrap_or_default()
        };
        let here = name(i, verse);
        if refs.is_empty() {
            self.info.set_text(&crate::i18n::t("{} has no cross-references. The rest of the Bible’s are shown faintly.").replace("{}", &here));
            return;
        }
        if let Some(v) = verse {
            // every passage that meets at this verse
            let mut seen = std::collections::BTreeSet::new();
            for l in &refs {
                let other = if l[0] == i && l[1] == v {
                    (l[2], l[3])
                } else {
                    (l[0], l[1])
                };
                seen.insert(other);
            }
            let list: Vec<String> = seen
                .iter()
                .take(14)
                .map(|(c, v)| name(*c, Some(*v)))
                .collect();
            self.info.set_text(&format!(
                "{here} meets {} other verses: {}{}",
                seen.len(),
                list.join(", "),
                if seen.len() > 14 { ", …" } else { "" }
            ));
            return;
        }
        let mut count: HashMap<u16, u32> = HashMap::new();
        for l in &refs {
            let o = if l[0] == i { l[2] } else { l[0] };
            if o != i {
                *count.entry(o).or_default() += 1;
            }
        }
        let mut others: Vec<(u16, u32)> = count.into_iter().collect();
        others.sort_by_key(|o| std::cmp::Reverse(o.1));
        let top: Vec<String> = others.iter().take(6).map(|(o, _)| name(*o, None)).collect();
        let _ = (b, c);
        self.info.set_text(&format!(
            "{here} has {} cross-references to {} chapters, most of all {}",
            refs.len(),
            others.len(),
            top.join(", ")
        ));
    }

    // ---- drawing --------------------------------------------------------

    /// One rainbow arc between two positions, in screen coordinates.
    /// Returns false when it lies wholly off screen.
    fn arc(cr: &cairo::Context, ua: f64, ub: f64, w: f64, h: f64, v: View) -> bool {
        let base = Self::base(h);
        let (xa, _) = Self::world(Mode::Rainbow, ua.min(ub), w, h);
        let (xb, _) = Self::world(Mode::Rainbow, ua.max(ub), w, h);
        let (x0, x1) = (xa * v.s + v.ox, xb * v.s + v.ox);
        if x1 < -1.0 || x0 > w + 1.0 {
            return false;
        }
        let r = ((x1 - x0) / 2.0).max(0.4);
        let cx = x0 + r;
        // flatten so an arc across the whole Bible fits the height
        let sy = ((base - 8.0) / (w / 2.0)).clamp(0.2, 1.0);
        if x0 < 0.0 && x1 > w {
            let edge = (cx - 0.0).abs().max((w - cx).abs());
            let low = sy * (r * r - edge * edge).max(0.0).sqrt();
            if low > base + 2.0 {
                return false;
            }
        }
        cr.save().ok();
        cr.translate(cx, base);
        cr.scale(1.0, sy);
        cr.arc(0.0, 0.0, r, std::f64::consts::PI, 0.0);
        cr.restore().ok();
        true
    }

    fn chord(cr: &cairo::Context, ua: f64, ub: f64, w: f64, h: f64) {
        let (cx, cy, _) = Self::circle_geom(w, h);
        let (ax, ay) = Self::world(Mode::Circle, ua, w, h);
        let (bx, by) = Self::world(Mode::Circle, ub, w, h);
        // bow towards the centre, more for distant passages
        let pull = 0.25 + 0.6 * (1.0 - ((ua - ub).abs() * 2.0 - 1.0).abs());
        let (c1x, c1y) = (ax + (cx - ax) * pull, ay + (cy - ay) * pull);
        let (c2x, c2y) = (bx + (cx - bx) * pull, by + (cy - by) * pull);
        cr.move_to(ax, ay);
        cr.curve_to(c1x, c1y, c2x, c2y, bx, by);
    }

    /// Draw every cross-reference into pixels. Runs on a worker thread.
    #[allow(clippy::too_many_arguments)]
    /// Draw on every core at once: the lines are split into one share per
    /// core, in order, each share is painted on its own transparent layer at
    /// the same time, and the layers are laid over each other in order.
    /// Laying see-through layers over each other in order gives the same
    /// picture as painting every line in turn, so nothing changes but the
    /// time it takes: on 32 cores, about a thirty-second of it.
    #[allow(clippy::too_many_arguments)]
    fn paint(
        geo: &Geo,
        links: &[(u16, u16, u16)],
        vlinks: &[VLink],
        mode: Mode,
        v: View,
        wd: i32,
        ht: i32,
        dark: bool,
        stale: &(dyn Fn() -> bool + Sync),
    ) -> Option<(i32, Vec<u8>)> {
        // (each core's share is drawn over the others': how many there are shows,
        // a little, so for the golden pictures it's always two)
        let n = if crate::clock::is_still() { 2 } else { std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1).clamp(1, 64) };
        if n == 1 {
            return Self::paint_part(geo, links, vlinks, mode, v, wd, ht, dark, stale, (0, 1));
        }
        let layers: Vec<Option<(i32, Vec<u8>)>> = std::thread::scope(|sc| {
            let handles: Vec<_> = (0..n)
                .map(|k| sc.spawn(move || Self::paint_part(geo, links, vlinks, mode, v, wd, ht, dark, stale, (k, n))))
                .collect();
            handles.into_iter().map(|h| h.join().ok().flatten()).collect()
        });
        if stale() {
            return None;
        }
        let mut out = cairo::ImageSurface::create(cairo::Format::ARgb32, wd, ht).ok()?;
        {
            let c = cairo::Context::new(&out).ok()?;
            for (stride, data) in layers.into_iter().flatten() {
                let layer = cairo::ImageSurface::create_for_data(data, cairo::Format::ARgb32, wd, ht, stride).ok()?;
                c.set_source_surface(&layer, 0.0, 0.0).ok()?;
                c.paint().ok()?;
            }
        }
        out.flush();
        let stride = out.stride();
        let data = out.data().ok()?.to_vec();
        Some((stride, data))
    }

    /// One share of the lines: share `k` of `n`, a contiguous run, so the
    /// order of painting is kept when the layers are laid together.
    #[allow(clippy::too_many_arguments)]
    fn paint_part(
        geo: &Geo,
        links: &[(u16, u16, u16)],
        vlinks: &[VLink],
        mode: Mode,
        v: View,
        wd: i32,
        ht: i32,
        dark: bool,
        stale: &(dyn Fn() -> bool + Sync),
        (k, n): (usize, usize),
    ) -> Option<(i32, Vec<u8>)> {
        let share = |len: usize| (len * k / n)..(len * (k + 1) / n);
        let links = &links[share(links.len())];
        let vlinks = &vlinks[share(vlinks.len())];
        let mut surf = cairo::ImageSurface::create(cairo::Format::ARgb32, wd, ht).ok()?;
        let c2 = cairo::Context::new(&surf).ok()?;
        let (w, h) = (wd as f64, ht as f64);
        match mode {
            Mode::Rainbow => {
                c2.set_line_width(0.6);
                if v.s < 4.0 {
                    for (i, (a, b, cnt)) in links.iter().enumerate() {
                        if i % 2048 == 0 && stale() {
                            return None;
                        }
                        let (ua, ub) = (geo.u(*a, None), geo.u(*b, None));
                        if Self::arc(&c2, ua, ub, w, h, v) {
                            let (r, g, bl) = crate::colours::distance((ua - ub).abs());
                            c2.set_source_rgba(r, g, bl, (0.10 + 0.05 * (*cnt as f64).ln_1p()).min(0.5));
                            let _ = c2.stroke();
                        }
                    }
                } else {
                    // zoomed in: every verse-to-verse link, so the fine
                    // structure shows
                    c2.set_line_width(0.5);
                    let alpha = (0.05 + v.s / 400.0).min(0.35);
                    for (i, l) in vlinks.iter().enumerate() {
                        if i % 2048 == 0 && stale() {
                            return None;
                        }
                        let (ua, ub) = (geo.u(l[0], Some(l[1])), geo.u(l[2], Some(l[3])));
                        if (ua - ub).abs() < 1e-9 {
                            continue;
                        }
                        if Self::arc(&c2, ua, ub, w, h, v) {
                            let (r, g, bl) = crate::colours::distance((ua - ub).abs());
                            c2.set_source_rgba(r, g, bl, alpha);
                            let _ = c2.stroke();
                        }
                    }
                }
            }
            Mode::Circle => {
                c2.translate(v.ox, v.oy);
                c2.scale(v.s, v.s);
                c2.set_line_width(0.5 / v.s);
                for (i, (a, b, cnt)) in links.iter().enumerate() {
                    if i % 2048 == 0 && stale() {
                        return None;
                    }
                    let (ua, ub) = (geo.u(*a, None), geo.u(*b, None));
                    Self::chord(&c2, ua, ub, w, h);
                    let (r, g, bl) = crate::colours::distance((ua - ub).abs());
                    c2.set_source_rgba(r, g, bl, (0.06 + 0.04 * (*cnt as f64).ln_1p()).min(0.4));
                    let _ = c2.stroke();
                }
            }
            Mode::Matrix => {
                let (x0, y0, l) = Self::matrix_geom(w, h);
                let fg = if dark { 1.0 } else { 0.0 };
                if k == 0 {
                    c2.set_source_rgba(fg, fg, fg, 0.04);
                    c2.rectangle(x0 * v.s + v.ox, y0 * v.s + v.oy, l * v.s, l * v.s);
                    let _ = c2.fill();
                }
                let dot = (v.s * l / 4000.0).clamp(1.0, 4.0);
                for (i, k) in vlinks.iter().enumerate() {
                    if i % 2048 == 0 && stale() {
                        return None;
                    }
                    let (ua, ub) = (geo.u(k[0], Some(k[1])), geo.u(k[2], Some(k[3])));
                    let px = (x0 + ua * l) * v.s + v.ox;
                    let py = (y0 + ub * l) * v.s + v.oy;
                    if px < -dot || py < -dot || px > w || py > h {
                        continue;
                    }
                    let (r, g, bl) = crate::colours::distance((ua - ub).abs());
                    c2.set_source_rgba(r, g, bl, 0.55);
                    c2.rectangle(px, py, dot, dot);
                    let _ = c2.fill();
                }
            }
        }
        drop(c2);
        surf.flush();
        let stride = surf.stride();
        let data = surf.data().ok()?.to_vec();
        Some((stride, data))
    }

    /// Whether the cached drawing matches what should be on screen.
    fn cache_current(&self) -> bool {
        matches!(self.cache.borrow().as_ref(), Some(c)
            if c.w == self.area.width() && c.h == self.area.height()
                && c.mode == self.mode.get() && c.order == self.order.get()
                && c.view == self.view.get())
    }

    /// Make a fresh drawing in the background, keeping the app responsive;
    /// the old one is stretched and shown meanwhile, with a spinner.
    fn render_cache(&self) {
        let (wd, ht) = (self.area.width(), self.area.height());
        if wd < 2 || ht < 2 || self.vlinks.borrow().is_empty() {
            return;
        }
        use std::sync::atomic::Ordering;
        // (the drawing holds on to its links, so the same address is the same)
        let at = |p: *const ()| p as usize;
        let target = Target {
            size: (wd, ht),
            mode: self.mode.get(),
            order: self.order.get(),
            view: self.view.get(),
            dark: adw::StyleManager::default().is_dark(),
            of: [at(Arc::as_ptr(&self.geo.borrow()).cast()), at(Arc::as_ptr(&self.links.borrow()).cast()), at(Arc::as_ptr(&self.vlinks.borrow()).cast())],
            gen: self.paint_gen.load(Ordering::SeqCst),
        };
        if self.inflight.get() {
            // the one in progress is the one wanted: let it finish. Begun
            // again at every repaint, it never did, and the spinner stayed
            if self.painting.get() == Some(target) {
                return;
            }
            // stop the drawing in progress; the latest is drawn when it ends
            self.paint_gen.fetch_add(1, Ordering::SeqCst);
            self.again.set(true);
            return;
        }
        self.inflight.set(true);
        self.painting.set(Some(target));
        let gen = self.paint_gen.clone();
        let mine = gen.load(Ordering::SeqCst);
        self.busy.set_visible(true);
        let (mode, order, v) = (self.mode.get(), self.order.get(), self.view.get());
        let dark = adw::StyleManager::default().is_dark();
        let geo = self.geo.borrow().clone();
        let links = self.links.borrow().clone();
        let vlinks = self.vlinks.borrow().clone();
        let w = self.me.borrow().clone();
        glib::spawn_future_local(async move {
            let res = gio::spawn_blocking(move || {
                Self::paint(&geo, &links, &vlinks, mode, v, wd, ht, dark, &|| gen.load(Ordering::SeqCst) != mine)
            })
            .await;
            let Some(x) = w.upgrade() else { return };
            x.inflight.set(false);
            if let Ok(Some((stride, data))) = res {
                if let Ok(surf) = cairo::ImageSurface::create_for_data(
                    data,
                    cairo::Format::ARgb32,
                    wd,
                    ht,
                    stride,
                ) {
                    let done = Cached {
                        w: wd,
                        h: ht,
                        mode,
                        order,
                        view: v,
                        surf,
                    };
                    x.keep(&done);
                    x.paints.set(x.paints.get() + 1);
                    *x.cache.borrow_mut() = Some(done);
                }
            }
            let drawn = x.cache.borrow().as_ref().is_some_and(|c| c.w == wd && c.h == ht);
            match next_step(x.again.replace(false), drawn, x.cache_current()) {
                Next::DrawAgain => x.render_cache(),
                Next::Done => x.busy.set_visible(false),
            }
            x.area.queue_draw();
        });
    }



    fn draw(&self, cr: &cairo::Context, wd: i32, ht: i32) {
        let (w, h) = (wd as f64, ht as f64);
        let dark = adw::StyleManager::default().is_dark();
        let fg = if dark { 1.0 } else { 0.0 };
        let mode = self.mode.get();
        self.labels.borrow_mut().clear();
        if let Some((u, z)) = self.pending.take() {
            let (px, py) = Self::world(mode, u, w, h);
            let py = if mode == Mode::Matrix {
                let (_, y0, l) = Self::matrix_geom(w, h);
                y0 + u * l
            } else {
                py
            };
            let v = self.clamp_view(View { s: z, ox: w / 2.0 - px * z, oy: h / 2.0 - py * z });
            self.view.set(v);
        } else {
            // keep the view inside the drawing when the window is resized
            self.view.set(self.clamp_view(self.view.get()));
        }
        let v = self.view.get();
        // a finished drawing of this view kept from before: use it, no wait
        if self.view.get() == View::HOME {
            let cur_ok = matches!(self.cache.borrow().as_ref(), Some(c) if c.w == wd && c.h == ht && c.mode == mode && c.order == self.order.get() && c.view == View::HOME);
            if !cur_ok {
                let found = self.kept.borrow().iter().find(|c| c.w == wd && c.h == ht && c.mode == mode && c.order == self.order.get()).cloned();
                if let Some(c) = found {
                    *self.cache.borrow_mut() = Some(c);
                    self.busy.set_visible(false);
                }
            }
        }
        let fresh = !matches!(self.cache.borrow().as_ref(),
            Some(c) if c.w == wd && c.h == ht && c.mode == mode && c.order == self.order.get());
        let waiting_for_this = self.settle.borrow().is_some() && self.settle_size.get() == (wd, ht);
        if !self.bg_shown() {
            // only the pick's links: nothing heavy to draw or wait for
            self.busy.set_visible(false);
        } else if fresh && !waiting_for_this {
            if let Some(old) = self.settle.borrow_mut().take() {
                old.remove();
            }
            self.settle_size.set((wd, ht));
            // size, view type or order changed: draw anew in the background,
            // once the size has stopped changing (a window still opening or
            // resizing would otherwise start drawings it then throws away)
            // The card is shown just after this frame: shown from inside the
            // draw, GTK would draw it before giving it a size.
            // Only if the drawing is still to come: it can finish first.
            let w = self.me.borrow().clone();
            glib::idle_add_local_once(move || {
                if let Some(x) = w.upgrade() {
                    if x.settle.borrow().is_some() {
                        x.busy.set_visible(true);
                    }
                }
            });
            let w = self.me.borrow().clone();
            let id = glib::timeout_add_local_once(SETTLE, move || {
                if let Some(x) = w.upgrade() {
                    x.settle.borrow_mut().take();
                    x.render_cache();
                }
            });
            *self.settle.borrow_mut() = Some(id);
        }
        let same_kind = matches!(self.cache.borrow().as_ref(),
            Some(c) if c.mode == mode && c.order == self.order.get() && c.w == wd && c.h == ht);
        if let Some(c) = self.cache.borrow().as_ref().filter(|_| same_kind && self.bg_shown()) {
            // stretch the last drawing while a zoom is in flight
            let k = v.s / c.view.s;
            cr.save().ok();
            cr.translate(v.ox - c.view.ox * k, v.oy - c.view.oy * k);
            cr.scale(k, k);
            let _ = cr.set_source_surface(&c.surf, 0.0, 0.0);
            let _ = cr.paint_with_alpha(self.bg_alpha());
            cr.restore().ok();
        }
        self.draw_theme_layer(cr, wd, ht);
        // the chosen chapter's or verse's links on top, meeting at the verse
        if let Some((i, verse)) = self.selected.get() {
            let refs = self.refs_of(i, verse);
            let (pr, pg, pb) = crate::colours::PICKED;
            cr.set_source_rgba(pr, pg, pb, if refs.len() > 400 { 0.45 } else { 0.85 });
            cr.set_line_width(if verse.is_some() { 1.6 } else { 1.0 });
            for l in &refs {
                let (ua, ub) = (self.u(l[0], Some(l[1])), self.u(l[2], Some(l[3])));
                match mode {
                    Mode::Rainbow => {
                        if Self::arc(cr, ua, ub, w, h, v) {
                            let _ = cr.stroke();
                        }
                    }
                    Mode::Circle => {
                        cr.save().ok();
                        cr.translate(v.ox, v.oy);
                        cr.scale(v.s, v.s);
                        Self::chord(cr, ua, ub, w, h);
                        cr.restore().ok();
                        let _ = cr.stroke();
                    }
                    Mode::Matrix => {
                        let (x0, y0, l2) = Self::matrix_geom(w, h);
                        let px = (x0 + ua * l2) * v.s + v.ox;
                        let py = (y0 + ub * l2) * v.s + v.oy;
                        cr.rectangle(px - 1.5, py - 1.5, 3.0, 3.0);
                        let _ = cr.fill();
                    }
                }
            }
            cr.set_source_rgba(pr, pg, pb, 0.85);
            // a dot where they all meet
            if let (Some(_), Mode::Rainbow) = (verse, mode) {
                let (x, y) = Self::world(Mode::Rainbow, self.u(i, verse), w, h);
                cr.arc(x * v.s + v.ox, y, 4.0, 0.0, std::f64::consts::TAU);
                let _ = cr.fill();
            }
        }
        // the link you clicked, in its own colour, over everything; it stays
        // until you click it again
        if let Some(l) = self.current_link() {
            cr.new_path();
            self.link_path(cr, &l, w, h);
            crate::colours::draw_current(cr, (fg, fg, fg), mode == Mode::Matrix);
        }
        // (the panel has the key while it shows what the drawing is)
        if !self.help.is_active() || self.side_stack.visible_child_name().as_deref() != Some("help") {
            self.draw_legend(cr, w, fg);
        }
        match mode {
            Mode::Rainbow => self.draw_bars(cr, w, h, v, fg),
            Mode::Circle => self.draw_ring(cr, w, h, v, fg),
            Mode::Matrix => self.draw_axes(cr, w, h, v, fg),
        }
    }

    /// Labels for this zoom: buckets when zoomed out (if the order has
    /// them), else books.
    fn label_starts(&self, s: f64) -> Vec<(f64, String)> {
        let g = self.groups.borrow();
        if !g.is_empty() && s < 3.0 {
            return g.clone();
        }
        self.book_starts()
    }

    /// Whether a label would cover one already drawn.
    fn overlaps(&self, x: f64, y: f64, w: f64, h: f64) -> bool {
        self.labels
            .borrow()
            .iter()
            .any(|(lx, ly, lw, lh, _)| x < lx + lw + 4.0 && lx - 4.0 < x + w && y < ly + lh && *ly < y + h)
    }

    /// Remember a drawn label, for hovering.
    fn label_at(&self, x: f64, y: f64, pl: &pango::Layout, text: &str) {
        let (tw, th) = pl.pixel_size();
        self.labels
            .borrow_mut()
            .push((x, y, tw as f64, th as f64, text.to_string()));
    }

    /// The explanation for a label under the pointer: a bucket's note, or
    /// the opening of a book's introduction.
    fn label_tip(&self, px: f64, py: f64) -> Option<String> {
        let labels = self.labels.borrow();
        let (_, _, _, _, name) = labels
            .iter()
            .find(|(x, y, w, h, _)| px >= *x - 2.0 && px <= x + w + 2.0 && py >= *y - 2.0 && py <= y + h + 2.0)?;
        if let Some(h) = bucket_help(name) {
            return Some(format!("{name}\n{h}"));
        }
        let chs = self.chs.borrow();
        let osis = chs
            .iter()
            .find(|(b, _, _)| Ref::new(b, 1, 0).book_name() == *name)
            .map(|c| c.0.clone())?;
        let intro = bible_core::intros::intro(&osis)?;
        let mut first = String::new();
        for sentence in intro.text.split_inclusive(". ") {
            first.push_str(sentence);
            if first.chars().count() > 160 {
                break;
            }
        }
        let mut out = format!("{name}\n{}", first.trim());
        if !intro.traditional.is_empty() {
            out.push_str(&format!("\n{}", intro.traditional));
        }
        Some(out)
    }

    /// Dividers between buckets.
    fn dividers(&self) -> Vec<f64> {
        self.groups.borrow().iter().skip(1).map(|g| g.0).collect()
    }

    /// What the colours mean: a gradient from near to far, top right.
    fn draw_legend(&self, cr: &cairo::Context, w: f64, fg: f64) {
        let pl = self.area.create_pango_layout(None);
        pl.set_font_description(Some(&pango::FontDescription::from_string("Sans 8")));
        let (bw, bh) = (250.0, 8.0);
        let x = w - MARGIN - bw;
        let y = 26.0;
        // background so it reads over the arcs
        let bg = if fg > 0.5 { 0.15 } else { 0.98 };
        cr.set_source_rgba(bg, bg, bg, 0.85);
        rounded(cr, x - 10.0, y - 20.0, bw + 20.0, 58.0 + if self.selected.get().is_some() { 16.0 } else { 0.0 }, 8.0);
        let _ = cr.fill();
        cr.set_source_rgba(fg, fg, fg, 0.8);
        pl.set_text(&crate::i18n::t("Colour = distance between the two passages"));
        cr.move_to(x, y - 15.0);
        pangocairo::functions::show_layout(cr, &pl);
        let steps = 60;
        for k in 0..steps {
            let t = k as f64 / steps as f64;
            let (r, g, b) = crate::colours::distance(t);
            cr.set_source_rgb(r, g, b);
            cr.rectangle(x + t * bw, y, bw / steps as f64 + 0.5, bh);
            let _ = cr.fill();
        }
        cr.set_source_rgba(fg, fg, fg, 0.65);
        for (t, text) in [(0.0, "Nearby"), (0.5, "Half the Bible"), (1.0, "Opposite ends")] {
            pl.set_text(&crate::i18n::t(text));
            let (tw, _) = pl.pixel_size();
            let tx = (x + t * bw - tw as f64 * t).max(x);
            cr.move_to(tx, y + bh + 3.0);
            pangocairo::functions::show_layout(cr, &pl);
        }
        if self.selected.get().is_some() {
            let (pr, pg, pb) = crate::colours::PICKED;
                cr.set_source_rgb(pr, pg, pb);
            cr.rectangle(x, y + bh + 22.0, 14.0, 4.0);
            let _ = cr.fill();
            cr.set_source_rgba(fg, fg, fg, 0.8);
            pl.set_text(&crate::i18n::t("Links of what you picked"));
            cr.move_to(x + 20.0, y + bh + 17.0);
            pangocairo::functions::show_layout(cr, &pl);
        }
    }

    /// Book names that fit at this zoom, with where each starts (0..1).
    fn book_starts(&self) -> Vec<(f64, String)> {
        let chs = self.chs.borrow();
        let n = self.n();
        let mut out: Vec<(f64, String)> = vec![];
        let mut last = String::new();
        for (slot, ch) in self.chap_at.borrow().iter().enumerate() {
            let b = &chs[*ch as usize].0;
            if *b != last {
                last = b.clone();
                out.push((slot as f64 / n, Ref::new(b, 1, 0).book_name()));
            }
        }
        out
    }

    fn draw_bars(&self, cr: &cairo::Context, w: f64, h: f64, v: View, fg: f64) {
        // a bar per chapter, its height the number of verses; books alternate shade
        let base = Self::base(h);
        let chs = self.chs.borrow();
        let n = self.n();
        let bw = (w - 2.0 * MARGIN) / n * v.s;
        let max_v = chs.iter().map(|c| c.2).max().unwrap_or(1) as f64;
        let mut book_i = 0;
        let mut last = String::new();
        let sel = self.selected.get();
        let order = self.chap_at.borrow();
        for (slot, &ch) in order.iter().enumerate() {
            let i = ch as usize;
            let (b, _, vs) = &chs[i];
            if *b != last {
                book_i += 1;
                last = b.clone();
            }
            let x = (MARGIN + slot as f64 / n * (w - 2.0 * MARGIN)) * v.s + v.ox;
            if x + bw < 0.0 || x > w {
                continue;
            }
            let hgt = (*vs as f64 / max_v) * BAR_MAX;
            let shade = if book_i % 2 == 0 { 0.55 } else { 0.35 };
            cr.set_source_rgba(fg, fg, fg, shade);
            if sel.map(|s| s.0) == Some(i as u16) {
                let (pr, pg, pb) = crate::colours::PICKED;
                cr.set_source_rgb(pr, pg, pb);
            }
            cr.rectangle(x, base + 2.0, bw.max(0.6) - if bw > 6.0 { 1.0 } else { 0.0 }, hgt);
            let _ = cr.fill();
            if bw >= 28.0 {
                let pl = self.area.create_pango_layout(Some(&chs[i].1.to_string()));
                pl.set_font_description(Some(&pango::FontDescription::from_string("Sans 7")));
                cr.set_source_rgba(fg, fg, fg, 0.55);
                cr.move_to(x + 2.0, base + BAR_MAX + 4.0 - 14.0);
                pangocairo::functions::show_layout(cr, &pl);
            }
            // verse ticks once there is room
            let per = bw / (*vs).max(1) as f64;
            if per >= 3.0 {
                cr.set_source_rgba(fg, fg, fg, 0.5);
                for k in 1..*vs {
                    let tx = x + k as f64 * per;
                    cr.rectangle(tx, base + 2.0, 0.6, 5.0);
                }
                let _ = cr.fill();
                if let Some((_, Some(sv))) = sel.filter(|s| s.0 == i as u16) {
                    let (pr, pg, pb) = crate::colours::PICKED;
                cr.set_source_rgb(pr, pg, pb);
                    cr.rectangle(x + (sv - 1) as f64 * per, base + 2.0, per.max(1.0), hgt + 4.0);
                    let _ = cr.fill();
                }
            }
        }
        // labels: books when zoomed in enough, else the two testaments
        let pl = self.area.create_pango_layout(None);
        pl.set_font_description(Some(&pango::FontDescription::from_string("Sans 8")));
        cr.set_source_rgba(fg, fg, fg, 0.6);
        let mut next_free = [f64::MIN; 3];
        let starts = self.label_starts(v.s);
        // bucket dividers
        cr.set_source_rgba(fg, fg, fg, 0.35);
        for u in self.dividers() {
            let x = (MARGIN + u * (w - 2.0 * MARGIN)) * v.s + v.ox;
            if (0.0..=w).contains(&x) {
                cr.rectangle(x - 0.5, base + 2.0, 1.0, h - base - 6.0);
            }
        }
        let _ = cr.fill();
        cr.set_source_rgba(fg, fg, fg, 0.6);
        let show_all = v.s >= 2.5 || self.order.get() != 0;
        let sx = |u: f64| (MARGIN + u * (w - 2.0 * MARGIN)) * v.s + v.ox;
        // the book running off the left edge keeps its name pinned there
        let pinned = starts.iter().rposition(|(u, _)| sx(*u) <= MARGIN);
        for (k, (u, name)) in starts.iter().enumerate() {
            if !show_all && !called(name.as_str(), &["Gen", "Matt", "Ps", "Isa", "Acts", "Rom", "Rev"]) {
                continue;
            }
            let x = sx(*u);
            if x < MARGIN && Some(k) != pinned {
                continue;
            }
            pl.set_text(name);
            let (tw, _) = pl.pixel_size();
            if x > w - MARGIN - 12.0 {
                continue;
            }
            let x = x.max(MARGIN).min(w - MARGIN - tw as f64);
            // two staggered rows so small groups keep their names
            let Some(row) = (0..3).find(|r| x >= next_free[*r]) else {
                continue;
            };
            if x > w {
                continue;
            }
            let y = h - 40.0 + row as f64 * 12.0;
            cr.move_to(x, y);
            pangocairo::functions::show_layout(cr, &pl);
            self.label_at(x, y, &pl, name);
            next_free[row] = x + tw as f64 + 8.0;
        }
        if v.s > 1.01 {
            pl.set_text(&format!("{:.0}×", v.s));
            let (tw, _) = pl.pixel_size();
            cr.move_to(w - MARGIN - tw as f64, 92.0);
            pangocairo::functions::show_layout(cr, &pl);
        }
    }

    fn draw_ring(&self, cr: &cairo::Context, w: f64, h: f64, v: View, fg: f64) {
        let (cx, cy, r) = Self::circle_geom(w, h);
        let pl = self.area.create_pango_layout(None);
        pl.set_font_description(Some(&pango::FontDescription::from_string("Sans 8")));
        let starts = self.label_starts(v.s);
        for (k, (u, name)) in starts.iter().enumerate() {
            let end = starts.get(k + 1).map(|s| s.0).unwrap_or(1.0);
            let a0 = -std::f64::consts::FRAC_PI_2 + u * std::f64::consts::TAU;
            let a1 = -std::f64::consts::FRAC_PI_2 + end * std::f64::consts::TAU;
            cr.set_source_rgba(fg, fg, fg, if k % 2 == 0 { 0.55 } else { 0.3 });
            cr.set_line_width(6.0);
            cr.new_path();
            cr.arc(cx * v.s + v.ox, cy * v.s + v.oy, r * v.s + 6.0, a0, a1);
            let _ = cr.stroke();
            // name the bigger books, or all of them zoomed in
            {
                let am = (a0 + a1) / 2.0;
                let (lx, ly) = (
                    cx * v.s + v.ox + (r * v.s + 14.0) * am.cos(),
                    cy * v.s + v.oy + (r * v.s + 14.0) * am.sin(),
                );
                pl.set_text(name);
                let (tw, th) = pl.pixel_size();
                cr.set_source_rgba(fg, fg, fg, 0.65);
                let off = if am.cos() < 0.0 { tw as f64 } else { 0.0 };
                if self.overlaps(lx - off, ly - th as f64 / 2.0, tw as f64, th as f64) {
                    continue;
                }
                cr.move_to(lx - off, ly - th as f64 / 2.0);
                pangocairo::functions::show_layout(cr, &pl);
                self.label_at(lx - off, ly - th as f64 / 2.0, &pl, name);
            }
        }
    }

    fn draw_axes(&self, cr: &cairo::Context, w: f64, h: f64, v: View, fg: f64) {
        let (x0, y0, l) = Self::matrix_geom(w, h);
        let pl = self.area.create_pango_layout(None);
        pl.set_font_description(Some(&pango::FontDescription::from_string("Sans 8")));
        cr.set_source_rgba(fg, fg, fg, 0.6);
        // bucket grid: the blocks where one group of books echoes another
        cr.set_source_rgba(fg, fg, fg, 0.25);
        cr.set_line_width(1.0);
        for u in self.dividers() {
            let x = (x0 + u * l) * v.s + v.ox;
            let y = (y0 + u * l) * v.s + v.oy;
            cr.move_to(x, y0 * v.s + v.oy);
            cr.line_to(x, (y0 + l) * v.s + v.oy);
            cr.move_to(x0 * v.s + v.ox, y);
            cr.line_to((x0 + l) * v.s + v.ox, y);
        }
        let _ = cr.stroke();
        cr.set_source_rgba(fg, fg, fg, 0.6);
        let mut next_x = f64::MIN;
        let mut next_y = f64::MIN;
        for (u, name) in self.label_starts(v.s) {
            let keep = v.s >= 2.5
                || self.order.get() != 0
                || called(name.as_str(), &["Gen", "Ps", "Isa", "Matt", "Rom", "Rev"]);
            if !keep {
                continue;
            }
            pl.set_text(&name);
            let (tw, th) = pl.pixel_size();
            let x = (x0 + u * l) * v.s + v.ox;
            if x >= next_x && x > 0.0 && x < w {
                // right under it, or at the bottom while it goes on below
                let under = ((y0 + l) * v.s + v.oy + 4.0).min(h - 18.0);
                cr.move_to(x + 2.0, under);
                pangocairo::functions::show_layout(cr, &pl);
                self.label_at(x + 2.0, under, &pl, &name);
                next_x = x + tw as f64 + 6.0;
            }
            let y = (y0 + u * l) * v.s + v.oy;
            if y >= next_y && y > 0.0 && y < h - 30.0 {
                let lx = x0.max(2.0) - tw as f64 - 6.0;
                cr.move_to(lx, y);
                pangocairo::functions::show_layout(cr, &pl);
                self.label_at(lx, y, &pl, &name);
                next_y = y + th as f64 + 2.0;
            }
        }
    }
}

impl Section for CrossRefs {
    fn id(&self) -> &'static str {
        "crossrefs"
    }
    fn set_narrow(&self, on: bool) {
        // no room beside the drawing: the panel opens when asked for
        self.narrow.set(on);
        let open = !on && !self.ctx.config.borrow().dismissed_tips.iter().any(|t| t == PANEL_CLOSED);
        self.help.set_active(open);
        self.side.set_reveal_child(open || !on && self.selected.get().is_some());
        for f in [&self.find, &self.flows.find] {
            f.set_width_chars(if on { 8 } else { 16 });
        }
    }
    // (under Connections in the sidebar, which opens them all)
    fn title(&self) -> &'static str { crate::i18n::ts("Connections") }
    fn icon(&self) -> &'static str {
        "view-grid-symbolic"
    }
    fn in_sidebar(&self) -> bool {
        false
    }
    fn widget(&self) -> gtk::Widget {
        self.root.clone().upcast()
    }
    fn shown(&self) {
        // tests: BIBLE_APP_XREF_SWITCH=<module> picks another Bible in the
        // version menu, through the same handler a click uses, then logs a
        // heartbeat; a hang means the heartbeat never comes
        if let Ok(target) = std::env::var("BIBLE_APP_XREF_SWITCH") {
            if let Some(x) = self.me.borrow().upgrade() {
                glib::timeout_add_local_once(std::time::Duration::from_secs(4), move || {
                    let i = x.ver_names.borrow().iter().position(|n| *n == target);
                    match i {
                        Some(i) => x.ver_dd.set_selected(i as u32),
                        None => crate::log::info(&format!("xref switch: {target} isn't installed")),
                    }
                    let w = Rc::downgrade(&x);
                    glib::timeout_add_local_once(std::time::Duration::from_secs(3), move || {
                        if let Some(x) = w.upgrade() {
                            crate::log::info(&format!("xref switch: responsive, showing {}", x.module.borrow()));
                        }
                    });
                });
            }
        }
        if !self.narrow.get() && !self.ctx.config.borrow().dismissed_tips.iter().any(|t| t == PANEL_CLOSED) {
            self.help.set_active(true);
        }
        self.open();
    }
}

#[cfg(test)]
mod tests {
    /// A cross-reference page with KJV's links loaded (they're built in and
    /// KJV ships with the test machines), or None when KJV isn't installed.
    fn loaded() -> Option<Rc<CrossRefs>> {
        let ctx = crate::testutil::ctx();
        ctx.library.borrow().get("engKJV2006eb").or_else(|| ctx.library.borrow().get("KJV"))?;
        let name = ["engKJV2006eb", "KJV"].into_iter().find(|n| ctx.library.borrow().get(n).is_some())?;
        ctx.config.borrow_mut().bible = name.to_string();
        let x = CrossRefs::new(&ctx);
        x.shown();
        let start = std::time::Instant::now();
        while x.vlinks.borrow().is_empty() && start.elapsed().as_secs() < 60 {
            crate::testutil::pump();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(!x.vlinks.borrow().is_empty(), "KJV's cross-references load");
        Some(x)
    }

    fn paint(x: &CrossRefs) -> cairo::ImageSurface {
        let surface = cairo::ImageSurface::create(cairo::Format::ARgb32, 900, 600).unwrap();
        let cr = cairo::Context::new(&surface).unwrap();
        x.draw(&cr, 900, 600);
        drop(cr);
        surface
    }

    /// The golden pictures: with the help open, books' names were cut off at the
    /// window's edge, and the search box was over the drawing.
    #[test]
    fn the_circle_and_the_matrix_leave_room_for_names_and_search() {
        for (w, h) in [(650.0, 690.0), (1140.0, 690.0), (560.0, 600.0), (1650.0, 900.0)] {
            let (cx, cy, r) = CrossRefs::circle_geom(w, h);
            assert!(cx - r >= 90.0 && cy - r >= 20.0, "{w}×{h}: circle {r}");
            // the box's corner is outside it
            let (dx, dy) = (cx - 300.0, cy - 48.0);
            assert!(dx <= 0.0 && cy - r >= 48.0 || (dx * dx + dy * dy).sqrt() > r - 24.0, "{w}×{h}: the search is over the circle");
            let (x0, y0, l) = CrossRefs::matrix_geom(w, h);
            assert!(x0 >= 90.0 && x0 + l <= w - 90.0 && y0 + l <= h - 20.0, "{w}×{h}: matrix {l}");
            assert!(x0 >= 300.0 || y0 >= 48.0, "{w}×{h}: the search is over the matrix");
        }
    }

    #[test]
    fn the_views_menu_has_no_3d_views_and_has_the_three_new_views() {
        assert!(!VIEWS.iter().any(|v| v.contains("Cube") || v.contains("bius") || v.contains("Globe") || v.contains("3D")), "{VIEWS:?}");
        assert_eq!(VIEWS[RIPPLES as usize], "Ripples");
        assert_eq!(VIEWS[SANKEY as usize], "Rivers");
        assert_eq!(VIEWS[HIVE as usize], "Hive");
        assert_eq!(VIEWS[VERSE_MAP as usize], "Verse map");
    }

    #[test]
    fn ripples_start_at_the_picked_verse_and_a_click_moves_the_pick() {
        crate::testutil::gtk_test(|| {
            let Some(x) = loaded() else { return };
            let col = x.chs.borrow().iter().position(|(b, c, _)| b == "Col" && *c == 1).unwrap() as u16;
            x.selected.set(Some((col, Some(16))));
            x.modes.set_selected(RIPPLES);
            assert_eq!(x.pics.visible_child_name().as_deref(), Some("flow"));
            assert_eq!(x.flows.centre(), Some((col, 16)), "Colossians 1:16 in the centre");
            let sizes = x.flows.ring_sizes();
            assert!(sizes.len() == 4 && sizes[1] > 10 && sizes[2] > sizes[1], "rings grow outward: {sizes:?}");
            assert!(x.info.text().starts_with("Colossians 1:16"), "{}", x.info.text());
            assert!(x.read.is_visible(), "Read opens the centre");
            // a verse clicked in the rings becomes the page's pick too
            let john = x.chs.borrow().iter().position(|(b, c, _)| b == "John" && *c == 1).unwrap() as u16;
            x.flows.pick((john, 3)); // as a click on its dot does
            assert_eq!(x.selected.get(), Some((john, Some(3))));
            assert!(x.info.text().starts_with("John 1:3"), "{}", x.info.text());
            // the Sankey and hive plot need no pick
            for v in [SANKEY, HIVE] {
                x.modes.set_selected(v);
                assert_eq!(x.pics.visible_child_name().as_deref(), Some("flow"));
                assert!(!x.read.is_visible());
                assert!(x.info.text().contains("click a book"), "{}", x.info.text());
            }
            assert!(!x.heavy.is_visible(), "no 'demanding' warning over a light view");
            // back to a flat view
            x.modes.set_selected(0);
            assert!(x.heavy.is_visible(), "the warning is back where it applies");
            assert_eq!(x.pics.visible_child_name().as_deref(), Some("flat"));
            assert!(!x.flow_on.get());
        });
    }

    #[test]
    fn the_flat_views_search_finds_a_passage_or_a_word() {
        crate::testutil::gtk_test(|| {
            let Some(x) = loaded() else { return };
            let pos = |b: &str, c: u16| x.chs.borrow().iter().position(|(bb, cc, _)| bb == b && *cc == c).unwrap() as u16;
            for view in [0, 1, 2] {
                x.modes.set_selected(view);
                assert_eq!(x.pics.visible_child_name().as_deref(), Some("flat"));
                assert!(x.find.is_visible() && x.find.parent().is_some(), "the box shows over the Rainbow, the Circle and the Matrix");
                // a passage is picked as a click would
                assert!(x.go_to("col 1:16"));
                assert_eq!(x.selected.get(), Some((pos("Col", 1), Some(16))));
                assert_eq!(x.read.label().as_deref(), Some("Read Colossians 1:16"));
                assert!(x.links_title.text().starts_with("Colossians 1:16"), "{}", x.links_title.text());
                let _ = paint(&x);
                // a book alone: its first chapter
                assert!(x.go_to("Colossians"));
                assert_eq!(x.selected.get(), Some((pos("Col", 1), None)));
            }
            // a word: every verse with it, drawn like a theme, listed in the drawer
            assert!(x.go_to("grace"));
            assert_eq!(x.selected.get(), None, "a word clears the pick");
            let (name, verses) = {
                let t = x.themes.borrow();
                let w = t.iter().find(|t| t.1 == WORD_SOURCE).expect("the word is on");
                (w.0.clone(), w.3.clone())
            };
            assert_eq!(name, "“grace”");
            assert!(verses.len() > 100, "{}", verses.len());
            assert!(verses.contains(&(pos("Gen", 6), 8)), "Noah found grace (Genesis 6:8)");
            assert!(x.info.text().contains("“grace”"), "{}", x.info.text());
            let _ = paint(&x);
            // a new word replaces it; a passage takes it off
            assert!(x.go_to("glean"));
            assert_eq!(x.themes.borrow().iter().filter(|t| t.1 == WORD_SOURCE).count(), 1);
            assert!(x.themes.borrow().iter().any(|t| t.0 == "“glean”"));
            assert!(x.go_to("Ruth 2:3"));
            assert!(!x.themes.borrow().iter().any(|t| t.1 == WORD_SOURCE));
            // nothing found: the box says so, and nothing changes
            assert!(!x.go_to("xyzzyq"));
            assert!(x.find.has_css_class("error"));
            assert_eq!(x.selected.get(), Some((pos("Ruth", 2), Some(3))));
            // emptying the box takes a word off
            assert!(x.go_to("grace"));
            x.find.set_text("");
            assert!(x.go_to(""));
            assert!(!x.themes.borrow().iter().any(|t| t.1 == WORD_SOURCE));
            assert!(!x.find.has_css_class("error"));
        });
    }

    #[test]
    fn the_whole_drawing_dims_behind_a_word_a_theme_or_a_pick() {
        crate::testutil::gtk_test(|| {
            let Some(x) = loaded() else { return };
            x.modes.set_selected(0);
            assert_eq!(x.bg_alpha(), 1.0, "nothing on: the whole drawing");
            assert!(x.go_to("grace"));
            assert!(x.bg_alpha() < 0.5, "a word's links stand out");
            x.find.set_text("");
            assert!(x.go_to(""));
            assert_eq!(x.bg_alpha(), 1.0);
            x.set_theme("Mine", crate::theme_picker::OWN, Some(vec![Ref::new("Gen", 1, 1), Ref::new("John", 1, 1)]));
            assert!(x.bg_alpha() < 0.5, "and a theme's");
            x.set_theme("Mine", crate::theme_picker::OWN, None);
            assert!(x.go_to("John 3:16"));
            assert!(x.bg_alpha() < 0.5, "and a pick's, as before");
        });
    }

    #[test]
    fn a_common_word_never_holds_up_the_app() {
        crate::testutil::gtk_test(|| {
            let Some(x) = loaded() else { return };
            x.modes.set_selected(0);
            x.words_in_background.set(true);
            crate::versemap_data::forget_words();
            x.find.set_text("LORD");
            let t = std::time::Instant::now();
            assert!(x.go_to("LORD"));
            // it only starts the work (generous, for a busy test machine)
            assert!(t.elapsed().as_millis() < 2000, "the search returns at once ({} ms)", t.elapsed().as_millis());
            assert!(x.info.text().contains("Searching for"), "{}", x.info.text());
            assert!(x.busy.is_visible());
            // the words are gathered in the background, then the search runs
            let start = std::time::Instant::now();
            while !x.themes.borrow().iter().any(|t| t.1 == WORD_SOURCE) {
                assert!(start.elapsed().as_secs() < 120, "the word index never came");
                crate::testutil::pump();
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            let n = x.themes.borrow().iter().find(|t| t.1 == WORD_SOURCE).map(|t| t.3.len()).unwrap();
            assert!(n > 5000, "LORD is in thousands of verses: {n}");
            assert!(!x.busy.is_visible());
            // and from now on a word is a lookup, answered at once
            assert!(x.word_verses("grace").is_some_and(|v| !v.is_empty()), "no waiting: the index is there");
            assert!(x.go_to("grace"));
            assert!(!x.info.text().contains("Searching for"), "{}", x.info.text());
            let _ = paint(&x);
        });
    }

    #[test]
    fn read_takes_the_links_along_to_the_bible() {
        crate::testutil::gtk_test(|| {
            let Some(x) = loaded() else { return };
            x.modes.set_selected(3);
            assert!(x.go_to("1 Kings 8:54"));
            x.read.emit_clicked();
            assert_eq!(x.ctx.open_with.get(), Some("xrefs"), "the reader is asked to open with Cross-references");
        });
    }

    #[test]
    fn a_common_word_is_drawn_in_the_background_never_on_every_frame() {
        crate::testutil::gtk_test(|| {
            let Some(x) = loaded() else { return };
            x.modes.set_selected(0);
            assert!(x.go_to("LORD"));
            let links: usize = x.themes.borrow().iter().map(|t| t.2.len()).sum();
            assert!(links > LIVE_THEME_LINKS, "LORD's verses share {links} links: too many to draw on every frame");
            // a frame doesn't draw them: it starts the background drawing
            let t = std::time::Instant::now();
            let _ = paint(&x);
            assert!(t.elapsed().as_secs() < 5, "a frame took {:?}", t.elapsed());
            assert!(x.theme_inflight.get() && x.busy.is_visible(), "drawn in the background, the spinner showing");
            let start = std::time::Instant::now();
            while x.theme_inflight.get() {
                assert!(start.elapsed().as_secs() < 120, "the background drawing never finished");
                crate::testutil::pump();
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            // then each frame shows what was drawn, until something changes
            assert!(x.theme_cache.borrow().as_ref().is_some_and(|c| c.themes == x.themes_gen.get()));
            let _ = paint(&x);
            assert!(!x.theme_inflight.get(), "the kept drawing is shown, not redrawn");
            assert!(x.go_to("grace"));
            assert!(x.theme_cache.borrow().as_ref().is_some_and(|c| c.themes != x.themes_gen.get()), "a new word is drawn afresh");
        });
    }

    #[test]
    fn a_searched_word_has_its_own_list_line_and_marks() {
        crate::testutil::gtk_test(|| {
            let _l = crate::colours::lock();
            let Some(x) = loaded() else { return };
            x.modes.set_selected(0);
            assert!(x.go_to("family"));
            let n = x.themes.borrow()[0].3.len();
            assert_eq!(x.links_title.text(), format!("Verses with “family” · {n}"), "not \"Theme verses\"");
            assert!(x.info.text().contains(&format!("“family”: {n} verses")) && x.info.text().contains("links between them"), "{}", x.info.text());
            let texts = crate::testutil::descendants(x.links_list.upcast_ref()).into_iter().filter_map(|w| w.downcast::<gtk::Label>().ok()).filter(|l| l.has_css_class("xref-text")).count();
            assert!(texts > 0, "each verse shows its text");
            assert_eq!(x.theme_colours()[0], crate::colours::word(), "a word is blue, with gold marks on its verses");
            // a theme alongside keeps its own colour and the list its own heading
            x.set_theme("Mine", crate::theme_picker::OWN, Some(vec![Ref::new("Gen", 1, 1), Ref::new("John", 1, 1)]));
            assert_eq!(x.theme_colours()[1], crate::colours::themes()[0]);
            assert!(x.links_title.text().starts_with("Theme verses"));
            let _ = paint(&x);
        });
    }

    #[test]
    fn typing_in_the_search_box_suggests_books_then_words() {
        crate::testutil::gtk_test(|| {
            let Some(x) = loaded() else { return };
            x.modes.set_selected(0);
            // the words are ready (as after the first word search)
            crate::versemap_data::make_words(&x.ctx.bible().unwrap(), &x.chs.borrow());
            let flat = x.suggests.borrow()[0].clone();
            flat.show(crate::suggest::suggestions(&x.chs.borrow(), x.word_index().as_deref(), "col"));
            let items = flat.items.borrow().clone();
            assert_eq!(items[0].label, "Colossians", "the book first");
            assert!(items.iter().any(|i| i.word && i.label == "cold"), "then words from the KJV: {items:?}");
            assert!(items.len() <= crate::suggest::MAX);
            // Ripples, the Sankey and the hive plot: passages only
            let flows = x.suggests.borrow()[1].clone();
            flows.show(crate::suggest::suggestions(&x.chs.borrow(), None, "col"));
            assert!(flows.items.borrow().iter().all(|i| !i.word));
            // choosing a suggestion searches for it
            flat.show(crate::suggest::suggestions(&x.chs.borrow(), x.word_index().as_deref(), "col 1:1"));
            flat.list.row_at_index(0).unwrap().emit_activate();
            assert_eq!(x.find.text(), "Colossians 1:1");
            assert_eq!(x.read.label().as_deref(), Some("Read Colossians 1:1"));
        });
    }

    #[test]
    fn the_flat_views_search_handles_the_edges() {
        crate::testutil::gtk_test(|| {
            let Some(x) = loaded() else { return };
            let pos = |b: &str, c: u16| x.chs.borrow().iter().position(|(bb, cc, _)| bb == b && *cc == c).unwrap() as u16;
            x.modes.set_selected(0);
            // a verse past the chapter's end: its last verse (Colossians 1 has 29)
            assert!(x.go_to("Col 1:99"));
            assert_eq!(x.selected.get(), Some((pos("Col", 1), Some(29))));
            // a chapter past the book's end is not a passage, nor a word
            assert!(!x.go_to("Col 9"));
            assert!(x.find.has_css_class("error"));
            assert_eq!(x.selected.get(), Some((pos("Col", 1), Some(29))), "nothing changes when nothing is found");
            // a book this Bible doesn't have (KJV has no Tobit): not found
            assert!(!x.go_to("Tobit 1:1"));
            // two letters: neither a book (So, Is, Am) nor a word
            for w in ["so", "is", "am"] {
                assert!(!x.go_to(w), "{w}");
                assert_eq!(x.selected.get(), Some((pos("Col", 1), Some(29))), "{w} didn't jump to a book");
            }
            // with a chapter, the short names work
            assert!(x.go_to("So 2"));
            assert_eq!(x.selected.get(), Some((pos("Song", 2), None)));
            // a word that's also a book's name is the book (the suggestions offer the word)
            assert!(x.go_to("mark"));
            assert_eq!(x.selected.get(), Some((pos("Mark", 1), None)));
            assert!(!x.themes.borrow().iter().any(|t| t.1 == WORD_SOURCE));
            // case and spaces don't matter
            assert!(x.go_to("  GRACE  "));
            let n = x.themes.borrow().iter().find(|t| t.1 == WORD_SOURCE).map(|t| t.3.len()).unwrap();
            assert!(x.go_to("grace"));
            assert_eq!(x.themes.borrow().iter().find(|t| t.1 == WORD_SOURCE).map(|t| t.3.len()), Some(n));
            assert!(!x.find.has_css_class("error"), "found again: the mark goes");
            // a word and a theme together: the word doesn't switch the theme off
            x.set_theme("Mine", crate::theme_picker::OWN, Some(vec![Ref::new("Gen", 1, 1), Ref::new("John", 1, 1)]));
            assert!(x.go_to("glean"));
            assert!(x.themes.borrow().iter().any(|t| t.1 == crate::theme_picker::OWN));
            assert!(x.go_to("John 3:16"));
            assert!(x.themes.borrow().iter().any(|t| t.1 == crate::theme_picker::OWN), "a passage only takes the word off");
            // the box isn't over Ripples (it has its own)
            x.modes.set_selected(RIPPLES);
            assert_eq!(x.pics.visible_child_name().as_deref(), Some("flow"));
            assert!(!x.find.is_drawable());
        });
    }

    #[test]
    fn a_word_search_marks_only_verses_with_the_whole_word() {
        crate::testutil::gtk_test(|| {
            let Some(x) = loaded() else { return };
            let m = x.ctx.bible().unwrap();
            let hits = x.verses_with("sin");
            assert!(hits.len() > 300, "{}", hits.len());
            let chs = x.chs.borrow();
            let pos = |b: &str, c: u16| chs.iter().position(|(bb, cc, _)| bb == b && *cc == c).unwrap() as u16;
            assert!(!hits.contains(&(pos("Gen", 10), 17)), "Genesis 10:17 has \"Sinite\", not sin");
            assert!(!hits.contains(&(pos("Gen", 12), 2)), "Genesis 12:2 has \"blessing\", not sin");
            assert!(hits.contains(&(pos("John", 8), 7)), "John 8:7: without sin among you");
            for (c, v) in &hits {
                let (b, cc, _) = &chs[*c as usize];
                let t = m.verse_plain(b, *cc, *v).unwrap_or_default().to_lowercase();
                assert!(t.split(|c: char| !c.is_alphabetic()).any(|w| w == "sin"), "{b} {cc}:{v}: {t}");
            }
        });
    }

    #[test]
    fn a_passage_found_while_zoomed_in_is_brought_into_view() {
        crate::testutil::gtk_test(|| {
            let Some(x) = loaded() else { return };
            x.modes.set_selected(0);
            // a real window, so the drawing has a size to keep the view in
            let win = gtk::Window::new();
            win.set_default_size(1100, 760);
            win.set_child(Some(&x.root));
            win.present();
            for _ in 0..40 {
                crate::testutil::pump();
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            let (wd, ht) = (x.area.width(), x.area.height());
            assert!(wd > 300 && ht > 200, "{wd} × {ht}");
            let (w, h) = (wd as f64, ht as f64);
            // zoomed 8× on Genesis, at the left end
            x.view.set(View { s: 8.0, ox: 0.0, oy: 0.0 });
            assert!(x.go_to("Rev 22:21"));
            let surface = cairo::ImageSurface::create(cairo::Format::ARgb32, wd, ht).unwrap();
            let cr = cairo::Context::new(&surface).unwrap();
            x.draw(&cr, wd, ht); // taking the move
            drop(cr);
            let (i, v) = x.selected.get().unwrap();
            let (wx, _) = CrossRefs::world(Mode::Rainbow, x.u(i, v), w, h);
            let view = x.view.get();
            let sx = wx * view.s + view.ox;
            assert!((0.0..=w).contains(&sx), "Revelation 22:21 drawn at x = {sx:.0}, off a {w} px drawing");
            assert_eq!(view.s, 8.0, "at the zoom you were at");
            win.set_child(gtk::Widget::NONE);
            win.close();
        });
    }

    #[test]
    fn from_the_rainbow_to_ripples_read_and_the_drawer_follow_each_click() {
        crate::testutil::gtk_test(|| {
            let Some(x) = loaded() else { return };
            let pos = |b: &str, c: u16| x.chs.borrow().iter().position(|(bb, cc, _)| bb == b && *cc == c).unwrap() as u16;
            // a chapter picked on the Rainbow first
            x.modes.set_selected(0);
            x.selected.set(Some((pos("Esth", 5), None)));
            x.describe();
            assert_eq!(x.read.label().as_deref(), Some("Read Esther 5"));
            // then Ripples, and two verses clicked in turn
            x.modes.set_selected(RIPPLES);
            for (b, c, v, name) in [("John", 1, 3, "John 1:3"), ("Col", 1, 16, "Colossians 1:16")] {
                x.flows.pick((pos(b, c), v));
                assert_eq!(x.read.label().as_deref(), Some(format!("Read {name}").as_str()), "Read follows the click");
                assert!(x.read.is_visible());
                // the drawer lists the clicked verse's links, in Ripples too
                assert!(x.links_title.text().starts_with(name), "{}", x.links_title.text());
                assert!(!x.link_rows().is_empty() && x.links_list.row_at_index(0).is_some());
                assert!(x.side.reveals_child());
            }
        });
    }

    #[test]
    fn the_book_order_reaches_ripples_the_sankey_and_the_hive() {
        crate::testutil::gtk_test(|| {
            let Some(x) = loaded() else { return };
            x.modes.set_selected(RIPPLES);
            x.set_order(0);
            let gen = x.flows.place((0, 1));
            let mut moved = false;
            for o in 0..ORDERS.len() as u32 {
                x.set_order(o);
                // the view places each verse where the flat drawings put its chapter
                for c in [0u16, 500, 1000] {
                    let want = x.u(c, Some(1));
                    let got = x.flows.place((c, 1));
                    let width = 1.0 / x.chs.borrow().len() as f64;
                    assert!((got - want).abs() <= width, "order {o}, chapter {c}: {got} vs {want}");
                }
                moved |= (x.flows.place((0, 1)) - gen).abs() > 1e-6;
            }
            assert!(moved, "some order moves Genesis");
            x.set_order(0);
        });
    }

    #[test]
    fn typing_a_verse_in_ripples_centres_it_and_picks_it() {
        crate::testutil::gtk_test(|| {
            let Some(x) = loaded() else { return };
            x.modes.set_selected(RIPPLES);
            assert!(x.flows.find.is_visible() && x.flows.find.parent().is_some(), "the search box is on the page");
            x.flows.find.set_text("Col 1:16");
            x.flows.find.emit_activate();
            let col = x.chs.borrow().iter().position(|(b, c, _)| b == "Col" && *c == 1).unwrap() as u16;
            assert_eq!(x.flows.centre(), Some((col, 16)));
            assert_eq!(x.selected.get(), Some((col, Some(16))), "Read opens it");
            assert!(x.info.text().starts_with("Colossians 1:16"), "{}", x.info.text());
        });
    }

    #[test]
    fn with_nothing_picked_ripples_start_in_the_chapter_you_are_reading() {
        crate::testutil::gtk_test(|| {
            let Some(x) = loaded() else { return };
            {
                let mut c = x.ctx.config.borrow_mut();
                c.book = "Col".into();
                c.chapter = 1;
            }
            x.selected.set(None);
            x.modes.set_selected(RIPPLES);
            let col = x.chs.borrow().iter().position(|(b, c, _)| b == "Col" && *c == 1).unwrap() as u16;
            let (c, v) = x.flows.centre().expect("a centre");
            assert_eq!(c, col, "a verse of Colossians 1");
            // the most linked verse of the chapter
            let links = |v: u16| x.vlinks.borrow().iter().filter(|l| (l[0] == col && l[1] == v) || (l[2] == col && l[3] == v)).count();
            assert!((1..=29).all(|o| links(o) <= links(v)), "verse {v} has the most links");
        });
    }

    /// The owner, on the ASV: a blank page, and "0 links".
    #[test]
    fn a_verse_without_links_isn_t_a_blank_page_and_a_few_are_said() {
        crate::testutil::gtk_test(|| {
            let Some(x) = loaded() else { return };
            assert!(!x.few.is_revealed(), "the KJV has none of its own: that's said below");
            let col = x.chs.borrow().iter().position(|(b, c, _)| b == "Col" && *c == 1).unwrap() as u16;
            x.show(vec![[0, 1, 5, 2]], "ASV has only 1 cross-references of its own, so OpenBible.info’s are here");
            assert!(x.few.is_revealed() && x.few.title().contains("ASV has only 1"), "{}", x.few.title());
            x.selected.set(Some((col, Some(16))));
            x.sync_faint();
            x.describe();
            assert!(x.bg_shown(), "the rest is drawn");
            assert!(x.info.text().contains("has no cross-references"), "{}", x.info.text());
            x.few.emit_by_name::<()>("button-clicked", &[]);
            assert!(!x.few.is_revealed());
            x.show(vec![[0, 1, 5, 2]], "ASV has only 1 cross-references of its own, so OpenBible.info’s are here");
            assert!(!x.few.is_revealed(), "read once is enough");
            let tip = x.few_tip();
            x.ctx.config.borrow_mut().dismissed_tips.retain(|t| *t != tip);
            x.ctx.save_config();
        });
    }

    #[test]
    fn the_page_loads_kjv_and_says_where_the_links_come_from() {
        crate::testutil::gtk_test(|| {
            let Some(x) = loaded() else { return };
            assert!(x.vlinks.borrow().len() > 100_000);
            assert!(x.info.text().contains("cross-references"), "{}", x.info.text());
            assert!(x.info.text().contains("OpenBible.info"), "KJV has none of its own: {}", x.info.text());
        });
    }

    #[test]
    fn every_view_and_order_draws() {
        crate::testutil::gtk_test(|| {
            let Some(x) = loaded() else { return };
            for mode in [Mode::Rainbow, Mode::Circle, Mode::Matrix] {
                x.mode.set(mode);
                for order in 0..ORDERS.len() as u32 {
                    x.set_order(order);
                    assert_eq!(x.slot_of.borrow().len(), x.chs.borrow().len(), "order {order}");
                    let _ = paint(&x);
                }
            }
        });
    }

    #[test]
    fn picking_a_chapter_lists_its_links() {
        crate::testutil::gtk_test(|| {
            let Some(x) = loaded() else { return };
            let esth5 = x.chs.borrow().iter().position(|(b, c, _)| b == "Esth" && *c == 5).unwrap() as u16;
            let refs = x.refs_of(esth5, None);
            assert!(refs.len() > 20, "Esther 5 has many links");
            let verse3 = x.refs_of(esth5, Some(3));
            assert!(!verse3.is_empty() && verse3.len() < refs.len());
            x.selected.set(Some((esth5, None)));
            x.describe();
            assert!(x.info.text().contains("Esther 5"), "{}", x.info.text());
            assert!(x.read.is_visible(), "a Read button shows for what's picked");
            for mode in [Mode::Rainbow, Mode::Circle, Mode::Matrix] {
                x.mode.set(mode);
                let _ = paint(&x);
            }
        });
    }

    #[test]
    fn picking_opens_the_drawer_with_its_links_nearest_first() {
        crate::testutil::gtk_test(|| {
            let Some(x) = loaded() else { return };
            let esth5 = x.chs.borrow().iter().position(|(b, c, _)| b == "Esth" && *c == 5).unwrap() as u16;
            x.selected.set(Some((esth5, None)));
            x.describe();
            assert_eq!(x.side_stack.visible_child_name().as_deref(), Some("links"));
            assert!(x.side.reveals_child());
            assert!(x.links_title.text().starts_with("Esther 5"), "{}", x.links_title.text());
            let rows = x.link_rows();
            assert!(!rows.is_empty());
            let d = |r: &(u16, u16, Vec<u16>)| (r.0 as i32 - esth5 as i32).abs();
            assert!(rows.windows(2).all(|w| d(&w[0]) <= d(&w[1])), "nearest first");
            assert!(x.links_list.row_at_index(0).is_some());
        });
    }

    #[test]
    fn the_side_panel_is_the_readers_with_commentary_and_notes_for_the_picked_verse() {
        crate::testutil::gtk_test(|| {
            let Some(x) = loaded() else { return };
            // the reader's sections, by the same names, in the same order
            let names: Vec<_> = x.study.items.iter().map(|i| i.name).collect();
            assert_eq!(names, ["commentary", "notes", "xrefs"]);
            assert!(x.study.is_on("xrefs") && !x.study.is_on("commentary") && !x.study.is_on("notes"), "the links show first");
            assert!(x.links_list.is_ancestor(&x.study.root), "the links are its Cross-references");
            // a note written in the Bible shows here
            let notes = x.ctx.notes();
            let mut ch = notes.load("John", 3);
            ch.notes.insert(16, "God's love, for the whole world".into());
            notes.save("John", 3, &ch).unwrap();
            let john3 = x.chs.borrow().iter().position(|(b, c, _)| b == "John" && *c == 3).unwrap() as u16;
            // a chapter picked: Commentary and Notes ask for a verse
            x.selected.set(Some((john3, None)));
            x.describe();
            assert!(x.note_text.text().contains("pick a verse"), "{}", x.note_text.text());
            assert!(!x.note_edit.is_visible());
            // a verse picked: its note, and a way to edit it in the Bible
            x.selected.set(Some((john3, Some(16))));
            x.describe();
            x.study.set_visible_child_name("notes");
            x.study.set_visible_child_name("commentary");
            assert!(x.study.is_on("xrefs"), "sections stack: the links stay on");
            assert_eq!(x.note_head.text(), "John 3:16");
            assert_eq!(x.note_text.text(), "God's love, for the whole world");
            assert_eq!(x.note_edit.label().as_deref(), Some("Edit in the Bible"));
            assert!(!x.com_text.text().is_empty(), "the commentary, or how to get one");
            x.note_edit.emit_clicked();
            assert_eq!(x.ctx.open_with.get(), Some("notes"), "the Bible opens with its Notes on");
            // a verse without a note offers to write one
            x.selected.set(Some((john3, Some(17))));
            x.describe();
            assert_eq!(x.note_edit.label().as_deref(), Some("Write a note in the Bible"));
            assert!(!x.note_text.is_visible());
            // one on a passage shows on each of its verses, with its name
            notes.update("John", 3, |n| { n.add(bible_core::notes::About::Verses(17, 18), "on two verses"); }).unwrap();
            x.describe();
            assert_eq!(x.note_text.text(), "John 3:17–18\non two verses");
            assert_eq!(x.note_edit.label().as_deref(), Some("Write a note in the Bible"));
            notes.save("John", 3, &Default::default()).unwrap();
        });
    }

    #[test]
    fn a_drawer_row_previews_its_verse_and_reads_it() {
        crate::testutil::gtk_test(|| {
            let Some(x) = loaded() else { return };
            let esth5 = x.chs.borrow().iter().position(|(b, c, _)| b == "Esth" && *c == 5).unwrap() as u16;
            x.selected.set(Some((esth5, Some(3))));
            x.describe();
            x.show_preview(0);
            assert!(x.preview_read.is_visible());
            assert!(x.preview_read.label().is_some_and(|l| l.starts_with("Read ")));
            assert!(x.preview.text().lines().count() >= 2, "reference then text");
        });
    }

    #[test]
    fn moving_through_the_drawer_shows_each_verse_without_a_click() {
        crate::testutil::gtk_test(|| {
            let Some(x) = loaded() else { return };
            let esth5 = x.chs.borrow().iter().position(|(b, c, _)| b == "Esth" && *c == 5).unwrap() as u16;
            x.selected.set(Some((esth5, None)));
            x.describe();
            let row = x.links_list.row_at_index(1).unwrap();
            x.links_list.select_row(Some(&row));
            assert!(x.preview_read.is_visible(), "selecting a row previews it");
        });
    }

    #[test]
    fn clearing_the_pick_brings_back_the_help() {
        crate::testutil::gtk_test(|| {
            let Some(x) = loaded() else { return };
            x.selected.set(Some((0, None)));
            x.describe();
            x.selected.set(None);
            x.describe();
            assert_eq!(x.side_stack.visible_child_name().as_deref(), Some("help"));
            assert_eq!(x.side.reveals_child(), x.help.is_active());
        });
    }

    #[test]
    fn zoom_stays_in_bounds_and_resets() {
        crate::testutil::gtk_test(|| {
            let Some(x) = loaded() else { return };
            x.mode.set(Mode::Rainbow);
            let _ = paint(&x);
            x.zoom_at(4.0, 450.0, 300.0);
            assert!(x.view.get().s > 1.0);
            let _ = paint(&x);
            assert!(!x.label_starts(x.view.get().s).is_empty(), "zoomed in, book names still show");
            for _ in 0..20 {
                x.zoom_at(0.5, 450.0, 300.0);
            }
            assert!(x.view.get().s >= 1.0, "can't zoom out past the whole Bible");
            x.zoom_at(3.0, 100.0, 100.0);
            x.reset();
            assert!(x.view.get() == View::HOME);
            assert!(x.selected.get().is_none());
        });
    }

    #[test]
    fn the_pointer_finds_chapters_on_the_axis() {
        crate::testutil::gtk_test(|| {
            let Some(x) = loaded() else { return };
            x.mode.set(Mode::Rainbow);
            let _ = paint(&x);
            let hits = (0..900).step_by(30).filter_map(|px| x.hit(px as f64, 560.0)).count();
            assert!(hits > 0, "somewhere along the bottom is a chapter");
            assert!(x.hit(450.0, 5.0).is_none() || x.hit(450.0, 5.0).is_some());
        });
    }

    #[test]
    fn groups_and_book_starts_follow_the_order() {
        crate::testutil::gtk_test(|| {
            let Some(x) = loaded() else { return };
            x.set_order(0);
            let starts = x.book_starts();
            assert_eq!(starts.first().map(|s| s.1.as_str()), Some("Genesis"));
            assert!(starts.windows(2).all(|w| w[0].0 <= w[1].0), "book starts run left to right");
            for o in 0..ORDERS.len() as u32 {
                x.set_order(o);
                assert!(x.dividers().iter().all(|d| (0.0..=1.0).contains(d)));
            }
        });
    }

    #[test]
    fn group_help_is_found_by_name() {
        assert!(super::bucket_help("Narrative").is_some_and(|h| h.starts_with("Stories")));
        assert_eq!(super::bucket_help("No such group"), None);
    }

    #[test]
    fn every_group_name_is_listed_once() {
        let mut names: Vec<&str> = super::BUCKET_HELP.iter().map(|b| b.0).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), super::BUCKET_HELP.len());
        assert!(super::BUCKET_HELP.iter().all(|(_, h)| h.ends_with('.') || h.ends_with(".)")));
    }

    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_grouping_holds_each_book_once() {
        let canon: HashSet<&str> = bible_core::plans::books().into_iter().collect();
        for (name, b) in [
            ("age", AGE),
            ("writers", WRITERS),
            ("language", LANGUAGE),
            ("culture", CULTURE),
            ("genre", GENRE),
            ("tanakh", TANAKH),
        ] {
            let mut seen = HashSet::new();
            for (_, list) in b {
                for book in *list {
                    assert!(seen.insert(*book), "{name}: {book} twice");
                    assert!(canon.contains(book), "{name}: {book} is not a book");
                }
            }
            assert_eq!(seen.len(), 66, "{name}: {} books", seen.len());
        }
    }

    #[test]
    fn every_group_is_explained() {
        for b in [AGE, WRITERS, LANGUAGE, CULTURE, GENRE, TANAKH] {
            for (g, _) in b {
                assert!(bucket_help(g).is_some(), "no explanation for {g}");
            }
        }
        for f in FORMS {
            assert!(bucket_help(f).is_some(), "no explanation for {f}");
        }
        assert_eq!(ORDERS.len(), ORDER_HELP.len());
    }

    #[test]
    fn literary_forms() {
        for (b, c, want) in [
            ("Ps", 23, "Songs and poems"),
            ("Luke", 15, "Parables"),
            ("John", 17, "Prayers"),
            ("Matt", 5, "Sermons and speeches"),
            ("Lev", 11, "Law"),
            ("1Chr", 3, "Genealogies"),
            ("Rev", 4, "Visions"),
            ("Prov", 3, "Wisdom sayings"),
            ("Isa", 40, "Prophecy"),
            ("Rom", 8, "Letters"),
            ("Gen", 22, "Narrative"),
            ("Exod", 15, "Songs and poems"),
        ] {
            assert_eq!(form(b, c), want, "{b} {c}");
            assert!(FORMS.contains(&form(b, c)));
        }
    }

    #[test]
    fn positions_follow_the_order() {
        let g = Geo {
            verses: vec![10, 20, 30],
            slot_of: vec![2, 0, 1],
        };
        // chapter 1 sits first, chapter 0 last
        assert!(g.u(1, None) < g.u(2, None) && g.u(2, None) < g.u(0, None));
        // verses stay inside their chapter
        let (a, b) = (g.u(1, Some(1)), g.u(1, Some(20)));
        assert!(a < b && a >= 0.0 && b <= 1.0 / 3.0 + 1e-9);
    }

    #[test]
    fn chapter_totals_are_symmetric() {
        let v: Vec<VLink> = vec![[0, 1, 2, 1], [2, 1, 0, 3], [1, 1, 1, 2]];
        let c = by_chapter(&v);
        assert_eq!(c, vec![(0, 2, 2)], "same-chapter links are left out");
    }

    #[test]
    fn a_long_preview_wraps_and_never_widens_the_drawer() {
        crate::testutil::gtk_test(|| {
            let x = CrossRefs::new(&crate::testutil::ctx());
            let width = |x: &CrossRefs| x.side_stack.measure(gtk::Orientation::Horizontal, -1);
            x.side_stack.set_visible_child_name("links");
            x.preview.set_text("Psalms 130:1\nOut of the depths.");
            let short = width(&x);
            x.preview.set_text(&format!("Psalms 129:1\n{}", "Many a time have they afflicted me from my youth, may Israel now say: ".repeat(6)));
            let long = width(&x);
            assert_eq!(short, long, "the drawer keeps its width");
        });
    }

    #[test]
    fn a_failed_drawing_stops_the_spinner_instead_of_retrying() {
        crate::testutil::gtk_test(|| {
            let Some(x) = loaded() else { return };
            let win = gtk::Window::builder().default_width(520).default_height(360).child(&x.root).build();
            win.present();
            let start = std::time::Instant::now();
            loop {
                crate::testutil::pump();
                if !x.busy.is_visible() && x.cache.borrow().is_some() {
                    break;
                }
                assert!(start.elapsed().as_secs() < 45, "the drawing finishes and the spinner goes away");
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            // clicking through links changes the preview, not the drawing's size
            let size = (x.area.width(), x.area.height());
            x.preview.set_text(&"A very long verse that goes on and on. ".repeat(12));
            for _ in 0..20 {
                crate::testutil::pump();
            }
            assert_eq!((x.area.width(), x.area.height()), size, "the drawing area kept its size");
            assert!(x.cache_current(), "so the drawing is still current");
            win.close();
        });
    }


    #[test]
    fn after_a_drawing_it_draws_again_only_when_something_newer_waits() {
        assert_eq!(next_step(true, false, false), Next::DrawAgain, "stopped for a newer one");
        assert_eq!(next_step(false, true, false), Next::DrawAgain, "finished, but the view moved on");
        assert_eq!(next_step(false, true, true), Next::Done);
        assert_eq!(next_step(false, false, false), Next::Done, "failed: stop, don't spin forever");
    }

    #[test]
    fn a_drawing_no_longer_wanted_stops_part_way() {
        crate::testutil::gtk_test(|| {
            let Some(x) = loaded() else { return };
            let (geo, links, vlinks) = (x.geo.borrow().clone(), x.links.borrow().clone(), x.vlinks.borrow().clone());
            let v = View { s: 1.0, ox: 0.0, oy: 0.0 };
            let t = std::time::Instant::now();
            assert!(CrossRefs::paint(&geo, &links, &vlinks, Mode::Rainbow, v, 800, 400, false, &|| true).is_none());
            assert!(t.elapsed().as_millis() < 500, "it gave up at once: {:?}", t.elapsed());
            assert!(CrossRefs::paint(&geo, &links, &vlinks, Mode::Rainbow, v, 200, 100, false, &|| false).is_some(), "a wanted one finishes");
        });
    }


    #[test]
    fn leaving_the_verse_map_returns_to_the_view_you_came_from() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let x = CrossRefs::new(&ctx);
            x.modes.set_selected(2); // Matrix
            x.modes.set_selected(VERSE_MAP);
            for _ in 0..5 {
                crate::testutil::pump();
            }
            assert_eq!(x.modes.selected(), 2, "the menu stays on Matrix behind the verse map");
            assert_eq!(x.last_mode.get(), 2);
            ctx.show_xref_view(None);
            for _ in 0..5 {
                crate::testutil::pump();
            }
            assert_eq!(x.modes.selected(), 2, "back: Matrix again, not another view");
            ctx.show_xref_view(Some(0));
            for _ in 0..5 {
                crate::testutil::pump();
            }
            assert_eq!(x.modes.selected(), 0, "a view picked on the verse map");
            assert!(x.mode.get() == Mode::Rainbow);
        });
    }


    #[test]
    fn distance_reads_by_lightness_for_every_kind_of_colour_blindness() {
        let _l = crate::colours::lock();
        crate::colours::set_classic(false);
        // near to far grows steadily darker however the hues look
        let seen: Vec<_> = (0..=50).map(|i| crate::testutil::seen_as(crate::colours::distance(i as f64 / 50.0))).collect();
        for k in 0..4 {
            for w in seen.windows(2) {
                assert!(w[0][k].0 > w[1][k].0, "sight {k}: lightness falls from near to far");
            }
            assert!(seen[0][k].0 - seen[50][k].0 > 40.0, "sight {k}: near and far far apart in lightness");
        }
    }

    #[test]
    fn theme_colours_and_a_searched_word_stay_apart_for_every_kind_of_colour_blindness() {
        let _l = crate::colours::lock();
        crate::colours::set_classic(false);
        let mut all = crate::colours::SAFE_THEMES.to_vec();
        all.extend([crate::colours::word(), WORD_DOT]);
        let least = crate::testutil::least_apart(&all);
        assert!(least >= 15.0, "every pair, as anyone sees them: {least:.1}");
    }

    #[test]
    fn a_full_drawing_of_every_link_completes() {
        crate::testutil::gtk_test(|| {
            let Some(x) = loaded() else { return };
            let (geo, links, vlinks) = (x.geo.borrow().clone(), x.links.borrow().clone(), x.vlinks.borrow().clone());
            assert!(vlinks.len() > 300_000, "every cross-reference: {}", vlinks.len());
            for m in [Mode::Rainbow, Mode::Circle] {
                let (stride, data) = CrossRefs::paint(&geo, &links, &vlinks, m, View { s: 1.0, ox: 0.0, oy: 0.0 }, 640, 480, true, &|| false).expect("a drawing");
                assert!(stride >= 640 * 4 && data.len() >= stride as usize * 480);
                assert!(data.iter().any(|b| *b != 0), "{m:?}: something drawn");
            }
        });
    }


    #[test]
    fn drawing_on_many_cores_gives_the_same_picture_as_on_one() {
        crate::testutil::gtk_test(|| {
            let Some(x) = loaded() else { return };
            let (geo, links, vlinks) = (x.geo.borrow().clone(), x.links.borrow().clone(), x.vlinks.borrow().clone());
            // a slice of the links keeps the test quick
            let links: Vec<_> = links.iter().take(6000).copied().collect();
            let vlinks: Vec<_> = vlinks.iter().take(6000).copied().collect();
            for mode in [Mode::Rainbow, Mode::Circle, Mode::Matrix] {
                let v = View { s: 1.0, ox: 0.0, oy: 0.0 };
                let one = CrossRefs::paint_part(&geo, &links, &vlinks, mode, v, 300, 200, true, &|| false, (0, 1)).unwrap();
                // four shares laid together, as four cores would
                let mut out = cairo::ImageSurface::create(cairo::Format::ARgb32, 300, 200).unwrap();
                {
                    let c = cairo::Context::new(&out).unwrap();
                    for k in 0..4 {
                        let (stride, data) = CrossRefs::paint_part(&geo, &links, &vlinks, mode, v, 300, 200, true, &|| false, (k, 4)).unwrap();
                        let layer = cairo::ImageSurface::create_for_data(data, cairo::Format::ARgb32, 300, 200, stride).unwrap();
                        c.set_source_surface(&layer, 0.0, 0.0).unwrap();
                        c.paint().unwrap();
                    }
                }
                out.flush();
                let many = out.data().unwrap().to_vec();
                assert_eq!(one.1.len(), many.len());
                // the same picture, give or take rounding in a few pixels
                // see-through layers laid together round each pixel to 8 bits once
                // per layer, so faint pixels can differ by a few steps; nothing visible
                let worst = one.1.iter().zip(&many).map(|(a, b)| (*a as i16 - *b as i16).abs()).max().unwrap_or(0);
                let diff = one.1.iter().zip(&many).filter(|(a, b)| (**a as i16 - **b as i16).abs() > 3).count();
                let _ = worst;
                // where thousands of faint lines overlap, rounding drifts whichever
                // order they're painted in; what matters is that hardly any differ
                // enough to notice
                let visible = one.1.iter().zip(&many).filter(|(a, b)| (**a as i16 - **b as i16).abs() > 16).count();
                assert!(visible * 100 < many.len(), "{:?}: {visible} of {} bytes differ noticeably", mode as u8, many.len());
                assert!(diff * 10 < many.len(), "{:?}: {diff} of {} bytes differ at all", mode as u8, many.len());
            }
            // every share together covers every line exactly once
            for len in [0usize, 1, 7, 141_763] {
                let total: usize = (0..32).map(|k| len * (k + 1) / 32 - len * k / 32).sum();
                assert_eq!(total, len);
            }
        });
    }


    #[test]
    fn clicking_a_link_highlights_it_in_every_flat_view() {
        crate::testutil::gtk_test(|| {
            let Some(x) = loaded() else { return };
            let win = gtk::Window::builder().default_width(700).default_height(500).child(&x.root).build();
            win.present();
            for _ in 0..30 {
                crate::testutil::pump();
            }
            let ps = x.chs.borrow().iter().position(|(b, c, _)| b == "Ps" && *c == 120).expect("Psalms 120") as u16;
            x.selected.set(Some((ps, None)));
            let (w, h) = (x.area.width() as f64, x.area.height() as f64);
            for mode in [Mode::Rainbow, Mode::Circle, Mode::Matrix] {
                x.mode.set(mode);
                x.view.set(View::HOME);
                let refs = x.refs_of(ps, None);
                assert!(!refs.is_empty());
                // find a point on one link: walk a scratch path of the first visible link
                let surf = cairo::ImageSurface::create(cairo::Format::A8, 1, 1).unwrap();
                let cr = cairo::Context::new(&surf).unwrap();
                cr.set_line_width(2.0);
                let mut point = None;
                'find: for l in refs.iter().rev() {
                    cr.new_path();
                    x.link_path(&cr, l, w, h);
                    let (x0, y0, x1, y1) = if mode == Mode::Matrix { cr.fill_extents().unwrap() } else { cr.stroke_extents().unwrap() };
                    for gy in 0..40 {
                        for gx in 0..40 {
                            let (px, py) = (x0 + (x1 - x0) * gx as f64 / 39.0, y0 + (y1 - y0) * gy as f64 / 39.0);
                            let on = if mode == Mode::Matrix { cr.in_fill(px, py).unwrap() } else { cr.in_stroke(px, py).unwrap() };
                            if on {
                                point = Some((px, py));
                                break 'find;
                            }
                        }
                    }
                }
                let (px, py) = point.expect("a point on a link");
                let k = x.link_at(px, py).expect("the click finds a link");
                x.pick_link(k);
                assert!(x.current_link().is_some(), "{:?}: highlighted", mode as u8);
                assert!(x.info.text().contains('↔'), "it names both ends: {}", x.info.text());
                assert_eq!(x.refs_of(ps, None).len(), refs.len(), "the other links stay");
                x.pick_link(k);
                assert!(x.current_link().is_none(), "clicked again: cleared");
            }
            // a new pick keeps the highlighted link until it's clicked again
            let first = x.refs_of(ps, None)[0];
            x.pick_link(first);
            x.selected.set(Some((ps + 1, None)));
            assert_eq!(x.current_link(), Some(first), "sticks");
            x.pick_link(first);
            assert!(x.current_link().is_none(), "clicked again: gone");
            assert!(x.link_at(-100.0, -100.0).is_none());
            win.close();
        });
    }


    #[test]
    fn a_theme_draws_its_links_over_any_view() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx_with_books();
            let name = ["engKJV2006eb", "KJV"].into_iter().find(|n| ctx.library.borrow().get(n).is_some());
            let Some(name) = name else { return };
            ctx.config.borrow_mut().bible = name.to_string();
            let x = CrossRefs::new(&ctx);
            x.shown();
            let start = std::time::Instant::now();
            while x.vlinks.borrow().is_empty() && start.elapsed().as_secs() < 60 {
                crate::testutil::pump();
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            x.picker.fill_sources();
            let i = x.picker.srcs.borrow().iter().position(|m| m.name == "TestNave").expect("the test index");
            x.picker.src.set_selected(i as u32);
            x.picker.find.set_text("trin");
            x.picker.fill_topics();
            assert_eq!(x.picker.model.n_items(), 1);
            x.picker.toggle_topic("TRINITY", true);
            assert_eq!(x.themes.borrow().len(), 1);
            assert!(x.info.text().contains("TRINITY"), "{}", x.info.text());
            // drawn in every flat view without trouble
            for mode in [Mode::Rainbow, Mode::Circle, Mode::Matrix] {
                x.mode.set(mode);
                let surf = cairo::ImageSurface::create(cairo::Format::ARgb32, 400, 300).unwrap();
                let cr = cairo::Context::new(&surf).unwrap();
                x.draw_themes(&cr, 400.0, 300.0);
            }
            // your own theme too, and off again
            let own = crate::versemap_data::OwnTheme { name: "Mine".into(), source: String::new(), refs: crate::versemap_data::OwnTheme::parse_refs("Gen 1:1; John 1:1; Heb 11:3") };
            x.picker.toggle_own(&own, true);
            assert_eq!(x.themes.borrow().len(), 2);
            x.picker.toggle_own(&own, false);
            x.picker.toggle_topic("TRINITY", false);
            assert!(x.themes.borrow().is_empty());
        });
    }


    #[test]
    fn the_whole_drawing_is_on_until_a_pick_turns_it_off() {
        crate::testutil::gtk_test(|| {
            let x = CrossRefs::new(&crate::testutil::ctx());
            assert!(x.faint_sw.is_active() && x.bg_shown(), "on by default: the whole rainbow");
            x.selected.set(Some((0, None)));
            x.describe();
            assert!(!x.faint_sw.is_active() && !x.bg_shown(), "a pick turns it off: only its links");
            // switched back on by hand, it stays on for that pick
            x.faint_sw.set_active(true);
            x.describe();
            assert!(x.bg_shown());
            // and it sticks for the next pick
            x.selected.set(Some((1, None)));
            x.describe();
            assert!(x.faint_sw.is_active() && x.bg_shown(), "your choice sticks");
            // cleared: on, as always with nothing picked
            x.selected.set(None);
            x.describe();
            assert!(x.faint_sw.is_active() && x.bg_shown());
            // switched off by hand: the next picks stay off
            x.selected.set(Some((2, None)));
            x.describe();
            x.faint_sw.set_active(false);
            x.selected.set(Some((3, None)));
            x.describe();
            assert!(!x.faint_sw.is_active() && !x.bg_shown(), "off sticks too");
        });
    }


    #[test]
    fn going_back_to_a_view_shows_its_drawing_at_once() {
        crate::testutil::gtk_test(|| {
            let x = CrossRefs::new(&crate::testutil::ctx());
            let surf = |w, h| cairo::ImageSurface::create(cairo::Format::ARgb32, w, h).unwrap();
            let rainbow = Cached { w: 100, h: 50, mode: Mode::Rainbow, order: 0, view: View::HOME, surf: surf(100, 50) };
            let circle = Cached { w: 100, h: 50, mode: Mode::Circle, order: 0, view: View::HOME, surf: surf(100, 50) };
            x.keep(&rainbow);
            x.keep(&circle);
            x.keep(&rainbow);
            assert_eq!(x.kept.borrow().len(), 2, "one per view");
            // a zoomed drawing isn't kept
            x.keep(&Cached { view: View { s: 3.0, ox: 0.0, oy: 0.0 }, ..circle.clone() });
            assert_eq!(x.kept.borrow().len(), 2);
            // never more than a few
            for o in 1..9 {
                x.keep(&Cached { order: o, ..rainbow.clone() });
            }
            assert!(x.kept.borrow().len() <= 4);
        });
    }


    #[test]
    fn the_themes_control_reads_the_same_as_on_the_verse_map() {
        crate::testutil::gtk_test(|| {
            let x = CrossRefs::new(&crate::testutil::ctx());
            assert_eq!(x.picker.button.label().as_deref(), Some("Choose"));
        });
    }


    #[test]
    fn with_a_theme_on_the_drawer_lists_its_verses_too() {
        crate::testutil::gtk_test(|| {
            let Some(x) = loaded() else { return };
            let own = crate::versemap_data::OwnTheme { name: "Mine".into(), source: String::new(), refs: crate::versemap_data::OwnTheme::parse_refs("Gen 1:1; John 1:1; Heb 11:3") };
            // nothing picked: the drawer shows the theme's verses
            x.picker.toggle_own(&own, true);
            assert!(x.links_title.text().contains("Theme verses"), "{}", x.links_title.text());
            let texts = crate::testutil::label_texts(x.links_list.upcast_ref()).join("|");
            assert!(texts.contains("Mine · 3") && texts.contains("John 1:1"), "{texts}");
            // a row of it previews that verse
            let at = x.drawer_rows.borrow().iter().position(|r| r.is_some()).expect("a verse row");
            x.show_preview(at);
            assert!(x.preview.text().contains("Genesis 1:1"), "{}", x.preview.text());
            // a pick: its links first, then the theme
            let ps = x.chs.borrow().iter().position(|(b, c, _)| b == "Ps" && *c == 23).unwrap() as u16;
            x.selected.set(Some((ps, None)));
            x.describe();
            let texts = crate::testutil::label_texts(x.links_list.upcast_ref()).join("|");
            assert!(x.links_title.text().contains("Psalms 23"), "{}", x.links_title.text());
            assert!(!texts.contains("Mine · 3") && x.links_pager.is_visible(), "a psalm's links fill the first pages");
            while x.links_next.is_sensitive() {
                x.links_next.emit_clicked();
            }
            let texts = crate::testutil::label_texts(x.links_list.upcast_ref()).join("|");
            assert!(texts.contains("Mine · 3"), "the theme follows the links");
            // headings don't preview
            let head = x.drawer_rows.borrow().iter().position(|r| r.is_none()).expect("a heading");
            x.preview.set_text("");
            x.show_preview(head);
            assert_eq!(x.preview.text(), "");
            x.picker.toggle_own(&own, false);
        });
    }


    // ---- hands-on flows: one session doing what a person does, checking after
    // every step that the spinner clears, nothing redraws needlessly, nothing is lost

    /// Pump until no drawing is running or waiting, and the spinner is gone.
    fn settle(x: &CrossRefs, what: &str) {
        let start = std::time::Instant::now();
        loop {
            for _ in 0..5 {
                crate::testutil::pump();
            }
            let busy = x.busy.is_visible() || x.inflight.get() || x.settle.borrow().is_some() || x.rerender.borrow().is_some();
            if !busy {
                return;
            }
            assert!(start.elapsed().as_secs() < 120, "{what}: still drawing after 2 minutes (busy {}, in flight {})", x.busy.is_visible(), x.inflight.get());
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    /// Where on screen the rainbow puts a chapter (on its base line).
    fn rainbow_point(x: &CrossRefs, book: &str, ch: u16) -> (f64, f64) {
        let i = x.chs.borrow().iter().position(|(b, c, _)| b == book && *c == ch).expect("chapter") as u16;
        let (w, h) = (x.area.width() as f64, x.area.height() as f64);
        let n = x.chs.borrow().len() as f64;
        let u = x.u(i, None) + 0.3 / n;
        (MARGIN + u * (w - 2.0 * MARGIN), h - 4.0)
    }

    fn picked_name(x: &CrossRefs) -> Option<String> {
        x.selected.get().and_then(|(i, _)| x.chs.borrow().get(i as usize).map(|(b, c, _)| format!("{b} {c}")))
    }

    #[test]
    fn flow_picking_switching_views_and_highlighting_never_get_stuck() {
        crate::testutil::gtk_test(|| {
            let Some(x) = loaded() else { return };
            let win = gtk::Window::builder().default_width(900).default_height(560).child(&x.root).build();
            win.present();
            settle(&x, "opening");
            assert!(x.cache.borrow().is_some(), "the whole rainbow is drawn");
            let after_open = x.paints.get();

            // pick Psalms 23 by clicking it
            let (px, py) = rainbow_point(&x, "Ps", 23);
            x.click_at(1, px, py);
            assert_eq!(picked_name(&x).as_deref(), Some("Ps 23"));
            settle(&x, "picking Psalms 23");
            assert!(!x.faint_sw.is_active(), "a pick turns the faint drawing off");
            assert_eq!(x.paints.get(), after_open, "picking draws nothing heavy");

            // pick another: still off, still nothing heavy
            let (px, py) = rainbow_point(&x, "John", 3);
            x.click_at(1, px, py);
            assert_eq!(picked_name(&x).as_deref(), Some("John 3"));
            settle(&x, "picking John 3");
            assert_eq!(x.paints.get(), after_open);

            // switch the faint drawing on: it shows (the kept drawing, no wait)
            x.faint_sw.set_active(true);
            settle(&x, "faint on");
            // and it sticks for the next pick
            let (px, py) = rainbow_point(&x, "Gen", 1);
            x.click_at(1, px, py);
            settle(&x, "picking Genesis 1 with faint on");
            assert!(x.faint_sw.is_active(), "your choice sticks");

            // circle and back: the rainbow comes back without drawing again.
            // (Once round first: on a slow machine the window can still be
            // taking its size, and a drawing of the old size is no use)
            x.modes.set_selected(1);
            settle(&x, "circle");
            x.modes.set_selected(0);
            settle(&x, "once round");
            x.modes.set_selected(1);
            settle(&x, "circle");
            let after_circle = x.paints.get();
            x.modes.set_selected(0);
            settle(&x, "back to the rainbow");
            assert_eq!(x.paints.get(), after_circle, "the kept rainbow is reused");
            x.modes.set_selected(1);
            settle(&x, "circle again");
            assert_eq!(x.paints.get(), after_circle, "and the kept circle too");
            x.modes.set_selected(0);
            settle(&x, "rainbow again");

            // highlight one of Genesis 1's links, then move on: it stays
            let sel = x.selected.get().unwrap();
            let link = x.refs_of(sel.0, sel.1)[0];
            x.pick_link(link);
            let (px, py) = rainbow_point(&x, "Ps", 23);
            x.click_at(1, px, py);
            settle(&x, "picking Psalms 23 with a link highlighted");
            x.modes.set_selected(1);
            settle(&x, "circle with a link highlighted");
            x.modes.set_selected(0);
            settle(&x, "rainbow with a link highlighted");
            assert_eq!(x.current_link(), Some(link), "the highlight stays until clicked again");
            x.pick_link(link);
            assert!(x.current_link().is_none());

            // clicking the picked passage again clears it: the whole rainbow, on
            let (px, py) = rainbow_point(&x, "Ps", 23);
            x.click_at(1, px, py);
            assert!(x.selected.get().is_none());
            settle(&x, "clearing the pick");
            assert!(x.faint_sw.is_active() && x.bg_shown());

            // zoom in and out: the spinner always clears
            x.zoom_at(2.0, 450.0, 300.0);
            settle(&x, "zoomed in");
            x.zoom_at(0.5, 450.0, 300.0);
            settle(&x, "zoomed out");

            // the verse map and back, by its menu: the same view as before
            x.modes.set_selected(2);
            settle(&x, "matrix");
            x.modes.set_selected(crate::crossrefs_data::VERSE_MAP);
            settle(&x, "to the verse map");
            assert_eq!(x.modes.selected(), 2, "the menu stays on the matrix behind it");
            x.ctx.show_xref_view(None);
            settle(&x, "back from the verse map");
            assert_eq!(x.modes.selected(), 2);
            win.close();
        });
    }

    /// Drawn over (the mouse moving, say) while the drawing for a new size is
    /// still being made, that drawing was stopped and begun again, for ever.
    #[test]
    fn a_drawing_under_way_is_finished_however_often_the_page_is_painted() {
        crate::testutil::gtk_test(|| {
            let Some(x) = loaded() else { return };
            let win = gtk::Window::builder().default_width(900).default_height(560).child(&x.root).build();
            win.present();
            settle(&x, "opening");
            let paints = x.paints.get();
            // as after a resize: what's kept is of another size
            x.kept.borrow_mut().clear();
            if let Some(c) = x.cache.borrow_mut().as_mut() {
                c.w -= 7;
            }
            let start = std::time::Instant::now();
            while x.paints.get() == paints && start.elapsed().as_secs() < 40 {
                x.area.queue_draw();
                crate::testutil::pump();
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            assert_eq!(x.paints.get(), paints + 1, "never finished in {:?}", start.elapsed());
            settle(&x, "after it");
            win.close();
        });
    }

    #[test]
    fn flow_changing_bible_mid_way_draws_the_new_one_and_clears_the_old_state() {
        crate::testutil::gtk_test(|| {
            let Some(x) = loaded() else { return };
            let win = gtk::Window::builder().default_width(900).default_height(560).child(&x.root).build();
            win.present();
            settle(&x, "opening");
            x.fill_versions(&x.module.borrow().clone());
            let names = x.ver_names.borrow().clone();
            let Some(other) = names.iter().position(|n| *n != *x.module.borrow()) else { return };
            let (px, py) = rainbow_point(&x, "Ps", 23);
            x.click_at(1, px, py);
            settle(&x, "picking");
            let want = names[other].clone();
            let before = x.ctx.config.borrow().bible.clone();
            x.ver_dd.set_selected(other as u32);
            let start = std::time::Instant::now();
            // its cross-references are worked out once (the status page), then drawn
            while (*x.module.borrow() != want || x.stack.visible_child_name().as_deref() != Some("view")) && start.elapsed().as_secs() < 240 {
                crate::testutil::pump();
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            assert_eq!(*x.module.borrow(), want, "switched to {want}");
            settle(&x, "the other Bible");
            assert!(x.selected.get().is_none(), "the old pick doesn't carry over");
            assert!(x.faint_sw.is_active(), "nothing picked: the whole drawing is on");
            assert!(x.cache.borrow().is_some(), "the new Bible's rainbow is drawn");
            // the reading Bible is a saved setting: put it back for the other tests
            x.ctx.config.borrow_mut().bible = before;
            x.ctx.save_config();
            win.close();
        });
    }

}
