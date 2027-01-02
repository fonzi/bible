//! Notes: every Markdown file in your notes folder, editable in place.

use crate::ctx::{sidebar_button, Ctx, Section};
use adw::prelude::*;
use crate::note_about::{Ask, At};
use bible_core::notes::About;
use gtk::{gio, glib};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

pub struct NotesView {
    ctx: Rc<Ctx>,
    root: adw::ToolbarView,
    /// the notes, or the two copies of some
    pages: gtk::Stack,
    two: std::cell::OnceCell<Rc<crate::notes_two::Page>>,
    /// looks for words in all of them, and what it found in place of the list
    entry: gtk::SearchEntry,
    side_stack: gtk::Stack,
    found: gtk::ListBox,
    hits: RefCell<Vec<crate::note_about::Hit>>,
    looked: Cell<u64>,
    narrow: Cell<bool>,
    me: RefCell<std::rc::Weak<NotesView>>,
    list: gtk::ListBox,
    files: RefCell<Vec<PathBuf>>,
    view: gtk::TextView,
    title: adw::WindowTitle,
    open_btn: gtk::Button,
    stack: gtk::Stack,
    /// the list of files and the line beside it: hidden while there are none
    side: adw::ToolbarView,
    side_sep: gtk::Separator,
    /// the sidebar button in the main header, for when the list is hidden
    main_sb: gtk::Button,
    /// "John 03 was changed on two computers"
    clash: adw::Banner,
    /// styles the editor as you type, and its formatting bar
    bar: Rc<crate::note_format::Bar>,
    files_btn: gtk::Button,
    print: gtk::Button,
    /// the chapter that's open, for the plus
    reading: Rc<RefCell<Option<bible_core::Ref>>>,
    /// a chapter's notes to read, and the switch to its text
    chapter: gtk::Box,
    text_btn: gtk::ToggleButton,
    current: RefCell<Option<PathBuf>>,
    /// the open file's text as last read or saved, to see what changed since
    disk: RefCell<String>,
    /// something typed waits to be saved
    waits: Cell<bool>,
    loading: Cell<bool>,
    gen: Cell<u64>,
}

impl NotesView {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<NotesView> {
        let list = gtk::ListBox::new();
        list.add_css_class("navigation-sidebar");
        let list_scroll = gtk::ScrolledWindow::builder()
            .child(&list)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .build();
        let folder_btn = gtk::Button::from_icon_name("folder-open-symbolic");
        folder_btn.set_tooltip_text(Some(&crate::i18n::t("Open the notes folder")));
        let side_header = adw::HeaderBar::new();
        side_header.set_show_end_title_buttons(false);
        side_header.pack_start(&sidebar_button(ctx));
        side_header.set_title_widget(Some(&adw::WindowTitle::new("Notes", "")));
        side_header.pack_end(&folder_btn);
        let (c, c2) = (ctx.clone(), ctx.clone());
        let reading = Rc::new(RefCell::new(None::<bible_core::Ref>));
        let open_at = reading.clone();
        side_header.pack_end(&crate::note_about::plus(ctx, move || {
            let g = c2.config.borrow();
            let study = Some(g.current_study.clone()).filter(|s| !s.is_empty());
            // the chapter open here; its verse, if that's where you're reading
            let here = (g.book.clone(), g.chapter.max(1), g.verse);
            let (book, chapter, verse) = match open_at.borrow().as_ref() {
                Some(r) if (&r.book, r.chapter) != (&here.0, here.1) => (r.book.clone(), r.chapter, 0),
                _ => here,
            };
            Some(crate::note_about::Place { book, chapter, verse, study })
        }));
        let entry = gtk::SearchEntry::builder().placeholder_text(crate::i18n::t("Search your notes")).margin_start(8).margin_end(8).margin_top(6).margin_bottom(4).build();
        entry.update_property(&[gtk::accessible::Property::Label(&crate::i18n::t("Search your notes"))]);
        entry.set_widget_name("notes-search");
        crate::ctx::click_types(&entry);
        let found = gtk::ListBox::new();
        found.add_css_class("navigation-sidebar");
        found.set_widget_name("notes-found");
        found.set_placeholder(Some(&gtk::Label::builder().label(crate::i18n::t("None of your notes has that.")).wrap(true).css_classes(["dim-label"]).margin_top(18).margin_start(12).margin_end(12).build()));
        let side_stack = gtk::Stack::new();
        side_stack.add_named(&list_scroll, Some("all"));
        side_stack.add_named(&gtk::ScrolledWindow::builder().child(&found).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build(), Some("found"));
        let side = adw::ToolbarView::new();
        side.add_top_bar(&side_header);
        side.add_top_bar(&entry);
        side.set_content(Some(&side_stack));
        side.set_width_request(264);

        let view = gtk::TextView::new();
        view.set_wrap_mode(gtk::WrapMode::WordChar);
        view.set_top_margin(18);
        view.set_bottom_margin(18);
        view.set_left_margin(24);
        view.set_right_margin(24);
        view.add_css_class("md-editor");
        let view_scroll = gtk::ScrolledWindow::builder()
            .child(&view)
            .vexpand(true)
            .hexpand(true)
            .build();
        let bar = crate::note_format::Bar::new(&view, ctx.config.borrow().note_marks);
        bar.outer.set_halign(gtk::Align::Center);
        let editor = gtk::Box::new(gtk::Orientation::Vertical, 0);
        editor.append(&bar.outer);
        editor.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        editor.append(&view_scroll);
        let empty = adw::StatusPage::builder()
            .icon_name("document-edit-symbolic")
            .title(crate::i18n::t("No notes yet"))
            .description(crate::i18n::t("Select a verse in the Bible and write in the Notes tab. Each chapter becomes a Markdown file here, ready for Obsidian too."))
            .build();
        let stack = gtk::Stack::new();
        stack.add_named(&editor, Some("file"));
        stack.add_named(&empty, Some("empty"));
        // a chapter's file, read: its verses with their highlights and notes
        let chapter = gtk::Box::new(gtk::Orientation::Vertical, 12);
        chapter.set_widget_name("notes-chapter");
        chapter.set_margin_top(18);
        chapter.set_margin_bottom(24);
        chapter.set_margin_start(18);
        chapter.set_margin_end(18);
        let clamp = adw::Clamp::builder().maximum_size(720).child(&chapter).build();
        let chapter_scroll = gtk::ScrolledWindow::builder().child(&clamp).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build();
        stack.add_named(&chapter_scroll, Some("chapter"));
        let text_btn = gtk::ToggleButton::new();
        text_btn.set_icon_name("document-edit-symbolic");
        text_btn.set_widget_name("notes-as-text");
        text_btn.set_tooltip_text(Some(crate::i18n::t("Edit the file as text").as_str()));
        let title = adw::WindowTitle::new("Notes", "");
        // its word gives way before the page would need more than half a
        // screen (fonts differ a little from one computer to the next)
        let open_btn = gtk::Button::new();
        open_btn.set_child(Some(&adw::ButtonContent::builder().icon_name("bibleapp-book-symbolic").label(crate::i18n::t("Open in Bible")).can_shrink(true).build()));
        open_btn.set_tooltip_text(Some(&crate::i18n::t("Open in Bible")));
        let main_header = adw::HeaderBar::new();
        let main_sb = sidebar_button(ctx);
        main_sb.set_visible(false);
        main_header.pack_start(&main_sb);
        main_header.pack_start(&crate::ctx::way_back(ctx, false));
        main_header.set_title_widget(Some(&title));
        main_header.pack_end(&open_btn);
        let files_btn = crate::note_format::show_in_files_icon();
        main_header.pack_end(&files_btn);
        let print = gtk::Button::from_icon_name("document-print-symbolic");
        print.set_widget_name("notes-page-print");
        print.set_tooltip_text(Some(&crate::i18n::t("Print these notes")));
        print.update_property(&[gtk::accessible::Property::Label(&crate::i18n::t("Print these notes"))]);
        main_header.pack_end(&print);
        main_header.pack_end(&text_btn);
        let main = adw::ToolbarView::new();
        main.add_top_bar(&main_header);
        let clash = adw::Banner::builder().button_label(crate::i18n::t("Look at Both")).build();
        clash.set_widget_name("notes-clash");
        main.add_top_bar(&clash);
        main.set_content(Some(&stack));
        main.set_hexpand(true);

