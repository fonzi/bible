//! The Bible reader: passage and version pickers, parallel versions, highlights,
//! Markdown notes and a study panel that follows the selected verse.

use crate::ctx::{sidebar_button, Ctx, Section};
use crate::render::{long_markup, spans_to_markup, verse_number, Style};
use adw::prelude::*;
use bible_core::notes::ChapterNotes;
use bible_core::{v11n, Ref};
use bible_step::{Interlinear, Pack, Word};
use bible_sword::{Kind, Module};
use gtk::{gdk, glib};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::sync::Arc;

mod beside;
mod build;
mod fathers;
mod find;
mod interlinear;
mod intro;
mod place;
mod point;
mod signals;
mod panel;
mod study;
mod tabs;
mod studies;
#[cfg(test)]
mod elsewhere;
#[cfg(test)]
mod keeps;

struct State {
    book: String,
    chapter: u16,
    sel: u16,
    notes: ChapterNotes,
    verses: Vec<u16>,
}

pub struct Reader {
    ctx: Rc<Ctx>,
    /// when a link in the text was last activated, so the verse menu stays shut
    link_at: Cell<Option<std::time::Instant>>,
    /// the word a click was on, and how far along its verse
    pressed: RefCell<Option<(String, i32)>>,
    find: find::Find,
    /// Find has marked words in the text
    painted: Cell<bool>,
    root: adw::OverlaySplitView,
    split: adw::OverlaySplitView,
    passage_btn: gtk::MenuButton,
    verse_btn: gtk::MenuButton,
    verse_flow: gtk::FlowBox,
    nav_box: gtk::Box,
    panel_toggle: gtk::ToggleButton,
    plus_box: gtk::Box,
    passage_popover: gtk::Popover,
    book_list: gtk::ListBox,
    chapter_box: gtk::FlowBox,
    picker_stack: gtk::Stack,
    picker_book_title: gtk::Label,
    version_dd: gtk::DropDown,
    versions: RefCell<Vec<String>>,
    version_notes: Rc<RefCell<Vec<String>>>,
    par_toggle: gtk::ToggleButton,
    par_dd: gtk::DropDown,
    clamp: adw::Clamp,
    list: gtk::ListBox,
    scroller: gtk::ScrolledWindow,
    /// the chapter's name, kept at the top while reading further down
    content_stack: gtk::Stack,
    /// the headings over the versions side by side
    beside_bar: gtk::Box,
    beside_clamp: adw::Clamp,
    /// they stand one under another
    piled: Cell<bool>,
    /// ticked in the menu, for when it closes
    besides_picked: RefCell<Option<Vec<String>>>,
    besides_open: Cell<bool>,
    heads_stale: Cell<bool>,
    tip: gtk::Revealer,
    // study panel
    /// the panel's sections (Commentary, Notes, Cross-references, Map), any number on
    panel_stack: Rc<crate::sections::Sections>,
    fathers: Rc<fathers::FathersPanel>,
    xref_list: gtk::ListBox,
    xref_more: gtk::Button,
    xref_none: gtk::Label,
    /// how many of the verse's cross-references show: a few, or all
    xref_all: Cell<bool>,
    panel_ref: gtk::Label,
    away: gtk::Revealer,
    away_text: gtk::Label,
    away_jump: gtk::Button,
    map: Rc<crate::map::MapView>,
    /// the map on an introduction page (kept alive while the page shows)
    intro_map: RefCell<Option<Rc<crate::map::MapView>>>,
    com_dd: gtk::DropDown,
    coms: RefCell<Vec<String>>,
    com_ref: gtk::Label,
    com_text: gtk::Label,
    /// "MHCC has no part of its own on verse 16", over the text
    com_none: gtk::Label,
    /// counts the commentary's moves to a verse: only the last one counts
    com_turn: Cell<u32>,
    com_stack: gtk::Stack,
    note_ref: gtk::Label,
    note_view: gtk::TextView,
    /// styles the editor as you type
    note_bar: Rc<crate::note_format::Bar>,
    note_files: gtk::Button,
    note_status: gtk::Label,
    hl_box: gtk::Box,
    // interlinear
    il_toggle: gtk::ToggleButton,
    /// study mode, what was open before it, and a scroll waiting to be followed
    follow_pending: Cell<bool>,
    /// the passage button's names: full, and short for a narrow window
    passage_names: RefCell<(String, String)>,
    /// previous and next chapter, hidden in a narrow window
    arrows: [gtk::Button; 2],
    /// set when you scroll (not when the app does): only then does the
    /// panel follow the page
    user_scrolled: Cell<bool>,
    /// The chapter on the page, and which redrawing of it finds its place.
    rendered: RefCell<(String, u16)>,
    place_turn: Cell<u32>,
    /// the last of those that arrived: until then the page isn't anywhere yet
    settled: Cell<u32>,
    /// which going-somewhere the keyboard is on its way after
    landing: Cell<u32>,
    /// the page has been on screen: its passage is one you were at
    seen: Cell<bool>,
    /// the width the tabs were last fitted to
    tabs_wide: Cell<i32>,
    /// the verse you opened or picked yourself, wherever you've scrolled to
    picked: Cell<u16>,
    /// the verse the keyboard was on when it last left the text
    key_row: glib::WeakRef<gtk::Widget>,
    /// what the whole header needs, while it's folded down to fit
    squeezed: Cell<Option<i32>>,
    /// the window's narrow layout (half a screen)
    narrow_layout: Cell<bool>,
    /// when you last flicked the page
    flick: Cell<Option<std::time::Instant>>,
    /// whether the side panel's opening state has been set from the library yet
    panel_decided: Cell<bool>,
    listen_toggle: gtk::ToggleButton,
    player: Rc<crate::audio::Player>,
    il_revealer: gtk::Revealer,
    /// the text and the Original pane, side by side (or stacked when narrow)
    /// the window is narrow: the header leaves the verse button out
    narrow: Cell<bool>,
    il_title: gtk::Label,
    il_sub: gtk::Label,
    il_flow: gtk::FlowBox,
    il_stack: gtk::Stack,
    il_missing: adw::StatusPage,
    il_dl_btn: gtk::Button,
    il_progress: gtk::ProgressBar,
    side_was: Cell<bool>,
    /// the window's resize signal is connected (once, when first shown)
    fit_hooked: Cell<bool>,
    // words tab
    w_stack: gtk::Stack,
    w_lemma: gtk::Label,
    w_sub: gtk::Label,
    w_form: gtk::Label,
    w_gloss: gtk::Label,
    w_def: gtk::Label,
    w_dicts: gtk::Box,
    w_query: RefCell<String>,
    me: RefCell<Weak<Reader>>,
    state: RefCell<State>,
    /// the rows under the header: tabs, then the trail
    under: build::UnderHeader,
    tabs: RefCell<crate::tabs::Tabs>,
    loading_note: Cell<bool>,
    save_gen: Cell<u64>,
    /// the menu open on the page, and whether the page waits for it to
    /// close to be drawn again
    menu: glib::WeakRef<gtk::Popover>,
    redraw: Cell<bool>,
    /// you've scrolled since a verse was last picked or opened
    read_on: Cell<bool>,
    /// the verse whose note is in the editor, and the one whose note waits
    /// to be saved: (book, chapter, verse)
    note_at: RefCell<Option<(String, u16, u16)>>,
    note_waits: RefCell<Option<(String, u16, u16)>>,
    /// that note as last read or saved, to see what changed elsewhere since
    note_had: RefCell<String>,
    /// notes the disk refused, kept until it takes them
    unsaved: RefCell<Vec<Unsaved>>,
    filling: Cell<bool>,
}

/// Where a part-verse highlight falls in this version's text: at its saved offsets if the
/// words are still there, otherwise wherever its words occur; None if they don't.
fn locate(plain: &str, r: &bible_core::notes::RangeHighlight) -> Option<(usize, usize)> {
    let chars: Vec<char> = plain.chars().collect();
    if r.to <= chars.len() {
        let here: String = chars[r.from..r.to].iter().collect();
        if r.text.is_empty() || here == r.text || here.replace('"', "'") == r.text {
            return Some((r.from, r.to));
        }
    }
    if r.text.is_empty() {
        return None;
    }
    // 0.19 wrote double quotes as single ones
    let byte = plain.find(&r.text).or_else(|| plain.replace('"', "'").find(&r.text))?;
    let from = plain[..byte].chars().count();
    Some((from, from + r.text.chars().count()))
}

/// Where a character of a verse's label is in the verse's plain text.
/// `prefix` is what the label has before the verse (its number; negative
/// when the first letter is drawn as a separate initial). Footnote marks,
/// between thin spaces, are in the label only.
fn plain_offset(shown: &str, prefix: isize, at: usize, plain: &str) -> usize {
    // (the verse's first letter, drawn as an initial, goes with its word)
    if prefix < 0 && at == 0 {
        return 0;
    }
    let skip = prefix.max(0) as usize;
    let mut mark = false;
    let marks = shown
        .chars()
        .take(at)
        .skip(skip)
        .filter(|c| {
            let thin = *c == '\u{2009}';
            let was = mark;
            mark ^= thin;
            thin || was
        })
        .count();
    (at as isize - prefix - marks as isize).clamp(0, plain.chars().count() as isize) as usize
}

/// A note that couldn't be saved: its verse, its words, and what the file
/// had when it was last read.
struct Unsaved {
    at: (String, u16, u16),
    text: String,
    had: String,
}

/// Who a verse names, up to six, the one pressed first: this Ruth, and not
/// another of the name.
fn named_in(book: &str, chapter: u16, v: u16, pressed: Option<&str>) -> Vec<(usize, String)> {
    let all = bible_core::people::people();
    let mut named: Vec<usize> = all.in_verse(book, chapter, v).iter().copied().filter(|i| all.list[*i].kind != bible_core::people::Kind::God).collect();
    named.sort_by_key(|i| !pressed.is_some_and(|w| all.list[*i].name == w || all.list[*i].also.iter().any(|a| a == w)));
    named.into_iter().take(6).map(|i| (i, all.list[i].name.clone())).collect()
}

/// Close a popover and detach it from its parent before that parent can be destroyed.
fn close_popover(p: &gtk::Popover) {
    p.popdown();
    if p.parent().is_some() {
        p.unparent();
    }
}

fn icon_button(icon: &str, tip: &str) -> gtk::Button {
    let b = gtk::Button::from_icon_name(icon);
    b.set_tooltip_text(Some(tip));
    b
}

/// Marks a chapter or verse in its menu as the one you're at. Never flat and
/// suggested both: that's the accent's white words on no background, and by
/// day the number couldn't be seen.
fn you_are_here(b: &gtk::Button, here: bool) {
    b.set_css_classes(if here { &["suggested-action"] } else { &["flat"] });
}

impl Reader {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<Reader> {
        let build::Header { header, prev, next, passage_btn, passage_popover, version_dd, version_notes, title_box, verse_btn, verse_flow, verse_pop, panel_toggle, par_toggle, par_dd, il_toggle, plus_box, listen_toggle, present_b, arcs_b, export_b, copy_ch_b, more_pop, player } = build::header(ctx);
        let build::Picker { picker_stack, go_entry, book_list, chapter_box, back, picker_book_title } = build::picker(&passage_popover);
        let build::Text { list, clamp, tip_label, tip_btn, tip_close, tip, scroller, empty_btn, content_stack, beside_bar, beside_clamp } = build::text(&player);
        let interlinear::Pane { il_title, il_sub, il_prev, il_next, il_flow, il_missing, il_dl_btn, il_progress, il_stack, il_box, il_revealer } = interlinear::pane();
        // the Original goes under the text, at every width
        let main_area = gtk::Box::new(gtk::Orientation::Vertical, 0);
        content_stack.set_hexpand(true);
        content_stack.set_vexpand(true);
        main_area.append(&content_stack);
        main_area.append(&il_revealer);

        let build::StudyPanel { panel_stack, fathers, xref_list, xref_more, xref_none, panel_ref, away, away_text, away_jump, com_dd, com_ref, com_text, com_none, com_get, com_stack, note_ref, hl_box, note_view, note_bar, note_files, note_status, w_lemma, w_sub, w_form, w_gloss, w_def, w_dicts, w_search, w_stack, map, split, under, width_sense } = build::study_panel(ctx, build::PanelParts { header: header.clone(), il_box: il_box.clone(), il_stack: il_stack.clone(), il_toggle: il_toggle.clone(), panel_toggle: panel_toggle.clone(), arcs_b: arcs_b.clone(), main_area: main_area.clone(), player: player.clone() });
        let root = split.clone();

        let cfg = ctx.config.borrow();
        let state = State {
            book: cfg.book.clone(),
            chapter: cfg.chapter.max(1),
            sel: 0,
            notes: ChapterNotes::default(),
            verses: vec![],
        };
        drop(cfg);

        let r = Rc::new(Reader {
            ctx: ctx.clone(),
            link_at: Cell::new(None),
            pressed: RefCell::new(None),
            find: find::Find::new(),
            painted: Cell::new(false),
            root,
            split,
            passage_btn,
            verse_btn: verse_btn.clone(),
            verse_flow,
            nav_box: title_box.clone(),
            panel_toggle: panel_toggle.clone(),
            plus_box,
            passage_popover,
            book_list,
            chapter_box,
            picker_stack,
            picker_book_title,
            version_dd,
            versions: RefCell::new(vec![]),
            version_notes,
            par_toggle,
            par_dd,
            clamp,
            list,
            scroller,
            content_stack,
            beside_bar,
            beside_clamp,
            piled: Cell::new(false),
            besides_picked: RefCell::default(),
            besides_open: Cell::default(),
            heads_stale: Cell::default(),
            tip,
            panel_stack,
            fathers,
            xref_list,
            xref_more,
            xref_none,
            xref_all: Cell::new(false),
            panel_ref,
            away,
            away_text,
            away_jump,
            map,
            intro_map: RefCell::new(None),
            com_dd,
            coms: RefCell::new(vec![]),
            com_ref,
            com_text,
            com_none,
            com_turn: Cell::new(0),
            com_stack,
            note_ref,
            note_view,
            note_bar,
            note_files: note_files.clone(),
            note_status,
            hl_box,
            il_toggle: il_toggle.clone(),
            listen_toggle: listen_toggle.clone(),
            player: player.clone(),
            il_revealer,
            narrow: Cell::new(false),
            il_title,
            il_sub,
            il_flow,
            il_stack,
            il_missing,
            il_dl_btn: il_dl_btn.clone(),
            il_progress,
            side_was: Cell::new(false),
            fit_hooked: Cell::new(false),
            follow_pending: Cell::new(false),
            passage_names: RefCell::default(),
            arrows: [prev.clone(), next.clone()],
            user_scrolled: Cell::new(false),
            rendered: Default::default(),
            place_turn: Cell::new(0),
            settled: Cell::new(0),
            landing: Cell::new(0),
            seen: Cell::new(false),
            tabs_wide: Cell::new(0),
            picked: Cell::new(0),
            key_row: glib::WeakRef::new(),
            squeezed: Cell::new(None),
            narrow_layout: Cell::new(false),
            flick: Cell::new(None),
            panel_decided: Cell::new(false),
            w_stack,
            w_lemma,
            w_sub,
            w_form,
            w_gloss,
            w_def,
            w_dicts,
            w_query: RefCell::new(String::new()),
            me: RefCell::new(Weak::new()),
            state: RefCell::new(state),
            under,
            tabs: RefCell::new({
                let c = ctx.config.borrow();
                crate::tabs::Tabs::new(c.tabs.clone(), c.active_tab)
            }),
            loading_note: Cell::new(false),
            save_gen: Cell::new(0),
            menu: glib::WeakRef::new(),
            redraw: Cell::new(false),
            read_on: Cell::new(false),
            note_at: RefCell::new(None),
            note_waits: RefCell::new(None),
            note_had: RefCell::default(),
            unsaved: RefCell::default(),
            filling: Cell::new(false),
        });

