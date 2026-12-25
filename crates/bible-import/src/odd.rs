//! Files as people really have them: accented folders, old code pages,
//! notes edited on both sides, damaged and half-written files.

use crate::*;
use crate::write::*;
use bible_core::notes::NotesStore;
use rusqlite::Connection;

fn vn(v: u16, t: &str) -> VerseNote { VerseNote { book: "John".into(), chapter: 3, verse: v, to_verse: 0, text: t.into() } }

#[test]
fn a_folder_with_an_accent() {
    let d = tests_scratch("h01").join("José");
    std::fs::create_dir_all(&d).unwrap();
    let p = sample::esword_study_notes(&d);
    assert_eq!(identify(&p).map(|f| f.count), Some(3));
}
#[test]
fn a_short_note_inside_a_longer_one() {
    let s = NotesStore::new(tests_scratch("h02"));
    let w = verse_notes(&s, &[vn(16, "Loved is a strong word here."), vn(17, "x")]).unwrap();
    assert_eq!(w.verse_notes, 2);
    let w = verse_notes(&s, &[vn(16, "Love")]).unwrap();
    assert_eq!((w.verse_notes, w.already), (1, 0), "{:?}", s.load("John", 3).notes);
}
#[test]
fn a_chapter_file_not_utf8_is_kept() {
    let s = NotesStore::new(tests_scratch("h03"));
    let p = s.chapter_path("John", 3);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, b"## 3:1\nMy caf\xe9 note, years old.\n").unwrap();
    let _ = verse_notes(&s, &[vn(16, "new")]);
    let now = std::fs::read(&p).unwrap();
    assert!(String::from_utf8_lossy(&now).contains("years old"), "{}", String::from_utf8_lossy(&now));
}
#[test]
fn a_topic_file_not_utf8_is_kept() {
    let d = tests_scratch("h04");
    std::fs::write(d.join("Easter.md"), b"My caf\xe9 sermon, years old.\n").unwrap();
    let _ = topic_notes(&d, &[TopicNote { title: "Easter".into(), text: "new".into() }]);
    let now = std::fs::read(d.join("Easter.md")).unwrap();
    assert!(String::from_utf8_lossy(&now).contains("years old"), "{}", String::from_utf8_lossy(&now));
}
#[test]
fn a_bracketed_reference_twice() {
    let s = NotesStore::new(tests_scratch("h05"));
    let n = [vn(16, "Given [see Rom 5:8] freely.")];
    verse_notes(&s, &n).unwrap();
    let once = s.load("John", 3).notes[&16].clone();
    let w = verse_notes(&s, &n).unwrap();
    assert_eq!((once.as_str(), w.already), ("Given [see Rom 5:8] freely.", 1), "then: {:?}", s.load("John", 3).notes[&16]);
}
#[test]
fn a_verse_list_and_a_pad_moved_twice() {
    let d = tests_scratch("h06");
    let l = sample::esword_verse_list(&d);
    let pad = d.join("Romans study.pad");
    std::fs::write(&pad, "<p>By faith.</p>").unwrap();
    let notes = d.join("notes");
    let s = NotesStore::new(&notes);
    for _ in 0..2 {
        for (_, c) in copy::make_copy(&[l.clone(), pad.clone()], &d.join("import")).unwrap() {
            bring_over(&identify(&c).unwrap(), &s, &notes).unwrap();
        }
    }
    let mut got: Vec<String> = s.all_files().iter().map(|p| p.strip_prefix(&notes).unwrap().display().to_string().replace('\\', "/")).collect();
    got.sort();
    assert_eq!(got, ["Topics/Romans study.md", "Verse lists/Romans Road.md"]);
}
#[test]
fn a_windows_path_in_a_note() {
    assert_eq!(note_markdown(r"<p>Slides: C:\bible\images\easter.ppt</p>"), r"Slides: C:\bible\images\easter.ppt");
}
#[test]
fn a_windows_path_in_plain_text() {
    assert_eq!(note_markdown("Slides: C:\\bible\\images\\easter.ppt\nSecond line"), "Slides: C:\\bible\\images\\easter.ppt\nSecond line");
}
#[test]
fn rtf_greek_font() {
    let r = r"{\rtf1\ansi\ansicpg1252\deff0{\fonttbl{\f0\fnil\fcharset0 Tahoma;}{\f1\fnil\fcharset161 Tahoma;}}\f0 love: \lang1032\f1\'e1\'e3\'dc\'f0\'e7\f0\par}";
    assert_eq!(note_markdown(r), "love: αγάπη");
}
#[test]
fn rtf_russian() {
    assert_eq!(note_markdown(r"{\rtf1\ansi\ansicpg1251\deff0{\fonttbl{\f0\fnil\fcharset204 Tahoma;}}\f0\'c1\'ee\'e3\par}"), "Бог");
}
#[test]
fn rtf_emoji() {
    assert_eq!(note_markdown(r"{\rtf1\ansi\uc1 Amen \u-10179?\u-8704?\par}"), "Amen 😀");
}
#[test]
fn rows_still_in_the_side_file() {
    let d = tests_scratch("h11");
    let p = d.join("study.noti");
    let c = Connection::open(&p).unwrap();
    let _: String = c.query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0)).unwrap();
    c.execute_batch("CREATE TABLE Verses (Book INT, Chapter INT, Verse INT, Notes TEXT); INSERT INTO Verses VALUES (43,3,16,'one'); PRAGMA wal_checkpoint(TRUNCATE); INSERT INTO Verses VALUES (43,3,17,'two');").unwrap();
    let pairs = copy::make_copy(&[p.clone()], &d.join("i")).unwrap();
    assert_eq!(read_verse_notes(&pairs[0].1).unwrap().len(), 2);
}
#[test]
fn a_module_name_cant_leave_the_copy_folder() {
    let d = tests_scratch("h12");
    let r = d.join("usb");
    std::fs::create_dir_all(r.join("mods.d")).unwrap();
    std::fs::write(r.join("mods.d/personal.conf"), "[../../../out]\nDataPath=./modules/p/\nModDrv=RawFiles\n").unwrap();
    bible_sword::write::personal(&r.join("modules/p"), bible_core::v11n::kjv(), &[("John", 3, 16, "x")]).unwrap();
    assert_eq!(identify(&r.join("mods.d/personal.conf")).unwrap().count, 1);
    let got = copy::make_copy(&[r.join("mods.d/personal.conf")], &d.join("a/b/import"));
    assert!(!d.join("a/out").exists() && !d.join("out").exists(), "{got:?}");
}
#[test]
fn two_backups_of_a_personal_commentary() {
    let d = tests_scratch("h13");
    for (n, t) in [("2020", "old"), ("2024", "new and longer")] {
        let r = d.join(n);
        std::fs::create_dir_all(r.join("mods.d")).unwrap();
        std::fs::write(r.join("mods.d/personal.conf"), "[Personal]\nDataPath=./modules/p/\nModDrv=RawFiles\nDescription=Personal\n").unwrap();
        bible_sword::write::personal(&r.join("modules/p"), bible_core::v11n::kjv(), &[("John", 3, if n == "2020" { 16 } else { 17 }, t)]).unwrap();
    }
    assert_eq!(places::scan(&[d], 5).len(), 2);
}
#[test]
fn a_long_hindi_title() {
    let d = tests_scratch("h14");
    let t = "क".repeat(100);
    let w = topic_notes(&d, &[TopicNote { title: t, text: "a".into() }, TopicNote { title: "Next".into(), text: "b".into() }]);
    assert_eq!(w.map(|w| w.topic_notes).map_err(|e| e.to_string()), Ok(2));
}
#[test]
fn a_run_into_the_next_chapter_says_so() {
    let d = tests_scratch("h15");
    let p = d.join("study.notx");
    Connection::open(&p).unwrap().execute_batch("CREATE TABLE Verses (Book INT, ChapterBegin INT, ChapterEnd INT, VerseBegin INT, VerseEnd INT, Comments TEXT); INSERT INTO Verses VALUES (43,3,4,31,3,'He must increase');").unwrap();
    let s = NotesStore::new(d.join("n"));
    verse_notes(&s, &read_verse_notes(&p).unwrap()).unwrap();
    assert!(s.load("John", 3).notes[&31].contains("4:3"), "{:?}", s.load("John", 3).notes[&31]);
}
#[test]
fn a_personal_commentary_s_chapter_notes() {
    let d = tests_scratch("h16");
    std::fs::create_dir_all(d.join("mods.d")).unwrap();
    std::fs::write(d.join("mods.d/personal.conf"), "[Personal]\nDataPath=./modules/p/\nModDrv=RawFiles\n").unwrap();
    bible_sword::write::personal(&d.join("modules/p"), bible_core::v11n::kjv(), &[("John", 3, 0, "Nicodemus comes by night."), ("John", 3, 16, "x")]).unwrap();
    assert_eq!(read_verse_notes(&d.join("mods.d/personal.conf")).unwrap().len(), 2);
}
#[test]
fn a_prayer_list_cut_short() {
    let d = tests_scratch("h17");
    sample::xiphos(&d);
    let f = d.join(".sword/modules/genbook/rawgenbook/familyprayers/familyprayers.dat");
    let b = std::fs::read(&f).unwrap();
    std::fs::write(&f, &b[..b.len() - 3]).unwrap();
    let r = std::panic::catch_unwind(|| xiphos::find(&d).len());
    assert!(r.is_ok(), "one damaged file ends the whole search");
}
#[test]
fn html_table_cells() {
    assert_eq!(note_markdown("<table><tr><td>Grace</td><td>Faith</td></tr></table><p>ok</p>"), "Grace | Faith\n\nok");
}
#[test]
fn html_empty_italic() {
    assert_eq!(note_markdown("<p>God<i></i> so loved</p>"), "God so loved");
}
#[test]
fn mysword_personal_notes() {
    assert!(by_name(Path::new("personal.mybible")).is_some());
}
#[test]
fn a_journal_without_titles_keeps_dates() {
    let d = tests_scratch("h21");
    let p = d.join("j.jor.mybible");
    Connection::open(&p).unwrap().execute_batch("CREATE TABLE journal (id INT, title TEXT, date TEXT, content TEXT); INSERT INTO journal VALUES (1,NULL,'2024-03-03','Rain.');").unwrap();
    assert!(read_topic_notes(&p).unwrap()[0].title.contains("2024-03-03"), "{:?}", read_topic_notes(&p).unwrap());
}
#[test]
fn a_note_stored_as_windows_text() {
    // one scrambled row among good ones vanishes without a word
    let d = tests_scratch("h22");
    let p = d.join("study.notx");
    let c = Connection::open(&p).unwrap();
    c.execute_batch("CREATE TABLE Verses (Book INT, Chapter INT, Verse INT, Notes TEXT); INSERT INTO Verses VALUES (43,3,16,'a'),(43,3,17,'b');").unwrap();
    c.execute("INSERT INTO Verses VALUES (43,3,18,?1)", [b"caf\xe9 note".to_vec()]).unwrap();
    assert_eq!(read_verse_notes(&p).unwrap().len(), 3);
}
#[test]
fn a_byte_order_mark() {
    let d = tests_scratch("h23");
    let p = d.join("settings.xml");
    std::fs::write(&p, "\u{feff}<?xml version=\"1.0\"?><Xiphos><markedverse label=\"KJV I John.1.1\" list=\"x\"/><markedverse label=\"KJV 1John.1.1\" list=\"y\"/></Xiphos>").unwrap();
    assert!(identify(&p).is_some());
}
#[test]
fn a_note_edited_here_then_brought_again() {
    let s = NotesStore::new(tests_scratch("h24"));
    let n = [vn(16, "Preached in march.")];
    verse_notes(&s, &n).unwrap();
    let mut c = s.load("John", 3);
    c.notes.insert(16, "Preached in March.".into());
    s.save("John", 3, &c).unwrap();
    verse_notes(&s, &n).unwrap();
    assert_eq!(s.load("John", 3).notes[&16], "Preached in March.");
}
#[test]
fn entities_without_tags() {
    assert_eq!(note_markdown("Grace &amp; peace&nbsp;&mdash; God&#8217;s"), "Grace & peace\u{a0}— God’s");
}
#[test]
fn front_matter_added_in_obsidian_stays() {
    let s = NotesStore::new(tests_scratch("h26"));
    let p = s.chapter_path("John", 3);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, "---\nbook: John\nchapter: 3\ntags: [sermon]\n---\n\n## 3:1\nmine\n").unwrap();
    verse_notes(&s, &[vn(16, "new")]).unwrap();
    let t = std::fs::read_to_string(&p).unwrap();
    assert!(t.contains("tags: [sermon]"), "{t}");
}
#[test]
fn rtf_two_byte_letters() {
    // Korean and Japanese: two bytes a letter, the second sometimes plain
    assert_eq!(note_markdown(r"{\rtf1\ansi\ansicpg949{\fonttbl{\f0\fcharset129 Gulim;}}\f0\'c0\'ba\'c7\'fd\par}"), "은혜");
    assert_eq!(note_markdown(r"{\rtf1\ansi\ansicpg932\'83A\'83\'81\'83\'93\par}"), "アメン");
}
#[test]
fn an_onedrive_folder_and_folders_in_other_languages() {
    let d = tests_scratch("onedrive");
    let e = d.join("win/Users/Pat/OneDrive - Church/Dokumente/e-Sword");
    std::fs::create_dir_all(&e).unwrap();
    assert_eq!(places::program_folders(&d.join("win")), [e]);
    let h = d.join("home");
    std::fs::create_dir_all(h.join("Dokumente")).unwrap();
    std::fs::create_dir_all(h.join(".config")).unwrap();
    std::fs::write(h.join(".config/user-dirs.dirs"), "# made by xdg\nXDG_DOCUMENTS_DIR=\"$HOME/Dokumente\"\nXDG_DESKTOP_DIR=\"$HOME/\"\n").unwrap();
    assert!(places::search_roots(&h, &[]).contains(&h.join("Dokumente")));
    assert!(!places::search_roots(&h, &[]).contains(&h), "never the whole home folder");
}

#[test]
fn two_files_that_differ_only_near_the_end_are_two() {
    let d = tests_scratch("late");
    let mut b = vec![b'a'; 3 << 20];
    for (dir, last) in [("one", b'x'), ("two", b'y')] {
        std::fs::create_dir_all(d.join(dir)).unwrap();
        *b.last_mut().unwrap() = last;
        std::fs::write(d.join(dir).join("Long.pad"), &b).unwrap();
    }
    let files = [d.join("one/Long.pad"), d.join("two/Long.pad"), d.join("one/Long.pad")];
    let to: Vec<_> = copy::make_copy(&files, &d.join("copy")).unwrap().into_iter().map(|p| p.1).collect();
    assert_ne!(to[0], to[1], "the newer backup isn't taken for the older");
    assert_eq!(to[0], to[2]);
}
