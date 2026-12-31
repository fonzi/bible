//! Xiphos and BibleTime, the Linux Bible apps built on SWORD. What people
//! wrote in them:
//!
//! - personal commentaries: SWORD modules of their own (ModDrv=RawFiles),
//!   one note per verse, in ~/.sword;
//! - prayer lists and journals: general books of their own (RawGenBook,
//!   GSType=PrayerList), in ~/.sword;
//! - verse annotations: `<markedverse label="KJV Gen.1.1" list="…"/>` in
//!   ~/.config/xiphos/settings.xml (~/.xiphos before Xiphos 4.1);
//! - bookmarks in folders: ~/.config/xiphos/bookmarks/bookmarks.xml, and
//!   BibleTime's in ~/.bibletime/bookmarks.xml (the same "SwordBookmarks");
//! - StudyPad documents: HTML ".pad" files, in the folder its settings name
//!   (the home folder unless changed).
//!
//! Each is one `Found`: a module by its ".conf" file. The safe copy takes a
//! module's ".conf" and its data folder together (see `copy_module`).

use crate::{Error, Found, Kind, Program, Result, TopicNote, VerseNote};
use bible_sword::conf::Conf;
use std::path::{Path, PathBuf};

/// What a file of Xiphos's is, by its name alone (identify() reads it to be
/// sure): (kind, locked).
pub fn by_name(path: &Path) -> Option<(Kind, bool)> {
    let name = path.file_name()?.to_str()?;
    let low = name.to_ascii_lowercase();
    Some(match low.as_str() {
        // (a second copy of the same name is "bookmarks (2).xml")
        _ if low.starts_with("settings") && low.ends_with(".xml") => (Kind::StudyNotes, false),
        _ if low.starts_with("bookmarks") && low.ends_with(".xml") => (Kind::VerseList, false),
        _ if low.ends_with(".pad") && low != "template.pad" => (Kind::TopicNotes, false),
        _ if low.ends_with(".conf") => (Kind::Other, false),
        _ => return None,
    })
}

/// The folders Xiphos keeps things in, under a home folder.
pub fn folders(home: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    for d in [home.join(".config/xiphos"), home.join(".xiphos")] {
        if d.is_dir() {
            out.push(d.join("bookmarks"));
            out.push(d);
        }
    }
    out.push(home.join(".bibletime"));
    out.retain(|d| d.is_dir());
    out
}

/// Everything of the person's own in Xiphos's folders and ~/.sword.
pub fn find(home: &Path) -> Vec<Found> {
    let mut files = vec![];
    let list = |d: &Path| -> Vec<PathBuf> { std::fs::read_dir(d).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect()).unwrap_or_default() };
    for d in folders(home) {
        files.extend(list(&d));
        // StudyPad documents, in the folder its settings name
        if let Some(pads) = studypad_folder(&d.join("settings.xml")) {
            files.extend(list(&pads).into_iter().filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pad"))));
        }
    }
    files.extend(list(&home.join(".sword/mods.d")));
    let mut seen = std::collections::HashSet::new();
    files.into_iter().filter(|p| seen.insert(p.clone())).filter_map(|p| identify(&p)).collect()
}

/// BibleTime starts its file with a <!DOCTYPE>.
/// (nothing outside the file is ever read: there's no resolver)
fn xml<'a>() -> roxmltree::ParsingOptions<'a> {
    roxmltree::ParsingOptions { allow_dtd: true, nodes_limit: 2_000_000, entity_resolver: None }
}

fn studypad_folder(settings: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(settings).ok()?;
    let doc = roxmltree::Document::parse_with_options(&text, xml()).ok()?;
    let dir = doc.descendants().find(|n| n.has_tag_name("studypad"))?.children().find(|n| n.has_tag_name("directory"))?.text()?.trim().to_string();
    let p = PathBuf::from(dir);
    p.is_dir().then_some(p)
}

