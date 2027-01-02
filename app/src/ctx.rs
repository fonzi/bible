//! Shared application state and navigation between sections.
//!
//! Every sidebar section implements [`Section`]; adding a feature means writing one
//! more section and registering it in `window.rs`.

use crate::config::Config;
use adw::prelude::*;
use bible_core::notes::NotesStore;
use bible_core::Ref;
use bible_sword::Library;
use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

pub trait Section {
    /// Stable id used for navigation ("today", "bible", ...)
    fn id(&self) -> &'static str;
    fn title(&self) -> &'static str;
    fn icon(&self) -> &'static str;
    fn widget(&self) -> gtk::Widget;
    /// Called when the section becomes visible.
    fn shown(&self) {}
    /// Called after modules were installed or removed, or settings changed.
    fn refresh(&self) {}
    /// The window is closing, or the app is: save what waits to be saved.
    fn keep(&self) {}
    /// Whether the section is listed in the sidebar's main group.
    fn in_sidebar(&self) -> bool {
        true
    }
    /// Sections shown as a dialog over the window (Preferences, About)
    /// instead of a page: `go` presents them and leaves the page as it is.
    fn present(&self, _parent: &gtk::Widget) -> bool {
        false
    }
    /// The window is narrow (under about 720 px, half a laptop screen): lay
    /// the page out so nothing is cut off. Called again with false when it widens.
    fn set_narrow(&self, _on: bool) {}
}

pub struct Ctx {
    pub config: RefCell<Config>,
    /// the verse to open in the children's Bible
    pub kids_verse: RefCell<Option<Ref>>,
    pub library: RefCell<Arc<Library>>,
    pub window: OnceCell<adw::ApplicationWindow>,
    bar: OnceCell<Rc<crate::statusbar::Bar>>,
    /// the little friend, told when Preferences changes it
    pub friend: RefCell<Option<Box<dyn Fn()>>>,
    /// finds a word on the page you're on, if it can: false, and Search opens
    pub find_here: RefCell<Option<Box<dyn Fn() -> bool>>>,
    pub stack: OnceCell<gtk::Stack>,
    pub split: OnceCell<adw::OverlaySplitView>,
    pub sidebar: OnceCell<gtk::ListBox>,
    pub sections: RefCell<Vec<Rc<dyn Section>>>,
    pub toasts: OnceCell<adw::ToastOverlay>,
    pub update_banner: OnceCell<adw::Banner>,
    /// the next passage opened moves the tab in front (see move_to)
    /// the Bible has been on screen since the app opened
    pub reader_seen: Cell<bool>,
    /// Preferences shows something that was changed outside it since
    pub prefs_stale: Cell<bool>,
    /// the page Preferences opens on next
    pub prefs_page: Cell<Option<&'static str>>,
    /// told when the accent changes; one that answers false is dropped
    accent_cbs: RefCell<Vec<Rc<dyn Fn() -> bool>>>,
    pub moves_here: Cell<bool>,
    open_ref_cb: RefCell<Option<Box<dyn Fn(&Ref)>>>,
    /// the side panel section the next opened passage should show (the
    /// cross-reference page asks for its links to come along)
    pub open_with: std::cell::Cell<Option<&'static str>>,
    /// the kind of work Downloads opens at, when asked for one
    pub downloads_at: std::cell::Cell<Option<bible_sword::Kind>>,
    open_book_cb: RefCell<Option<Box<dyn Fn(&str, Option<&str>)>>>,
    /// the paragraph the next opened volume should be at
    pub volume_para: Cell<Option<usize>>,
    /// the Bible the next passage asked for should be in (a search result)
    pub bible_wanted: RefCell<Option<String>>,
    /// Downloads opens at the church fathers' volumes
    pub volumes_wanted: Cell<bool>,
    open_volume_cb: RefCell<Option<Box<dyn Fn(&str)>>>,
    open_study_cb: RefCell<Option<Box<dyn Fn(&str)>>>,
    focus_text_cb: RefCell<Option<Rc<dyn Fn() -> bool>>>,
    ask_passage_cb: RefCell<Option<Box<dyn Fn()>>>,
    keep_study_cb: RefCell<Option<Box<dyn Fn()>>>,
    ask_note_cb: RefCell<Option<Box<dyn Fn(&crate::note_about::Ask)>>>,
    study_note_cb: RefCell<Option<Box<dyn Fn(&str, bool)>>>,
    find_notes_cb: RefCell<Option<Box<dyn Fn(&str)>>>,
    xref_view_cb: RefCell<Option<Box<dyn Fn(Option<u32>)>>>,
    /// the passage whose links to draw there
    pub xref_at: RefCell<Option<Ref>>,
    /// whether the verse map page was the last of the cross-reference views,
    /// so the sidebar's entry goes back to it
    pub on_versemap: Cell<bool>,
    /// the tour picked in the welcome, which starts when that closes
    pub tour_next: Cell<Option<Which>>,
    /// which of the drawings of people, places, time and words is shown
    pub drawing: Cell<&'static str>,
    /// every heavy-drawing notice shown, so dismissing one hides them all
    heavy_banners: RefCell<Vec<adw::Banner>>,
    /// passages opened this session (never saved)
    pub trail: RefCell<crate::trail::Trail>,
    /// the passage open in the reader; an introduction has chapter 0
    pub here: RefCell<Option<Ref>>,
    trail_cbs: RefCell<Vec<Box<dyn Fn()>>>,
    colour_cbs: RefCell<Vec<Box<dyn Fn()>>>,
    open_search_cb: RefCell<Option<Box<dyn Fn(&str)>>>,
    open_time_cb: RefCell<Option<Box<dyn Fn(i32, i32, &str)>>>,
    play_audio_cb: RefCell<Option<Box<dyn Fn(&str, u16)>>>,
    word_study_cb: RefCell<Option<Box<dyn Fn(&str)>>>,
    /// the word pressed for a word study, and its verse
    pub word_asked: RefCell<Option<(String, String)>>,
    /// the verse last read in each chapter, and whether Back is what's asked
    pub left_at: RefCell<std::collections::HashMap<(String, u16), u16>>,
    pub back: Cell<bool>,
    /// how often F6 has moved the keyboard
    pub sent: Cell<u32>,
    /// the page someone's page was opened from, for its Back
    pub character_from: RefCell<String>,
    journey_cb: RefCell<Option<Box<dyn Fn(&str, u16)>>>,
    map_way_cb: RefCell<Option<Box<dyn Fn(usize)>>>,
    /// "John 3", on each page, to go back to what you were reading
    ways_back: RefCell<Vec<gtk::glib::WeakRef<gtk::Button>>>,
    character_cb: RefCell<Option<Box<dyn Fn(usize)>>>,
    zoom_listeners: RefCell<Vec<Box<dyn Fn(f64)>>>,
}