        r.wire_study();
        r.restore_front();
        r.wire_tabs();
        r.wire_studies();
        {
            let k = gtk::EventControllerFocus::new();
            let w = Rc::downgrade(&r);
            k.connect_leave(move |_| {
                if let Some(r) = w.upgrade() {
                    r.key_row.set(r.list.focus_child().as_ref());
                }
            });
            r.list.add_controller(k);
        }
        // the panel shows while any section is on; closing it (or a narrow
        // window's overlay) switches them off, opening brings the last back
        {
            let t = r.panel_toggle.clone();
            let s = Rc::downgrade(&r.panel_stack);
            r.panel_stack.connect_changed(move || {
                if let Some(s) = s.upgrade() {
                    if t.is_active() != s.any_on() {
                        t.set_active(s.any_on());
                    }
                }
            });
            let w = Rc::downgrade(&r);
            r.panel_toggle.connect_active_notify(move |t| {
                if let Some(r) = w.upgrade() {
                    r.panel_stack.set_open(t.is_active());
                    r.update_panel();
                }
            });
            r.panel_stack.set_open(r.panel_toggle.is_active());
            // whatever made it so: laid out past the window's edge, make it
            // fit. Nothing out there can be clicked, the X least of all
            let w = Rc::downgrade(&r);
            width_sense.connect_resize(move |_, _, _| {
                let w = w.clone();
                glib::idle_add_local_once(move || {
                    if let Some(r) = w.upgrade() {
                        if r.past_the_edge() {
                            r.fit_width();
                        }
                    }
                });
            });
            // Cross-references switched on beside another section: the links
            // of the verse the panel is on already, not "pick a verse"
            let (w, on, com) = (Rc::downgrade(&r), Cell::new(r.panel_stack.is_on("xrefs")), Cell::new(r.panel_stack.is_on("commentary")));
            r.panel_stack.connect_changed(move || {
                if let Some(r) = w.upgrade() {
                    r.fit_soon();
                    // and the commentary, laid out only now, at your verse
                    if !com.replace(r.panel_stack.is_on("commentary")) && r.panel_stack.is_on("commentary") {
                        let v = r.state.borrow().sel;
                        r.com_to_verse(v.max(1));
                    }
                    r.fill_fathers();
                    if !on.replace(r.panel_stack.is_on("xrefs")) && r.panel_stack.is_on("xrefs") {
                        r.fill_xrefs();
                    }
                }
            });
            let w = Rc::downgrade(&r);
            r.xref_more.connect_clicked(move |_| {
                if let Some(r) = w.upgrade() {
                    r.xref_all.set(!r.xref_all.get());
                    r.fill_xrefs();
                }
            });
        }
        r.wire_place();
        signals::connect(r, ctx, signals::Controls { arcs_b, back, com_get, copy_ch_b, empty_btn, export_b, go_entry, il_dl_btn, il_next, il_prev, il_toggle, more_pop, next, present_b, prev, tip_btn, tip_close, tip_label, verse_pop, w_search })
    }

    fn primary(&self) -> Option<Arc<Module>> {
        self.ctx.bible()
    }

    fn parallel(&self) -> Option<Arc<Module>> {
        if !self.par_toggle.is_active() {
            return None;
        }
        let name = self.ctx.config.borrow().parallel.clone();
        let lib = self.ctx.lib();
        lib.get(&name).filter(|m| m.is_readable())
    }

    fn commentary(&self) -> Option<Arc<Module>> {
        commentary_module(&self.ctx)
    }

    /// The first time the library is read, the side panel opens only if
    /// there's a commentary to show in it, so an empty "No commentaries"
    /// panel never takes the text's room. After that it's the reader's to
    /// open and close.
    fn start_panel(&self, have_commentary: bool) {
        if !self.panel_decided.replace(true) {
            // two Bibles side by side need its room
            let (was, on) = { let c = self.ctx.config.borrow(); (c.side_panel, c.side_panel_on.clone()) };
            // on what it was on: your notes need no commentary
            let other = !on.is_empty() && on != "commentary";
            if was && other {
                self.panel_stack.set_visible_child_name(&on);
            }
            self.panel_toggle.set_active(was && (have_commentary || other) && !self.par_toggle.is_active());
        }
    }

    /// αא is in the header once there's Greek or Hebrew to show; until then
    /// it's in the ⋮ menu, by name, with where to get it.
    fn show_original_button(&self) {
        let have = bible_step::is_installed(bible_step::Pack::GreekNt) || bible_step::is_installed(bible_step::Pack::HebrewOt);
        self.il_toggle.set_visible(have || self.il_toggle.is_active());
        if let Some(b) = self.more_box().and_then(|m| crate::ctx::find_named(m.upcast_ref(), "original-menu")) {
            b.set_visible(!have);
        }
    }

    fn fill_versions(&self) {
        self.show_original_button();
        self.filling.set(true);
        let lib = self.ctx.lib();
        let bibles: Vec<Arc<Module>> = lib
            .of_kind(Kind::Bible)
            .into_iter()
            .filter(|m| m.is_readable())
            .collect();
        let names: Vec<String> = bibles.iter().map(|m| m.name.clone()).collect();
        let labels: Vec<String> = crate::ctx::module_labels(&bibles);
        let lab: Vec<&str> = labels.iter().map(|s| s.as_str()).collect();
        *self.version_notes.borrow_mut() = bibles.iter().map(|m| version_note(m)).collect();
        let model = gtk::StringList::new(&lab);
        self.version_dd.set_model(Some(&model));
        self.par_dd.set_model(Some(&gtk::StringList::new(&lab)));
        let cfg = self.ctx.config.borrow().clone();
        let cur = self.primary().map(|m| m.name.clone()).unwrap_or_default();
        if let Some(i) = names.iter().position(|n| *n == cur) {
            self.version_dd.set_selected(i as u32);
        }
        let par = if names.contains(&cfg.parallel) {
            cfg.parallel.clone()
        } else {
            names
                .iter()
                .find(|n| **n != cur)
                .cloned()
                .unwrap_or_default()
        };
        if let Some(i) = names.iter().position(|n| *n == par) {
            self.par_dd.set_selected(i as u32);
            self.ctx.config.borrow_mut().parallel = par;
        }
        self.par_toggle.set_sensitive(names.len() > 1);
        let have_bibles = !names.is_empty();
        *self.versions.borrow_mut() = names;

        let coms: Vec<Arc<Module>> = lib
            .of_kind(Kind::Commentary)
            .into_iter()
            .filter(|m| m.is_readable())
            .collect();
        let cl: Vec<String> = coms.iter().map(|m| m.description()).collect();
        let clr: Vec<&str> = cl.iter().map(|s| s.as_str()).collect();
        self.com_dd.set_model(Some(&gtk::StringList::new(&clr)));
        let curc = self
            .commentary()
            .map(|m| m.name.clone())
            .unwrap_or_default();
        let cnames: Vec<String> = coms.iter().map(|m| m.name.clone()).collect();
        if let Some(i) = cnames.iter().position(|n| *n == curc) {
            self.com_dd.set_selected(i as u32);
        }
        self.com_stack
            .set_visible_child_name(if cnames.is_empty() { "none" } else { "text" });
        let show_tip = cnames.is_empty()
            && cfg.feature_tips
            && !cfg.dismissed_tips.iter().any(|t| t == "commentary")
            && have_bibles;
        self.tip.set_reveal_child(show_tip);
        self.start_panel(!cnames.is_empty());
        *self.coms.borrow_mut() = cnames;
        self.filling.set(false);
    }

    fn fill_books(&self) {
        while let Some(c) = self.book_list.first_child() {
            self.book_list.remove(&c);
        }
        let Some(m) = self.primary() else { return };
        let apoc = self.ctx.config.borrow().show_apocrypha;
        let sys = m.versification();
        let mut last_testament = 0;
        let books = m.books();
        for osis in &books {
            if !apoc && v11n::is_apocrypha(osis) {
                continue;
            }
            let idx = sys.book_index(osis).unwrap_or(0);
            let testament = if v11n::is_apocrypha(osis) {
                3
            } else if idx < sys.ot_books {
                1
            } else {
                2
            };
            if testament != last_testament {
                let h = gtk::Label::new(Some(crate::i18n::ts(match testament {
                    1 => "Old Testament",
                    2 => "New Testament",
                    _ => "Apocrypha",
                })));
                h.add_css_class("dim-label");
                h.add_css_class("caption-heading");
                h.set_xalign(0.0);
                h.set_margin_top(8);
                h.set_margin_start(6);
                let row = gtk::ListBoxRow::new();
                row.set_child(Some(&h));
                row.set_activatable(false);
                row.set_selectable(false);
                self.book_list.append(&row);
                last_testament = testament;
            }
            let name = sys
                .book(osis)
                .map(|b| Ref::new(&b.osis, 1, 0).book_name())
                .unwrap_or_else(|| osis.clone());
            // (the row has its name: as text in a menu, every book was read out
            // when it opened)
            let l = gtk::Label::builder().label(&name).xalign(0.0).accessible_role(gtk::AccessibleRole::Presentation).build();
            let row = gtk::ListBoxRow::new();
            row.update_property(&[gtk::accessible::Property::Label(&name)]);
            row.set_widget_name(osis);
            row.set_child(Some(&l));
            self.book_list.append(&row);
        }
        // keep the current book valid for this module
        let cur = self.state.borrow().book.clone();
        if !books.contains(&cur) {
            if let Some(first) = books
                .iter()
                .find(|b| *b == "John")
                .or(books.iter().find(|b| *b == "Matt"))
                .or(books.first())
            {
                let mut st = self.state.borrow_mut();
                st.book = first.clone();
                st.chapter = 1;
            }
        }
    }

    /// The book list opens on the book you're in, not at Genesis.
    fn show_my_book(&self) {
        let book = self.state.borrow().book.clone();
        let mut i = 0;
        while let Some(row) = self.book_list.row_at_index(i) {
            if row.widget_name() == book.as_str() {
                self.book_list.select_row(Some(&row));
                let (list, tries) = (self.book_list.clone(), Cell::new(0));
                // once the menu has its size, however long that takes
                glib::timeout_add_local(std::time::Duration::from_millis(15), move || {
                    tries.set(tries.get() + 1);
                    let at = row.compute_point(&list, &gtk::graphene::Point::new(0.0, 0.0)).filter(|_| row.height() > 0 && row.is_mapped());
                    let (Some(at), Some(adj)) = (at, list.adjustment().filter(|a| a.page_size() > 1.0)) else {
                        return if tries.get() < 200 { glib::ControlFlow::Continue } else { glib::ControlFlow::Break };
                    };
                    let to = (at.y() as f64 - (adj.page_size() - row.height() as f64) / 2.0).clamp(0.0, (adj.upper() - adj.page_size()).max(0.0));
                    adj.set_value(to);
                    if (adj.value() - to).abs() < 1.0 && tries.get() > 2 { glib::ControlFlow::Break } else { glib::ControlFlow::Continue }
                });
                return;
            }
            i += 1;
        }
    }

    fn show_chapters(&self, osis: &str) {
        let Some(m) = self.primary() else { return };
        let Some(b) = m.versification().book(osis) else {
            return;
        };
        while let Some(c) = self.chapter_box.first_child() {
            self.chapter_box.remove(&c);
        }
        self.picker_book_title.set_text(&Ref::new(&b.osis, 1, 0).book_name());
        let intro = gtk::Button::with_label(crate::i18n::t("Intro").as_str());
        intro.add_css_class("flat");
        intro.set_tooltip_text(Some(crate::i18n::t("Introduction to the book").as_str()));
        {
            let osis = osis.to_string();
            let pop = self.passage_popover.clone();
            let ctx = self.ctx.clone();
            intro.connect_clicked(move |_| {
                pop.popdown();
                ctx.move_to(&Ref::new(&osis, 0, 0));
            });
        }
        self.chapter_box.insert(&intro, -1);
        for c in 1..=b.chapters() {
            let btn = gtk::Button::with_label(&c.to_string());
            let here = self.state.borrow();
            you_are_here(&btn, here.book == osis && here.chapter == c);
            drop(here);
            let osis = osis.to_string();
            let pop = self.passage_popover.clone();
            let ctx = self.ctx.clone();
            btn.connect_clicked(move |_| {
                pop.popdown();
                ctx.move_to(&Ref::new(&osis, c, 0));
            });
            self.chapter_box.insert(&btn, -1);
        }
        self.picker_stack.set_visible_child_name("chapters");
    }

    /// A step you take yourself, by a menu, a link or a click: into the
    /// trail. Scrolling moves the verse you're at, and isn't one. Where you
    /// left off last time, or were when you cleared the trail, begins it.
    fn step_to(&self, to: &Ref) {
        if to.chapter == 0 {
            return;
        }
        let here = {
            let st = self.state.borrow();
            Ref::new(&st.book, st.chapter, self.picked.get())
        };
        if self.ctx.trail.borrow().items().is_empty() && self.seen.get() && here.chapter > 0 && here != *to {
            self.ctx.trail.borrow_mut().push(&here);
        }
        self.picked.set(to.verse);
        self.ctx.push_trail(to);
    }

    /// A verse picked in the open chapter.
    fn step_to_verse(&self, v: u16) {
        let to = {
            let st = self.state.borrow();
            Ref::new(&st.book, st.chapter, v)
        };
        self.step_to(&to);
    }

    pub fn open(&self, r: &Ref) {
        // "Exodus 99" isn't a page: it says how many there are, and you stay
        let there = self.primary().and_then(|m| m.versification().book(&r.book).map(|b| (b.chapters(), b.verses.get(r.chapter.max(1) as usize - 1).copied().unwrap_or(0))));
        if let Some((chapters, _)) = there.filter(|(n, _)| r.chapter > *n) {
            let name = r.book_name();
            return self.ctx.toast(&if chapters == 1 { format!("{name} {}", crate::i18n::t("has one chapter")) } else { format!("{name} {} {chapters} {}", crate::i18n::t("has"), crate::i18n::t("chapters")) });
        }
        let mut r = r.clone();
        if let Some((_, verses)) = there.filter(|(_, n)| r.chapter > 0 && *n > 0 && r.verse > *n) {
            self.ctx.toast(&format!("{} {} {} {verses} {}", r.book_name(), r.chapter, crate::i18n::t("has"), crate::i18n::t("verses")));
            r.verse = 0;
        }
        let r = &r;
        self.step_to(r);
        // Back: to the verse you came to; and in a chapter opened whole, to
        // the one you'd read to there
        let mut to = r.clone();
        if let Some(v) = (self.ctx.back.replace(false) && r.verse == 0).then(|| self.ctx.left_at.borrow().get(&(r.book.clone(), r.chapter)).copied()).flatten() {
            to.verse = v;
        }
        let r = &to;
        self.open_quietly(r);
        self.land();
    }

    /// After going somewhere: the keyboard is on the verse, or the chapter's
    /// first, whatever was pressed to come here (a chip that's gone since, a
    /// menu that closed); and a screen reader hears where that is.
    pub(super) fn land(&self) {
        let turn = self.landing.get() + 1;
        self.landing.set(turn);
        // F6 pressed before it's done: the keyboard stays where that went
        let sent = self.ctx.sent.get();
        let (w, tries, steady) = (self.me.borrow().clone(), Cell::new(0), Cell::new((0, f64::NAN)));
        glib::timeout_add_local(std::time::Duration::from_millis(50), move || {
            let Some(r) = w.upgrade().filter(|r| r.landing.get() == turn && !r.user_scrolled.get()) else { return glib::ControlFlow::Break };
            tries.set(tries.get() + 1);
            if !r.root.is_mapped() || !r.seen.get() {
                return if tries.get() < 40 { glib::ControlFlow::Continue } else { glib::ControlFlow::Break };
            }
            // not before the page stands still with the verse in sight: the
            // focus would drag a page that's still being laid out
            let at = r.scroller.vadjustment().value();
            let (same, was) = steady.get();
            steady.set((if (at - was).abs() < 0.5 { same + 1 } else { 0 }, at));
            if (steady.get().0 < 2 || r.scroller.vadjustment().upper() <= 1.0) && tries.get() < 40 {
                return glib::ControlFlow::Continue;
            }
            r.landed(r.ctx.sent.get() != sent);
            glib::ControlFlow::Break
        });
    }

    fn landed(&self, left: bool) {
        let Some(win) = self.root.root().and_downcast::<gtk::Window>() else { return };
        // on an arrow, you're turning chapters; in a box or another
        // window's page, you're doing something else
        let busy = gtk::prelude::GtkWindowExt::focus(&win).is_some_and(|f| f.is_mapped() && (self.arrows.iter().any(|a| f == *a) || f.is::<gtk::Text>() || f.is::<gtk::TextView>() || f.ancestor(adw::Dialog::static_type()).is_some()));
        // read on into the next chapter, it's heard already: said as well, and
        // with the keyboard put on verse 1, two voices spoke at once
        if self.player.is_reading() {
            return;
        }
        if self.state.borrow().chapter > 0 {
            self.ctx.say(&self.passage_names.borrow().0.clone());
        }
        if !busy && !left && self.menu.upgrade().is_none() {
            self.hold_still();
            self.focus_text();
        }
    }

    /// Open a passage without adding it to the trail (a tab coming back to
    /// the front was there already).
    fn open_quietly(&self, r: &Ref) {
        // a note still waiting, while its verse is known
        self.flush_note();
        *self.ctx.here.borrow_mut() = Some(r.clone());
        {
            // the verse you'd read to: the one in the middle of the page, or,
            // if you haven't scrolled, the one the panel is on
            let (sel, at) = { let st = self.state.borrow(); (st.sel, (st.book.clone(), st.chapter)) };
            let scrolled = self.read_on.get() && self.scroller.is_mapped() && self.scroller.vadjustment().value() > 0.0;
            let v = if scrolled { self.reading_verse().unwrap_or(sel) } else { sel };
            let mut left = self.ctx.left_at.borrow_mut();
            if v > 0 {
                left.insert(at, v);
            } else {
                left.remove(&at);
            }
        }
        self.read_on.set(false);
        // the page before this one was scrolled, not this one: counted here,
        // you were at once on the new chapter's last verse
        self.user_scrolled.set(false);
        self.flick.set(None);
        self.away.set_reveal_child(false);
        {
            let mut st = self.state.borrow_mut();
            st.book = r.book.clone();
            st.chapter = r.chapter; // 0 = the book's introduction
            st.sel = r.verse;
        }
        self.picked.set(r.verse);
        {
            let mut c = self.ctx.config.borrow_mut();
            c.book = r.book.clone();
            c.chapter = r.chapter.max(1);
            c.verse = r.verse;
        }
        self.sync_tab();
        self.ctx.save_config();
        self.render();
        if r.verse > 0 {
            self.scroll_to_verse(r.verse);
        } else {
            self.scroller.vadjustment().set_value(0.0);
        }
    }

