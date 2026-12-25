//! Sample files in the shapes e-Sword, theWord and MySword write, with
//! public-domain text (the KJV) and made-up notes. The tests read them, and
//! the app's test mode puts them where a Windows partition would be, so the
//! whole move can be tried with nothing real on the computer.
//!
//! The table layouts are e-Sword's own (as its version 9 converter and later
//! readers write and read them), theWord's (as its commentaries and
//! dictionaries have them) and MySword's.

use rusqlite::{params, Connection};
use std::path::{Path, PathBuf};

fn db(dir: &Path, name: &str, schema: &str) -> (PathBuf, Connection) {
    let p = dir.join(name);
    let _ = std::fs::remove_file(&p);
    let c = Connection::open(&p).expect("a sample file");
    c.execute_batch(schema).expect("its tables");
    (p, c)
}

const NOTE_RTF: &str = r"{\rtf1\ansi\ansicpg1252\deff0{\fonttbl{\f0\fnil Tahoma;}}{\colortbl ;\red0\green0\blue255;}\viewkind4\uc1\pard\f0\fs20 Preached 3 March: {\b so loved} is \i how\i0 , not how much.\par See Numbers 21:8\'969.\par}";

/// e-Sword study notes (".notx"): RTF notes on verses.
pub fn esword_study_notes(dir: &Path) -> PathBuf {
    let (p, c) = db(dir, "study.notx", "CREATE TABLE Details (Description NVARCHAR(255), Abbreviation NVARCHAR(50), Comments TEXT, Version INT); CREATE TABLE Verses (Book INT, Chapter INT, Verse INT, Notes TEXT);");
    c.execute("INSERT INTO Details VALUES ('Study Notes', 'Study', '', 2)", []).unwrap();
    for (b, ch, v, n) in [
        (43, 3, 16, NOTE_RTF),
        (1, 1, 1, r"{\rtf1\ansi In the beginning: compare John 1:1.\par}"),
        (66, 22, 21, r"{\rtf1\ansi Grace to the end.\par}"),
    ] {
        c.execute("INSERT INTO Verses VALUES (?1, ?2, ?3, ?4)", params![b, ch, v, n]).unwrap();
    }
    p
}

/// e-Sword 11 and later study notes (".noti"): the same, in HTML.
pub fn esword_study_notes_html(dir: &Path) -> PathBuf {
    let (p, c) = db(dir, "study.noti", "CREATE TABLE Verses (Book INT, Chapter INT, Verse INT, Notes TEXT);");
    c.execute("INSERT INTO Verses VALUES (49, 2, 8, '<p>Grace is <b>given</b>, not earned.</p>')", []).unwrap();
    p
}

/// e-Sword topic notes (".topx").
pub fn esword_topic_notes(dir: &Path) -> PathBuf {
    let (p, c) = db(dir, "topic.topx", "CREATE TABLE Topics (ID INT, Title NVARCHAR(100), Notes TEXT);");
    c.execute("INSERT INTO Topics VALUES (1, 'Forgiveness', ?1)", [r"{\rtf1\ansi Seventy times seven: Matthew 18:21\'9622.\par Then Luke 17:3\'964.\par}"]).unwrap();
    c.execute("INSERT INTO Topics VALUES (2, 'Advent sermon', ?1)", [r"{\rtf1\ansi {\b Waiting} well: Isaiah 40:31.\par}"]).unwrap();
    p
}

/// An e-Sword commentary as version 9 writes it: Books, Chapters, Verses.
pub fn esword_commentary_v9(dir: &Path) -> PathBuf {
    let (p, c) = db(
        dir,
        "Guzik.cmtx",
        "CREATE TABLE Details (Description NVARCHAR(255), Abbreviation NVARCHAR(50), Comments TEXT, Version INT);
         CREATE TABLE Books (Book INT, Comments TEXT);
         CREATE TABLE Chapters (Book INT, Chapter INT, Comments TEXT);
         CREATE TABLE Verses (Book INT, ChapterBegin INT, ChapterEnd INT, VerseBegin INT, VerseEnd INT, Comments TEXT);",
    );
    c.execute("INSERT INTO Details VALUES ('My commentary on John', 'MyJohn', '', 2)", []).unwrap();
    c.execute("INSERT INTO Books VALUES (43, 'The Gospel of belief.')", []).unwrap();
    c.execute("INSERT INTO Chapters VALUES (43, 3, ?1)", [r"{\rtf1 Nicodemus comes by night.\par}"]).unwrap();
    c.execute("INSERT INTO Verses VALUES (43, 3, 3, 14, 15, ?1)", [r"{\rtf1 The serpent in the wilderness.\par}"]).unwrap();
    p
}