/// A toast's words as they are: a study called "Faith & Works" isn't markup.
pub fn plain_toast(msg: &str) -> adw::Toast {
    let t = adw::Toast::new("");
    t.set_use_markup(false);
    t.set_title(msg);
    t
}

impl Ctx {
    pub fn new() -> Rc<Ctx> {
        Rc::new(Ctx {
            config: RefCell::new(Config::load()),
            kids_verse: RefCell::default(),
            library: RefCell::new(Arc::new(Library::scan())),
            window: OnceCell::new(),
            bar: OnceCell::new(),
            friend: RefCell::new(None),
            find_here: RefCell::new(None),
            stack: OnceCell::new(),
            split: OnceCell::new(),
            sidebar: OnceCell::new(),
            sections: RefCell::new(Vec::new()),
            toasts: OnceCell::new(),
            update_banner: OnceCell::new(),
            open_ref_cb: RefCell::new(None),
            reader_seen: Cell::new(false),
            prefs_stale: Cell::new(false),
            prefs_page: Cell::new(None),
            accent_cbs: RefCell::new(vec![]),
            moves_here: Cell::new(false),
            open_with: std::cell::Cell::new(None),
            downloads_at: std::cell::Cell::new(None),
            open_book_cb: RefCell::new(None),
            volume_para: Cell::new(None),
            bible_wanted: RefCell::new(None),
            volumes_wanted: Cell::new(false),
            open_volume_cb: RefCell::new(None),
            open_study_cb: RefCell::new(None),
            focus_text_cb: RefCell::new(None),
            ask_passage_cb: RefCell::new(None),
            keep_study_cb: RefCell::new(None),
            ask_note_cb: RefCell::new(None),
            study_note_cb: RefCell::new(None),
            find_notes_cb: RefCell::new(None),
            xref_view_cb: RefCell::new(None),
            xref_at: RefCell::new(None),
            // the verse map is the first view the cross-references entry opens
            on_versemap: Cell::new(true),
            tour_next: Cell::new(None),
            drawing: Cell::new("people"),
            heavy_banners: RefCell::new(vec![]),
            trail: RefCell::new(Default::default()),
            here: RefCell::new(None),
            trail_cbs: RefCell::new(vec![]),
            colour_cbs: RefCell::new(vec![]),
            open_search_cb: RefCell::new(None),
            open_time_cb: RefCell::new(None),
            play_audio_cb: RefCell::new(None),
            word_study_cb: RefCell::new(None),
            word_asked: RefCell::default(),
            left_at: RefCell::default(),
            back: Cell::new(false),
            sent: Default::default(),
            character_from: RefCell::default(),
            journey_cb: RefCell::new(None),
            map_way_cb: RefCell::new(None),
            ways_back: RefCell::default(),
            character_cb: RefCell::new(None),
            zoom_listeners: RefCell::new(Vec::new()),
        })
    }

    /// The Bible chosen for reading (or the first readable one).
    pub fn bible(&self) -> Option<Arc<bible_sword::Module>> {
        let name = self.config.borrow().bible.clone();
        let lib = self.lib();
        lib.get(&name)
            .filter(|m| m.kind == bible_sword::Kind::Bible && m.is_readable())
            .or_else(|| {
                // nothing chosen yet: one in the reader's language, else English
                let lang = crate::i18n::pick(&self.config.borrow().language);
                let all: Vec<_> = lib
                    .of_kind(bible_sword::Kind::Bible)
                    .into_iter()
                    .filter(|m| m.is_readable())
                    .collect();
                let first_in = |l: &str| all.iter().find(|m| m.lang() == l).cloned();
                first_in(&lang)
                    .or_else(|| first_in("en"))
                    .or_else(|| all.first().cloned())
            })
    }

    pub fn lib(&self) -> Arc<Library> {
        self.library.borrow().clone()
    }

    pub fn notes(&self) -> NotesStore {
        let c = self.config.borrow();
        let mut s = NotesStore::new(c.notes_dir.clone());
        s.obsidian_links = c.obsidian_links;
        s
    }

    pub fn save_config(&self) {
        self.config.borrow().save();
    }

    /// Why a download failed, in plain words; the details go to the log.
    pub fn toast_download_failed(&self, e: &str) {
        // (you stopped it: you know)
        if !crate::jobs::is_stopped(e) {
            self.toast(&download_error(e));
        }
    }

    /// Says something through the screen reader, if there's one.
    pub fn say(&self, msg: &str) {
        if let Some(w) = self.window.get().filter(|w| can_announce(w.upcast_ref())) {
            w.announce(msg, gtk::AccessibleAnnouncementPriority::Medium);
        }
    }

    pub fn toast(&self, msg: &str) {
        self.say(msg);
        if let Some(t) = self.toasts.get() {
            t.add_toast(plain_toast(msg));
        }
    }

    /// Call `f` when the accent colour changes, until it answers false.
    pub fn on_accent(&self, f: impl Fn() -> bool + 'static) {
        self.accent_cbs.borrow_mut().push(Rc::new(f));
    }

    pub fn accent_changed(&self) {
        let all = self.accent_cbs.borrow().clone();
        let gone: Vec<_> = all.iter().filter(|f| !f()).cloned().collect();
        self.accent_cbs.borrow_mut().retain(|f| !gone.iter().any(|g| Rc::ptr_eq(f, g)));
    }

    /// A toast with a button, e.g. "Exported" [Open].
    pub fn toast_action(&self, msg: &str, button: &str, f: impl Fn() + 'static) {
        self.say(&format!("{msg}. {button}"));
        if let Some(t) = self.toasts.get() {
            let toast = plain_toast(msg);
            toast.set_button_label(Some(button));
            // it can be missed for good: not in line behind one that only tells
            toast.set_priority(adw::ToastPriority::High);
            toast.set_timeout(10);
            toast.connect_button_clicked(move |_| f());
            t.add_toast(toast);
        }
    }

    /// Open a file or folder in the user's default app.
    pub fn launch(&self, path: &std::path::Path) {
        let uri = gtk::gio::File::for_path(path).uri();
        if gtk::gio::AppInfo::launch_default_for_uri(&uri, None::<&gtk::gio::AppLaunchContext>).is_err() {
            // nothing here opens it: where it is, then
            self.toast(&format!("{} {}", crate::i18n::t("No program on this computer opens this kind of file. It’s at"), crate::folder::said(path)));
        }
    }

    /// The move from e-Sword, theWord, MySword, Xiphos or BibleTime, over the window.
    pub fn open_import(self: &Rc<Self>) {
        crate::welcome::open_import(self);
    }

    /// Save what any page still waits to save, so the next one shown reads it.
    pub fn keep_all(&self) {
        let all = self.sections.borrow().clone();
        all.iter().for_each(|s| s.keep());
    }

