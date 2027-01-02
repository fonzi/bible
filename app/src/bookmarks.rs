//! Bookmarks: verses saved with tags, filterable and exportable.

use crate::config::Bookmark;
use crate::ctx::{page, Ctx, Section};
use adw::prelude::*;
use bible_core::refs::parse_osis;
use gtk::glib;
use std::cell::RefCell;
use std::rc::Rc;

fn parse_tags(s: &str) -> Vec<String> {
    let mut t: Vec<String> = s
        .split([',', ' '])
        .map(|t| t.trim().trim_start_matches('#').to_lowercase())
        .filter(|t| !t.is_empty())
        .collect();
    t.dedup();
    t
}

/// The verse text from the reading Bible, plain.
fn verse_text(ctx: &Ctx, osis: &str) -> String {
    let (Some(m), Some(r)) = (ctx.bible(), parse_osis(osis)) else {
        return String::new();
    };
    m.verse_plain(&r.book, r.chapter, r.verse)
        .unwrap_or_default()
}

/// Bookmarks as Markdown, grouped by tag, with Obsidian links to the chapter notes.
pub fn to_markdown(ctx: &Ctx, marks: &[Bookmark]) -> String {
    let version = ctx.bible().map(|m| m.abbreviation()).unwrap_or_default();
    let mut out = format!(
        "# Bookmarks\n\nExported {} · {version}\n\n",
        crate::i18n::date(crate::clock::today(), crate::i18n::Date::Day)
    );
    let mut tags: Vec<String> = marks.iter().flat_map(|b| b.tags.clone()).collect();
    tags.sort();
    tags.dedup();
    let mut sections: Vec<(String, Vec<&Bookmark>)> = tags
        .iter()
        .map(|t| {
            (
                format!("#{t}"),
                marks.iter().filter(|b| b.tags.contains(t)).collect(),
            )
        })
        .collect();
    let untagged: Vec<&Bookmark> = marks.iter().filter(|b| b.tags.is_empty()).collect();
    if !untagged.is_empty() {
        sections.push(("Untagged".into(), untagged));
    }
    for (title, list) in sections {
        out.push_str(&format!("## {title}\n\n"));
        for b in list {
            let Some(r) = parse_osis(&b.osis) else {
                continue;
            };
            let text = verse_text(ctx, &b.osis);
            out.push_str(&format!("- **{r}** {text}\n"));
        }
        out.push('\n');
    }
    out
}

pub struct BookmarksView {
    ctx: Rc<Ctx>,
    root: adw::ToolbarView,
    filters: gtk::FlowBox,
    list: gtk::ListBox,
    empty: adw::StatusPage,
    stack: gtk::Stack,
    filter: RefCell<Option<String>>,
    me: RefCell<std::rc::Weak<BookmarksView>>,
}

impl BookmarksView {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<BookmarksView> {
        let filters = gtk::FlowBox::new();
        filters.set_selection_mode(gtk::SelectionMode::None);
        filters.set_max_children_per_line(12);
        filters.set_column_spacing(6);
        filters.set_row_spacing(6);
        let list = gtk::ListBox::new();
        list.add_css_class("boxed-list");
        list.set_selection_mode(gtk::SelectionMode::None);
        let body = gtk::Box::new(gtk::Orientation::Vertical, 14);
        body.append(&filters);
        body.append(&list);
        let clamp = adw::Clamp::builder().maximum_size(820).child(&body).build();
        clamp.set_margin_top(24);
        clamp.set_margin_bottom(32);
        clamp.set_margin_start(18);
        clamp.set_margin_end(18);
        let scroll = gtk::ScrolledWindow::builder()
            .child(&clamp)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build();
        let empty = adw::StatusPage::builder()
            .icon_name("user-bookmarks-symbolic")
            .title(crate::i18n::t("No bookmarks yet").as_str())
            .description(crate::i18n::t("Click a verse in the Bible and choose Bookmark. Add tags here to group them, like #promises or #prayer.").as_str())
            .build();
        let stack = gtk::Stack::new();
        stack.add_named(&scroll, Some("list"));
        stack.add_named(&empty, Some("empty"));
        let (root, hb) = page(ctx, "Bookmarks", "", &stack);
        let export = gtk::Button::with_label(crate::i18n::t("Export").as_str());
        export.set_tooltip_text(Some(
            "Save the bookmarks shown as a text file in your notes folder",
        ));
        hb.pack_end(&export);
        let v = Rc::new(BookmarksView {
            ctx: ctx.clone(),
            root,
            filters,
            list,
            empty,
            stack,
            filter: RefCell::new(None),
            me: Default::default(),
        });
        *v.me.borrow_mut() = Rc::downgrade(&v);
        let w = Rc::downgrade(&v);
        export.connect_clicked(move |_| {
            if let Some(v) = w.upgrade() {
                v.export();
            }
        });
        v.refresh();
        v
    }

