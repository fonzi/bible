//! Notes: every Markdown file in your notes folder, editable in place.

use crate::ctx::{sidebar_button, Ctx, Section};
use adw::prelude::*;
use bible_core::v11n;
use gtk::{gio, glib};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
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
    /// styles the editor as you type, and its formatting bar
    bar: Rc<crate::note_format::Bar>,
    files_btn: gtk::Button,
    /// a chapter's notes to read, and the switch to its text
    chapter: gtk::Box,
    text_btn: gtk::ToggleButton,
    current: RefCell<Option<PathBuf>>,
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
        folder_btn.set_tooltip_text(Some("Open the notes folder"));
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
            .title("No notes yet")
            .description("Select a verse in the Bible and write in the Notes tab. Each chapter becomes a Markdown file here, ready for Obsidian too.")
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
        text_btn.set_tooltip_text(Some(crate::i18n::t("Edit the file as text (Markdown)").as_str()));
        let title = adw::WindowTitle::new("Notes", "");
        // its word gives way before the page would need more than half a
        // screen (fonts differ a little from one computer to the next)
        let open_btn = gtk::Button::new();
        open_btn.set_child(Some(&adw::ButtonContent::builder().icon_name("bibleapp-book-symbolic").label("Open in Bible").can_shrink(true).build()));
        open_btn.set_tooltip_text(Some("Open in Bible"));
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
            bar,
            files_btn,
            chapter,
            text_btn,
            current: RefCell::new(None),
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
                n.save_now();
                n.show_chapter();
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

    /// Work out which chapter a file under Bible/ belongs to from its name ("John 03.md").
    fn current_ref(&self) -> Option<bible_core::Ref> {
        let p = self.current.borrow().clone()?;
        let stem = p.file_stem()?.to_string_lossy().to_string();
        let (name, ch) = stem.rsplit_once(' ')?;
        let ch: u16 = ch.parse().ok()?;
        let osis = bible_core::refs::canonical_book(name)?;
        v11n::system("KJVA").book(&osis)?;
        Some(bible_core::Ref::new(&osis, ch, 0))
    }

    fn open_file(&self, p: &PathBuf) {
        self.loading.set(true);
        let text = std::fs::read_to_string(p).unwrap_or_default();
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
        // a chapter's notes are shown to read; other notes are text already
        self.text_btn.set_visible(chapter.is_some());
        self.text_btn.set_active(false);
        match chapter {
            Some(_) => self.show_chapter(),
            None => self.stack.set_visible_child_name("file"),
        }
        self.loading.set(false);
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
            let c = self.ctx.config.borrow().colour(id).cloned();
            let dot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            dot.add_css_class("swatch-dot");
            dot.add_css_class(&format!("swatch-{id}"));
            dot.set_valign(gtk::Align::Center);
            row.append(&dot);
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
        v
    }

    fn save_now(&self) {
        let cur = self.current.borrow().clone();
        // nothing waits to be saved any more
        self.gen.set(self.gen.get() + 1);
        if let Some(p) = cur {
            let b = self.view.buffer();
            let t = b.text(&b.start_iter(), &b.end_iter(), false);
            if let Err(e) = std::fs::write(&p, t.as_str()) {
                self.ctx.toast(&format!("Couldn’t save: {e}"));
            }
        }
    }

    fn schedule_save(self: &Rc<Self>) {
        if self.loading.get() {
            return;
        }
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
    fn refresh(&self) {
        let files = self.ctx.notes().all_files();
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
            let chapter = name.rsplit_once(' ').and_then(|(b, c)| Some((bible_core::refs::canonical_book(b)?, c.parse::<u16>().ok()?)));
            let name = chapter.map(|(b, c)| bible_core::Ref::new(&b, c, 0).to_string()).unwrap_or(name);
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
            self.open_btn.set_visible(false);
            self.title.set_title("Notes");
            self.title.set_subtitle("");
        } else {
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
}