    /// The children's page is switched on or off: its place in the sidebar.
    pub fn children_changed(&self) {
        let (on, sections) = (self.config.borrow().children, self.sections.borrow());
        let at = sections.iter().filter(|s| s.in_sidebar() || s.id() == "children").position(|s| s.id() == "children");
        if let Some(row) = self.sidebar.get().zip(at).and_then(|(l, i)| l.row_at_index(i as i32)) {
            row.set_visible(on);
        }
        drop(sections);
        if !on && self.stack.get().and_then(|s| s.visible_child_name()).as_deref() == Some("children") {
            self.go("today");
        }
    }

    pub fn friend_changed(&self) {
        if let Some(f) = self.friend.borrow().as_ref() {
            f();
        }
    }

    /// The bar along the bottom of the window.
    pub fn bar(&self) -> &Rc<crate::statusbar::Bar> {
        self.bar.get_or_init(crate::statusbar::Bar::new)
    }

    /// Switch to a section by id, keeping the sidebar selection in step.
    pub fn go(&self, id: &str) {
        self.keep_all();
        crate::report::did(&format!("page {id}"));
        if id != "books" {
            // gone elsewhere: Back on a person's page no longer leads out
            self.character_from.borrow_mut().clear();
        }
        // the sidebar's cross-reference entry returns to the view you were in
        let id = match id {
            "versemap" => {
                self.on_versemap.set(true);
                "versemap"
            }
            "crossrefs" if self.on_versemap.get() => "versemap",
            other => other,
        };
        let dialog = self.sections.borrow().iter().find(|s| s.id() == id).cloned();
        if let (Some(s), Some(win)) = (dialog, self.window.get()) {
            if s.present(win.upcast_ref()) {
                return;
            }
        }
        if let Some(stack) = self.stack.get() {
            if stack.visible_child_name().is_some_and(|n| n == "bible") && id != "bible" {
                self.left_reading();
            }
            stack.set_visible_child_name(id);
            if let Some(w) = stack.visible_child() {
                label_icon_buttons(&w);
            }
        }
        if let Some(lb) = self.sidebar.get() {
            let sections = self.sections.borrow();
            // (hidden or not, the children's has its row)
            let listed: Vec<_> = sections.iter().filter(|s| s.in_sidebar() || s.id() == "children").collect();
            // each drawing belongs to Connections, and a chapter's places to Map
            let entry = match id {
                "versemap" | "crossrefs" | "drawing" => "connections",
                "journey" => "atlas",
                id => id,
            };
            match listed.iter().position(|s| s.id() == entry) {
                Some(i) => lb.select_row(lb.row_at_index(i as i32).as_ref()),
                None => lb.unselect_all(),
            }
        }
        if let Some(split) = self.split.get() {
            if split.is_collapsed() {
                split.set_show_sidebar(false);
            }
        }
        let s = self
            .sections
            .borrow()
            .iter()
            .find(|s| s.id() == id)
            .cloned();
        if let Some(s) = s {
            s.shown();
        }
    }

    /// Each page has a way back to where you were reading, from when you leave it.
    fn left_reading(&self) {
        let at = {
            let c = self.config.borrow();
            Ref::new(&c.book, c.chapter.max(1), 0).to_string()
        };
        self.ways_back.borrow_mut().retain(|b| b.upgrade().is_some());
        for b in self.ways_back.borrow().iter().filter_map(|b| b.upgrade()) {
            let says = crate::i18n::t("Back to {}").replace("{}", &at);
            if let Some(c) = b.child().and_downcast::<adw::ButtonContent>() {
                c.set_label(&at);
            }
            b.set_tooltip_text(Some(&says));
            b.update_property(&[gtk::accessible::Property::Label(&says)]);
            b.set_visible(true);
        }
    }

    pub fn toggle_sidebar(&self) {
        if let Some(split) = self.split.get() {
            split.set_show_sidebar(!split.shows_sidebar());
        }
    }

    pub fn set_open_ref(&self, f: impl Fn(&Ref) + 'static) {
        *self.open_ref_cb.borrow_mut() = Some(Box::new(f));
    }

    /// Goes to a passage in the tab in front, whatever it is: the passage
    /// menu, and Back.
    pub fn move_to(&self, r: &Ref) {
        self.moves_here.set(true);
        self.open_ref(r);
        self.moves_here.set(false);
    }

    /// Opens a passage in this Bible: the one a search result is from.
    pub fn open_ref_in(&self, r: &Ref, bible: &str) {
        *self.bible_wanted.borrow_mut() = Some(bible.to_string()).filter(|b| !b.is_empty());
        self.open_ref(r);
        self.bible_wanted.take();
    }

    /// Opens a verse in the children's own Bible, where their page is on; else
    /// in the reader.
    pub fn open_for_kids(&self, r: &Ref) {
        if !self.config.borrow().children {
            return self.open_ref(r);
        }
        self.kids_verse.replace(Some(r.clone()));
        self.go("children");
    }

    /// Open a passage in the Bible reader.
    pub fn open_ref(&self, r: &Ref) {
        self.keep_all();
        if let Some(f) = self.open_ref_cb.borrow().as_ref() {
            f(r);
        }
        self.go("bible");
    }

    pub fn set_open_book(&self, f: impl Fn(&str, Option<&str>) + 'static) {
        *self.open_book_cb.borrow_mut() = Some(Box::new(f));
    }

    /// Open a book, devotional or dictionary module, optionally at a section or key.
    pub fn open_book(&self, module: &str, key: Option<&str>) {
        if let Some(f) = self.open_book_cb.borrow().as_ref() {
            f(module, key);
        }
    }

    /// Add a passage to the reading trail and refresh its bars.
    pub fn push_trail(&self, r: &bible_core::refs::Ref) {
        self.trail.borrow_mut().push(r);
        self.trail_changed();
    }

    /// Back one step in the trail (Alt+←): where you are drops off, and
    /// the passage before it opens. None when there's nowhere to go back to.
    pub fn trail_back(&self) -> Option<bible_core::refs::Ref> {
        // an introduction isn't in the trail: back is the passage before it
        let intro = self.here.borrow().as_ref().is_some_and(|r| r.chapter == 0);
        let prev = if intro {
            self.trail.borrow().items().last().cloned()
        } else {
            let mut t = self.trail.borrow_mut();
            if t.items().len() < 2 {
                return None;
            }
            t.pop();
            t.items().last().cloned()
        }?;
        self.trail_changed();
        self.back.set(true);
        self.move_to(&prev);
        self.back.set(false);
        Some(prev)
    }

    /// Puts another trail in place (a tab's own, when it comes to the front).
    pub fn set_trail(&self, t: crate::trail::Trail) {
        *self.trail.borrow_mut() = t;
        self.trail_changed();
    }

    /// A kept trail, open again: its chips as they were, on the last passage.
    pub fn open_trail(&self, items: Vec<Ref>) {
        let Some(last) = items.last().cloned() else { return };
        self.go("bible"); // (its tab is the one that gets the trail)
        *self.trail.borrow_mut() = crate::trail::Trail::from_refs(items);
        self.move_to(&last);
    }

