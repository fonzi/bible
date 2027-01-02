//! A study's own notes: titled pages in a folder beside the study's file,
//! `Studies/<name>/<title>.md`, and the page that lists them together with the
//! notes on the chapters the study is open at.

use crate::ctx::Ctx;
use crate::i18n::t;
use crate::note_about::{self, At};
use adw::prelude::*;
use bible_core::notes::{self, NotesStore};
use gtk::glib;
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// One of them, as its file has it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Own {
    pub path: PathBuf,
    /// what another program put over it (tags…), kept as it is
    front: String,
    pub title: String,
    pub text: String,
    /// the file's text as last read or written; None while there's no file
    disk: Option<String>,
}

fn parse(path: &Path, text: String) -> Own {
    let (title, body) = note_about::titled(path, &text);
    let plain = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let front = plain[..plain.len() - note_about::without_front(&plain).len()].to_string();
    Own { path: path.to_path_buf(), front, title, text: notes::unlinkify(&body), disk: Some(text) }
}

/// A study's own notes, the last written first.
pub fn own(notes_dir: &Path, study: &str) -> Vec<Own> {
    let Some(dir) = crate::studies::folder(notes_dir, study) else { return vec![] };
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        // (one changed on two computers is settled on the Notes page)
        .filter(|p| p.extension().is_some_and(|x| x == "md") && !notes::copy_of(p).is_some_and(|of| of.exists() && !p.to_string_lossy().ends_with(").md")))
        .map(|p| (std::fs::metadata(&p).and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH), p))
        .collect();
    files.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    files.into_iter().filter_map(|(_, p)| notes::read_text(&p).ok().flatten().map(|s| parse(&p, s))).collect()
}

/// The notes on the chapters its tabs are at, in the tabs' order.
pub fn on_its_text(store: &NotesStore, notes_dir: &Path, study: &str) -> Vec<(At, String)> {
    let Some(s) = crate::studies::load(notes_dir, study) else { return vec![] };
    let mut seen: Vec<(String, u16)> = vec![];
    for tab in s.tabs.iter().filter(|t| !t.beside && t.chapter > 0) {
        if !seen.contains(&(tab.book.clone(), tab.chapter)) {
            seen.push((tab.book.clone(), tab.chapter));
        }
    }
    seen.into_iter().flat_map(|(b, c)| crate::note_print::notes_in(&store.load(&b, c), &b, c)).collect()
}

/// One that has no file yet: that comes with its first words.
pub fn new(notes_dir: &Path, study: &str) -> Own {
    Own { path: crate::studies::folder(notes_dir, study).unwrap_or_else(|| crate::studies::dir(notes_dir)), ..Own::default() }
}

/// A name for it in its folder that no other file has.
fn free(dir: &Path, title: &str) -> PathBuf {
    let base = bible_import::write::file_name(if title.trim().is_empty() { "Untitled" } else { title });
    (1..).map(|i| dir.join(if i == 1 { format!("{base}.md") } else { format!("{base} {i}.md") })).find(|p| !p.exists()).expect("a free name")
}

/// Writes it. Changed somewhere else since it was read, that version is kept
/// beside it: its name is given back.
pub fn save(o: &mut Own, title: &str, text: &str) -> std::io::Result<Option<PathBuf>> {
    let (title, text) = (title.trim(), text.trim());
    if o.disk.is_none() {
        if title.is_empty() && text.is_empty() {
            return Ok(None);
        }
        o.path = free(&o.path, title);
    }
    let head = if title.is_empty() { String::new() } else { format!("# {title}\n\n") };
    let out = format!("{}{head}{}\n", o.front, notes::linkify(text));
    let now = if o.disk.is_some() { notes::read_text(&o.path)? } else { None };
    let other = match now {
        Some(n) if Some(&n) != o.disk.as_ref() && n != out => {
            let to = note_about::beside(&o.path);
            notes::write_text(&to, &n)?;
            Some(to)
        }
        _ => None,
    };
    notes::write_text(&o.path, &out)?;
    (o.title, o.text, o.disk) = (title.into(), text.into(), Some(out));
    Ok(other)
}

