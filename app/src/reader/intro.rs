//! A book's introduction: its date and setting, the Wikipedia article and
//! the map of the places it names.

use super::*;
use crate::i18n::t;
use crate::sections::folding;
use crate::wiki::From;

/// What's under a folding heading.
fn part(name: &str) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 6);
    b.set_widget_name(name);
    b.set_margin_start(6);
    b.set_margin_bottom(12);
    b
}

impl Reader {
    /// Chapter 0: the book's introduction from the installed Bible and commentaries.
    pub(super) fn render_intro(&self, m: &Arc<Module>, book: &str) {
        let sys = m.versification();
        let Some(b) = sys.book(book) else { return };
        self.passage_btn.set_label(&format!("{} · Intro", bible_core::Ref::new(&b.osis, 1, 0).book_name()));
        self.verse_btn.set_visible(!self.narrow.get());
        self.verse_btn.set_label(crate::i18n::t("Intro").as_str());
        self.player.tip.set_reveal_child(false);
        let dark = self.dark();
        let add = |w: &gtk::Widget| {
            let r = gtk::ListBoxRow::new();
            r.set_activatable(false);
            r.set_focusable(false);
            r.set_child(Some(w));
            self.list.append(&r);
        };
        let h = gtk::Label::new(Some(&crate::i18n::t("Introduction to {}").replace("{}", &bible_core::Ref::new(&b.osis, 1, 0).book_name())));
        h.add_css_class("chapter-heading");
        h.set_xalign(0.0);
        h.set_wrap(true);
        add(h.upcast_ref());
        let idx = sys.book_index(book).unwrap_or(0);
        let testament = if v11n::is_apocrypha(book) { crate::i18n::ts("Apocrypha") } else if idx < sys.ot_books { crate::i18n::ts("Old Testament") } else { crate::i18n::ts("New Testament") };
        let verses: u32 = b.verses.iter().map(|v| *v as u32).sum();
        let facts = gtk::Label::new(Some(&format!(
            "{testament} · {} chapters · {verses} verses",
            b.chapters()
        )));
        facts.add_css_class("dim-label");
        facts.set_xalign(0.0);
        add(facts.upcast_ref());
        let mut found = 0;
        // built-in overview, so every book has an introduction offline
        if let Some(intro) = bible_core::intros::intro(book) {
            let heading = |t: &str| -> gtk::Label {
                let l = gtk::Label::new(Some(t));
                l.add_css_class("caption-heading");
                l.add_css_class("dim-label");
                l.set_xalign(0.0);
                l.set_margin_top(10);
                l
            };
            let para = |t: &str| -> gtk::Label {
                let l = gtk::Label::new(Some(t));
                l.set_wrap(true);
                l.set_xalign(0.0);
                l.set_selectable(true);
                l.add_css_class("commentary");
                l
            };
            // what the app has of its own
            let own = part("book-app");
            own.append(&heading(&t("Traditional view")));
            own.append(&para(&intro.traditional));
            if let Some((s, e)) = bible_core::timeline::timeline()
                .when(book, 1)
                .or_else(|| bible_core::timeline::timeline().when(book, 12))
            {
                let era = bible_core::timeline::timeline()
                    .era_at(s)
                    .map(|x| format!(" · {}", t(&x.title)))
                    .unwrap_or_default();
                own.append(&heading(&t("On the timeline")));
                own.append(&para(&format!("{}{era}", crate::i18n::years(&bible_core::timeline::span(s, e, true)))));
            }
            // where the book happens
            if !bible_core::places::places().in_book(book).is_empty() {
                own.append(&heading(&t("Places in this book")));
                let map = crate::map::MapView::new(&self.ctx);
                map.set_book(book);
                // inside the page's own scrolling, the map needs a fixed height
                map.root.set_size_request(-1, 440);
                own.append(&map.root);
                *self.intro_map.borrow_mut() = Some(map);
            }
            add(folding(&self.ctx, "book-app", "bibleapp-book-symbolic", &t("In the app"), "", &own, false).upcast_ref());
            for (from, id, title, year, article) in [
                (From::Wikipedia, "book-wikipedia", "Wikipedia", "", &intro.article),
                (From::Britannica, "book-britannica", "Encyclopædia Britannica", "1911", &intro.britannica),
            ] {
                if !article.is_empty() {
                    let inside = self.encyclopedia(book, from, article, intro);
                    inside.set_widget_name(id);
                    add(folding(&self.ctx, id, "bibleapp-book-symbolic", title, year, &inside, false).upcast_ref());
                }
            }
            found += 1;
        }
        let mut section = |title: String, spans: Vec<bible_sword::Span>| {
            let body = gtk::Label::new(None);
            body.set_markup(&long_markup(&spans, dark));
            body.set_wrap(true);
            body.set_xalign(0.0);
            body.set_selectable(true);
            body.add_css_class("commentary");
            let ctx = self.ctx.clone();
            body.connect_activate_link(move |l, uri| {
                if let Some(rf) = Ref::from_uri(uri) {
                    crate::peek::at(&ctx, l, &rf);
                }
                glib::Propagation::Stop
            });
            let inside = part("book-yours");
            inside.append(&body);
            add(folding(&self.ctx, "book-yours", "bibleapp-book-symbolic", &title, "", &inside, false).upcast_ref());
            found += 1;
        };
        let has_text = |sp: &Vec<bible_sword::Span>| sp.iter().any(|x| !x.text.trim().is_empty());
        if let Some(sp) = m
            .raw_entry(book, 0, 0)
            .map(|r| m.render(&r))
            .filter(|sp| has_text(sp))
        {
            section(m.description(), sp);
        }
        for c in self
            .ctx
            .lib()
            .of_kind(Kind::Commentary)
            .into_iter()
            .filter(|c| c.is_readable())
        {
            // book introductions live at the book heading, the chapter-1 heading, or
            // (as in Matthew Henry) at the start of the 1:1 entry before "Chapter 1"
            let direct = [(0u16, 0u16), (1, 0)].iter().find_map(|(ch, v)| {
                c.raw_entry(book, *ch, *v)
                    .map(|r| c.render(&r))
                    .filter(|sp| has_text(sp))
            });
            let sp = direct.or_else(|| {
                let all = c.raw_entry(book, 1, 1).map(|r| c.render(&r))?;
                let cut = all
                    .iter()
                    .position(|x| x.title && x.text.trim().to_lowercase().starts_with("chapter"))
                    .unwrap_or(0);
                let intro: Vec<bible_sword::Span> = all.into_iter().take(cut).collect();
                Some(intro).filter(|sp| has_text(sp))
            });
            if let Some(sp) = sp {
                section(c.description(), sp);
            }
        }
        if found == 0 {
            let l = gtk::Label::new(Some(crate::i18n::t("None of your installed books has an introduction to this book yet. Many commentaries do (Matthew Henry, for example) — get them from Downloads.").as_str()));
            l.set_wrap(true);
            l.set_xalign(0.0);
            l.set_margin_top(18);
            l.add_css_class("dim-label");
            add(l.upcast_ref());
        }
        {
            let mut st = self.state.borrow_mut();
            st.verses = vec![];
            st.sel = 0;
            st.notes = ChapterNotes::default();
        }
        self.update_panel();
    }