    fn shown_marks(&self) -> Vec<Bookmark> {
        let f = self.filter.borrow().clone();
        let mut marks = self.ctx.config.borrow().bookmarks.clone();
        if let Some(f) = f {
            marks.retain(|b| b.tags.contains(&f));
        }
        // Bible order
        let sys = bible_core::v11n::kjv();
        marks.sort_by_key(|b| {
            parse_osis(&b.osis)
                .map(|r| (sys.book_index(&r.book).unwrap_or(999), r.chapter, r.verse))
                .unwrap_or((999, 0, 0))
        });
        marks
    }

    fn export(&self) {
        let marks = self.shown_marks();
        if marks.is_empty() {
            return;
        }
        let md = to_markdown(&self.ctx, &marks);
        let dir = crate::folder::exports(&self.ctx.config.borrow().notes_dir);
        let name = match self.filter.borrow().as_ref() {
            Some(t) => format!("{}.md", bible_import::write::file_name(&format!("Bookmarks #{t}"))),
            None => "Bookmarks.md".to_string(),
        };
        let path = dir.join(name);
        match bible_core::notes::write_text(&path, &md) {
            Ok(_) => {
                let ctx = self.ctx.clone();
                self.ctx.toast_action(
                    &format!("Saved {}", path.file_name().unwrap().to_string_lossy()),
                    "Open",
                    move || ctx.launch(&path),
                );
            }
            Err(e) => self.ctx.toast(&format!("Couldn’t export: {e}")),
        }
    }

