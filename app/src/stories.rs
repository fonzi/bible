//! Open Bible Stories, by unfoldingWord: fifty stories in words and pictures,
//! CC BY-SA 4.0. Getting them, keeping them and reading them; the page is
//! `children`.

use bible_core::{refs, Ref};
use bible_sword::install;
use std::io::Read;
use std::path::PathBuf;

/// Their version 9, which doesn't change.
const TEXT: &str = "https://git.door43.org/unfoldingWord/en_obs/archive/v9.zip";
const PICTURES: &str = "https://cdn.door43.org/obs/jpg/360px";
/// The same pictures, in unfoldingWord's own app.
const PICTURES_TOO: &str = "https://raw.githubusercontent.com/unfoldingWord/obs-app/085c11a03e24eab8f930f87bca2f6f6def1c4f23/assets/obs-images";
const HEARD: &str = "https://cdn.door43.org/en/obs/v4/64kbps";
pub const READER: &str = "Steve Lossing";
pub const CREDIT: &str = "Open Bible Stories, by unfoldingWord. Pictures © Sweet Publishing. CC BY-SA 4.0";
pub const SITE: &str = "https://www.openbiblestories.org";
/// How large the words and pictures are together.
pub const BYTES: u64 = 30_500_000;

pub const TITLES: [&str; 50] = [
    "The Creation", "Sin Enters the World", "The Flood", "God’s Covenant with Abraham", "The Son of Promise", "God Provides for Isaac", "God Blesses Jacob", "God Saves Joseph and His Family", "God Calls Moses", "The Ten Plagues",
    "The Passover", "The Exodus", "God’s Covenant with Israel", "Wandering in the Wilderness", "The Promised Land", "The Deliverers", "God’s Covenant with David", "The Divided Kingdom", "The Prophets", "The Exile and Return",
    "God Promises the Messiah", "The Birth of John", "The Birth of Jesus", "John Baptizes Jesus", "Satan Tempts Jesus", "Jesus Starts His Ministry", "The Story of the Good Samaritan", "The Rich Young Ruler", "The Story of the Unmerciful Servant", "Jesus Feeds Thousands of People",
    "Jesus Walks on Water", "Jesus Heals a Demon-Possessed Man & a Sick Woman", "The Story of the Farmer", "Jesus Teaches Other Stories", "The Story of the Compassionate Father", "The Transfiguration", "Jesus Raises Lazarus from the Dead", "Jesus Is Betrayed", "Jesus Is Put on Trial", "Jesus Is Crucified",
    "God Raises Jesus from the Dead", "Jesus Returns to Heaven", "The Church Begins", "Peter and John Heal a Beggar", "Stephen and Philip", "Saul Becomes a Follower of Jesus", "Paul and Silas in Philippi", "Jesus Is the Promised Messiah", "God’s New Covenant", "Jesus Returns",
];

#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    /// "obs-en-01-01.jpg"
    pub picture: String,
    pub words: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Story {
    pub number: usize,
    pub title: String,
    pub pages: Vec<Page>,
    /// "Genesis 1-2", as they say it
    pub from: String,
}

impl Story {
    /// Where to read of it in the Bible: the first passage it names.
    pub fn starts(&self) -> Option<Ref> {
        let first = self.from.split(';').next()?;
        // "Genesis 1-2": the first chapter
        refs::parse(first.split(['-', '–']).next()?.trim())
    }

    /// Which page is being read, this far through a recording: by how much
    /// of the story's words come before it.
    pub fn page_at(&self, part: f64) -> usize {
        let all: usize = self.pages.iter().map(|p| p.words.chars().count()).sum();
        let mut before = 0;
        for (i, p) in self.pages.iter().enumerate() {
            before += p.words.chars().count();
            if (before as f64) > part * all as f64 {
                return i;
            }
        }
        self.pages.len().saturating_sub(1)
    }
}

/// A story's own file: a heading, then a picture and its words by turns, and
/// where in the Bible it's from.
pub fn parse(number: usize, text: &str) -> Option<Story> {
    let mut s = Story { number, title: String::new(), pages: vec![], from: String::new() };
    for part in text.replace("\r\n", "\n").split("\n\n").map(str::trim).filter(|p| !p.is_empty()) {
        let plain = || part.replace(['*', '\\'], "").replace('\n', " ").trim().to_string();
        if let Some(t) = part.strip_prefix('#') {
            let t = t.trim_start_matches('#').trim();
            s.title = t.split_once(". ").map_or(t, |(_, t)| t).to_string();
        } else if part.starts_with("![") {
            let file = part.split_once("](").and_then(|(_, r)| r.split([')', '?']).next()).and_then(|u| u.rsplit('/').next())?;
            // (a name from outside becomes a file here: only their own kind)
            let ok = file.starts_with("obs-en-") && file.ends_with(".jpg") && file.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.');
            s.pages.push(Page { picture: if ok { file.to_string() } else { String::new() }, words: String::new() });
        } else if part.starts_with('_') && part.ends_with('_') && !s.pages.is_empty() {
            let t = plain().trim_matches('_').to_string();
            s.from = t.split_once(": ").map_or(t.as_str(), |(_, r)| r).trim().replace('-', "–");
        } else if let Some(p) = s.pages.last_mut() {
            if !p.words.is_empty() {
                p.words.push(' ');
            }
            p.words.push_str(&plain().replace('_', ""));
        }
    }
    (!s.title.is_empty() && !s.pages.is_empty()).then_some(s)
}

