//! The welcome on a new install's first open, and bringing a Bible study
//! over from e-Sword, theWord, MySword, Xiphos or BibleTime.
//!
//! The move works only on a copy: it copies the files it found into a
//! folder of its own, reads that copy, and never changes the originals.
//! It brings over the person's own work (verse notes, topic notes, journal,
//! prayer lists, memory verses, verse lists). Bibles and books stay where
//! they are for now, and a locked one is never opened (bible-import).

use crate::ctx::Ctx;
use adw::prelude::*;
use bible_import::{Found, Kind, Program};
use gtk::{gio, glib};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

const WIDTH: i32 = 640;
const HEIGHT: i32 = 700;

/// The Bible "Start with one Bible" downloads.
const FIRST_BIBLE: &str = "KJV";

/// The copyright note, on the welcome and the review.
const COPYRIGHT: &str = "Many Bibles are still under copyright. Bible brings over only what you're free to use: your own notes and the books you made. It never unlocks books you bought, and copies of copyrighted Bibles passed around online may not be legal to use, so please bring over only what you have the right to.";

/// A place files were found in, said the way people say it.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub root: PathBuf,
    pub said: String,
}

/// Files found together: one program, in one place.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub program: Program,
    pub place: String,
    pub files: Vec<Found>,
}

/// "1,234": numbers as people read them.
fn thousands(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn count(n: usize, one: &str, many: &str) -> String {
    format!("{} {}", thousands(n), if n == 1 { one } else { many })
}

/// What a set of files holds, in a line: "notes on 1,248 verses · 23 topic
/// notes · 9 Bibles · 2 locked".
pub fn summary(files: &[Found]) -> String {
    let sum = |k: Kind| files.iter().filter(|f| f.kind == k && !f.locked).map(|f| f.count).sum::<usize>();
    let n = |k: Kind| files.iter().filter(|f| f.kind == k && !f.locked).count();
    let mut parts = vec![];
    let notes = sum(Kind::StudyNotes);
    if notes > 0 {
        parts.push(format!("notes on {}", count(notes, "verse", "verses")));
    }
    for (k, one, many) in [
        (Kind::TopicNotes, "topic note", "topic notes"),
        (Kind::Journal, "journal entry", "journal entries"),
        (Kind::PrayerList, "prayer request", "prayer requests"),
        (Kind::MemoryVerses, "memory verse", "memory verses"),
    ] {
        let c = sum(k);
        if c > 0 {
            parts.push(count(c, one, many));
        }
    }
    for (k, one, many) in [
        (Kind::VerseList, "verse list", "verse lists"),
        (Kind::Bible, "Bible", "Bibles"),
        (Kind::Commentary, "commentary", "commentaries"),
        (Kind::Dictionary, "dictionary", "dictionaries"),
        (Kind::Other, "other book", "other books"),
    ] {
        let c = n(k);
        if c > 0 {
            parts.push(count(c, one, many));
        }
    }
    let locked = files.iter().filter(|f| f.locked).count();
    if locked > 0 {
        parts.push(format!("{} locked", thousands(locked)));
    }
    parts.join(" · ")
}

/// Where a file is, by the place it was found under (the longest match).
pub fn place_of(path: &Path, places: &[Place]) -> String {
    places
        .iter()
        .filter(|p| path.starts_with(&p.root))
        .max_by_key(|p| p.root.components().count())
        .map(|p| p.said.clone())
        .unwrap_or_else(|| format!("In {}", path.parent().unwrap_or(path).display()))
}

/// The files found, by program and place; each program's own work first.
pub fn groups(found: &[Found], places: &[Place]) -> Vec<Group> {
    let mut by: BTreeMap<(Program, String), Vec<Found>> = BTreeMap::new();
    for f in found {
        by.entry((f.program, place_of(&f.path, places))).or_default().push(f.clone());
    }
    by.into_iter().map(|((program, place), files)| Group { program, place, files }).collect()
}

/// The places to look and how to say each: open Windows partitions, the
/// made-up one in test mode, Wine, the home folder and USB sticks.
pub fn places(home: &Path, partitions: &[bible_import::places::Partition], sample: Option<&Path>) -> Vec<Place> {
    let mut out = vec![
        Place { root: home.to_path_buf(), said: "In your home folder".into() },
    ];
    for w in bible_import::places::wine_drives(home) {
        out.push(Place { root: w, said: "In Wine, in your home folder".into() });
    }
    for p in partitions {
        if let Some(m) = &p.mount {
            out.push(Place { root: m.clone(), said: format!("On your Windows drive {}", partition_name(p)) });
        }
    }
    if let Some(s) = sample {
        out.push(Place { root: s.to_path_buf(), said: "On the made-up Windows drive (test mode)".into() });
    }
    let user = home.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    for media in [PathBuf::from("/media").join(&user), PathBuf::from("/run/media").join(&user)] {
        out.push(Place { root: media, said: "On a USB stick or another drive".into() });
    }
    out
}

/// "“Windows” (237 GB)"
fn partition_name(p: &bible_import::places::Partition) -> String {
    let size = glib::format_size(p.bytes);
    match &p.label {
        Some(l) if !l.is_empty() => format!("“{l}” ({size})"),
        _ => format!("{} ({size})", p.device),
    }
}

/// The folders to look in, for these places.
fn roots(home: &Path, partitions: &[bible_import::places::Partition], sample: Option<&Path>) -> Vec<PathBuf> {
    let mut open: Vec<PathBuf> = partitions.iter().filter_map(|p| p.mount.clone()).collect();
    open.extend(sample.map(Path::to_path_buf));
    bible_import::places::search_roots(home, &open)
}

/// How deep to look under each folder.
const DEPTH: usize = 5;

/// What came over, for the last page.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Brought {
    pub verse_notes: usize,
    pub notes: usize,
    pub already: usize,
    pub failed: Vec<String>,
}

impl Brought {
    pub fn said(&self) -> String {
        let mut parts = vec![];
        if self.verse_notes > 0 {
            parts.push(format!("Notes on {}", count(self.verse_notes, "verse", "verses")));
        }
        if self.notes > 0 {
            parts.push(count(self.notes, "other note", "other notes"));
        }
        let mut s = match parts.len() {
            0 => "Nothing new to bring over".to_string(),
            _ => parts.join(" and "),
        };
        if self.already > 0 {
            s.push_str(&format!(". {} already here, so not added twice", thousands(self.already)));
        }
        s
    }
}

