//! Putting what came over into the app's own files: verse notes into the
//! chapter Markdown files beside any notes already there, topic notes and
//! journal entries as Markdown files of their own. Bringing the same file
//! over twice adds nothing the second time.

use crate::{Found, Kind, TopicNote, VerseNote};
use bible_core::notes::{linkify, About, NotesStore};
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

/// What was written.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Written {
    /// notes added to verses
    pub verse_notes: usize,
    /// notes on whole chapters
    pub chapter_notes: usize,
    /// topic notes, journal entries and lists written as files of their own
    pub topic_notes: usize,
    /// already there, so not added again
    pub already: usize,
    pub files: Vec<PathBuf>,
    /// what couldn't be written, and why
    pub failed: Vec<String>,
}

/// A stable 64-bit hash (FNV-1a): the same on every computer and version.
pub fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

/// What was brought over before, so a note changed here since isn't added a
/// second time as it was: a line for each, in the notes folder.
struct Before {
    path: PathBuf,
    had: std::collections::HashSet<String>,
    new: Vec<String>,
}

impl Before {
    fn load(notes_dir: &Path) -> Before {
        let path = notes_dir.join(".brought-over");
        let had = std::fs::read_to_string(&path).unwrap_or_default().lines().map(str::to_string).collect();
        Before { path, had, new: vec![] }
    }

    fn key(place: &str, text: &str) -> String {
        format!("{:016x}", hash(&format!("{place}\n{}", text.trim())))
    }

    fn has(&self, key: &str) -> bool {
        self.had.contains(key)
    }

    fn add(&mut self, key: String) {
        if self.had.insert(key.clone()) {
            self.new.push(key);
        }
    }

    fn save(&self) {
        use std::io::Write;
        if self.new.is_empty() {
            return;
        }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&self.path) {
            let _ = writeln!(f, "{}", self.new.join("\n"));
        }
    }
}

/// Whether `text` holds `block` as whole paragraphs, not as part of one.
fn has_block(text: &str, block: &str) -> bool {
    let (text, block) = (text.trim(), block.trim());
    text.match_indices(block).any(|(i, _)| {
        let end = i + block.len();
        (i == 0 || text[..i].ends_with("\n\n")) && (end == text.len() || text[end..].starts_with("\n\n"))
    })
}

/// A line starting "## " would read as a verse heading: escape it.
fn safe(text: &str) -> String {
    text.lines().map(|l| if l.trim_start().starts_with("## ") || l.trim_start().starts_with("# ") { format!("\\{}", l.trim_start()) } else { l.to_string() }).collect::<Vec<_>>().join("\n")
}