/// An e-Sword commentary as later versions name its tables.
pub fn esword_commentary_v10(dir: &Path) -> PathBuf {
    let (p, c) = db(
        dir,
        "MyJohn10.cmtx",
        "CREATE TABLE Details (Title NVARCHAR(100), Abbreviation NVARCHAR(50), Information TEXT, Version INT);
         CREATE TABLE BookCommentary (Book INT, Comments TEXT);
         CREATE TABLE ChapterCommentary (Book INT, Chapter INT, Comments TEXT);
         CREATE TABLE VerseCommentary (Book INT, ChapterBegin INT, VerseBegin INT, ChapterEnd INT, VerseEnd INT, Comments TEXT);",
    );
    c.execute("INSERT INTO ChapterCommentary VALUES (43, 3, 'Nicodemus comes by night.')", []).unwrap();
    c.execute("INSERT INTO VerseCommentary VALUES (43, 3, 14, 3, 15, 'The serpent in the wilderness.')", []).unwrap();
    p
}

/// An e-Sword Bible (".bblx") with the KJV's John 3:16 and Genesis 1:1.
pub fn esword_bible(dir: &Path) -> PathBuf {
    let (p, c) = db(dir, "KJV.bblx", "CREATE TABLE Details (Description NVARCHAR(250), Abbreviation NVARCHAR(50), Comments TEXT, Version INT, Font NVARCHAR(50), RightToLeft BOOL, OT BOOL, NT BOOL, Apocrypha BOOL, Strong BOOL); CREATE TABLE Bible (Book INT, Chapter INT, Verse INT, Scripture TEXT);");
    c.execute("INSERT INTO Details VALUES ('King James Version', 'KJV', '', 2, 'Times New Roman', 0, 1, 1, 0, 1)", []).unwrap();
    c.execute("INSERT INTO Bible VALUES (1, 1, 1, ?1)", [r"In the beginning <num>H7225</num>{\cf2 God}<num>H430</num> created the heaven and the earth."]).unwrap();
    c.execute("INSERT INTO Bible VALUES (43, 3, 16, ?1)", ["For God so loved the world, that he gave his only begotten Son"]).unwrap();
    p
}

/// An e-Sword Bible whose verses are scrambled, as a locked one's read.
pub fn esword_bible_scrambled(dir: &Path) -> PathBuf {
    let (p, c) = db(dir, "Locked.bblx", "CREATE TABLE Bible (Book INT, Chapter INT, Verse INT, Scripture BLOB);");
    for v in 1..=20 {
        c.execute("INSERT INTO Bible VALUES (43, 3, ?1, ?2)", params![v, scrambled(80 + v as usize)]).unwrap();
    }
    p
}

/// Bytes that read as nothing.
pub fn scrambled(n: usize) -> Vec<u8> {
    let mut x: u32 = 2463534242;
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            (x & 0xff) as u8
        })
        .collect()
}

/// A MySword Bible (".bbl.mybible").
pub fn mysword_bible(dir: &Path) -> PathBuf {
    let (p, c) = db(dir, "KJV.bbl.mybible", "CREATE TABLE Details (Description NVARCHAR(255), Abbreviation NVARCHAR(50)); CREATE TABLE Bible (Book INT, Chapter INT, Verse INT, Scripture TEXT);");
    c.execute("INSERT INTO Details VALUES ('King James Version', 'KJV')", []).unwrap();
    c.execute("INSERT INTO Bible VALUES (1, 1, 1, ?1)", ["In the beginning<WH7225> God<WH430> created<WH1254><WT8804> the heaven<WH8064> and the earth<WH776>."]).unwrap();
    p
}

