//! The move, tried on made-up people of 0.25: what each had, and that all of it
//! is there afterwards, for this version and for 0.25, whatever happened on the
//! way.

use super::*;
use crate::folder::{look, Found, APP_FILES};
use std::collections::BTreeMap;

/// A made-up home.
struct Home {
    dir: PathBuf,
    old: Old,
    usual: PathBuf,
    me: Me,
}

type Files = BTreeMap<String, Vec<u8>>;

fn files(dir: &Path) -> Files {
    tree(dir).unwrap().files.into_iter().map(|a| (a.rel.display().to_string(), std::fs::read(a.path).unwrap())).collect()
}

fn write(p: &Path, text: impl AsRef<[u8]>) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn nobody(_: Stage, _: u64, _: u64) {}

const JOHN: &str = "---\nbook: John\nchapter: 3\ntags: [gospel]\nhighlights:\n  - {verse: 16, color: promises}\n---\n\n## 3:16\nThe gift comes first.\n";

impl Home {
    fn new(name: &str) -> Home {
        crate::testutil::isolate();
        let dir = std::env::temp_dir().join(format!("bible-move-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Documents")).unwrap();
        let old = Old::under(&dir);
        let me = Me { host: "desk".into(), machine: "ab12cd34".into(), from: old.config.display().to_string() };
        Home { usual: dir.join("Documents/Bible Notes"), old, me, dir }
    }

