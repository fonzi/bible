//! What a note is on, wherever notes are shown: its name ("John 3:14–18",
//! "John 3, whole chapter"), the plus that begins one, its card with a ⋮ menu,
//! and looking for words in all of them.

use crate::ctx::Ctx;
use crate::i18n::t;
use bible_core::notes::{self, About, NotesStore};
use bible_core::Ref;
use gtk::prelude::*;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// A note in the notes folder: the passage, what it's on there, and which of
/// those on the same it is (from 0).
#[derive(Debug, Clone, PartialEq)]
pub struct At {
    pub book: String,
    pub chapter: u16,
    pub about: About,
    pub nth: usize,
}

impl At {
    pub fn new(book: &str, chapter: u16, about: About, nth: usize) -> At {
        At { book: book.into(), chapter, about, nth }
    }

    /// The chapter whose file it's in: 0 for the book's own.
    pub fn file(&self) -> u16 {
        if self.about == About::Book { 0 } else { self.chapter }
    }

    pub fn name(&self) -> String {
        name(&self.book, self.chapter, self.about)
    }

    /// The passage to open for it.
    pub fn passage(&self) -> Ref {
        match self.about {
            About::Verses(v, _) => Ref::new(&self.book, self.chapter, v),
            _ => Ref::new(&self.book, self.chapter.max(1), 0),
        }
    }
}

/// What the reader is asked to open: a note there is, or a new one.
#[derive(Debug, Clone, PartialEq)]
pub struct Ask {
    pub at: At,
    pub new: bool,
    /// with the from and to open
    pub range: bool,
}

/// "John 3:16", "John 3:14–18", "John 3, whole chapter", "John, whole book".
pub fn name(book: &str, chapter: u16, about: About) -> String {
    match about {
        About::Verses(a, b) => crate::sections::verse_range(book, chapter, a, b),
        About::Chapter => t("{}, whole chapter").replace("{}", &Ref::new(book, chapter, 0).to_string()),
        About::Book => t("{}, whole book").replace("{}", &Ref::new(book, 1, 0).book_name()),
    }
}

/// The chapter a file holds the notes of, "Bible/43 John/John 03.md" (chapter 0
/// for a whole book's, "John.md"), and not a file of your own called
/// "Romans 8.md" somewhere else.
pub fn chapter_of(store: &NotesStore, p: &Path) -> Option<Ref> {
    let stem = p.file_stem()?.to_string_lossy().to_string();
    let of = |name: &str, ch: u16| {
        let osis = bible_core::refs::canonical_book(name)?;
        bible_core::v11n::system("KJVA").book(&osis)?;
        (store.chapter_path(&osis, ch) == *p).then(|| Ref::new(&osis, ch, 0))
    };
    let chapter = stem.rsplit_once(' ').and_then(|(name, ch)| of(name, ch.parse().ok().filter(|c| *c > 0)?));
    chapter.or_else(|| of(&stem, 0))
}

/// Where a plus stands: what "this verse" and "this study" are there.
#[derive(Debug, Clone, Default)]
pub struct Place {
    pub book: String,
    pub chapter: u16,
    pub verse: u16,
    /// its name, if one is open
    pub study: Option<String>,
}