/// A module's settings, and the library folder it's in (the one with mods.d).
fn module(conf_path: &Path) -> Option<(Conf, PathBuf)> {
    let text = std::fs::read(conf_path).ok()?;
    let conf = Conf::parse(&bible_sword::conf::decode(&text))?;
    let root = conf_path.parent()?.parent()?.to_path_buf();
    Some((conf, root))
}

/// Which of the person's own a module is: a personal commentary, a prayer
/// list or a journal; None for any other module.
fn own_kind(conf: &Conf) -> Option<Kind> {
    let drv = conf.get_or("ModDrv", "").to_ascii_lowercase();
    if drv == "rawfiles" {
        return Some(Kind::StudyNotes);
    }
    if drv == "rawgenbook" && conf.get("GSType").is_some_and(|t| t.eq_ignore_ascii_case("PrayerList")) {
        let said = format!("{} {}", conf.name, conf.get_or("Description", "")).to_lowercase();
        return Some(if said.contains("journal") || said.contains("diary") { Kind::Journal } else { Kind::PrayerList });
    }
    None
}

/// Look at one of Xiphos's files.
pub fn identify(path: &Path) -> Option<Found> {
    let (kind, _) = by_name(path)?;
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
    // BibleTime keeps its bookmarks in ~/.bibletime
    let bibletime = path.parent().and_then(|p| p.file_name()).is_some_and(|n| n == ".bibletime" || n == "Bibletime");
    let program = if bibletime { Program::BibleTime } else { Program::Xiphos };
    let mut f = Found { path: path.to_path_buf(), program, kind, title: stem, locked: false, count: 0 };
    match kind {
        Kind::StudyNotes => {
            f.title = "Verse annotations".into();
            f.count = annotations(path).ok()?.len();
        }
        Kind::VerseList => {
            f.title = "Bookmarks".into();
            f.count = bookmarks(path).ok()?.iter().map(|(_, b)| b.len()).sum();
        }
        Kind::TopicNotes => {
            let text = std::fs::read_to_string(path).ok()?;
            if text.trim().is_empty() {
                return None;
            }
            f.count = 1;
        }
        _ => {
            let (conf, root) = module(path)?;
            f.kind = own_kind(&conf)?;
            f.title = conf.get("Description").filter(|d| !d.trim().is_empty()).unwrap_or(&conf.name).to_string();
            if f.kind == Kind::StudyNotes {
                // a personal commentary: Xiphos's or BibleTime's, they share ~/.sword
                f.program = Program::Sword;
            }
            let m = bible_sword::Module::open(conf, &root, true);
            f.count = match f.kind {
                Kind::StudyNotes => commentary(&m).len(),
                _ => m.genbook().map(|b| (1..b.nodes.len()).filter(|&i| b.text(i).is_some_and(|t| !plain(&t).is_empty())).count()).unwrap_or(0),
            };
        }
    }
    (f.count > 0).then_some(f)
}

fn plain(html: &str) -> String {
    crate::html::to_markdown(html).trim().to_string()
}

/// The verse notes of a personal commentary.
fn commentary(m: &bible_sword::Module) -> Vec<VerseNote> {
    let mut out = vec![];
    for b in &m.versification().books {
        // chapter 0 is the book's own note, and verse 0 the chapter's
        for c in 0..=b.chapters() {
            for v in 0..=(if c == 0 { 0 } else { b.verse_count(c) }) {
                if let Some(raw) = m.raw_entry(&b.osis, c, v) {
                    let text = crate::note_markdown(&raw);
                    if !text.trim().is_empty() {
                        out.push(VerseNote { book: b.osis.clone(), chapter: c, verse: v, to_verse: 0, text });
                    }
                }
            }
        }
    }
    out
}