    #[cfg(test)]
    pub fn clear_trail(&self) {
        self.trail.borrow_mut().clear();
        self.trail_changed();
    }

    /// Redraw the trail bars (after the trail is switched on or off).
    pub fn refresh_trail(&self) {
        self.trail_changed();
    }

    /// Whether the trail bars show: switched on, and two passages to go between.
    pub fn trail_shows(&self) -> bool {
        self.config.borrow().show_trail && self.trail.borrow().items().len() >= 2
    }

    /// Switch the app's colour set (Preferences → Look): highlights still at
    /// a default move to the new set, the CSS reloads, and every drawing is
    /// told to draw again.
    pub fn set_colour_set(&self, set: &str) {
        {
            let mut c = self.config.borrow_mut();
            c.colour_set = set.to_string();
            crate::colours::switch_palette(&mut c.palette, set == crate::colours::CLASSIC_SET);
        }
        self.save_config();
        crate::theme::load_css(self);
        let cbs = std::mem::take(&mut *self.colour_cbs.borrow_mut());
        for f in &cbs {
            f();
        }
        let mut now = self.colour_cbs.borrow_mut();
        let added = std::mem::take(&mut *now);
        *now = cbs;
        now.extend(added);
    }

    /// The id of a highlight colour of your own, ready to use everywhere.
    /// `name` is what you call it; its code, if that's empty.
    pub fn own_colour(&self, hex: &str, name: &str) -> String {
        let id = {
            let mut c = self.config.borrow_mut();
            let id = c.own_colour(hex);
            if let Some(own) = c.palette.iter_mut().find(|p| p.id == id && p.is_own() && !name.is_empty()) {
                own.name = name.to_string();
            }
            id
        };
        self.palette_changed();
        id
    }

    /// A highlight colour was added, changed or removed.
    pub fn palette_changed(&self) {
        self.save_config();
        crate::theme::load_css(self);
        self.prefs_stale.set(true);
    }

    /// Call `f` when the colour set changes.
    pub fn on_colours(&self, f: impl Fn() + 'static) {
        self.colour_cbs.borrow_mut().push(Box::new(f));
    }

    /// Call `f` whenever the trail changes.
    pub fn on_trail(&self, f: impl Fn() + 'static) {
        self.trail_cbs.borrow_mut().push(Box::new(f));
    }

    fn trail_changed(&self) {
        // run each bar's refresh with the list unborrowed, so a bar may read the trail
        let cbs = std::mem::take(&mut *self.trail_cbs.borrow_mut());
        for f in &cbs {
            f();
        }
        let mut now = self.trail_cbs.borrow_mut();
        let added = std::mem::take(&mut *now);
        *now = cbs;
        now.extend(added);
    }

    pub fn set_show_xref_view(&self, f: impl Fn(Option<u32>) + 'static) {
        *self.xref_view_cb.borrow_mut() = Some(Box::new(f));
    }

    /// Back to the cross-reference page, in the given view (Rainbow, Circle…),
    /// or the one it was showing.
    /// Draw one passage's links on that page, next time it shows a drawing.
    pub fn show_links_of(&self, r: &Ref) {
        *self.xref_at.borrow_mut() = Some(r.clone());
        self.show_xref_view(None);
    }

    pub fn show_xref_view(&self, view: Option<u32>) {
        // leaving the verse map for a drawing, on purpose
        self.on_versemap.set(false);
        if let Some(f) = self.xref_view_cb.borrow().as_ref() {
            f(view);
        }
    }

    /// How the Bible page asks for a passage to go to (Ctrl+L).
    pub fn set_ask_passage(&self, f: impl Fn() + 'static) {
        *self.ask_passage_cb.borrow_mut() = Some(Box::new(f));
    }

    /// The Bible page, with its passage menu open to type in.
    pub fn ask_passage(&self) {
        self.go("bible");
        if let Some(f) = self.ask_passage_cb.borrow().as_ref() {
            f();
        }
    }

    /// How the Bible page puts the focus in its text (F6).
    pub fn set_focus_text(&self, f: impl Fn() -> bool + 'static) {
        *self.focus_text_cb.borrow_mut() = Some(Rc::new(f));
    }

    /// Put the focus in the Bible's text; false when there is none.
    pub fn focus_text(&self) -> bool {
        self.focus_text_cb.borrow().as_ref().is_some_and(|f| f())
    }

    pub fn set_open_study(&self, f: impl Fn(&str) + 'static) {
        *self.open_study_cb.borrow_mut() = Some(Box::new(f));
    }

    /// Open a study's tabs in the Bible.
    pub fn open_study(&self, name: &str) {
        if let Some(f) = self.open_study_cb.borrow().as_ref() {
            f(name);
        }
        self.go("bible");
    }

    pub fn set_keep_study(&self, f: impl Fn() + 'static) {
        *self.keep_study_cb.borrow_mut() = Some(Box::new(f));
    }

    /// Ask for a name and colour, and keep the Bible's tabs as a study.
    pub fn keep_study(&self) {
        self.go("bible");
        if let Some(f) = self.keep_study_cb.borrow().as_ref() {
            f();
        }
    }

    pub fn set_ask_note(&self, f: impl Fn(&crate::note_about::Ask) + 'static) {
        *self.ask_note_cb.borrow_mut() = Some(Box::new(f));
    }

    /// The Bible, with this note (or a new one) in its side panel to write in.
    pub fn ask_note(&self, a: &crate::note_about::Ask) {
        self.keep_all();
        self.go("bible");
        if let Some(f) = self.ask_note_cb.borrow().as_ref() {
            f(a);
        }
    }

    pub fn set_study_note(&self, f: impl Fn(&str, bool) + 'static) {
        *self.study_note_cb.borrow_mut() = Some(Box::new(f));
    }

    /// A study's own notes, with a new one begun if `new`.
    pub fn study_note(&self, study: &str, new: bool) {
        self.go("studies");
        if let Some(f) = self.study_note_cb.borrow().as_ref() {
            f(study, new);
        }
    }

    pub fn set_find_notes(&self, f: impl Fn(&str) + 'static) {
        *self.find_notes_cb.borrow_mut() = Some(Box::new(f));
    }

    /// The Notes page, with these words looked for in it.
    pub fn find_notes(&self, q: &str) {
        self.go("notes");
        if let Some(f) = self.find_notes_cb.borrow().as_ref() {
            f(q);
        }
    }

    /// A module's short name, for people: "KJV", not "engKJV2006eb".
    pub fn short_name(&self, module: &str) -> String {
        self.lib().get(module).map(|m| m.abbreviation()).unwrap_or_else(|| module.to_string())
    }