pub fn dir() -> PathBuf {
    crate::folder::stories()
}

fn words_of(n: usize) -> PathBuf {
    dir().join(format!("{n:02}.{}", crate::folder::story_ending()))
}

pub fn picture(file: &str) -> PathBuf {
    dir().join("pictures").join(file)
}

pub fn heard(n: usize) -> PathBuf {
    dir().join("read").join(format!("en_obs_{n:02}_64kbps.mp3"))
}

pub fn load(n: usize) -> Option<Story> {
    parse(n, &std::fs::read_to_string(words_of(n)).ok()?)
}

/// Whether the words are here: the pictures may still be on their way.
pub fn have() -> bool {
    (1..=TITLES.len()).all(|n| words_of(n).exists())
}

pub fn on_disk() -> u64 {
    fn of(d: &std::path::Path) -> u64 {
        std::fs::read_dir(d).map(|r| r.flatten().map(|e| if e.path().is_dir() { of(&e.path()) } else { e.metadata().map_or(0, |m| m.len()) }).sum()).unwrap_or(0)
    }
    of(&dir())
}

pub fn remove() -> std::io::Result<()> {
    std::fs::remove_dir_all(dir())?;
    // (the folders stay: 0.25 has links to them, and can't fill what's gone)
    std::fs::create_dir_all(dir().join("pictures"))?;
    std::fs::create_dir_all(dir().join("read"))
}

/// One recording goes; the words and pictures stay.
pub fn remove_heard(n: usize) -> std::io::Result<()> {
    std::fs::remove_file(heard(n))
}

/// The children's own Bible: in Basic English.
pub const EASY: &str = "BBE";
pub const EASY_BYTES: u64 = 1_550_000;

/// Gets it from CrossWire, like any other work.
pub fn get_easy() -> Result<(), String> {
    let src = install::default_sources().into_iter().next().ok_or("no source")?;
    let all = install::fetch_catalogue(&src).map_err(|e| e.to_string())?;
    let m = all.iter().find(|m| m.name() == EASY).ok_or_else(|| format!("{EASY} isn't in the catalogue"))?;
    install::install(m, |_, _| {}).map(|_| ()).map_err(|e| e.to_string())
}

/// The stories out of the archive: all fifty, or none.
fn unpack(zip: &[u8]) -> Result<Vec<(usize, String)>, String> {
    let mut ar = zip::ZipArchive::new(std::io::Cursor::new(zip)).map_err(|e| e.to_string())?;
    let mut out = vec![];
    for i in 0..ar.len() {
        let mut f = ar.by_index(i).map_err(|e| e.to_string())?;
        let name = f.name().map_err(|e| e.to_string())?.into_owned();
        let Some(n) = name.rsplit_once("content/").and_then(|(_, f)| f.strip_suffix(".md")).and_then(|n| n.parse::<usize>().ok()) else { continue };
        if !(1..=TITLES.len()).contains(&n) {
            continue;
        }
        let mut text = String::new();
        f.by_ref().take(1_000_000).read_to_string(&mut text).map_err(|e| e.to_string())?;
        parse(n, &text).ok_or_else(|| format!("story {n} couldn't be read"))?;
        out.push((n, text));
    }
    if out.len() != TITLES.len() {
        return Err(format!("{} of {} stories came", out.len(), TITLES.len()));
    }
    Ok(out)
}

/// Gets the words, then every picture that isn't here yet. Stopped on the
/// way, what came stays, and the next time goes on from there.
pub fn fetch() -> Result<(), String> {
    if !have() {
        let zip = install::get_bytes(TEXT).map_err(|e| e.to_string())?.ok_or("Not found: the stories")?;
        std::fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
        for (n, text) in unpack(&zip)? {
            std::fs::write(words_of(n), text).map_err(|e| e.to_string())?;
        }
    }
    let want = in_order((1..=TITLES.len()).filter_map(load).collect());
    for (i, p) in want.iter().enumerate() {
        crate::jobs::parts(i as u64, want.len() as u64);
        let to = picture(p);
        if to.exists() {
            continue;
        }
        let one = |base: &str| install::download_file(&format!("{base}/{p}"), &to, &mut |_, _| {}).map_err(|e| e.to_string());
        match one(PICTURES) {
            Err(e) if !crate::jobs::is_stopped(&e) && !install::is_offline() => one(PICTURES_TOO)?,
            r => r?,
        };
    }
    Ok(())
}