    fn settings(&self, notes: &Path, more: &str) {
        write(&self.old.config.join("config.json"), format!(r#"{{"notes_dir": "{}", "bible": "KJV", "defaults_version": 3, "welcomed": true{more}}}"#, notes.display()));
    }

    /// Notes, highlights and a log: most people.
    fn notes_only(name: &str) -> Home {
        let h = Home::new(name);
        h.settings(&h.usual, r#", "bookmarks": [{"osis": "John.3.16", "tags": ["hope"], "added": "2026-11-16"}]"#);
        write(&h.usual.join("Bible/43 John/John 03.md"), JOHN);
        write(&h.usual.join("My prayers.md"), "For Ann.\n");
        write(&h.old.state.join("bible-app.log"), "started\n");
        h
    }

    /// Everything there is.
    fn heavy(name: &str) -> Home {
        let h = Home::notes_only(name);
        h.rest();
        h
    }

    fn rest(&self) {
        let d = &self.old.data;
        write(&self.usual.join("Studies/Sunday.json"), r#"{"name": "Sunday", "tabs": []}"#);
        write(&self.usual.join("Exports/John 3.txt"), "exported");
        for (f, t) in [
            ("themes/hope.json", r#"{"name":"Hope","refs":["Rom.15.13"]}"#),
            ("themes/hope-1.json", r#"{"name":"Hope!","refs":["Ps.42.5"]}"#),
            ("step/greek-words.tsv.gz", "greek"),
            ("fathers/npnf107.xml", "<ThML>Augustine on John</ThML>"),
            ("fathers/npnf107/pic.png", "png"),
            ("wikipedia/John/article.json", "{}"),
            ("wikipedia/John/0-0.jpg", "jpg"),
            ("audio/bsb-souer/John/003.mp3", "mp3 three"),
            ("history.json", "{}"),
            ("stories/en/01.md", "# 1. The Creation\n"),
            ("stories/en/02.md", "# 2. Sin Enters the World\n"),
            ("stories/en/pictures/obs-en-01-01.jpg", "a picture"),
            ("stories/en/read/en_obs_01_64kbps.mp3", "a voice"),
        ] {
            write(&d.join(f), t);
        }
        write(&self.old.cache.join("crossrefs/KJV-1-links-v7.tsv"), "links");
        write(&self.old.cache.join("sounds/bell.ogg"), "ding");
        // longer than one read of a file
        write(&d.join("audio/bsb-souer/John/004.mp3"), (0..600_000u32).map(|i| (i % 251) as u8).collect::<Vec<u8>>());
    }

    /// As the app looks when it opens.
    fn look(&self) -> Found {
        heal(&self.old);
        look(&self.old, &self.usual, &self.me, &|_| true)
    }

    fn go(&self, disk: &Disk) -> Result<Folder, Why> {
        match self.look() {
            Found::Before { to, .. } => move_in(&self.old, &to, &self.usual, &self.me, disk, &nobody).map(|_| to),
            Found::In(f) => {
                if left_over(&self.old, &f) {
                    move_in(&self.old, &f, &self.usual, &self.me, disk, &nobody)?;
                }
                Ok(f)
            }
            Found::Gone(f) => Err(Why::Away(f.root)),
        }
    }

    /// What 0.25 finds in its places.
    fn as_0_25(&self) -> [Files; 4] {
        [&self.old.config, &self.old.data, &self.old.cache, &self.old.state].map(|p| if p.exists() { files(p) } else { Files::new() })
    }

    /// Everything in the home folder, whatever its name is.
    fn all(&self) -> Files {
        files(&self.dir)
    }

    /// No file of the app's is anywhere but in the folder.
    fn nothing_else(&self, f: &Folder) {
        fn real(d: &Path, out: &mut Vec<PathBuf>) {
            for e in std::fs::read_dir(d).into_iter().flatten().flatten().filter(|e| !e.path().is_symlink()) {
                if e.path().is_dir() { real(&e.path(), out) } else { out.push(e.path()) }
            }
        }
        let mut out = vec![];
        real(&self.dir, &mut out);
        out.retain(|p| !p.starts_with(&f.root));
        assert!(out.is_empty(), "outside the folder: {out:?}");
        let mut inside = vec![];
        real(&f.root, &mut inside);
        for p in &inside {
            for c in p.strip_prefix(&f.root).unwrap().components() {
                let c = c.as_os_str().to_string_lossy();
                assert_eq!(stick_name(&c), c, "a stick can't hold {}", p.display());
            }
            assert!(!p.starts_with(f.app()) || p.extension().is_none_or(|x| x != "md"), "0.25 would take it for a note: {}", p.display());
            assert!(!p.ends_with("moving.part"), "{}", p.display());
        }
    }

    /// 0.25 finds all it had, as it had it; and it's all in the folder.
    fn whole(&self, before: &[Files; 4], f: &Folder) {
        assert!(f.identity().unwrap().done);
        for (was, is) in before.iter().zip(self.as_0_25()) {
            for (n, b) in was {
                assert!(is.get(n) == Some(b), "{n} isn't what it was");
            }
        }
        self.nothing_else(f);
    }

    fn over(self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn someone_new_has_everything_in_the_folder_from_the_start() {
    let h = Home::new("new");
    let Found::In(f) = h.look() else { panic!("nothing to move") };
    open_new(&h.old, &f, &h.me, &Disk::default()).unwrap();
    assert_eq!(f.mine(), h.usual.join(APP_FILES).join("Computers/desk-ab12"));
    assert!(f.says_what_it_is().exists());
    h.nothing_else(&f);
    assert_eq!(h.look(), Found::In(f.clone()), "and the next time");
    // 0.25, opened after: its settings are the same file
    write(&h.old.config.join("config.json"), "{}");
    assert!(f.mine().join("config.json").exists());
    // and what it downloads in the meantime comes in at the next open
    write(&h.old.data.join("themes/mine.json"), "a theme");
    write(&h.old.cache.join("covers/x.png"), "png");
    assert!(left_over(&h.old, &f));
    h.go(&Disk::default()).unwrap();
    assert!(!left_over(&h.old, &f));
    assert_eq!(std::fs::read_to_string(h.usual.join("Themes/mine.json")).unwrap(), "a theme");
    assert_eq!(h.old.data.join("themes/mine.json").canonicalize().unwrap(), h.usual.join("Themes/mine.json").canonicalize().unwrap());
    h.nothing_else(&f);
    h.over();
}

#[test]
fn notes_stay_where_they_are_and_settings_come_to_them() {
    let h = Home::notes_only("notes");
    let (before, notes) = (h.as_0_25(), files(&h.usual));
    let f = h.go(&Disk::default()).unwrap();
    h.whole(&before, &f);
    let now = files(&h.usual);
    assert!(notes.iter().all(|(n, b)| now.get(n) == Some(b)), "the notes as they were");
    assert_eq!(std::fs::read(f.safety().join("config.json")).unwrap(), before[0]["config.json"], "a safety copy");
    // run twice: nothing changes
    let was = h.all();
    assert_eq!(h.look(), Found::In(f.clone()));
    h.go(&Disk::default()).unwrap();
    move_in(&h.old, &f, &h.usual, &h.me, &Disk::default(), &nobody).unwrap();
    assert!(h.all() == was);
    h.over();
}

#[test]
fn someone_with_everything_keeps_everything() {
    let h = Home::heavy("heavy");
    let before = h.as_0_25();
    let f = h.go(&Disk::default()).unwrap();
    h.whole(&before, &f);
    for (a, b) in [
        ("Themes/hope.json", "themes/hope.json"),
        ("App files (used by Bible)/Downloads/audio/bsb-souer/John/004.mp3", "audio/bsb-souer/John/004.mp3"),
        ("App files (used by Bible)/Downloads/history.json", "history.json"),
        ("App files (used by Bible)/Downloads/stories/en/02.txt", "stories/en/02.md"),
    ] {
        assert!(std::fs::read(h.usual.join(a)).unwrap() == before[1][b], "{a}");
    }
    assert!(f.cache().join("crossrefs/KJV-1-links-v7.tsv").exists() && f.mine().join("bible-app.log").exists());
    // the notes list, this version's and 0.25's, has the person's notes alone
    let all = bible_core::notes::NotesStore::new(&h.usual).all_files();
    assert_eq!(all.len(), 2, "{all:?}");
    assert_eq!(files(&h.usual).keys().filter(|n| n.ends_with(".md")).count(), 2);
    h.over();
}

/// Everyone's disk, cut off after every single step: what there was is there,
/// and the next open finishes it.
fn cut_everywhere(name: &str, slow: bool, make: fn(&str) -> Home, meanwhile: fn(&Home)) -> usize {
    let mut n = 1;
    loop {
        let h = make(name);
        let (before, had) = (h.as_0_25(), h.all());
        let disk = Disk { cut_at: Cell::new(Some(n)), slow_swap: slow, ..Disk::default() };
        let got = h.go(&disk);
        // nothing that was anywhere is gone
        let now: std::collections::HashSet<Vec<u8>> = h.all().into_values().collect();
        for (f, b) in &had {
            assert!(now.contains(b), "{name}, cut at {n}: {f} is gone");
        }
        if got.is_ok() && !disk.dead.get() {
            h.over();
            return n;
        }
        // what was 0.25 finds at once, but for the blink between two names
        if !slow {
            for (was, is) in before.iter().zip(h.as_0_25()) {
                assert!(was.iter().all(|(f, b)| is.get(f) == Some(b)), "{name}, cut at {n}: 0.25 doesn't find it all");
            }
        }
        meanwhile(&h);
        // what it has to find in the end: that, and what was changed meanwhile
        let mut before = before;
        for (was, is) in before.iter_mut().zip(h.as_0_25()) {
            let had: Vec<String> = was.keys().cloned().collect();
            was.extend(is.into_iter().filter(|(f, _)| had.contains(f) || f == "themes/new.json"));
        }
        let had = h.all();
        let f = h.go(&Disk { slow_swap: slow, ..Disk::default() }).unwrap_or_else(|w| panic!("{name}, cut at {n}: {w:?}"));
        h.whole(&before, &f);
        let now: std::collections::HashSet<Vec<u8>> = h.all().into_values().collect();
        assert!(had.iter().filter(|(f, _)| !f.ends_with("this computer.json") && !f.ends_with("moving.part")).all(|(_, b)| now.contains(b)), "{name}, cut at {n}");
        assert!(!left_over(&h.old, &f), "{name}, cut at {n}");
        let count = files(&h.usual).keys().filter(|f| f.contains(" (2)") && !f.contains("Safety copy")).cloned().collect::<Vec<_>>();
        assert!(count.is_empty(), "{name}, cut at {n}: twice: {count:?}");
        h.over();
        n += 1;
    }
}

#[test]
fn cut_off_after_any_step_the_next_open_finishes_it() {
    let n = cut_everywhere("cut", false, Home::heavy, |_| ());
    assert!(n > 100, "every step is tried: {n}");
    cut_everywhere("cut-slow", true, Home::heavy, |_| ());
}

#[test]
fn and_if_0_25_is_opened_in_between() {
    fn writes_a_note(h: &Home) {
        // (it saves its settings as it closes, and adds to its log)
        if h.old.config.join("config.json").exists() {
            h.settings(&h.usual, r#", "chapter": 9"#);
        }
        write(&h.usual.join("Bible/43 John/John 04.md"), "---\nbook: John\nchapter: 4\n---\n\n## 4:1\nfrom 0.25\n");
        write(&h.old.data.join("themes/new.json"), "a new theme");
    }
    cut_everywhere("between", false, Home::heavy, writes_a_note);
}

/// Where a disk can't change two names over at once, there's a blink with no
/// settings in the old place. Cut off just then and opened in 0.25, it begins
/// as if new: the person's own settings are still the ones in use.
#[test]
fn opened_in_0_25_in_the_blink_between_two_names() {
    let mut found = 0;
    for n in 1.. {
        let h = Home::heavy("blink");
        let disk = Disk { cut_at: Cell::new(Some(n)), slow_swap: true, ..Disk::default() };
        let done = h.go(&disk).is_ok();
        if !h.old.config.exists() {
            found += 1;
            write(&h.old.config.join("config.json"), r#"{"notes_dir": "/nowhere", "chapter": 1}"#);
            let f = h.go(&Disk::default()).unwrap();
            assert_eq!(f.root, h.usual);
            assert!(std::fs::read_to_string(h.old.config.join("config.json")).unwrap().contains("KJV"));
            assert!(files(&f.safety()).values().any(|b| b.ends_with(b"\"chapter\": 1}")), "and what it began is kept");
            h.nothing_else(&f);
        }
        h.over();
        if done && !disk.dead.get() {
            break;
        }
    }
    assert!(found > 0);
}

/// A disk that says no after any step: everything is as it was, and no scrap is
/// left behind.
#[test]
fn if_it_can_t_be_done_nothing_is_moved() {
    for slow in [false, true] {
        let mut n = 1;
        loop {
            let h = Home::heavy(&format!("full-{slow}"));
            let had = h.all();
            let disk = Disk { full_at: Cell::new(Some(n)), slow_swap: slow, ..Disk::default() };
            let got = h.go(&disk);
            if got.is_ok() {
                // (nothing more was written after this)
                h.over();
                break;
            }
            assert!(matches!(got, Err(Why::Room { .. })), "{got:?}");
            let now = h.all();
            assert_eq!(had.keys().collect::<Vec<_>>(), now.keys().collect::<Vec<_>>(), "no at {n}");
            assert!(had == now, "no at {n}");
            assert!([&h.old.config, &h.old.data.join("themes"), &h.old.state].iter().all(|p| !p.is_symlink()), "no at {n}");
            h.over();
            n += 1;
        }
        assert!(n > 60, "{n}");
    }
}

#[test]
fn no_room_is_said_before_anything_is_copied() {
    let h = Home::heavy("room");
    let had = h.all();
    let disk = Disk { free: Cell::new(Some(300_000)), ..Disk::default() };
    let Err(Why::Room { need, free }) = h.go(&disk) else { panic!() };
    assert!(need > 600_000 && free == 300_000);
    assert_eq!(disk.steps.get(), 0);
    assert!(h.all() == had);
    h.over();
}

#[test]
fn a_folder_somewhere_else_is_used_where_it_is() {
    let h = Home::heavy("elsewhere");
    let there = h.dir.join("Nextcloud/Our notes");
    std::fs::create_dir_all(there.parent().unwrap()).unwrap();
    std::fs::rename(&h.usual, &there).unwrap();
    h.settings(&there, "");
    let before = h.as_0_25();
    let f = h.go(&Disk::default()).unwrap();
    assert_eq!(f.root, there);
    h.whole(&before, &f);
    assert!(!h.usual.exists(), "and no second one is made");
    assert_eq!(h.look(), Found::In(f));
    h.over();
}

#[test]
fn a_drive_that_isn_t_there_waits_before_the_move_and_after() {
    let h = Home::heavy("drive");
    let stick = h.dir.join("media/STICK");
    let there = stick.join("Bible Notes");
    std::fs::remove_dir_all(&h.usual).unwrap();
    write(&there.join("Bible/43 John/John 03.md"), JOHN);
    h.settings(&there, "");
    let out = h.dir.join("unplugged");
    std::fs::rename(&stick, &out).unwrap();
    let had = h.all();
    assert_eq!(h.go(&Disk::default()), Err(Why::Away(there.clone())));
    assert!(h.all() == had && !stick.exists(), "nothing is made where the drive goes");
    // plugged in
    std::fs::rename(&out, &stick).unwrap();
    let before = h.as_0_25();
    let f = h.go(&Disk::default()).unwrap();
    h.whole(&before, &f);
    // and out again
    std::fs::rename(&stick, &out).unwrap();
    assert_eq!(h.look(), Found::Gone(f.clone()));
    std::fs::rename(&out, &stick).unwrap();
    assert_eq!(h.look(), Found::In(f));
    h.over();
}

#[test]
fn a_link_of_one_s_own_to_a_drive_waits_for_it_and_one_to_a_folder_is_read() {
    let h = Home::heavy("links");
    let big = h.dir.join("big/recordings");
    std::fs::create_dir_all(big.parent().unwrap()).unwrap();
    std::fs::rename(h.old.data.join("audio"), &big).unwrap();
    std::os::unix::fs::symlink(&big, h.old.data.join("audio")).unwrap();
    let away = h.dir.join("away");
    std::fs::rename(h.dir.join("big"), &away).unwrap();
    assert_eq!(h.go(&Disk::default()), Err(Why::Away(big.clone())));
    std::fs::rename(&away, h.dir.join("big")).unwrap();
    let (before, theirs) = (h.as_0_25(), files(&big));
    let f = h.go(&Disk::default()).unwrap();
    assert!(before[1].iter().all(|(n, b)| h.as_0_25()[1].get(n) == Some(b)));
    assert!(files(&big) == theirs, "the folder it led to is theirs, and stays");
    assert!(f.downloads().join("audio/bsb-souer/John/003.mp3").exists());
    h.over();
}

/// A folder nothing can be written in. (As root everything can be: a file in
/// the way stops it there.)
#[test]
fn a_folder_that_can_t_be_written_in_leaves_all_as_it_was() {
    use std::os::unix::fs::PermissionsExt;
    let h = Home::heavy("closed");
    // SAFETY: asks who this runs as
    let root = unsafe { libc::geteuid() } == 0;
    if root {
        write(&h.usual.join(APP_FILES), "a file");
    } else {
        std::fs::set_permissions(&h.usual, std::fs::Permissions::from_mode(0o555)).unwrap();
    }
    let had = h.all();
    let got = h.go(&Disk::default());
    assert!(matches!(&got, Err(Why::Closed(p)) if *p == h.usual) || (root && matches!(got, Err(Why::File(..)))), "{got:?}");
    assert!(h.all() == had);
    let _ = std::fs::set_permissions(&h.usual, std::fs::Permissions::from_mode(0o755));
    h.over();
}

#[test]
fn a_file_that_can_t_be_read_stops_it_and_is_named() {
    let h = Home::heavy("unread");
    // it goes round in a circle
    std::os::unix::fs::symlink(h.old.data.join("audio"), h.old.data.join("audio/again")).unwrap();
    let got = h.go(&Disk::default());
    assert!(matches!(&got, Err(Why::File(p, _)) if p.starts_with(h.old.data.join("audio"))), "{got:?}");
    assert!(!h.usual.join(APP_FILES).exists());
    h.over();
}

#[test]
fn a_file_of_the_same_name_stays_and_both_are_there() {
    let h = Home::heavy("same");
    write(&h.usual.join("Themes/hope.json"), "a theme of their own");
    write(&h.usual.join("Themes/HOPE-1.json"), "in capitals");
    write(&h.usual.join(APP_FILES).join("Downloads/fathers/npnf107.xml"), "from another computer");
    let had = h.all();
    let f = h.go(&Disk::default()).unwrap();
    let says = |n: &str| std::fs::read_to_string(h.usual.join("Themes").join(n)).unwrap();
    assert_eq!(says("hope.json"), "a theme of their own");
    assert!(says("hope (2).json").contains("Rom.15.13") && says("hope-1 (2).json").contains("Ps.42.5"), "a stick takes HOPE-1 for hope-1");
    let now: Vec<Vec<u8>> = h.all().into_values().collect();
    assert!(had.values().all(|b| now.contains(b)));
    h.nothing_else(&f);
    h.over();
}

#[test]
fn names_a_stick_can_t_hold_are_changed() {
    let h = Home::heavy("names");
    for n in ["What: why?.json", "con.json", "trailing. "] {
        write(&h.old.data.join("themes").join(n), format!("theme {n}"));
    }
    let f = h.go(&Disk::default()).unwrap();
    h.nothing_else(&f);
    let themes = files(&h.usual.join("Themes"));
    assert_eq!(themes["What- why-.json"], b"theme What: why?.json");
    assert_eq!(themes["_con.json"], b"theme con.json");
    assert_eq!(themes["trailing"], b"theme trailing. ");
    h.over();
}

#[test]
fn opened_in_0_25_afterwards_a_note_and_a_download_are_there_too() {
    let h = Home::heavy("after");
    let f = h.go(&Disk::default()).unwrap();
    // as 0.25 does it: settings beside, then in their place; everything else
    // straight into its folders
    write(&h.old.config.join("config.json.tmp"), r#"{"notes_dir": "x", "chapter": 9}"#);
    std::fs::rename(h.old.config.join("config.json.tmp"), h.old.config.join("config.json")).unwrap();
    std::fs::create_dir_all(h.old.data.join("themes")).unwrap();
    write(&h.old.data.join("themes/advent.json"), "advent");
    write(&h.old.data.join("audio/bsb-souer/Ruth/001.mp3"), "ruth");
    write(&h.old.data.join("history.json"), r#"{"1-1-1": {}}"#);
    write(&h.usual.join("Bible/08 Ruth/Ruth 01.md"), "## 1:16\nwhither thou goest\n");
    write(&h.old.state.join("bible-app.log"), "0.25 wrote this\n");
    assert!(std::fs::read_to_string(f.mine().join("config.json")).unwrap().contains("\"chapter\": 9"));
    assert!(h.usual.join("Themes/advent.json").exists() && f.downloads().join("audio/bsb-souer/Ruth/001.mp3").exists());
    assert_eq!(std::fs::read_to_string(f.downloads().join("history.json")).unwrap(), r#"{"1-1-1": {}}"#);
    assert!(f.mine().join("bible-app.log").exists());
    assert_eq!(h.look(), Found::In(f.clone()));
    // it removes the stories (its links), and gets them again as it does
    std::fs::remove_dir_all(h.old.data.join("stories/en")).unwrap();
    assert!(f.downloads().join("stories/en/01.txt").exists());
    write(&h.old.data.join("stories/en/01.md"), "# 1. The Creation\n");
    write(&h.old.data.join("stories/en/pictures/obs-en-01-02.jpg"), "another");
    h.go(&Disk::default()).unwrap();
    assert!(f.downloads().join("stories/en/pictures/obs-en-01-02.jpg").exists());
    assert!(h.old.data.join("stories/en/01.md").is_symlink());
    h.nothing_else(&f);
    h.over();
}

/// The link went (a new home folder from a backup, say) and 0.25 began again.
#[test]
fn settings_0_25_began_again_are_used_and_the_ones_here_are_kept() {
    let h = Home::heavy("again");
    let f = h.go(&Disk::default()).unwrap();
    write(&f.mine().join("config.json"), r#"{"chapter": 21}"#);
    std::fs::remove_file(&h.old.config).unwrap();
    h.settings(&h.usual, r#", "chapter": 7"#);
    let again = h.go(&Disk::default()).unwrap();
    assert_eq!(again, f, "the same computer's place");
    assert!(std::fs::read_to_string(f.mine().join("config.json")).unwrap().contains("\"chapter\": 7"));
    assert!(files(&f.safety()).values().any(|b| b == br#"{"chapter": 21}"#), "{:?}", files(&f.safety()).keys());
    h.over();
}

#[test]
fn a_flatpak_beside_a_package_keeps_settings_of_its_own() {
    let h = Home::heavy("two");
    let f = h.go(&Disk::default()).unwrap();
    let old = Old { config: h.dir.join("var/config/bible-app"), data: h.dir.join("var/data/bible-app"), cache: h.dir.join("var/cache/bible-app"), state: h.dir.join("var/state/bible-app") };
    write(&old.config.join("config.json"), format!(r#"{{"notes_dir": "{}", "chapter": 2}}"#, h.usual.display()));
    write(&old.data.join("themes/hope.json"), "another hope");
    let me = Me { from: old.config.display().to_string(), ..h.me.clone() };
    let Found::Before { to, .. } = look(&old, &h.usual, &me, &|_| true) else { panic!() };
    move_in(&old, &to, &h.usual, &me, &Disk::default(), &nobody).unwrap();
    assert_ne!(to.mine(), f.mine());
    assert!(std::fs::read_to_string(f.mine().join("config.json")).unwrap().contains("KJV"));
    assert!(std::fs::read_to_string(to.mine().join("config.json")).unwrap().contains("\"chapter\": 2"));
    assert_eq!(std::fs::read_to_string(h.usual.join("Themes/hope (2).json")).unwrap(), "another hope");
    h.over();
}

/// Copied by hand to a stick, and from it into Documents on a new computer.
#[test]
fn copied_by_hand_it_opens_on_another_computer() {
    let h = Home::heavy("carried");
    let f = h.go(&Disk::default()).unwrap();
    let there = Home::new("carried-there");
    for (n, b) in files(&h.usual) {
        write(&there.usual.join(n), b);
    }
    let me = Me { host: "laptop".into(), machine: "99999999".into(), from: there.old.config.display().to_string() };
    let Found::In(g) = look(&there.old, &there.usual, &me, &|_| true) else { panic!() };
    assert_ne!(g.computer, f.computer);
    open_new(&there.old, &g, &me, &Disk::default()).unwrap();
    let c: crate::config::Config = serde_json::from_slice(&std::fs::read(g.mine().join("config.json")).unwrap()).unwrap();
    assert_eq!((c.bible.as_str(), c.notes_dir.as_path(), c.welcomed), ("KJV", there.usual.as_path(), false), "what goes with you, and no more");
    assert!(c.is_bookmarked("John.3.16"));
    // nothing in it names the folder of the computer it came from, but that one's own
    for (n, b) in files(&there.usual).into_iter().filter(|(n, _)| !n.contains("/Computers/")) {
        assert!(!String::from_utf8_lossy(&b).contains(&*h.dir.to_string_lossy()), "{n}");
    }
    there.over();
    h.over();
}

#[test]
fn two_folders_come_together_and_nothing_of_either_goes() {
    let (a, b) = (Home::heavy("here"), Home::heavy("there"));
    let (f, g) = (a.go(&Disk::default()).unwrap(), b.go(&Disk::default()).unwrap());
    let ch = |c: u8, body: &str| format!("---\nbook: John\nchapter: {c}\n{body}");
    // a note on another verse; a highlight in another colour; a file that's different
    write(&b.usual.join("Bible/43 John/John 03.md"), ch(3, "---\n\n## 3:5\nborn of water\n"));
    write(&a.usual.join("Bible/43 John/John 05.md"), ch(5, "highlights:\n  - {verse: 1, color: promises}\n---\n"));
    write(&b.usual.join("Bible/43 John/John 05.md"), ch(5, "highlights:\n  - {verse: 1, color: sin}\n---\n"));
    write(&b.usual.join("My prayers.md"), "For Ben.\n");
    write(&b.usual.join("Bible/08 Ruth/Ruth 01.md"), "## 1:16\nwhither\n");
    write(&a.usual.join("Sync/desk.json"), r#"{"writes": 3}"#);
    write(&b.usual.join("Sync/desk.json"), r#"{"writes": 8}"#);
    let (had, theirs) = (a.all(), b.all());
    let came = bring_in(&g.root, &f.root, &Disk::default(), &nobody).unwrap();
    assert!(b.all() == theirs, "the one it came from stays as it was");
    let john = bible_core::notes::NotesStore::new(&a.usual).load("John", 3);
    assert!(john.notes[&16].contains("gift") && john.notes[&5].contains("water") && john.highlights.contains_key(&16));
    assert_eq!(john.front, ["tags: [gospel]"]);
    let says = |n: &str| std::fs::read_to_string(a.usual.join(n)).unwrap();
    assert!(says("Bible/43 John/John 05.md").contains("promises") && says("Bible/43 John/John 05 (2).md").contains("sin"), "two colours: the app shows both copies");
    assert_eq!((says("My prayers.md").as_str(), says("My prayers (2).md").as_str()), ("For Ann.\n", "For Ben.\n"));
    assert!(says("Sync/desk.json").contains('8') && says("Bible/08 Ruth/Ruth 01.md").contains("whither"));
    assert_eq!(came.joined, 1);
    let now: Vec<Vec<u8>> = a.all().into_values().collect();
    assert!(had.iter().filter(|(n, _)| !n.contains("Sync/desk")).all(|(_, x)| now.contains(x)), "all that was here");
    // a second time, nothing more
    let was = a.all();
    assert_eq!(bring_in(&g.root, &f.root, &Disk::default(), &nobody).unwrap(), Came::default());
    assert!(a.all() == was);
    // and never a folder into itself
    assert_eq!(bring_in(&f.app(), &f.root, &Disk::default(), &nobody), Err(Why::LeftAlone));
    a.over();
    b.over();
}

/// Cut off while another folder comes in: what was here is here, and doing it
/// again finishes it.
#[test]
fn bringing_a_folder_in_can_be_cut_off_anywhere() {
    let mut n = 1;
    loop {
        let (a, b) = (Home::notes_only("cut-here"), Home::notes_only("cut-there"));
        write(&b.usual.join("Bible/43 John/John 03.md"), "---\nbook: John\nchapter: 3\n---\n\n## 3:5\nborn of water\n");
        write(&b.usual.join("My prayers.md"), "For Ben.\n");
        write(&b.usual.join("New.md"), "new\n");
        let disk = Disk { cut_at: Cell::new(Some(n)), ..Disk::default() };
        let had = files(&a.usual);
        let done = bring_in(&b.usual, &a.usual, &disk, &nobody).is_ok();
        let now: Vec<Vec<u8>> = files(&a.usual).into_values().collect();
        assert!(had.values().all(|x| now.contains(x)), "cut at {n}");
        bring_in(&b.usual, &a.usual, &Disk::default(), &nobody).unwrap();
        let john = bible_core::notes::NotesStore::new(&a.usual).load("John", 3);
        assert!(john.notes.len() == 2 && a.usual.join("My prayers (2).md").exists() && a.usual.join("New.md").exists(), "cut at {n}");
        a.over();
        b.over();
        if done && !disk.dead.get() {
            break;
        }
        n += 1;
    }
    assert!(n > 10, "{n}");
}

#[test]
fn another_folder_chosen_has_everything_and_the_one_before_stays() {
    let h = Home::heavy("chosen");
    let f = h.go(&Disk::default()).unwrap();
    let (before, was) = (h.as_0_25(), files(&f.root));
    let to = h.dir.join("Nextcloud/Bible Notes");
    std::fs::create_dir_all(&to).unwrap();
    let (new, _) = change_folder(&h.old, &f, &to, &h.me, &Disk::default(), &nobody).unwrap();
    assert!(files(&f.root) == was);
    let now = files(&to);
    assert!(was.iter().filter(|(n, _)| !n.contains("/Cache/")).all(|(n, b)| now.get(n) == Some(b)));
    assert_eq!(h.look(), Found::In(new.clone()));
    assert!(!left_over(&h.old, &new));
    // 0.25 goes along (what's worked out again aside)
    for (was, is) in before.iter().zip(h.as_0_25()).filter(|(w, _)| !w.keys().any(|k| k.starts_with("crossrefs"))) {
        assert!(was.iter().all(|(n, b)| is.get(n) == Some(b)));
    }
    // cut off anywhere, it's in the one or the other
    for n in 1.. {
        let too = h.dir.join(format!("Third {n}"));
        std::fs::create_dir_all(&too).unwrap();
        let disk = Disk { cut_at: Cell::new(Some(n)), ..Disk::default() };
        let got = change_folder(&h.old, &new, &too, &h.me, &disk, &nobody);
        let Found::In(at) = h.look() else { panic!("cut at {n}") };
        assert!(at.root == to || at.root == too, "cut at {n}");
        assert!(at.mine().join("config.json").exists() && at.root.join("My prayers.md").exists(), "cut at {n}");
        change_folder(&h.old, &Folder { root: too, computer: new.computer.clone() }, &to, &h.me, &Disk::default(), &nobody).ok();
        let _ = std::fs::remove_file(&h.old.config);
        std::os::unix::fs::symlink(new.mine(), &h.old.config).unwrap();
        if got.is_ok() {
            break;
        }
    }
    h.over();
}

/// Its drive is lost, or the folder was moved by hand: the app is led to where
/// it is now, or begins another, and the one it was is never written to.
#[test]
fn a_folder_that_s_gone_is_found_again_or_another_begun() {
    let h = Home::heavy("gone");
    let f = h.go(&Disk::default()).unwrap();
    let moved = h.dir.join("Nextcloud/My Bible");
    std::fs::create_dir_all(moved.parent().unwrap()).unwrap();
    std::fs::rename(&h.usual, &moved).unwrap();
    let Found::Gone(gone) = h.look() else { panic!() };
    let new = lead_to(&h.old, &gone, &moved, &h.me, &Disk::default()).unwrap();
    assert_eq!((new.root.as_path(), &new.computer), (moved.as_path(), &f.computer));
    assert_eq!(h.look(), Found::In(new.clone()));
    assert!(h.old.data.join("themes/hope.json").exists() && h.old.data.join("stories/en/01.md").exists(), "0.25 too");
    assert_eq!(chosen_since(&new), None, "the settings say where it is");
    assert!(!h.usual.exists());
    // without it
    let away = h.dir.join("away");
    std::fs::rename(&moved, &away).unwrap();
    let was = files(&away);
    let Found::Gone(gone) = h.look() else { panic!() };
    let other = lead_to(&h.old, &gone, &h.usual, &h.me, &Disk::default()).unwrap();
    assert_eq!(h.look(), Found::In(other.clone()));
    assert!(other.identity().unwrap().done && !moved.exists());
    write(&h.usual.join("New.md"), "since\n");
    // the drive's back: the two come together
    bring_in(&away, &h.usual, &Disk::default(), &nobody).unwrap();
    assert!(files(&away) == was);
    assert!(h.usual.join("My prayers.md").exists() && h.usual.join("New.md").exists() && h.usual.join("Themes/hope.json").exists());
    h.over();
}

/// 0.25 was told to keep notes in another folder since: that's the one.
#[test]
fn a_folder_chosen_in_0_25_since_is_noticed() {
    let h = Home::notes_only("since");
    let f = h.go(&Disk::default()).unwrap();
    assert_eq!(chosen_since(&f), None);
    let to = h.dir.join("Other");
    std::fs::create_dir_all(&to).unwrap();
    h.settings(&to, "");
    assert_eq!(chosen_since(&f), Some(to.clone()));
    let (new, _) = change_folder(&h.old, &f, &to, &h.me, &Disk::default(), &nobody).unwrap();
    assert_eq!((h.look(), chosen_since(&new)), (Found::In(new.clone()), None));
    h.over();
}