/// A MySword commentary (".cmt.mybible").
pub fn mysword_commentary(dir: &Path) -> PathBuf {
    let (p, c) = db(dir, "Mine.cmt.mybible", "CREATE TABLE details (title NVARCHAR(100), abbreviation NVARCHAR(50), description TEXT); CREATE TABLE commentary (id INTEGER PRIMARY KEY, book INT, chapter INT, fromverse INT, toverse INT, data TEXT);");
    c.execute("INSERT INTO commentary (book, chapter, fromverse, toverse, data) VALUES (43, 3, 16, 16, '<p>God so loved the world.</p>')", []).unwrap();
    p
}

/// A MySword journal (".jor.mybible").
pub fn mysword_journal(dir: &Path) -> PathBuf {
    let (p, c) = db(dir, "Mine.jor.mybible", "CREATE TABLE details (title NVARCHAR(100)); CREATE TABLE journal (id INTEGER PRIMARY KEY, title NVARCHAR(255), content TEXT);");
    c.execute("INSERT INTO journal (title, content) VALUES ('Advent, week 1', '<p>Read Isaiah 9:6 with the children.</p>')", []).unwrap();
    p
}

/// A theWord commentary (".cmt.twm"), as theWord's own modules lay it out.
pub fn theword_commentary_file(dir: &Path) -> PathBuf {
    let (p, c) = db(dir, "Mine.cmt.twm", "CREATE TABLE config (name TEXT, value TEXT); CREATE TABLE bible_refs (topic_id INTEGER PRIMARY KEY, bi INTEGER, ci INTEGER, fvi INTEGER, tvi INTEGER, content_type TEXT); CREATE TABLE content (topic_id INTEGER PRIMARY KEY, data BLOB, data2 BLOB);");
    c.execute_batch("INSERT INTO config VALUES ('title', 'My notes on John'); INSERT INTO config VALUES ('content.type', 'rtf'); INSERT INTO bible_refs VALUES (1, 43, 3, 16, 17, 'rtf');").unwrap();
    c.execute("INSERT INTO content VALUES (1, ?1, NULL)", [r"{\rtf1\ansi\ansicpg0 The love of God, {\b given}.\par}"]).unwrap();
    p
}

/// A theWord commentary that says it's protected.
pub fn theword_commentary_locked(dir: &Path) -> PathBuf {
    let p = theword_commentary_file(dir);
    let locked = dir.join("Secure.cmt.twm");
    std::fs::copy(&p, &locked).unwrap();
    let c = Connection::open(&locked).unwrap();
    c.execute_batch("INSERT INTO config VALUES ('do.encrypt', '1'); INSERT INTO config VALUES ('secure', '1');").unwrap();
    locked
}

/// A theWord New Testament (".nt"): one line for every verse, then its details.
pub fn theword_nt(dir: &Path) -> PathBuf {
    let p = dir.join("sample.nt");
    let kjv = bible_core::v11n::kjv();
    let mut s = String::new();
    for b in &kjv.books[39..66] {
        for (ci, &n) in b.verses.iter().enumerate() {
            for v in 1..=n {
                if b.osis == "John" && ci == 2 && v == 16 {
                    s.push_str("For God so loved the world,<CM> that he gave his only begotten Son<RF>Or, <i>unique</i><Rf>\r\n");
                } else {
                    s.push_str(&format!("{} {}:{}\r\n", b.name, ci + 1, v));
                }
            }
        }
    }
    s.push_str("description=Sample New Testament\r\nshort.title=Sample\r\nlang=eng\r\n");
    std::fs::write(&p, s).unwrap();
    p
}