/// Brings the own work in `files` over into the notes folder.
pub fn bring(files: &[Found], notes_dir: &Path, store: &bible_core::notes::NotesStore) -> Brought {
    let mut b = Brought::default();
    for f in files.iter().filter(|f| f.kind.is_own_work() && !f.locked) {
        match bible_import::write::bring_over(f, store, notes_dir) {
            Ok(w) => {
                b.verse_notes += w.verse_notes + w.chapter_notes;
                b.notes += w.topic_notes;
                b.already += w.already;
                b.failed.extend(w.failed);
            }
            Err(e) => b.failed.push(format!("{}: {e}", f.title)),
        }
    }
    b
}

struct Flow {
    ctx: Rc<Ctx>,
    dialog: adw::Dialog,
    nav: adw::NavigationView,
    /// what was found, by program and place, and whether each is ticked
    groups: RefCell<Vec<(Group, gtk::CheckButton)>>,
    dest: RefCell<PathBuf>,
    /// the copies, identified again
    copied: RefCell<Vec<Found>>,
    /// files whose copy couldn't be read, by name
    lost: RefCell<Vec<String>>,
    /// which search is the latest, so a slow older one says nothing
    search: std::cell::Cell<u32>,
}

/// Shows the welcome over the window, on a new install's first open.
pub fn show_welcome(ctx: &Rc<Ctx>) {
    let f = flow(ctx);
    f.nav.add(&welcome_page(&f));
    f.dialog.present(ctx.window.get());
}

/// Opens the move from e-Sword, theWord, MySword, Xiphos or BibleTime (Preferences › Import).
pub fn open_import(ctx: &Rc<Ctx>) {
    let f = flow(ctx);
    f.nav.add(&find_page(&f));
    f.dialog.present(ctx.window.get());
}

fn flow(ctx: &Rc<Ctx>) -> Rc<Flow> {
    let nav = adw::NavigationView::new();
    let dialog = adw::Dialog::builder()
        .content_width(WIDTH)
        .content_height(HEIGHT)
        .child(&nav)
        .title("Welcome to Bible")
        .build();
    dialog.set_widget_name("welcome");
    let docs = dirs::document_dir().or_else(|| dirs::home_dir().map(|h| h.join("Documents"))).unwrap_or_default();
    let f = Rc::new(Flow {
        ctx: ctx.clone(),
        dialog,
        nav,
        groups: RefCell::new(vec![]),
        dest: RefCell::new(docs.join("Bible import")),
        copied: RefCell::new(vec![]),
        lost: RefCell::new(vec![]),
        search: std::cell::Cell::new(0),
    });
    // seen once, whichever way it's left
    let c = ctx.clone();
    f.dialog.connect_closed(move |_| seen(&c));
    f
}

/// The welcome won't show again.
fn seen(c: &Ctx) {
    if !c.config.borrow().welcomed {
        c.config.borrow_mut().welcomed = true;
        c.save_config();
    }
}

/// A page: a header with an optional button, a title, a line, then `body`.
fn page(title: &str, heading: &str, line: &str, body: &gtk::Widget, bottom: Option<&gtk::Widget>, tag: &str) -> adw::NavigationPage {
    let header = adw::HeaderBar::new();
    // the heading says it already
    header.set_show_title(title != heading);
    let tv = adw::ToolbarView::new();
    tv.add_top_bar(&header);
    let col = gtk::Box::new(gtk::Orientation::Vertical, 18);
    col.set_margin_top(12);
    col.set_margin_bottom(24);
    col.set_margin_start(24);
    col.set_margin_end(24);
    let h = gtk::Label::new(Some(heading));
    h.add_css_class("title-1");
    h.set_wrap(true);
    h.set_xalign(0.0);
    col.append(&h);
    if !line.is_empty() {
        let l = gtk::Label::new(Some(line));
        l.set_wrap(true);
        l.set_xalign(0.0);
        l.add_css_class("dim-label");
        col.append(&l);
    }
    col.append(body);
    let clamp = adw::Clamp::builder().maximum_size(560).child(&col).build();
    let scroll = gtk::ScrolledWindow::builder().child(&clamp).vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).build();
    tv.set_content(Some(&scroll));
    if let Some(b) = bottom {
        tv.add_bottom_bar(b);
    }
    let p = adw::NavigationPage::builder().title(title).tag(tag).child(&tv).build();
    p.set_widget_name(tag);
    p
}

/// A bar at the bottom: a quiet line on the left, the main button on the right.
/// "Guide Me": closes the welcome and starts the tour.
fn guide_button(f: &Rc<Flow>) -> gtk::Button {
    let g = gtk::Button::with_label("Guide Me");
    g.set_widget_name("welcome-guide");
    g.set_tooltip_text(Some("Five short steps around the app"));
    g.set_valign(gtk::Align::Center);
    let (c, d) = (f.ctx.clone(), f.dialog.clone());
    g.connect_clicked(move |_| {
        seen(&c);
        d.close();
        // the tour is the app's: Guide Me in the main menu
        if let Some(w) = c.window.get() {
            let _ = WidgetExt::activate_action(w, "app.guide", None);
        }
    });
    g
}

fn bottom_bar(note: &str, button: &gtk::Button) -> gtk::Widget {
    let b = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    b.set_margin_top(12);
    b.set_margin_bottom(12);
    b.set_margin_start(18);
    b.set_margin_end(18);
    let l = gtk::Label::new(Some(note));
    l.set_wrap(true);
    l.set_xalign(0.0);
    l.set_hexpand(true);
    l.add_css_class("dim-label");
    l.add_css_class("caption");
    b.append(&l);
    button.add_css_class("suggested-action");
    button.add_css_class("pill");
    button.set_valign(gtk::Align::Center);
    b.append(button);
    b.upcast()
}

/// The bottom bar with Guide Me before its button.
fn with_guide(bar: gtk::Widget, f: &Rc<Flow>) -> gtk::Widget {
    if let (Some(b), Some(last)) = (bar.downcast_ref::<gtk::Box>(), bar.last_child()) {
        b.insert_child_after(&guide_button(f), last.prev_sibling().as_ref());
    }
    bar
}

fn note(text: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.set_wrap(true);
    l.set_xalign(0.0);
    l.add_css_class("dim-label");
    l.add_css_class("caption");
    l
}