    /// A book's article in one encyclopedia: read here, or the way to get it,
    /// or every book's at once.
    fn encyclopedia(&self, book: &str, from: From, article: &str, intro: &bible_core::intros::Intro) -> gtk::Box {
        let key = crate::wiki::book_key(book, from);
        let wikipedia = from == From::Wikipedia;
        let all = part("");
        let (b, a) = (book.to_string(), article.to_string());
        let want = crate::article::Want {
            title: String::new(),
            key,
            name: article.to_string(),
            short: wikipedia.then(|| (intro.text.clone(), format!("<a href=\"{}\">{}</a>", glib::markup_escape_text(&intro.url()), glib::markup_escape_text(&intro.credit())))),
            say: t(if wikipedia { "Get the full article with its pictures and maps. It downloads once and then reads offline." } else { "What the encyclopedia of 1911 says of this book. It downloads once and then reads offline." }),
            label: t("Get this article"),
            none: t("There’s no article on this book."),
            get: Arc::new(move || crate::wiki::fetch_book(&b, from, &a).map(|_| true)),
            others: None,
        };
        let here = gtk::Box::new(gtk::Orientation::Vertical, 6);
        crate::article::kept_or_offered(&self.ctx, &Rc::new(want), &here);
        all.append(&here);
        // every book of this Bible that has an article and isn't kept yet
        let books: Vec<String> = self.ctx.bible().map(|m| m.versification().books.iter().map(|b| b.osis.clone()).collect()).unwrap_or_else(|| bible_core::plans::books().iter().map(|b| b.to_string()).collect());
        let left: Vec<(String, String)> = books
            .iter()
            .filter_map(|b| bible_core::intros::intro(b).map(|i| (b.clone(), if wikipedia { i.article.clone() } else { i.britannica.clone() })))
            .filter(|(b, a)| !a.is_empty() && crate::wiki::load(&crate::wiki::book_key(b, from)).is_none())
            .collect();
        if left.is_empty() {
            return all;
        }
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        let get = gtk::Button::builder().label(format!("{} ({})", t("Get all books"), left.len())).css_classes(["flat"]).halign(gtk::Align::Start).build();
        get.set_widget_name("get-all-books");
        let what = crate::article::articles_of(from);
        row.append(&crate::jobs::strip(&format!("all:{what}"), Some(&get)));
        row.append(&get);
        let c = self.ctx.clone();
        get.connect_clicked(move |_| crate::jobs::begin(&c, &what, crate::article::ICON, &t("all downloaded"), left.iter().map(|(b, a)| crate::article::book_article(b, from, a, None)).collect()));
        all.append(&row);
        all
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_book_opens_at_its_introduction() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx_with_books();
            if ctx.bible().is_none() {
                return;
            }
            let r = Reader::new(&ctx);
            for (book, name, part) in [("Rom", "Romans", "New Testament"), ("Gen", "Genesis", "Old Testament")] {
                r.open(&Ref { book: book.into(), chapter: 0, verse: 0, verse_end: 0 });
                assert!(r.passage_btn.label().is_some_and(|l| l.contains("Intro")));
                assert!(crate::testutil::has_text(r.list.upcast_ref(), &format!("Introduction to {name}")));
                assert!(crate::testutil::has_text(r.list.upcast_ref(), part), "{name}: {part}");
            }
            // and on to chapter 1 again
            r.open(&Ref { book: "Rom".into(), chapter: 1, verse: 1, verse_end: 0 });
            assert!(!crate::testutil::has_text(r.list.upcast_ref(), "Introduction to Romans"));
        });
    }

    /// The owner: Britannica too, and "what's in the app, what's in
    /// Wikipedia, what's in Britannica", each folding.
    #[test]
    fn a_book_s_page_is_in_parts_that_fold() {
        crate::testutil::gtk_test(|| {
            use crate::testutil::{descendants, find_named, has_text};
            let ctx = crate::testutil::ctx_with_books();
            if ctx.bible().is_none() {
                return;
            }
            ctx.config.borrow_mut().folds.clear();
            for from in [From::Wikipedia, From::Britannica] {
                crate::wiki::remove(&crate::wiki::book_key("Num", from));
            }
            let r = Reader::new(&ctx);
            let win = crate::testutil::in_window(&r.root);
            r.open(&Ref { book: "Num".into(), chapter: 0, verse: 0, verse_end: 0 });
            let page = r.list.clone().upcast::<gtk::Widget>();
            let named = |n: &str| find_named(&page, n).unwrap_or_else(|| panic!("no {n}"));
            assert!(has_text(&named("book-app"), "Traditional view") && has_text(&named("book-app"), "Places in this book"));
            assert!(has_text(&named("book-wikipedia"), "Wikipedia article “Book of Numbers”"));
            // each is got on its own
            for id in ["book-wikipedia", "book-britannica"] {
                assert!(find_named(&named(id), "author-get").is_some() && find_named(&named(id), "get-all-books").is_some(), "{id}");
            }
            // folded, it stays so on the next book
            named("fold-book-wikipedia").downcast::<gtk::Button>().unwrap().emit_clicked();
            r.open(&Ref { book: "Ruth".into(), chapter: 0, verse: 0, verse_end: 0 });
            let shown = |id: &str| find_named(&page, id).unwrap().is_mapped();
            crate::testutil::pump();
            let heads = descendants(&page).into_iter().filter(|w| w.widget_name().starts_with("fold-book-")).count();
            assert!(!shown("book-wikipedia") && shown("book-britannica"), "one folded, the other open");
            assert!(heads >= 3);
            // a book it has nothing on has no empty part
            ctx.config.borrow_mut().folds.clear();
            win.close();
        });
    }

    #[test]
    fn a_caption_links_only_to_wikimedia() {
        assert!(crate::article::from_wikimedia("https://commons.wikimedia.org/wiki/File:X.jpg"));
        for u in ["http://commons.wikimedia.org/x", "https://wikimedia.org.evil.example/x", "https://evilwikimedia.org/", "https://a@evil.example/wikimedia.org", "file:///etc/passwd", "javascript:x"] {
            assert!(!crate::article::from_wikimedia(u), "{u}");
        }
    }
}