    fn step_chapter(&self, d: i32) {
        if let Some(t) = self.chapter_by(d) {
            self.open(&t);
        }
    }

    /// The chapter after this one (1) or before it (-1), into the next book.
    fn chapter_by(&self, d: i32) -> Option<Ref> {
        let m = self.primary()?;
        let sys = m.versification();
        let (book, ch) = {
            let st = self.state.borrow();
            (st.book.clone(), st.chapter)
        };
        let books = m.books();
        let apoc = self.ctx.config.borrow().show_apocrypha;
        let books: Vec<String> = books
            .into_iter()
            .filter(|b| apoc || !v11n::is_apocrypha(b))
            .collect();
        let bi = books.iter().position(|b| *b == book)?;
        let max = sys.book(&book).map(|b| b.chapters()).unwrap_or(1);
        if d > 0 && ch == 0 {
            Some(Ref::new(&book, 1, 0))
        } else if d > 0 {
            if ch < max {
                Some(Ref::new(&book, ch + 1, 0))
            } else {
                books.get(bi + 1).map(|b| Ref::new(b, 1, 0))
            }
        } else if ch > 1 {
            Some(Ref::new(&book, ch - 1, 0))
        } else if bi > 0 {
            let pb = &books[bi - 1];
            Some(Ref::new(
                pb,
                sys.book(pb).map(|b| b.chapters()).unwrap_or(1),
                0,
            ))
        } else {
            None
        }
    }

    fn dark(&self) -> bool {
        adw::StyleManager::default().is_dark()
    }

    /// Rebuild the verse list for the current chapter.
    pub fn render(&self) {
        self.redraw.set(false);
        self.drop_menu();
        *self.rendered.borrow_mut() = {
            let st = self.state.borrow();
            (st.book.clone(), st.chapter)
        };
        while let Some(c) = self.list.first_child() {
            self.list.remove(&c);
        }
        let Some(m) = self.primary() else {
            self.content_stack.set_visible_child_name("empty");
            self.nav_box.set_visible(false);
            self.par_toggle.set_visible(false);
            self.par_dd.set_visible(false);
            self.panel_toggle.set_sensitive(false);
            self.split.set_show_sidebar(false);
            return;
        };
        if !self.nav_box.is_visible() {
            self.nav_box.set_visible(true);
            self.par_toggle.set_visible(true);
            self.panel_toggle.set_sensitive(true);
            self.split.set_show_sidebar(true);
        }
        self.par_dd.set_visible(self.par_toggle.is_active());
        self.content_stack.set_visible_child_name("text");
        let (book, chapter) = {
            let st = self.state.borrow();
            (st.book.clone(), st.chapter)
        };
        if chapter == 0 {
            self.beside_clamp.set_visible(false);
            self.leave_find(); // no verses here to look in
            self.render_intro(&m, &book);
            return;
        }
        self.flush_note();
        let notes = self.ctx.notes().load(&book, chapter);
        let cfg = self.ctx.config.borrow().clone();
        let others = self.besides();
        self.piled.set(self.stands_under(others.len() + 1));
        let under = self.piled.get() && !others.is_empty();
        if !others.is_empty() {
            self.clamp.set_maximum_size(if under { 760 } else if others.len() > 1 { 1600 } else { 1200 });
        }
        self.head_besides(&m, &others, &book);
        let book_name = m
            .versification()
            .book(&book)
            .map(|b| Ref::new(&b.osis, 1, 0).named())
            .unwrap_or_else(|| book.clone());
        *self.passage_names.borrow_mut() = (format!("{book_name} {chapter}"), format!("{book} {chapter}"));
        self.show_passage_name();
        {
            let sel = self.state.borrow().sel;
            self.verse_btn.set_visible(!self.narrow.get());
            self.name_verse(sel);
        }
        let chapters = m
            .versification()
            .book(&book)
            .map(|b| b.chapters())
            .unwrap_or(1);
        self.player
            .set_chapter(&m.name, &book, chapter, chapters, !self.tip.reveals_child());
        let dark = self.dark();

        let hbox = gtk::Box::new(gtk::Orientation::Vertical, 2);
        if cfg.vintage {
            // a printed page: running head between rules, "CHAP. I." and a fleuron
            let head = gtk::Label::new(Some(&Ref::new(&book, 1, 0).book_name()));
            head.add_css_class("running-head");
            hbox.append(&head);
            let chap = gtk::Label::new(Some(&format!("Chap. {}.", roman(chapter))));
            chap.add_css_class("chapter-heading");
            chap.add_css_class("vintage-chapter");
            hbox.append(&chap);
            let orn = gtk::Label::new(Some("❦"));
            orn.add_css_class("fleuron");
            hbox.append(&orn);
        } else {
            let heading = gtk::Label::new(Some(&format!("{book_name} {chapter}")));
            heading.add_css_class("chapter-heading");
            heading.set_xalign(0.0);
            hbox.append(&heading);
        }
        // where this passage sits in history, linked to the timeline
        let tl = bible_core::timeline::timeline();
        if let Some((start, end)) = tl.when(&book, chapter) {
            let era = tl
                .era_at(start)
                .map(|e| format!(" · {}", crate::i18n::t(&e.title)))
                .unwrap_or_default();
            let when = crate::i18n::years(&bible_core::timeline::span(start, end, true));
            let btn = gtk::Button::new();
            let inner = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            inner.append(&gtk::Image::from_icon_name("document-open-recent-symbolic"));
            let l = gtk::Label::new(Some(&format!("{when}{era}")));
            inner.append(&l);
            btn.set_child(Some(&inner));
            btn.add_css_class("flat");
            btn.add_css_class("when-chip");
            btn.set_halign(gtk::Align::Start);
            btn.set_tooltip_text(Some(crate::i18n::t("See where this is on the timeline").as_str()));
            let ctx = self.ctx.clone();
            let label = format!("{book_name} {chapter}");
            btn.connect_clicked(move |_| ctx.open_time(start, end, &label));
            hbox.append(&btn);
        }
        let hrow = gtk::ListBoxRow::new();
        hrow.set_activatable(false);
        hrow.set_focusable(false);
        hrow.set_child(Some(&hbox));
        self.list.append(&hrow);
        let chapter_text = m.chapter(&book, chapter);
        let first_verse = chapter_text.first().map(|(v, _)| *v).unwrap_or(1);
        let mut verses = Vec::new();
        // one under another, each has its name before it
        let named = |name: &str, words: gtk::Widget| -> gtk::Widget {
            let b = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            // (a version without the verse still has a line's height)
            b.set_size_request(-1, 28);
            let l = gtk::Label::builder().label(name).css_classes(["dim-label", "caption-heading"]).valign(gtk::Align::Start).margin_top(7).xalign(0.0).width_request(64).max_width_chars(8).ellipsize(gtk::pango::EllipsizeMode::End).build();
            b.append(&l);
            words.set_hexpand(true);
            b.append(&words);
            b.upcast()
        };
        for (v, spans) in chapter_text {
            let hl = notes
                .highlights
                .get(&v)
                .and_then(|id| cfg.colour(id))
                .map(|c| c.hex.clone());
            // part-verse highlights follow their words, so they only show where those words occur
            let base_plain = spans_to_markup(
                &spans,
                &Style {
                    red_letters: false,
                    highlight: None,
                    dark,
                    ranges: &[],
                    module: &m.name,
                },
            )
            .2;
            let ranges: Vec<(usize, usize, String)> = notes
                .ranges_for(v)
                .filter_map(|r| {
                    let c = cfg.colour(&r.color)?;
                    let (f, t) = locate(&base_plain, r)?;
                    Some((f, t, c.hex.clone()))
                })
                .collect();
            let (body, titles, plain) = spans_to_markup(
                &spans,
                &Style {
                    red_letters: cfg.red_letters,
                    highlight: hl.as_deref(),
                    dark,
                    ranges: &ranges,
                    module: &m.name,
                },
            );
            for t in titles {
                let tl = gtk::Label::new(Some(&t));
                tl.add_css_class("verse-title");
                tl.set_xalign(0.0);
                tl.set_wrap(true);
                let tr = gtk::ListBoxRow::new();
                tr.set_activatable(false);
                tr.set_focusable(false);
                tr.set_child(Some(&tl));
                self.list.append(&tr);
            }
            // classic typography opens each chapter with a large initial instead of "1"
            let split = if cfg.vintage && v == first_verse {
                crate::render::split_initial(&body)
            } else {
                None
            };
            let initial = split.is_some();
            let num = if cfg.verse_numbers && !initial {
                verse_number(v)
            } else {
                String::new()
            };
            let (initial_letter, body) = match split {
                Some((c, rest)) => (Some(c), rest),
                None => (None, body),
            };
            let row_box = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            let cols = if under { gtk::Box::new(gtk::Orientation::Vertical, 4) } else { gtk::Box::new(gtk::Orientation::Horizontal, 28) };
            cols.set_homogeneous(!under);
            cols.set_hexpand(true);
            row_box.append(&cols);
            let prefix: isize = if initial {
                -1
            } else if cfg.verse_numbers {
                v.to_string().chars().count() as isize + 2
            } else {
                0
            };
            let l = self.verse_label(&format!("{num}{body}"), v);
            let heard = format!("{v} {plain}");
            self.make_interactive(&l, v, prefix, plain);
            if let Some(c) = initial_letter {
                let b = gtk::Box::new(gtk::Orientation::Horizontal, 10);
                let size = (cfg.text_size * 6.4).round() as i32;
                b.append(&crate::initial::ornate_initial(c, size, dark));
                b.append(&l);
                cols.append(&if under { named(&m.abbreviation(), b.upcast()) } else { b.upcast() });
            } else {
                cols.append(&if under { named(&m.abbreviation(), l.clone().upcast()) } else { l.clone().upcast() });
            }
            for p in &others {
                let spans = p.verse_spans(&book, chapter, v).unwrap_or_default();
                let marks = self.marks_in(&m, &base_plain, p, &spans, dark);
                let words = spans_to_markup(&spans, &Style { red_letters: cfg.red_letters, highlight: None, dark, ranges: &marks, module: &p.name }).0;
                let l2 = self.verse_label(&if under { words } else { format!("{num}{words}") }, v);
                cols.append(&if under { named(&p.abbreviation(), l2.upcast()) } else { l2.upcast() });
            }
            let has_note = notes
                .notes
                .get(&v)
                .map(|n| !n.trim().is_empty())
                .unwrap_or(false);
            if !has_note {
                // keep columns aligned whether or not a verse has a note
                let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
                spacer.set_size_request(16, -1);
                row_box.append(&spacer);
            }
            if has_note {
                // the verse has a note: click to open it in the side panel
                let mark = gtk::Button::builder()
                    .icon_name("document-edit-symbolic")
                    .css_classes(["flat", "circular", "note-mark"])
                    .valign(gtk::Align::Start)
                    .tooltip_text(format!("{}\n\n{}", notes.notes[&v].trim(), crate::i18n::t("Open the note")))
                    .build();
                mark.set_widget_name("note-mark");
                let w = self.me.borrow().clone();
                mark.connect_clicked(move |_| {
                    if let Some(r) = w.upgrade() {
                        r.open_note(v);
                    }
                });
                row_box.append(&mark);
            }
            let row = gtk::ListBoxRow::new();
            row.set_child(Some(&row_box));
            row.add_css_class("verse-row");
            row.set_widget_name(&v.to_string());
            row.set_activatable(false);
            // for a screen reader: what the pencil and the colour say
            let mut said = vec![];
            if has_note {
                said.push(crate::i18n::t("Has your note"));
            }
            if let Some(c) = notes.highlights.get(&v).and_then(|id| cfg.colour(id)) {
                said.push(format!("{} {}", crate::i18n::t("Highlighted as"), c.name));
            }
            // a footnote's mark was read out as “star”: the row says its words,
            // and that there's a footnote (its menu reads it)
            let marks = self.footnotes(&book, chapter, v).len();
            if marks > 0 {
                said.push(crate::i18n::t(if marks == 1 { "Has a footnote, in its menu" } else { "Has footnotes, in its menu" }));
                if others.is_empty() {
                    row.update_property(&[gtk::accessible::Property::Label(&heard)]);
                }
            }
            if !others.is_empty() {
                // which version is which
                let mut all = vec![format!("{v}, {}: {}", m.abbreviation(), heard.trim_start_matches(char::is_numeric).trim())];
                all.extend(others.iter().map(|p| format!("{}: {}", p.abbreviation(), p.verse_plain(&book, chapter, v).unwrap_or_default().trim())));
                row.update_property(&[gtk::accessible::Property::Label(&all.join(" "))]);
            }
            if !said.is_empty() {
                row.update_property(&[gtk::accessible::Property::Description(&said.join(". "))]);
            }
            self.list.append(&row);
            verses.push(v);
        }
        if verses.is_empty() {
            let l = gtk::Label::new(Some(crate::i18n::t("This version doesn’t include this chapter.").as_str()));
            l.add_css_class("dim-label");
            let r = gtk::ListBoxRow::new();
            r.set_activatable(false);
            r.set_child(Some(&l));
            self.list.append(&r);
        } else {
            self.list.append(&self.whats_next(&book, chapter));
        }
        {
            let mut st = self.state.borrow_mut();
            st.notes = notes;
            st.verses = verses;
            if st.sel > 0 && !st.verses.contains(&st.sel) {
                st.sel = 0;
            }
        }
        self.mark_selected();
        self.update_panel();
        // what was looked for is looked for here too
        if let Some(me) = self.me.borrow().upgrade() {
            me.find_words(false);
        }
    }

    /// The end of a chapter: on to the next. In a reading plan, to the day's
    /// next chapter, and at the day's end, done.
    fn whats_next(&self, book: &str, chapter: u16) -> gtk::ListBoxRow {
        use bible_core::plans;
        let t = crate::i18n::t;
        let col = gtk::Box::new(gtk::Orientation::Vertical, 8);
        col.set_margin_top(18);
        col.set_margin_bottom(12);
        col.set_margin_start(8);
        let said = gtk::Label::builder().xalign(0.0).wrap(true).css_classes(["dim-label"]).visible(false).build();
        said.set_widget_name("plan-here");
        col.append(&said);
        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        col.append(&buttons);
        let plan = self.ctx.config.borrow().plan.clone();
        let here = plan.and_then(|st| {
            let p = plans::plan(&st.id)?;
            let days = plans::days(p.id);
            let day = st.next(days.len())?;
            let at = days[day].iter().position(|(b, c)| b == book && *c == chapter)?;
            Some((p, days, day, at))
        });
        if let Some((p, days, day, at)) = here {
            said.set_text(&format!("{} · {} {} {} {}: {}", p.title, t("day"), day + 1, t("of"), days.len(), plans::describe(&days[day])));
            said.set_visible(true);
            if let Some((b, c)) = days[day].get(at + 1).cloned() {
                let go = Ref::new(&b, c, 0);
                let on = gtk::Button::builder().label(format!("{}: {go}", t("Continue"))).css_classes(["pill", "suggested-action"]).build();
                on.set_widget_name("plan-on");
                let ctx = self.ctx.clone();
                on.connect_clicked(move |_| ctx.move_to(&go));
                buttons.append(&on);
            } else {
                let done = gtk::Button::builder().label(format!("{} {} {}", t("Mark day"), day + 1, t("as done"))).css_classes(["pill", "suggested-action"]).build();
                done.set_widget_name("plan-done");
                let (ctx, said) = (self.ctx.clone(), said.downgrade());
                done.connect_clicked(move |b| {
                    ctx.config.borrow_mut().set_plan_day(day, true);
                    ctx.save_config();
                    let next = days.get(day + 1).map(|d| format!(" {} {}.", t("Next time:"), plans::describe(d))).unwrap_or_default();
                    let words = format!("{} {} {}.{next}", t("Day"), day + 1, t("is done"));
                    if let Some(l) = said.upgrade() {
                        l.set_text(&words);
                    }
                    ctx.say(&words);
                    b.set_visible(false);
                    let ctx = ctx.clone();
                    glib::idle_add_local_once(move || ctx.refresh_except("bible"));
                });
                buttons.append(&done);
            }
        }
        buttons.set_visible(buttons.first_child().is_some());
        col.append(&self.chapter_ends());
        let row = gtk::ListBoxRow::builder().child(&col).activatable(false).selectable(false).focusable(false).build();
        row.set_widget_name("whats-next");
        row
    }