/// Add verse notes to the chapter files under `store`.
pub fn verse_notes(store: &NotesStore, notes: &[VerseNote]) -> io::Result<Written> {
    let mut w = Written::default();
    let mut before = Before::load(&store.root);
    let mut by_chapter: BTreeMap<(String, u16), Vec<&VerseNote>> = BTreeMap::new();
    for n in notes {
        // (chapter 0: the whole book's own file)
        by_chapter.entry((n.book.clone(), n.chapter)).or_default().push(n);
    }
    for ((book, chapter), list) in by_chapter {
        let name = bible_core::v11n::kjv().book(&book).map(|b| b.name.as_str()).unwrap_or(&book);
        let what = if chapter == 0 { name.to_string() } else { format!("{name} {chapter}") };
        // up to 0.25 such a note went to the top of its first chapter
        let top = if chapter == 0 { store.load(&book, 1).preamble } else { String::new() };
        // a file that's there but can't be read is left alone, and said
        let mut cn = match store.try_load(&book, chapter) {
            Ok(n) => n,
            Err(e) => {
                w.failed.push(format!("{what}: {e}"));
                continue;
            }
        };
        let mut keys = vec![];
        let (mut on_verses, mut on_chapters) = (0, 0);
        for n in list {
            // compare without links, as the store keeps notes
            let plain = bible_core::notes::unlink(&safe(n.text.trim()));
            let about = match (n.chapter, n.verse) {
                (0, _) => About::Book,
                (_, 0) => About::Chapter,
                (_, v) => About::Verses(v, n.to_verse.max(v)),
            };
            // as it was brought over up to 0.25: a passage's on its first
            // verse, a chapter's and a book's over the verses
            let old = match about {
                About::Book => format!("*About the whole book:* {plain}"),
                About::Verses(a, b) if b > a => format!("*{}:{a}–{b}:* {plain}", n.chapter),
                _ => plain.clone(),
            };
            let old_key = Before::key(&format!("{book}.{}.{}", chapter.max(1), n.verse), &old);
            let old_slot = match about {
                About::Book => top.as_str(),
                About::Chapter => cn.preamble.as_str(),
                About::Verses(a, _) => cn.notes.get(&a).map_or("", String::as_str),
            };
            let key = match about {
                About::Verses(a, b) if a == b => old_key.clone(),
                _ => Before::key(&format!("{book}.{chapter}.{}-{}", n.verse, n.to_verse), &plain),
            };
            let there = cn.of(about).iter().any(|t| has_block(t, &plain)) || (before.has(&key) && !cn.of(about).is_empty());
            let was = has_block(old_slot, &old) || (before.has(&old_key) && !old_slot.trim().is_empty());
            if there || was {
                w.already += 1;
                keys.push(if there { key } else { old_key });
                continue;
            }
            match about {
                // one verse's go under each other, as they always have
                About::Verses(a, b) if a == b => {
                    let slot = cn.notes.entry(a).or_default();
                    if !slot.trim().is_empty() {
                        slot.push_str("\n\n");
                    }
                    slot.push_str(&plain);
                }
                _ => {
                    cn.add(about, &plain);
                }
            }
            keys.push(key);
            if n.verse == 0 {
                on_chapters += 1;
            } else {
                on_verses += 1;
            }
        }
        if on_verses + on_chapters > 0 {
            match store.save(&book, chapter, &cn) {
                Ok(p) => w.files.push(p),
                Err(e) => {
                    w.failed.push(format!("{what}: {e}"));
                    continue;
                }
            }
        }
        w.verse_notes += on_verses;
        w.chapter_notes += on_chapters;
        keys.into_iter().for_each(|k| before.add(k));
    }
    before.save();
    Ok(w)
}

/// A file name from a title: no slashes or characters Windows or Linux
/// forbid, not too long.
pub fn file_name(title: &str) -> String {
    let t: String = title.chars().map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() { '-' } else { c }).collect();
    let t = t.trim().trim_matches('.').trim();
    // a name can be 255 bytes, and " (2).json.tmp" may follow: a letter is
    // up to four bytes outside English
    let mut t: String = t.chars().take(100).collect();
    while t.len() > 200 {
        t.pop();
    }
    let t = t.trim_end();
    if t.is_empty() {
        "Untitled".into()
    } else {
        t.into()
    }
}

/// Write topic notes (or journal entries) as `<dir>/<title>.md`. A file of
/// the same name with other words in it is kept, and the new one gets " (2)".
pub fn topic_notes(dir: &Path, notes: &[TopicNote]) -> io::Result<Written> {
    let mut w = Written::default();
    std::fs::create_dir_all(dir)?;
    let place = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut before = Before::load(dir.parent().unwrap_or(dir));
    for n in notes {
        let content = format!("# {}\n\n{}\n", n.title.trim(), linkify(&safe(n.text.trim())));
        let base = file_name(&n.title);
        let key = Before::key(&place, &content);
        // brought over before, and still there, changed or not
        if before.has(&key) && dir.join(format!("{base}.md")).exists() {
            w.already += 1;
            continue;
        }
        let mut i = 1;
        loop {
            let p = dir.join(if i == 1 { format!("{base}.md") } else { format!("{base} ({i}).md") });
            match bible_core::notes::read_text(&p) {
                Ok(Some(existing)) if existing == content => {
                    w.already += 1;
                    before.add(key);
                    break;
                }
                // another's name, or a file that can't be read: the next
                Ok(Some(_)) => i += 1,
                Err(_) if p.exists() => i += 1,
                _ => {
                    match std::fs::write(&p, &content) {
                        Ok(()) => {
                            w.files.push(p);
                            w.topic_notes += 1;
                            before.add(key);
                        }
                        Err(e) => w.failed.push(format!("{}: {e}", n.title.trim())),
                    }
                    break;
                }
            }
        }
    }
    before.save();
    Ok(w)
}