    fn render(&self) {
        while let Some(c) = self.filters.first_child() {
            self.filters.remove(&c);
        }
        while let Some(c) = self.list.first_child() {
            self.list.remove(&c);
        }
        let all = self.ctx.config.borrow().bookmarks.clone();
        self.stack
            .set_visible_child_name(if all.is_empty() { "empty" } else { "list" });
        let _ = &self.empty;
        let mut tags: Vec<String> = all.iter().flat_map(|b| b.tags.clone()).collect();
        tags.sort();
        tags.dedup();
        let current = self.filter.borrow().clone();
        if current.as_ref().is_some_and(|c| !tags.contains(c)) {
            *self.filter.borrow_mut() = None;
        }
        let current = self.filter.borrow().clone();
        self.filters.set_visible(!tags.is_empty());
        for t in std::iter::once(None).chain(tags.iter().map(|t| Some(t.clone()))) {
            let b = gtk::ToggleButton::with_label(
                &t.as_ref()
                    .map(|t| format!("#{t}"))
                    .unwrap_or_else(|| format!("All {}", all.len())),
            );
            b.add_css_class("pill");
            b.add_css_class("tag-chip");
            b.set_active(t == current);
            let w = self.me.borrow().clone();
            b.connect_clicked(move |_| {
                if let Some(v) = w.upgrade() {
                    *v.filter.borrow_mut() = t.clone();
                    let vw = Rc::downgrade(&v);
                    glib::idle_add_local_once(move || {
                        if let Some(v) = vw.upgrade() {
                            v.render();
                        }
                    });
                }
            });
            self.filters.insert(&b, -1);
        }
        for bm in self.shown_marks() {
            let Some(r) = parse_osis(&bm.osis) else {
                continue;
            };
            let text = verse_text(&self.ctx, &bm.osis);
            let row = adw::ActionRow::builder()
                .title(glib::markup_escape_text(&r.to_string()).as_str())
                .subtitle(glib::markup_escape_text(&text).as_str())
                .subtitle_lines(3)
                .activatable(true)
                .build();
            let ctx = self.ctx.clone();
            let rr = r.clone();
            row.connect_activated(move |_| ctx.open_ref(&rr));
            let tags = gtk::Entry::new();
            tags.set_placeholder_text(Some(crate::i18n::t("Add tags").as_str()));
            tags.set_text(
                &bm.tags
                    .iter()
                    .map(|t| format!("#{t}"))
                    .collect::<Vec<_>>()
                    .join(" "),
            );
            tags.set_valign(gtk::Align::Center);
            tags.set_width_chars(16);
            tags.set_tooltip_text(Some(crate::i18n::t("Tags, separated by spaces, then Enter").as_str()));
            let ctx = self.ctx.clone();
            let osis = bm.osis.clone();
            let w = self.me.borrow().clone();
            let save = move |e: &gtk::Entry| {
                let t = parse_tags(&e.text());
                {
                    let mut c = ctx.config.borrow_mut();
                    if let Some(b) = c.bookmarks.iter_mut().find(|b| b.osis == osis) {
                        if b.tags == t {
                            return;
                        }
                        b.tags = t;
                    }
                }
                ctx.save_config();
                if let Some(v) = w.upgrade() {
                    let vw = Rc::downgrade(&v);
                    glib::idle_add_local_once(move || {
                        if let Some(v) = vw.upgrade() {
                            v.render();
                        }
                    });
                }
            };
            let s2 = save.clone();
            tags.connect_activate(move |e| s2(e));
            let fc = gtk::EventControllerFocus::new();
            let te = tags.clone();
            fc.connect_leave(move |_| save(&te));
            tags.add_controller(fc);
            row.add_suffix(&tags);
            let rm = gtk::Button::from_icon_name("user-trash-symbolic");
            rm.add_css_class("flat");
            rm.set_valign(gtk::Align::Center);
            rm.set_tooltip_text(Some(crate::i18n::t("Remove bookmark").as_str()));
            let ctx = self.ctx.clone();
            let osis = bm.osis.clone();
            let w = self.me.borrow().clone();
            rm.connect_clicked(move |_| {
                // (as it was, where it was, tags and all)
                let was = ctx.config.borrow().bookmarks.iter().enumerate().find(|(_, b)| b.osis == osis).map(|(i, b)| (i, b.clone()));
                ctx.config.borrow_mut().bookmarks.retain(|b| b.osis != osis);
                ctx.save_config();
                if let Some(v) = w.upgrade() {
                    v.render();
                }
                let (Some((i, was)), c, w) = (was, ctx.clone(), w.clone()) else { return };
                ctx.toast_action(&crate::i18n::t("Bookmark removed"), &crate::i18n::t("Undo"), move || {
                    {
                        let mut g = c.config.borrow_mut();
                        if !g.is_bookmarked(&was.osis) {
                            let i = i.min(g.bookmarks.len());
                            g.bookmarks.insert(i, was.clone());
                        }
                    }
                    c.save_config();
                    c.refresh_one("bible");
                    if let Some(v) = w.upgrade() {
                        v.render();
                    }
                });
                ctx.refresh_one("bible");
            });
            row.add_suffix(&rm);
            self.list.append(&row);
        }
    }
}