        let paned = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        let side_sep = gtk::Separator::new(gtk::Orientation::Vertical);
        paned.append(&side);
        paned.append(&side_sep);
        paned.append(&main);
        let root = adw::ToolbarView::new();
        let pages = gtk::Stack::new();
        pages.add_named(&paned, Some("notes"));
        root.set_content(Some(&pages));

        let n = Rc::new(NotesView {
            ctx: ctx.clone(),
            root,
            pages,
            two: Default::default(),
            entry,
            side_stack,
            found,
            hits: RefCell::default(),
            looked: Cell::new(0),
            narrow: Cell::new(false),
            me: RefCell::default(),
            print: print.clone(),
            reading,
            list,
            files: RefCell::new(vec![]),
            view,
            title,
            open_btn,
            stack,
            side,
            side_sep,
            main_sb,
            clash,
            bar,
            files_btn,
            chapter,
            text_btn,
            current: RefCell::new(None),
            disk: RefCell::new(String::new()),
            waits: Cell::new(false),
            loading: Cell::new(false),
            gen: Cell::new(0),
        });
        *n.me.borrow_mut() = Rc::downgrade(&n);
        let w = Rc::downgrade(&n);
        n.entry.connect_search_changed(move |_| {
            if let Some(n) = w.upgrade() {
                n.look_for();
            }
        });
        let w = Rc::downgrade(&n);
        n.found.connect_row_activated(move |_, row| {
            if let Some(n) = w.upgrade() {
                n.open_hit(row.index() as usize);
            }
        });
        let w = Rc::downgrade(&n);
        ctx.set_find_notes(move |q| {
            if let Some(n) = w.upgrade() {
                n.entry.set_text(q);
                n.look_for();
            }
        });
        let w = Rc::downgrade(&n);
        print.connect_clicked(move |_| {
            if let Some(n) = w.upgrade().filter(|n| n.save_now()) {
                let (book, file) = (n.current_ref().map(|r| r.book), n.current.borrow().clone());
                let note = file.filter(|_| book.is_none()).map(crate::note_print::One::File);
                let study = Some(c.config.borrow().current_study.clone()).filter(|s| !s.is_empty());
                crate::note_print::open(&c, crate::note_print::From { note, study, book });
            }
        });
        let w = Rc::downgrade(&n);
        n.list.connect_row_selected(move |_, row| {
            if let (Some(n), Some(row)) = (w.upgrade(), row) {
                let p = n.files.borrow().get(row.index() as usize).cloned();
                if let Some(p) = p {
                    n.open_file(&p);
                }
            }
        });
        let w = Rc::downgrade(&n);
        n.clash.connect_button_clicked(move |_| {
            if let Some(n) = w.upgrade() {
                n.look_at_both();
            }
        });
        let w = Rc::downgrade(&n);
        n.text_btn.connect_toggled(move |b| {
            let Some(n) = w.upgrade() else { return };
            if n.loading.get() {
                return;
            }
            if b.is_active() {
                n.stack.set_visible_child_name("file");
                n.view.grab_focus();
            } else {
                // what was typed, saved now, is what's shown
                // (not while it can't be saved: the text stays open)
                if n.save_now() {
                    n.show_read();
                } else {
                    b.set_active(true);
                }
            }
        });
        let c = ctx.clone();
        folder_btn.connect_clicked(move |_| {
            let dir = c.config.borrow().notes_dir.clone();
            let _ = std::fs::create_dir_all(&dir);
            let uri = gio::File::for_path(&dir).uri();
            let _ = gio::AppInfo::launch_default_for_uri(&uri, None::<&gio::AppLaunchContext>);
        });
        let w = Rc::downgrade(&n);
        n.files_btn.connect_clicked(move |b| {
            let Some(n) = w.upgrade() else { return };
            let cur = n.current.borrow().clone();
            if let Some(p) = cur {
                crate::note_format::show_in_files(&p, b.root().and_downcast_ref::<gtk::Window>());
            }
        });
        let w = Rc::downgrade(&n);
        n.open_btn.connect_clicked(move |_| {
            if let Some(n) = w.upgrade() {
                if let Some(mut r) = n.current_ref() {
                    // at the first verse marked, not the top of the chapter
                    let notes = n.ctx.notes().load(&r.book, r.chapter);
                    let passages = notes.more.iter().filter_map(|n| match n.about {
                        About::Verses(v, _) => Some(v),
                        _ => None,
                    });
                    r.verse = notes.highlights.keys().chain(notes.notes.keys()).chain(notes.ranges.iter().map(|h| &h.verse)).copied().chain(passages).min().unwrap_or(0);
                    n.ctx.open_ref(&r);
                }
            }
        });
        let w = Rc::downgrade(&n);
        n.view.buffer().connect_changed(move |_| {
            if let Some(n) = w.upgrade() {
                n.schedule_save();
            }
        });
        n
    }