    /// The chapter before on the left, the one after on the right and the top
    /// between them, as wide as the text.
    fn chapter_ends(&self) -> gtk::CenterBox {
        use crate::i18n::t;
        let ends = gtk::CenterBox::new();
        ends.set_widget_name("chapter-ends");
        ends.add_css_class("chapter-ends");
        let end = |name: &str, icon: &str, words: &str, after: bool| {
            let b = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            let (i, l) = (gtk::Image::from_icon_name(icon), gtk::Label::new(Some(words)));
            for w in if after { [l.upcast_ref::<gtk::Widget>(), i.upcast_ref()] } else { [i.upcast_ref(), l.upcast_ref()] } {
                b.append(w);
            }
            let b = gtk::Button::builder().child(&b).css_classes(["flat"]).build();
            b.set_widget_name(name);
            b
        };
        for (by, name, icon, said) in [(-1, "chapter-back", "go-previous-symbolic", "Previous chapter"), (1, "chapter-on", "go-next-symbolic", "Next chapter")] {
            let Some(go) = self.chapter_by(by) else { continue };
            let b = end(name, icon, &go.to_string(), by > 0);
            b.update_property(&[gtk::accessible::Property::Label(&format!("{}: {go}", t(said)))]);
            let ctx = self.ctx.clone();
            b.connect_clicked(move |_| ctx.move_to(&go));
            if by < 0 {
                ends.set_start_widget(Some(&b));
            } else {
                ends.set_end_widget(Some(&b));
            }
        }
        let top = end("chapter-top", "go-up-symbolic", &t("Top"), false);
        top.update_property(&[gtk::accessible::Property::Label(&t("Back to the top of the chapter"))]);
        let w = self.me.borrow().clone();
        top.connect_clicked(move |_| {
            let Some(r) = w.upgrade() else { return };
            r.user_scrolled.set(true);
            // the keyboard goes along, onto the first verse
            let first = std::iter::successors(r.list.first_child(), |c| c.next_sibling()).find(|c| c.widget_name().parse::<u16>().is_ok());
            if let Some(v) = first {
                v.grab_focus();
            }
            r.scroller.vadjustment().set_value(0.0);
        });
        ends.set_center_widget(Some(&top));
        ends
    }

    fn verse_label(&self, markup: &str, v: u16) -> gtk::Label {
        let l = gtk::Label::new(None);
        l.set_markup(markup);
        l.set_wrap(true);
        l.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        l.set_xalign(0.0);
        l.set_hexpand(true);
        l.set_valign(gtk::Align::Start);
        l.add_css_class("scripture");
        let ctx = self.ctx.clone();
        let w = self.me.borrow().clone();
        l.connect_activate_link(move |label, uri| {
            if let Some(me) = w.upgrade() {
                me.link_at.set(Some(std::time::Instant::now()));
            }
            if let Some(rest) = uri.strip_prefix("note:") {
                if let (Some(me), Some((module, i))) = (w.upgrade(), rest.rsplit_once(':')) {
                    if let Ok(i) = i.parse::<usize>() {
                        me.show_note_popover(label, module, v, i);
                    }
                }
            } else if let Some(rf) = Ref::from_uri(uri) {
                crate::peek::at(&ctx, label, &rf);
            }
            glib::Propagation::Stop
        });
        l
    }

    /// What the button for a verse's note says: there may be one already, and
    /// "Add" sounded as if it would be written over.
    fn note_words(&self, book: &str, chapter: u16, v: u16) -> String {
        let there = self.ctx.notes().load(book, chapter).notes.get(&v).is_some_and(|n| !n.trim().is_empty());
        crate::i18n::t(if there { "Edit note" } else { "Add note" })
    }

    /// The verse's own footnotes, and which of its marks each is.
    fn footnotes(&self, book: &str, chapter: u16, v: u16) -> Vec<(usize, String)> {
        let spans = self.primary().and_then(|m| m.verse_spans(book, chapter, v)).unwrap_or_default();
        spans.into_iter().filter_map(|s| s.note).enumerate().filter(|(_, n)| !n.xref && !n.text.trim().is_empty()).map(|(i, n)| (i, n.text.trim().to_string())).collect()
    }

    /// A footnote or cross-reference marker was clicked.
    fn show_note_popover(self: &Rc<Self>, label: &gtk::Label, module: &str, v: u16, i: usize) {
        let Some(m) = self.ctx.lib().get(module) else {
            return;
        };
        let (book, chapter) = {
            let st = self.state.borrow();
            (st.book.clone(), st.chapter)
        };
        let Some(note) = m
            .verse_spans(&book, chapter, v)
            .and_then(|sp| sp.into_iter().filter_map(|s| s.note).nth(i))
        else {
            return;
        };
        let pop = gtk::Popover::new();
        pop.set_parent(label);
        pop.set_position(gtk::PositionType::Bottom);
        let body = gtk::Box::new(gtk::Orientation::Vertical, 8);
        body.set_size_request(320, -1);
        let title = gtk::Label::new(Some(&format!(
            "{} · {}",
            if note.xref { crate::i18n::ts("Cross-references") } else { crate::i18n::ts("Footnote") },
            Ref::new(&book, chapter, v)
        )));
        title.add_css_class("caption-heading");
        title.add_css_class("dim-label");
        title.set_xalign(0.0);
        body.append(&title);
        if !note.xref && !note.text.is_empty() {
            let mut txt = String::new();
            let mut last = 0;
            for f in bible_core::refs::find_refs(&note.text) {
                txt.push_str(&glib::markup_escape_text(&note.text[last..f.start]));
                txt.push_str(&format!(
                    "<a href=\"{}\">{}</a>",
                    f.r.uri(),
                    glib::markup_escape_text(&note.text[f.start..f.end])
                ));
                last = f.end;
            }
            txt.push_str(&glib::markup_escape_text(&note.text[last..]));
            let l = gtk::Label::new(None);
            l.set_markup(&txt);
            l.set_wrap(true);
            l.set_xalign(0.0);
            l.set_max_width_chars(44);
            l.set_selectable(true);
            l.set_can_focus(false);
            let (ctx, page) = (self.ctx.clone(), self.scroller.clone());
            let p = pop.clone();
            l.connect_activate_link(move |_, uri| {
                if let Some(r) = Ref::from_uri(uri) {
                    close_popover(&p);
                    crate::peek::at(&ctx, &page, &r);
                }
                glib::Propagation::Stop
            });
            body.append(&l);
        }
        let primary = self.primary();
        for r in note.refs.iter().take(12) {
            let preview = primary
                .as_ref()
                .and_then(|pm| pm.verse_plain(&r.book, r.chapter, r.verse.max(1)))
                .unwrap_or_default();
            let short: String = preview.chars().take(90).collect();
            let row = gtk::Button::new();
            row.add_css_class("flat");
            let col = gtk::Box::new(gtk::Orientation::Vertical, 2);
            let t = gtk::Label::new(Some(&r.to_string()));
            t.add_css_class("heading");
            t.set_xalign(0.0);
            col.append(&t);
            if !short.is_empty() {
                let pl = gtk::Label::new(Some(&format!(
                    "{short}{}",
                    if preview.chars().count() > 90 {
                        "…"
                    } else {
                        ""
                    }
                )));
                pl.set_wrap(true);
                pl.set_xalign(0.0);
                pl.set_max_width_chars(44);
                pl.add_css_class("dim-label");
                col.append(&pl);
            }
            row.set_child(Some(&col));
            let (ctx, page) = (self.ctx.clone(), self.scroller.clone());
            let p = pop.clone();
            let r = r.clone();
            row.connect_clicked(move |_| {
                close_popover(&p);
                let (ctx, page, r) = (ctx.clone(), page.clone(), r.clone());
                glib::idle_add_local_once(move || crate::peek::at(&ctx, &page, &r));
            });
            body.append(&row);
        }
        pop.set_child(Some(&body));
        self.hang(&pop);
        // don't open with the note text already selected
        pop.set_focus_child(None::<&gtk::Widget>);
    }

    /// The verse picker's grid for the current chapter.
    fn fill_verses(self: &Rc<Self>) {
        while let Some(c) = self.verse_flow.first_child() {
            self.verse_flow.remove(&c);
        }
        let (book, chapter, sel) = {
            let st = self.state.borrow();
            (st.book.clone(), st.chapter, st.sel)
        };
        let Some(m) = self.primary() else { return };
        let n = m
            .versification()
            .book(&book)
            .map(|b| b.verse_count(chapter))
            .unwrap_or(0);
        // the book's introduction comes first
        let intro = gtk::Button::with_label(crate::i18n::t("Intro").as_str());
        intro.add_css_class("flat");
        intro.set_tooltip_text(Some(crate::i18n::t("Introduction to the book").as_str()));
        if chapter == 0 {
            you_are_here(&intro, true);
            self.verse_btn.set_label(crate::i18n::t("Intro").as_str());
        }
        {
            let ctx = self.ctx.clone();
            let book = book.clone();
            intro.connect_clicked(move |b| {
                if let Some(pop) = b
                    .ancestor(gtk::Popover::static_type())
                    .and_downcast::<gtk::Popover>()
                {
                    pop.popdown();
                }
                ctx.move_to(&Ref::new(&book, 0, 0));
            });
        }
        self.verse_flow.insert(&intro, -1);
        // at an introduction, the verses listed are chapter 1's
        let n = if chapter == 0 {
            m.versification().book(&book).map(|b| b.verse_count(1)).unwrap_or(0)
        } else {
            n
        };
        for v in 1..=n {
            let b = gtk::Button::with_label(&v.to_string());
            b.add_css_class("flat");
            if v == sel && chapter > 0 {
                you_are_here(&b, true);
            }
            let w = Rc::downgrade(self);
            b.connect_clicked(move |b| {
                if let Some(pop) = b
                    .ancestor(gtk::Popover::static_type())
                    .and_downcast::<gtk::Popover>()
                {
                    pop.popdown();
                }
                if let Some(r) = w.upgrade() {
                    if chapter == 0 {
                        let book = r.state.borrow().book.clone();
                        r.ctx.move_to(&Ref::new(&book, 1, v));
                    } else {
                        r.go_to_verse(v);
                    }
                }
            });
            self.verse_flow.insert(&b, -1);
        }
    }

    /// Select and scroll to a verse in the open chapter.
    fn go_to_verse(&self, v: u16) {
        self.step_to_verse(v);
        self.show_verse(v);
    }

    /// The same, without a step in the trail: Find's arrows would fill it.
    fn show_verse(&self, v: u16) {
        self.picked.set(v);
        self.read_on.set(false);
        self.away.set_reveal_child(false);
        self.state.borrow_mut().sel = v;
        self.mark_selected();
        self.scroll_to_verse(v);
        self.update_panel();
    }

    /// The verse button: the verse you're at.
    fn name_verse(&self, v: u16) {
        // and in the menu, the same verse marked
        let now = v.to_string();
        let mut c = self.verse_flow.first_child();
        while let Some(w) = c {
            c = w.next_sibling();
            if let Some(b) = w.first_child().and_downcast::<gtk::Button>() {
                let here = b.label().as_deref() == Some(now.as_str());
                you_are_here(&b, here);
                b.update_state(&[gtk::accessible::State::Selected(Some(here))]);
            }
        }
        let had = self.verse_btn.label().map_or(0, |l| l.len());
        // (a chapter just opened is at its first verse, and says so, as it
        // does when you scroll back up to it)
        self.verse_btn.set_label(&format!("v. {}", v.max(1)));
        if self.verse_btn.label().map_or(0, |l| l.len()) > had {
            self.fit_soon();
        }
    }

    fn mark_selected(&self) {
        self.name_verse(self.state.borrow().sel);
        let sel = self.state.borrow().sel;
        // the verse you picked, or the one the side panel is about; with the
        // panel shut, a mark that moves as you scroll says nothing, and
        // looked like a highlight nobody had made
        let means = self.split.shows_sidebar() || self.picked.get() == sel;
        let mut child = self.list.first_child();
        while let Some(c) = child {
            if c.widget_name() == sel.to_string() && sel > 0 && means {
                c.add_css_class("verse-selected");
            } else {
                c.remove_css_class("verse-selected");
            }
            child = c.next_sibling();
        }
    }

    /// The verse being read aloud, marked and kept in view (0: none).
    fn mark_reading(&self, v: u16) {
        let mut child = self.list.first_child();
        while let Some(c) = child {
            if v > 0 && c.widget_name() == v.to_string() {
                c.add_css_class("verse-reading");
            } else {
                c.remove_css_class("verse-reading");
            }
            child = c.next_sibling();
        }
        if v > 0 {
            self.scroll_to_verse(v);
        }
    }

    fn scroll_to_verse(&self, v: u16) {
        // the app moves the page now: what you scrolled before is over
        self.user_scrolled.set(false);
        self.flick.set(None);
        self.place_turn.set(self.place_turn.get() + 1);
        let list = self.list.clone();
        let scroller = self.scroller.clone();
        // a link that starts the app comes before the page has a size: then
        // it waits for one
        if scroller.vadjustment().upper() <= 1.0 {
            let (w, tries, sel) = (self.me.borrow().clone(), Cell::new(0), v);
            glib::timeout_add_local(std::time::Duration::from_millis(60), move || {
                let Some(r) = w.upgrade() else { return glib::ControlFlow::Break };
                tries.set(tries.get() + 1);
                if r.scroller.vadjustment().upper() <= 1.0 && tries.get() < 100 {
                    return glib::ControlFlow::Continue;
                }
                if r.state.borrow().sel == sel && r.scroller.vadjustment().upper() > 1.0 {
                    r.scroll_to_verse(sel);
                }
                glib::ControlFlow::Break
            });
            return;
        }
        // now, and again until it stays there: the page may still be being
        // laid out (two tabs pressed quickly left it at the chapter's end)
        let (turn, w, still, tries, ours) = (self.place_turn.get(), self.me.borrow().clone(), Cell::new(0), Cell::new(0), Cell::new(f64::NAN));
        let w2 = w.clone();
        let step = move || {
            if !w.upgrade().is_some_and(|r| r.place_turn.get() == turn && !r.user_scrolled.get() && r.menu.upgrade().is_none()) {
                // (nor under an open menu: it would close)
                return glib::ControlFlow::Break;
            }
            let row = std::iter::successors(list.first_child(), |c| c.next_sibling()).find(|c| c.widget_name() == v.to_string());
            let Some(row) = row else { return glib::ControlFlow::Break };
            let y = row.compute_point(&scroller, &gtk::graphene::Point::new(0.0, 0.0)).filter(|_| row.height() > 0).map(|p| p.y() as f64 - 80.0);
            let adj = scroller.vadjustment();
            // moved by something else since: that wins (a page that got
            // shorter pulls it to its bottom, which isn't that)
            let bottom = (adj.value() - (adj.upper() - adj.page_size())).abs() < 1.0;
            // (nor one drawn again meanwhile, which starts at its top: left at
            // the chapter's head, now and then, on a busy computer)
            let again = adj.value() < 1.0 && w.upgrade().is_some_and(|r| r.state.borrow().sel == v);
            if (adj.value() - ours.get()).abs() > 1.0 && !bottom && !again {
                return glib::ControlFlow::Break;
            }
            let to = y.map(|y| (adj.value() + y).clamp(0.0, (adj.upper() - adj.page_size()).max(0.0)));
            match to {
                Some(to) if (to - adj.value()).abs() > 1.0 => {
                    adj.set_value(to);
                    still.set(0);
                }
                Some(_) => still.set(still.get() + 1),
                None => {}
            }
            // (until it's laid out, where the last page was says nothing: that
            // moving isn't you)
            if to.is_some() {
                ours.set(adj.value());
            }
            // (a busy computer can take seconds to lay a chapter out: those
            // don't count, or it's left at its top)
            tries.set(tries.get() + if to.is_some() { 10 } else { 1 });
            if still.get() >= 3 || tries.get() >= 400 { glib::ControlFlow::Break } else { glib::ControlFlow::Continue }
        };
        let go = move || {
            let on = step();
            if let Some(r) = w2.upgrade().filter(|_| on.is_break()) {
                r.arrived_at(turn);
            }
            on
        };
        glib::idle_add_local_once(move || {
            if go().is_continue() {
                glib::timeout_add_local(std::time::Duration::from_millis(40), go);
            }
        });
    }