/// Its file follows its title, once you're done with that.
fn follow_title(o: &mut Own) -> std::io::Result<()> {
    let (Some(dir), true) = (o.path.parent().map(Path::to_path_buf), o.disk.is_some()) else { return Ok(()) };
    let stem = o.path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let base = bible_import::write::file_name(&o.title);
    let numbered = stem.strip_prefix(&base).is_some_and(|r| r.is_empty() || r.trim().chars().all(|c| c.is_ascii_digit()));
    if o.title.is_empty() || numbered {
        return Ok(());
    }
    let to = free(&dir, &o.title);
    std::fs::rename(&o.path, &to)?;
    o.path = to;
    Ok(())
}

/// "Today", "Yesterday", "June 8".
fn when(p: &Path) -> String {
    // (a picture of the page is the same tomorrow)
    if crate::clock::is_still() {
        return t("Today");
    }
    let Ok(m) = std::fs::metadata(p).and_then(|m| m.modified()) else { return String::new() };
    let d = chrono::DateTime::<chrono::Local>::from(m).date_naive();
    match (crate::clock::today() - d).num_days() {
        i64::MIN..=0 => t("Today"),
        1 => t("Yesterday"),
        2..=300 => crate::i18n::date(d, crate::i18n::Date::MonthDay),
        _ => crate::i18n::date(d, crate::i18n::Date::Day),
    }
}

#[derive(Clone)]
enum Row {
    Own(Box<Own>),
    Text(At, String),
}

pub struct Page {
    ctx: Rc<Ctx>,
    pub root: adw::ToolbarView,
    study: RefCell<String>,
    side: gtk::Box,
    name: gtk::Label,
    mark: gtk::Box,
    list: gtk::ListBox,
    rows: RefCell<Vec<Row>>,
    stack: gtk::Stack,
    title: gtk::Entry,
    view: gtk::TextView,
    bar: Rc<crate::note_format::Bar>,
    status: gtk::Label,
    remove: gtk::Button,
    read: gtk::Box,
    now: RefCell<Option<Own>>,
    /// the one on the text being read
    at: RefCell<Option<At>>,
    waits: Cell<bool>,
    filling: Cell<bool>,
    gen: Cell<u64>,
    me: RefCell<std::rc::Weak<Page>>,
}