    fn current_ref(&self) -> Option<bible_core::Ref> {
        let p = self.current.borrow().clone()?;
        self.chapter_of(&p)
    }

    fn chapter_of(&self, p: &std::path::Path) -> Option<bible_core::Ref> {
        crate::note_about::chapter_of(&self.ctx.notes(), p)
    }

    /// What's asked for in the search over the list: every note with it, or
    /// the list again.
    fn look_for(&self) {
        let q = self.entry.text().to_string();
        let turn = self.looked.get() + 1;
        self.looked.set(turn);
        if q.trim().is_empty() {
            self.side_stack.set_visible_child_name("all");
            return;
        }
        // (what's typed in the one that's open is looked in too)
        self.save_now();
        let (store, w, ask) = (self.ctx.notes(), self.me.borrow().clone(), q.clone());
        glib::spawn_future_local(async move {
            let hits = gio::spawn_blocking(move || crate::note_about::find(&store, &ask)).await.unwrap_or_default();
            if let Some(n) = w.upgrade().filter(|n| n.looked.get() == turn) {
                n.show_found(hits);
            }
        });
    }

    fn show_found(&self, hits: Vec<crate::note_about::Hit>) {
        while let Some(c) = self.found.row_at_index(0) {
            self.found.remove(&c);
        }
        for h in &hits {
            let b = gtk::Box::new(gtk::Orientation::Vertical, 2);
            b.set_margin_top(4);
            b.set_margin_bottom(4);
            b.append(&gtk::Label::builder().label(&h.title).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).build());
            b.append(&gtk::Label::builder().label(&h.words).xalign(0.0).wrap(true).lines(3).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["caption", "dim-label"]).build());
            self.found.append(&gtk::ListBoxRow::builder().child(&b).build());
        }
        self.ctx.say(&crate::i18n::with("{n} notes", &[("n", &hits.len().to_string())]));
        *self.hits.borrow_mut() = hits;
        self.side_stack.set_visible_child_name("found");
    }

    /// Opens the file it's in, at the note.
    fn open_hit(&self, i: usize) {
        let Some(h) = self.hits.borrow().get(i).cloned() else { return };
        self.open_file(&h.file);
        let Some(at) = h.at else { return };
        let Some(card) = crate::ctx::find_named(self.chapter.upcast_ref(), &card_name(&at)) else { return };
        // once it's laid out
        let chapter = self.chapter.downgrade();
        glib::timeout_add_local_once(std::time::Duration::from_millis(80), move || {
            let Some(scroll) = chapter.upgrade().and_then(|c| c.ancestor(gtk::ScrolledWindow::static_type())).and_downcast::<gtk::ScrolledWindow>() else { return };
            if let Some(y) = scroll.child().and_then(|c| c.first_child()).and_then(|c| card.compute_bounds(&c)).map(|b| b.y() as f64) {
                scroll.vadjustment().set_value((y - 12.0).max(0.0));
            }
        });
    }

    fn open_file(&self, p: &PathBuf) {
        // what's typed can't be saved: stay with it, or it would be lost
        if !self.save_now() {
            let at = self.files.borrow().iter().position(|f| Some(f) == self.current.borrow().as_ref());
            if self.current.borrow().as_ref() != Some(p) {
                if let Some(row) = at.and_then(|i| self.list.row_at_index(i as i32)) {
                    self.list.select_row(Some(&row));
                }
            }
            return;
        }
        let read = bible_core::notes::read_text(p);
        let text = match &read {
            Ok(t) => t.clone().unwrap_or_default(),
            Err(_) => String::new(),
        };
        let again = self.current.borrow().as_ref() == Some(p);
        let editing = again && self.text_btn.is_active();
        // open already, and nothing new in it: leave the cursor where it is
        if again && read.is_ok() && *self.disk.borrow() == text && editing {
            return;
        }
        self.loading.set(true);
        *self.disk.borrow_mut() = text.clone();
        // the marks as last chosen, here or in the reader
        self.bar.set_marks(self.ctx.config.borrow().note_marks);
        self.view.buffer().set_text(&text);
        *self.current.borrow_mut() = Some(p.clone());
        let root = self.ctx.config.borrow().notes_dir.clone();
        let rel = p
            .strip_prefix(&root)
            .map(|x| x.display().to_string())
            .unwrap_or_else(|_| p.display().to_string());
        self.title.set_title(
            &p.file_stem()
                .map(|f| f.to_string_lossy().to_string())
                .unwrap_or_default(),
        );
        self.title.set_subtitle(&rel);
        let chapter = self.current_ref();
        *self.reading.borrow_mut() = chapter.clone();
        self.open_btn.set_visible(chapter.is_some());
        self.text_btn.set_visible(read.is_ok());
        self.text_btn.set_active(editing);
        match read {
            Err(e) => self.show_unreadable(&e.to_string()),
            _ if editing => self.stack.set_visible_child_name("file"),
            _ => self.show_read(),
        }
        self.loading.set(false);
    }

    /// The files changed on two computers at once, said over the page.
    fn show_clash(&self) {
        let all = crate::sync::copies(&self.ctx.config.borrow().notes_dir);
        if let Some((of, _)) = all.first() {
            let said = if all.len() == 1 {
                crate::i18n::t("{} was changed on two computers").replace("{}", &crate::notes_two::called(&self.ctx.notes(), of))
            } else {
                crate::i18n::with("{n} chapters or pages were changed on two computers", &[("n", &all.len().to_string())])
            };
            self.clash.set_title(&glib::markup_escape_text(&said));
        }
        self.clash.set_revealed(!all.is_empty());
    }

    /// Both copies of each, side by side, on a page of their own.
    fn look_at_both(self: &Rc<Self>) {
        // what's typed here goes in first
        if !self.save_now() {
            return;
        }
        let two = self.two.get_or_init(|| {
            let w = Rc::downgrade(self);
            let p = crate::notes_two::Page::new(&self.ctx, move |last| {
                if let Some(n) = w.upgrade() {
                    n.pages.set_visible_child_name("notes");
                    *n.current.borrow_mut() = None;
                    n.ctx.refresh_all();
                    if let Some(p) = last {
                        n.open_file(&p);
                    }
                    n.show_clash();
                }
            });
            self.pages.add_named(&p.root, Some("two"));
            p
        });
        two.set_narrow(self.narrow.get());
        two.show();
        self.pages.set_visible_child_name("two");
    }

    /// A file that can't be opened says so, and is never written to.
    fn show_unreadable(&self, why: &str) {
        while let Some(c) = self.chapter.first_child() {
            self.chapter.remove(&c);
        }
        let l = gtk::Label::new(Some(&format!("{} {why}. {}", crate::i18n::t("This file can’t be opened here:"), crate::i18n::t("It’s left as it is. Open it in the program that made it, and save it as UTF-8 text."))));
        l.set_wrap(true);
        l.set_xalign(0.0);
        l.set_widget_name("notes-unreadable");
        self.chapter.append(&l);
        self.stack.set_visible_child_name("chapter");
    }

    /// The open file to read: a chapter's verses, or a file of its own.
    fn show_read(&self) {
        if self.current_ref().is_some() {
            self.show_chapter();
        } else {
            self.show_own();
        }
    }

    /// A topic, a verse list, a trail: its heading, its text, and its verses
    /// as links to open, without the marks they're written with.
    fn show_own(&self) {
        while let Some(c) = self.chapter.first_child() {
            self.chapter.remove(&c);
        }
        let text = self.disk.borrow().clone();
        let mut plain: Vec<&str> = vec![];
        let flush = |plain: &mut Vec<&str>| {
            let t = plain.join("\n");
            if !t.trim().is_empty() {
                self.chapter.append(&self.note_text(t.trim_matches('\n')));
            }
            plain.clear();
        };
        let trail = crate::trail::passages_in(&text);
        let mut offered = trail.len() < 2;
        for line in text.lines() {
            let heading = line.trim_start_matches('#');
            let level = line.len() - heading.len();
            // the way back into it, before the list
            if !offered && line.trim_start().starts_with("- [") {
                offered = true;
                flush(&mut plain);
                let b = gtk::Button::with_label(&crate::i18n::t(if text.contains(crate::trail::KEPT) { "Open This Trail" } else { "Open These Verses" }));
                b.set_tooltip_text(Some(&crate::i18n::t("Open the Bible with these passages in the reading trail, at the last one")));
                b.add_css_class("pill");
                b.add_css_class("suggested-action");
                b.set_halign(gtk::Align::Start);
                b.set_widget_name("open-trail");
                let (c, t) = (self.ctx.clone(), trail.clone());
                b.connect_clicked(move |_| c.open_trail(t.clone()));
                self.chapter.append(&b);
            }
            // (0.20 wrote the whole path here as well: the list has it)
            let line = if !trail.is_empty() && line.starts_with(&format!("{}: ", crate::trail::KEPT)) { crate::trail::KEPT } else { line };
            if !(1..=6).contains(&level) && !line.contains("](") {
                plain.push(line);
                continue;
            }
            flush(&mut plain);
            let l = gtk::Label::new(None);
            l.set_wrap(true);
            l.set_xalign(0.0);
            if (1..=6).contains(&level) && heading.starts_with(' ') {
                l.set_markup(&crate::note_format::markup(heading.trim()));
                l.add_css_class(if level == 1 { "title-2" } else { "heading" });
            } else {
                let item = line.trim_start().strip_prefix("- ");
                l.set_markup(&item.map(|i| format!("•  {}", crate::note_format::markup(i))).unwrap_or_else(|| crate::note_format::markup(line)));
            }
            self.verses_open(&l);
            self.chapter.append(&l);
        }
        flush(&mut plain);
        self.stack.set_visible_child_name("chapter");
    }

    /// The chapter's highlights and notes, verse by verse, instead of the
    /// file's own text.
    fn show_chapter(&self) {
        let Some(at) = self.current_ref() else { return };
        while let Some(c) = self.chapter.first_child() {
            self.chapter.remove(&c);
        }
        self.title.set_title(&at.to_string());
        self.title.set_subtitle("");
        let notes = self.ctx.notes().load(&at.book, at.chapter);
        let bible = self.ctx.bible();
        let mut verses: std::collections::BTreeSet<u16> = notes.highlights.keys().chain(notes.notes.keys()).copied().collect();
        verses.extend(notes.ranges.iter().map(|r| r.verse));
        if at.chapter == 0 {
            self.title.set_title(&crate::note_about::name(&at.book, 0, About::Book));
        }
        let text = |t: &str, css: &[&str]| {
            let l = gtk::Label::new(Some(t));
            l.set_wrap(true);
            l.set_xalign(0.0);
            l.set_selectable(true);
            for c in css {
                l.add_css_class(c);
            }
            l
        };
        let colour = |id: &str, words: Option<&str>| {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            let c = self.ctx.config.borrow().colour(id);
            if let Some(c) = &c {
                row.append(&crate::hexbox::dot(14, c.hex.clone(), false));
            }
            let name = c.map(|c| c.name).unwrap_or_else(|| id.to_string());
            let l = text(&match words {
                Some(w) if !w.is_empty() => format!("{} “{name}”: {w}", crate::i18n::t("Highlighted as")),
                _ => format!("{} “{name}”", crate::i18n::t("Highlighted as")),
            }, &["caption", "dim-label"]);
            row.append(&l);
            row
        };
        if !notes.preamble.trim().is_empty() {
            self.chapter.append(&self.note_text(&notes.preamble));
        }
        // the book's or the chapter's, and the passages', in the verses' order
        let mut more: Vec<(At, String)> = crate::note_print::notes_in(&notes, &at.book, at.chapter).into_iter().filter(|(a, _)| !matches!(a.about, About::Verses(x, y) if x == y)).collect();
        let passage = |(a, words): &(At, String)| {
            let card = gtk::Box::new(gtk::Orientation::Vertical, 8);
            card.add_css_class("card");
            card.add_css_class("today-card");
            card.set_widget_name(&card_name(a));
            let go = gtk::Button::builder().label(a.name()).halign(gtk::Align::Start).css_classes(["flat", "heading", "note-ref"]).tooltip_text(format!("{} {}", crate::i18n::t("Open"), a.name())).build();
            let (c, ask) = (self.ctx.clone(), Ask { at: a.clone(), new: false, range: false });
            go.connect_clicked(move |_| c.ask_note(&ask));
            card.append(&go);
            if let (About::Verses(x, y), Some(m)) = (a.about, &bible) {
                let said: Vec<String> = (x..=y).filter_map(|v| m.verse_plain(&a.book, a.chapter, v).map(|t| format!("{v} {}", t.trim()))).collect();
                card.append(&text(&said.join(" "), &["scripture"]));
            }
            card.append(&self.note_text(words));
            self.chapter.append(&card);
        };
        let first = |a: &At| match a.about {
            About::Verses(v, _) => v,
            _ => 0,
        };
        for v in &verses {
            while more.first().is_some_and(|(a, _)| first(a) <= *v) {
                passage(&more.remove(0));
            }
            let r = bible_core::Ref::new(&at.book, at.chapter, *v);
            let card = gtk::Box::new(gtk::Orientation::Vertical, 8);
            card.add_css_class("card");
            card.add_css_class("today-card");
            card.set_widget_name(&card_name(&At::new(&at.book, at.chapter, About::verse(*v), 0)));
            let go = gtk::Button::with_label(&r.to_string());
            go.add_css_class("flat");
            go.add_css_class("heading");
            go.add_css_class("note-ref");
            go.set_halign(gtk::Align::Start);
            go.set_tooltip_text(Some(&format!("{} {r}", crate::i18n::t("Open"))));
            let (c, r2) = (self.ctx.clone(), r.clone());
            go.connect_clicked(move |_| c.open_ref(&r2));
            card.append(&go);
            if let Some(t) = bible.as_ref().and_then(|m| m.verse_plain(&r.book, r.chapter, *v)) {
                card.append(&text(t.trim(), &["scripture"]));
            }
            if let Some(id) = notes.highlights.get(v) {
                card.append(&colour(id, None));
            }
            for h in notes.ranges_for(*v) {
                card.append(&colour(&h.color, Some(&h.text)));
            }
            for n in notes.of(About::verse(*v)) {
                card.append(&self.note_text(n));
            }
            self.chapter.append(&card);
        }
        more.iter().for_each(passage);
        self.stack.set_visible_child_name("chapter");
    }

    /// A note to read, formatted, without its Markdown marks. The verses it
    /// names open, by mouse or keyboard.
    fn note_text(&self, note: &str) -> gtk::Label {
        let l = gtk::Label::builder().use_markup(true).label(crate::note_format::markup(note.trim())).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).xalign(0.0).selectable(true).css_classes(["note-read"]).build();
        self.verses_open(&l);
        l
    }

    fn verses_open(&self, l: &gtk::Label) {
        let c = self.ctx.clone();
        l.connect_activate_link(move |l, uri| match bible_core::Ref::from_uri(uri) {
            Some(r) => {
                crate::peek::at(&c, l, &r);
                gtk::glib::Propagation::Stop
            }
            None => gtk::glib::Propagation::Proceed,
        });
    }

    /// Save what was typed, if anything was. If the file has changed on disk
    /// since (in Obsidian, say), that version is kept beside it.
    /// False when it couldn't be: it goes on waiting.
    fn save_now(&self) -> bool {
        // nothing waits to be saved any more
        self.gen.set(self.gen.get() + 1);
        if !self.waits.replace(false) {
            return true;
        }
        let Some(p) = self.current.borrow().clone() else { return true };
        let text = crate::note_format::all_text(&self.view.buffer());
        let was = self.disk.borrow().clone();
        if text == was {
            return true;
        }
        let done = bible_core::notes::read_text(&p).and_then(|now| {
            let other = now.filter(|n| *n != was && *n != text).map(|n| {
                let to = crate::note_about::beside(&p);
                bible_core::notes::write_text(&to, &n).map(|_| to)
            });
            let other = other.transpose()?;
            bible_core::notes::write_text(&p, &text)?;
            Ok(other)
        });
        match done {
            Ok(other) => {
                *self.disk.borrow_mut() = text;
                if let Some(o) = other {
                    let name = o.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                    self.ctx.toast(&format!("{} “{name}”", crate::i18n::t("This file was changed somewhere else too. That version is kept as")));
                }
                true
            }
            Err(e) => {
                self.waits.set(true);
                self.ctx.toast(&format!("Couldn’t save yet: {e}"));
                false
            }
        }
    }

    fn schedule_save(self: &Rc<Self>) {
        if self.loading.get() {
            return;
        }
        self.waits.set(true);
        let gen = self.gen.get() + 1;
        self.gen.set(gen);
        let w = Rc::downgrade(self);
        glib::timeout_add_local_once(std::time::Duration::from_millis(800), move || {
            let Some(n) = w.upgrade() else { return };
            if n.gen.get() != gen {
                return;
            }
            n.save_now();
        });
    }
}