    /// Selecting words highlights part of the verse; a plain click opens the verse menu.
    fn make_interactive(&self, l: &gtk::Label, v: u16, prefix: isize, plain: String) {
        l.set_selectable(true);
        l.set_focus_on_click(false);
        // the verse's row has the keyboard; its text would be a second stop
        // for every verse, where the arrows and the menu key do nothing. Only
        // a footnote or a link in it needs reaching
        let links = l.label().contains("<a ");
        l.set_focusable(links);
        if links {
            // (reached for its links alone: its verse was said a second time)
            l.update_property(&[gtk::accessible::Property::Label(&format!("{} {v}", crate::i18n::t("Footnotes in verse")))]);
        }
        // (and nothing for Tab to try: a label it can't enter still says it
        // went in, and Tab stayed on the verse for ever)
        l.set_can_focus(links);
        // a right click opens the verse menu, in place of the label's
        // text-editing menu (Cut, Paste and Delete do nothing here)
        let rc = gtk::GestureClick::new();
        rc.set_button(3);
        rc.set_propagation_phase(gtk::PropagationPhase::Capture);
        let w = self.me.borrow().clone();
        rc.connect_pressed(move |g, _, x, y| {
            g.set_state(gtk::EventSequenceState::Claimed);
            let (Some(me), Some(label)) = (w.upgrade(), g.widget().and_downcast::<gtk::Label>()) else { return };
            let word = word_at(&label, x, y);
            me.show_verse_menu(label.upcast_ref(), v, word, Some((x, y)));
        });
        l.add_controller(rc);
        self.point_at(l, v);
        // a legacy controller sees the release even though the label claims the click
        let g = gtk::EventControllerLegacy::new();
        g.set_propagation_phase(gtk::PropagationPhase::Capture);
        let clicks = Rc::new(Cell::new(0u32));
        let w = self.me.borrow().clone();
        let lw = l.downgrade();
        g.connect_event(move |_, ev| {
            if ev.event_type() != gdk::EventType::ButtonRelease {
                return glib::Propagation::Proceed;
            }
            if ev.downcast_ref::<gdk::ButtonEvent>().map(|b| b.button()) != Some(1) {
                return glib::Propagation::Proceed;
            }
            let (Some(me), Some(label)) = (w.upgrade(), lw.upgrade()) else {
                return glib::Propagation::Proceed;
            };
            // clicks on links (references, footnote markers) are handled by the link itself
            if label.current_uri().is_some() {
                clicks.set(clicks.get() + 1);
                return glib::Propagation::Proceed;
            }
            let plain = plain.clone();
            // the word it was on, for the head of the menu
            let on = ev.position().zip(label.native()).and_then(|((x, y), n)| {
                let (nx, ny) = n.surface_transform();
                n.compute_point(&label, &gtk::graphene::Point::new((x - nx) as f32, (y - ny) as f32))
            });
            me.pressed.replace(on.and_then(|p| Some((word_at(&label, p.x() as f64, p.y() as f64)?, p.x() as i32))));
            me.tell_selected(&label, v);
            // wait past the double-click time so a double-click (select a word) isn't
            // mistaken for a single click (open the verse menu)
            let n = clicks.get() + 1;
            clicks.set(n);
            let clicks2 = clicks.clone();
            glib::timeout_add_local_once(std::time::Duration::from_millis(320), move || {
                if clicks2.get() != n {
                    return;
                }
                if label.current_uri().is_some() {
                    return;
                }
                if me
                    .link_at
                    .get()
                    .is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(700))
                {
                    return;
                }
                match label.selection_bounds() {
                    Some((a, b)) if a != b => {
                        let shown = label.text().to_string();
                        let from = plain_offset(&shown, prefix, a.min(b) as usize, &plain);
                        let to = plain_offset(&shown, prefix, a.max(b) as usize, &plain);
                        // trim spaces at the edges of the selection
                        let chars: Vec<char> = plain.chars().collect();
                        let mut f = from;
                        let mut t = to;
                        while f < t && chars[f].is_whitespace() {
                            f += 1;
                        }
                        while t > f && chars[t - 1].is_whitespace() {
                            t -= 1;
                        }
                        if t > f {
                            let text: String = chars[f..t].iter().collect();
                            // point the menu at the start of the selection
                            let full = label.text().to_string();
                            let start_char = a.min(b) as usize;
                            let byte = full
                                .char_indices()
                                .nth(start_char)
                                .map(|(i, _)| i)
                                .unwrap_or(0) as i32;
                            let (ox, oy) = label.layout_offsets();
                            let pos = label.layout().index_to_pos(byte);
                            let sc = gtk::pango::SCALE;
                            let rect = gdk::Rectangle::new(
                                ox + pos.x() / sc,
                                oy + pos.y() / sc,
                                (pos.width() / sc).max(1),
                                pos.height() / sc,
                            );
                            me.show_range_popover(&label, v, f, t, text, Some(rect));
                        }
                    }
                    _ => me.verse_clicked_v(v),
                }
            });
            glib::Propagation::Proceed
        });
        l.add_controller(g);
    }

    fn row_for(&self, v: u16) -> Option<gtk::ListBoxRow> {
        let mut child = self.list.first_child();
        while let Some(c) = child {
            if c.widget_name() == v.to_string() {
                return c.downcast::<gtk::ListBoxRow>().ok();
            }
            child = c.next_sibling();
        }
        None
    }

    fn verse_clicked_v(self: &Rc<Self>, v: u16) {
        if let Some(row) = self.row_for(v) {
            self.verse_clicked(&row);
        }
    }

    /// The + after a menu's highlight colours, and the box it opens for one of
    /// your own. `use_it` hears the id once the menu has closed.
    fn own_colour(self: &Rc<Self>, pop: &gtk::Popover, colours: &gtk::Box, use_it: impl Fn(&Rc<Self>, String) + 'static) -> gtk::Revealer {
        let plus = gtk::ToggleButton::builder().icon_name("list-add-symbolic").valign(gtk::Align::Center).css_classes(["flat", "circular"]).build();
        plus.set_widget_name("own-colour");
        let tip = crate::i18n::t("A colour of your own");
        plus.set_tooltip_text(Some(&tip));
        plus.update_property(&[gtk::accessible::Property::Label(&tip)]);
        colours.append(&plus);
        let (me, p, use_it) = (self.clone(), pop.clone(), Rc::new(use_it));
        let name = gtk::Entry::builder().placeholder_text(crate::i18n::t("Name it, if you like")).max_length(40).build();
        name.set_widget_name("highlight-name");
        name.update_property(&[gtk::accessible::Property::Label(&crate::i18n::t("The colour’s name"))]);
        let named = name.clone();
        let (own_root, own) = crate::hexbox::HexBox::asking("highlight", move |hex| {
            close_popover(&p);
            let (me, use_it, hex, called) = (me.clone(), use_it.clone(), hex.to_string(), named.text().trim().to_string());
            glib::idle_add_local_once(move || {
                let id = me.ctx.own_colour(&hex, &called);
                use_it(&me, id);
            });
        });
        let rev = gtk::Revealer::builder().child(&own_root).visible(false).build();
        let r = rev.clone();
        let own = Rc::downgrade(&own);
        own_root.append(&name);
        let o = own.clone();
        name.connect_activate(move |_| {
            if let Some(o) = o.upgrade() {
                o.use_it();
            }
        });
        plus.connect_toggled(move |b| {
            r.set_visible(b.is_active());
            r.set_reveal_child(b.is_active());
            if let (true, Some(o)) = (b.is_active(), own.upgrade()) {
                o.grab_focus();
            }
        });
        rev
    }

    fn show_range_popover(
        self: &Rc<Self>,
        label: &gtk::Label,
        v: u16,
        from: usize,
        to: usize,
        text: String,
        at: Option<gdk::Rectangle>,
    ) {
        self.state.borrow_mut().sel = v;
        self.mark_selected();
        self.update_panel();
        let pop = gtk::Popover::new();
        // on the verse, as its own menu: hung on the words' label it closed as
        // soon as it grew (for a colour of your own)
        let on: gtk::Widget = self.row_for(v).map(|r| r.upcast()).unwrap_or_else(|| label.clone().upcast());
        pop.set_parent(&on);
        pop.set_position(gtk::PositionType::Bottom);
        if let Some(r) = at {
            let p = label.compute_point(&on, &gtk::graphene::Point::new(r.x() as f32, r.y() as f32)).unwrap_or_else(gtk::graphene::Point::zero);
            pop.set_pointing_to(Some(&gdk::Rectangle::new(p.x() as i32, p.y() as i32, r.width(), r.height())));
        }
        let body = gtk::Box::new(gtk::Orientation::Vertical, 10);
        let short: String = text.chars().take(48).collect();
        let title = gtk::Label::new(Some(&format!(
            "“{short}{}”",
            if text.chars().count() > 48 { "…" } else { "" }
        )));
        title.add_css_class("caption-heading");
        title.add_css_class("dim-label");
        title.set_xalign(0.0);
        title.set_wrap(true);
        title.set_max_width_chars(36);
        let colours = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let palette = self.ctx.config.borrow().menu_palette();
        for c in palette {
            let b = gtk::Button::new();
            b.add_css_class("swatch");
            b.add_css_class(&format!("swatch-{}", c.id));
            b.set_size_request(28, 28);
            b.set_valign(gtk::Align::Center);
            // (word for word its name, or a screen reader says both)
            b.set_tooltip_text(Some(&format!("{} {}", crate::i18n::t("Highlight as"), c.name)));
            b.update_property(&[gtk::accessible::Property::Label(&format!("{} {}", crate::i18n::t("Highlight as"), c.name))]);
            let me = self.clone();
            let p = pop.clone();
            let id = c.id.clone();
            let text = text.clone();
            b.connect_clicked(move |_| {
                close_popover(&p);
                let (me, id, text) = (me.clone(), id.clone(), text.clone());
                glib::idle_add_local_once(move || {
                    me.edit_ranges(|n| {
                        n.add_range(bible_core::notes::RangeHighlight {
                            verse: v,
                            from,
                            to,
                            color: id,
                            text,
                        })
                    })
                });
            });
            colours.append(&b);
        }
        let (words, picked) = (text.clone(), text.clone());
        let own = self.own_colour(&pop, &colours, move |me, color| {
            me.edit_ranges(|n| n.add_range(bible_core::notes::RangeHighlight { verse: v, from, to, color, text: words.clone() }))
        });
        let overlaps = self
            .state
            .borrow()
            .notes
            .ranges_for(v)
            .any(|r| r.from < to && from < r.to);
        if overlaps {
            let clear = gtk::Button::from_icon_name("edit-clear-symbolic");
            clear.add_css_class("flat");
            clear.add_css_class("circular");
            clear.set_tooltip_text(Some(crate::i18n::t("Remove highlight").as_str()));
            let me = self.clone();
            let p = pop.clone();
            clear.connect_clicked(move |_| {
                close_popover(&p);
                let me = me.clone();
                glib::idle_add_local_once(move || me.edit_ranges(|n| n.remove_range(v, from, to)));
            });
            colours.append(&clear);
        }
        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let copy_b = gtk::Button::with_label(crate::i18n::t("Copy").as_str());
        let note_b = gtk::Button::with_label(crate::i18n::t("Add note").as_str());
        let (bk, ch) = {
            let st = self.state.borrow();
            (st.book.clone(), st.chapter)
        };
        actions.append(&self.bookmark_button(&pop, &bk, ch, v));
        actions.append(&note_b);
        actions.append(&copy_b);
        let p = pop.clone();
        let t2 = text.clone();
        let me = self.clone();
        copy_b.connect_clicked(move |b| {
            p.popdown();
            b.clipboard().set_text(&t2);
            me.ctx.toast(crate::i18n::t("Copied").as_str());
        });
        let p = pop.clone();
        let me = self.clone();
        note_b.connect_clicked(move |_| {
            p.popdown();
            me.panel_stack.set_visible_child_name("notes");
            me.split.set_show_sidebar(true);
            let buf = me.note_view.buffer();
            let mut end = buf.end_iter();
            let quote = format!(
                "{}“{}” — ",
                if buf.char_count() > 0 { "\n" } else { "" },
                text
            );
            buf.insert(&mut end, &quote);
            me.note_view.grab_focus();
        });
        body.append(&title);
        body.append(&colours);
        body.append(&own);
        body.append(&actions);
        // one word double-clicked: who that is, or what it means
        let word = picked.trim_matches(|c: char| !c.is_alphanumeric()).to_string();
        if !word.is_empty() && !word.contains(char::is_whitespace) {
            let col = gtk::Box::new(gtk::Orientation::Vertical, 0);
            col.set_widget_name("word-asks");
            let list = &bible_core::people::people().list;
            for (i, name) in named_in(&bk, ch, v, Some(&word)).into_iter().filter(|(i, n)| *n == word || list[*i].also.contains(&word)) {
                let b = gtk::Button::builder().label(crate::i18n::t("Who is {}").replace("{}", &name)).css_classes(["flat"]).build();
                b.child().and_downcast::<gtk::Label>().inspect(|l| l.set_xalign(0.0));
                let (c, p) = (self.ctx.clone(), pop.clone());
                b.connect_clicked(move |_| {
                    p.popdown();
                    let c = c.clone();
                    glib::idle_add_local_once(move || c.open_character(i));
                });
                col.append(&b);
            }
            let b = gtk::Button::builder().label(format!("{} “{word}”", crate::i18n::t("What it means:"))).css_classes(["flat"]).build();
            b.child().and_downcast::<gtk::Label>().inspect(|l| l.set_xalign(0.0));
            let (me, p) = (self.clone(), pop.clone());
            b.connect_clicked(move |_| {
                p.popdown();
                let (me, word) = (me.clone(), word.clone());
                glib::idle_add_local_once(move || me.word_study_for(v, &word));
            });
            col.append(&b);
            body.append(&col);
        }
        pop.set_child(Some(&body));
        self.hang(&pop);
    }

    /// The focus is about to move to a verse already on the page: it stays
    /// where it is. (GTK scrolls to what has the focus, even to put a verse
    /// taller than the room at the top.)
    fn hold_still(&self) {
        let adj = self.scroller.vadjustment();
        let at = adj.value();
        let w = self.me.borrow().clone();
        for ms in [0, 60] {
            let (adj, w) = (adj.clone(), w.clone());
            glib::timeout_add_local_once(std::time::Duration::from_millis(ms), move || {
                if w.upgrade().is_some_and(|r| !r.user_scrolled.get()) && (adj.value() - at).abs() > 0.5 && adj.upper() - adj.page_size() >= at {
                    adj.set_value(at);
                }
            });
        }
    }

    /// Shows a menu on the page, one at a time. It's taken off its verse once
    /// it has closed, and before the page is drawn again (its verse goes
    /// then, and must never go with a menu still on it).
    fn hang(&self, pop: &gtk::Popover) {
        self.drop_menu();
        // GTK crashes on a menu whose page isn't in a window (any more)
        if pop.root().is_none() {
            if pop.parent().is_some() {
                pop.unparent();
            }
            return;
        }
        self.menu.set(Some(pop));
        let w = self.me.borrow().clone();
        pop.connect_closed(move |p| {
            if let Some(r) = w.upgrade() {
                r.hold_still();
            }
            let (p, w) = (p.clone(), w.clone());
            glib::idle_add_local_once(move || {
                if p.parent().is_some() {
                    p.unparent();
                }
                // its buttons hold it, and it holds them
                p.set_child(None::<&gtk::Widget>);
                if let Some(r) = w.upgrade() {
                    if r.menu.upgrade().as_ref() == Some(&p) {
                        r.menu.set(None);
                    }
                    if r.redraw.get() && r.menu.upgrade().is_none() {
                        r.render_in_place();
                    }
                }
            });
        });
        pop.popup();
    }

    fn drop_menu(&self) {
        if let Some(p) = self.menu.upgrade() {
            self.menu.set(None);
            close_popover(&p);
        }
    }

    /// Draw the chapter again without moving the page.
    fn render_in_place(&self) {
        let at = self.scroller.vadjustment().value();
        let was = self.rendered.borrow().clone();
        self.render();
        if at <= 0.0 || *self.rendered.borrow() != was {
            return; // at the top already, or another chapter: that begins at its top
        }
        self.user_scrolled.set(false);
        let turn = self.place_turn.get() + 1;
        self.place_turn.set(turn);
        // the new rows have no height until they're laid out: the place can't
        // be taken before the page is long enough again
        let (w, tries) = (self.me.borrow().clone(), Cell::new(0));
        glib::timeout_add_local(std::time::Duration::from_millis(10), move || {
            let Some(r) = w.upgrade().filter(|r| r.place_turn.get() == turn) else { return glib::ControlFlow::Break };
            if r.user_scrolled.get() {
                r.arrived_at(turn);
                return glib::ControlFlow::Break;
            }
            let adj = r.scroller.vadjustment();
            adj.set_value(at);
            // (until it's laid out, it can be too short for the place)
            let long_enough = adj.upper() - adj.page_size() >= at;
            tries.set(tries.get() + if long_enough { 20 } else { 1 });
            if (adj.value() - at).abs() < 0.5 && tries.get() > 160 || tries.get() > 1200 {
                r.arrived_at(turn);
                glib::ControlFlow::Break
            } else {
                glib::ControlFlow::Continue
            }
        });
    }

    /// Change part-verse highlights, save the chapter file and redraw in place.
    fn edit_ranges(&self, f: impl FnOnce(&mut ChapterNotes)) {
        self.flush_note();
        let (book, chapter) = {
            let st = self.state.borrow();
            (st.book.clone(), st.chapter)
        };
        if let Err(e) = self.ctx.notes().update(&book, chapter, f) {
            self.ctx.toast(&format!("Couldn’t save highlight: {e}"));
        }
        self.render_in_place();
        // the menu this came from is gone: the keyboard goes back to its
        // verse, not on to the first button of the page
        self.focus_text();
    }

    /// A star that bookmarks the verse (and closes the menu).
    fn bookmark_button(&self, pop: &gtk::Popover, book: &str, chapter: u16, v: u16) -> gtk::Button {
        let osis = format!("{book}.{chapter}.{v}");
        let marked = self.ctx.config.borrow().is_bookmarked(&osis);
        let b = gtk::Button::from_icon_name(if marked {
            "starred-symbolic"
        } else {
            "non-starred-symbolic"
        });
        b.set_tooltip_text(Some(if marked { crate::i18n::ts("Remove bookmark") } else { crate::i18n::ts("Bookmark") }));
        if marked {
            b.add_css_class("accent");
        }
        let ctx = self.ctx.clone();
        let p = pop.clone();
        b.connect_clicked(move |_| {
            let now = ctx.config.borrow_mut().toggle_bookmark(&osis);
            ctx.save_config();
            p.popdown();
            let c2 = ctx.clone();
            if now {
                ctx.toast_action(&crate::i18n::t("Bookmarked"), &crate::i18n::t("Bookmarks"), move || c2.go("bookmarks"));
            } else {
                ctx.toast(crate::i18n::t("Bookmark removed").as_str());
            }
            ctx.refresh_except("bible");
        });
        b
    }

    fn verse_clicked(self: &Rc<Self>, row: &gtk::ListBoxRow) {
        let Ok(v) = row.widget_name().parse::<u16>() else {
            return;
        };
        self.user_scrolled.set(false);
        self.flick.set(None);
        self.step_to_verse(v);
        self.state.borrow_mut().sel = v;
        self.read_on.set(false);
        self.away.set_reveal_child(false);
        self.mark_selected();
        self.update_panel();
        // the focus comes back here when the menu closes
        self.hold_still();
        row.grab_focus();
        self.show_verse_popover(row, v);
    }

    fn show_verse_popover(self: &Rc<Self>, row: &gtk::ListBoxRow, v: u16) {
        let pop = gtk::Popover::new();
        pop.set_parent(row);
        pop.set_position(gtk::PositionType::Bottom);
        pop.set_has_arrow(true);
        // under the verse, or over it at the foot of the page: never on it
        let word = self.pressed.take();
        let along = word.as_ref().map_or(40, |(_, x)| (*x).max(40));
        let rect = gdk::Rectangle::new(along, 0, 1, row.height().max(1));
        pop.set_pointing_to(Some(&rect));
        let body = gtk::Box::new(gtk::Orientation::Vertical, 10);
        if let Some((word, _)) = &word {
            body.append(&self.word_ways(&pop, v, word));
        }
        let (book, chapter, current) = {
            let st = self.state.borrow();
            (
                st.book.clone(),
                st.chapter,
                st.notes.highlights.get(&v).cloned(),
            )
        };
        let r = Ref::new(&book, chapter, v);
        let title = gtk::Label::new(Some(&format!(
            "{}{}",
            r,
            current
                .as_ref()
                .and_then(|c| self
                    .ctx
                    .config
                    .borrow()
                    .colour(c)
                    .map(|x| format!(" · {}", x.name)))
                .unwrap_or_default()
        )));
        title.add_css_class("heading");
        title.set_xalign(0.0);
        let colours = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let palette = self.ctx.config.borrow().menu_palette();
        for c in palette {
            let b = gtk::Button::new();
            b.add_css_class("swatch");
            b.set_size_request(28, 28);
            b.set_valign(gtk::Align::Center);
            b.add_css_class(&format!("swatch-{}", c.id));
            if current.as_deref() == Some(c.id.as_str()) {
                b.add_css_class("swatch-current");
            }
            let on = current.as_deref() == Some(c.id.as_str());
            let said = format!("{} {}", crate::i18n::t(if on { "Highlighted as" } else { "Highlight as" }), c.name);
            b.set_tooltip_text(Some(&said));
            b.update_property(&[gtk::accessible::Property::Label(&said)]);
            let me = self.clone();
            let p = pop.clone();
            let id = c.id.clone();
            b.connect_clicked(move |_| {
                close_popover(&p);
                let (me, id) = (me.clone(), id.clone());
                glib::idle_add_local_once(move || {
                    me.set_highlight(v, &id);
                    me.say_highlighted(&id);
                });
            });
            colours.append(&b);
        }
        let own = self.own_colour(&pop, &colours, move |me, id| {
            me.set_highlight(v, &id);
            me.say_highlighted(&id);
        });
        let clear = gtk::Button::from_icon_name("edit-clear-symbolic");
        clear.add_css_class("flat");
        clear.add_css_class("circular");
        clear.set_tooltip_text(Some(crate::i18n::t("Remove highlight").as_str()));
        let me = self.clone();
        let p = pop.clone();
        clear.connect_clicked(move |_| {
            close_popover(&p);
            let me = me.clone();
            glib::idle_add_local_once(move || me.set_highlight(v, ""));
        });
        if current.is_some() {
            colours.append(&clear); // nothing to take off a verse without one
        }
        // the verse: what to keep of it beside its name, then what opens in
        // the panel, one width each
        let actions = gtk::Box::builder().spacing(6).homogeneous(true).build();
        let wide = |icon: &str, label: &str| {
            let col = gtk::Box::new(gtk::Orientation::Vertical, 4);
            col.append(&gtk::Image::from_icon_name(icon));
            col.append(&gtk::Label::builder().label(label).css_classes(["caption"]).build());
            let b = gtk::Button::builder().child(&col).css_classes(["verse-way"]).build();
            b.update_property(&[gtk::accessible::Property::Label(label)]);
            actions.append(&b);
            b
        };
        let note_b = wide("document-edit-symbolic", &self.note_words(&book, chapter, v));
        let com_b = wide("bibleapp-book-symbolic", &crate::i18n::t("Commentary"));
        let links_b = wide("emblem-shared-symbolic", &crate::i18n::t("Cross-references"));
        let copy_b = gtk::Button::builder().icon_name("edit-copy-symbolic").tooltip_text(crate::i18n::t("Copy with reference")).css_classes(["flat"]).build();
        copy_b.update_property(&[gtk::accessible::Property::Label(&crate::i18n::t("Copy with reference"))]);
        let star = self.bookmark_button(&pop, &book, chapter, v);
        star.add_css_class("flat");
        title.set_hexpand(true);
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        top.append(&title);
        top.append(&star);
        top.append(&copy_b);
        let me = self.clone();
        let p = pop.clone();
        links_b.connect_clicked(move |_| {
            p.popdown();
            me.panel_stack.set_visible_child_name("xrefs");
            me.split.set_show_sidebar(true);
        });
        let me = self.clone();
        let p = pop.clone();
        note_b.connect_clicked(move |_| {
            p.popdown();
            me.panel_stack.set_visible_child_name("notes");
            me.split.set_show_sidebar(true);
            me.note_view.grab_focus();
        });
        let me = self.clone();
        let p = pop.clone();
        com_b.connect_clicked(move |_| {
            p.popdown();
            me.panel_stack.set_visible_child_name("commentary");
            me.split.set_show_sidebar(true);
        });
        let me = self.clone();
        let p = pop.clone();
        copy_b.connect_clicked(move |b| {
            p.popdown();
            if let Some(m) = me.primary() {
                let text = m
                    .verse_plain(&r.book, r.chapter, r.verse)
                    .unwrap_or_default();
                b.clipboard()
                    .set_text(&format!("“{text}” — {r} ({})", m.abbreviation()));
                me.ctx.toast(crate::i18n::t("Verse copied").as_str());
            }
        });
        body.append(&top);
        body.append(&colours);
        body.append(&own);
        body.append(&actions);
        let mut named = named_in(&book, chapter, v, None);
        // "a ruler of the Jews" names the people, not Judah
        let says = self.primary().and_then(|m| m.verse_plain(&book, chapter, v)).unwrap_or_default();
        named.retain(|(_, n)| n != "Judah" || says.contains("Juda"));
        // (the one pressed has the card above)
        let pressed = word.as_ref().map(|(w, _)| w.trim_end_matches("’s").trim_end_matches("'s").to_string());
        named.retain(|(i, _)| pressed.as_ref().is_none_or(|w| { let p = &bible_core::people::people().list[*i]; p.name != *w && !p.also.contains(w) }));
        if !named.is_empty() {
            let who = gtk::Box::new(gtk::Orientation::Vertical, 0);
            who.set_widget_name("verse-named");
            who.append(&gtk::Label::builder().label(crate::i18n::t(if pressed.is_some() { "Also named here" } else { "Named here" })).xalign(0.0).margin_bottom(2).css_classes(["caption", "dim-label"]).build());
            for three in named.chunks(3) {
                let line = gtk::Box::new(gtk::Orientation::Horizontal, 2);
                for (i, name) in three {
                    let (i, c, p) = (*i, self.ctx.clone(), pop.clone());
                    let b = gtk::Button::builder().child(&adw::ButtonContent::builder().icon_name("avatar-default-symbolic").label(name).build()).css_classes(["flat", "who-chip"]).build();
                    b.set_tooltip_text(Some(&crate::i18n::t("Who is {}").replace("{}", &name)));
                    b.connect_clicked(move |_| {
                        p.popdown();
                        let c = c.clone();
                        glib::idle_add_local_once(move || c.open_character(i));
                    });
                    line.append(&b);
                }
                who.append(&line);
            }
            body.append(&who);
        }
        pop.set_child(Some(&body));
        self.hang(&pop);
        self.ctx.say(&format!("{} {}", crate::i18n::t("Menu for"), Ref::new(&book, chapter, v)));
    }

    /// The verse menu (a right click): copy, highlight, note, bookmark, the
    /// panel's sections for this verse, and for the word under the pointer,
    /// its word study and a search for it. With "Right-click opens the side
    /// panel" on, the verse's cross-references show in the panel too.
    pub(super) fn show_verse_menu(self: &Rc<Self>, at: &gtk::Widget, v: u16, word: Option<String>, point: Option<(f64, f64)>) -> gtk::Popover {
        // picked, as a click does: Back returns to it
        self.user_scrolled.set(false);
        self.flick.set(None);
        self.step_to_verse(v);
        self.state.borrow_mut().sel = v;
        self.read_on.set(false);
        self.mark_selected();
        let beside = self.ctx.config.borrow().right_click_panel;
        // the panel opens once the menu closes: opening under it, the text
        // would move away from the menu, and take it along
        let later = beside && !self.split.shows_sidebar();
        if beside && !later {
            self.panel_stack.set_visible_child_name("xrefs");
        }
        self.update_panel();
        if let Some(row) = self.row_for(v) {
            self.hold_still();
            row.grab_focus();
        }
        let (book, chapter) = {
            let st = self.state.borrow();
            (st.book.clone(), st.chapter)
        };
        let r = Ref::new(&book, chapter, v);
        let pop = gtk::Popover::new();
        pop.set_parent(at);
        pop.set_has_arrow(false);
        pop.set_position(gtk::PositionType::Bottom);
        if let Some((x, y)) = point {
            pop.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
        }
        pop.add_css_class("menu");
        let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let item = |label: String| {
            let b = gtk::Button::with_label(&label);
            b.add_css_class("flat");
            if let Some(l) = b.child().and_downcast::<gtk::Label>() {
                l.set_xalign(0.0);
            }
            body.append(&b);
            b
        };
        let heading = gtk::Label::new(Some(&r.to_string()));
        heading.add_css_class("heading");
        heading.set_xalign(0.0);
        heading.set_margin_start(12);
        heading.set_margin_top(6);
        heading.set_margin_bottom(4);
        body.append(&heading);
        let copy = item(crate::i18n::t("Copy with reference"));
        let copy_text = item(crate::i18n::t("Copy the text"));
        body.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        let highlight = item(crate::i18n::t("Highlight…"));
        let note = item(self.note_words(&book, chapter, v));
        body.append(&self.bookmark_button(&pop, &book, chapter, v));
        if let Some(b) = body.last_child().and_downcast::<gtk::Button>() {
            // in words, as the rest of this menu
            b.set_label(b.tooltip_text().as_deref().unwrap_or_default());
            b.set_has_tooltip(false);
            b.add_css_class("flat");
            if let Some(l) = b.child().and_downcast::<gtk::Label>() {
                l.set_xalign(0.0);
            }
        }
        body.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        let xrefs = item(crate::i18n::t("Cross-references"));
        let commentary = item(crate::i18n::t("Commentary"));
        // the marks are small and out of the keyboard's way: here too
        for (i, words) in self.footnotes(&book, chapter, v).into_iter().take(4) {
            let short: String = words.chars().take(32).collect();
            let more = if words.chars().count() > 32 { "…" } else { "" };
            let b = item(format!("{} {short}{more}", crate::i18n::t("Footnote:")));
            b.set_widget_name("menu-footnote");
            let (me, p) = (self.clone(), pop.clone());
            b.connect_clicked(move |_| {
                close_popover(&p);
                let (me, words) = (me.clone(), words.clone());
                glib::idle_add_local_once(move || {
                    let (Some(row), Some(m)) = (me.row_for(v), me.primary()) else { return };
                    if let Some(l) = crate::ctx::find_type::<gtk::Label>(row.upcast_ref()) {
                        me.show_note_popover(&l, &m.name, v, i);
                        // (the keyboard is back on the verse, which then
                        // selects itself, the whole of it in blue)
                        let verse = l.clone();
                        glib::timeout_add_local_once(std::time::Duration::from_millis(50), move || verse.select_region(0, 0));
                        l.announce(&words, gtk::AccessibleAnnouncementPriority::Medium);
                    }
                });
            });
        }
        // who the verse names, the one pressed first: this Ruth, not another
        for (i, name) in named_in(&book, chapter, v, word.as_deref()) {
            let b = item(crate::i18n::t("Who is {}").replace("{}", &name));
            b.set_widget_name("menu-character");
            let (c, p) = (self.ctx.clone(), pop.clone());
            b.connect_clicked(move |_| {
                p.popdown();
                let c = c.clone();
                glib::idle_add_local_once(move || c.open_character(i));
            });
        }
        if let Some(word) = word.clone() {
            body.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
            let study = item(format!("{} “{word}”", crate::i18n::t("Word study:")));
            study.set_widget_name("menu-word-study");
            let search = item(format!("{} “{word}”", crate::i18n::t("Search the Bible for")));
            search.set_widget_name("menu-search");
            let me = self.clone();
            let p = pop.clone();
            let w2 = word.clone();
            study.connect_clicked(move |_| {
                p.popdown();
                me.word_study_for(v, &w2);
            });
            let me = self.clone();
            let p = pop.clone();
            search.connect_clicked(move |_| {
                p.popdown();
                me.ctx.open_search(&word);
            });
        }
        let text = |me: &Reader, r: &Ref| me.primary().and_then(|m| m.verse_plain(&r.book, r.chapter, r.verse).map(|t| (t, m.abbreviation())));
        {
            let (me, p, r) = (self.clone(), pop.clone(), r.clone());
            copy.connect_clicked(move |b| {
                p.popdown();
                if let Some((t, abbr)) = text(&me, &r) {
                    b.clipboard().set_text(&format!("“{t}” — {r} ({abbr})"));
                    me.ctx.toast(crate::i18n::t("Verse copied").as_str());
                }
            });
        }
        {
            let (me, p, r) = (self.clone(), pop.clone(), r.clone());
            copy_text.connect_clicked(move |b| {
                p.popdown();
                if let Some((t, _)) = text(&me, &r) {
                    b.clipboard().set_text(&t);
                    me.ctx.toast(crate::i18n::t("Verse copied").as_str());
                }
            });
        }
        {
            let (me, p) = (self.clone(), pop.clone());
            highlight.connect_clicked(move |_| {
                p.popdown();
                if let Some(row) = me.row_for(v) {
                    me.show_verse_popover(&row, v);
                }
            });
        }
        let asked = Rc::new(Cell::new(false));
        if later {
            let (w, asked) = (self.me.borrow().clone(), asked.clone());
            pop.connect_closed(move |_| {
                let (w, asked) = (w.clone(), asked.clone());
                // once the focus is back on the verse: that settles the
                // page, and then it can hold its place as the text reflows
                glib::timeout_add_local_once(std::time::Duration::from_millis(60), move || {
                    if let Some(r) = w.upgrade().filter(|_| !asked.get()) {
                        r.panel_stack.set_visible_child_name("xrefs");
                        r.update_panel();
                    }
                });
            });
        }
        for (b, section) in [(&note, "notes"), (&xrefs, "xrefs"), (&commentary, "commentary")] {
            let (me, p, asked) = (self.clone(), pop.clone(), asked.clone());
            b.connect_clicked(move |_| {
                asked.set(true);
                p.popdown();
                me.panel_stack.set_visible_child_name(section);
                me.update_panel();
                if section == "notes" {
                    me.note_view.grab_focus();
                }
            });
        }
        pop.set_child(Some(&body));
        self.hang(&pop);
        pop
    }

    /// Word study for an English word of a verse: the original word whose
    /// gloss has it, from the interlinear data (loaded in the background).
    fn word_study_for(self: &Rc<Self>, v: u16, word: &str) {
        let (book, chapter) = {
            let st = self.state.borrow();
            (st.book.clone(), st.chapter)
        };
        let Some(pack) = bible_step::Pack::for_book(&book) else { return };
        if !bible_step::is_installed(pack) {
            // the Bible may carry the word's number itself, as the King James does
            let own = self.primary().and_then(|m| m.verse_spans(&book, chapter, v)).and_then(|s| strong_in(&s, word));
            match own {
                Some(s) => {
                    self.ctx.word_asked.replace(Some((word.to_string(), Ref::new(&book, chapter, v).to_string())));
                    self.ctx.open_word_study(&s)
                }
                None => {
                    let c = self.ctx.clone();
                    let what = if pack == bible_step::Pack::HebrewOt { "Word study here needs the Hebrew download" } else { "Word study here needs the Greek download" };
                    self.ctx.toast_action(&crate::i18n::t(what), &crate::i18n::t("Get It"), move || c.go("library"));
                }
            }
            return;
        }
        let me = self.clone();
        let word = word.to_lowercase();
        let spans = self.primary().and_then(|m| m.verse_spans(&book, chapter, v)).unwrap_or_default();
        glib::spawn_future_local(async move {
            let il = gtk::gio::spawn_blocking(move || bible_step::Interlinear::get(pack)).await.ok().flatten();
            let at = Ref::new(&book, chapter, v).to_string();
            let strong = il.and_then(|il| point::behind(il.verse(&book, chapter, v), &spans, &word, 0).map(|w| w.strong.clone()).or_else(|| strong_for(il.verse(&book, chapter, v), &word)));
            match strong {
                Some(s) => {
                    me.ctx.word_asked.replace(Some((word, at)));
                    me.ctx.open_word_study(&s)
                }
                None => me.ctx.toast(&format!("{} “{word}”", crate::i18n::t("No original word found for"))),
            }
        });
    }

    fn say_highlighted(&self, id: &str) {
        if let Some(c) = self.ctx.config.borrow().colour(id) {
            self.ctx.toast(&format!("{} “{}”", crate::i18n::t("Highlighted as"), c.name));
        }
    }

    fn set_highlight(&self, v: u16, id: &str) {
        self.edit_ranges(|n| {
            if id.is_empty() {
                n.highlights.remove(&v);
                n.ranges.retain(|r| r.verse != v);
            } else {
                n.highlights.insert(v, id.to_string());
            }
        });
    }

    /// Select a verse and open its note in the side panel, ready to type.
    fn open_note(&self, v: u16) {
        self.state.borrow_mut().sel = v;
        self.mark_selected();
        self.update_panel();
        // (first: the panel opens on what's asked for, and nothing else. It
        // opened the commentary too, on someone who only wanted to write)
        self.panel_stack.set_visible_child_name("notes");
        self.panel_toggle.set_active(true);
        self.split.set_show_sidebar(true);
        self.note_view.grab_focus();
    }

    /// The Cross-references section: the verse's links, most votes first,
    /// coloured by how far apart they are; a few, or all of them.
    fn fill_xrefs(&self) {
        while let Some(c) = self.xref_list.first_child() {
            self.xref_list.remove(&c);
        }
        let (book, chapter, sel) = {
            let st = self.state.borrow();
            (st.book.clone(), st.chapter, st.sel)
        };
        let here = if sel > 0 { Ref::new(&book, chapter, sel).to_string() } else if chapter > 0 { Ref::new(&book, chapter, 0).to_string() } else { String::new() };
        self.panel_ref.set_text(&here);
        if sel == 0 || chapter == 0 {
            self.panel_stack.note("xrefs", "");
            self.xref_none.set_text(&crate::i18n::t("Pick a verse to see its cross-references."));
            self.xref_none.set_visible(true);
            self.xref_more.set_visible(false);
            return;
        }
        if !self.panel_stack.is_on("xrefs") {
            return;
        }
        let links = panel::links_of(&book, chapter, sel);
        self.panel_stack.note("xrefs", &links.len().to_string());
        self.xref_none.set_visible(links.is_empty());
        self.xref_none.set_text(&format!("{} {here}.", crate::i18n::t("No cross-references for")));
        let books = bible_core::plans::books();
        let from = books.iter().position(|b| *b == book).unwrap_or(0);
        let shown = if self.xref_all.get() { links.len() } else { links.len().min(5) };
        let bible = self.primary();
        for ((b, c, v), _) in links.iter().take(shown) {
            let code = books[*b as usize];
            let r = Ref::new(code, *c, *v);
            let (red, green, blue) = panel::distance_colour(from, *b as usize);
            let dot = gtk::Label::new(None);
            dot.set_markup(&format!("<span foreground=\"#{:02x}{:02x}{:02x}\">●</span>", (red * 255.0) as u8, (green * 255.0) as u8, (blue * 255.0) as u8));
            dot.set_valign(gtk::Align::Start);
            let name = gtk::Label::new(Some(&r.to_string()));
            name.add_css_class("heading");
            name.set_xalign(0.0);
            let text = gtk::Label::new(bible.as_ref().and_then(|m| m.verse_plain(code, *c, *v)).as_deref());
            text.set_wrap(true);
            text.set_xalign(0.0);
            text.set_lines(3);
            text.set_ellipsize(gtk::pango::EllipsizeMode::End);
            text.set_max_width_chars(1);
            text.set_hexpand(true);
            text.add_css_class("xref-text");
            let col = gtk::Box::new(gtk::Orientation::Vertical, 2);
            col.append(&name);
            col.append(&text);
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            row.append(&dot);
            row.append(&col);
            let lr = gtk::ListBoxRow::new();
            lr.set_child(Some(&row));
            lr.set_tooltip_text(Some(&format!("{} {}", crate::i18n::t("Read"), r)));
            // read out with its words, not the reference alone
            lr.update_property(&[gtk::accessible::Property::Label(&format!("{r}: {}", text.text()))]);
            // (opened by the list's row-activated: a click, or Return)
            lr.set_widget_name(&tabs::osis(&r));
            self.xref_list.append(&lr);
        }
        self.xref_more.set_visible(links.len() > 5);
        self.xref_more.set_label(&if self.xref_all.get() { crate::i18n::t("Show fewer") } else { format!("{} {}", crate::i18n::t("Show all"), links.len()) });
    }

    /// The passage button: "Colossians 1", or "Col 1" in a narrow window.
    fn show_passage_name(&self) {
        let (long, short) = self.passage_names.borrow().clone();
        self.passage_btn.set_label(if self.narrow.get() && !short.is_empty() { &short } else { &long });
        self.passage_btn.set_tooltip_text(Some(&long));
        // a longer name takes more of the window than was reckoned with
        self.fit_soon();
    }

    fn update_panel(&self) {
        // a note still waiting to be saved, before its text is replaced
        self.flush_note();
        {
            let st = self.state.borrow();
            crate::report::did(&format!("passage {} {}:{} in {}", st.book, st.chapter, st.sel, self.ctx.config.borrow().bible));
        }
        self.fill_xrefs();
        self.fill_fathers();
        self.update_commentary();
        {
            let st = self.state.borrow();
            if st.chapter == 0 {
                self.map.set_book(&st.book);
            } else {
                self.map.set_chapter(&st.book, st.chapter, st.sel);
            }
        }
        if let Some(me) = self.me.borrow().upgrade() {
            me.update_interlinear();
        }
        let (book, chapter, sel, hl) = {
            let st = self.state.borrow();
            (st.book.clone(), st.chapter, st.sel, st.notes.highlights.get(&st.sel).cloned())
        };
        self.loading_note.set(true);
        if sel > 0 {
            let at = Ref::new(&book, chapter, sel).to_string();
            self.note_ref.set_text(&at);
            self.note_view.update_property(&[gtk::accessible::Property::Label(&format!("{} {at}", crate::i18n::t("Your note on")))]);
            let readable = self.ctx.notes().try_load(&book, chapter);
            self.note_view.set_sensitive(readable.is_ok());
            self.note_bar.set_marks(self.ctx.config.borrow().note_marks);
            // the note being written isn't put in again: that would move the
            // cursor, and take the space just typed at its end
            let at = Some((book.clone(), chapter, sel));
            // as the file has it now, which can be newer than the page; or
            // the words the disk wouldn't take, still here
            let on_disk = readable.as_ref().ok().and_then(|n| n.notes.get(&sel).cloned()).unwrap_or_default();
            let kept = self.unsaved.borrow().iter().find(|u| Some(&u.at) == at.as_ref()).map(|u| (u.text.clone(), u.had.clone()));
            let (note, had) = kept.unwrap_or_else(|| (on_disk.clone(), on_disk));
            *self.note_had.borrow_mut() = had;
            let same = *self.note_at.borrow() == at && crate::note_format::all_text(&self.note_view.buffer()).trim() == note.trim();
            if !same {
                self.note_view.buffer().set_text(&note);
            }
            *self.note_at.borrow_mut() = at;
            let path = self.ctx.notes().chapter_path(&book, chapter);
            let shown = path
                .strip_prefix(dirs::home_dir().unwrap_or_default())
                .map(|p| format!("~/{}", p.display()))
                .unwrap_or_else(|_| path.display().to_string());
            self.note_status.set_text(&match readable {
                // (not "saved" under an empty box)
                Ok(n) => if n.notes.get(&sel).is_some_and(|x| !x.trim().is_empty()) { format!("{} {shown}", crate::i18n::t("Saved in")) } else { crate::i18n::t("What you write is saved as you type.") },
                Err(e) => format!("This chapter’s notes can’t be opened, so they’re left as they are: {e}. The file is {shown}"),
            });
            self.note_files.set_visible(true);
        } else {
            *self.note_at.borrow_mut() = None;
            self.note_ref.set_text("Select a verse to write a note");
            self.note_view.buffer().set_text("");
            self.note_view.set_sensitive(false);
            self.note_status.set_text("Your notes are files of your own, one for each chapter. Any text editor opens them, and note apps like Obsidian.");
            self.note_files.set_visible(false);
        }
        while let Some(c) = self.hl_box.first_child() {
            self.hl_box.remove(&c);
        }
        if let Some(id) = hl {
            if let Some(c) = self.ctx.config.borrow().colour(&id) {
                let dot = crate::hexbox::dot(14, c.hex.clone(), false);
                let l = gtk::Label::new(Some(&format!("Highlighted · {}", c.name)));
                l.add_css_class("caption");
                self.hl_box.append(&dot);
                self.hl_box.append(&l);
            }
        }
        self.loading_note.set(false);
    }

    fn update_commentary(&self) {
        let Some(c) = self.commentary() else { return };
        let (book, chapter, sel) = {
            let st = self.state.borrow();
            (st.book.clone(), st.chapter, st.sel)
        };
        if chapter == 0 {
            self.com_ref.set_text(&self.ctx.plain_name(&c.name));
            self.com_none.set_visible(false);
            self.com_text.set_markup("<i>The book’s introduction is shown in the main view. Open a chapter to see the commentary for each verse.</i>");
            return;
        }
        let (head, mut text) = commentary_entry(&c, &book, chapter, sel.max(1), self.dark());
        // (asked only when the verse has nothing: the whole book is looked at)
        if text.contains("Nothing on this verse") {
            if let Some(said) = crate::sections::not_on_this_book(&self.ctx, &c, &book) {
                text = glib::markup_escape_text(&said).to_string();
            }
        }
        self.com_ref.set_text(&head);
        self.com_text.set_markup(&text);
        let missing = sel > 0 && crate::sections::no_part_on(&self.com_text.text(), sel);
        // the same part given to several verses, and not to this one, ends there
        let ends = missing && c.commentary_for(&book, chapter, sel).is_some_and(|(at, s)| at > 1 && at < sel && c.commentary_for(&book, chapter, at - 1).is_some_and(|(b, t)| b == at - 1 && format!("{s:?}") == format!("{t:?}")));
        let whose = self.ctx.plain_name(&c.name);
        self.panel_stack.note("commentary", &whose);
        self.com_none.set_text(&format!("{whose} {} {sel}. {}", crate::i18n::t("has no part of its own on verse"), crate::i18n::t(if ends { "This is the part before it, on other verses." } else { "This is the part before it, which may go on to it." })));
        self.com_none.set_visible(missing);
        let whole = self.com_text.text();
        self.com_text.update_property(&[gtk::accessible::Property::Label(crate::sections::words_on(&whole, sel.max(1)))]);
        self.com_to_verse(sel.max(1));
    }

    /// An entry on a whole chapter, in parts ("Verses 9-15"): brings the
    /// part on this verse to the top.
    fn com_to_verse(&self, v: u16) {
        let Some(scroll) = self.com_text.ancestor(gtk::ScrolledWindow::static_type()).and_downcast::<gtk::ScrolledWindow>() else { return };
        let text = self.com_text.text().to_string();
        let at = crate::sections::part_on(&text, v);
        let l = self.com_text.clone();
        let turn = self.com_turn.get() + 1;
        self.com_turn.set(turn);
        let (w, tries) = (self.me.borrow().clone(), Cell::new(0));
        // the text's lines change while the panel takes its width: the place
        // is found again till it stands still (unless you scroll: `com_turn`
        // moves on then)
        let (put, same) = (Cell::new(None::<f64>), Cell::new(0));
        // once the new text is laid out, and only for the latest verse
        glib::timeout_add_local(std::time::Duration::from_millis(80), move || {
            if w.upgrade().is_none_or(|r| r.com_turn.get() != turn) {
                return glib::ControlFlow::Break;
            }
            tries.set(tries.get() + 1);
            if scroll.vadjustment().upper() <= 1.0 && tries.get() < 40 {
                return glib::ControlFlow::Continue;
            }
            let y = at
                .and_then(|i| {
                    let (_, oy) = l.layout_offsets();
                    let y = oy + l.layout().index_to_pos(i as i32).y() / gtk::pango::SCALE;
                    let inside = scroll.child().and_then(|v| v.first_child()).unwrap_or_else(|| l.clone().upcast());
                    l.compute_point(&inside, &gtk::graphene::Point::new(0.0, y as f32)).map(|p| p.y() as f64)
                })
                .unwrap_or(0.0);
            // the part at the very top keeps the commentary's name over it
            let y = if at == Some(0) { 0.0 } else { (y - 6.0).max(0.0) };
            let adj = scroll.vadjustment();
            let y = y.min((adj.upper() - adj.page_size()).max(0.0));
            same.set(if put.get().is_some_and(|p| (p - y).abs() < 1.0 && (adj.value() - y).abs() < 1.0) { same.get() + 1 } else { 0 });
            adj.set_value(y);
            put.set(Some(y));
            if same.get() >= 5 || tries.get() > 60 {
                return glib::ControlFlow::Break;
            }
            glib::ControlFlow::Continue
        });
    }

    fn schedule_note_save(self: &Rc<Self>) {
        if self.loading_note.get() {
            return;
        }
        *self.note_waits.borrow_mut() = {
            let st = self.state.borrow();
            (st.sel > 0).then(|| (st.book.clone(), st.chapter, st.sel))
        };
        let gen = self.save_gen.get() + 1;
        self.save_gen.set(gen);
        self.note_status.set_text("Editing…");
        let w = Rc::downgrade(self);
        glib::timeout_add_local_once(std::time::Duration::from_millis(700), move || {
            let Some(r) = w.upgrade() else { return };
            if r.save_gen.get() != gen || !r.flush_note() {
                return;
            }
            // the note's mark beside the verse; not under an open menu, which
            // would go with the page: that waits until it closes
            if r.menu.upgrade().is_some() {
                r.redraw.set(true);
            } else {
                let focus = r.note_view.has_focus();
                r.render_in_place();
                if focus {
                    r.note_view.grab_focus();
                }
            }
            r.note_status.set_text("Saved");
            r.ctx.say(&crate::i18n::t("Saved"));
        });
    }

    /// Save the note being written, if it still waits to be, on the verse it
    /// was written for. False if nothing waited or it couldn't be saved:
    /// then it goes on waiting, and is tried again the next time.
    fn flush_note(&self) -> bool {
        if let Some(at) = self.note_waits.borrow_mut().take() {
            let text = crate::note_format::all_text(&self.note_view.buffer());
            let had = self.note_had.borrow().clone();
            let mut un = self.unsaved.borrow_mut();
            un.retain(|u| u.at != at);
            un.push(Unsaved { at, text, had });
        }
        let waiting = self.unsaved.take();
        let any = !waiting.is_empty();
        let mut failed = None;
        for u in waiting {
            let (book, chapter, verse) = &u.at;
            let text = u.text.trim();
            let mut both = false;
            let saved = self.ctx.notes().update(book, *chapter, |n| {
                let now = n.notes.get(verse).map(|t| t.trim().to_string()).unwrap_or_default();
                // changed somewhere else since it was read: keep both
                both = !now.is_empty() && now != u.had.trim() && !text.contains(&now);
                if both && !text.is_empty() {
                    n.notes.insert(*verse, format!("{now}\n\n{text}"));
                } else if both || !text.is_empty() {
                    n.notes.insert(*verse, if both { now } else { text.to_string() });
                } else {
                    n.notes.remove(verse);
                }
            });
            match saved {
                Ok(_) => {
                    // read back: the file says some things its own way
                    let n = self.ctx.notes().load(book, *chapter);
                    if both {
                        self.ctx.toast(crate::i18n::t("This note was changed somewhere else too. Both are kept.").as_str());
                    }
                    if self.note_at.borrow().as_ref() == Some(&u.at) {
                        *self.note_had.borrow_mut() = n.notes.get(verse).cloned().unwrap_or_default();
                    }
                    let mut st = self.state.borrow_mut();
                    if st.book == *book && st.chapter == *chapter {
                        st.notes = n;
                    }
                }
                Err(e) => {
                    failed = Some(e);
                    self.unsaved.borrow_mut().push(u);
                }
            }
        }
        if let Some(e) = &failed {
            self.note_status.set_text(&format!("Couldn’t save: {e}"));
            self.ctx.toast(&format!("Couldn’t save your note yet: {e}"));
        }
        any && failed.is_none()
    }
}