    /// "World English Bible", for a button: "Search the WEB" reads as the internet.
    pub fn plain_name(&self, module: &str) -> String {
        let full = self.lib().get(module).map(|m| m.description().to_string()).unwrap_or_else(|| module.to_string());
        full.split(" with ").next().unwrap_or(&full).trim().to_string()
    }

    /// Downloads, at one kind of work: commentaries, devotionals.
    pub fn open_downloads(&self, kind: bible_sword::Kind) {
        self.downloads_at.set(Some(kind));
        self.go("library");
    }

    pub fn set_open_volume(&self, f: impl Fn(&str) + 'static) {
        *self.open_volume_cb.borrow_mut() = Some(Box::new(f));
    }

    /// Open a volume at a part and paragraph (where it cites a verse).
    pub fn open_volume_at(&self, id: &str, part: usize, para: usize) {
        self.config.borrow_mut().fathers_place.insert(id.to_string(), part);
        self.volume_para.set(Some(para));
        self.open_volume(id);
    }

    /// Open a downloaded church fathers volume, or the Quran, in its reader.
    pub fn open_volume(&self, id: &str) {
        if let Some(f) = self.open_volume_cb.borrow().as_ref() {
            f(id);
        }
    }

    /// Opens a page in the browser, or says it didn't. Whether there's
    /// internet is the browser's to say: GTK's own answer is "no" until it's
    /// had time to ask, so in the Flatpak the first press always failed.
    pub fn open_web(self: &Rc<Self>, url: &str) {
        let c = Rc::downgrade(self);
        gtk::UriLauncher::new(url).launch(self.window.get(), gtk::gio::Cancellable::NONE, move |r| {
            if let (Err(_), Some(c)) = (r, c.upgrade()) {
                c.toast(&crate::i18n::t("Your browser didn’t open."));
            }
        });
    }

    pub fn set_open_word_study(&self, f: impl Fn(&str) + 'static) {
        *self.word_study_cb.borrow_mut() = Some(Box::new(f));
    }

    /// Study a Greek or Hebrew word ("G25") through the whole Bible.
    pub fn open_word_study(&self, strong: &str) {
        self.go("wordstudy");
        if let Some(f) = self.word_study_cb.borrow().as_ref() {
            f(strong);
        }
    }

    pub fn set_open_character(&self, f: impl Fn(usize) + 'static) {
        *self.character_cb.borrow_mut() = Some(Box::new(f));
    }

    /// Someone's page: their place in `people().list`.
    pub fn open_character(&self, i: usize) {
        let from = self.stack.get().and_then(|s| s.visible_child_name()).map(|n| n.to_string()).unwrap_or_default();
        self.go("books");
        if from != "books" {
            *self.character_from.borrow_mut() = from;
        }
        if let Some(f) = self.character_cb.borrow().as_ref() {
            f(i);
        }
    }

    /// How the Map shows the years (0) or someone's way (1).
    pub fn set_map_way(&self, f: impl Fn(usize) + 'static) {
        *self.map_way_cb.borrow_mut() = Some(Box::new(f));
    }

    pub fn map_way(&self, way: usize) {
        self.go("atlas");
        if let Some(f) = self.map_way_cb.borrow().as_ref() {
            f(way);
        }
    }

    pub fn set_open_journey(&self, f: impl Fn(&str, u16) + 'static) {
        *self.journey_cb.borrow_mut() = Some(Box::new(f));
    }

    /// A chapter's places, in the order the text names them.
    pub fn open_journey(&self, book: &str, chapter: u16) {
        if let Some(f) = self.journey_cb.borrow().as_ref() {
            f(book, chapter);
        }
        self.go("journey");
    }

    pub fn set_play_audio(&self, f: impl Fn(&str, u16) + 'static) {
        *self.play_audio_cb.borrow_mut() = Some(Box::new(f));
    }

    /// Open a chapter in the reader and play its downloaded audio.
    pub fn play_audio(&self, book: &str, chapter: u16) {
        self.go("bible");
        if let Some(f) = self.play_audio_cb.borrow().as_ref() {
            f(book, chapter);
        }
    }

    pub fn set_open_time(&self, f: impl Fn(i32, i32, &str) + 'static) {
        *self.open_time_cb.borrow_mut() = Some(Box::new(f));
    }

    /// Show the timeline at a span of years, marked with what is being read.
    pub fn open_time(&self, start: i32, end: i32, label: &str) {
        self.go("timeline");
        if let Some(f) = self.open_time_cb.borrow().as_ref() {
            f(start, end, label);
        }
    }

    pub fn set_open_search(&self, f: impl Fn(&str) + 'static) {
        *self.open_search_cb.borrow_mut() = Some(Box::new(f));
    }

    /// Run a search (a phrase or a Strong's number) in the Search section.
    pub fn open_search(&self, q: &str) {
        self.go("search");
        if let Some(f) = self.open_search_cb.borrow().as_ref() {
            f(q);
        }
    }

    pub const DEFAULT_TEXT: f64 = 15.0;

    /// Make reading text larger (+1), smaller (-1) or reset it (0).
    pub fn zoom(&self, step: i32) {
        let now = self.config.borrow().text_size;
        self.set_text_size(if step == 0 { Ctx::DEFAULT_TEXT } else { now + step as f64 });
    }

    pub fn set_text_size(&self, size: f64) {
        let size = size.clamp(10.0, 36.0);
        self.config.borrow_mut().text_size = size;
        self.save_config();
        crate::theme::load_css(self);
        for f in self.zoom_listeners.borrow().iter() {
            f(size);
        }
    }

    pub fn on_zoom(&self, f: impl Fn(f64) + 'static) {
        self.zoom_listeners.borrow_mut().push(Box::new(f));
    }

    /// Show or hide the main sidebar, returning whether it was shown.
    pub fn set_sidebar(&self, show: bool) -> bool {
        match self.split.get() {
            Some(s) => {
                let was = s.shows_sidebar();
                s.set_show_sidebar(show);
                was
            }
            None => false,
        }
    }

    /// Re-scan installed modules and tell every section.
    pub fn rescan(&self) {
        *self.library.borrow_mut() = Arc::new(Library::scan());
        self.refresh_all();
    }

    /// Refresh every section but one (the one making the change).
    pub fn refresh_except(&self, id: &str) {
        let sections: Vec<_> = self.sections.borrow().clone();
        for s in sections.iter().filter(|s| s.id() != id) {
            s.refresh();
        }
    }

    /// Refresh one page only, e.g. the Reading room after a download, so the
    /// page you're on keeps its place.
    pub fn refresh_one(&self, id: &str) {
        let sections: Vec<_> = self.sections.borrow().clone();
        for s in sections.iter().filter(|s| s.id() == id) {
            s.refresh();
        }
    }

    pub fn refresh_all(&self) {
        let sections: Vec<_> = self.sections.borrow().clone();
        for s in sections {
            s.refresh();
        }
    }
}

