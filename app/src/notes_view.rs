//! Notes: every Markdown file in your notes folder, editable in place.

use crate::ctx::{sidebar_button, Ctx, Section};
use adw::prelude::*;
use bible_core::v11n;
use gtk::{gio, glib};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

pub struct NotesView {
    ctx: Rc<Ctx>,
    root: adw::ToolbarView,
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

/// A line of Markdown's links, bold and italics as Pango markup:
/// "[John 3](bible://John.3)" becomes a link that says John 3.
fn links_markup(line: &str) -> String {
    let esc = |t: &str| gtk::glib::markup_escape_text(t).to_string();
    let mut out = String::new();
    let mut rest = line;
    while let Some(i) = rest.find('[') {
        let (before, from) = rest.split_at(i);
        let link = from.find("](").and_then(|m| from[m..].find(')').map(|e| (&from[1..m], &from[m + 2..m + e], &from[m + e + 1..])));
        match link {
            Some((name, to, after)) => {
                out.push_str(&format!("{}<a href=\"{}\">{}</a>", esc(before), esc(to), esc(name)));
                rest = after;
            }
            None => break,
        }
    }
    out.push_str(&esc(rest));
    // pairs of marks only
    for (mark, tag) in [("**", "b"), ("*", "i")] {
        let parts: Vec<&str> = out.split(mark).collect();
        if parts.len() > 2 && parts.len() % 2 == 1 {
            out = parts.iter().enumerate().map(|(i, p)| if i % 2 == 1 { format!("<{tag}>{p}</{tag}>") } else { p.to_string() }).collect();
        }
    }
    if crate::render::markup_ok(&out) { out } else { esc(line) }
}

/// The chapter a file is of: the app names them "John 03.md", in "43 John".
fn chapter_of(p: &Path) -> Option<bible_core::Ref> {
    let text = bible_core::notes::read_text(p).ok()??;
    let field = |k: &str| text.lines().take(12).find_map(|l| l.strip_prefix(k)).map(|v| v.trim().to_string());
    Some(bible_core::Ref::new(&field("book:")?, field("chapter:")?.parse().ok()?, 0))
}

/// "John 3", or the name of a page of your own.
fn called(p: &Path) -> String {
    chapter_of(p).map(|r| r.to_string()).unwrap_or_else(|| p.file_stem().unwrap_or_default().to_string_lossy().into_owned())
}

/// Does what was picked with a file changed on two computers.
fn settle(root: &Path, (of, copy): (&Path, &Path), chapter: Option<&bible_core::Ref>, links: bool, how: &str) -> std::io::Result<()> {
    use bible_core::notes;
    match (how, chapter) {
        ("mine", _) => {}
        ("theirs", _) => {
            // the one it takes the place of is put aside too
            let text = notes::read_text(copy)?.unwrap_or_default();
            crate::sync::set_aside(root, of)?;
            notes::write_text(of, &text)?;
        }
        (_, Some(r)) => {
            let n = notes::both(&notes::read_chapter(of, r.chapter)?, &notes::read_chapter(copy, r.chapter)?);
            notes::write_chapter(of, &r.book, r.chapter, &n, links)?;
        }
        // a page of your own: each stays, under a name of its own
        _ => {
            let stem = of.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let to = (1..).map(|i| of.with_file_name(if i == 1 { format!("{stem}, other copy.md") } else { format!("{stem}, other copy {i}.md") })).find(|p| !p.exists());
            return to.map_or(Ok(()), |to| std::fs::rename(copy, to));
        }
    }
    crate::sync::set_aside(root, copy)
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
        let side = adw::ToolbarView::new();
        side.add_top_bar(&side_header);
        side.set_content(Some(&list_scroll));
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
        main_header.set_title_widget(Some(&title));
        main_header.pack_end(&open_btn);
        let files_btn = crate::note_format::show_in_files_icon();
        main_header.pack_end(&files_btn);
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
        root.set_content(Some(&paned));

        let n = Rc::new(NotesView {
            ctx: ctx.clone(),
            root,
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
                    r.verse = notes.highlights.keys().chain(notes.notes.keys()).chain(notes.ranges.iter().map(|h| &h.verse)).min().copied().unwrap_or(0);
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

    /// The chapter a file holds the notes of: "Bible/43 John/John 03.md", and
    /// not a file of your own called "Romans 8.md" somewhere else.
    fn chapter_of(&self, p: &std::path::Path) -> Option<bible_core::Ref> {
        let stem = p.file_stem()?.to_string_lossy().to_string();
        let (name, ch) = stem.rsplit_once(' ')?;
        let ch: u16 = ch.parse().ok()?;
        let osis = bible_core::refs::canonical_book(name)?;
        v11n::system("KJVA").book(&osis)?;
        (self.ctx.notes().chapter_path(&osis, ch) == *p).then(|| bible_core::Ref::new(&osis, ch, 0))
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
            &p.file_name()
                .map(|f| f.to_string_lossy().to_string())
                .unwrap_or_default(),
        );
        self.title.set_subtitle(&rel);
        let chapter = self.current_ref();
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
            let name = called(of);
            self.clash.set_title(&glib::markup_escape_text(&crate::i18n::t("{} was changed on two computers").replace("{}", &name)));
        }
        self.clash.set_revealed(!all.is_empty());
    }

    /// Both copies of a file, side by side, and what to do with them. None is
    /// ever picked without asking, or thrown away.
    fn look_at_both(self: &Rc<Self>) {
        use bible_core::notes;
        let t = crate::i18n::t;
        let root = self.ctx.config.borrow().notes_dir.clone();
        let Some((of, copy)) = crate::sync::copies(&root).into_iter().next() else {
            return self.show_clash();
        };
        // what's typed here goes in first
        if !self.save_now() {
            return;
        }
        let name = called(&of);
        let chapter = chapter_of(&of);
        let texts: Vec<(String, String, String)> = match &chapter {
            Some(r) => {
                let (a, b) = (notes::read_chapter(&of, r.chapter).unwrap_or_default(), notes::read_chapter(&copy, r.chapter).unwrap_or_default());
                let verses: std::collections::BTreeSet<u16> = a.notes.keys().chain(b.notes.keys()).copied().collect();
                let of = |n: &notes::ChapterNotes, v: &u16| n.notes.get(v).map(|x| x.trim().to_string()).unwrap_or_default();
                // (what's written above the verses, and the file's own fields)
                let over = [(t("Above the verses"), a.preamble.trim().to_string(), b.preamble.trim().to_string()), (t("The file’s own fields"), a.front.join("\n"), b.front.join("\n"))];
                let over = over.into_iter().filter(|(_, a, b)| a != b);
                over.chain(verses.iter().map(|v| (bible_core::Ref::new(&r.book, r.chapter, *v).to_string(), of(&a, v), of(&b, v))).filter(|(_, a, b)| a != b)).collect()
            }
            None => vec![(name.clone(), notes::read_text(&of).ok().flatten().unwrap_or_default(), notes::read_text(&copy).ok().flatten().unwrap_or_default())],
        };
        let grid = gtk::Grid::builder().column_spacing(18).row_spacing(10).column_homogeneous(true).build();
        let put = |s: &str, css: &str, col: i32, row: i32, wide: i32| {
            let l = gtk::Label::builder().label(s).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).xalign(0.0).yalign(0.0).selectable(true).css_classes([css]).build();
            grid.attach(&l, col, row, wide, 1);
        };
        put(&t("In your notes"), "heading", 0, 0, 1);
        // when it was written: which computer that was, you know
        let when = std::fs::metadata(&copy).and_then(|m| m.modified()).ok().filter(|_| !crate::clock::is_still()).map(chrono::DateTime::<chrono::Local>::from).map(|d| format!(" · {}, {}", crate::i18n::date(d.date_naive(), crate::i18n::Date::MonthDay), d.format("%H:%M")));
        put(&format!("{}{}", t("The other copy"), when.unwrap_or_default()), "heading", 1, 0, 1);
        if texts.is_empty() {
            put(&t("The notes are the same. Only highlights differ."), "dim-label", 0, 1, 2);
        }
        for (i, (at, a, b)) in texts.iter().enumerate() {
            let row = 1 + 2 * i as i32;
            put(at, "caption-heading", 0, row, 2);
            for (col, x) in [(0, a), (1, b)] {
                put(&if x.is_empty() { t("Nothing here") } else { x.lines().map(crate::note_format::plain_words).collect::<Vec<_>>().join("\n") }, if x.is_empty() { "dim-label" } else { "body" }, col, row + 1, 1);
            }
        }
        let sc = gtk::ScrolledWindow::builder().child(&grid).hscrollbar_policy(gtk::PolicyType::Never).propagate_natural_height(true).max_content_height(380).width_request(560).build();
        let d = adw::AlertDialog::new(
            Some(&crate::i18n::t("{} was changed on two computers").replace("{}", &name)),
            Some(&t("Whatever you choose, the other copy is put in Sync, Set aside, in your notes folder.")),
        );
        d.set_extra_child(Some(&sc));
        d.add_responses(&[("later", &t("Not Now")), ("theirs", &t("Use the Other")), ("mine", &t("Keep Mine")), ("both", &t("Keep Both"))]);
        d.set_response_appearance("both", adw::ResponseAppearance::Suggested);
        d.set_default_response(Some("both"));
        d.set_close_response("later");
        let w = Rc::downgrade(self);
        d.connect_response(None, move |_, r| {
            let Some(n) = w.upgrade().filter(|_| r != "later") else { return };
            if let Err(e) = settle(&root, (&of, &copy), chapter.as_ref(), n.ctx.config.borrow().obsidian_links, r) {
                n.ctx.toast(&format!("{} {e}", t("That couldn’t be done:")));
            }
            n.refresh_after_clash(&of);
        });
        d.present(Some(&self.root));
    }