impl Section for Reader {
    fn id(&self) -> &'static str {
        "bible"
    }
    fn set_narrow(&self, on: bool) {
        // the side panel slides over the text instead of beside it, and the
        // Original goes under the text instead of beside it
        self.split.set_collapsed(on);
        self.narrow_layout.set(on);
        self.squeezed.set(None);
        self.compact_header(on);
        self.fit_soon();
    }
    fn title(&self) -> &'static str { crate::i18n::ts("Bible") }
    fn icon(&self) -> &'static str {
        "bibleapp-book-symbolic"
    }
    fn widget(&self) -> gtk::Widget {
        self.root.clone().upcast()
    }
    fn keep(&self) {
        self.flush_note();
        // the side panel, as you leave it
        // (side by side, or a small window, closes it by itself)
        let open = self.split.shows_sidebar();
        let on = self.panel_stack.visible_child_name().map(|n| n.to_string()).unwrap_or_default();
        let yours = self.seen.get() && !self.split.is_collapsed() && self.primary().is_some() && !self.par_toggle.is_active();
        if yours && (self.ctx.config.borrow().side_panel != open || self.ctx.config.borrow().side_panel_on != on) {
            {
                let mut c = self.ctx.config.borrow_mut();
                c.side_panel = open;
                c.side_panel_on = on;
            }
            self.ctx.save_config();
        }
        // where you are, for "Continue reading". (Drawn again out of sight,
        // the verses have no height: that said you were on the last one.)
        if self.seen.get() && self.scroller.is_mapped() && self.state.borrow().chapter > 0 {
            let at = self.scroller.vadjustment().value();
            let (rows, sel) = (self.verse_rows(), self.state.borrow().sel);
            // the verse you're on while it's in sight, as the header says it
            let on = sel > 1 && rows.iter().any(|(v, t, b)| *v == sel && *b > at && *t < at + self.scroller.vadjustment().page_size());
            let v = if on {
                sel
            } else if at > 0.0 {
                study::verse_at(&rows, at + 90.0).unwrap_or(0)
            } else {
                0
            };
            if self.ctx.config.borrow().verse != v {
                self.ctx.config.borrow_mut().verse = v;
                self.ctx.save_config();
            }
        }
    }
    fn refresh(&self) {
        self.fill_versions();
        self.fill_books();
        self.fill_tabs();
        self.render_in_place();
    }
    /// The reading Bible may have been changed elsewhere (the cross-reference
    /// views' version menu): catch up when shown.
    fn shown(&self) {
        self.seen.set(true);
        self.ctx.reader_seen.set(true);
        // opened in a window too small for all that's open: make room now, not
        // only when it next changes size
        self.fit_soon();
        if !self.ctx.config.borrow().reading_begun {
            self.ctx.config.borrow_mut().reading_begun = true;
            self.ctx.save_config();
        }
        // (the one it finds, for someone who never picked one)
        let want = self.ctx.bible().map(|m| m.name.clone()).unwrap_or_default();
        let showing = self.versions.borrow().get(self.version_dd.selected() as usize).cloned();
        if showing.as_deref().unwrap_or_default() != want {
            self.refresh();
            return;
        }
        // notes and highlights changed on the Notes page or outside the app
        let (book, chapter, had) = {
            let st = self.state.borrow();
            (st.book.clone(), st.chapter, st.notes.clone())
        };
        if chapter > 0 && self.ctx.notes().load(&book, chapter) != had {
            self.render_in_place();
        }
        // and a volume of the fathers downloaded or removed
        self.fill_fathers();
    }
}