fn welcome_page(f: &Rc<Flow>) -> adw::NavigationPage {
    let list = gtk::ListBox::new();
    list.add_css_class("boxed-list");
    list.set_selection_mode(gtk::SelectionMode::None);
    let bring = adw::ActionRow::builder()
        .title("Bring my Bible study over")
        .subtitle("Your notes, topic notes and verse lists from e-Sword, theWord, MySword, Xiphos or BibleTime")
        .activatable(true)
        .build();
    bring.set_widget_name("welcome-bring");
    bring.add_prefix(&gtk::Image::from_icon_name("drive-harddisk-symbolic"));
    bring.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
    let one = adw::ActionRow::builder()
        .title("Start with one Bible")
        .subtitle("Download the King James Version, free from CrossWire's library")
        .activatable(true)
        .build();
    one.set_widget_name("welcome-one");
    one.add_prefix(&gtk::Image::from_icon_name("folder-download-symbolic"));
    let busy = crate::loader::new(24);
    busy.set_visible(false);
    one.add_suffix(&busy);
    let choose = adw::ActionRow::builder()
        .title("Choose Bibles myself")
        .subtitle("Browse the free Bibles, commentaries and dictionaries in Downloads")
        .activatable(true)
        .build();
    choose.set_widget_name("welcome-choose");
    choose.add_prefix(&gtk::Image::from_icon_name("view-list-bullet-symbolic"));
    choose.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
    let daily = adw::ActionRow::builder()
        .title("Add a daily devotional")
        .subtitle("A short reading for each day: Spurgeon's Morning and Evening, Daily Light and others, free")
        .activatable(true)
        .build();
    daily.set_widget_name("welcome-daily");
    daily.add_prefix(&gtk::Image::from_icon_name("x-office-calendar-symbolic"));
    daily.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
    list.append(&bring);
    list.append(&one);
    list.append(&choose);
    list.append(&daily);
    let have = f.ctx.lib().get(FIRST_BIBLE).is_some();
    if have {
        one.set_subtitle("The King James Version is here already: start reading");
    } else if f.ctx.config.borrow().offline {
        one.set_sensitive(false);
        one.set_subtitle("Bible is set to work offline. Turn that off in Preferences to download");
    }
    let body = gtk::Box::new(gtk::Orientation::Vertical, 18);
    body.append(&list);
    body.append(&note(COPYRIGHT));
    let skip = gtk::Button::with_label("Skip");
    skip.set_widget_name("welcome-skip");
    let p = page(
        "Welcome to Bible",
        "Welcome to Bible",
        "Everything works offline. How would you like to start?",
        body.upcast_ref(),
        Some(&with_guide(bottom_bar("Skip opens the app as it is. You can bring things over later, from Preferences › Import.", &skip), f)),
        "welcome",
    );
    skip.remove_css_class("suggested-action");
    let (c, d) = (f.ctx.clone(), f.dialog.clone());
    skip.connect_clicked(move |_| {
        seen(&c);
        d.close();
    });
    let ff = f.clone();
    bring.connect_activated(move |_| ff.nav.push(&find_page(&ff)));
    let (c, d) = (f.ctx.clone(), f.dialog.clone());
    choose.connect_activated(move |_| {
        d.close();
        c.go("library");
    });
    let (c, d) = (f.ctx.clone(), f.dialog.clone());
    daily.connect_activated(move |_| {
        d.close();
        c.open_downloads(bible_sword::Kind::Devotional);
    });
    let (c, d) = (f.ctx.clone(), f.dialog.clone());
    one.connect_activated(move |row| {
        if have {
            c.config.borrow_mut().bible = FIRST_BIBLE.into();
            c.save_config();
            c.refresh_all();
            d.close();
            c.go("bible");
            return;
        }
        row.set_sensitive(false);
        busy.set_visible(true);
        row.set_subtitle("Downloading the King James Version…");
        let (c, d, row, busy) = (c.clone(), d.clone(), row.clone(), busy.clone());
        glib::spawn_future_local(async move {
            let got = gio::spawn_blocking(download_first_bible).await;
            busy.set_visible(false);
            match got {
                Ok(Ok(())) => {
                    c.rescan();
                    c.config.borrow_mut().bible = FIRST_BIBLE.into();
                    c.save_config();
                    c.refresh_all();
                    d.close();
                    c.go("bible");
                }
                Ok(Err(e)) => {
                    c.say(&crate::ctx::download_error(&e.to_string()));
                    row.set_sensitive(true);
                    row.grab_focus();
                    row.set_subtitle(&crate::ctx::download_error(&e.to_string()));
                }
                Err(_) => {
                    row.set_sensitive(true);
                    row.set_subtitle("Couldn't download it. Try again, or choose in Downloads");
                }
            }
        });
    });
    p
}

/// Downloads the first Bible from the first source that has it.
fn download_first_bible() -> std::io::Result<()> {
    let mut last = std::io::Error::other("no source offers it");
    for src in bible_sword::install::default_sources() {
        match bible_sword::install::fetch_catalogue(&src) {
            Ok(list) => {
                if let Some(m) = list.iter().find(|m| m.name() == FIRST_BIBLE) {
                    return bible_sword::install::install(m, |_, _| {}).map(|_| ());
                }
            }
            Err(e) => last = e,
        }
    }
    Err(last)
}