impl Section for BookmarksView {
    fn id(&self) -> &'static str {
        "bookmarks"
    }
    fn title(&self) -> &'static str { crate::i18n::ts("Bookmarks") }
    fn icon(&self) -> &'static str {
        "user-bookmarks-symbolic"
    }
    fn widget(&self) -> gtk::Widget {
        self.root.clone().upcast()
    }
    fn shown(&self) {
        self.render();
    }
    fn refresh(&self) {
        self.render();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{button, gtk_test};

    #[test]
    fn tags() {
        assert_eq!(
            parse_tags("#Faith, love  #hope"),
            vec!["faith", "love", "hope"]
        );
    }

    fn mark(osis: &str, tags: &[&str]) -> Bookmark {
        Bookmark { osis: osis.into(), tags: tags.iter().map(|t| t.to_string()).collect(), added: "2026-11-30".into() }
    }

    #[test]
    fn tags_drop_hashes_blanks_and_repeats() {
        assert_eq!(parse_tags(""), Vec::<String>::new());
        assert_eq!(parse_tags("#a #a, ,b"), vec!["a", "b"]);
    }

    #[test]
    fn bookmarks_list_in_bible_order_and_filter_by_tag() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx_with_books();
            ctx.config.borrow_mut().bookmarks = vec![mark("John.3.16", &["love"]), mark("Gen.1.1", &["creation"]), mark("Rom.8.28", &["hope", "love"])];
            let v = BookmarksView::new(&ctx);
            v.refresh();
            let order: Vec<String> = v.shown_marks().into_iter().map(|b| b.osis).collect();
            assert_eq!(order, ["Gen.1.1", "John.3.16", "Rom.8.28"]);
            *v.filter.borrow_mut() = Some("love".into());
            assert_eq!(v.shown_marks().len(), 2);
            v.render();
            assert_ne!(v.stack.visible_child().as_ref(), Some(v.empty.upcast_ref::<gtk::Widget>()), "the list shows, not the empty page");
            assert!(v.list.first_child().is_some());
            let md = to_markdown(&ctx, &v.shown_marks());
            assert!(md.contains("love"), "{md}");
            assert!(md.contains("John 3:16") || md.contains("John.3.16"), "{md}");
            ctx.config.borrow_mut().bookmarks.clear();
        });
    }

    #[test]
    fn with_no_bookmarks_the_page_says_how_to_add_one() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx_with_books();
            ctx.config.borrow_mut().bookmarks.clear();
            let v = BookmarksView::new(&ctx);
            v.refresh();
            assert!(v.shown_marks().is_empty());
            assert_eq!(v.stack.visible_child().as_ref(), Some(v.empty.upcast_ref::<gtk::Widget>()));
        });
    }


    #[test]
    fn the_bookmarks_shown_are_exported_as_markdown() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx_with_books();
            let dir = std::env::temp_dir().join(format!("bible-bookmarks-export-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            ctx.config.borrow_mut().notes_dir = dir.clone();
            ctx.config.borrow_mut().bookmarks = vec![mark("John.3.16", &["love"]), mark("Gen.1.1", &[])];
            let v = BookmarksView::new(&ctx);
            v.refresh();
            v.export();
            let all = std::fs::read_to_string(dir.join("Exports/Bookmarks.md")).unwrap();
            assert!(all.contains("Untagged") && all.contains("love"), "{all}");
            *v.filter.borrow_mut() = Some("love".into());
            v.export();
            assert!(dir.join("Exports/Bookmarks #love.md").exists());
            // nothing shown: nothing written
            *v.filter.borrow_mut() = Some("nobody".into());
            v.export();
            assert!(!dir.join("Exports/Bookmarks #nobody.md").exists());
            assert!(to_markdown(&ctx, &[]).starts_with("# Bookmarks"));
            assert_eq!(verse_text(&ctx, "not a verse"), "");
            let _ = std::fs::remove_dir_all(&dir);
            ctx.config.borrow_mut().bookmarks.clear();
        });
    }

    /// Seen on the board of every screen: the bin took a bookmark and its tags
    /// at once, with no way back.
    #[test]
    fn a_bookmark_removed_comes_back_with_its_tags() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let _ = ctx.toasts.set(adw::ToastOverlay::new());
            let all = vec![
                Bookmark { osis: "Ps.23.1".into(), tags: vec!["love".into()], added: "2026-06-01".into() },
                Bookmark { osis: "John.3.16".into(), tags: vec![], added: "2026-06-02".into() },
            ];
            ctx.config.borrow_mut().bookmarks = all.clone();
            let v = BookmarksView::new(&ctx);
            v.render();
            button(v.root.upcast_ref(), "Remove bookmark").unwrap().emit_clicked();
            assert_eq!(ctx.config.borrow().bookmarks.len(), 1);
            let undo = button(ctx.toasts.get().unwrap().upcast_ref(), "Undo").expect("Undo is offered");
            undo.emit_clicked();
            assert_eq!(ctx.config.borrow().bookmarks, all, "where it was, with its tags");
        });
    }
}