impl Page {
    pub fn new(ctx: &Rc<Ctx>, back: impl Fn() + 'static) -> Rc<Page> {
        let hb = adw::HeaderBar::new();
        let b = gtk::Button::from_icon_name("go-previous-symbolic");
        b.set_widget_name("study-back");
        b.set_tooltip_text(Some(&t("Back to Studies")));
        b.update_property(&[gtk::accessible::Property::Label(&t("Back to Studies"))]);
        hb.pack_start(&b);
        let name = gtk::Label::builder().css_classes(["heading"]).ellipsize(gtk::pango::EllipsizeMode::End).build();
        let mark = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        let who = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        who.append(&mark);
        who.append(&name);
        hb.set_title_widget(Some(&who));
        let open = gtk::Button::with_label(&t("Open Its Tabs"));
        open.add_css_class("suggested-action");
        open.set_widget_name("study-open-tabs");
        let print = gtk::Button::builder().child(&adw::ButtonContent::builder().icon_name("document-print-symbolic").label(t("Print")).can_shrink(true).build()).tooltip_text(t("Print these notes")).build();
        print.set_widget_name("study-print");
        hb.pack_end(&open);
        hb.pack_end(&print);

        let plus = gtk::Button::builder().icon_name("list-add-symbolic").valign(gtk::Align::Center).css_classes(["suggested-action", "circular"]).tooltip_text(t("New note")).build();
        plus.update_property(&[gtk::accessible::Property::Label(&t("New note"))]);
        plus.set_widget_name("study-new-note");
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        top.set_margin_start(14);
        top.set_margin_end(10);
        top.set_margin_top(8);
        top.set_margin_bottom(4);
        top.append(&gtk::Label::builder().label(t("Notes")).css_classes(["heading"]).xalign(0.0).hexpand(true).build());
        top.append(&plus);
        let list = gtk::ListBox::new();
        list.add_css_class("navigation-sidebar");
        list.set_widget_name("study-notes");
        list.set_header_func(|row, before| {
            let of = |r: &gtk::ListBoxRow| r.widget_name().to_string();
            if before.is_some_and(|b| of(b) == of(row)) {
                row.set_header(None::<&gtk::Widget>);
                return;
            }
            let words = if of(row) == "own" { t("The study’s own") } else { t("On the text") };
            row.set_header(Some(&gtk::Label::builder().label(words).xalign(0.0).css_classes(["caption-heading", "dim-label"]).margin_start(14).margin_top(10).margin_bottom(4).build()));
        });
        let side = gtk::Box::new(gtk::Orientation::Vertical, 0);
        side.set_size_request(264, -1);
        side.append(&top);
        side.append(&gtk::ScrolledWindow::builder().child(&list).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build());

        let title = gtk::Entry::builder().placeholder_text(t("Title")).css_classes(["flat", "title-2", "study-title"]).build();
        title.set_widget_name("study-title");
        title.update_property(&[gtk::accessible::Property::Label(&t("Title"))]);
        let view = gtk::TextView::builder().wrap_mode(gtk::WrapMode::WordChar).accepts_tab(false).top_margin(12).bottom_margin(18).left_margin(10).right_margin(10).css_classes(["md-editor"]).build();
        view.set_widget_name("study-text");
        view.update_property(&[gtk::accessible::Property::Label(&t("Your note"))]);
        let bar = crate::note_format::Bar::new(&view, ctx.config.borrow().note_marks);
        bar.outer.set_halign(gtk::Align::Start);
        let status = gtk::Label::builder().xalign(0.0).wrap(true).hexpand(true).css_classes(["caption", "dim-label"]).build();
        let remove = gtk::Button::builder().label(t("Remove Note")).css_classes(["flat"]).build();
        remove.set_widget_name("study-note-remove");
        let foot = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        foot.append(&status);
        foot.append(&remove);
        let editor = gtk::Box::new(gtk::Orientation::Vertical, 6);
        editor.append(&title);
        editor.append(&bar.outer);
        editor.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        editor.append(&gtk::ScrolledWindow::builder().child(&view).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build());
        editor.append(&foot);
        let read = gtk::Box::new(gtk::Orientation::Vertical, 12);
        read.set_widget_name("study-read");
        let wide = |w: &gtk::Widget| {
            let c = adw::Clamp::builder().maximum_size(720).child(w).build();
            crate::ctx::margins(&c, 18);
            c
        };
        let stack = gtk::Stack::new();
        stack.add_named(&wide(editor.upcast_ref()), Some("own"));
        stack.add_named(&gtk::ScrolledWindow::builder().child(&wide(read.upcast_ref())).hscrollbar_policy(gtk::PolicyType::Never).build(), Some("text"));
        let none = adw::StatusPage::builder().icon_name("document-edit-symbolic").title(t("No notes yet")).description(t("A study can have notes of its own: a question, an outline for Sunday. The ones on its chapters are listed here with them.")).build();
        let begin = gtk::Button::builder().label(t("New Note")).halign(gtk::Align::Center).css_classes(["pill", "suggested-action"]).build();
        begin.set_widget_name("study-first-note");
        none.set_child(Some(&begin));
        stack.add_named(&none, Some("none"));
        stack.set_hexpand(true);
        let both = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        both.append(&side);
        both.append(&gtk::Separator::new(gtk::Orientation::Vertical));
        both.append(&stack);
        let root = adw::ToolbarView::new();
        root.add_top_bar(&hb);
        root.set_content(Some(&both));
        let p = Rc::new(Page { ctx: ctx.clone(), root, study: RefCell::default(), side, name, mark, list, rows: RefCell::default(), stack, title, view, bar, status, remove, read, now: RefCell::default(), at: RefCell::default(), waits: Cell::new(false), filling: Cell::new(false), gen: Cell::new(0), me: RefCell::default() });
        *p.me.borrow_mut() = Rc::downgrade(&p);
        let w = Rc::downgrade(&p);
        b.connect_clicked(move |_| {
            if w.upgrade().is_none_or(|p| p.keep()) {
                back();
            }
        });
        let on = |b: &gtk::Button, f: fn(&Rc<Page>)| {
            let w = Rc::downgrade(&p);
            b.connect_clicked(move |_| {
                if let Some(p) = w.upgrade() {
                    f(&p);
                }
            });
        };
        on(&open, |p| {
            p.keep();
            let n = p.study.borrow().clone();
            p.ctx.open_study(&n);
        });
        on(&print, |p| p.print());
        on(&plus, |p| p.begin());
        on(&begin, |p| p.begin());
        on(&p.remove.clone(), |p| p.take_away());
        let w = Rc::downgrade(&p);
        p.list.connect_row_selected(move |_, row| {
            if let (Some(p), Some(r)) = (w.upgrade().filter(|p| !p.filling.get()), row) {
                p.pick(r.index() as usize);
            }
        });
        let w = Rc::downgrade(&p);
        p.view.buffer().connect_changed(move |_| {
            if let Some(p) = w.upgrade() {
                p.typed();
            }
        });
        let w = Rc::downgrade(&p);
        p.title.connect_changed(move |_| {
            if let Some(p) = w.upgrade() {
                p.typed();
            }
        });
        let v = p.view.clone();
        p.title.connect_activate(move |_| {
            v.grab_focus();
        });
        p
    }