/// A note's card, by what it's on: the second on a verse is on the verse's.
fn card_name(at: &At) -> String {
    match at.about {
        About::Verses(a, b) if a == b => format!("note-on-{a}"),
        _ => format!("note-on-{:?}-{}", at.about, at.nth),
    }
}

impl Section for NotesView {
    fn id(&self) -> &'static str {
        "notes"
    }
    fn title(&self) -> &'static str {
        "Notes and highlights"
    }
    fn icon(&self) -> &'static str {
        "document-edit-symbolic"
    }
    fn widget(&self) -> gtk::Widget {
        self.root.clone().upcast()
    }
    fn shown(&self) {
        self.pages.set_visible_child_name("notes");
        self.refresh();
    }
    fn keep(&self) {
        self.save_now();
    }
    fn set_narrow(&self, on: bool) {
        self.narrow.set(on);
        self.side.set_width_request(if on { 216 } else { 264 });
        if let Some(t) = self.two.get() {
            t.set_narrow(on);
        }
    }
    fn refresh(&self) {
        self.save_now();
        self.show_clash();
        // (a copy of a file that was changed elsewhere is in the banner)
        let copies: Vec<PathBuf> = crate::sync::copies(&self.ctx.config.borrow().notes_dir).into_iter().map(|c| c.1).collect();
        let files: Vec<PathBuf> = self.ctx.notes().all_files().into_iter().filter(|f| !copies.contains(f)).collect();
        while let Some(c) = self.list.first_child() {
            self.list.remove(&c);
        }
        let root = self.ctx.config.borrow().notes_dir.clone();
        for f in &files {
            let name = f
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            // "Psalms 23" for a chapter, not the file's "Psalms 023"
            let name = match self.chapter_of(f) {
                Some(r) if r.chapter == 0 => crate::note_about::name(&r.book, 0, About::Book),
                Some(r) => r.to_string(),
                // (a study's has its title over it, which a file's name can't always be)
                None if f.starts_with(crate::studies::dir(&root)) => bible_core::notes::read_text(f).ok().flatten().map_or(name, |t| crate::note_about::titled(f, &t).0),
                None => name,
            };
            let folder = f
                .parent()
                .and_then(|p| p.strip_prefix(&root).ok())
                .map(|p| p.display().to_string())
                .unwrap_or_default();
            let b = gtk::Box::new(gtk::Orientation::Vertical, 2);
            let t = gtk::Label::new(Some(&name));
            t.set_xalign(0.0);
            let s = gtk::Label::new(Some(&folder));
            s.set_xalign(0.0);
            s.add_css_class("caption");
            s.add_css_class("dim-label");
            b.append(&t);
            b.append(&s);
            b.set_margin_top(4);
            b.set_margin_bottom(4);
            self.list.append(&b);
        }
        let had = self.current.borrow().clone();
        *self.files.borrow_mut() = files.clone();
        // no notes yet: no empty list column, only the page saying how to start
        let none = files.is_empty();
        self.side.set_visible(!none);
        self.side_sep.set_visible(!none);
        self.main_sb.set_visible(none);
        if none {
            self.stack.set_visible_child_name("empty");
            // nothing to edit: no pencil, nor a file to show
            *self.current.borrow_mut() = None;
            self.text_btn.set_visible(false);
            self.files_btn.set_visible(false);
            self.print.set_visible(false);
            self.open_btn.set_visible(false);
            self.title.set_title(&crate::i18n::t("Notes"));
            self.title.set_subtitle("");
        } else {
            self.files_btn.set_visible(true);
            self.print.set_visible(true);
            let idx = had
                .and_then(|h| files.iter().position(|f| *f == h))
                .unwrap_or(0);
            self.list
                .select_row(self.list.row_at_index(idx as i32).as_ref());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sync: a chapter changed on two computers is said over the page, has both
    /// side by side on a page of its own, and then it's the notes again.
    #[test]
    fn a_chapter_changed_on_two_computers_keeps_both() {
        crate::testutil::gtk_test(|| {
            let (ctx, n, dir, was) = page("clash", &[
                ("Bible/43 John/John 03.md", b"---\nbook: John\nchapter: 3\n---\n\n## 3:16\nfrom the desk\n"),
                ("Bible/43 John/John 03.sync-conflict-20261231-101500-ABCDEF7.md", b"---\nbook: John\nchapter: 3\n---\n\nmy thoughts there\n\n## 3:16\nfrom the laptop\n"),
            ]);
            let win = crate::testutil::in_window(&n.root);
            assert!(n.clash.is_revealed() && n.clash.title().contains("John 3 "), "{}", n.clash.title());
            assert_eq!(n.files.borrow().len(), 1, "the copy isn't a note of its own");
            n.look_at_both();
            crate::testutil::pump();
            assert_eq!(n.pages.visible_child_name().as_deref(), Some("two"));
            let root: &gtk::Widget = n.pages.upcast_ref();
            let said = crate::testutil::label_texts(root).join("|");
            assert!(said.contains("from the desk") && said.contains("from the laptop") && said.contains("my thoughts there"), "{said}");
            crate::testutil::find_named(root, "two-next").and_downcast::<gtk::Button>().unwrap().emit_clicked();
            crate::testutil::pump();
            assert_eq!(n.pages.visible_child_name().as_deref(), Some("notes"));
            let now = std::fs::read_to_string(dir.join("Bible/43 John/John 03.md")).unwrap();
            assert!(["from the desk", "from the laptop", "my thoughts there"].iter().all(|w| now.contains(w)), "{now}");
            assert!(!n.clash.is_revealed());
            assert_eq!(std::fs::read_dir(dir.join("Sync/Set aside")).unwrap().count(), 1);
            win.close();
            ctx.config.borrow_mut().notes_dir = was;
            let _ = std::fs::remove_dir_all(&dir);
        });
    }

    #[test]
    fn a_file_with_every_kind_of_note_reads_in_order_and_is_found_by_its_words() {
        crate::testutil::gtk_test(|| {
            let text = "---\nbook: John\nchapter: 3\n---\n\n## Chapter 3\nby night\n\n## 3:14-18\nlifted up\n\n## 3:16 (2)\na second\n\n## 3:1\nNicodemus\n\n## 3:16\nthe gift\n";
            let (ctx, n, dir, was) = page("kinds", &[("Bible/43 John/John 03.md", text.as_bytes()), ("Bible/43 John/John.md", b"---\nbook: John\n---\n\n## Whole book\nsigns\n"), ("Studies/Born/Again-.md", b"# Again?\n\nfrom above\n")]);
            let win = crate::testutil::in_window(&n.root);
            n.open_file(&dir.join("Bible/43 John/John 03.md"));
            let w: &gtk::Widget = n.chapter.upcast_ref();
            let heads: Vec<String> = crate::testutil::descendants(w).into_iter().filter(|x| x.has_css_class("note-ref")).filter_map(|x| x.downcast::<gtk::Button>().ok()).filter_map(|b| b.label()).map(|l| l.to_string()).collect();
            assert_eq!(heads, ["John 3, whole chapter", "John 3:1", "John 3:14–18", "John 3:16"]);
            let said = crate::testutil::label_texts(w).join("|");
            assert!(said.contains("the gift") && said.contains("a second") && !said.contains("##"), "{said}");
            let names = crate::testutil::label_texts(n.list.upcast_ref());
            assert!(names.iter().any(|t| t == "John, whole book") && names.iter().any(|t| t == "Again?"), "{names:?}");
            // pressed, a passage's note is asked for in the Bible
            let asked = Rc::new(RefCell::new(None));
            let a = asked.clone();
            ctx.set_ask_note(move |x| *a.borrow_mut() = Some(x.clone()));
            crate::testutil::button(w, "John 3:14–18").unwrap().emit_clicked();
            assert_eq!(asked.borrow().as_ref().map(|a| a.at.clone()), Some(At::new("John", 3, About::Verses(14, 18), 0)));
            n.show_found(crate::note_about::find(&ctx.notes(), "signs"));
            assert_eq!(n.side_stack.visible_child_name().as_deref(), Some("found"));
            n.open_hit(0);
            assert_eq!(n.title.title(), "John, whole book");
            assert!(crate::testutil::has_text(w, "signs"));
            n.entry.set_text("");
            n.look_for();
            assert_eq!(n.side_stack.visible_child_name().as_deref(), Some("all"));
            win.close();
            ctx.config.borrow_mut().notes_dir = was;
            let _ = std::fs::remove_dir_all(&dir);
        });
    }

    #[test]
    fn with_no_notes_the_page_is_one_column_and_says_notes_once() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx();
            // an empty notes folder of its own
            let dir = std::env::temp_dir().join(format!("bible-notes-empty-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let was = std::mem::replace(&mut ctx.config.borrow_mut().notes_dir, dir.clone());
            let n = NotesView::new(&ctx);
            n.refresh();
            assert!(!n.side.is_visible(), "no empty list column");
            assert!(!n.side_sep.is_visible());
            assert!(n.main_sb.is_visible(), "the sidebar button moves to the page's header");
            assert_eq!(n.stack.visible_child_name().as_deref(), Some("empty"));
            let shown: Vec<String> = crate::testutil::descendants(n.root.upcast_ref())
                .into_iter()
                // shown: it and every widget above it, up to the page, visible
                .filter(|w| std::iter::successors(Some(w.clone()), |x| x.parent()).all(|x| x.is_visible()))
                .filter_map(|w| w.downcast::<adw::WindowTitle>().ok())
                .map(|t| t.title().to_string())
                .collect();
            assert_eq!(shown.iter().filter(|t| *t == "Notes").count(), 1, "one 'Notes' title: {shown:?}");

            // a first note: the list comes back, with the button in its header
            std::fs::create_dir_all(dir.join("Bible")).unwrap();
            std::fs::write(dir.join("Bible/John 03.md"), "# John 3\n\nborn again\n").unwrap();
            n.refresh();
            assert!(n.side.is_visible() && n.side_sep.is_visible(), "the list is back");
            assert!(!n.main_sb.is_visible(), "one sidebar button, in the list's header");
            // the file opens with the formatting bar over it, shown as prose
            n.open_file(&dir.join("Bible/John 03.md"));
            assert_eq!(n.stack.visible_child_name().as_deref(), Some("chapter"), "a file of your own, to read");
            n.text_btn.set_active(true);
            assert!(crate::ctx::find_named(n.root.upcast_ref(), "note-format-bar").is_some());
            assert!(!n.view.is_monospace(), "notes read as prose, not code");
            assert!(n.files_btn.is_visible(), "Show in Files in the header");
            // with the list and the bar, the page still fits a 640 px window
            let (min, _, _, _) = n.root.measure(gtk::Orientation::Horizontal, -1);
            // with room to spare: CI's fonts come out about 15 px wider than ours
            assert!(min <= 605, "the Notes page needs {min} px");
            ctx.config.borrow_mut().notes_dir = was;
            let _ = std::fs::remove_dir_all(&dir);
        });
    }

    #[test]
    fn a_chapter_s_notes_read_as_verses_not_as_the_file_s_code() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let dir = std::env::temp_dir().join(format!("bible-notes-read-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            let was = std::mem::replace(&mut ctx.config.borrow_mut().notes_dir, dir.clone());
            let id = ctx.config.borrow().palette[0].id.clone();
            let name = ctx.config.borrow().palette[0].name.clone();
            let mut c = bible_core::notes::ChapterNotes::default();
            c.highlights.insert(4, id.clone());
            c.notes.insert(1, "**He** leads, see John 10:11".into());
            ctx.notes().save("Ps", 23, &c).unwrap();
            let opened = Rc::new(RefCell::new(None));
            let o = opened.clone();
            ctx.set_open_ref(move |r| *o.borrow_mut() = Some(r.to_string()));
            let n = NotesView::new(&ctx);
            n.refresh();
            assert_eq!(n.stack.visible_child_name().as_deref(), Some("chapter"));
            assert_eq!(n.title.title(), "Psalms 23");
            let w: &gtk::Widget = n.chapter.upcast_ref();
            assert!(crate::testutil::has_text(w, "Highlighted as") && crate::testutil::has_text(w, &name));
            let all = crate::testutil::label_texts(w).join("|");
            assert!(!all.contains("---") && !all.contains("color:"), "{all}");
            let read: Vec<gtk::Label> = crate::testutil::descendants(w).into_iter().filter(|x| x.has_css_class("note-read")).filter_map(|x| x.downcast().ok()).collect();
            assert_eq!(read[0].text(), "He leads, see John 10:11", "its marks are hidden");
            assert!(read[0].label().contains("<a href=\"bible://John.10.11\">John 10:11</a>"), "{}", read[0].label());
            assert!(crate::testutil::dead_verses(w).is_empty(), "{:?}", crate::testutil::dead_verses(w));
            crate::testutil::button(w, "Psalms 23:4").unwrap().emit_clicked();
            assert_eq!(opened.borrow().as_deref(), Some("Psalms 23:4"));
            n.open_btn.emit_clicked();
            assert_eq!(opened.borrow().as_deref(), Some("Psalms 23:1"), "at the first verse marked");
            // the file is there to edit, and what's typed shows
            n.text_btn.set_active(true);
            assert_eq!(n.stack.visible_child_name().as_deref(), Some("file"));
            let b = n.view.buffer();
            let t = b.text(&b.start_iter(), &b.end_iter(), false).replace("leads", "guides");
            assert!(t.starts_with("---"), "the whole file: {t}");
            b.set_text(&t);
            n.text_btn.set_active(false);
            assert_eq!(n.stack.visible_child_name().as_deref(), Some("chapter"));
            assert!(ctx.notes().load("Ps", 23).notes[&1].contains("guides"));
            ctx.config.borrow_mut().notes_dir = was;
            let _ = std::fs::remove_dir_all(&dir);
        });
    }

    /// A Notes page on a folder of its own, and the folder.
    fn page(name: &str, files: &[(&str, &[u8])]) -> (Rc<Ctx>, Rc<NotesView>, PathBuf, PathBuf) {
        let ctx = crate::testutil::ctx();
        let dir = std::env::temp_dir().join(format!("bible-notes-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (f, text) in files {
            let p = dir.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        let was = std::mem::replace(&mut ctx.config.borrow_mut().notes_dir, dir.clone());
        let n = NotesView::new(&ctx);
        n.refresh();
        (ctx, n, dir, was)
    }

    #[test]
    fn hiding_the_marks_never_takes_them_out_of_the_file() {
        crate::testutil::gtk_test(|| {
            let text = "---\nbook: Ps\nchapter: 23\nhighlights:\n  - {verse: 4, color: promises}\n---\n\n## 23:1\n**He** leads\n";
            let f = "Bible/19 Psalms/Psalms 023.md";
            let (ctx, n, dir, was) = page("marks", &[(f, text.as_bytes())]);
            let marks = std::mem::replace(&mut ctx.config.borrow_mut().note_marks, false);
            n.open_file(&dir.join(f));
            n.bar.set_marks(false);
            n.text_btn.set_active(true);
            n.text_btn.set_active(false);
            assert_eq!(std::fs::read_to_string(dir.join(f)).unwrap(), text, "nothing typed, nothing changed");
            n.text_btn.set_active(true);
            let b = n.view.buffer();
            b.insert(&mut b.end_iter(), "home");
            n.keep();
            assert_eq!(std::fs::read_to_string(dir.join(f)).unwrap(), format!("{text}home"));
            let mut c = ctx.config.borrow_mut();
            (c.notes_dir, c.note_marks) = (was, marks);
            let _ = std::fs::remove_dir_all(&dir);
        });
    }

    #[test]
    fn what_was_typed_is_saved_before_another_file_opens_or_the_page_refreshes() {
        crate::testutil::gtk_test(|| {
            let (ctx, n, dir, was) = page("switch", &[("a.md", b"alpha\n"), ("b.md", b"beta\n"), ("Sermons/Romans 8.md", b"my sermon\n")]);
            let read = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap();
            let type_in = |t: &str| n.view.buffer().insert(&mut n.view.buffer().end_iter(), t);
            n.open_file(&dir.join("a.md"));
            type_in("typed just now\n");
            n.open_file(&dir.join("b.md"));
            assert_eq!((read("a.md").as_str(), read("b.md").as_str()), ("alpha\ntyped just now\n", "beta\n"));
            type_in("more");
            let at = n.view.buffer().cursor_position();
            n.refresh();
            assert_eq!(read("b.md"), "beta\nmore");
            assert_eq!(n.current.borrow().as_ref(), Some(&dir.join("b.md")), "the same file stays open");
            assert_eq!(n.view.buffer().cursor_position(), at, "and the cursor where it was");
            // a file of your own called like a chapter is its own text
            n.open_file(&dir.join("Sermons/Romans 8.md"));
            assert!(crate::testutil::label_texts(n.chapter.upcast_ref()).iter().all(|t| !t.starts_with("Romans 8:")), "not the chapter's verses");
            assert_eq!(crate::note_format::all_text(&n.view.buffer()), "my sermon\n");
            ctx.config.borrow_mut().notes_dir = was;
            let _ = std::fs::remove_dir_all(&dir);
        });
    }

    #[test]
    fn a_file_changed_elsewhere_or_unreadable_is_never_written_over() {
        crate::testutil::gtk_test(|| {
            let f = "Bible/43 John/John 03.md";
            let bad = "Bible/43 John/John 04.md";
            let (ctx, n, dir, was) = page("elsewhere", &[(f, b"## 3:1\nborn again\n"), (bad, b"## 4:1\ncaf\xe9\n")]);
            n.open_file(&dir.join(f));
            // changed in Obsidian while open; looked at here, nothing typed
            std::fs::write(dir.join(f), "## 3:1\nborn again\n\n## 3:5\nwritten in Obsidian\n").unwrap();
            n.text_btn.set_active(true);
            n.text_btn.set_active(false);
            assert!(std::fs::read_to_string(dir.join(f)).unwrap().contains("Obsidian"));
            assert!(ctx.notes().load("John", 3).notes.contains_key(&5));
            // typed here too: both are kept
            n.text_btn.set_active(true);
            n.view.buffer().set_text("## 3:1\nborn from above\n");
            n.keep();
            assert!(std::fs::read_to_string(dir.join(f)).unwrap().contains("from above"));
            assert!(std::fs::read_to_string(dir.join("Bible/43 John/John 03 (other version).md")).unwrap().contains("Obsidian"));
            // not UTF-8: said so, nothing to type in, left alone
            n.open_file(&dir.join(bad));
            assert!(crate::testutil::find_named(n.root.upcast_ref(), "notes-unreadable").is_some());
            assert!(!n.text_btn.is_visible());
            n.keep();
            assert_eq!(std::fs::read(dir.join(bad)).unwrap(), b"## 4:1\ncaf\xe9\n");
            ctx.config.borrow_mut().notes_dir = was;
            let _ = std::fs::remove_dir_all(&dir);
        });
    }

    #[test]
    fn with_no_notes_yet_there_is_nothing_to_type_in() {
        crate::testutil::gtk_test(|| {
            let (ctx, n, dir, was) = page("none", &[]);
            assert_eq!(n.stack.visible_child_name().as_deref(), Some("empty"));
            assert!(!n.text_btn.is_visible() && !n.files_btn.is_visible() && !n.open_btn.is_visible());
            // the first note: they're there
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("a.md"), "alpha\n").unwrap();
            n.refresh();
            assert!(n.files_btn.is_visible());
            ctx.config.borrow_mut().notes_dir = was;
            let _ = std::fs::remove_dir_all(&dir);
        });
    }

    #[test]
    fn a_save_that_failed_keeps_the_words_and_the_file_open() {
        crate::testutil::gtk_test(|| {
            let (ctx, n, dir, was) = page("fail", &[("a.md", b"alpha\n"), ("b.md", b"beta\n")]);
            n.open_file(&dir.join("a.md"));
            // the disk refuses for a moment
            std::fs::create_dir_all(dir.join("a.md.tmp/x")).unwrap();
            n.view.buffer().insert(&mut n.view.buffer().end_iter(), "a long thought");
            n.open_file(&dir.join("b.md"));
            n.refresh();
            assert_eq!(n.current.borrow().as_ref(), Some(&dir.join("a.md")), "still with it");
            assert_eq!(crate::note_format::all_text(&n.view.buffer()), "alpha\na long thought");
            std::fs::remove_dir_all(dir.join("a.md.tmp")).unwrap();
            n.open_file(&dir.join("b.md"));
            assert_eq!(std::fs::read_to_string(dir.join("a.md")).unwrap(), "alpha\na long thought");
            assert_eq!(crate::note_format::all_text(&n.view.buffer()), "beta\n");
            ctx.config.borrow_mut().notes_dir = was;
            let _ = std::fs::remove_dir_all(&dir);
        });
    }

    #[test]
    fn a_kept_trail_reads_as_a_list_of_verses_not_as_code() {
        let m = crate::note_format::markup("- [John 3](bible://John.3) & **so** *loved*");
        assert_eq!(m, "- <a href=\"bible://John.3\">John 3</a> &amp; <b>so</b> <i>loved</i>");
        assert_eq!(crate::note_format::markup("a [note and 2 * 3"), "a [note and 2 * 3");
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let dir = std::env::temp_dir().join(format!("bible-own-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(dir.join("Verse lists")).unwrap();
            ctx.config.borrow_mut().notes_dir = dir.clone();
            let f = dir.join("Verse lists/The lifted serpent.md");
            std::fs::write(&f, "# The lifted serpent\n\nA reading trail\n\n- [John 3](bible://John.3)\n- [Numbers 21](bible://Num.21)\n").unwrap();
            let n = NotesView::new(&ctx);
            n.open_file(&f);
            assert_eq!(n.stack.visible_child_name().as_deref(), Some("chapter"), "to read");
            let said = crate::testutil::label_texts(n.chapter.upcast_ref()).join("|");
            assert!(said.contains("The lifted serpent") && said.contains("John 3") && !said.contains("bible://") && !said.contains('#'), "{said}");
            // the pencil still opens the file itself, and what's typed is kept
            assert!(n.text_btn.is_visible());
            n.text_btn.set_active(true);
            assert_eq!(n.stack.visible_child_name().as_deref(), Some("file"));
            assert!(crate::note_format::all_text(&n.view.buffer()).starts_with("# The lifted"));
            let _ = std::fs::remove_dir_all(&dir);
        });
    }
}
