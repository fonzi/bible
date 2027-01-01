//! Themes on a drawing, chosen the same way on every one: a dropdown with a
//! search (an index has thousands: "a dropdown might be better with a
//! search"), your own lists first, and a chip for each that shows, with its
//! way off. The page it's on says what it can show (`Host`); this has the
//! lists, the dialogs and the downloads.

use crate::ctx::Ctx;
use crate::i18n::t;
use crate::versemap_data::{delete_theme, load_themes, save_theme, theme_refs, topical_sources, OwnTheme};
use adw::prelude::*;
use bible_core::Ref;
use gtk::{gio, glib};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

/// The source a theme of the reader's own carries, so it never mixes with an index's topics.
pub const OWN: &str = "own";
/// The source of a word searched in the text.
pub const WORD: &str = "search";

/// One that shows: its name, where it's from, how many verses, its colour.
pub struct Shown {
    pub key: String,
    pub source: String,
    pub verses: usize,
    pub colour: (f64, f64, f64),
}

/// The page with the drawing.
pub trait Host {
    fn shown(&self) -> Vec<Shown>;
    /// Shows these verses as a theme, or (None) takes it off.
    fn show(&self, key: &str, source: &str, refs: Option<Vec<Ref>>);
    /// Shows every verse with this word.
    fn show_word(&self, word: &str);
}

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
        0 => t("No verses found yet. Write them like Ps 82:1 or John 3:16."),
        1 => t("1 verse found"),
        n => format!("{n} {}", t("verses found")),
    }
}

/// The file name a shared theme is offered under.
fn save_name(name: &str) -> String {
    let stem: String = name.trim().chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let stem = stem.trim_matches('-');
    format!("{}.json", if stem.is_empty() { "theme" } else { stem })
}

/// "ABEL-BETH-MAACHAH" → "Abel-Beth-Maachah": an index's headings are in
/// capitals, and a page of them shouts.
pub fn named(key: &str) -> String {
    if key.chars().any(|c| c.is_lowercase()) {
        return key.to_string();
    }
    let mut start = true;
    let mut out = String::with_capacity(key.len());
    for c in key.chars() {
        if start { out.push(c) } else { out.extend(c.to_lowercase()) }
        // (not after an apostrophe: "Abraham's")
        start = !c.is_alphanumeric() && c != '\'' && c != '’';
    }
    for w in [" Of ", " And ", " The ", " To ", " In ", " For ", " On ", " With ", " By "] {
        out = out.replace(w, &w.to_lowercase());
    }
    out
}

/// An index's topics that match, those that begin with it first.
fn matching<'a>(keys: impl Iterator<Item = &'a str>, q: &str) -> Vec<String> {
    let q = q.trim().to_lowercase();
    let (mut first, mut rest) = (vec![], vec![]);
    for k in keys {
        let l = k.to_lowercase();
        if q.is_empty() || l.starts_with(&q) {
            first.push(k.to_string());
        } else if l.contains(&q) {
            rest.push(k.to_string());
        }
    }
    first.append(&mut rest);
    first
}

pub struct ThemePicker {
    ctx: Rc<Ctx>,
    /// "Show a theme", its button, and a chip for each that shows
    pub root: gtk::Box,
    pub button: gtk::MenuButton,
    pub pop: gtk::Popover,
    pub chips: gtk::ListBox,
    pub find: gtk::SearchEntry,
    pub src: gtk::DropDown,
    pub srcs: RefCell<Vec<std::sync::Arc<bible_sword::Module>>>,
    pub model: gtk::StringList,
    pub list: gtk::ListView,
    pub keys: RefCell<Vec<String>>,
    /// the letters: each jumps to its first theme
    letters: gtk::FlowBox,
    /// the word itself, in the text
    word: gtk::Button,
    /// nothing to take themes from yet: what can be fetched
    pub empty: gtk::Box,
    own_head: gtk::Box,
    pub own_list: gtk::ListBox,
    pub own: RefCell<Vec<OwnTheme>>,
    pub said: gtk::Label,
    /// whose index it is
    pub about: gtk::Label,
    filling: Cell<bool>,
    host: RefCell<Option<Weak<dyn Host>>>,
    /// once the dropdown has closed, if it's open
    after: RefCell<Option<Box<dyn Fn()>>>,
    me: RefCell<Weak<ThemePicker>>,
}