    /// Shows a study's, on a new one if `begin`.
    pub fn show(self: &Rc<Self>, study: &str, begin: bool) {
        self.keep();
        if *self.study.borrow() != study {
            *self.study.borrow_mut() = study.to_string();
            *self.now.borrow_mut() = None;
            *self.at.borrow_mut() = None;
        }
        self.name.set_text(study);
        while let Some(c) = self.mark.first_child() {
            self.mark.remove(&c);
        }
        if let Some(s) = crate::studies::load(&self.dir(), study) {
            self.mark.append(&crate::studies::swatch(&s.colour, 14));
        }
        self.fill();
        if begin {
            self.begin();
        }
    }

    /// Half a screen: the list gives way to the note.
    pub fn set_narrow(&self, on: bool) {
        self.side.set_size_request(if on { 200 } else { 264 }, -1);
    }

    fn dir(&self) -> PathBuf {
        self.ctx.config.borrow().notes_dir.clone()
    }

    /// The list again, on the one that's open.
    fn fill(&self) {
        let (dir, study) = (self.dir(), self.study.borrow().clone());
        let mut rows: Vec<Row> = own(&dir, &study).into_iter().map(|o| Row::Own(Box::new(o))).collect();
        rows.extend(on_its_text(&self.ctx.notes(), &dir, &study).into_iter().map(|(a, t)| Row::Text(a, t)));
        self.filling.set(true);
        while let Some(c) = self.list.first_child() {
            self.list.remove(&c);
        }
        for r in &rows {
            let (title, sub, kind) = match r {
                Row::Own(o) => (if o.title.is_empty() { t("Untitled") } else { o.title.clone() }, when(&o.path), "own"),
                Row::Text(at, text) => (at.name(), crate::note_format::plain_words(text).chars().take(80).collect(), "text"),
            };
            let b = gtk::Box::new(gtk::Orientation::Vertical, 2);
            b.set_margin_top(4);
            b.set_margin_bottom(4);
            b.append(&gtk::Label::builder().label(title).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["heading"]).build());
            b.append(&gtk::Label::builder().label(sub).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["caption", "dim-label"]).build());
            let row = gtk::ListBoxRow::builder().child(&b).build();
            row.set_widget_name(kind);
            self.list.append(&row);
        }
        let (now, at) = (self.now.borrow().as_ref().map(|o| o.path.clone()), self.at.borrow().clone());
        let open = rows.iter().position(|r| match r {
            Row::Own(o) => Some(&o.path) == now.as_ref(),
            Row::Text(a, _) => now.is_none() && Some(a) == at.as_ref(),
        });
        let any = !rows.is_empty();
        *self.rows.borrow_mut() = rows;
        // (one not written yet stays as it is, beside the list)
        let fresh = self.now.borrow().as_ref().is_some_and(|o| o.disk.is_none());
        let go = open.or((any && !fresh).then_some(0));
        match go {
            Some(i) => self.list.select_row(self.list.row_at_index(i as i32).as_ref()),
            None => self.list.unselect_all(),
        }
        self.filling.set(false);
        match go {
            Some(i) => self.pick(i),
            None if !fresh => self.stack.set_visible_child_name("none"),
            None => {}
        }
    }

    fn pick(&self, i: usize) {
        if !self.keep() {
            return;
        }
        let Some(r) = self.rows.borrow().get(i).cloned() else { return };
        match r {
            Row::Own(o) => {
                let same = self.now.borrow().as_ref().is_some_and(|n| n.path == o.path);
                // (as the file has it now: it may have been written since)
                let o = notes::read_text(&o.path).ok().flatten().map_or(*o.clone(), |s| parse(&o.path, s));
                if same && self.now.borrow().as_ref().is_some_and(|n| n.disk == o.disk) {
                    self.stack.set_visible_child_name("own");
                    return;
                }
                self.edit(o);
            }
            Row::Text(at, text) => {
                *self.now.borrow_mut() = None;
                *self.at.borrow_mut() = Some(at.clone());
                self.show_on_text(&at, &text);
            }
        }
    }

    fn edit(&self, o: Own) {
        self.filling.set(true);
        self.bar.set_marks(self.ctx.config.borrow().note_marks);
        self.title.set_text(&o.title);
        self.view.buffer().set_text(&o.text);
        self.remove.set_visible(o.disk.is_some());
        self.say_where();
        *self.at.borrow_mut() = None;
        *self.now.borrow_mut() = Some(o);
        self.filling.set(false);
        self.stack.set_visible_child_name("own");
    }

    fn say_where(&self) {
        let dir = self.dir();
        let folder = crate::studies::folder(&dir, &self.study.borrow()).unwrap_or_default();
        let parts: Vec<String> = dir.parent().and_then(|p| folder.strip_prefix(p).ok()).unwrap_or(&folder).components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
        self.status.set_text(&t("Saved as you type, in {}").replace("{}", &parts.join(", ")));
    }

    fn show_on_text(&self, at: &At, text: &str) {
        while let Some(c) = self.read.first_child() {
            self.read.remove(&c);
        }
        self.read.append(&gtk::Label::builder().label(at.name()).xalign(0.0).wrap(true).css_classes(["title-2"]).build());
        if let (bible_core::notes::About::Verses(a, b), Some(m)) = (at.about, self.ctx.bible()) {
            let said: Vec<String> = (a..=b).filter_map(|v| m.verse_plain(&at.book, at.chapter, v).map(|t| if b > a { format!("{v} {}", t.trim()) } else { t.trim().to_string() })).collect();
            self.read.append(&gtk::Label::builder().label(said.join(" ")).xalign(0.0).wrap(true).selectable(true).css_classes(["scripture", "dim-label"]).build());
        }
        self.read.append(&note_about::words(&self.ctx, text));
        let b = gtk::Button::builder().label(t("Edit in the Bible")).halign(gtk::Align::Start).build();
        b.set_widget_name("study-edit-there");
        let (c, at) = (self.ctx.clone(), at.clone());
        b.connect_clicked(move |_| c.ask_note(&note_about::Ask { at: at.clone(), new: false, range: false }));
        self.read.append(&b);
        self.stack.set_visible_child_name("text");
    }

    /// A new one, to write at once.
    fn begin(self: &Rc<Self>) {
        if !self.keep() {
            return;
        }
        self.filling.set(true);
        self.list.unselect_all();
        self.filling.set(false);
        self.edit(new(&self.dir(), &self.study.borrow()));
        self.title.grab_focus();
    }

    fn take_away(&self) {
        if !self.keep() {
            return;
        }
        let Some(o) = self.now.take() else { return };
        if let Err(e) = std::fs::remove_file(&o.path) {
            self.ctx.toast(&format!("{} {e}", t("That couldn’t be done:")));
            return;
        }
        self.fill();
        let (w, c) = (self.me.borrow().clone(), self.ctx.clone());
        self.ctx.toast_action(&t("Note removed"), &t("Undo"), move || {
            if !o.path.exists() {
                if let Err(e) = notes::write_text(&o.path, o.disk.as_deref().unwrap_or_default()) {
                    return c.toast(&format!("{} {e}", t("That couldn’t be done:")));
                }
            }
            if let Some(p) = w.upgrade() {
                p.fill();
            }
        });
    }

    fn print(&self) {
        self.keep();
        let note = self.now.borrow().as_ref().filter(|o| o.disk.is_some()).map(|o| crate::note_print::One::File(o.path.clone())).or_else(|| self.at.borrow().clone().map(crate::note_print::One::OnText));
        let book = self.at.borrow().as_ref().map(|a| a.book.clone()).or_else(|| crate::studies::load(&self.dir(), &self.study.borrow()).and_then(|s| s.tabs.first().map(|t| t.book.clone())));
        crate::note_print::open(&self.ctx, crate::note_print::From { note, study: Some(self.study.borrow().clone()), book });
    }

    fn typed(&self) {
        if self.filling.get() || self.now.borrow().is_none() {
            return;
        }
        self.waits.set(true);
        let gen = self.gen.get() + 1;
        self.gen.set(gen);
        self.status.set_text(&t("Editing…"));
        let w = self.me.borrow().clone();
        glib::timeout_add_local_once(std::time::Duration::from_millis(700), move || {
            if let Some(p) = w.upgrade().filter(|p| p.gen.get() == gen) {
                if p.save() {
                    p.say_where();
                }
            }
        });
    }

    fn save(&self) -> bool {
        if !self.waits.replace(false) {
            return true;
        }
        let mut now = self.now.borrow_mut();
        let Some(o) = now.as_mut() else { return true };
        let was = o.disk.is_none();
        match save(o, &self.title.text(), &crate::note_format::all_text(&self.view.buffer())) {
            Ok(other) => {
                let made = was && o.disk.is_some();
                let (path, title) = (o.path.clone(), o.title.clone());
                drop(now);
                self.remove.set_visible(true);
                if let Some(other) = other {
                    let name = other.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                    self.ctx.toast(&format!("{} “{name}”", t("This file was changed somewhere else too. That version is kept as")));
                }
                if made {
                    // it's in the list now, and the keyboard stays where it is
                    self.fill();
                } else if let Some(i) = self.rows.borrow().iter().position(|r| matches!(r, Row::Own(o) if o.path == path)) {
                    let l = self.list.row_at_index(i as i32).and_then(|r| r.child()).and_then(|b| b.first_child()).and_downcast::<gtk::Label>();
                    if let Some(l) = l {
                        l.set_text(if title.is_empty() { crate::i18n::ts("Untitled") } else { &title });
                    }
                }
                true
            }
            Err(e) => {
                drop(now);
                self.waits.set(true);
                self.ctx.toast(&format!("{} {e}", t("That couldn’t be done:")));
                false
            }
        }
    }

    /// What's typed is in its file, and the file has its title's name. False
    /// when it couldn't be: it goes on waiting, and stays open.
    pub fn keep(&self) -> bool {
        self.gen.set(self.gen.get() + 1);
        let typed = self.waits.get();
        if !self.save() {
            return false;
        }
        if typed {
            if let Some(o) = self.now.borrow_mut().as_mut() {
                let _ = follow_title(o);
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studies::{self, Study};
    use bible_core::notes::About;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("bible-studynotes-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let tab = |b: &str, c| crate::tabs::Tab { book: b.into(), chapter: c, ..Default::default() };
        studies::save(&d, &Study { name: "Born: from above".into(), tabs: vec![tab("John", 3), tab("Num", 21), tab("John", 3)], ..Default::default() }).unwrap();
        d
    }

    #[test]
    fn a_study_s_notes_are_files_in_a_folder_of_its_name() {
        let d = dir("files");
        let s = "Born: from above";
        let mut o = new(&d, s);
        assert!(save(&mut o, "", " ").unwrap().is_none() && own(&d, s).is_empty(), "nothing written, no file");
        save(&mut o, "Born again, or from above?", "See John 3:3.").unwrap();
        assert!(o.path.ends_with("Studies/Born- from above/Born again, or from above-.md"), "{:?}", o.path);
        assert_eq!(std::fs::read_to_string(&o.path).unwrap(), "# Born again, or from above?\n\nSee [John 3:3](bible://John.3.3).\n");
        let all = own(&d, s);
        assert_eq!((all.len(), all[0].title.as_str(), all[0].text.as_str()), (1, "Born again, or from above?", "See John 3:3."));
        // tags from Obsidian stay, and another of the same title has its own file
        std::fs::write(&o.path, "---\ntags: [x]\n---\n# T\n\nbody\n").unwrap();
        let mut o = own(&d, s).remove(0);
        save(&mut o, "T", "body 2").unwrap();
        assert!(std::fs::read_to_string(&o.path).unwrap().starts_with("---\ntags: [x]\n---\n# T\n\nbody 2"));
        follow_title(&mut o).unwrap();
        assert!(o.path.ends_with("T.md"));
        save(&mut new(&d, s), "T", "other").unwrap();
        assert!(d.join("Studies/Born- from above/T 2.md").exists());
        // changed elsewhere meanwhile: both there
        std::fs::write(&o.path, "# T\n\nfrom the laptop\n").unwrap();
        let other = save(&mut o, "T", "from the desk").unwrap().unwrap();
        assert!(std::fs::read_to_string(other).unwrap().contains("laptop") && std::fs::read_to_string(&o.path).unwrap().contains("desk"));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn its_notes_go_with_it_under_a_new_name_and_stay_when_it_s_removed() {
        let d = dir("rename");
        let s = "Born: from above";
        save(&mut new(&d, s), "One", "1").unwrap();
        // a folder of that name is there from before: nothing in it is lost
        std::fs::create_dir_all(d.join("Studies/New")).unwrap();
        std::fs::write(d.join("Studies/New/One.md"), "older").unwrap();
        assert!(studies::rename(&d, s, "New").unwrap());
        let mut all: Vec<String> = own(&d, "New").into_iter().map(|o| o.text).collect();
        all.sort();
        assert_eq!(all, ["1", "older"]);
        assert!(!d.join("Studies/Born- from above").exists());
        studies::remove(&d, "New").unwrap();
        assert!(d.join("Studies/New/One.md").exists());
        assert!(studies::list(&d).is_empty());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn the_notes_on_its_chapters_are_listed_with_its_own() {
        let d = dir("text");
        let st = NotesStore::new(&d);
        st.update("John", 3, |n| { n.add(About::Chapter, "night"); n.add(About::Verses(14, 18), "lifted"); }).unwrap();
        st.update("Num", 21, |n| { n.add(About::verse(8), "look"); }).unwrap();
        st.update("John", 4, |n| { n.add(About::verse(7), "not in it"); }).unwrap();
        let names: Vec<String> = on_its_text(&st, &d, "Born: from above").into_iter().map(|x| x.0.name()).collect();
        assert_eq!(names, ["John 3, whole chapter", "John 3:14–18", "Numbers 21:8"]);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn what_s_typed_on_the_page_is_kept_when_you_leave_it() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let d = dir("page");
            let was = std::mem::replace(&mut ctx.config.borrow_mut().notes_dir, d.clone());
            let p = Page::new(&ctx, || {});
            let win = crate::testutil::in_window(&p.root);
            p.show("Born: from above", false);
            assert_eq!(p.stack.visible_child_name().as_deref(), Some("none"));
            p.begin();
            p.title.set_text("Outline");
            p.view.buffer().set_text("first point");
            // another begun at once: the first is saved
            p.begin();
            assert_eq!(own(&d, "Born: from above").iter().map(|o| o.title.as_str()).collect::<Vec<_>>(), ["Outline"]);
            assert_eq!(p.title.text(), "");
            p.list.select_row(p.list.row_at_index(0).as_ref());
            assert_eq!((p.title.text().as_str(), crate::note_format::all_text(&p.view.buffer()).as_str()), ("Outline", "first point"));
            p.title.set_text("Outline for Sunday");
            assert!(p.keep());
            assert!(d.join("Studies/Born- from above/Outline for Sunday.md").exists());
            // removed, and its words are only in the Undo
            p.take_away();
            assert!(own(&d, "Born: from above").is_empty());
            win.close();
            ctx.config.borrow_mut().notes_dir = was;
            let _ = std::fs::remove_dir_all(d);
        });
    }
}