impl Reader {
    /// How wide the window is, once the reader is in one.
    fn window_width(&self) -> Option<i32> {
        let win = self.root.root()?.downcast::<gtk::Window>().ok()?;
        let w = if win.width() > 0 { win.width() } else { win.default_width() };
        (w > 0).then_some(w)
    }

    /// Whether the reader is laid out wider than the window has room for.
    fn past_the_edge(&self) -> bool {
        let Some(win) = self.root.root() else { return false };
        self.split.is_mapped() && self.split.compute_bounds(&win).is_some_and(|b| (b.x() + b.width()).ceil() as i32 > win.width() + 1)
    }

    /// The narrowest each part can be: the app's sidebar (when shown), the
    /// reader with the Original pane or a second version, and the study panel
    /// (when shown). Added up directly, so a panel that is still sliding
    /// out doesn't count.
    fn needed(&self) -> (i32, i32, i32) {
        let min = |w: Option<gtk::Widget>| w.map(|w| w.measure(gtk::Orientation::Horizontal, -1).0).unwrap_or(0);
        // (a pane is never narrower than it's told to be, whatever is in it)
        let least = |s: &adw::OverlaySplitView| min(s.sidebar()).max(s.min_sidebar_width().ceil() as i32);
        let app = match self.ctx.split.get() {
            Some(s) if s.shows_sidebar() && !s.is_collapsed() => least(s),
            _ => 0,
        };
        let panel = if self.split.shows_sidebar() && !self.split.is_collapsed() { least(&self.split) } else { 0 };
        (app, min(self.split.content()), panel)
    }