/// A header bar button that shows or hides the main sidebar.
pub fn sidebar_button(ctx: &Rc<Ctx>) -> gtk::Button {
    let b = gtk::Button::from_icon_name("sidebar-show-symbolic");
    b.set_tooltip_text(Some(&crate::i18n::t("Show or hide the sidebar")));
    let c = ctx.clone();
    b.connect_clicked(move |_| c.toggle_sidebar());
    b
}

/// Which tour the welcome was asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Which {
    Basics,
    Everything,
}

/// "‹ John 3": back to where you were reading, as you left it. It shows once
/// you've come from there. (The owner's wife: "it's a lot that you can get
/// lost exploring".) `small` where the bar is full: a picture and no words.
pub fn way_back(ctx: &Rc<Ctx>, small: bool) -> gtk::Button {
    let b = gtk::Button::new();
    if small {
        b.set_icon_name("bibleapp-book-symbolic");
    } else {
        b.set_child(Some(&adw::ButtonContent::builder().icon_name("go-previous-symbolic").can_shrink(true).build()));
    }
    b.set_widget_name("way-back");
    b.set_visible(false);
    let c = ctx.clone();
    b.connect_clicked(move |_| c.go("bible"));
    ctx.ways_back.borrow_mut().push(b.downgrade());
    b
}

/// The same room on every side.
pub fn margins(w: &impl IsA<gtk::Widget>, n: i32) {
    w.set_margin_start(n);
    w.set_margin_end(n);
    w.set_margin_top(n);
    w.set_margin_bottom(n);
}

/// A header-bar button with − 100% + to change the reading text size.
pub fn zoom_button(ctx: &Rc<Ctx>) -> gtk::MenuButton {
    let mb = gtk::MenuButton::new();
    mb.set_icon_name("zoom-in-symbolic");
    mb.set_tooltip_text(Some(&crate::i18n::t("Text size (Ctrl + and Ctrl −)")));
    let out_b = gtk::Button::from_icon_name("zoom-out-symbolic");
    out_b.set_tooltip_text(Some(&crate::i18n::t("Smaller text")));
    let in_b = gtk::Button::from_icon_name("zoom-in-symbolic");
    in_b.set_tooltip_text(Some(&crate::i18n::t("Larger text")));
    let pct = |s: f64| format!("{}%", (s / Ctx::DEFAULT_TEXT * 100.0).round() as i32);
    let reset = gtk::Button::with_label(&pct(ctx.config.borrow().text_size));
    reset.set_tooltip_text(Some(&crate::i18n::t("Reset to normal size")));
    reset.set_hexpand(true);
    for b in [&out_b, &reset, &in_b] {
        b.add_css_class("flat");
    }
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    row.add_css_class("zoom-row");
    row.append(&out_b);
    row.append(&reset);
    row.append(&in_b);
    let hint = gtk::Label::new(Some(&crate::i18n::t("Ctrl + bigger · Ctrl − smaller · Ctrl 0 reset")));
    hint.add_css_class("caption");
    hint.add_css_class("dim-label");
    let body = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let title = gtk::Label::new(Some(&crate::i18n::t("Text size")));
    title.add_css_class("heading");
    body.append(&title);
    body.append(&row);
    body.append(&hint);
    body.set_size_request(240, -1);
    let pop = gtk::Popover::new();
    pop.set_child(Some(&body));
    mb.set_popover(Some(&pop));
    let c = ctx.clone();
    out_b.connect_clicked(move |_| c.zoom(-1));
    let c = ctx.clone();
    in_b.connect_clicked(move |_| c.zoom(1));
    let c = ctx.clone();
    reset.connect_clicked(move |_| c.zoom(0));
    let r = reset.downgrade();
    ctx.on_zoom(move |s| {
        if let Some(r) = r.upgrade() {
            r.set_label(&pct(s));
        }
    });
    mb
}

/// Standard full-window section page: header bar on top, content below.
/// Labels for a version menu: each Bible's abbreviation, and where two
/// installed Bibles share one ("KJV" twice), a short hint to tell them apart:
/// the first bracketed part of the name ("KJV (1769)", "KJV (Authorized)"),
/// or else the module's own name.
pub fn version_labels(mods: &[(String, String, String)]) -> Vec<String> {
    // (abbreviation, description, module name)
    let count = |a: &str| mods.iter().filter(|(x, _, _)| x == a).count();
    let hint = |desc: &str, name: &str| -> String {
        desc.find('(').and_then(|i| desc[i..].find(')').map(|j| desc[i + 1..i + j].trim().to_string())).filter(|h| !h.is_empty()).unwrap_or_else(|| name.to_string())
    };
    let mut out: Vec<String> = mods
        .iter()
        .map(|(a, d, n)| if count(a) > 1 { format!("{a} ({})", hint(d, n)) } else { a.clone() })
        .collect();
    // still the same (same hint): fall back to the module names, which are unique
    let clash: Vec<bool> = out.iter().map(|o| out.iter().filter(|x| *x == o).count() > 1).collect();
    for (i, c) in clash.into_iter().enumerate() {
        if c {
            out[i] = format!("{} ({})", mods[i].0, mods[i].2);
        }
    }
    out
}

/// Version-menu labels for these modules.
pub fn module_labels(mods: &[std::sync::Arc<bible_sword::Module>]) -> Vec<String> {
    version_labels(&mods.iter().map(|m| (m.abbreviation(), m.description().to_string(), m.name.clone())).collect::<Vec<_>>())
}

/// The first widget under `root` with this widget name.
pub fn find_named(root: &gtk::Widget, name: &str) -> Option<gtk::Widget> {
    if root.widget_name() == name {
        return Some(root.clone());
    }
    let mut c = root.first_child();
    while let Some(w) = c {
        if let Some(f) = find_named(&w, name) {
            return Some(f);
        }
        c = w.next_sibling();
    }
    None
}

/// Escape closes a menu with a search box in it: GTK's box took the key for
/// itself, and the menu stayed open.
pub fn escape_closes(dd: &gtk::DropDown) {
    if let Some(e) = find_type::<gtk::SearchEntry>(dd.upcast_ref()) {
        e.connect_stop_search(|e| {
            if let Some(p) = e.ancestor(gtk::Popover::static_type()).and_downcast::<gtk::Popover>() {
                p.popdown();
            }
        });
    }
}

/// A click anywhere in a search box, its × too, leaves the keyboard in it.
pub fn click_types(e: &gtk::SearchEntry) {
    let click = gtk::GestureClick::new();
    click.set_propagation_phase(gtk::PropagationPhase::Capture);
    let w = e.downgrade();
    click.connect_released(move |_, _, _, _| {
        if let Some(e) = w.upgrade() {
            gtk::glib::idle_add_local_once(move || {
                if e.is_mapped() && e.focus_child().is_none() {
                    e.grab_focus();
                }
            });
        }
    });
    e.add_controller(click);
}