/// e-Sword prayer requests (".prlx").
pub fn esword_prayers(dir: &Path) -> PathBuf {
    let (p, c) = db(dir, "Prayer.prlx", "CREATE TABLE Requests (ID INT, Title NVARCHAR(50), Type INT, Frequency INT, Start INT, Request TEXT);");
    c.execute("INSERT INTO Requests VALUES (1, 'Mum''s surgery', 0, 1, 0, ?1)", [r"{\rtf1 For {\b peace} and a steady hand.\par}"]).unwrap();
    c.execute("INSERT INTO Requests VALUES (2, 'The church plant', 0, 7, 0, 'For a place to meet.')", []).unwrap();
    p
}

/// e-Sword memory verses (".memx").
pub fn esword_memory(dir: &Path) -> PathBuf {
    let (p, c) = db(dir, "Memory.memx", "CREATE TABLE Memory (Reference TEXT, Bible TEXT, Category TEXT, Hint TEXT, Start TEXT, Frequency INT);");
    for (r, cat, hint) in [("John 10:28", "Assurance", ""), ("Eph 2:8-9", "Grace", ""), ("1 John 5:13", "Assurance", "that ye may know")] {
        c.execute("INSERT INTO Memory VALUES (?1, 'KJV', ?2, ?3, '', 1)", params![r, cat, hint]).unwrap();
    }
    p
}

/// An e-Sword verse list (".lstx"), named for its file.
pub fn esword_verse_list(dir: &Path) -> PathBuf {
    let (p, c) = db(dir, "Romans Road.lstx", "CREATE TABLE Verses (Book INT, Chapter INT, Verse INT, Position INT);");
    for (ch, v, pos) in [(10, 9, 3), (3, 23, 1), (6, 23, 2)] {
        c.execute("INSERT INTO Verses VALUES (45, ?1, ?2, ?3)", params![ch, v, pos]).unwrap();
    }
    p
}

/// What a Windows partition with e-Sword and theWord on it looks like, for
/// test mode: `Users/<name>/Documents/e-Sword` with notes, a commentary, a
/// Bible and a locked one; `Program Files (x86)/The Word` with a Bible and a
/// commentary. Returns the partition's top folder.
pub fn windows_partition(root: &Path, user: &str) -> PathBuf {
    let es = root.join("Users").join(user).join("Documents").join("e-Sword");
    let tw = root.join("Program Files (x86)").join("The Word");
    let _ = std::fs::create_dir_all(&es);
    let _ = std::fs::create_dir_all(&tw);
    let _ = std::fs::create_dir_all(root.join("Windows").join("System32"));
    esword_study_notes(&es);
    esword_topic_notes(&es);
    esword_commentary_v9(&es);
    esword_bible(&es);
    esword_bible_scrambled(&es);
    esword_prayers(&es);
    esword_memory(&es);
    esword_verse_list(&es);
    theword_nt(&tw);
    theword_commentary_file(&tw);
    root.to_path_buf()
}