/// The plus beside Notes: a new note on this verse, more, the chapter, the
/// book or the study.
pub fn plus(ctx: &Rc<Ctx>, place: impl Fn() -> Option<Place> + 'static) -> gtk::MenuButton {
    let col = gtk::Box::new(gtk::Orientation::Vertical, 2);
    let pop = gtk::Popover::builder().child(&col).build();
    let b = gtk::MenuButton::builder().icon_name("list-add-symbolic").popover(&pop).valign(gtk::Align::Center).css_classes(["note-plus"]).build();
    b.set_widget_name("note-plus");
    b.set_tooltip_text(Some(&t("New note")));
    b.update_property(&[gtk::accessible::Property::Label(&t("New note"))]);
    let c = ctx.clone();
    pop.connect_show(move |pop| {
        while let Some(w) = col.first_child() {
            col.remove(&w);
        }
        let Some(p) = place() else { return };
        col.append(&gtk::Label::builder().label(t("A new note on")).xalign(0.0).css_classes(["caption-heading", "dim-label"]).margin_start(10).margin_top(4).margin_bottom(4).build());
        let way = |id: &str, title: String, sub: String, f: Box<dyn Fn()>| {
            let words = gtk::Box::new(gtk::Orientation::Vertical, 1);
            words.append(&gtk::Label::builder().label(title).xalign(0.0).css_classes(["heading"]).build());
            words.append(&gtk::Label::builder().label(sub).xalign(0.0).css_classes(["caption", "dim-label"]).build());
            let b = gtk::Button::builder().child(&words).css_classes(["flat", "note-way"]).build();
            b.set_widget_name(id);
            let pop = pop.downgrade();
            b.connect_clicked(move |_| {
                if let Some(p) = pop.upgrade() {
                    p.popdown();
                }
                f();
            });
            col.append(&b);
        };
        let ask = |about: About, range: bool| {
            let (c, at) = (c.clone(), At::new(&p.book, p.chapter, about, 0));
            Box::new(move || c.ask_note(&Ask { at: at.clone(), new: true, range })) as Box<dyn Fn()>
        };
        if p.chapter > 0 {
            if p.verse > 0 {
                way("new-on-verse", t("This verse"), Ref::new(&p.book, p.chapter, p.verse).to_string(), ask(About::verse(p.verse), false));
            }
            let from = p.verse.max(1);
            let last = last_verse(&p.book, p.chapter);
            let some = if from < last { About::Verses(from, from + 1) } else { About::Verses(last.max(2) - 1, last.max(2)) };
            way("new-on-verses", t("More verses…"), t("Pick from and to, or drag the line beside the text"), ask(some, true));
            way("new-on-chapter", t("The whole chapter"), Ref::new(&p.book, p.chapter, 0).to_string(), ask(About::Chapter, false));
        }
        way("new-on-book", t("The whole book"), Ref::new(&p.book, 1, 0).book_name(), ask(About::Book, false));
        if let Some(s) = p.study.clone() {
            let line = gtk::Separator::new(gtk::Orientation::Horizontal);
            line.set_margin_top(4);
            line.set_margin_bottom(4);
            col.append(&line);
            let (c, n) = (c.clone(), s.clone());
            way("new-on-study", t("This study"), s, Box::new(move || c.study_note(&n, true)));
        }
    });
    b
}

/// The last verse of a chapter.
pub fn last_verse(book: &str, chapter: u16) -> u16 {
    bible_core::v11n::kjv().book(book).map_or(1, |b| b.verse_count(chapter)).max(1)
}

/// ⋮ with plain choices: what each says, its name in the code, what it does.
pub fn more(says: &str, items: Vec<(String, &'static str, Box<dyn Fn()>)>) -> gtk::MenuButton {
    let col = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let pop = gtk::Popover::builder().child(&col).build();
    for (words, id, f) in items {
        let b = gtk::Button::builder().label(words).css_classes(["flat"]).build();
        b.child().and_downcast::<gtk::Label>().inspect(|l| l.set_xalign(0.0));
        b.set_widget_name(id);
        let p = pop.downgrade();
        b.connect_clicked(move |_| {
            if let Some(p) = p.upgrade() {
                p.popdown();
            }
            f();
        });
        col.append(&b);
    }
    let b = gtk::MenuButton::builder().icon_name("view-more-symbolic").popover(&pop).valign(gtk::Align::Center).css_classes(["flat"]).build();
    b.set_widget_name("note-more");
    b.set_tooltip_text(Some(says));
    b.update_property(&[gtk::accessible::Property::Label(says)]);
    b
}

/// What a note is on, as a button that changes it: "John 3:16 ▾".
pub fn pill(words: &str) -> (gtk::Button, gtk::Label) {
    let l = gtk::Label::builder().label(words).ellipsize(gtk::pango::EllipsizeMode::End).build();
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    row.append(&l);
    row.append(&gtk::Image::from_icon_name("pan-down-symbolic"));
    let b = gtk::Button::builder().child(&row).halign(gtk::Align::Start).valign(gtk::Align::Center).css_classes(["note-pill"]).build();
    b.set_widget_name("note-about");
    (b, l)
}

/// A note's words to read, its verses to open.
pub fn words(ctx: &Rc<Ctx>, note: &str) -> gtk::Label {
    let l = gtk::Label::builder().use_markup(true).label(crate::note_format::markup(note.trim())).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).xalign(0.0).selectable(true).css_classes(["note-read"]).build();
    let c = ctx.clone();
    l.connect_activate_link(move |l, uri| match Ref::from_uri(uri) {
        Some(r) => {
            crate::peek::at(&c, l, &r);
            gtk::glib::Propagation::Stop
        }
        None => gtk::glib::Propagation::Proceed,
    });
    l
}