    fn refresh_after_clash(&self, of: &Path) {
        *self.current.borrow_mut() = None;
        self.ctx.refresh_all();
        self.open_file(&of.to_path_buf());
        self.show_clash();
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
                l.set_markup(&links_markup(heading.trim()));
                l.add_css_class(if level == 1 { "title-2" } else { "heading" });
            } else {
                let item = line.trim_start().strip_prefix("- ");
                l.set_markup(&item.map(|i| format!("•  {}", links_markup(i))).unwrap_or_else(|| links_markup(line)));
            }
            let c = self.ctx.clone();
            l.connect_activate_link(move |_, uri| match bible_core::Ref::from_uri(uri) {
                Some(r) => {
                    c.open_ref(&r);
                    gtk::glib::Propagation::Stop
                }
                None => gtk::glib::Propagation::Proceed,
            });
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
        for v in &verses {
            let r = bible_core::Ref::new(&at.book, at.chapter, *v);
            let card = gtk::Box::new(gtk::Orientation::Vertical, 8);
            card.add_css_class("card");
            card.add_css_class("today-card");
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
            if let Some(n) = notes.notes.get(v) {
                card.append(&self.note_text(n));
            }
            self.chapter.append(&card);
        }
        self.stack.set_visible_child_name("chapter");
    }

    /// A note to read, formatted, without its Markdown marks.
    fn note_text(&self, note: &str) -> gtk::TextView {
        let v = gtk::TextView::builder().editable(false).cursor_visible(false).wrap_mode(gtk::WrapMode::WordChar).build();
        v.add_css_class("note-read");
        // the marks show on the cursor's line, so it waits on an empty last one
        v.buffer().set_text(&format!("{}\n", bible_core::notes::unlink(note.trim())));
        v.buffer().place_cursor(&v.buffer().end_iter());
        crate::note_format::restyle(&v, false);
        // GTK can measure the words before it knows how wide they'll be (one
        // letter to a line), and leave the page a hole that tall: measured
        // again once they're on the page
        v.connect_map(|v| {
            for ms in [30, 250] {
                let v = v.downgrade();
                gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(ms), move || {
                    if let Some(v) = v.upgrade() {
                        v.queue_resize();
                    }
                });
            }
        });
        v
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
                let to = beside(&p);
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