/// Every picture there is to get, each story's first one before the rest:
/// those are the covers in the list.
fn in_order(all: Vec<Story>) -> Vec<String> {
    let mut pages: Vec<(usize, String)> = all.into_iter().flat_map(|s| s.pages.into_iter().enumerate()).map(|(i, p)| (i.min(1), p.picture)).filter(|(_, p)| !p.is_empty()).collect();
    pages.sort_by_key(|(i, _)| *i);
    pages.into_iter().map(|(_, p)| p).collect()
}

/// The whole of what's wanted is here.
pub fn whole() -> bool {
    have() && (1..=TITLES.len()).filter_map(load).flat_map(|s| s.pages).all(|p| p.picture.is_empty() || picture(&p.picture).exists())
}

pub fn fetch_heard(n: usize) -> Result<PathBuf, String> {
    let to = heard(n);
    if !to.exists() {
        install::download_file(&format!("{HEARD}/en_obs_{n:02}_64kbps.mp3"), &to, &mut |_, _| {}).map_err(|e| e.to_string())?;
    }
    Ok(to)
}

/// A made-up story in their format, for tests: none of their words.
#[cfg(test)]
pub fn sample(n: usize) -> String {
    format!("# {n}. {}\n\n![OBS Image](https://cdn.door43.org/obs/jpg/360px/obs-en-{n:02}-01.jpg)\n\nThe first page of **story** {n}.\n\n![OBS Image](https://cdn.door43.org/obs/jpg/360px/obs-en-{n:02}-02.jpg)\n\nThe second page, which is a good deal longer than the first page is.\n\n_A Bible story from: Genesis 1-2; John 1:1-3_", TITLES[n - 1])
}

#[cfg(test)]
pub fn put_samples() {
    std::fs::create_dir_all(dir().join("pictures")).unwrap();
    for n in 1..=TITLES.len() {
        std::fs::write(words_of(n), sample(n)).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn a_story_is_read_from_its_file() {
        let s = parse(3, &sample(3)).unwrap();
        assert_eq!((s.title.as_str(), s.pages.len()), ("The Flood", 2));
        assert_eq!(s.pages[0], Page { picture: "obs-en-03-01.jpg".into(), words: "The first page of story 3.".into() });
        assert_eq!(s.from, "Genesis 1–2; John 1:1–3");
        assert_eq!(s.starts().unwrap().to_string(), "Genesis 1");
        assert_eq!((s.page_at(0.0), s.page_at(0.2), s.page_at(0.6), s.page_at(1.0)), (0, 0, 1, 1));
        let verses = Story { from: "Matthew 4:1-11; Mark 1:12-13".into(), ..s.clone() };
        assert_eq!(verses.starts().unwrap().to_string(), "Matthew 4:1");
        assert!(parse(1, "nothing here").is_none());
        // a picture's name can't lead out of its folder
        let bad = parse(1, "# 1. X\n\n![OBS Image](https://x/..%2f..%2fetc.jpg)\n\nWords.").unwrap();
        assert_eq!(bad.pages[0].picture, "");
    }

    #[test]
    fn the_covers_come_first() {
        let all: Vec<Story> = (1..=3).map(|n| parse(n, &sample(n)).unwrap()).collect();
        assert_eq!(in_order(all), [1, 2, 3].map(|n| format!("obs-en-{n:02}-01.jpg")).into_iter().chain([1, 2, 3].map(|n| format!("obs-en-{n:02}-02.jpg"))).collect::<Vec<_>>());
    }

    #[test]
    fn the_archive_gives_all_fifty_or_none() {
        let pack = |last: usize| {
            let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
            let o = zip::write::SimpleFileOptions::default();
            z.start_file("en_obs/content/front/intro.md", o).unwrap();
            z.write_all(b"# not a story").unwrap();
            for n in 1..=last {
                z.start_file(format!("en_obs/content/{n:02}.md"), o).unwrap();
                z.write_all(sample(n).as_bytes()).unwrap();
            }
            z.finish().unwrap().into_inner()
        };
        assert_eq!(unpack(&pack(50)).unwrap().len(), 50);
        assert_eq!(unpack(&pack(49)).unwrap_err(), "49 of 50 stories came");
        assert!(unpack(b"<html>go away</html>").is_err());
    }
}