/// Xiphos's annotations on verses: (verse, note). A verse marked without a
/// note ("user content") has nothing to bring over and is left out.
fn annotations(settings: &Path) -> Result<Vec<VerseNote>> {
    let text = std::fs::read_to_string(settings)?;
    let doc = roxmltree::Document::parse_with_options(&text, xml()).map_err(|_| Error::Unknown)?;
    if !doc.root_element().has_tag_name("Xiphos") {
        return Err(Error::Unknown);
    }
    let mut out = vec![];
    for n in doc.descendants().filter(|n| n.has_tag_name("markedverse")) {
        let (Some(label), Some(note)) = (n.attribute("label"), n.attribute("list")) else { continue };
        if note.trim().is_empty() || note.trim().eq_ignore_ascii_case("user content") {
            continue;
        }
        // "KJV Gen.1.1": the Bible it was marked in, then the verse
        let osis = label.split_once(' ').map(|(_, r)| r).unwrap_or(label);
        let Some(r) = bible_core::refs::parse_osis(osis) else { continue };
        out.push(VerseNote { book: r.book.clone(), chapter: r.chapter, verse: r.verse, to_verse: 0, text: note.trim().to_string() });
    }
    Ok(out)
}

/// A folder of bookmarks: ("Personal › Salvation", [(reference, description)]).
type Folder = (String, Vec<(String, String)>);

/// The bookmarks, by folder.
fn bookmarks(path: &Path) -> Result<Vec<Folder>> {
    let text = std::fs::read_to_string(path)?;
    let doc = roxmltree::Document::parse_with_options(&text, xml()).map_err(|_| Error::Unknown)?;
    if !doc.root_element().has_tag_name("SwordBookmarks") {
        return Err(Error::Unknown);
    }
    let mut out = vec![];
    fn folder(n: roxmltree::Node, path: &str, out: &mut Vec<Folder>) {
        let marks: Vec<(String, String)> = n
            .children()
            .filter(|c| c.has_tag_name("Bookmark"))
            .filter_map(|b| {
                let key = b.attribute("key")?.trim().to_string();
                // BibleTime may give a bookmark a title of its own
                let said = b.attribute("title").filter(|t| !t.trim().is_empty()).or(b.attribute("description")).unwrap_or("").trim().to_string();
                (!key.is_empty()).then_some((key, said))
            })
            .collect();
        if !marks.is_empty() {
            out.push((if path.is_empty() { "Bookmarks".to_string() } else { path.to_string() }, marks));
        }
        for f in n.children().filter(|c| c.has_tag_name("Folder")) {
            let name = f.attribute("caption").unwrap_or("Folder").trim();
            let p = if path.is_empty() { name.to_string() } else { format!("{path} › {name}") };
            folder(f, &p, out);
        }
    }
    folder(doc.root_element(), "", &mut out);
    Ok(out)
}

/// The verse notes in a personal commentary or the annotations.
pub fn read_verse_notes(path: &Path) -> Result<Vec<VerseNote>> {
    if path.extension().is_some_and(|e| e == "conf") {
        let (conf, root) = module(path).ok_or(Error::Unknown)?;
        if own_kind(&conf) != Some(Kind::StudyNotes) {
            return Err(Error::Unknown);
        }
        return Ok(commentary(&bible_sword::Module::open(conf, &root, true)));
    }
    annotations(path)
}

