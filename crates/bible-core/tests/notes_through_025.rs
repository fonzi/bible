//! People run this version on one computer and 0.25 on another, over the same
//! notes folder. What's written here goes through 0.25's own reader and writer
//! (v025/mod.rs, as it was released), and nothing of it is lost or moved.

mod v025;

use bible_core::notes::{self, About, ChapterNotes, RangeHighlight};
use std::path::PathBuf;

fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("bible-025-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn each_kind() -> ChapterNotes {
    let mut n = ChapterNotes { front: vec!["tags: [sermon]".into()], preamble: "# My John\n\nwritten at home".into(), ..Default::default() };
    n.highlights.insert(16, "promises".into());
    n.add_range(RangeHighlight { verse: 3, from: 2, to: 9, color: "christ".into(), text: "“Verily”, \"x\"".into() });
    n.add(About::verse(16), "The gift comes first. Compare Eph 2:8.");
    n.add(About::verse(16), "a second note, see Rom 5:8");
    n.add(About::verse(3), "from above");
    n.add(About::verse(16), "a third\n\n- with\n- a list");
    n.add(About::Verses(14, 18), "The lifted serpent, Num 21:8.\n\n## 3:16\na line like a heading\n## 3:1-2\n### Smaller\n---\nend");
    n.add(About::Verses(14, 18), "another on the same verses");
    n.add(About::Verses(1, 21), "the whole conversation");
    n.add(About::Chapter, "He comes by night here.");
    n.add(About::Chapter, "And again, in the chapter’s other note.");
    n
}

/// 0.25 opens the chapter and saves it, changed as `f` has it.
fn through_025(root: &std::path::Path, f: impl FnOnce(&mut v025::ChapterNotes)) {
    let old = v025::NotesStore::new(root);
    let mut n = old.try_load("John", 3).unwrap();
    f(&mut n);
    old.save("John", 3, &n).unwrap();
}

#[test]
fn every_kind_of_note_comes_back_from_025() {
    let d = folder("kinds");
    let new = notes::NotesStore::new(&d);
    let n = each_kind();
    let p = new.save("John", 3, &n).unwrap();
    let was = std::fs::read_to_string(&p).unwrap();
    assert_eq!(v025::NotesStore::new(&d).chapter_path("John", 3), p, "the same file");
    through_025(&d, |_| ());
    assert_eq!(std::fs::read_to_string(&p).unwrap(), was, "0.25 writes it letter for letter");
    assert_eq!(new.load("John", 3), n);
    // and back and forth, as two computers would
    for _ in 0..3 {
        through_025(&d, |_| ());
        new.save("John", 3, &new.load("John", 3)).unwrap();
    }
    assert_eq!(new.load("John", 3), n);
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn what_s_done_in_025_touches_no_other_note() {
    let d = folder("edits");
    let new = notes::NotesStore::new(&d);
    let n = each_kind();
    new.save("John", 3, &n).unwrap();
    through_025(&d, |o| {
        // what it shows for the verse is the verse's own note, nothing else's
        assert_eq!(o.notes[&16], "The gift comes first. Compare Eph 2:8.");
        assert_eq!(o.notes.keys().copied().collect::<Vec<_>>(), [3, 16]);
        o.notes.insert(16, "changed on the old one".into());
        o.notes.insert(1, "new there".into());
        o.notes.remove(&3);
        o.highlights.insert(5, "promises".into());
    });
    let mut want = n.clone();
    want.set(About::verse(16), 0, "changed on the old one");
    want.add(About::verse(1), "new there");
    want.take(About::verse(3), 0);
    want.highlights.insert(5, "promises".into());
    assert_eq!(new.load("John", 3), want);
    // the verse's first note taken away there: its second is the first here
    through_025(&d, |o| {
        o.notes.clear();
        o.highlights.clear();
        o.ranges.clear();
    });
    let now = new.load("John", 3);
    assert_eq!(now.of(About::verse(16)), ["a second note, see Rom 5:8", "a third\n\n- with\n- a list"]);
    assert_eq!((now.of(About::Chapter).len(), now.of(About::Verses(14, 18)).len(), now.of(About::Verses(1, 21)).len()), (2, 2, 1));
    assert_eq!(now.preamble, n.preamble);
    std::fs::remove_dir_all(d).unwrap();
}

/// The plain form, "## 3:14-18" after the verse before it, would have been
/// that verse's note in 0.25, and gone with it: why these come first.
#[test]
fn a_chapter_with_only_such_notes_isn_t_empty_to_025() {
    let d = folder("only");
    let new = notes::NotesStore::new(&d);
    let mut n = ChapterNotes::default();
    n.add(About::Verses(14, 18), "only this");
    let p = new.save("John", 3, &n).unwrap();
    through_025(&d, |o| assert!(!o.is_empty() && o.notes.is_empty()));
    assert!(p.exists());
    assert_eq!(new.load("John", 3), n);
    std::fs::remove_dir_all(d).unwrap();
}

/// Book and study notes are files of their own. 0.25 lists them with the rest
/// and opens them as text, and its chapters' files never have their names.
#[test]
fn a_book_s_file_is_no_chapter_s_in_025() {
    let d = folder("book");
    let (new, old) = (notes::NotesStore::new(&d), v025::NotesStore::new(&d));
    new.update("1Sam", 0, |n| {
        n.add(About::Book, "on the whole of it");
    })
    .unwrap();
    let p = new.chapter_path("1Sam", 0);
    assert_eq!(old.all_files(), [p.clone()]);
    assert!((1..=31).all(|c| old.chapter_path("1Sam", c) != p));
    std::fs::remove_dir_all(d).unwrap();
}

/// What 0.25 wrote reads here as it did there.
#[test]
fn files_from_025_read_the_same() {
    let d = folder("from");
    let (new, old) = (notes::NotesStore::new(&d), v025::NotesStore::new(&d));
    let mut o = v025::ChapterNotes { preamble: "# Mine\ntext".into(), front: vec!["aliases:".into(), "  - J3".into()], ..Default::default() };
    o.notes.insert(1, "by night, Jn 7:50".into());
    o.notes.insert(16, "one\n\n### two\n## Three".into());
    o.highlights.insert(16, "sin".into());
    let p = old.save("John", 3, &o).unwrap();
    let was = std::fs::read_to_string(&p).unwrap();
    let n = new.load("John", 3);
    assert_eq!((&n.notes, &n.highlights, &n.preamble, &n.front), (&o.notes, &o.highlights, &o.preamble, &o.front));
    assert!(n.more.is_empty());
    new.save("John", 3, &n).unwrap();
    assert_eq!(std::fs::read_to_string(&p).unwrap(), was);
    std::fs::remove_dir_all(d).unwrap();
}