/// Brings one file's own work over: verse notes into the chapter files under
/// `store`, the rest as Markdown files in the folder for its kind under
/// `notes_dir`. Bibles and books aren't brought over (yet), and a locked
/// file is never opened.
pub fn bring_over(f: &Found, store: &NotesStore, notes_dir: &Path) -> crate::Result<Written> {
    if f.locked {
        return Err(crate::Error::Locked);
    }
    let dir = notes_dir.join(f.kind.folder());
    match f.kind {
        Kind::StudyNotes => Ok(verse_notes(store, &crate::read_verse_notes(&f.path)?)?),
        Kind::TopicNotes | Kind::Journal => Ok(topic_notes(&dir, &crate::read_topic_notes(&f.path)?)?),
        Kind::PrayerList | Kind::MemoryVerses | Kind::VerseList => Ok(topic_notes(&dir, &crate::read_lists(&f.path)?)?),
        Kind::Bible | Kind::Commentary | Kind::Dictionary | Kind::Other => Err(crate::Error::Unknown),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verse_notes_join_the_notes_already_there_once() {
        let d = crate::tests_scratch("write");
        let store = NotesStore::new(d.join("notes"));
        // a note of the person's own, in the app already
        let mut cn = store.load("John", 3);
        cn.notes.insert(16, "Mine, written here.".into());
        store.save("John", 3, &cn).unwrap();
        let notes = crate::read_verse_notes(&crate::sample::esword_study_notes(&d)).unwrap();
        let mut cmt = crate::read_verse_notes(&crate::sample::esword_commentary_v9(&d)).unwrap();
        cmt.extend(notes.clone());
        let w = verse_notes(&store, &cmt).unwrap();
        assert_eq!((w.verse_notes, w.chapter_notes, w.already), (4, 2, 0), "a chapter note and a book note");
        let j = store.load("John", 3);
        assert!(j.notes[&16].starts_with("Mine, written here.\n\nPreached 3 March"), "{}", j.notes[&16]);
        assert_eq!(j.of(About::Verses(14, 15)), ["The serpent in the wilderness."], "on both its verses");
        assert_eq!(j.of(About::Chapter), ["Nicodemus comes by night."]);
        assert_eq!(store.load("John", 0).of(About::Book), ["The Gospel of belief."]);
        assert!(store.load("Gen", 1).notes[&1].contains("compare John 1:1"));
        // the file has links for Obsidian and the app
        let text = std::fs::read_to_string(store.chapter_path("Gen", 1)).unwrap();
        assert!(text.contains("](bible://John.1.1)"), "{text}");
        // twice: nothing new
        let again = verse_notes(&store, &cmt).unwrap();
        assert_eq!((again.verse_notes, again.already), (0, 6));
        assert!(again.files.is_empty());
    }

    /// Brought over by 0.25, which had no such notes, and now again.
    #[test]
    fn what_an_earlier_version_brought_over_isn_t_brought_twice() {
        let d = crate::tests_scratch("write-025");
        let store = NotesStore::new(d.join("notes"));
        let cmt = crate::read_verse_notes(&crate::sample::esword_commentary_v9(&d)).unwrap();
        store.update("John", 3, |n| {
            n.notes.insert(14, "*3:14–15:* The serpent in the wilderness.".into());
            n.preamble = "Nicodemus comes by night.".into();
        }).unwrap();
        store.update("John", 1, |n| n.preamble = "*About the whole book:* The Gospel of belief.".into()).unwrap();
        let w = verse_notes(&store, &cmt).unwrap();
        assert!(w.already >= 3, "{w:?}");
        let j = store.load("John", 3);
        assert!(j.more.is_empty() && !store.chapter_path("John", 0).exists(), "{j:?}");
    }

    #[test]
    fn a_whole_windows_drive_comes_over_and_bibles_stay() {
        let d = crate::tests_scratch("bring");
        let drive = crate::sample::windows_partition(&d.join("drive"), "Pat");
        let found = crate::places::scan(&[drive], 6);
        let store = NotesStore::new(d.join("notes"));
        let notes = d.join("notes");
        let mut verse = 0;
        let mut files = 0;
        for f in &found {
            match bring_over(f, &store, &notes) {
                Ok(w) => {
                    assert!(f.kind.is_own_work(), "{f:?}");
                    verse += w.verse_notes + w.chapter_notes;
                    files += w.files.len();
                }
                Err(crate::Error::Locked) => assert!(f.locked),
                Err(crate::Error::Unknown) => assert!(!f.kind.is_own_work(), "{f:?}"),
                Err(e) => panic!("{f:?}: {e}"),
            }
        }
        assert!(verse >= 3, "verse notes came over: {verse}");
        assert!(files >= 4, "{files}");
        for folder in ["Topics", "Prayer list", "Memory verses", "Verse lists"] {
            assert!(notes.join(folder).is_dir(), "{folder}");
        }
        // the locked Bible was never opened, and no Bible became a note
        assert!(found.iter().any(|f| f.locked));
        assert!(!notes.join("Topics").join("KJV.md").exists());
    }

    #[test]
    fn xiphos_comes_over_from_its_copy() {
        let d = crate::tests_scratch("bring-xiphos");
        let home = d.join("home");
        crate::sample::xiphos(&home);
        let found = crate::xiphos::find(&home);
        let files: Vec<PathBuf> = found.iter().map(|f| f.path.clone()).collect();
        assert!(crate::copy::total_bytes(&files) > 1000);
        let copies = crate::copy::make_copy(&files, &d.join("import")).unwrap();
        let notes = d.join("notes");
        let store = NotesStore::new(&notes);
        let mut verse = 0;
        for (_, c) in &copies {
            let f = crate::identify(c).unwrap_or_else(|| panic!("{} reads again", c.display()));
            let w = bring_over(&f, &store, &notes).unwrap();
            verse += w.verse_notes;
        }
        assert_eq!(verse, 5, "three commentary notes and two annotations");
        assert_eq!(store.load("John", 3).notes[&16], "Love *first*, then the gift.");
        assert_eq!(store.load("Ps", 23).notes[&1], "Read at Gran's funeral.");
        let prayers = std::fs::read_to_string(notes.join("Prayer list/Family prayers.md")).unwrap();
        assert!(prayers.contains("Mum's knee."), "{prayers}");
        assert!(notes.join("Journal/My journal.md").exists());
        let list = std::fs::read_to_string(notes.join("Verse lists/Personal › What must I do to be saved-.md")).unwrap();
        assert!(list.contains("- [Rom 10:9](bible://Rom.10.9): Confess with thy mouth"), "{list}");
        assert!(!prayers.contains("\\#"), "no escaped headings: {prayers}");
        assert!(std::fs::read_to_string(notes.join("Topics/Romans study.md")).unwrap().contains("Justified"));
        // the originals are as they were
        assert!(home.join(".sword/modules/comments/rawfiles/personal/nt.vss").exists());
    }

    #[test]
    fn topic_notes_become_files_and_keep_what_is_there() {
        let d = crate::tests_scratch("topics");
        let topics = crate::read_topic_notes(&crate::sample::esword_topic_notes(&d)).unwrap();
        let dir = d.join("notes/Topics");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Forgiveness.md"), "# Forgiveness\n\nMy own, from before.\n").unwrap();
        let w = topic_notes(&dir, &topics).unwrap();
        assert_eq!((w.topic_notes, w.verse_notes), (2, 0));
        assert_eq!(std::fs::read_to_string(dir.join("Forgiveness.md")).unwrap(), "# Forgiveness\n\nMy own, from before.\n", "kept");
        let new = std::fs::read_to_string(dir.join("Forgiveness (2).md")).unwrap();
        assert!(new.starts_with("# Forgiveness\n\nSeventy times seven: [Matthew 18:21–22](bible://"), "{new}");
        assert!(std::fs::read_to_string(dir.join("Advent sermon.md")).unwrap().contains("**Waiting** well"));
        assert_eq!(topic_notes(&dir, &topics).unwrap().already, 2, "twice: nothing new");
    }

    #[test]
    fn titles_make_safe_file_names_and_headings_stay_notes() {
        assert_eq!(file_name("Faith / works: James 2?"), "Faith - works- James 2-");
        assert_eq!(file_name("  ..  "), "Untitled");
        assert_eq!(file_name(&"x".repeat(300)).len(), 100);
        assert_eq!(safe("## 3:16 a line\ntext"), "\\## 3:16 a line\ntext");
    }
}