/// A note with the words looked for in it.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub file: PathBuf,
    /// for one on the text
    pub at: Option<At>,
    pub title: String,
    /// its words on one line, from a little before the ones found
    pub words: String,
}

/// Every note with all of these words in it (or this phrase, in quotes), in
/// the Bible's order, then the files of your own.
pub fn find(store: &NotesStore, q: &str) -> Vec<Hit> {
    let q = q.trim().to_lowercase().replace('’', "'");
    let phrase = q.trim_matches(['"', '“', '”']);
    let want: Vec<&str> = if phrase.len() < q.len() { vec![phrase] } else { q.split_whitespace().collect() };
    if want.iter().all(|w| w.is_empty()) {
        return vec![];
    }
    let about = |title: &str, text: &str| -> Option<String> {
        let plain = crate::note_format::plain_words(text);
        let low = plain.to_lowercase().replace('’', "'");
        let all = format!("{} {low}", title.to_lowercase().replace('’', "'"));
        want.iter().all(|w| all.contains(w)).then(|| {
            // (counted in letters: some take more room in small letters)
            let at = want.iter().filter_map(|w| low.find(w)).min().map_or(0, |i| low[..i].chars().count());
            let from = at.saturating_sub(40);
            let start = if from == 0 { 0 } else { plain.chars().enumerate().skip(from).find(|(_, c)| c.is_whitespace()).map_or(from, |(i, _)| i + 1) };
            let some: String = plain.chars().skip(start).take(160).collect();
            format!("{}{some}{}", if start > 0 { "…" } else { "" }, if plain.chars().count() > start + 160 { "…" } else { "" })
        })
    };
    let aside = crate::folder::sync(&store.root);
    let copies: Vec<PathBuf> = crate::sync::copies(&store.root).into_iter().map(|c| c.1).collect();
    let (mut on_text, mut own) = (vec![], vec![]);
    for p in store.all_files().into_iter().filter(|p| !p.starts_with(&aside) && !copies.contains(p)) {
        let Ok(Some(text)) = notes::read_text(&p) else { continue };
        match chapter_of(store, &p) {
            Some(r) => {
                let Ok(n) = notes::read_chapter(&p, r.chapter) else { continue };
                let mut nth = std::collections::HashMap::new();
                for x in n.all() {
                    let i = nth.entry(x.about).or_insert(0);
                    let at = At::new(&r.book, r.chapter, x.about, *i);
                    *i += 1;
                    let title = at.name();
                    if let Some(words) = about(&title, &x.text) {
                        on_text.push(Hit { file: p.clone(), at: Some(at), title, words });
                    }
                }
                if let Some(words) = Some(&n.preamble).filter(|t| !t.trim().is_empty()).and_then(|t| about("", t)) {
                    on_text.push(Hit { file: p, at: None, title: r.to_string(), words });
                }
            }
            None => {
                let (title, body) = titled(&p, &text);
                if let Some(words) = about(&title, &body) {
                    own.push(Hit { file: p, at: None, title, words });
                }
            }
        }
    }
    // (the folders are numbered in the Bible's order)
    on_text.sort_by(|a, b| a.file.cmp(&b.file).then_with(|| a.at.as_ref().map(|x| (x.about, x.nth)).cmp(&b.at.as_ref().map(|x| (x.about, x.nth)))));
    on_text.extend(own);
    on_text
}