/// The arrows move the keyboard through a list and leave its open row the
/// selected one. (GTK moves the selection with them, so the page that's open
/// lost its highlight, and a screen reader said "selected" on every row.)
pub fn arrows_only_move(list: &gtk::ListBox) {
    list.connect_move_cursor(|l, step, count, extend, only_move| {
        if !only_move {
            gtk::glib::signal::signal_stop_emission_by_name(l, "move-cursor");
            l.emit_move_cursor(step, count, extend, true);
        }
    });
}

/// The first widget of this type under `root`.
pub fn find_type<T: IsA<gtk::Widget>>(root: &gtk::Widget) -> Option<T> {
    if let Ok(t) = root.clone().downcast::<T>() {
        return Some(t);
    }
    let mut c = root.first_child();
    while let Some(w) = c {
        if let Some(f) = find_type::<T>(&w) {
            return Some(f);
        }
        c = w.next_sibling();
    }
    None
}

/// The tip id under which the heavy-drawing notice is remembered as read.
pub const HEAVY_TIP: &str = "heavy-drawing";

/// A notice for the pages that draw every cross-reference: they're
/// demanding, so older computers may take a while. Shown until dismissed.
pub fn heavy_drawing_banner(ctx: &Rc<Ctx>) -> adw::Banner {
    let b = adw::Banner::builder()
        .title(crate::i18n::t("Drawing every cross-reference is demanding: on older computers it may take a while."))
        .button_label(crate::i18n::t("Got it"))
        .build();
    b.set_revealed(!ctx.config.borrow().dismissed_tips.iter().any(|t| t == HEAVY_TIP));
    ctx.heavy_banners.borrow_mut().push(b.clone());
    let c = ctx.clone();
    b.connect_button_clicked(move |_| {
        // dismissed once: gone from every page
        for other in c.heavy_banners.borrow().iter() {
            other.set_revealed(false);
        }
        let mut cfg = c.config.borrow_mut();
        if !cfg.dismissed_tips.iter().any(|t| t == HEAVY_TIP) {
            cfg.dismissed_tips.push(HEAVY_TIP.into());
        }
        cfg.save();
    });
    b
}

/// A download's error for people: no web addresses, proxies or numbers
/// without a meaning. The error as it came is kept in the log.
pub fn download_error(e: &str) -> String {
    if crate::jobs::is_stopped(e) {
        return crate::i18n::t("Stopped");
    }
    crate::log::error(&format!("download: {e}"));
    let l = e.to_lowercase();
    if l.contains("work offline") {
        return e.to_string();
    }
    let code = l.split("status code ").nth(1).and_then(|r| r.get(..3)).and_then(|c| c.parse::<u16>().ok());
    match code {
        Some(404 | 410) => crate::i18n::t("It isn’t there any more. Refresh the catalogue, or try another source."),
        Some(_) => crate::i18n::t("The site turned the download down. Try again later."),
        None if ["dns", "proxy", "connect", "network", "timed out", "timeout", "unreachable", "resolve", "tls", "transport"].iter().any(|w| l.contains(w)) => {
            crate::i18n::t("You’re not connected to the internet, or the site can’t be reached. Try again when you’re online.")
        }
        None if l.contains("://") => crate::i18n::t("The download didn’t work. Try again later."),
        None => format!("{} {e}", crate::i18n::t("The download didn’t work:")),
    }
}

pub fn page(
    ctx: &Rc<Ctx>,
    title: &str,
    subtitle: &str,
    content: &impl IsA<gtk::Widget>,
) -> (adw::ToolbarView, adw::HeaderBar) {
    let tv = adw::ToolbarView::new();
    let hb = adw::HeaderBar::new();
    hb.pack_start(&sidebar_button(ctx));
    // (Today has "Continue reading", and the others an arrow there already)
    if !["Today", "Word study", "Cross-references", "Verse map"].contains(&title) {
        hb.pack_start(&way_back(ctx, false));
    }
    hb.set_title_widget(Some(&adw::WindowTitle::new(&crate::i18n::t(title), subtitle)));
    tv.add_top_bar(&hb);
    tv.set_content(Some(content));
    (tv, hb)
}

/// GTK crashes when asked to say something with no way to say it: no session
/// bus, or accessibility switched off (GTK_A11Y=none).
fn can_announce(w: &gtk::Widget) -> bool {
    use gtk::glib::translate::{from_glib_full, ToGlibPtr};
    let a: &gtk::Accessible = w.upcast_ref();
    // SAFETY: the accessible is alive for the call; GTK returns null or a
    // reference that is ours, dropped here
    unsafe {
        let c = gtk::ffi::gtk_accessible_get_at_context(a.to_glib_none().0);
        if c.is_null() {
            return false;
        }
        // (without a bus it's a stand-in that can't speak, and crashes)
        let c: gtk::ATContext = from_glib_full(c);
        c.type_().name() == "GtkAtSpiContext"
    }
}

/// Names a menu's items for the screen reader, which this GTK leaves as
/// "menu item, menu item". Named each time it opens, once they're there.
pub fn name_menu_items(b: &gtk::MenuButton) {
    let Some(pop) = b.popover() else { return };
    pop.connect_map(|p| {
        let mut all = vec![p.clone().upcast::<gtk::Widget>()];
        while let Some(w) = all.pop() {
            if w.css_name() == "modelbutton" {
                if let Some(t) = first_words(&w) {
                    // (its own link, to a label it hides, would win)
                    w.reset_relation(gtk::AccessibleRelation::LabelledBy);
                    w.update_property(&[gtk::accessible::Property::Label(&t)]);
                }
                continue;
            }
            let mut inside = w.first_child();
            while let Some(c) = inside {
                inside = c.next_sibling();
                all.push(c);
            }
        }
    });
}

/// The first text inside a widget: a menu item's name, before its shortcut.
fn first_words(w: &gtk::Widget) -> Option<String> {
    if let Some(l) = w.downcast_ref::<gtk::Label>().filter(|l| !l.text().trim().is_empty()) {
        return Some(l.text().to_string());
    }
    let mut inside = w.first_child();
    while let Some(c) = inside {
        if let Some(t) = first_words(&c) {
            return Some(t);
        }
        inside = c.next_sibling();
    }
    None
}