fn find_page(f: &Rc<Flow>) -> adw::NavigationPage {
    let body = gtk::Box::new(gtk::Orientation::Vertical, 18);
    let looking = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    looking.append(&crate::loader::new(24));
    looking.append(&gtk::Label::new(Some("Looking on this computer…")));
    body.append(&looking);
    let found_list = gtk::ListBox::new();
    found_list.add_css_class("boxed-list");
    found_list.set_selection_mode(gtk::SelectionMode::None);
    found_list.set_visible(false);
    body.append(&found_list);
    let none = adw::StatusPage::builder()
        .icon_name("edit-find-symbolic")
        .title("Nothing found yet")
        .description("Is Windows still on this computer? Open its drive in Files, then look again. Or choose the folder: it\u{2019}s usually e-Sword or The Word, in your Windows Documents.")
        .build();
    none.add_css_class("compact");
    none.set_visible(false);
    body.append(&none);

    let more = adw::PreferencesGroup::builder().title("Not on the list?").build();
    let other = adw::ActionRow::builder()
        .title("It's on a USB stick or in another folder")
        .subtitle("Pick the folder the files are in")
        .build();
    let choose = gtk::Button::with_label("Choose…");
    choose.set_valign(gtk::Align::Center);
    choose.set_widget_name("find-choose");
    other.add_suffix(&choose);
    more.add(&other);
    let still = adw::ExpanderRow::builder()
        .title("I'm still on Windows")
        .subtitle("Copy your files to a USB stick before you switch")
        .build();
    let how = adw::ActionRow::builder()
        .title("Copy your whole e-Sword, theWord or MySword folder to a USB stick, then choose it here.")
        .subtitle("Not sure where it is? On Windows, search for files ending in .notx (e-Sword's notes), .twm (theWord) or .mybible (MySword).")
        .build();
    how.set_title_lines(0);
    how.set_subtitle_lines(0);
    still.add_row(&how);
    more.add(&still);
    body.append(&more);

    let next = gtk::Button::with_label("Continue");
    next.set_widget_name("find-continue");
    next.set_sensitive(false);
    let p = page(
        "Bring your Bible study over",
        "Finding your Bible study",
        "We look on the drive Windows is on, in your home folder and on USB sticks. Nothing is read or changed yet.",
        body.upcast_ref(),
        Some(&bottom_bar("Nothing leaves this computer.", &next)),
        "find",
    );
    let ff = f.clone();
    next.connect_clicked(move |_| ff.nav.push(&copy_page(&ff)));

    // look, then list what was found
    let show = {
        let (f, found_list, none, looking, next, more) = (f.clone(), found_list.clone(), none.clone(), looking.clone(), next.clone(), more.clone());
        Rc::new(move |extra: Option<PathBuf>| {
            looking.set_visible(true);
            let turn = f.search.get() + 1;
            f.search.set(turn);
            let home = dirs::home_dir().unwrap_or_default();
            let sample = crate::fresh::sample_windows();
            let (f, found_list, none, looking, next, more) = (f.clone(), found_list.clone(), none.clone(), looking.clone(), next.clone(), more.clone());
            glib::spawn_future_local(async move {
                let (h, s, e) = (home.clone(), sample.clone(), extra.clone());
                let res = gio::spawn_blocking(move || {
                    let parts = bible_import::places::windows_partitions();
                    let mut rs = roots(&h, &parts, s.as_deref());
                    let mut pl = places(&h, &parts, s.as_deref());
                    if let Some(e) = &e {
                        rs.push(e.clone());
                        pl.push(Place { root: e.clone(), said: format!("In {}", e.display()) });
                    }
                    let found = bible_import::places::scan_all(&h, &rs, DEPTH);
                    (groups(&found, &pl), parts)
                })
                .await;
                // a later search has started: its answer is the one to show
                if f.search.get() != turn {
                    return;
                }
                looking.set_visible(false);
                let Ok((gs, parts)) = res else {
                    none.set_title("The search stopped");
                    none.set_description(Some("One of the files couldn't be read. Choose the folder with your notes below, or send a problem report from Preferences."));
                    none.set_visible(true);
                    return;
                };
                list_found(&f, &found_list, &none, &next, gs);
                closed_partitions(&f, &more, &parts);
            });
        })
    };
    show(None);
    let (s, d) = (show.clone(), f.dialog.clone());
    choose.connect_clicked(move |_| {
        let fd = gtk::FileDialog::builder().title("Choose the folder with your Bible study").modal(true).build();
        let s = s.clone();
        let win = d.root().and_downcast::<gtk::Window>();
        fd.select_folder(win.as_ref(), gio::Cancellable::NONE, move |r| {
            if let Ok(folder) = r {
                if let Some(path) = folder.path() {
                    s(Some(path));
                }
            }
        });
    });
    p
}

/// The found groups as rows with a tick each, ticked when they hold own work.
fn list_found(f: &Rc<Flow>, list: &gtk::ListBox, none: &adw::StatusPage, next: &gtk::Button, gs: Vec<Group>) {
    while let Some(c) = list.first_child() {
        list.remove(&c);
    }
    let mut kept = vec![];
    for g in gs {
        let row = adw::ActionRow::builder()
            .title(g.program.name())
            .use_markup(false) // folders have "&" in their names
            .subtitle(format!("{} · {}", g.place, summary(&g.files)))
            .activatable(true)
            .build();
        row.set_subtitle_lines(3);
        let tick = gtk::CheckButton::new();
        tick.set_active(g.files.iter().any(|x| x.kind.is_own_work() && !x.locked));
        tick.set_valign(gtk::Align::Center);
        row.add_prefix(&tick);
        row.set_activatable_widget(Some(&tick));
        let (ff, nx) = (f.clone(), next.clone());
        tick.connect_toggled(move |_| nx.set_sensitive(ff.any_ticked()));
        list.append(&row);
        kept.push((g, tick));
    }
    let any = !kept.is_empty();
    *f.groups.borrow_mut() = kept;
    list.set_visible(any);
    none.set_visible(!any);
    next.set_sensitive(f.any_ticked());
}

/// Windows partitions that aren't open yet, with a way to look there.
fn closed_partitions(f: &Rc<Flow>, more: &adw::PreferencesGroup, parts: &[bible_import::places::Partition]) {
    for p in parts.iter().filter(|p| p.mount.is_none()) {
        // listed once, however often you look
        if crate::ctx::find_named(more.upcast_ref(), &p.device).is_some() {
            continue;
        }
        let row = adw::ActionRow::builder()
            .name(&p.device)
            .use_markup(false)
            .title(format!("Another Windows drive, {}", partition_name(p)))
            .subtitle("It isn't open yet. We'll open it read-only and look only where e-Sword, theWord and MySword keep their files.")
            .build();
        row.set_subtitle_lines(0);
        let look = gtk::Button::with_label("Look there");
        look.set_valign(gtk::Align::Center);
        row.add_suffix(&look);
        let (dev, ff, r) = (p.device.clone(), f.clone(), row.clone());
        look.connect_clicked(move |b| {
            b.set_sensitive(false);
            let (dev, ff, r, b) = (dev.clone(), ff.clone(), r.clone(), b.clone());
            glib::spawn_future_local(async move {
                let d = dev.clone();
                let ok = gio::spawn_blocking(move || {
                    std::process::Command::new("udisksctl").args(["mount", "-b", &d, "-o", "ro"]).status().map(|s| s.success()).unwrap_or(false)
                })
                .await
                .unwrap_or(false);
                if ok {
                    // look again, now that it's open
                    ff.nav.pop();
                    ff.nav.push(&find_page(&ff));
                } else {
                    b.set_sensitive(true);
                    r.set_subtitle("Couldn't open it. Open it in Files first, then try again.");
                }
            });
        });
        more.add(&row);
    }
}

impl Flow {
    fn any_ticked(&self) -> bool {
        self.groups.borrow().iter().any(|(_, t)| t.is_active())
    }

    fn ticked_files(&self) -> Vec<Found> {
        self.groups.borrow().iter().filter(|(_, t)| t.is_active()).flat_map(|(g, _)| g.files.clone()).collect()
    }
}

/// Free space where `dir` is, or on the nearest folder above it that exists.
fn free_space(dir: &Path) -> Option<u64> {
    let mut d = dir.to_path_buf();
    while !d.exists() {
        d = d.parent()?.to_path_buf();
    }
    let info = gio::File::for_path(&d).query_filesystem_info("filesystem::free", gio::Cancellable::NONE).ok()?;
    Some(info.attribute_uint64("filesystem::free"))
}