/// A made-up Xiphos (and BibleTime's bookmarks) in a home folder: a personal commentary, a prayer list
/// and a journal (SWORD modules of the person's own in ~/.sword), verse
/// annotations, bookmarks in folders, a StudyPad document, and things that
/// aren't the person's (an installed Bible's settings, StudyPad's template).
pub fn xiphos(home: &Path) {
    let cfg = home.join(".config/xiphos");
    std::fs::create_dir_all(cfg.join("bookmarks")).unwrap();
    std::fs::create_dir_all(home.join("Documents")).unwrap();
    std::fs::write(
        cfg.join("settings.xml"),
        format!(
            "<?xml version=\"1.0\"?>\n<Xiphos Version=\"4.2.1\">\n  <studypad><directory>{}</directory><lastfile></lastfile></studypad>\n  <osisrefmarkedverses>\n    <markedverse label=\"KJV Ps.23.1\" list=\"Read at Gran's funeral.\"/>\n    <markedverse label=\"KJV Rom.8.28\" list=\"All things, even this.\"/>\n    <markedverse label=\"KJV John.1.1\" list=\"user content\"/>\n  </osisrefmarkedverses>\n</Xiphos>\n",
            home.join("Documents").display()
        ),
    )
    .unwrap();
    std::fs::write(cfg.join("template.pad"), "<html><body></body></html>").unwrap();
    std::fs::write(
        cfg.join("bookmarks/bookmarks.xml"),
        "<?xml version=\"1.0\"?>\n<SwordBookmarks syntaxVersion=\"1.0\">\n  <Bookmark modulename=\"KJV\" key=\"John 3:16\" moduledescription=\"King James\" description=\"John 3:16\"/>\n  <Folder caption=\"Personal\">\n    <Bookmark modulename=\"KJV\" key=\"Ps 46:1\" moduledescription=\"King James\" description=\"Our refuge\"/>\n    <Folder caption=\"What must I do to be saved?\" color=\"#378ADD\">\n      <Bookmark modulename=\"KJV\" key=\"Acts 16:31\" moduledescription=\"King James\" description=\"Acts 16:31\"/>\n      <Bookmark modulename=\"KJV\" key=\"Rom 10:9\" moduledescription=\"King James\" description=\"Confess with thy mouth\"/>\n    </Folder>\n  </Folder>\n</SwordBookmarks>\n",
    )
    .unwrap();
    std::fs::write(home.join("Documents/Romans study.pad"), "<html><body><p><b>Justified</b> by faith, we have peace with God (Romans 5:1).</p></body></html>").unwrap();

    let sword = home.join(".sword");
    std::fs::create_dir_all(sword.join("mods.d")).unwrap();
    std::fs::write(
        sword.join("mods.d/personal.conf"),
        "[Personal]\nDataPath=./modules/comments/rawfiles/personal/\nModDrv=RawFiles\nSourceType=ThML\nEncoding=UTF-8\nDescription=Personal Commentary\nEditable=true\n",
    )
    .unwrap();
    bible_sword::write::personal(
        &sword.join("modules/comments/rawfiles/personal"),
        bible_core::v11n::kjv(),
        &[("Gen", 1, 1, "<b>In the beginning</b>: before anything else, God."), ("John", 3, 16, "Love <i>first</i>, then the gift."), ("John", 3, 17, "Not to condemn: to save.")],
    )
    .unwrap();
    for (name, said, sections) in [
        ("FamilyPrayers", "Family prayers", &[("/Growth", "<b>For Growth</b><br/>Patience with the children."), ("/Salvation", ""), ("/Health", "Mum's knee."), ("/Health/Sam", "Sam's exams in June.")][..]),
        ("MyJournal", "My journal", &[("/December", "Advent began. Read Isaiah 9 with the family.")][..]),
    ] {
        let low = name.to_lowercase();
        std::fs::write(
            sword.join(format!("mods.d/{low}.conf")),
            format!("[{name}]\nDataPath=./modules/genbook/rawgenbook/{low}/{low}\nModDrv=RawGenBook\nGSType=PrayerList\nEncoding=UTF-8\nSourceType=ThML\nDescription={said}\n"),
        )
        .unwrap();
        bible_sword::write::genbook(&sword.join(format!("modules/genbook/rawgenbook/{low}/{low}")), sections).unwrap();
    }
    // BibleTime's bookmarks, in the same format (a title of its own, here)
    std::fs::create_dir_all(home.join(".bibletime")).unwrap();
    std::fs::write(
        home.join(".bibletime/bookmarks.xml"),
        "<!DOCTYPE DOC>\n<SwordBookmarks syntaxVersion=\"1\">\n <Folder caption=\"Sermon on the mount\">\n  <Bookmark modulename=\"KJV\" key=\"Matthew 5:3\" moduledescription=\"King James\" description=\"\" title=\"Poor in spirit\"/>\n  <Bookmark modulename=\"KJV\" key=\"Matthew 6:9\" moduledescription=\"King James\" description=\"\"/>\n </Folder>\n</SwordBookmarks>\n",
    )
    .unwrap();
    // an installed Bible isn't the person's own
    std::fs::write(sword.join("mods.d/kjv.conf"), "[KJV]\nDataPath=./modules/texts/ztext/kjv/\nModDrv=zText\nDescription=King James Version\n").unwrap();
}