/// A file of your own: its "# " heading, or its name, and the rest of it.
pub fn titled(p: &Path, text: &str) -> (String, String) {
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let body = without_front(&text);
    let b = body.trim_start_matches('\n');
    match b.lines().next().and_then(|l| l.strip_prefix("# ")).map(str::trim).filter(|t| !t.is_empty()) {
        Some(title) => (title.to_string(), b.split_once('\n').map_or("", |x| x.1).trim().to_string()),
        None => (p.file_stem().unwrap_or_default().to_string_lossy().into_owned(), body.trim().to_string()),
    }
}

/// A free name beside a file: "John 03 (other version).md".
pub fn beside(p: &Path) -> PathBuf {
    let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    (1..)
        .map(|i| p.with_file_name(if i == 1 { format!("{stem} (other version).md") } else { format!("{stem} (other version {i}).md") }))
        .find(|x| !x.exists())
        .expect("a free name")
}

/// A file's text after its front matter.
pub fn without_front(text: &str) -> &str {
    let Some(rest) = text.strip_prefix("---\n") else { return text };
    let mut at = 0;
    for l in rest.split_inclusive('\n') {
        at += l.len();
        if l.trim_end() == "---" {
            return &rest[at..];
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(name: &str) -> NotesStore {
        let d = std::env::temp_dir().join(format!("bible-about-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        NotesStore::new(d)
    }

    #[test]
    fn every_kind_of_note_is_found_by_its_words() {
        let st = store("find");
        st.update("John", 3, |n| {
            n.add(About::Verses(14, 18), "The lifted **serpent**, and Num 21:8");
            n.add(About::verse(16), "gift");
            n.add(About::verse(16), "another gift of God’s");
            n.add(About::Chapter, "by night");
            n.preamble = "my own page on the serpent".into();
        })
        .unwrap();
        st.update("Num", 21, |n| { n.add(About::verse(8), "Look at the serpent, and live"); }).unwrap();
        st.update("John", 0, |n| { n.add(About::Book, "The Serpent and the Son"); }).unwrap();
        for (f, text) in [("Studies/Born/Title.md", "# Born again?\n\nThe serpent again\n"), ("Sync/Set aside/x.md", "serpent"), ("Bible/43 John/John 03 (1).md", "## 3:1\nserpent\n")] {
            let p = st.root.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        let of = |q: &str| find(&st, q).into_iter().map(|h| h.title).collect::<Vec<_>>();
        assert_eq!(of("serpent"), ["Numbers 21:8", "John 3", "John 3:14–18", "John, whole book", "Born again?"]);
        assert_eq!(of("serpent lifted"), ["John 3:14–18"]);
        assert_eq!(of("\"the serpent\""), ["Numbers 21:8", "John 3", "John, whole book", "Born again?"], "a phrase, whatever its marks");
        assert_eq!(of("god's gift"), ["John 3:16"]);
        assert_eq!(find(&st, "another")[0].at, Some(At::new("John", 3, About::verse(16), 1)), "which of the two");
        assert!(of("nowhere").is_empty() && of("  ").is_empty());
        std::fs::remove_dir_all(&st.root).unwrap();
    }

    #[test]
    fn a_file_is_a_chapter_s_or_a_book_s_only_where_the_app_puts_it() {
        let st = store("of");
        for (b, c) in [("John", 3), ("John", 0), ("Ps", 119), ("1Sam", 0), ("Song", 0), ("Song", 2)] {
            assert_eq!(chapter_of(&st, &st.chapter_path(b, c)), Some(Ref::new(b, c, 0)), "{b} {c}");
        }
        for own in ["Romans 8.md", "John.md", "Bible/43 John/Mark.md", "Bible/43 John/John 3.md"] {
            assert_eq!(chapter_of(&st, &st.root.join(own)), None, "{own}");
        }
    }
}