    /// Make what's open fit the window: when the Original pane or a second
    /// version needs more room than there is, the study panel steps aside,
    /// then the app's sidebar. Nothing is ever cut off at the edge.
    pub(super) fn fit_width(&self) {
        self.fit_width_with(0);
    }

    /// The same, before something `extra` pixels wide opens, so the window
    /// never has to be too narrow even for a moment.
    pub(super) fn fit_width_with(&self, extra: i32) {
        let Some(width) = self.window_width() else { return };
        // the row of tabs holds what fits it now
        if self.tabs_wide.replace(self.under.root.width()) != self.under.root.width() {
            self.fill_tabs();
        }
        let (app, reader, panel) = self.needed();
        let reader = reader.max(self.text_min() + extra);
        // the header folded down to fit, and there's room for all of it again
        if let Some(full) = self.squeezed.get().filter(|_| !self.narrow_layout.get()) {
            if app + full.max(reader) + panel <= width {
                self.squeezed.set(None);
                self.compact_header(false);
                return self.fit_soon();
            }
        }
        let mut changed = false;
        if app + reader + panel > width && panel > 0 {
            // at once: sliding away, it kept the page wider than its window for
            // as long as it slid (the owner's log at half a screen)
            if let Some(g) = gtk::Settings::default() {
                let moves = g.is_gtk_enable_animations();
                g.set_gtk_enable_animations(false);
                self.split.set_show_sidebar(false);
                g.set_gtk_enable_animations(moves);
            } else {
                self.split.set_show_sidebar(false);
            }
            changed = true;
        }
        if app + reader > width && app > 0 {
            self.ctx.set_sidebar(false);
            changed = true;
        } else if reader > width && !changed && !self.narrow.get() {
            self.squeezed.set(Some(reader));
            self.compact_header(true);
            changed = true;
        }
        // a panel that steps aside leaves its switches in the header: that
        // needs room in its turn. (Each step takes something away, so it ends)
        if changed {
            self.fit_soon();
        }
    }

    /// The header with what a small window has room for, or all of it.
    fn compact_header(&self, on: bool) {
        // no verse button (a click on a verse picks it)
        self.narrow.set(on);
        self.verse_btn.set_visible(!on);
        // no previous/next arrows: the passage menu changes chapter, and the
        // panel's switches need the room (half a laptop screen)
        for a in &self.arrows {
            a.set_visible(!on);
        }
        // the menus closer and without their arrows: two versions take two
        self.nav_box.set_spacing(if on { 0 } else { 6 });
        let mut c = self.nav_box.first_child();
        while let Some(w) = c {
            c = w.next_sibling();
            for b in std::iter::once(w.clone()).chain(w.first_child()).filter_map(|w| w.downcast::<gtk::MenuButton>().ok()) {
                b.set_always_show_arrow(!on);
            }
        }
        // the round of icons a little closer: five switches and the views
        if let Some(h) = self.nav_box.ancestor(adw::HeaderBar::static_type()) {
            if on {
                h.add_css_class("tight");
            } else {
                h.remove_css_class("tight");
            }
        }
        self.show_passage_name();
        self.panel_stack.set_compact(on);
    }

    /// The narrowest the text column alone can be.
    fn text_min(&self) -> i32 {
        self.content_stack.measure(gtk::Orientation::Horizontal, -1).0
    }

    /// Check the fit again whenever the window changes size.
    fn hook_fit(&self) {
        if self.fit_hooked.get() {
            return;
        }
        let Some(win) = self.root.root().and_then(|r| r.downcast::<gtk::Window>().ok()) else { return };
        self.fit_hooked.set(true);
        let w = self.me.borrow().clone();
        let check = move || {
            let w = w.clone();
            glib::idle_add_local_once(move || {
                if let Some(r) = w.upgrade() {
                    r.fit_width();
                    r.besides_fit();
                }
            });
        };
        let c = check.clone();
        win.connect_default_width_notify(move |_| c());
        // (the window says its new width before the text has it)
        let w = self.me.borrow().clone();
        self.scroller.hadjustment().connect_page_size_notify(move |_| {
            let w = w.clone();
            glib::idle_add_local_once(move || {
                if let Some(r) = w.upgrade() {
                    r.besides_fit();
                }
            });
        });
        win.connect_maximized_notify(move |_| check());
    }

    /// After something opens, check the fit once GTK has laid it out.
    pub(super) fn fit_soon(&self) {
        self.hook_fit();
        let w = self.me.borrow().clone();
        glib::idle_add_local_once(move || {
            if let Some(r) = w.upgrade() {
                r.fit_width();
            }
        });
    }
}

use crate::sections::{commentary_entry, commentary_module};
#[cfg(test)]
use crate::sections::{entry_end, verse_range};

/// Roman numerals for printed chapter headings.
fn roman(mut n: u16) -> String {
    const T: [(u16, &str); 13] = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut s = String::new();
    for (v, r) in T {
        while n >= v {
            s.push_str(r);
            n -= v;
        }
    }
    s
}

/// "King James Version" or "Septuagint in American English 2012 · Old
/// Testament only": what a version is, under its short name in the menu.
fn version_note(m: &Module) -> String {
    let ot = m.raw_entry("Gen", 1, 1).is_some();
    let nt = m.raw_entry("Matt", 1, 1).is_some();
    let scope = match (ot, nt) {
        (true, false) => " · Old Testament only",
        (false, true) => " · New Testament only",
        _ => "",
    };
    format!("{}{scope}", m.description())
}

#[cfg(test)]
mod panel_start_tests {
    use super::*;

    #[test]
    fn with_no_commentary_the_side_panel_starts_closed() {
        crate::testutil::gtk_test(|| {
            let r = Reader::new(&crate::testutil::ctx());
            r.panel_decided.set(false); // as on a first start
            r.ctx.config.borrow_mut().side_panel_on.clear();
            r.start_panel(false);
            assert!(!r.split.shows_sidebar(), "no empty panel beside the text");
            // later reads of the library leave the reader's choice alone
            r.panel_toggle.set_active(true);
            r.start_panel(false);
            assert!(r.split.shows_sidebar(), "opened by hand, it stays open");
        });
    }

    #[test]
    fn the_side_panel_starts_as_you_left_it() {
        crate::testutil::gtk_test(|| {
            let r = Reader::new(&crate::testutil::ctx());
            r.panel_decided.set(false);
            r.panel_toggle.set_active(false);
            // a new install: the text alone
            r.ctx.config.borrow_mut().side_panel = false;
            r.start_panel(true);
            assert!(!r.split.shows_sidebar(), "it doesn't open by itself");
            // left open last time
            r.panel_decided.set(false);
            r.ctx.config.borrow_mut().side_panel = true;
            r.start_panel(true);
            assert!(r.split.shows_sidebar());
            r.panel_toggle.set_active(false);
            r.start_panel(true);
            assert!(!r.split.shows_sidebar(), "closed by hand, it stays closed");
        });
    }

    #[test]
    fn reading_the_library_decides_the_panel_from_what_is_installed() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let have = ctx.lib().of_kind(Kind::Commentary).iter().any(|m| m.is_readable());
            let r = Reader::new(&ctx); // reads the library as it starts
            assert_eq!(r.split.shows_sidebar(), have, "open only with a commentary installed ({have})");
        });
    }
}

#[cfg(test)]
mod roman_tests {
    #[test]
    fn numerals() {
        assert_eq!(super::roman(1), "I");
        assert_eq!(super::roman(14), "XIV");
        assert_eq!(super::roman(150), "CL");
    }
}

#[cfg(test)]
mod range_tests {
    use super::*;

    #[test]
    fn an_entry_covers_the_verses_until_the_next_one() {
        // entries start at 1 and 9
        let at = |x: u16| Some(if x < 9 { 1 } else { 9 });
        assert_eq!(entry_end(1, 4, 21, at), 8);
        assert_eq!(entry_end(9, 16, 21, at), 21);
        assert_eq!(entry_end(1, 1, 1, at), 1);
    }

    #[test]
    fn ranges_read_naturally() {
        assert_eq!(verse_range("John", 3, 1, 8), "John 3:1–8");
        assert_eq!(verse_range("John", 3, 16, 16), "John 3:16");
    }
}

/// The word under a point of a label (letters and apostrophes), if any.
fn word_at(label: &gtk::Label, x: f64, y: f64) -> Option<String> {
    let layout = label.layout();
    let (ox, oy) = label.layout_offsets();
    let s = gtk::pango::SCALE as f64;
    let (inside, index, _) = layout.xy_to_index(((x - ox as f64) * s) as i32, ((y - oy as f64) * s) as i32);
    if !inside {
        return None;
    }
    let text = layout.text();
    word_around(text.as_str(), index as usize)
}

/// The word around a byte position in a text: two letters or more.
fn word_around(text: &str, at: usize) -> Option<String> {
    word_range(text, at).map(|(a, b)| text[a..b].to_string())
}

/// The same word's first byte, and the one after its last.
fn word_range(text: &str, at: usize) -> Option<(usize, usize)> {
    let is_word = |c: char| c.is_alphabetic() || c == '\'' || c == '’';
    let at = (0..=at.min(text.len())).rev().find(|i| text.is_char_boundary(*i))?;
    let start = text[..at].char_indices().rev().take_while(|(_, c)| is_word(*c)).last().map(|(i, _)| i).unwrap_or(at);
    let end = text[at..].char_indices().find(|(_, c)| !is_word(*c)).map(|(i, _)| at + i).unwrap_or(text.len());
    let quote = |c: char| c == '\'' || c == '’';
    let w = text[start..end].trim_start_matches(quote);
    let start = end - w.len();
    let w = w.trim_end_matches(quote);
    (w.chars().filter(|c| c.is_alphabetic()).count() >= 2).then_some((start, start + w.len()))
}

/// The Strong's number of the verse's original word whose gloss has this
/// English word (whole word, any case).
/// The Strong's number a Bible's own text gives an English word of a verse.
fn strong_in(spans: &[bible_sword::markup::Span], english: &str) -> Option<String> {
    let english = english.to_lowercase();
    spans
        .iter()
        .filter(|s| s.note.is_none())
        .find(|s| s.strong.is_some() && s.text.to_lowercase().split(|c: char| !c.is_alphabetic()).any(|w| w == english))
        .and_then(|s| s.strong.clone())
}

fn strong_for(words: &[bible_step::Word], english: &str) -> Option<String> {
    let english = english.to_lowercase();
    words
        .iter()
        .find(|w| w.gloss.to_lowercase().split(|c: char| !c.is_alphabetic()).any(|g| g == english))
        .map(|w| w.strong.clone())
}