/// A StudyPad document, or a prayer list or journal (one note, its
/// sections as headings).
pub fn read_topic_notes(path: &Path) -> Result<Vec<TopicNote>> {
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pad")) {
        let title = crate::copy::own_stem(path);
        let text = crate::note_markdown(&std::fs::read_to_string(path)?);
        return Ok(vec![TopicNote { title, text }]);
    }
    let (conf, root) = module(path).ok_or(Error::Unknown)?;
    if !matches!(own_kind(&conf), Some(Kind::PrayerList | Kind::Journal)) {
        return Err(Error::Unknown);
    }
    let title = conf.get("Description").filter(|d| !d.trim().is_empty()).unwrap_or(&conf.name).to_string();
    let m = bible_sword::Module::open(conf, &root, true);
    let book = m.genbook().ok_or(Error::Unknown)?;
    let mut parts = vec![];
    for i in 1..book.nodes.len() {
        let node = &book.nodes[i];
        let text = book.text(i).map(|t| crate::note_markdown(&t)).unwrap_or_default();
        // a section with nothing in it, or under it, is left out
        let has_words = |j: usize| book.text(j).is_some_and(|t| !plain(&t).is_empty());
        let mut under = vec![i];
        let mut k = 0;
        while k < under.len() {
            under.extend(book.nodes[under[k]].children.iter().copied());
            k += 1;
        }
        if !under.into_iter().any(has_words) {
            continue;
        }
        // "###" for the top sections ("##" reads as a verse heading)
        let level = "#".repeat((node.depth + 2).min(6));
        parts.push(if text.trim().is_empty() { format!("{level} {}", node.name) } else { format!("{level} {}\n\n{}", node.name, text.trim()) });
    }
    Ok(vec![TopicNote { title, text: parts.join("\n\n") }])
}

/// The bookmarks, one verse list per folder.
pub fn read_lists(path: &Path) -> Result<Vec<TopicNote>> {
    if path.extension().is_some_and(|e| e == "conf") {
        return read_topic_notes(path);
    }
    Ok(bookmarks(path)?
        .into_iter()
        .map(|(title, marks)| TopicNote {
            title,
            text: marks
                .iter()
                .map(|(key, said)| if said.is_empty() || said == key { format!("- {key}") } else { format!("- {key}: {said}") })
                .collect::<Vec<_>>()
                .join("\n"),
        })
        .collect())
}

/// The folder a module's data is in, from its ".conf" (never outside its
/// library).
pub fn data_folder(conf_path: &Path) -> Option<PathBuf> {
    let (conf, root) = module(conf_path)?;
    let dp = conf.data_path()?;
    let d = root.join(dp);
    // a general book's DataPath ends with the files' prefix, not a folder
    Some(if d.is_dir() { d } else { d.parent()?.to_path_buf() })
}

/// The safe copy of a module: its ".conf" in `dest/<name>/mods.d/` and its
/// data folder where the ".conf" says, under `dest/<name>/`. Returns the
/// copied ".conf".
pub fn copy_module(conf_path: &Path, dest: &Path) -> std::io::Result<PathBuf> {
    let bad = || std::io::Error::other(format!("{} isn't a module we can copy", conf_path.display()));
    let (conf, root) = module(conf_path).ok_or_else(bad)?;
    let from = data_folder(conf_path).ok_or_else(bad)?;
    let rel = from.strip_prefix(&root).map_err(|_| bad())?.to_path_buf();
    // a name from the file: never one that leads out of the folder
    let name = crate::write::file_name(&conf.name);
    let mut base = dest.join(&name);
    let mut n = 2;
    while base.exists() {
        // the same module copied before: that copy will do
        let had = base.join("mods.d").join(conf_path.file_name().ok_or_else(bad)?);
        if module_print(&had).is_some_and(|p| Some(p) == module_print(conf_path)) {
            return Ok(had);
        }
        base = dest.join(format!("{name} ({n})"));
        n += 1;
    }
    let to_conf = base.join("mods.d").join(conf_path.file_name().ok_or_else(bad)?);
    std::fs::create_dir_all(to_conf.parent().ok_or_else(bad)?)?;
    std::fs::copy(conf_path, &to_conf)?;
    copy_dir(&from, &base.join(rel))?;
    Ok(to_conf)
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)?.flatten() {
        let ft = e.file_type()?;
        if ft.is_symlink() {
            continue;
        }
        let dest = to.join(e.file_name());
        if ft.is_dir() {
            copy_dir(&e.path(), &dest)?;
        } else {
            let n = std::fs::copy(e.path(), &dest)?;
            if n != e.metadata()?.len() {
                return Err(std::io::Error::other(format!("{} was not copied whole", e.path().display())));
            }
        }
    }
    Ok(())
}