/// A free name beside a file: "John 03 (other version).md".
fn beside(p: &std::path::Path) -> PathBuf {
    let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    (1..)
        .map(|i| p.with_file_name(if i == 1 { format!("{stem} (other version).md") } else { format!("{stem} (other version {i}).md") }))
        .find(|x| !x.exists())
        .expect("a free name")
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
        self.refresh();
    }
    fn keep(&self) {
        self.save_now();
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
            let name = self.chapter_of(f).map(|r| r.to_string()).unwrap_or(name);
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
            self.open_btn.set_visible(false);
            self.title.set_title(&crate::i18n::t("Notes"));
            self.title.set_subtitle("");
        } else {
            self.files_btn.set_visible(true);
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

    /// Sync: a chapter changed on two computers has both, side by side, and
    /// nothing of either is lost whatever you pick.
    #[test]
    fn a_chapter_changed_on_two_computers_keeps_both() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let dir = std::env::temp_dir().join(format!("bible-clash-{}", std::process::id()));
            for (pick, want, not) in [("both", vec!["from the desk", "from the laptop"], ""), ("mine", vec!["from the desk"], "laptop"), ("theirs", vec!["from the laptop"], "desk")] {
                let _ = std::fs::remove_dir_all(&dir);
                let was = std::mem::replace(&mut ctx.config.borrow_mut().notes_dir, dir.clone());
                let of = dir.join("Bible/43 John/John 03.md");
                let copy = dir.join("Bible/43 John/John 03.sync-conflict-20261231-101500-ABCDEF7.md");
                std::fs::create_dir_all(of.parent().unwrap()).unwrap();
                std::fs::write(&of, "---\nbook: John\nchapter: 3\n---\n\n## 3:16\nfrom the desk\n").unwrap();
                std::fs::write(&copy, "---\nbook: John\nchapter: 3\n---\n\nmy thoughts there\n\n## 3:16\nfrom the laptop\n").unwrap();
                let n = NotesView::new(&ctx);
                let win = crate::testutil::in_window(&n.root);
                n.refresh();
                assert!(n.clash.is_revealed() && n.clash.title().contains("John 3 "), "{}", n.clash.title());
                assert_eq!(n.files.borrow().len(), 1, "the copy isn't a note of its own");
                n.look_at_both();
                crate::testutil::pump();
                let d = gtk::Window::list_toplevels().iter().flat_map(crate::testutil::descendants).find_map(|w| w.downcast::<adw::AlertDialog>().ok()).expect("both, side by side");
                let said = crate::testutil::label_texts(d.upcast_ref());
                assert!(said.iter().any(|l| l == "from the desk") && said.iter().any(|l| l == "from the laptop") && said.iter().any(|l| l == "my thoughts there"), "{said:?}");
                d.emit_by_name::<()>("response", &[&pick]);
                crate::testutil::pump();
                let now = std::fs::read_to_string(&of).unwrap();
                assert!(want.iter().all(|w| now.contains(w)) && (not.is_empty() || !now.contains(not)), "{pick}: {now}");
                assert!(!copy.exists() && !n.clash.is_revealed());
                let aside = std::fs::read_dir(dir.join("Sync/Set aside")).unwrap().count();
                assert_eq!(aside, if pick == "theirs" { 2 } else { 1 }, "{pick}: nothing's thrown away");
                win.close();
                ctx.config.borrow_mut().notes_dir = was;
            }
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
            let views: Vec<gtk::TextView> = crate::testutil::descendants(w).into_iter().filter_map(|x| x.downcast().ok()).collect();
            let b = views[0].buffer();
            let t = b.text(&b.start_iter(), &b.end_iter(), true).to_string();
            assert!(t.contains("see John 10:11") && !t.contains("bible://"), "{t}");
            assert!(!b.text(&b.start_iter(), &b.end_iter(), false).contains("**"), "the marks are hidden");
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
        let m = links_markup("- [John 3](bible://John.3) & **so** *loved*");
        assert_eq!(m, "- <a href=\"bible://John.3\">John 3</a> &amp; <b>so</b> <i>loved</i>");
        assert_eq!(links_markup("a [note and 2 * 3"), "a [note and 2 * 3");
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