/// Screen readers name a button by its label; an icon-only button has none,
/// so give each one its tooltip as its accessible name.
pub fn label_icon_buttons(w: &gtk::Widget) {

    let is_button = w.is::<gtk::Button>() || w.is::<gtk::MenuButton>();
    if is_button {
        let has_text = {
            let mut found = false;
            let mut stack = vec![w.clone()];
            while let Some(x) = stack.pop() {
                if let Some(l) = x.downcast_ref::<gtk::Label>() {
                    if !l.text().trim().is_empty() {
                        found = true;
                        break;
                    }
                }
                let mut c = x.first_child();
                while let Some(ch) = c {
                    c = ch.next_sibling();
                    stack.push(ch);
                }
            }
            found
        };
        if !has_text {
            match w.tooltip_text() {
                Some(t) => w.update_property(&[gtk::accessible::Property::Label(&t)]),
                // BIBLE_APP_A11Y_REPORT=1 lists buttons that still have no name
                None if std::env::var_os("BIBLE_APP_A11Y_REPORT").is_some() => {
                    let icon = w
                        .downcast_ref::<gtk::Button>()
                        .and_then(|b| b.icon_name())
                        .or_else(|| w.downcast_ref::<gtk::MenuButton>().and_then(|b| b.icon_name()))
                        .map(|s| s.to_string())
                        .unwrap_or_default();
                    let mut chain = Vec::new();
                    let mut p = w.parent();
                    while let Some(x) = p {
                        chain.push(x.type_().name().to_string());
                        p = x.parent();
                        if chain.len() > 3 {
                            break;
                        }
                    }
                    eprintln!("A11Y unnamed button: {} icon={icon} in {}", w.type_().name(), chain.join("<"));
                }
                None => {}
            }
        }
    }
    // the toolkit names the insides of its own controls
    let own = ["GtkWindowControls", "AdwBackButton", "GtkSpinButton", "GtkMenuButton", "AdwBanner"];
    if own.contains(&w.type_().name()) {
        return;
    }
    let mut c = w.first_child();
    while let Some(ch) = c {
        c = ch.next_sibling();
        label_icon_buttons(&ch);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn opening_a_volume_reaches_the_page_that_registered() {
        let ctx = crate::testutil::ctx();
        let got = Rc::new(RefCell::new(String::new()));
        let g = got.clone();
        ctx.set_open_volume(move |id| *g.borrow_mut() = id.to_string());
        ctx.open_volume("anf01");
        assert_eq!(*got.borrow(), "anf01");
    }

    #[test]
    fn opening_a_volume_before_any_page_registers_is_harmless() {
        crate::testutil::ctx().open_volume("quran");
    }

    #[test]
    fn the_last_registered_page_wins() {
        let ctx = crate::testutil::ctx();
        let hits = Rc::new(Cell::new(0));
        let h = hits.clone();
        ctx.set_open_volume(|_| panic!("replaced"));
        ctx.set_open_volume(move |_| h.set(h.get() + 1));
        ctx.open_volume("npnf101");
        assert_eq!(hits.get(), 1);
    }

    #[test]
    fn the_heavy_drawing_notice_shows_until_dismissed_and_stays_dismissed() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx();
            ctx.config.borrow_mut().dismissed_tips.retain(|t| t != HEAVY_TIP);
            let b = heavy_drawing_banner(&ctx);
            let other_page = heavy_drawing_banner(&ctx);
            assert!(b.is_revealed() && other_page.is_revealed());
            assert!(b.title().contains("older computers"));
            b.emit_by_name::<()>("button-clicked", &[]);
            assert!(!b.is_revealed());
            assert!(!other_page.is_revealed(), "dismissed on one page: gone from the others too");
            assert!(ctx.config.borrow().dismissed_tips.iter().any(|t| t == HEAVY_TIP));
            assert!(!heavy_drawing_banner(&ctx).is_revealed(), "a new page doesn't show it again");
            ctx.config.borrow_mut().dismissed_tips.retain(|t| t != HEAVY_TIP);
        });
    }


    #[test]
    fn two_bibles_with_one_abbreviation_get_told_apart() {
        let m = |a: &str, d: &str, n: &str| (a.to_string(), d.to_string(), n.to_string());
        let labels = version_labels(&[
            m("BSB", "Berean Standard Bible", "BSB"),
            m("KJV", "King James (Authorized) Version", "KJV"),
            m("KJV", "King James Version (1769) with Strongs Numbers", "engKJV2006eb"),
            m("KJVA", "King James Version + Apocrypha", "KJVA"),
        ]);
        assert_eq!(labels, ["BSB", "KJV (Authorized)", "KJV (1769)", "KJVA"]);
        // the same hint twice: the module names, which never repeat
        let labels = version_labels(&[m("X", "Bible (2001)", "x1"), m("X", "Other (2001)", "x2")]);
        assert_eq!(labels, ["X (x1)", "X (x2)"]);
        // no brackets: the module name
        let labels = version_labels(&[m("KJV", "King James", "KJV"), m("KJV", "King James Bible", "kjv2")]);
        assert_eq!(labels, ["KJV (KJV)", "KJV (kjv2)"]);
        // all labels unique
        let mut u = labels.clone();
        u.dedup();
        assert_eq!(u.len(), labels.len());
    }


    #[test]
    fn the_sidebar_entry_returns_to_the_verse_map_when_you_were_there() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let stack = gtk::Stack::new();
            for id in ["crossrefs", "versemap", "today"] {
                stack.add_named(&gtk::Box::new(gtk::Orientation::Vertical, 0), Some(id));
            }
            let _ = ctx.stack.set(stack.clone());
            ctx.go("crossrefs");
            assert_eq!(stack.visible_child_name().as_deref(), Some("versemap"), "the verse map comes first");
            ctx.show_xref_view(None);
            ctx.go("crossrefs");
            assert_eq!(stack.visible_child_name().as_deref(), Some("crossrefs"), "a drawing, once picked");
            ctx.go("versemap");
            ctx.go("today");
            ctx.go("crossrefs");
            assert_eq!(stack.visible_child_name().as_deref(), Some("versemap"), "back to where you were");
            // a drawing picked from the verse map's menu: the entry follows
            ctx.show_xref_view(Some(1));
            ctx.go("crossrefs");
            assert_eq!(stack.visible_child_name().as_deref(), Some("crossrefs"));
        });
    }


    #[test]
    fn a_failed_download_says_why_in_plain_words() {
        for e in [
            "https://crosswire.org/x/mods.d.tar.gz: Connection Failed: Connect error: Connection refused (os error 111)",
            "http://ftp.xiphos.org/x: Proxy failed to connect",
            "https://ebible.org/sword: Dns Failed: resolve dns name",
        ] {
            assert!(download_error(e).starts_with("You’re not connected"), "{e}");
        }
        let m = download_error("http://ftp.xiphos.org/sword/mods.d.tar.gz: status code 405");
        assert!(m.contains("turned the download down") && !m.contains("http") && !m.contains("405"), "{m}");
        assert!(download_error("https://x/y: status code 404").contains("isn’t there"));
        assert!(download_error("No space left on device").contains("No space left"), "a reason people can use stays");
        assert_eq!(download_error("Work offline is on"), "Work offline is on");
    }

    #[test]
    fn a_toast_says_names_as_they_are() {
        crate::testutil::gtk_test(|| {
            let t = plain_toast("Kept as “Faith & <Works>”");
            assert!(!t.uses_markup());
            assert_eq!(t.title().unwrap_or_default().as_str(), "Kept as “Faith & <Works>”");
        });
    }
}