/// What tells one module from another: its settings and its data, since two
/// backups of a personal commentary have the same ".conf".
pub fn module_print(conf_path: &Path) -> Option<String> {
    fn walk(d: &Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                walk(&p, out);
            } else {
                out.push(format!("{:?} {}", p.file_name(), crate::places::fingerprint(&p).unwrap_or_default()));
            }
        }
    }
    let mut all = vec![crate::places::fingerprint(conf_path)?];
    walk(&data_folder(conf_path)?, &mut all);
    all[1..].sort();
    Some(format!("{:x}", crate::write::hash(&all.join("\n"))))
}

/// How much a module's data takes.
pub fn module_bytes(conf_path: &Path) -> u64 {
    fn size(d: &Path) -> u64 {
        std::fs::read_dir(d)
            .map(|rd| rd.flatten().map(|e| if e.path().is_dir() { size(&e.path()) } else { e.metadata().map(|m| m.len()).unwrap_or(0) }).sum())
            .unwrap_or(0)
    }
    std::fs::metadata(conf_path).map(|m| m.len()).unwrap_or(0) + data_folder(conf_path).map(|d| size(&d)).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_of_their_own_is_found_and_nothing_else() {
        let d = crate::tests_scratch("xiphos-find");
        let home = d.join("home");
        crate::sample::xiphos(&home);
        // an installed Bible isn't the person's own
        std::fs::write(home.join(".sword/mods.d/kjv.conf"), "[KJV]\nDataPath=./modules/texts/ztext/kjv/\nModDrv=zText\nDescription=King James Version\n").unwrap();
        let found = find(&home);
        let got: Vec<(Kind, &str, usize)> = found.iter().map(|f| (f.kind, f.title.as_str(), f.count)).collect();
        assert!(got.contains(&(Kind::StudyNotes, "Personal Commentary", 3)), "{got:?}");
        assert!(got.contains(&(Kind::StudyNotes, "Verse annotations", 2)), "a verse marked with no note isn't counted: {got:?}");
        assert!(got.contains(&(Kind::PrayerList, "Family prayers", 3)), "{got:?}");
        assert!(got.contains(&(Kind::Journal, "My journal", 1)), "{got:?}");
        assert!(got.contains(&(Kind::VerseList, "Bookmarks", 4)), "{got:?}");
        assert!(got.contains(&(Kind::TopicNotes, "Romans study", 1)), "a StudyPad file in its folder: {got:?}");
        assert!(got.contains(&(Kind::VerseList, "Bookmarks", 2)), "BibleTime's: {got:?}");
        assert_eq!(found.len(), 7, "an installed Bible and the StudyPad template aren't the person's: {got:?}");
        assert!(found.iter().all(|f| !f.locked));
        let program = |t: &str, n: usize| found.iter().find(|f| f.title == t && f.count == n).unwrap().program;
        assert_eq!(program("Personal Commentary", 3), Program::Sword);
        assert_eq!(program("Bookmarks", 2), Program::BibleTime);
        assert_eq!(program("Bookmarks", 4), Program::Xiphos);
        assert_eq!(program("Family prayers", 3), Program::Xiphos);
    }

    #[test]
    fn each_comes_over_as_notes() {
        let d = crate::tests_scratch("xiphos-read");
        let home = d.join("home");
        crate::sample::xiphos(&home);
        let found = find(&home);
        let by = |t: &str| found.iter().find(|f| f.title == t && f.program != Program::BibleTime).unwrap().path.clone();
        let personal = read_verse_notes(&by("Personal Commentary")).unwrap();
        assert_eq!(personal.len(), 3);
        let j316 = personal.iter().find(|n| n.book == "John" && n.chapter == 3 && n.verse == 16).unwrap();
        assert_eq!(j316.text, "Love *first*, then the gift.");
        let marked = read_verse_notes(&by("Verse annotations")).unwrap();
        assert_eq!(marked.iter().map(|n| (n.book.as_str(), n.chapter, n.verse)).collect::<Vec<_>>(), [("Ps", 23, 1), ("Rom", 8, 28)]);
        let prayers = read_topic_notes(&by("Family prayers")).unwrap();
        assert_eq!(prayers[0].title, "Family prayers");
        assert!(prayers[0].text.starts_with("### Growth\n\n**For Growth**"), "{}", prayers[0].text);
        assert!(prayers[0].text.contains("### Health\n\nMum's knee."));
        assert!(!prayers[0].text.contains("Salvation"), "an empty section is left out");
        assert!(prayers[0].text.contains("#### Sam"), "sections keep their outline");
        let lists = read_lists(&by("Bookmarks")).unwrap();
        assert_eq!(lists.iter().map(|l| l.title.as_str()).collect::<Vec<_>>(), ["Bookmarks", "Personal", "Personal › What must I do to be saved?"]);
        assert_eq!(lists[2].text, "- Acts 16:31\n- Rom 10:9: Confess with thy mouth");
        let bt = found.iter().find(|f| f.program == Program::BibleTime).unwrap();
        let bt = read_lists(&bt.path).unwrap();
        assert_eq!(bt[0].title, "Sermon on the mount");
        assert_eq!(bt[0].text, "- Matthew 5:3: Poor in spirit\n- Matthew 6:9");
        let pad = read_topic_notes(&by("Romans study")).unwrap();
        assert!(pad[0].text.contains("**Justified** by faith"), "{}", pad[0].text);
    }

    #[test]
    fn a_module_is_copied_whole_and_reads_the_same() {
        let d = crate::tests_scratch("xiphos-copy");
        let home = d.join("home");
        crate::sample::xiphos(&home);
        for f in find(&home).iter().filter(|f| f.path.extension().is_some_and(|e| e == "conf")) {
            let copy = copy_module(&f.path, &d.join("import/Xiphos")).unwrap();
            assert!(module_bytes(&copy) > 100);
            assert_eq!(module_bytes(&copy), module_bytes(&f.path), "{}", f.title);
            let again = identify(&copy).unwrap();
            assert_eq!((again.kind, again.count, &again.title), (f.kind, f.count, &f.title));
        }
        // the same again: its copy is there already; once it has more in it,
        // the new copy goes beside the old
        let p = find(&home).into_iter().find(|f| f.title == "Personal Commentary").unwrap();
        let to = d.join("import/Xiphos");
        let same = copy_module(&p.path, &to).unwrap();
        assert!(same.starts_with(to.join("Personal")), "{}", same.display());
        std::fs::write(data_folder(&p.path).unwrap().join("9999999"), "more").unwrap();
        let second = copy_module(&p.path, &to).unwrap();
        assert!(second.to_string_lossy().contains("Personal (2)"), "{}", second.display());
    }

    #[test]
    fn files_that_only_look_like_xiphos_s_are_left_alone() {
        let d = crate::tests_scratch("xiphos-not");
        std::fs::write(d.join("settings.xml"), "<Other><markedverse label='KJV Gen.1.1' list='x'/></Other>").unwrap();
        std::fs::write(d.join("bookmarks.xml"), "not xml").unwrap();
        std::fs::write(d.join("empty.pad"), "  ").unwrap();
        std::fs::write(d.join("x.conf"), "[x]\nModDrv=zText\nDataPath=./modules/texts/ztext/x/\n").unwrap();
        for n in ["settings.xml", "bookmarks.xml", "empty.pad", "x.conf"] {
            assert!(identify(&d.join(n)).is_none(), "{n}");
        }
        assert!(by_name(Path::new("template.pad")).is_none());
        assert!(read_verse_notes(&d.join("x.conf")).is_err());
    }
}