impl ThemePicker {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<ThemePicker> {
        let find = gtk::SearchEntry::builder().placeholder_text(t("Find a theme or a word")).build();
        find.set_widget_name("theme-find");
        let head = |s: &str| gtk::Label::builder().label(t(s)).xalign(0.0).hexpand(true).css_classes(["caption-heading", "dim-label"]).build();
        // yours
        let own_head = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        own_head.append(&head("Your themes"));
        let new = gtk::Button::builder().icon_name("list-add-symbolic").tooltip_text(t("New theme")).css_classes(["flat"]).build();
        let import = gtk::Button::builder().icon_name("document-open-symbolic").tooltip_text(t("Import a theme")).css_classes(["flat"]).build();
        own_head.append(&new);
        own_head.append(&import);
        let own_list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["navigation-sidebar"]).build();
        let said = gtk::Label::builder().label(t("Make your own list of verses, or import one someone sent you. Each is a .json file you can share.")).xalign(0.0).wrap(true).max_width_chars(34).css_classes(["dim-label", "caption"]).build();
        // an index's
        let letters = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).max_children_per_line(13).min_children_per_line(13).homogeneous(true).build();
        letters.add_css_class("theme-letters");
        let model = gtk::StringList::new(&[]);
        let list = gtk::ListView::new(Some(gtk::NoSelection::new(Some(model.clone()))), Some(gtk::SignalListItemFactory::new()));
        list.add_css_class("navigation-sidebar");
        let topics = gtk::ScrolledWindow::builder().child(&list).min_content_height(230).vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).build();
        let src = gtk::DropDown::from_strings(&[]);
        src.set_tooltip_text(Some(&t("Where the themes come from")));
        let about = gtk::Label::builder().xalign(0.0).wrap(true).max_width_chars(34).css_classes(["caption", "dim-label"]).build();
        let word = gtk::Button::builder().css_classes(["flat"]).visible(false).build();
        word.set_widget_name("theme-word");
        // nothing to take themes from yet: offer the indexes we can fetch
        let empty = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let note = gtk::Label::builder().max_width_chars(34).label(t("Themes come from topical indexes. Download one to start; they're free and public domain.")).xalign(0.0).wrap(true).css_classes(["dim-label"]).build();
        note.set_widget_name("note");
        empty.append(&note);
        let mut gets = vec![];
        for (name, title) in TOPICAL {
            let b = gtk::Button::builder().label(format!("{} {title}", t("Download"))).css_classes(["pill"]).name(name).build();
            empty.append(&crate::jobs::strip(&format!("module:{name}"), Some(&b)));
            empty.append(&b);
            gets.push((b, name));
        }
        let b = gtk::Box::new(gtk::Orientation::Vertical, 6);
        b.set_size_request(330, -1);
        crate::ctx::margins(&b, 6);
        for w in [find.upcast_ref::<gtk::Widget>(), word.upcast_ref(), own_head.upcast_ref(), own_list.upcast_ref(), said.upcast_ref(), letters.upcast_ref(), topics.upcast_ref(), empty.upcast_ref(), src.upcast_ref(), about.upcast_ref()] {
            b.append(w);
        }
        for w in [topics.upcast_ref::<gtk::Widget>(), about.upcast_ref()] {
            src.bind_property("visible", w, "visible").sync_create().build();
        }
        let pop = gtk::Popover::new();
        pop.set_child(Some(&b));
        let button = gtk::MenuButton::builder().label(t("Choose")).popover(&pop).direction(gtk::ArrowType::Left).build();
        button.set_widget_name("themes-choose");
        button.update_property(&[gtk::accessible::Property::Label(&t("Show a theme"))]);
        let chips = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["boxed-list"]).visible(false).build();
        chips.set_widget_name("theme-chips");
        let root = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        row.append(&gtk::Label::builder().label(t("Show a theme")).xalign(0.0).hexpand(true).build());
        row.append(&button);
        root.append(&row);
        root.append(&chips);
        let p = Rc::new(ThemePicker {
            ctx: ctx.clone(),
            root,
            button,
            pop: pop.clone(),
            chips,
            find: find.clone(),
            src: src.clone(),
            srcs: RefCell::default(),
            model,
            list,
            keys: RefCell::default(),
            letters,
            word: word.clone(),
            empty,
            own_head,
            own_list,
            own: RefCell::default(),
            said,
            about,
            filling: Cell::new(false),
            host: RefCell::new(None),
            after: RefCell::new(None),
            me: RefCell::new(Weak::new()),
        });
        *p.me.borrow_mut() = Rc::downgrade(&p);
        p.wire_rows();
        let with = |f: fn(&ThemePicker)| {
            let w = Rc::downgrade(&p);
            move || {
                if let Some(p) = w.upgrade() {
                    f(&p);
                }
            }
        };
        let f = with(|p| {
            p.fill();
            p.find.set_text("");
            p.find.grab_focus();
        });
        pop.connect_show(move |_| f());
        let f = with(|p| {
            if let Some(f) = p.after.borrow_mut().take() {
                f();
            }
        });
        pop.connect_closed(move |_| f());
        let f = with(|p| p.fill_topics());
        src.connect_selected_notify(move |_| f());
        let f = with(|p| p.fill_topics());
        find.connect_search_changed(move |_| f());
        let f = with(|p| p.first());
        find.connect_activate(move |_| f());
        let f = with(|p| {
            let said = p.find.text().trim().to_string();
            p.pop.popdown();
            p.with_host(|h| h.show_word(&said));
        });
        word.connect_clicked(move |_| f());
        let f = with(|p| {
            p.pop.popdown();
            p.new_theme_dialog(p.button.upcast_ref());
        });
        new.connect_clicked(move |_| f());
        let f = with(|p| {
            p.pop.popdown();
            p.import_dialog(p.button.upcast_ref());
        });
        import.connect_clicked(move |_| f());
        for (b, name) in gets {
            let w = Rc::downgrade(&p);
            b.connect_clicked(move |b| {
                if let Some(p) = w.upgrade() {
                    b.set_sensitive(false);
                    p.download_topical(name, b.clone());
                }
            });
        }
        p.fill_own();
        p
    }

    pub fn set_host(&self, h: Weak<dyn Host>) {
        *self.host.borrow_mut() = Some(h);
    }

    fn with_host(&self, f: impl FnOnce(&dyn Host)) {
        let h = self.host.borrow().as_ref().and_then(|w| w.upgrade());
        if let Some(h) = h {
            f(&*h);
        }
    }

    /// Runs this now, or once the dropdown has closed: moving its button
    /// would close it under the second tick.
    pub fn when_closed(&self, f: impl Fn() + 'static) {
        if self.pop.is_visible() {
            *self.after.borrow_mut() = Some(Box::new(f));
        } else {
            f();
        }
    }

    /// Everything afresh: the indexes there are, their themes, and yours.
    pub fn fill(&self) {
        self.fill_sources();
        self.fill_own();
    }

    /// Return in the search: the first theme there is, or the word itself.
    fn first(&self) {
        let key = self.keys.borrow().first().cloned();
        match key.filter(|_| !self.find.text().trim().is_empty()) {
            Some(k) => {
                let on = self.is_on(&k, &self.source_name());
                self.toggle_topic(&k, !on);
                self.fill_topics();
            }
            None if self.word.is_visible() => self.word.emit_clicked(),
            None => {}
        }
    }

    fn is_on(&self, key: &str, source: &str) -> bool {
        let mut on = false;
        self.with_host(|h| on = h.shown().iter().any(|s| s.key == key && s.source == source));
        on
    }

    pub fn source_name(&self) -> String {
        self.srcs.borrow().get(self.src.selected() as usize).map(|m| m.description().to_string()).unwrap_or_default()
    }

    /// Shows one of the index's themes, or takes it off.
    pub fn toggle_topic(&self, key: &str, on: bool) {
        let m = self.srcs.borrow().get(self.src.selected() as usize).cloned();
        let Some(m) = m else { return };
        let refs = on.then(|| m.ld().and_then(|ld| ld.get(key)).map(|(_, raw)| theme_refs(&raw, m.source_type())).unwrap_or_default());
        self.with_host(|h| h.show(key, &m.description(), refs));
    }

    pub fn toggle_own(&self, th: &OwnTheme, on: bool) {
        self.with_host(|h| h.show(&th.name, OWN, on.then(|| th.verses())));
    }

    /// The chips for what shows: colour, name and count, and × to take it off.
    pub fn refresh(&self) {
        while let Some(c) = self.chips.first_child() {
            self.chips.remove(&c);
        }
        let mut all = vec![];
        self.with_host(|h| all = h.shown());
        for s in &all {
            let chip = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            chip.set_margin_start(10);
            chip.set_margin_end(4);
            let dot = gtk::Label::new(None);
            dot.set_markup(&format!("<span foreground=\"{}\">●</span>", crate::colours::css(s.colour)));
            let name = named(&s.key);
            let l = gtk::Label::builder().label(format!("{name} · {}", s.verses)).xalign(0.0).hexpand(true).ellipsize(gtk::pango::EllipsizeMode::End).build();
            l.set_tooltip_text(Some(&match s.source.as_str() {
                OWN => t("your list"),
                WORD => t("every verse with this word"),
                other => other.to_string(),
            }));
            let off = gtk::Button::builder().icon_name("window-close-symbolic").css_classes(["flat", "circular"]).valign(gtk::Align::Center).tooltip_text(t("Take it off")).build();
            off.update_property(&[gtk::accessible::Property::Label(&format!("{}: {name}", t("Take it off")))]);
            chip.append(&dot);
            chip.append(&l);
            chip.append(&off);
            let (w, key, source) = (self.me.borrow().clone(), s.key.clone(), s.source.clone());
            off.connect_clicked(move |_| {
                let (w, key, source) = (w.clone(), key.clone(), source.clone());
                // the chips are rebuilt, so not from inside the button's own handler
                glib::idle_add_local_once(move || {
                    if let Some(p) = w.upgrade() {
                        p.with_host(|h| h.show(&key, &source, None));
                    }
                });
            });
            self.chips.append(&chip);
            if let Some(r) = self.chips.last_child().and_downcast::<gtk::ListBoxRow>() {
                r.set_activatable(false);
                r.set_focusable(false);
            }
        }
        self.chips.set_visible(!all.is_empty());
        self.button.set_label(&t(if all.is_empty() { "Choose" } else { "Add" }));
        if !self.pop.is_visible() {
            self.fill_topics();
            self.fill_own();
        }
    }

    /// The installed topical indexes in the source menu.
    pub fn fill_sources(&self) {
        let keep = self.src.selected();
        let srcs = topical_sources(&self.ctx.lib());
        let labels: Vec<String> = srcs.iter().map(|m| m.description().to_string()).collect();
        let lab: Vec<&str> = labels.iter().map(|s| s.as_str()).collect();
        self.src.set_model(Some(&gtk::StringList::new(&lab)));
        if (keep as usize) < srcs.len() {
            self.src.set_selected(keep);
        }
        let none = srcs.is_empty();
        // offer each index not yet installed, even once you have the other
        let have: Vec<String> = srcs.iter().map(|m| m.name.clone()).collect();
        let offer = indexes_to_offer(&have);
        let mut missing = 0;
        let mut c = self.empty.first_child();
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
        *self.srcs.borrow_mut() = srcs;
        self.empty.set_visible(none || missing > 0);
        self.src.set_visible(!none);
        self.fill_topics();
    }

    /// The chosen index's themes that match, and the word itself.
    pub fn fill_topics(&self) {
        let q = self.find.text().trim().to_string();
        let m = self.srcs.borrow().get(self.src.selected() as usize).cloned();
        // every one, however many: the list builds only the rows on screen
        let keys = m.as_ref().and_then(|m| m.ld()).map(|ld| matching(ld.keys(), &q)).unwrap_or_default();
        let refs: Vec<&str> = keys.iter().map(|k| k.as_str()).collect();
        self.model.splice(0, self.model.n_items(), &refs);
        if let Some(m) = &m {
            self.about.set_markup(&format!("<b>{}</b>\n{}", glib::markup_escape_text(&m.description()), glib::markup_escape_text(&about_source(m))));
        }
        // a letter for each there is, while nothing is typed
        while let Some(c) = self.letters.first_child() {
            self.letters.remove(&c);
        }
        let mut last = ' ';
        for (i, k) in keys.iter().enumerate() {
            let Some(c) = k.chars().next().map(|c| c.to_ascii_uppercase()).filter(|c| c.is_alphabetic()) else { continue };
            if c == last || !q.is_empty() {
                continue;
            }
            last = c;
            let b = gtk::Button::builder().label(c.to_string()).css_classes(["flat"]).tooltip_text(t("Themes with {c}").replace("{c}", &c.to_string())).build();
            let list = self.list.clone();
            b.connect_clicked(move |_| list.scroll_to(i as u32, gtk::ListScrollFlags::FOCUS, None));
            self.letters.append(&gtk::FlowBoxChild::builder().child(&b).focusable(false).build());
        }
        self.letters.set_visible(q.is_empty() && keys.len() > 40);
        // yours that match, and (once there's a word) how it's in the text
        let mut any = false;
        let mut row = self.own_list.first_child();
        while let Some(r) = row {
            let hit = q.is_empty() || r.widget_name().to_lowercase().contains(&q.to_lowercase());
            r.set_visible(hit);
            any |= hit;
            row = r.next_sibling();
        }
        self.own_head.set_visible(q.is_empty() || any);
        self.said.set_visible(q.is_empty() && self.own.borrow().is_empty());
        let wordy = q.chars().count() >= 3 && !q.chars().any(|c| c.is_ascii_digit());
        self.word.set_child(Some(&gtk::Label::builder().label(t("“{word}” in the text").replace("{word}", &q)).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).build()));
        self.word.set_visible(wordy);
        *self.keys.borrow_mut() = keys;
    }

    /// The topic rows: a check box each, ticked when that topic is on the map.
    fn wire_rows(&self) {
        let Some(f) = self.list.factory().and_downcast::<gtk::SignalListItemFactory>() else { return };
        let w = self.me.borrow().clone();
        f.connect_setup(move |_, item| {
            let Some(item) = item.downcast_ref::<gtk::ListItem>() else { return };
            let cb = gtk::CheckButton::new();
            let w = w.clone();
            cb.connect_toggled(move |cb| {
                let Some(v) = w.upgrade() else { return };
                if v.filling.get() {
                    return;
                }
                v.toggle_topic(&cb.widget_name(), cb.is_active());
            });
            item.set_child(Some(&cb));
        });
        let w = self.me.borrow().clone();
        f.connect_bind(move |_, item| {
            let (Some(item), Some(v)) = (item.downcast_ref::<gtk::ListItem>(), w.upgrade()) else { return };
            let (Some(cb), Some(key)) = (item.child().and_downcast::<gtk::CheckButton>(), item.item().and_downcast::<gtk::StringObject>()) else { return };
            let key = key.string().to_string();
            let on = v.is_on(&key, &v.source_name());
            v.filling.set(true);
            cb.set_label(Some(&named(&key)));
            cb.set_widget_name(&key);
            cb.set_active(on);
            v.filling.set(false);
        });
    }

    /// The reader's saved themes, each with a switch, share and delete.
    pub fn fill_own(&self) {
        while let Some(c) = self.own_list.first_child() {
            self.own_list.remove(&c);
        }
        let own = load_themes();
        for th in &own {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
            let on = self.is_on(&th.name, OWN);
            let cb = gtk::CheckButton::builder().label(format!("{} · {}", th.name, th.refs.len())).active(on).hexpand(true).build();
            if !th.source.is_empty() {
                cb.set_tooltip_text(Some(&th.source));
            }
            let share = gtk::Button::builder().icon_name("document-save-as-symbolic").tooltip_text(t("Save a copy to share").as_str()).css_classes(["flat"]).build();
            let del = gtk::Button::builder().icon_name("user-trash-symbolic").tooltip_text(t("Delete").as_str()).css_classes(["flat"]).build();
            row.append(&cb);
            row.append(&share);
            row.append(&del);
            let (w, mine) = (self.me.borrow().clone(), th.clone());
            cb.connect_toggled(move |cb| {
                if let Some(v) = w.upgrade() {
                    v.toggle_own(&mine, cb.is_active());
                }
            });
            let (w, mine) = (self.me.borrow().clone(), th.clone());
            share.connect_clicked(move |b| {
                if let Some(v) = w.upgrade() {
                    v.export_dialog(b.upcast_ref(), &mine);
                }
            });
            let (w, mine) = (self.me.borrow().clone(), th.clone());
            del.connect_clicked(move |_| {
                let (w, mine) = (w.clone(), mine.clone());
                // the list is rebuilt, so not from inside the button's own handler
                glib::idle_add_local_once(move || {
                    if let Some(v) = w.upgrade() {
                        v.delete_own(&mine);
                    }
                });
            });
            self.own_list.append(&row);
            if let Some(r) = self.own_list.last_child().and_downcast::<gtk::ListBoxRow>() {
                r.set_widget_name(&th.name);
                r.set_activatable(false);
                r.set_focusable(false);
            }
        }
        self.own_list.set_visible(!own.is_empty());
        *self.own.borrow_mut() = own;
    }

    /// Save a theme (replacing one of the same name), list it and show it.
    pub fn add_own(&self, t: OwnTheme) -> Result<(), String> {
        if t.name.trim().is_empty() {
            return Err(crate::i18n::t("Give the theme a name."));
        }
        if t.refs.is_empty() {
            return Err(crate::i18n::t("No verses found. Write them like Ps 82:1 or John 3:16."));
        }
        save_theme(&t).map_err(|e| e.to_string())?;
        self.toggle_own(&t, true);
        self.fill_own();
        self.said.set_text(&format!("{} · {}", t.name, crate::i18n::t("saved")));
        Ok(())
    }

    /// Read a shared .json theme and add it.
    pub fn import_file(&self, path: &std::path::Path) -> Result<OwnTheme, String> {
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let t = OwnTheme::from_json(&text)?;
        self.add_own(t.clone())?;
        Ok(t)
    }

    /// Take a theme off the map and out of the list.
    pub fn delete_own(&self, t: &OwnTheme) {
        let _ = delete_theme(t);
        self.toggle_own(t, false);
        self.fill_own();
    }

    pub fn new_theme_dialog(&self, parent: &gtk::Widget) {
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
                v.said.set_text(&e);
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
                v.said.set_text(&format!("{}: {e}", crate::i18n::t("Couldn't import")));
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
                Ok(()) => v.said.set_text(&format!("{} {}", crate::i18n::t("Saved to"), p.display())),
                Err(e) => v.said.set_text(&e.to_string()),
            }
        });
    }

    /// Fetch a topical index from CrossWire and install it, off the main thread.
    fn download_topical(&self, name: &'static str, asked: gtk::Button) {
        self.said.set_text(&crate::i18n::t("Downloading…"));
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
                    v.said.set_text("");
                    v.ctx.rescan();
                    v.fill();
                }
                Ok(Err(e)) => v.said.set_text(&crate::ctx::download_error(&e.to_string())),
                Err(_) => v.said.set_text(&crate::i18n::t("Couldn't download.")),
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headings_in_capitals_read_as_names_and_the_nearest_come_first() {
        assert_eq!(named("ABEL-BETH-MAACHAH"), "Abel-Beth-Maachah");
        assert_eq!(named("SONS OF GOD"), "Sons of God");
        assert_eq!(named("ABRAHAM'S BOSOM"), "Abraham's Bosom");
        assert_eq!(named("Divine council"), "Divine council");
        assert_eq!(matching(["FALSE SHEPHERDS", "SHEEP", "SHEPHERD", "ADAM"].into_iter(), "shep"), ["SHEPHERD", "FALSE SHEPHERDS"]);
        assert_eq!(matching(["B", "A"].into_iter(), " ").len(), 2, "all, while nothing's typed");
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
}