fn copy_page(f: &Rc<Flow>) -> adw::NavigationPage {
    let files: Vec<PathBuf> = f.ticked_files().iter().map(|x| x.path.clone()).collect();
    let body = gtk::Box::new(gtk::Orientation::Vertical, 18);
    let where_ = adw::PreferencesGroup::new();
    let dest_row = adw::ActionRow::builder().use_markup(false).build();
    let size = bible_import::copy::total_bytes(&files);
    let set_dest = {
        let dest_row = dest_row.clone();
        move |d: &Path| {
            dest_row.set_title(&format!("The copy goes to {}", d.display()));
            let free = free_space(d).map(|b| format!(" · {} free there", glib::format_size(b))).unwrap_or_default();
            dest_row.set_subtitle(&format!("{}{free}", glib::format_size(size)));
        }
    };
    set_dest(&f.dest.borrow());
    let change = gtk::Button::with_label("Change…");
    change.set_valign(gtk::Align::Center);
    dest_row.add_suffix(&change);
    where_.add(&dest_row);
    body.append(&where_);
    let backup = adw::PreferencesGroup::builder()
        .title("Keep a backup of your own too")
        .description("Before you erase Windows or its drive, copy your e-Sword, theWord or MySword folder to a USB stick or another computer. Keep that backup until you've opened your notes here and checked they're all there.")
        .build();
    body.append(&backup);
    let go = gtk::Button::with_label("Make the Copy");
    go.set_widget_name("copy-go");
    let p = page(
        "Bring your Bible study over",
        "First, a safe copy",
        "Bible never works on your originals. It copies the files into a folder of its own and reads only that copy, so the originals stay exactly as they are.",
        body.upcast_ref(),
        Some(&bottom_bar("Your original files are never changed or deleted.", &go)),
        "copy",
    );
    let (ff, sd) = (f.clone(), Rc::new(set_dest));
    change.connect_clicked(move |b| {
        let fd = gtk::FileDialog::builder().title("Where should the copy go?").modal(true).build();
        let (ff, sd) = (ff.clone(), sd.clone());
        let win = b.root().and_downcast::<gtk::Window>();
        fd.select_folder(win.as_ref(), gio::Cancellable::NONE, move |r| {
            if let Ok(folder) = r {
                if let Some(path) = folder.path() {
                    let d = path.join("Bible import");
                    sd(&d);
                    *ff.dest.borrow_mut() = d;
                }
            }
        });
    });
    let ff = f.clone();
    go.connect_clicked(move |b| {
        b.set_sensitive(false);
        b.set_label("Copying…");
        let (ff, b, files) = (ff.clone(), b.clone(), files.clone());
        let dest = ff.dest.borrow().clone();
        glib::spawn_future_local(async move {
            let res = gio::spawn_blocking(move || {
                bible_import::copy::make_copy(&files, &dest).map(|pairs| {
                    let (mut read, mut lost) = (vec![], vec![]);
                    for (from, c) in &pairs {
                        match bible_import::identify(c) {
                            Some(f) => read.push(f),
                            None => lost.push(from.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
                        }
                    }
                    (read, lost)
                })
            })
            .await;
            match res {
                Ok(Ok((copied, lost))) => {
                    *ff.copied.borrow_mut() = copied;
                    *ff.lost.borrow_mut() = lost;
                    // ready again, for coming back to this page
                    b.set_sensitive(true);
                    b.set_label("Make the Copy");
                    ff.nav.push(&review_page(&ff));
                }
                Ok(Err(e)) => {
                    b.set_sensitive(true);
                    b.set_label("Make the Copy");
                    ff.ctx.toast(&format!("Couldn't make the copy: {e}"));
                }
                Err(_) => {
                    b.set_sensitive(true);
                    b.set_label("Make the Copy");
                    ff.ctx.toast("Couldn't make the copy: one of the files can't be read");
                }
            }
        });
    });
    p
}

/// theWord keeps the books you write as modules, like the ones you download,
/// and doesn't say which are which: these could be the person's own.
fn maybe_own(f: &Found) -> bool {
    f.program == Program::TheWord && matches!(f.kind, Kind::Commentary | Kind::Other) && !f.locked && f.count > 0
}

/// One of theWord's books, ticked as the person's own: a commentary's notes
/// go to their verses, any other book's to topic notes.
fn as_own(f: &Found) -> Found {
    Found { kind: if f.kind == Kind::Commentary { Kind::StudyNotes } else { Kind::TopicNotes }, ..f.clone() }
}

fn review_page(f: &Rc<Flow>) -> adw::NavigationPage {
    let copied = f.copied.borrow().clone();
    let own: Vec<Found> = copied.iter().filter(|x| x.kind.is_own_work() && !x.locked && x.count > 0).cloned().collect();
    // e-Sword makes some files before anything is written in them
    let empty: Vec<String> = copied
        .iter()
        .filter(|x| x.kind.is_own_work() && !x.locked && x.count == 0)
        .map(|x| x.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
        .chain(f.lost.borrow().iter().cloned())
        .collect();
    let books: Vec<&Found> = copied.iter().filter(|x| !x.kind.is_own_work() && !x.locked).collect();
    let locked = copied.iter().filter(|x| x.locked).count();
    let body = gtk::Box::new(gtk::Orientation::Vertical, 18);
    let mine = adw::PreferencesGroup::builder().title("Your own work").build();
    let mut ticks: Vec<(Kind, gtk::CheckButton)> = vec![];
    for k in [Kind::StudyNotes, Kind::TopicNotes, Kind::Journal, Kind::PrayerList, Kind::MemoryVerses, Kind::VerseList] {
        let these: Vec<Found> = own.iter().filter(|x| x.kind == k).cloned().collect();
        if these.is_empty() {
            continue;
        }
        let title = summary(&these);
        let title = title.chars().take(1).flat_map(char::to_uppercase).chain(title.chars().skip(1)).collect::<String>();
        let sub = match k {
            Kind::StudyNotes => "Beside each verse, in your chapter notes".to_string(),
            _ => format!("As Markdown files, in the “{}” folder of your notes", k.folder()),
        };
        let row = adw::ActionRow::builder().title(title).subtitle(sub).activatable(true).build();
        let tick = gtk::CheckButton::new();
        tick.set_active(true);
        tick.set_valign(gtk::Align::Center);
        row.add_prefix(&tick);
        row.set_activatable_widget(Some(&tick));
        mine.add(&row);
        ticks.push((k, tick));
    }
    if ticks.is_empty() {
        let row = adw::ActionRow::builder().title("No notes of your own in these files").build();
        mine.add(&row);
    }
    if !empty.is_empty() {
        let row = adw::ActionRow::builder()
            .title(format!("Nothing to read in {}", count(empty.len(), "file", "files")))
            .subtitle(format!("Empty, or damaged: {}. If you wrote in one of them, keep its original.", empty.join(", ")))
            .use_markup(false)
            .name("review-empty")
            .build();
        row.set_subtitle_lines(0);
        mine.add(&row);
    }
    body.append(&mine);
    // theWord's books that could be the person's
    let mut asked: Vec<(Found, gtk::CheckButton)> = vec![];
    if copied.iter().any(maybe_own) {
        let g = adw::PreferencesGroup::builder()
            .title("Did you write any of these?")
            .description("theWord doesn't say which of its books are your own. Tick the ones you wrote, and their notes come over too.")
            .build();
        for b in copied.iter().filter(|x| maybe_own(x)) {
            let row = adw::ActionRow::builder()
                .title(b.title.as_str())
                .subtitle(b.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
                .use_markup(false)
                .activatable(true)
                .build();
            let tick = gtk::CheckButton::builder().valign(gtk::Align::Center).build();
            row.add_prefix(&tick);
            row.set_activatable_widget(Some(&tick));
            g.add(&row);
            asked.push((b.clone(), tick));
        }
        body.append(&g);
    }
    if !books.is_empty() || locked > 0 {
        let others = adw::PreferencesGroup::builder().title("Bibles, commentaries and dictionaries").build();
        if !books.is_empty() {
            let owned: Vec<Found> = books.iter().map(|x| (*x).clone()).collect();
            let row = adw::ActionRow::builder()
                .title(summary(&owned).replace(" · ", ", "))
                .subtitle("These stay where they are for now: bringing Bibles and books over comes in a later version. Many have free copies in Downloads.")
                .build();
            row.set_subtitle_lines(0);
            let dl = gtk::Button::with_label("Open Downloads");
            dl.set_valign(gtk::Align::Center);
            let (c, d) = (f.ctx.clone(), f.dialog.clone());
            dl.connect_clicked(move |_| {
                d.close();
                c.go("library");
            });
            row.add_suffix(&dl);
            others.add(&row);
        }
        if locked > 0 {
            let row = adw::ActionRow::builder()
                .title(format!("{} locked by their publisher", count(locked, "book", "books")))
                .subtitle("Bible never unlocks them. Many have free copies in Downloads.")
                .build();
            row.set_subtitle_lines(0);
            others.add(&row);
        }
        body.append(&others);
    }
    body.append(&note(COPYRIGHT));
    let go = gtk::Button::with_label("Bring It Over");
    go.set_widget_name("review-go");
    let all: Vec<gtk::CheckButton> = ticks.iter().map(|t| t.1.clone()).chain(asked.iter().map(|t| t.1.clone())).collect();
    go.set_sensitive(all.iter().any(|t| t.is_active()));
    for t in &all {
        let (g, ts) = (go.clone(), all.clone());
        t.connect_toggled(move |_| g.set_sensitive(ts.iter().any(|t| t.is_active())));
    }
    let p = page(
        "Bring your Bible study over",
        "Here's what comes over",
        "Read from the copy. Notes you already have here stay, and nothing comes over twice.",
        body.upcast_ref(),
        Some(&bottom_bar("You can bring things over again later: nothing is added twice.", &go)),
        "review",
    );
    let ff = f.clone();
    go.connect_clicked(move |b| {
        b.set_sensitive(false);
        b.set_label("Bringing it over…");
        let kinds: Vec<Kind> = ticks.iter().filter(|(_, t)| t.is_active()).map(|(k, _)| *k).collect();
        let mut files: Vec<Found> = own.iter().filter(|x| kinds.contains(&x.kind)).cloned().collect();
        files.extend(asked.iter().filter(|(_, t)| t.is_active()).map(|(b, _)| as_own(b)));
        let (dir, store) = (ff.ctx.config.borrow().notes_dir.clone(), ff.ctx.notes());
        let ff = ff.clone();
        glib::spawn_future_local(async move {
            let d = dir.clone();
            let brought = gio::spawn_blocking(move || bring(&files, &d, &store)).await.unwrap_or_else(|_| Brought {
                failed: vec!["It stopped partway, at a file that can't be read. What came over before it is in your notes.".into()],
                ..Default::default()
            });
            ff.ctx.refresh_one("notes");
            ff.ctx.refresh_one("bible");
            ff.nav.push(&done_page(&ff, &brought, &dir));
        });
    });
    p
}

fn done_page(f: &Rc<Flow>, b: &Brought, notes_dir: &Path) -> adw::NavigationPage {
    let body = gtk::Box::new(gtk::Orientation::Vertical, 18);
    let g = adw::PreferencesGroup::new();
    let files = adw::ActionRow::builder()
        .title("Your notes are plain files you own")
        .subtitle(format!("In {}. They open in any text editor, and in Obsidian.", notes_dir.display()))
        .build();
    files.set_subtitle_lines(0);
    let open = gtk::Button::with_label("Open Folder");
    open.set_valign(gtk::Align::Center);
    let (c, d) = (f.ctx.clone(), notes_dir.to_path_buf());
    open.connect_clicked(move |_| c.launch(&d));
    files.add_suffix(&open);
    g.add(&files);
    body.append(&g);
    if !b.failed.is_empty() {
        let bad = adw::PreferencesGroup::builder().title("Couldn't bring these over").build();
        for e in &b.failed {
            let r = adw::ActionRow::builder().title(e.as_str()).use_markup(false).build();
            r.set_title_lines(0);
            bad.add(&r);
        }
        body.append(&bad);
    }
    let left: Vec<Found> = f.copied.borrow().iter().filter(|x| !x.kind.is_own_work() || x.locked).cloned().collect();
    if !left.is_empty() {
        let still = adw::PreferencesGroup::new();
        let row = adw::ActionRow::builder()
            .title(format!("Not brought over: {}", summary(&left)))
            .subtitle("They're where they were. Bringing your own Bibles and commentaries over comes in a later version. Many have free copies in Downloads.")
            .use_markup(false)
            .build();
        row.set_title_lines(0);
        row.set_subtitle_lines(0);
        row.set_widget_name("done-left");
        still.add(&row);
        body.append(&still);
    }
    body.append(&note(if b.failed.is_empty() {
        "Keep your backup until you've looked through your notes here."
    } else {
        "Keep the originals, and don't erase Windows yet: what's listed above is only there."
    }));
    let read = gtk::Button::with_label("Open My Notes");
    read.set_widget_name("done-notes");
    // his books are still over there: "everything" would be untrue
    let heading = if b.failed.is_empty() { "Your notes are here" } else { "Some of it didn't come over" };
    let p = page("Bring your Bible study over", heading, &b.said(), body.upcast_ref(), Some(&with_guide(bottom_bar("", &read), f)), "done");
    // it's done: going back would only offer the same again
    p.set_can_pop(false);
    let (c, d) = (f.ctx.clone(), f.dialog.clone());
    read.connect_clicked(move |_| {
        d.close();
        c.go("notes");
    });
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{descendants, gtk_test, pump};

    fn found(kind: Kind, count: usize, locked: bool, path: &str) -> Found {
        Found { path: path.into(), program: Program::ESword, kind, title: "x".into(), locked, count }
    }

    #[test]
    fn what_was_found_is_said_in_a_line() {
        let fs = vec![
            found(Kind::StudyNotes, 1248, false, "/a"),
            found(Kind::TopicNotes, 23, false, "/b"),
            found(Kind::Bible, 31102, false, "/c"),
            found(Kind::Bible, 0, true, "/d"),
            found(Kind::Commentary, 9, false, "/e"),
        ];
        assert_eq!(summary(&fs), "notes on 1,248 verses · 23 topic notes · 1 Bible · 1 commentary · 1 locked", "the locked one isn't counted twice");
        assert_eq!(summary(&[found(Kind::PrayerList, 1, false, "/p")]), "1 prayer request");
        assert_eq!(thousands(1_234_567), "1,234,567");
    }

    #[test]
    fn files_are_grouped_by_program_and_where_they_were() {
        let home = Path::new("/home/pat");
        let ps = vec![
            Place { root: home.into(), said: "In your home folder".into() },
            Place { root: home.join(".wine/drive_c"), said: "In Wine".into() },
            Place { root: "/mnt/win".into(), said: "On your Windows drive".into() },
        ];
        assert_eq!(place_of(&home.join(".wine/drive_c/users/pat/Documents/e-Sword/a.notx"), &ps), "In Wine");
        assert_eq!(place_of(&home.join("Documents/a.notx"), &ps), "In your home folder");
        assert_eq!(place_of(Path::new("/srv/a.notx"), &ps), "In /srv");
        let mut tw = found(Kind::StudyNotes, 2, false, "/mnt/win/x/a.cmt.twm");
        tw.program = Program::TheWord;
        let gs = groups(&[found(Kind::StudyNotes, 1, false, "/mnt/win/e/a.notx"), found(Kind::Bible, 1, false, "/mnt/win/e/k.bblx"), tw], &ps);
        assert_eq!(gs.len(), 2);
        assert_eq!((gs[0].program, gs[0].files.len()), (Program::ESword, 2));
        assert_eq!(gs[1].program, Program::TheWord);
    }

    #[test]
    fn the_made_up_windows_drive_is_found_and_its_notes_come_over() {
        crate::testutil::isolate();
        let d = std::env::temp_dir().join(format!("bible-welcome-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let home = d.join("home");
        std::fs::create_dir_all(&home).unwrap();
        let drive = bible_import::sample::windows_partition(&d.join("drive"), "Pat");
        bible_import::sample::xiphos(&home);
        let found = bible_import::places::scan_all(&home, &roots(&home, &[], Some(&drive)), DEPTH);
        let gs = groups(&found, &places(&home, &[], Some(&drive)));
        let linux = |p: Program| matches!(p, Program::Xiphos | Program::BibleTime | Program::Sword);
        assert!(gs.iter().filter(|g| !linux(g.program)).all(|g| g.place == "On the made-up Windows drive (test mode)"), "{gs:?}");
        let xi = gs.iter().find(|g| g.program == Program::Xiphos).expect("Xiphos, in the home folder");
        assert_eq!((xi.place.as_str(), xi.files.len()), ("In your home folder", 5));
        assert!(gs.iter().any(|g| g.program == Program::BibleTime) && gs.iter().any(|g| g.program == Program::Sword));
        assert!(gs.iter().any(|g| g.program == Program::ESword) && gs.iter().any(|g| g.program == Program::TheWord));
        // the copy, then the notes from it
        let files: Vec<PathBuf> = found.iter().map(|f| f.path.clone()).collect();
        let copied: Vec<Found> = bible_import::copy::make_copy(&files, &d.join("copy")).unwrap().iter().filter_map(|(_, c)| bible_import::identify(c)).collect();
        assert_eq!(copied.len(), found.len());
        let notes = d.join("notes");
        let b = bring(&copied, &notes, &bible_core::notes::NotesStore::new(&notes));
        assert!(b.failed.is_empty(), "{:?}", b.failed);
        assert!(b.verse_notes > 0 && b.notes > 0, "{b:?}");
        assert!(b.said().starts_with("Notes on "), "{}", b.said());
        // again: nothing twice
        let again = bring(&copied, &notes, &bible_core::notes::NotesStore::new(&notes));
        assert_eq!(again.verse_notes, 0);
        assert!(again.already > 0);
        // the originals are as they were
        assert!(found.iter().all(|f| f.path.exists()));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_welcome_offers_three_ways_to_start_and_skip_marks_it_seen() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            ctx.config.borrow_mut().welcomed = false;
            let f = flow(&ctx);
            let p = welcome_page(&f);
            f.nav.add(&p);
            for name in ["welcome-bring", "welcome-one", "welcome-choose", "welcome-skip", "welcome-guide"] {
                assert!(crate::ctx::find_named(p.upcast_ref(), name).is_some(), "{name}");
            }
            let all: String = descendants(p.upcast_ref())
                .into_iter()
                .filter_map(|w| w.downcast::<gtk::Label>().ok())
                .map(|l| l.label().to_string())
                .collect::<Vec<_>>()
                .join("\n");
            assert!(all.contains("never unlocks books you bought"), "the copyright note");
            f.dialog.present(None::<&gtk::Widget>);
            pump();
            crate::ctx::find_named(p.upcast_ref(), "welcome-skip").and_downcast::<gtk::Button>().unwrap().emit_clicked();
            pump();
            assert!(ctx.config.borrow().welcomed, "seen once skipped");
        });
    }

    #[test]
    fn the_import_pages_build_from_find_to_done() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let f = flow(&ctx);
            let p = find_page(&f);
            f.nav.add(&p);
            assert!(crate::ctx::find_named(p.upcast_ref(), "find-continue").is_some());
            assert!(crate::ctx::find_named(p.upcast_ref(), "find-choose").is_some());
            // what's found, ticked when it holds notes
            let list = gtk::ListBox::new();
            let none = adw::StatusPage::new();
            let next = gtk::Button::new();
            let g = Group { program: Program::ESword, place: "In Wine".into(), files: vec![found(Kind::StudyNotes, 3, false, "/a.notx"), found(Kind::Bible, 1, true, "/k.bblx")] };
            let only_bible = Group { program: Program::TheWord, place: "In Wine".into(), files: vec![found(Kind::Bible, 1, false, "/k.ont")] };
            list_found(&f, &list, &none, &next, vec![g, only_bible]);
            let ticks: Vec<bool> = f.groups.borrow().iter().map(|(_, t)| t.is_active()).collect();
            assert_eq!(ticks, [true, false], "notes ticked, a Bible alone not");
            assert!(next.is_sensitive());
            assert_eq!(f.ticked_files().len(), 2);
            let _ = copy_page(&f);
            *f.copied.borrow_mut() = vec![found(Kind::StudyNotes, 3, false, "/a.notx"), found(Kind::Bible, 1, true, "/k.bblx")];
            let r = review_page(&f);
            assert!(crate::ctx::find_named(r.upcast_ref(), "review-go").and_downcast::<gtk::Button>().unwrap().is_sensitive());
            let b = Brought { verse_notes: 3, ..Default::default() };
            let d = done_page(&f, &b, Path::new("/tmp/notes"));
            assert!(crate::ctx::find_named(d.upcast_ref(), "done-notes").is_some());
        });
    }

    #[test]
    fn nothing_new_is_said_plainly() {
        assert_eq!(Brought::default().said(), "Nothing new to bring over");
        let b = Brought { verse_notes: 1, notes: 2, already: 5, failed: vec![] };
        assert_eq!(b.said(), "Notes on 1 verse and 2 other notes. 5 already here, so not added twice");
    }

    #[test]
    fn an_empty_journal_beside_the_notes() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let f = flow(&ctx);
            *f.copied.borrow_mut() = vec![found(Kind::StudyNotes, 3, false, "/a.notx"), found(Kind::Journal, 0, false, "/j.jnlx")];
            let p = review_page(&f);
            assert!(crate::ctx::find_named(p.upcast_ref(), "review-empty").is_some_and(|w| crate::testutil::has_text(&w, "j.jnlx")), "the empty one is named");
        });
    }

    #[test]
    fn choosing_again_lists_a_closed_partition_once() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let f = flow(&ctx);
            let more = adw::PreferencesGroup::new();
            let p = bible_import::places::Partition { device: "/dev/sda3".into(), label: Some("Windows".into()), bytes: 1, fstype: "ntfs".into(), mount: None };
            closed_partitions(&f, &more, std::slice::from_ref(&p));
            closed_partitions(&f, &more, &[p]);
            let n = descendants(more.upcast_ref()).into_iter().filter(|w| w.is::<adw::ActionRow>()).count();
            assert_eq!(n, 1);
        });
    }

    #[test]
    fn a_failure_isnt_everything_s_here() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let f = flow(&ctx);
            let b = Brought { failed: vec!["Study: database disk image is malformed".into()], ..Default::default() };
            let p = done_page(&f, &b, Path::new("/tmp/n"));
            let all: Vec<String> = descendants(p.upcast_ref()).into_iter().filter_map(|w| w.downcast::<gtk::Label>().ok()).map(|l| l.label().to_string()).collect();
            assert!(!all.iter().any(|t| t == "Your notes are here"), "{all:?}");
        });
    }

    #[test]
    fn back_from_the_review_the_copy_button_works() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let f = flow(&ctx);
            let d = std::env::temp_dir().join(format!("bible-hunt-a4-{}", std::process::id()));
            std::fs::create_dir_all(&d).unwrap();
            let p = bible_import::sample::esword_study_notes(&d);
            *f.dest.borrow_mut() = d.join("copy");
            f.groups.borrow_mut().push((Group { program: Program::ESword, place: "x".into(), files: vec![bible_import::identify(&p).unwrap()] }, gtk::CheckButton::builder().active(true).build()));
            let c = copy_page(&f);
            f.nav.add(&c);
            let go = crate::ctx::find_named(c.upcast_ref(), "copy-go").and_downcast::<gtk::Button>().unwrap();
            go.emit_clicked();
            for _ in 0..100 { pump(); std::thread::sleep(std::time::Duration::from_millis(10)); if f.copied.borrow().len() == 1 { break; } }
            pump();
            assert_eq!(f.copied.borrow().len(), 1);
            f.nav.pop();
            pump();
            assert!(go.is_sensitive(), "still {:?}", go.label());
        });
    }

    #[test]
    fn folders_with_an_ampersand() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let f = flow(&ctx);
            let g = Group { program: Program::ESword, place: "In /media/pat/Notes & sermons".into(), files: vec![found(Kind::StudyNotes, 3, false, "/a.notx")] };
            let list = gtk::ListBox::new();
            list_found(&f, &list, &adw::StatusPage::new(), &gtk::Button::new(), vec![g]);
            let all: Vec<String> = descendants(list.upcast_ref()).into_iter().filter_map(|w| w.downcast::<gtk::Label>().ok()).map(|l| l.text().to_string()).collect();
            assert!(all.iter().any(|t| t.contains("Notes & sermons")), "{all:?}");
        });
    }

    #[test]
    fn a_book_written_in_theword_can_be_ticked_as_your_own() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let f = flow(&ctx);
            let mut mine = found(Kind::Commentary, 3, false, "/my notes.cmt.twm");
            (mine.program, mine.title) = (Program::TheWord, "Notes & thoughts".into());
            let mut locked = mine.clone();
            locked.locked = true;
            assert!(maybe_own(&mine) && !maybe_own(&locked), "a locked book is never opened");
            assert_eq!(as_own(&mine).kind, Kind::StudyNotes);
            assert_eq!(as_own(&Found { kind: Kind::Other, ..mine.clone() }).kind, Kind::TopicNotes);
            *f.copied.borrow_mut() = vec![mine];
            let p = review_page(&f);
            assert!(crate::testutil::has_text(p.upcast_ref(), "Notes & thoughts"));
            let go = crate::ctx::find_named(p.upcast_ref(), "review-go").unwrap();
            assert!(!go.is_sensitive(), "nothing ticked");
            let tick = descendants(p.upcast_ref()).into_iter().find_map(|w| w.downcast::<gtk::CheckButton>().ok()).unwrap();
            tick.set_active(true);
            assert!(go.is_sensitive());
        });
    }
}
