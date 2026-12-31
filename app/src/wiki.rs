//! Full Wikipedia articles for the book introductions: text, links and the
//! article's freely licensed pictures, fetched once on the user's computer and
//! kept for offline reading. Text is CC BY-SA 4.0; each picture keeps its own
//! author and licence from Wikimedia Commons.

use scraper::{ElementRef, Html, Node, Selector};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::io;
use std::path::PathBuf;

const SITE: &str = "https://en.wikipedia.org";

#[derive(Serialize, Deserialize, Clone, Debug)]
pub enum Block {
    Heading { level: u8, text: String },
    /// Pango markup, links kept (they open Wikipedia)
    Para { markup: String },
    Image {
        /// file inside the book's folder
        file: String,
        caption: String,
        artist: String,
        license: String,
        /// the picture's page on Wikimedia Commons
        page: String,
    },
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Article {
    pub title: String,
    pub url: String,
    pub fetched: String,
    pub blocks: Vec<Block>,
    /// which version of its page this is, to know a newer one by (0: not kept)
    #[serde(default)]
    pub rev: u64,
    /// when it was last found to be the newest, if later than `fetched`
    #[serde(default)]
    pub checked: String,
    /// it has pictures that didn't come
    #[serde(default)]
    pub short: bool,
    /// whose it is: "" for Wikipedia
    #[serde(default)]
    pub from: From,
}

/// Where an article comes from. Both are free to keep: Wikipedia by its
/// licence, the 1911 Britannica because its copyright has ended.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
pub enum From {
    #[default]
    Wikipedia,
    Britannica,
}

const EB: &str = "1911 Encyclopædia Britannica/";

impl From {
    fn site(self) -> &'static str {
        match self {
            From::Wikipedia => SITE,
            From::Britannica => "https://en.wikisource.org",
        }
    }
    fn api(self) -> String {
        format!("{}/w/api.php", self.site())
    }
}

pub fn dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("bible-app/wikipedia")
}

fn book_dir(osis: &str) -> PathBuf {
    dir().join(osis)
}

/// The saved article for a book, if it has been downloaded.
pub fn load(osis: &str) -> Option<(Article, PathBuf)> {
    let d = book_dir(osis);
    let text = std::fs::read_to_string(d.join("article.json")).ok()?;
    Some((serde_json::from_str(&text).ok()?, d))
}

/// Fetch with one retry after a pause when Wikipedia is busy or rate-limits.
fn get_retry(url: &str) -> io::Result<Vec<u8>> {
    let mut last = None;
    for attempt in 0..3 {
        if attempt > 0 {
            // rate limited: back off 5 s, then 15 s
            bible_sword::install::pause(std::time::Duration::from_secs([0, 5, 15][attempt as usize]));
        }
        match bible_sword::install::get_bytes(url) {
            Ok(Some(b)) => return Ok(b),
            Ok(None) => return Err(io::Error::new(io::ErrorKind::NotFound, "page not found on Wikipedia")),
            Err(e) => {
                let busy = ["429", "503", "502", "timed out", "reset"].iter().any(|k| e.to_string().contains(k));
                last = Some(e);
                if !busy {
                    break;
                }
            }
        }
    }
    Err(last.unwrap_or_else(|| io::Error::other("download failed")))
}

fn get_json(url: &str) -> io::Result<serde_json::Value> {
    let ask = || -> io::Result<serde_json::Value> { serde_json::from_slice(&get_retry(url)?).map_err(io::Error::other) };
    let mut v = ask()?;
    // "Search is currently too busy. Please try again later."
    for wait in [2, 5] {
        if !v["error"]["info"].as_str().is_some_and(|i| i.contains("busy")) {
            break;
        }
        bible_sword::install::pause(std::time::Duration::from_secs(wait));
        v = ask()?;
    }
    if let Some(info) = v["error"]["info"].as_str() {
        return Err(io::Error::other(format!("Wikipedia says: {info}")));
    }
    Ok(v)
}

/// A short, readable reason for a failed download.
pub fn reason(e: &io::Error) -> String {
    let t = e.to_string();
    if crate::jobs::is_stopped(&t) {
        crate::i18n::t("Stopped")
    } else if t.contains("429") {
        "Wikipedia asked us to slow down; try again in a minute".into()
    } else if t.contains("403") {
        "Wikipedia refused the request (403)".into()
    } else if t.contains("dns") || t.contains("resolve") || t.contains("Connection refused") || t.contains("connect") {
        "no internet connection".into()
    } else if t.contains("timed out") {
        "the connection timed out".into()
    } else {
        t.chars().take(120).collect()
    }
}

/// Begins the folder of an article on a person, beside those on the books.
pub const PERSON: &str = "person-";

/// Where a book's article is kept: Wikipedia's under the book's own name.
pub fn book_key(osis: &str, from: From) -> String {
    match from {
        From::Wikipedia => osis.to_string(),
        From::Britannica => format!("{osis}{BRITANNICA}"),
    }
}

const BRITANNICA: &str = "-britannica";

/// How many books have their article saved.
#[cfg(test)]
pub fn count(from: From) -> usize {
    std::fs::read_dir(dir())
        .map(|r| {
            r.flatten()
                .filter(|e| {
                    let n = e.file_name().to_string_lossy().into_owned();
                    !n.starts_with(PERSON) && !n.starts_with('.') && n.ends_with(BRITANNICA) == (from == From::Britannica) && e.path().join("article.json").exists()
                })
                .count()
        })
        .unwrap_or(0)
}

/// A saved article, as the list of downloads shows it.
pub struct Saved {
    pub key: String,
    pub title: String,
    pub fetched: String,
    pub checked: String,
    pub from: From,
    pub bytes: u64,
}

/// The folders of the saved articles, in order: what changes when one comes
/// or goes.
pub fn have(key: &str) -> bool {
    dir().join(key).join("article.json").exists()
}

pub fn keys() -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir())
        .map(|r| r.flatten().filter(|e| e.path().join("article.json").exists()).map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !n.starts_with('.')).collect())
        .unwrap_or_default();
    v.sort();
    v
}

/// Every saved article, by title.
pub fn all() -> Vec<Saved> {
    // (its words are skipped, not kept)
    #[derive(Deserialize)]
    struct Head {
        title: String,
        #[serde(default)]
        fetched: String,
        #[serde(default)]
        checked: String,
        #[serde(default)]
        from: From,
    }
    let mut v: Vec<Saved> = keys()
        .into_iter()
        .filter_map(|key| {
            let d = book_dir(&key);
            let h: Head = serde_json::from_str(&std::fs::read_to_string(d.join("article.json")).ok()?).ok()?;
            let bytes = std::fs::read_dir(&d).ok()?.flatten().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum();
            Some(Saved { key, title: h.title, fetched: h.fetched, checked: h.checked, from: h.from, bytes })
        })
        .collect();
    v.sort_by_key(|a| a.title.to_lowercase());
    v
}

/// Delete a saved article.
pub fn remove(osis: &str) {
    let _ = std::fs::remove_dir_all(book_dir(osis));
}

/// Sections that are lists of sources rather than reading.
const SKIP: &[&str] = &[
    "See also",
    "References",
    "Notes",
    "Citations",
    "Sources",
    "Bibliography",
    "Further reading",
    "External links",
    "Works cited",
    "Footnotes",
    "Explanatory notes",
    "Commentaries",
    "Cited works",
];

fn esc(t: &str) -> String {
    gtk::glib::markup_escape_text(t).to_string()
}

fn abs_link(href: &str) -> Option<String> {
    if href.starts_with("/wiki/") {
        Some(format!("{SITE}{href}"))
    } else if href.starts_with("//") {
        Some(format!("https:{href}"))
    } else if href.starts_with("http") {
        Some(href.to_string())
    } else {
        None
    }
}

/// Inline HTML to Pango markup, keeping links, bold and italics, dropping
/// footnote markers and edit links.
fn inline(el: ElementRef, out: &mut String) {
    for child in el.children() {
        match child.value() {
            Node::Text(t) => out.push_str(&esc(t)),
            Node::Element(e) => {
                let Some(c) = ElementRef::wrap(child) else { continue };
                let classes: Vec<&str> = e.classes().collect();
                let name = e.name();
                if matches!(name, "sup" | "style" | "script" | "link" | "meta")
                    && (name != "sup" || classes.iter().any(|c| *c == "reference" || *c == "noprint"))
                {
                    continue;
                }
                if classes.iter().any(|c| matches!(*c, "mw-editsection" | "noprint" | "reference" | "mw-ref" | "error")) {
                    continue;
                }
                match name {
                    "b" | "strong" => {
                        out.push_str("<b>");
                        inline(c, out);
                        out.push_str("</b>");
                    }
                    "i" | "em" | "cite" => {
                        out.push_str("<i>");
                        inline(c, out);
                        out.push_str("</i>");
                    }
                    "a" => {
                        let href = e.attr("href").and_then(abs_link);
                        match href {
                            Some(h) if !h.contains("action=edit") => {
                                out.push_str(&format!("<a href=\"{}\">", esc(&h)));
                                inline(c, out);
                                out.push_str("</a>");
                            }
                            _ => inline(c, out),
                        }
                    }
                    "br" => out.push('\n'),
                    "sub" => {
                        out.push_str("<sub>");
                        inline(c, out);
                        out.push_str("</sub>");
                    }
                    "sup" => {
                        out.push_str("<sup>");
                        inline(c, out);
                        out.push_str("</sup>");
                    }
                    _ => inline(c, out),
                }
            }
            _ => {}
        }
    }
}

fn markup_of(el: ElementRef) -> String {
    let mut s = String::new();
    inline(el, &mut s);
    // tidy whitespace
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    s.replace(" ,", ",").replace(" .", ".").trim().to_string()
}

fn plain(el: ElementRef) -> String {
    el.text().collect::<Vec<_>>().join("").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A picture found in the article: (File: title, caption markup).
struct Found {
    file: String,
    caption: String,
}

/// What's in an article, in order. The old Britannica sets whole sections in
/// smaller type, in a plain box round their paragraphs: those are opened.
fn opened(root: ElementRef, boxes: bool) -> Vec<ElementRef> {
    let mut out = vec![];
    for el in root.children().filter_map(ElementRef::wrap) {
        let picture = el.value().classes().any(|c| matches!(c, "thumb" | "tmulti" | "tright" | "tleft" | "mw-heading" | "ws-noexport"));
        if boxes && matches!(el.value().name(), "div" | "section") && !picture {
            out.extend(opened(el, true));
        } else {
            out.push(el);
        }
    }
    out
}

/// Turn the article HTML into blocks; pictures are recorded by file name and
/// filled in after their licences are checked.
fn parse(html: &str) -> (Vec<Block>, Vec<(usize, Found)>) {
    let doc = Html::parse_fragment(html);
    // (the old Britannica's page has its text in a box of its own, after
    // the site's heading)
    let root_sel = Selector::parse(".mw-parser-output").unwrap();
    let text_sel = Selector::parse(".prp-pages-output").unwrap();
    let root = doc
        .select(&text_sel)
        .next()
        .or_else(|| doc.select(&root_sel).next())
        .unwrap_or_else(|| doc.root_element());
    let img_link = Selector::parse("a[href^=\"/wiki/File:\"]").unwrap();
    let caption_sel = Selector::parse("figcaption, .thumbcaption, .infobox-caption").unwrap();
    let li_sel = Selector::parse(":scope > li").unwrap();
    let mut blocks: Vec<Block> = vec![];
    let mut pics: Vec<(usize, Found)> = vec![];
    let mut skipping = false;
    let seen = std::cell::RefCell::new(std::collections::HashSet::new());
    let add_large = |blocks: &Vec<Block>, pics: &mut Vec<(usize, Found)>, files: Vec<String>, caption: String| {
        for file in files {
            if seen.borrow_mut().insert(file.clone()) {
                pics.push((blocks.len(), Found { file, caption: caption.clone() }));
            }
        }
    };
    let add_pic = |blocks: &mut Vec<Block>, pics: &mut Vec<(usize, Found)>, el: ElementRef| {
        if let Some(a) = el.select(&img_link).next() {
            let file = a.value().attr("href").unwrap_or("").trim_start_matches("/wiki/").to_string();
            let file = urlencoding::decode(&file).map(|s| s.into_owned()).unwrap_or(file);
            if seen.borrow_mut().insert(file.clone()) {
                let caption = el.select(&caption_sel).next().map(markup_of).unwrap_or_default();
                pics.push((blocks.len(), Found { file, caption }));
            }
        }
    };
    let old = root.value().classes().any(|c| c == "prp-pages-output");
    // the old Britannica sets its pictures in plain tables, or in a paragraph,
    // with what they show beside them. (A letter drawn as a picture is small)
    let large = |el: ElementRef| -> Vec<String> {
        el.select(&img_link)
            .filter(|a| a.children().filter_map(ElementRef::wrap).any(|i| i.value().name() == "img" && i.value().attr("width").and_then(|w| w.parse::<u32>().ok()).is_some_and(|w| w >= 120)))
            .filter_map(|a| a.value().attr("href").map(|h| h.trim_start_matches("/wiki/").to_string()))
            .map(|f| urlencoding::decode(&f).map(|s| s.into_owned()).unwrap_or(f))
            .collect()
    };
    for el in opened(root, old) {
        let name = el.value().name();
        let classes: Vec<&str> = el.value().classes().collect();
        // headings: <h2> or <div class="mw-heading"><h2>
        let heading = if matches!(name, "h2" | "h3" | "h4") {
            Some((name[1..].parse::<u8>().unwrap_or(2), plain(el)))
        } else if classes.contains(&"mw-heading") {
            el.children()
                .filter_map(ElementRef::wrap)
                .find(|h| matches!(h.value().name(), "h2" | "h3" | "h4"))
                .map(|h| (h.value().name()[1..].parse::<u8>().unwrap_or(2), plain(h)))
        } else {
            None
        };
        if let Some((level, text)) = heading {
            if level == 2 {
                skipping = SKIP.iter().any(|s| text.eq_ignore_ascii_case(s));
            }
            if !skipping {
                blocks.push(Block::Heading { level, text });
            }
            continue;
        }
        if skipping {
            continue;
        }
        match name {
            "p" => {
                let m = markup_of(el);
                // (a paragraph that's only a picture has no words)
                if !m.is_empty() && !plain(el).is_empty() {
                    blocks.push(Block::Para { markup: m });
                }
                if old {
                    add_large(&blocks, &mut pics, large(el), String::new());
                }
            }
            "ul" | "ol" => {
                if classes.iter().any(|c| matches!(*c, "gallery")) {
                    for li in el.select(&li_sel) {
                        add_pic(&mut blocks, &mut pics, li);
                    }
                    continue;
                }
                for (i, li) in el.select(&li_sel).enumerate() {
                    let m = markup_of(li);
                    if !m.is_empty() {
                        let bullet = if name == "ol" { format!("{}.", i + 1) } else { "•".into() };
                        blocks.push(Block::Para { markup: format!("{bullet} {m}") });
                    }
                }
            }
            "blockquote" => {
                let m = markup_of(el);
                if !m.is_empty() {
                    blocks.push(Block::Para { markup: format!("<i>{m}</i>") });
                }
            }
            "figure" => add_pic(&mut blocks, &mut pics, el),
            "table" if classes.iter().any(|c| c.starts_with("infobox")) => {
                add_pic(&mut blocks, &mut pics, el)
            }
            "div" if classes.iter().any(|c| matches!(*c, "thumb" | "tmulti" | "tright" | "tleft")) => {
                add_pic(&mut blocks, &mut pics, el)
            }
            _ if old => {
                let files = large(el);
                let says = plain(el);
                let caption = if files.len() == 1 && says.chars().count() <= 240 { esc(&says) } else { String::new() };
                add_large(&blocks, &mut pics, files, caption);
            }
            _ => {}
        }
    }
    (blocks, pics)
}

pub fn strip_tags(html: &str) -> String {
    let frag = Html::parse_fragment(html);
    frag.root_element()
        .text()
        .collect::<Vec<_>>()
        .join("")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// How far a download is: its text here or not, and its pictures.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Progress {
    pub text: bool,
    pub done: usize,
    pub pictures: usize,
}

static GOING: std::sync::Mutex<std::collections::BTreeMap<String, Progress>> = std::sync::Mutex::new(std::collections::BTreeMap::new());

/// The download of this article that's running now, if one is.
pub fn going(osis: &str) -> Option<Progress> {
    GOING.lock().unwrap_or_else(|e| e.into_inner()).get(osis).copied()
}

fn tell(osis: &str, p: Progress) {
    if p.pictures > 0 {
        crate::jobs::parts(p.done as u64, p.pictures as u64);
    }
    GOING.lock().unwrap_or_else(|e| e.into_inner()).insert(osis.to_string(), p);
}

#[cfg(test)]
pub fn pretend(osis: &str, p: Option<Progress>) {
    match p {
        Some(p) => tell(osis, p),
        None => {
            GOING.lock().unwrap().remove(osis);
        }
    }
}

/// Its words, while the pictures are still coming.
pub fn load_text(osis: &str) -> Option<(Article, PathBuf)> {
    let d = book_dir(osis);
    let text = std::fs::read_to_string(d.join("text.json")).ok()?;
    Some((serde_json::from_str(&text).ok()?, d))
}

/// Fetch and save the article for one book. `article` is the Wikipedia title.
pub fn fetch(osis: &str, article: &str) -> io::Result<Article> {
    // pictures come from a stricter server: one at a time, gently
    fetch_with(&net(), osis, article)
}

/// The same from either encyclopedia, for a book.
pub fn fetch_book(osis: &str, from: From, title: &str) -> io::Result<Article> {
    fetch_titled(&book_key(osis, from), from, title)
}

/// An article by its title.
pub fn fetch_titled(key: &str, from: From, title: &str) -> io::Result<Article> {
    let title = if from == From::Britannica { format!("{EB}{title}") } else { title.to_string() };
    held(key, || fetch_place(&net(), key, from, &Place { title, section: None }))
}

fn net() -> Net<'static> {
    Net { json: &get_json, bytes: &get_retry, pause: std::time::Duration::from_millis(600) }
}

/// What a fetch asks the network for (Wikipedia's, or a test's).
struct Net<'a> {
    json: &'a dyn Fn(&str) -> io::Result<serde_json::Value>,
    bytes: &'a dyn Fn(&str) -> io::Result<Vec<u8>>,
    pause: std::time::Duration,
}

fn fetch_with(net: &Net, osis: &str, article: &str) -> io::Result<Article> {
    held(osis, || fetch_place(net, osis, From::Wikipedia, &Place { title: article.into(), section: None }))
}

/// One download at a time for each article, and `going` while it runs.
fn held<T>(osis: &str, f: impl FnOnce() -> io::Result<T>) -> io::Result<T> {
    if going(osis).is_some() {
        return Err(io::Error::other("it is downloading already"));
    }
    /// over, however it ends
    struct Over<'a>(&'a str);
    impl Drop for Over<'_> {
        fn drop(&mut self) {
            GOING.lock().unwrap_or_else(|e| e.into_inner()).remove(self.0);
        }
    }
    tell(osis, Progress::default());
    let _over = Over(osis);
    f()
}

/// An article, or a part of one: a minor person's few lines in a list.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub title: String,
    /// its number on the page, and its heading
    pub section: Option<(String, String)>,
}

fn fetch_place(net: &Net, osis: &str, from: From, at: &Place) -> io::Result<Article> {
    let r = fetch_into(net, osis, &book_dir(osis), from, at);
    if r.is_err() && bible_sword::install::stopped() {
        remove(osis);
    }
    r
}

/// The article an address leads to: "…/wiki/Moses#Early_life".
fn place_of(url: &str) -> Option<(String, Option<String>)> {
    let (page, part) = match url.split_once('#') {
        Some((p, a)) => (p, Some(a.replace('_', " "))),
        None => (url, None),
    };
    let title = urlencoding::decode(page.split_once("/wiki/")?.1).ok()?.replace('_', " ");
    (!title.is_empty()).then_some((title, part))
}

/// Gets a saved article again if its page has changed since. False: it's the
/// newest already. The one you have stays until the new one is whole.
pub fn update(key: &str) -> io::Result<bool> {
    update_with(&net(), key)
}

fn update_with(net: &Net, key: &str) -> io::Result<bool> {
    let (mut old, dir) = load(key).ok_or_else(|| io::Error::other("it isn’t here"))?;
    let (title, part) = place_of(&old.url).ok_or_else(|| io::Error::other("its address wasn’t kept"))?;
    held(key, || {
        let (api, q) = (old.from.api(), urlencoding::encode(&title).into_owned());
        let j = (net.json)(&format!("{api}?action=query&format=json&formatversion=2&redirects=1&prop=revisions&rvprop=ids&titles={q}"))?;
        let newest = j["query"]["pages"][0]["revisions"][0]["revid"].as_u64().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "its page isn’t there any more"))?;
        // (some of its pictures didn't come last time: now they may)
        if old.rev == newest && !old.short {
            old.checked = chrono::Local::now().format("%Y-%m-%d").to_string();
            std::fs::write(dir.join("article.json"), serde_json::to_string(&old)?)?;
            return Ok(false);
        }
        // a part of a page: where that heading is now
        let section = match part {
            None => None,
            Some(h) => {
                let j = (net.json)(&format!("{api}?action=parse&format=json&formatversion=2&redirects=1&prop=sections&page={q}"))?;
                let all = j["parse"]["sections"].as_array().cloned().unwrap_or_default();
                let n = all.iter().find(|s| strip_tags(s["line"].as_str().unwrap_or("")) == h).and_then(|s| s["index"].as_str().map(str::to_string));
                Some((n.ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "that part of the page isn’t there any more"))?, h))
            }
        };
        let pictures = |a: &Article| a.blocks.iter().filter(|b| matches!(b, Block::Image { .. })).count();
        in_its_place(key, |new| {
            let a = fetch_into(net, key, new, old.from, &Place { title, section })?;
            // the words alone, for one with its pictures, isn't an update
            if a.short && pictures(&a) < pictures(&old) { Err(io::Error::other("status code 429")) } else { Ok(()) }
        })?;
        Ok(true)
    })
}

/// Gets a saved article anew beside the old one, and in its place only once
/// it's whole.
fn in_its_place(key: &str, get: impl FnOnce(&std::path::Path) -> io::Result<()>) -> io::Result<()> {
    let (dir, new, was) = (book_dir(key), super_dir(key, "new"), super_dir(key, "old"));
    let _ = std::fs::remove_dir_all(&was);
    if let Err(e) = get(&new) {
        let _ = std::fs::remove_dir_all(&new);
        return Err(e);
    }
    std::fs::rename(&dir, &was)?;
    if let Err(e) = std::fs::rename(&new, &dir) {
        let _ = std::fs::rename(&was, &dir);
        return Err(e);
    }
    let _ = std::fs::remove_dir_all(&was);
    Ok(())
}

/// A folder beside the saved articles that isn't one of them.
fn super_dir(key: &str, what: &str) -> PathBuf {
    dir().join(format!(".{what}-{key}"))
}

/// Gets an article into `d`.
fn fetch_into(net: &Net, osis: &str, d: &std::path::Path, from: From, at: &Place) -> io::Result<Article> {
    let (api, article) = (from.api(), at.title.as_str());
    let part = at.section.as_ref().map(|(n, _)| format!("&section={n}")).unwrap_or_default();
    let get_json = net.json;
    let get_retry = net.bytes;
    let title = urlencoding::encode(article);
    let j = get_json(&format!(
        "{api}?action=parse&format=json&formatversion=2&redirects=1&prop=text|revid&disableeditsection=1&disabletoc=1&page={title}{part}"
    ))?;
    let html = j["parse"]["text"]
        .as_str()
        .ok_or_else(|| io::Error::other("no article text"))?;
    let rev = j["parse"]["revid"].as_u64().unwrap_or(0);
    let real_title = j["parse"]["title"].as_str().unwrap_or(article).to_string();
    let (mut blocks, pics) = parse(html);
    if blocks.is_empty() {
        return Err(io::Error::other("the article is empty"));
    }
    let name = |t: &str| at.section.as_ref().map_or(t.trim_start_matches(EB).to_string(), |s| s.1.clone());
    let link = |t: &str| {
        let anchor = at.section.as_ref().map(|s| format!("#{}", s.1.replace(' ', "_"))).unwrap_or_default();
        format!("{}/wiki/{}{anchor}", from.site(), urlencoding::encode(&t.replace(' ', "_")))
    };
    let _ = std::fs::remove_dir_all(d);
    std::fs::create_dir_all(d)?;
    // its words can be read while the pictures come
    let words = Article {
        url: link(&real_title),
        title: name(&real_title),
        from,
        fetched: chrono::Local::now().format("%Y-%m-%d").to_string(),
        rev,
        checked: String::new(),
        short: false,
        blocks: blocks.clone(),
    };
    std::fs::write(d.join("text.json"), serde_json::to_string(&words)?)?;
    let pictures = pics.len().min(40);
    tell(osis, Progress { text: true, done: 0, pictures });
    // check every picture's licence: only freely licensed Commons files
    let names: Vec<&str> = pics.iter().map(|(_, f)| f.file.as_str()).take(40).collect();
    let mut info: std::collections::HashMap<String, serde_json::Value> = Default::default();
    // pictures there are, and that didn't come
    let mut short = false;
    for chunk in names.chunks(20) {
        let titles = urlencoding::encode(&chunk.join("|")).into_owned();
        let asked = get_json(&format!(
            "{api}?action=query&format=json&formatversion=2&prop=imageinfo&iiprop=url|extmetadata|mime&iiurlwidth=960&titles={titles}"
        ));
        short |= asked.is_err();
        if let Ok(j) = asked {
            for p in j["query"]["pages"].as_array().into_iter().flatten() {
                let t = p["title"].as_str().unwrap_or("").to_string();
                if let Some(ii) = p["imageinfo"].get(0) {
                    info.insert(t, ii.clone());
                }
            }
            // normalised titles (underscores to spaces)
            for n in j["query"]["normalized"].as_array().into_iter().flatten() {
                if let (Some(from), Some(to)) = (n["from"].as_str(), n["to"].as_str()) {
                    if let Some(v) = info.get(to).cloned() {
                        info.insert(from.to_string(), v);
                    }
                }
            }
        }
    }
    // insert pictures from the end so earlier positions stay right
    let mut kept = 0;
    let mut refused = 0;
    let skipped = pics.len() - pictures;
    for (n, (pos, f)) in pics.into_iter().rev().enumerate() {
        tell(osis, Progress { text: true, done: n.saturating_sub(skipped), pictures });
        let Some(ii) = info.get(&f.file).or_else(|| info.get(&f.file.replace('_', " "))) else {
            continue;
        };
        let url = ii["url"].as_str().unwrap_or("");
        // non-free files live on en.wikipedia, not on Commons: leave them out
        if !url.contains("/wikipedia/commons/") {
            continue;
        }
        let mime = ii["mime"].as_str().unwrap_or("");
        let Some(thumb) = ii["thumburl"].as_str() else { continue };
        let w = ii["thumbwidth"].as_u64().unwrap_or(0);
        if w < 200 || !(mime.starts_with("image/jpeg") || mime.starts_with("image/png") || mime.starts_with("image/svg") || mime.starts_with("image/tiff") || mime.starts_with("image/gif")) {
            continue;
        }
        let meta = &ii["extmetadata"];
        let license = meta["LicenseShortName"]["value"].as_str().unwrap_or("").to_string();
        if license.is_empty() || license.to_lowercase().contains("fair use") {
            continue;
        }
        let artist = strip_tags(meta["Artist"]["value"].as_str().unwrap_or(""));
        let ext = if thumb.ends_with(".png") || mime.contains("svg") || mime.contains("png") { "png" } else { "jpg" };
        let file = format!("{pos}-{kept}.{ext}");
        bible_sword::install::pause(net.pause);
        if bible_sword::install::stopped() {
            return Err(io::Error::other(bible_sword::install::STOPPED));
        }
        // two in a row that won't come: neither will the rest, and each try
        // can wait 20 seconds
        if refused == 2 {
            break;
        }
        let Ok(bytes) = get_retry(thumb) else {
            refused += 1;
            short = true;
            continue;
        };
        refused = 0;
        if std::fs::write(d.join(&file), bytes).is_err() {
            continue;
        }
        kept += 1;
        let caption = if f.caption.is_empty() {
            esc(&strip_tags(meta["ImageDescription"]["value"].as_str().unwrap_or("")).chars().take(200).collect::<String>())
        } else {
            f.caption
        };
        blocks.insert(
            pos.min(blocks.len()),
            Block::Image {
                file,
                caption,
                artist,
                license,
                page: ii["descriptionurl"].as_str().unwrap_or("").to_string(),
            },
        );
    }
    let a = Article {
        url: link(&real_title),
        title: name(&real_title),
        from,
        fetched: chrono::Local::now().format("%Y-%m-%d").to_string(),
        rev,
        checked: String::new(),
        short,
        blocks,
    };
    std::fs::write(d.join("article.json"), serde_json::to_string(&a)?)?;
    let _ = std::fs::remove_file(d.join("text.json"));
    Ok(a)
}

/// Who an article should be about, told apart from others of the name by the
/// verses that name them.
#[derive(Clone, Debug, Default)]
pub struct Who {
    pub names: Vec<String>,
    /// the first book that names them: "Numbers"
    pub book: String,
    /// whose they are, in a few words: "husband of Mary"
    pub whose: String,
    pub verses: HashSet<(String, u16, u16)>,
    /// the verses of the others with the same name
    pub others: Vec<HashSet<(String, u16, u16)>>,
}

/// "1 Kings xi. 7" as "1 Kings 11:7": the old Britannica's way.
fn arabic(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut out = String::with_capacity(text.len());
    let mut skip = false;
    for (i, w) in words.iter().enumerate() {
        let bare = w.trim_end_matches('.');
        let next = words.get(i + 1).is_some_and(|n| n.starts_with(|c: char| c.is_ascii_digit()));
        if !skip && !out.is_empty() {
            out.push(' ');
        }
        skip = false;
        match (w.ends_with('.') && next).then(|| roman(bare)).flatten() {
            Some(n) => {
                out.push_str(&format!("{n}:"));
                skip = true;
            }
            None => out.push_str(w),
        }
    }
    out
}

fn roman(w: &str) -> Option<u16> {
    let of = |c| Some(match c { 'i' => 1, 'v' => 5, 'x' => 10, 'l' => 50, 'c' => 100, _ => return None });
    let v: Vec<u16> = w.chars().map(of).collect::<Option<_>>()?;
    (!v.is_empty()).then(|| (0..v.len()).map(|i| if v.get(i + 1).is_some_and(|n| *n > v[i]) { -(v[i] as i32) } else { v[i] as i32 }).sum::<i32>() as u16)
}

/// The verses a page cites. "Numbers 7:72, 77" and "31:1-8" count each.
fn cited(text: &str) -> HashSet<(String, u16, u16)> {
    let text = arabic(&text.replace('\u{a0}', " "));
    let mut out = HashSet::new();
    for f in bible_core::refs::find_refs(&text) {
        if f.r.verse == 0 {
            continue;
        }
        out.insert((f.r.book.clone(), f.r.chapter, f.r.verse));
        // what follows the first verse, as far as it's only numbers
        let said = &text[f.start..];
        let Some(colon) = said.find(':') else { continue };
        let tail: String = said[colon + 1..].chars().take_while(|c| c.is_ascii_digit() || " ,-–".contains(*c)).collect();
        for part in tail.split(',') {
            let mut ends = part.split(['-', '–']).filter_map(|n| n.trim().parse::<u16>().ok());
            if let Some(a) = ends.next() {
                let b = ends.next().filter(|b| *b >= a && *b - a < 60).unwrap_or(a);
                out.extend((a..=b).map(|v| (f.r.book.clone(), f.r.chapter, v)));
            }
        }
    }
    out
}

/// "Zechariah (New Testament figure)" and "Elhanan, son of Jair" are called
/// by the name itself; "Book of Ruth" and "Moses in Islam" aren't.
fn called(title: &str, names: &[String]) -> bool {
    let t = title.trim_start_matches(EB);
    let base = t.split([',', '(']).next().unwrap_or(t).trim();
    let base = ["Saint ", "St. "].iter().fold(base, |b, s| b.strip_prefix(s).unwrap_or(b));
    let base = [" of Judah", " of Israel", " the Apostle", " the Evangelist", " the Great", " the Prophet", " the Hittite"].iter().fold(base, |b, e| b.strip_suffix(e).unwrap_or(b));
    names.iter().any(|n| n.eq_ignore_ascii_case(base))
}

const LISTS: [&str; 3] = ["List of minor Hebrew Bible figures, A–K", "List of minor Hebrew Bible figures, L–Z", "List of minor New Testament figures"];

/// An article someone could be looking for, to choose from.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub place: Place,
    /// what it's on: Wikipedia's few words on it, or how it begins
    pub says: String,
    /// how many of their verses it names
    pub names: usize,
    /// it's on something else, and speaks of them
    pub within: bool,
}

/// What looking for someone's article came to.
#[derive(Debug, Default)]
struct Looked {
    /// the one that's surely theirs
    sure: Option<Place>,
    /// what else was found, the likeliest first
    others: Vec<Choice>,
}

/// Looked for and not sure: what there is to choose from, by where the
/// article would be kept.
static CHOICES: std::sync::Mutex<std::collections::BTreeMap<String, Vec<Choice>>> = std::sync::Mutex::new(std::collections::BTreeMap::new());

pub fn choices(key: &str) -> Vec<Choice> {
    CHOICES.lock().unwrap_or_else(|e| e.into_inner()).get(key).cloned().unwrap_or_default()
}

pub fn set_choices(key: &str, v: Vec<Choice>) {
    let mut all = CHOICES.lock().unwrap_or_else(|e| e.into_inner());
    if v.is_empty() {
        all.remove(key);
    } else {
        all.insert(key.into(), v);
    }
}

/// A page of what a word can mean, or on a name: never an article on someone.
fn is_meanings(says: &str) -> bool {
    ["Topics referred to by the same term", "given name", "surname", "Name list", "may refer to", "may also refer to", "can refer to"].iter().any(|d| says.contains(d))
}

/// Looks for the article about this very person. The one that's surely
/// theirs is a real article (never a page of search results or a list of
/// meanings), called by their name, and names more of their verses than of
/// anyone else's with the name; and no other does so nearly as well. When
/// there's no such one, or `all` is wanted, what was found is to choose from.
fn look(net: &Net, from: From, who: &Who, all: bool) -> io::Result<Looked> {
    let api = from.api();
    let before = if from == From::Britannica { EB } else { "" };
    let names: Vec<&String> = who.names.iter().take(3).collect();
    let more: &[&str] = match from {
        From::Wikipedia => &["", " (biblical figure)", " (prophet)", " (king)", " (biblical person)", " (Bible)", " (apostle)", " (angel)", " of Judah", " of Israel", " (New Testament figure)", " (Genesis)", " the Apostle", " the Evangelist"],
        From::Britannica => &["", " (Bible)", " (New Testament)", " (Old Testament)", " (prophet)", " (king of Judah)", " (king of Israel)", ", St", ", Saint"],
    };
    let mut ask: Vec<String> = names.iter().flat_map(|n| more.iter().map(move |m| format!("{before}{n}{m}"))).collect();
    if from == From::Wikipedia {
        ask.extend(names.iter().map(|n| format!("Saint {n}")));
    }
    let mut places: Vec<(Place, String)> = vec![];
    let mut lists: Vec<String> = vec![];
    let mut put = |t: &str, says: &str| {
        if LISTS.contains(&t) {
            lists.push(t.into());
        } else if !places.iter().any(|p| p.0.title == t) {
            places.push((Place { title: t.into(), section: None }, says.into()));
        }
    };
    let q = urlencoding::encode(&ask.join("|")).into_owned();
    let j = (net.json)(&format!("{api}?action=query&format=json&formatversion=2&redirects=1&prop=description&titles={q}"))?;
    let missing = |p: &serde_json::Value| p["missing"].as_bool() == Some(true) || p["title"].as_str().is_none();
    for p in j["query"]["pages"].as_array().into_iter().flatten().filter(|p| !missing(p)) {
        let about = p["description"].as_str().unwrap_or("");
        if !is_meanings(about) {
            put(p["title"].as_str().unwrap_or_default(), about);
        }
    }
    // and what its search finds, if it's called by the name: by the book
    // they're in, and by whose they are ("Joseph husband of Mary")
    let mut words = vec![match from {
        From::Wikipedia => format!("{} Bible {}", who.names[0], who.book),
        From::Britannica => format!("intitle:\"1911 Encyclopædia Britannica\" intitle:\"{}\"", who.names[0]),
    }];
    if from == From::Wikipedia && !who.whose.is_empty() {
        words.push(format!("{} {} biblical", who.names[0], who.whose));
    }
    if from == From::Britannica {
        // on something else, but it speaks of them: Azazel, under "Atonement"
        words.push(format!("intitle:\"1911 Encyclopædia Britannica\" \"{}\"", who.names[0]));
    }
    let mut unsure = None;
    let mut speak: Vec<String> = vec![];
    for w in words {
        // (its search can be too busy to answer: what's found by name still counts)
        match (net.json)(&format!("{api}?action=query&format=json&formatversion=2&list=search&srlimit=10&srprop=&srsearch={}", urlencoding::encode(&w))) {
            Ok(j) => {
                for t in j["query"]["search"].as_array().into_iter().flatten().filter_map(|h| h["title"].as_str()) {
                    if t.starts_with(before) && (called(t, &who.names) || LISTS.contains(&t)) {
                        put(t, "");
                    } else if t.starts_with(before) && !speak.iter().any(|s| s == t) {
                        speak.push(t.into());
                    }
                }
            }
            Err(e) => unsure = Some(e),
        }
    }
    places.truncate(10);
    // how many of their verses it names, whether more than of the others',
    // and how it begins
    let theirs = |place: &Place| -> io::Result<(usize, bool, String)> {
        let part = place.section.as_ref().map(|(n, _)| format!("&section={n}")).unwrap_or_default();
        let j = (net.json)(&format!("{api}?action=parse&format=json&formatversion=2&redirects=1&prop=text&disableeditsection=1&page={}{part}", urlencoding::encode(&place.title)))?;
        let html = j["parse"]["text"].as_str().unwrap_or("");
        let said = cited(&strip_tags(html));
        let n = |v: &HashSet<(String, u16, u16)>| said.intersection(v).count();
        let (mine, most) = (n(&who.verses), who.others.iter().map(n).max().unwrap_or(0));
        let begins = parse(html).0.into_iter().find_map(|b| match b {
            Block::Para { markup } => Some(strip_tags(&markup)).filter(|t| t.trim().chars().count() > 20),
            _ => None,
        });
        // a list's lines on a name can be on all who have it, one by one
        Ok((mine, mine > 0 && (place.section.is_some() || mine > most), begins.unwrap_or_default()))
    };
    // (surely theirs, how many verses, where)
    let mut found: Vec<(bool, Choice)> = vec![];
    for (place, about) in places {
        let (names, sure, begins) = theirs(&place)?;
        if is_meanings(&begins) {
            continue;
        }
        let says = if about.is_empty() { short(&begins) } else { about };
        found.push((sure, Choice { place, says, names, within: false }));
        if !all && sure && names >= 12 {
            break;
        }
    }
    found.sort_by_key(|f| (!f.0, std::cmp::Reverse(f.1.names)));
    let mut others: Vec<Choice> = found.iter().map(|f| f.1.clone()).collect();
    // those that only speak of them, when they're asked for or there's no other
    let within = || -> Vec<Choice> {
        let mut v: Vec<Choice> = speak
            .iter()
            .take(6)
            .filter_map(|t| {
                let place = Place { title: t.clone(), section: None };
                // (one that can't be read just now is no loss)
                let (names, _, begins) = theirs(&place).ok()?;
                (names > 0 && !is_meanings(&begins)).then(|| Choice { place, says: short(&begins), names, within: true })
            })
            .collect();
        v.sort_by_key(|c| std::cmp::Reverse(c.names));
        v
    };
    if all {
        others.extend(within());
        return Ok(Looked { sure: None, others });
    }
    let mut good = found.iter().filter(|f| f.0).map(|f| &f.1);
    if let Some(best) = good.next() {
        // another that's nearly as good: which one, only you can say
        let clear = best.names >= 12 || good.next().is_none_or(|o| o.names * 2 <= best.names);
        return Ok(Looked { sure: clear.then(|| best.place.clone()), others });
    }
    // "there's none" only once everything has been asked
    let none = |mut others: Vec<Choice>| {
        others.extend(within());
        match unsure {
        Some(e) if others.is_empty() => Err(e),
        _ => Ok(Looked { sure: None, others }),
        }
    };
    if from == From::Britannica {
        return none(others);
    }
    // no article of their own: their lines in the lists of the lesser known
    let new = {
        let at = |osis: &str| bible_core::v11n::kjv().books.iter().position(|b| b.osis == osis);
        bible_core::refs::canonical_book(&who.book).and_then(|b| at(&b)).is_some_and(|i| Some(i) >= at("Matt"))
    };
    let first = who.names[0].chars().next().unwrap_or('A').to_ascii_uppercase();
    lists.push(LISTS[if new { 2 } else { usize::from(first > 'K') }].into());
    lists.dedup();
    for title in lists {
        let j = (net.json)(&format!("{api}?action=parse&format=json&formatversion=2&redirects=1&prop=sections&page={}", urlencoding::encode(&title)))?;
        for s in j["parse"]["sections"].as_array().into_iter().flatten() {
            let (line, n) = (strip_tags(s["line"].as_str().unwrap_or("")), s["index"].as_str().unwrap_or(""));
            if n.is_empty() || !who.names.iter().any(|x| x.eq_ignore_ascii_case(&line)) {
                continue;
            }
            let p = Place { title: title.clone(), section: Some((n.into(), line)) };
            if theirs(&p)?.0 > 0 {
                return Ok(Looked { sure: Some(p), others });
            }
        }
    }
    none(others)
}

/// How an article begins, in a line or two.
fn short(text: &str) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() <= 140 {
        return text;
    }
    let cut: String = text.chars().take(140).collect();
    format!("{}…", cut.rsplit_once(' ').map_or(cut.as_str(), |c| c.0).trim_end_matches([',', ';', ':']))
}

/// Finds the article on someone and keeps it. False: none is surely theirs,
/// and `choices` has what was found, if anything was.
pub fn fetch_about(key: &str, from: From, who: &Who) -> io::Result<bool> {
    about_with(&net(), key, from, who)
}

fn about_with(net: &Net, key: &str, from: From, who: &Who) -> io::Result<bool> {
    held(key, || {
        let l = look(net, from, who, false)?;
        match l.sure {
            Some(at) => fetch_place(net, key, from, &at).map(|_| true),
            None => {
                set_choices(key, l.others);
                Ok(false)
            }
        }
    })
}

/// All that could be the article on someone, for `choices`. False: nothing.
pub fn look_for_others(key: &str, from: From, who: &Who) -> io::Result<bool> {
    held(key, || {
        let l = look(&net(), from, who, true)?;
        let any = !l.others.is_empty();
        set_choices(key, l.others);
        Ok(any)
    })
}

/// Keeps the article you chose, in the place of another if one was kept.
pub fn take(key: &str, from: From, at: &Place) -> io::Result<()> {
    take_with(&net(), key, from, at)
}

fn take_with(net: &Net, key: &str, from: From, at: &Place) -> io::Result<()> {
    held(key, || {
        if load(key).is_some() {
            in_its_place(key, |new| fetch_into(net, key, new, from, at).map(|_| ()))?;
        } else {
            fetch_place(net, key, from, at)?;
        }
        set_choices(key, vec![]);
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The owner: "does the encyclopedia britannica not have images?" It has:
    /// they were passed over.
    #[test]
    fn the_old_britannica_s_pictures_are_found_where_it_sets_them() {
        let html = r#"<div class="mw-parser-output"><div class="prp-pages-output"><p><b>PARTHENON</b>, the temple <a href="/wiki/File:Letter.png"><img width="18"></a>.</p>
<table style="margin:auto"><tbody><tr><td><span typeof="mw:File"><a href="/wiki/File:EB1911_Parthenon.jpg"><img width="400"></a></span></td></tr><tr><td>After Dörpfeld, 1881.</td></tr></tbody></table>
<p>The most convenient position.</p><p><a href="/wiki/File:EB1911_Plan.jpg"><img width="300"></a></p><table><tbody><tr><td>12</td></tr></tbody></table></div></div>"#;
        let (blocks, pics) = parse(html);
        assert_eq!(blocks.len(), 2);
        assert_eq!(pics.iter().map(|(at, f)| (*at, f.file.as_str(), f.caption.as_str())).collect::<Vec<_>>(), [(1, "File:EB1911_Parthenon.jpg", "After Dörpfeld, 1881."), (2, "File:EB1911_Plan.jpg", "")]);
    }

    #[test]
    fn an_article_is_saved_with_only_its_freely_licensed_pictures() {
        crate::testutil::isolate();
        let asked = std::cell::RefCell::new(vec![]);
        let json = |url: &str| -> io::Result<serde_json::Value> {
            asked.borrow_mut().push(url.to_string());
            if url.contains("action=parse") {
                return Ok(serde_json::json!({"parse": {"title": "Gospel of John", "text": SAMPLE}}));
            }
            let info = |url: &str, mime: &str, w: u64, licence: &str| serde_json::json!({"imageinfo": [{
                "url": url, "mime": mime, "thumburl": format!("{url}/thumb.jpg"), "thumbwidth": w,
                "descriptionurl": "https://commons.wikimedia.org/wiki/File:x",
                "extmetadata": {"LicenseShortName": {"value": licence}, "Artist": {"value": "<a>A. Scribe</a>"}, "ImageDescription": {"value": "<b>An old page</b>"}}
            }]});
            let mut p1 = info("https://upload.wikimedia.org/wikipedia/commons/a/Papyrus_66.jpg", "image/jpeg", 960, "Public domain");
            p1["title"] = "File:Papyrus 66.jpg".into();
            let mut p2 = info("https://upload.wikimedia.org/wikipedia/en/b/John_Rylands.jpg", "image/jpeg", 960, "Fair use");
            p2["title"] = "File:John Rylands.jpg".into();
            Ok(serde_json::json!({"query": {
                "pages": [p1, p2],
                "normalized": [{"from": "File:Papyrus_66.jpg", "to": "File:Papyrus 66.jpg"}, {"from": "File:John_Rylands.jpg", "to": "File:John Rylands.jpg"}]
            }}))
        };
        let bytes = |_: &str| -> io::Result<Vec<u8>> { Ok(vec![0xff, 0xd8, 0xff]) };
        let a = fetch_with(&Net { json: &json, bytes: &bytes, pause: std::time::Duration::ZERO }, "John", "Gospel of John").unwrap();
        assert_eq!(a.title, "Gospel of John");
        assert_eq!(a.url, "https://en.wikipedia.org/wiki/Gospel_of_John");
        let pictures: Vec<&Block> = a.blocks.iter().filter(|b| matches!(b, Block::Image { .. })).collect();
        assert_eq!(pictures.len(), 1, "the non-free picture on en.wikipedia is left out");
        if let Block::Image { license, artist, .. } = pictures[0] {
            assert_eq!((license.as_str(), artist.as_str()), ("Public domain", "A. Scribe"));
        }
        // saved, and read back
        let (back, d) = load("John").unwrap();
        assert_eq!(back.blocks.len(), a.blocks.len());
        assert!(std::fs::read_dir(&d).unwrap().any(|e| e.unwrap().path().extension().is_some_and(|x| x == "jpg")));
        assert!(count(From::Wikipedia) >= 1);
        remove("John");
        assert!(load("John").is_none());
        // Wikipedia without the article: an error, nothing saved
        let none = |_: &str| -> io::Result<serde_json::Value> { Ok(serde_json::json!({"parse": {}})) };
        assert!(fetch_with(&Net { json: &none, bytes: &bytes, pause: std::time::Duration::ZERO }, "John", "Nothing").is_err());
        assert!(asked.borrow()[0].contains("page=Gospel%20of%20John"));
    }

    /// The owner: "allow the user re-download in case there's an update". The
    /// one you have stays until the new one is whole.
    #[test]
    fn an_article_is_got_again_only_when_its_page_has_changed() {
        crate::testutil::isolate();
        use std::cell::{Cell, RefCell};
        let (rev, broken, asked) = (Cell::new(7u64), Cell::new(false), RefCell::new(vec![]));
        let json = |u: &str| -> io::Result<serde_json::Value> {
            asked.borrow_mut().push(u.to_string());
            if u.contains("prop=revisions") {
                return Ok(serde_json::json!({"query": {"pages": [{"revisions": [{"revid": rev.get()}]}]}}));
            }
            if u.contains("prop=sections") {
                return Ok(serde_json::json!({"parse": {"sections": [{"line": "Aaron", "index": "4"}, {"line": "<i>Og</i> of Bashan", "index": "9"}]}}));
            }
            if broken.get() {
                return Err(io::Error::other("timed out"));
            }
            Ok(serde_json::json!({"parse": {"title": "Moses", "revid": rev.get(), "text": format!("<div class=\"mw-parser-output\"><p>Version {} of these words, long enough to keep.</p></div>", rev.get())}}))
        };
        let bytes = |_: &str| -> io::Result<Vec<u8>> { Ok(vec![]) };
        let net = Net { json: &json, bytes: &bytes, pause: std::time::Duration::ZERO };
        let words = |key: &str| serde_json::to_string(&load(key).unwrap().0.blocks).unwrap();
        let key = "test-newer";
        fetch_with(&net, key, "Moses").unwrap();
        assert!(words(key).contains("Version 7") && load(key).unwrap().0.rev == 7);
        assert!(!update_with(&net, key).unwrap(), "the same page");
        assert!(!load(key).unwrap().0.checked.is_empty(), "and it says when that was looked at");
        rev.set(8);
        broken.set(true);
        assert!(update_with(&net, key).is_err());
        assert!(words(key).contains("Version 7"), "the one you have stays");
        broken.set(false);
        assert!(update_with(&net, key).unwrap());
        assert!(words(key).contains("Version 8"));
        assert!(!keys().iter().any(|k| k.starts_with('.')), "nothing left beside it");
        // a part of a page is found again by its heading
        let mut a = load(key).unwrap().0;
        (a.url, a.rev) = ("https://en.wikipedia.org/wiki/List_of_people%20in_the_Bible#Og_of_Bashan".into(), 1);
        std::fs::write(book_dir(key).join("article.json"), serde_json::to_string(&a).unwrap()).unwrap();
        assert!(update_with(&net, key).unwrap());
        assert!(asked.borrow().iter().any(|u| u.contains("section=9")), "{:?}", asked.borrow());
        // the pictures refused: the one that has them stays, and it's asked again
        let mut a = load(key).unwrap().0;
        a.blocks.push(Block::Image { file: "0-0.jpg".into(), caption: String::new(), artist: String::new(), license: "CC0".into(), page: String::new() });
        (a.rev, a.url) = (1, "https://en.wikipedia.org/wiki/Moses".into());
        std::fs::write(book_dir(key).join("article.json"), serde_json::to_string(&a).unwrap()).unwrap();
        let refused = |u: &str| -> io::Result<serde_json::Value> {
            if u.contains("prop=imageinfo") {
                return Err(io::Error::other("status code 429"));
            }
            if u.contains("prop=revisions") {
                return json(u);
            }
            Ok(serde_json::json!({"parse": {"title": "Moses", "revid": 9, "text": "<div class=\"mw-parser-output\"><p>New words, long enough to be kept as a paragraph.</p><figure><a href=\"/wiki/File:X.jpg\"><img src=\"//upload.wikimedia.org/x.jpg\" width=\"300\" height=\"200\"></a><figcaption>X</figcaption></figure></div>"}}))
        };
        let slow = Net { json: &refused, bytes: &bytes, pause: std::time::Duration::ZERO };
        assert!(update_with(&slow, key).is_err());
        assert!(load(key).unwrap().0.blocks.iter().any(|b| matches!(b, Block::Image { .. })), "its picture is still there");
        remove(key);
        assert_eq!(place_of("https://en.wikisource.org/wiki/1911%20Encyclop%C3%A6dia_Britannica%2FMoses"), Some(("1911 Encyclopædia Britannica/Moses".into(), None)));
        assert_eq!(place_of("nonsense"), None);
    }

    #[test]
    fn a_failed_download_says_why_in_a_few_words() {
        let r = |t: &str| reason(&io::Error::other(t.to_string()));
        assert_eq!(r("status code 429"), "Wikipedia asked us to slow down; try again in a minute");
        assert_eq!(r("status code 403"), "Wikipedia refused the request (403)");
        assert_eq!(r("failed to resolve host"), "no internet connection");
        assert_eq!(r("operation timed out"), "the connection timed out");
        assert_eq!(r(&"x".repeat(300)).len(), 120);
    }

    const SAMPLE: &str = r##"<div class="mw-content-ltr mw-parser-output" lang="en" dir="ltr">
<div class="shortdescription nomobile noexcerpt noprint searchaux" style="display:none">Book of the Bible</div>
<table class="infobox"><tbody><tr><td><span typeof="mw:File"><a href="/wiki/File:Papyrus_66.jpg" class="mw-file-description"><img src="//upload.wikimedia.org/x.jpg"></a></span><div class="infobox-caption">Papyrus 66</div></td></tr></tbody></table>
<p>The <b>Gospel of John</b> is the fourth of the <a href="/wiki/Gospel" title="Gospel">gospels</a>.<sup id="cite_ref-1" class="reference"><a href="#cite_note-1">[1]</a></sup></p>
<div class="mw-heading mw-heading2"><h2 id="Composition">Composition</h2></div>
<figure class="mw-default-size" typeof="mw:File/Thumb"><a href="/wiki/File:John_Rylands.jpg" class="mw-file-description"><img src="//upload.wikimedia.org/y.jpg"></a><figcaption>The <a href="/wiki/Rylands_Library_Papyrus_P52">Rylands fragment</a></figcaption></figure>
<p>Written <i>c.</i> AD 90&ndash;110 &amp; later.</p>
<ul><li>First point</li><li>Second <a href="https://example.org">point</a></li></ul>
<div class="mw-heading mw-heading2"><h2 id="References">References</h2></div>
<p>Should be skipped.</p>
</div>"##;

    #[test]
    fn parses_article() {
        let (blocks, pics) = parse(SAMPLE);
        let paras: Vec<String> = blocks
            .iter()
            .filter_map(|b| match b {
                Block::Para { markup } => Some(markup.clone()),
                _ => None,
            })
            .collect();
        assert!(paras[0].contains("<b>Gospel of John</b>"));
        assert!(paras[0].contains("<a href=\"https://en.wikipedia.org/wiki/Gospel\">gospels</a>"));
        assert!(!paras[0].contains("[1]"), "{}", paras[0]);
        assert!(paras.iter().any(|p| p.contains("&amp; later")));
        assert!(paras.iter().any(|p| p.starts_with("• Second")));
        assert!(!paras.iter().any(|p| p.contains("skipped")));
        assert!(blocks.iter().any(|b| matches!(b, Block::Heading { text, .. } if text == "Composition")));
        assert_eq!(pics.len(), 2);
        assert_eq!(pics[0].1.file, "File:Papyrus_66.jpg");
        assert!(pics[1].1.caption.contains("Rylands fragment"));
        // every paragraph is valid markup (GTK labels add <a> on top of Pango)
        for p in &paras {
            let mut q = p.replace("</a>", "");
            while let Some(i) = q.find("<a href=") {
                let j = q[i..].find('>').map(|j| i + j + 1).unwrap_or(q.len());
                q.replace_range(i..j, "");
            }
            assert!(gtk::pango::parse_markup(&q, '\0').is_ok(), "{p}");
        }
    }
}

/// For showing an article in the app: Bible references become links that
/// open the passage here, and every other link becomes plain text, so
/// nothing in an article opens the browser.
pub fn verse_links(markup: &str) -> String {
    let mut out = String::with_capacity(markup.len());
    let mut rest = markup;
    while !rest.is_empty() {
        if rest.starts_with('<') {
            let end = rest.find('>').map(|i| i + 1).unwrap_or(rest.len());
            let tag = &rest[..end];
            // drop the article's own links, keep other formatting
            if !(tag.starts_with("<a ") || tag.starts_with("<a>") || tag == "</a>") {
                out.push_str(tag);
            }
            rest = &rest[end..];
        } else {
            let end = rest.find('<').unwrap_or(rest.len());
            let text = &rest[..end];
            let mut last = 0;
            for f in bible_core::refs::find_refs(text) {
                out.push_str(&text[last..f.start]);
                out.push_str(&format!("<a href=\"{}\">{}</a>", f.r.uri(), &text[f.start..f.end]));
                last = f.end;
            }
            out.push_str(&text[last..]);
            rest = &rest[end..];
        }
    }
    out
}

#[cfg(test)]
mod verse_link_tests {
    #[test]
    fn verses_link_into_the_app_and_other_links_are_plain() {
        let m = super::verse_links(r#"See <a href="https://en.wikipedia.org/wiki/Gospel">the gospels</a> and John 3:16, <b>bold</b>."#);
        assert!(!m.contains("wikipedia.org"));
        assert!(m.contains("the gospels"));
        assert!(m.contains("<b>bold</b>"));
        assert!(m.contains(">John 3:16</a>"));
        // GTK labels add <a> on top of Pango's markup; the rest must be valid Pango
        let plain = m.replace("</a>", "").replace(r#"<a href="bible://John.3.16">"#, "");
        assert!(gtk::pango::parse_markup(&plain, '\0').is_ok(), "{m}");
    }
}

#[cfg(test)]
pub mod finding_tests {
    use super::*;
    use serde_json::json;

    fn who(id: &str) -> Who {
        crate::characters::who_is(id)
    }

    /// An encyclopedia of a few pages, in the shapes Wikipedia's own answers
    /// have (the words are ours).
    fn pages(url: &str) -> io::Result<serde_json::Value> {
        let url = urlencoding::decode(url).unwrap().replace('+', " ");
        let page = |t: &str| url.contains(&format!("page={t}&")) || url.ends_with(&format!("page={t}"));
        let text = |x: &str| Ok(json!({"parse": {"title": "", "text": format!("<div class=\"mw-parser-output\"><p>{x}</p></div>")}}));
        let list = "List of minor Hebrew Bible figures, L–Z";
        if url.contains("list=search") {
            let hits: &[&str] = if url.contains("\"Azazel\"") {
                &["1911 Encyclopædia Britannica/Atonement and Day of Atonement", "1911 Encyclopædia Britannica/Enoch, Book of"]
            } else if url.contains("Zechariah") {
                &["Book of Zechariah", "Zechariah (New Testament figure)"]
            } else if url.contains("Elkanah") {
                &["Elkanah", "List of minor Hebrew Bible figures, A–K"]
            } else if url.contains("Pagiel") {
                &[list]
            } else if url.contains("Molech") {
                &["Moloch", "Book of Leviticus", "Abomination (Bible)"]
            } else {
                &[]
            };
            return Ok(json!({"query": {"search": hits.iter().map(|t| json!({"title": t})).collect::<Vec<_>>()}}));
        }
        if url.contains("prop=description") {
            let mut found = vec![json!({"title": "Nobody (king)", "missing": true})];
            let mut have = |asked: &str, title: &str, about: &str| {
                if url.contains(&format!("={asked}|")) || url.contains(&format!("|{asked}|")) {
                    found.push(json!({"title": title, "description": about}));
                }
            };
            have("Zur", "Zur", "Topics referred to by the same term");
            have("Molech", "Moloch", "Canaanite deity");
            have("Pagiel", list, "");
            have("Zechariah (Hebrew prophet)", "Zechariah (Hebrew prophet)", "Biblical prophet");
            have("Zechariah (prophet)", "Zechariah (Hebrew prophet)", "Biblical prophet");
            have("1911 Encyclopædia Britannica/Moloch", "1911 Encyclopædia Britannica/Moloch", "");
            return Ok(json!({"query": {"pages": found}}));
        }
        if url.contains("prop=sections") {
            return Ok(json!({"parse": {"sections": [{"line": "L", "index": "1"}, {"line": "Ochran", "index": "40"}, {"line": "<i>Pagiel</i>", "index": "41"}, {"line": "Zur", "index": "90"}]}}));
        }
        if url.contains("section=41") {
            return text("<b>Pagiel</b> was a son of Ochran and led Asher (Numbers 1:13, 7:72).");
        }
        if url.contains("section=90") {
            return text("Two men: a king of Midian in Numbers 31:8, and a son of Jeiel in 1 Chronicles 8:30.");
        }
        if page("1911 Encyclopædia Britannica/Atonement and Day of Atonement") {
            return text("On that day one goat was for the Lord and one for Azazel (Lev. xvi. 8).");
        }
        if page("1911 Encyclopædia Britannica/Enoch, Book of") {
            return text("A book of visions that has him among the watchers.");
        }
        if page("Elkanah") {
            return text("The husband of Hannah and father of Samuel: 1 Samuel 1:1, 1:4, 1:8, 1:19, 2:11, 2:20 and 1 Chronicles 6:27, 6:34.");
        }
        if page("Moloch") {
            return text("Named in Leviticus 18:21, Leviticus 20:2–5 and 2 Kings 23:10.");
        }
        if page("1911 Encyclopædia Britannica/Moloch") {
            return Ok(json!({"parse": {"title": "1911 Encyclopædia Britannica/Moloch", "text": "<div class=\"mw-parser-output\"><div><p>See also Wikipedia</p></div><div class=\"prp-pages-output\"><p><b>MOLOCH,</b> a god (Lev. xviii.&#160;21; 1&#160;Kings xi.&#160;7).</p></div></div>"}}));
        }
        if page("Zechariah (Hebrew prophet)") {
            return text("The prophet of Zechariah 1:1, 1:7, 7:1 and 7:8, named in Ezra 5:1 and 6:14.");
        }
        if page("Zechariah (New Testament figure)") {
            return text("The priest of Luke 1:5, 1:12, 1:13, 1:18 and 1:67, father of John.");
        }
        Err(io::Error::other(format!("asked for {url}")))
    }

    fn find(net: &Net, from: From, who: &Who) -> io::Result<Option<Place>> {
        super::look(net, from, who, false).map(|l| l.sure)
    }

    fn look(from: From, id: &str) -> Option<Place> {
        let bytes = |_: &str| -> io::Result<Vec<u8>> { Err(io::Error::other("no pictures")) };
        find(&Net { json: &pages, bytes: &bytes, pause: std::time::Duration::ZERO }, from, &who(id)).unwrap()
    }

    /// The owner: "Pagiel Bible Numbers" and "Molech Bible Leviticus" were
    /// pages of search results, and some led to someone else.
    #[test]
    fn the_article_is_about_this_very_person_or_there_is_none() {
        // a page of his own, though it's called otherwise
        assert_eq!(look(From::Wikipedia, "Molech@Lev.18.21").unwrap().title, "Moloch");
        // his own few lines in the list, not the list
        let p = look(From::Wikipedia, "Pagiel@Num.1.13").unwrap();
        assert_eq!(p.section, Some(("41".into(), "Pagiel".into())));
        // "Zur" is a page of meanings: never that
        let z = look(From::Wikipedia, "Zur@Num.31.8").unwrap();
        assert_eq!(z.section.unwrap().1, "Zur");
        // two of one name, each to his own
        assert_eq!(look(From::Wikipedia, "Zechariah@Ezr.5.1").unwrap().title, "Zechariah (Hebrew prophet)");
        assert_eq!(look(From::Wikipedia, "Zechariah@Luk.1.5").unwrap().title, "Zechariah (New Testament figure)");
        // the owner's: a warrior at Ziklag, and not Samuel's father
        assert_eq!(look(From::Wikipedia, "Elkanah@1Ch.12.6"), None);
        assert_eq!(look(From::Wikipedia, "Elkanah@1Sa.1.1").unwrap().title, "Elkanah");
        // and none of them for a third
        assert_eq!(look(From::Wikipedia, "Zechariah@1Ch.5.7"), None);
        // the old Britannica writes its verses in Roman numbers
        assert_eq!(look(From::Britannica, "Molech@Lev.18.21").unwrap().title, "1911 Encyclopædia Britannica/Moloch");
        assert_eq!(look(From::Britannica, "Pagiel@Num.1.13"), None);
        // the owner: "Azazel has no Britannica?" None of his own; one on
        // something else speaks of him, by his verse
        let bytes = |_: &str| -> io::Result<Vec<u8>> { Err(io::Error::other("no pictures")) };
        let l = super::look(&Net { json: &pages, bytes: &bytes, pause: std::time::Duration::ZERO }, From::Britannica, &who("Azazel@Lev.16.8"), false).unwrap();
        assert_eq!((l.sure, l.others.iter().map(|c| (c.place.title.as_str(), c.within)).collect::<Vec<_>>()), (None, vec![("1911 Encyclopædia Britannica/Atonement and Day of Atonement", true)]));
    }

    /// Wikipedia, 29 December 2026: "Search is currently too busy".
    #[test]
    fn a_busy_search_never_hides_an_article_nor_says_there_s_none() {
        let busy = |url: &str| if url.contains("list=search") { Err(io::Error::other("too busy")) } else { pages(url) };
        let bytes = |_: &str| -> io::Result<Vec<u8>> { Err(io::Error::other("no pictures")) };
        let net = Net { json: &busy, bytes: &bytes, pause: std::time::Duration::ZERO };
        assert_eq!(find(&net, From::Wikipedia, &who("Molech@Lev.18.21")).unwrap().unwrap().title, "Moloch");
        assert!(find(&net, From::Britannica, &who("Pagiel@Num.1.13")).is_err(), "not sure: try again");
    }

    #[test]
    fn a_part_and_the_old_britannica_are_kept_as_what_they_are() {
        crate::testutil::isolate();
        let bytes = |_: &str| -> io::Result<Vec<u8>> { Err(io::Error::other("no pictures")) };
        let net = Net { json: &pages, bytes: &bytes, pause: std::time::Duration::ZERO };
        assert!(about_with(&net, "person-t-pagiel", From::Wikipedia, &who("Pagiel@Num.1.13")).unwrap());
        let (a, _) = load("person-t-pagiel").unwrap();
        assert_eq!((a.title.as_str(), a.blocks.len()), ("Pagiel", 1));
        assert!(a.url.ends_with("#Pagiel"), "{}", a.url);
        assert!(about_with(&net, "person-t-moloch", From::Britannica, &who("Molech@Lev.18.21")).unwrap());
        let (a, _) = load("person-t-moloch").unwrap();
        assert!(a.from == From::Britannica && a.title == "Moloch" && a.url.starts_with("https://en.wikisource.org/wiki/1911"));
        assert!(matches!(&a.blocks[..], [Block::Para { markup }] if markup.contains("MOLOCH")), "the article, not the page round it: {:?}", a.blocks);
        // nothing: nothing's kept, and it can be asked again
        assert!(!about_with(&net, "person-t-zech", From::Wikipedia, &who("Zechariah@1Ch.5.7")).unwrap());
        assert!(load("person-t-zech").is_none() && going("person-t-zech").is_none());
        // the owner: "if unsure the user picks". What was found is there to
        // choose from, and the one that's picked is kept
        let c = choices("person-t-zech");
        assert!(c.iter().any(|c| c.place.title == "Zechariah (Hebrew prophet)" && c.says == "Biblical prophet"), "{c:?}");
        take_with(&net, "person-t-zech", From::Wikipedia, &c[0].place).unwrap();
        assert!(load("person-t-zech").is_some() && choices("person-t-zech").is_empty());
        // another in its place; and one that can't be got leaves it be
        let other = c.iter().find(|x| x.place != c[0].place).unwrap();
        take_with(&net, "person-t-zech", From::Wikipedia, &other.place).unwrap();
        let words = || match &load("person-t-zech").unwrap().0.blocks[0] { Block::Para { markup } => strip_tags(markup), b => panic!("{b:?}") };
        let now = words();
        assert!(now.starts_with(if other.place.title.contains("prophet") { "The prophet" } else { "The priest" }), "{now}");
        assert!(take_with(&net, "person-t-zech", From::Wikipedia, &Place { title: "Nowhere".into(), section: None }).is_err());
        assert_eq!(words(), now);
        remove("person-t-zech");
        for k in ["person-t-pagiel", "person-t-moloch"] {
            remove(k);
        }
    }

    /// Its article on Numbers, in shape: most of it is in a box of small type,
    /// and was left out.
    #[test]
    fn the_old_britannica_is_read_whole() {
        let html = r#"<div class="mw-parser-output"><div class="ws-noexport"><p>See also Wikipedia</p></div>
            <div class="prp-pages-output"><p><b>NUMBERS,</b> the fourth book.</p>
            <div style="font-size: 92%"><p>It falls into three.</p><div><p>First, Sinai.</p></div></div>
            <p>Last words.</p></div></div>"#;
        let (blocks, _) = parse(html);
        let says: Vec<&str> = blocks.iter().map(|b| match b { Block::Para { markup } => markup.as_str(), _ => "" }).collect();
        assert_eq!(says, ["<b>NUMBERS,</b> the fourth book.", "It falls into three.", "First, Sinai.", "Last words."]);
    }

    /// Each book's article in the Britannica is there.
    #[test]
    #[ignore = "needs the internet; run with --ignored download_urls"]
    fn download_urls_britannica_on_the_books() {
        let all: std::collections::BTreeSet<String> = bible_core::v11n::kjv().books.iter().map(|b| b.osis.as_str()).chain(["Tob", "Jdt", "Wis", "Sir", "Bar", "EpJer", "1Macc", "1Esd", "2Esd", "PrMan"])
            .filter_map(|b| bible_core::intros::intro(b)).filter(|i| !i.britannica.is_empty()).map(|i| format!("{EB}{}", i.britannica)).collect();
        let all: Vec<String> = all.into_iter().collect();
        assert!(all.len() > 50);
        let bad = missing(From::Britannica, &all.iter().map(|t| t.trim_start_matches(EB)).collect::<Vec<_>>());
        assert!(bad.is_empty(), "no such article: {bad:?}");
    }

    /// As the app asks, but when the site says "too many" (429) it's left
    /// alone for a while and asked again: 163 articles in a row are.
    fn patient(url: &str) -> io::Result<serde_json::Value> {
        for _ in 0..8 {
            match get_json(url) {
                Err(e) if e.to_string().contains("429") => std::thread::sleep(std::time::Duration::from_secs(45)),
                r => return r,
            }
        }
        get_json(url)
    }

    fn calm() -> Net<'static> {
        Net { json: &patient, bytes: &get_retry, pause: std::time::Duration::from_secs(2) }
    }

    /// Which of these titles no article there has. (Asks the site.)
    pub fn missing(from: From, titles: &[&str]) -> Vec<String> {
        let before = if from == From::Britannica { EB } else { "" };
        let mut bad = vec![];
        for some in titles.chunks(50) {
            let names: Vec<String> = some.iter().map(|t| format!("{before}{t}")).collect();
            let j = patient(&format!("{}?action=query&format=json&formatversion=2&redirects=1&titles={}", from.api(), urlencoding::encode(&names.join("|")))).unwrap();
            bad.extend(j["query"]["pages"].as_array().unwrap().iter().filter(|p| p["missing"].as_bool() == Some(true)).map(|p| p["title"].to_string()));
        }
        bad
    }

    #[test]
    fn verses_are_read_however_they_re_written() {
        let has = |t: &str, b: &str, c, v| cited(t).contains(&(b.to_string(), c, v));
        assert!(has("Numbers 7:72, 77", "Num", 7, 77) && has("Num 31:1-8", "Num", 31, 8));
        assert!(has("in 1\u{a0}Kings xi. 7, always", "1Kgs", 11, 7) && has("(Jer. vii. 31)", "Jer", 7, 31));
        assert_eq!((roman("xxiii"), roman("iv"), roman("Lev")), (Some(23), Some(4), None));
    }

    /// Every article the timeline names is there, and is one.
    #[test]
    #[ignore = "needs the internet; run with --ignored download_urls"]
    fn download_urls_timeline_articles() {
        let all: std::collections::BTreeSet<&str> = bible_core::timeline::timeline().events.iter().map(|e| e.wiki.as_str()).collect();
        let all: Vec<&str> = all.into_iter().collect();
        let mut bad = vec![];
        for some in all.chunks(50) {
            let j = patient(&format!("{}?action=query&format=json&formatversion=2&redirects=1&prop=description&titles={}", From::Wikipedia.api(), urlencoding::encode(&some.join("|")))).unwrap();
            for p in j["query"]["pages"].as_array().unwrap() {
                if p["missing"].as_bool() == Some(true) || p["description"].as_str().unwrap_or("").contains("Topics referred to") {
                    bad.push(p["title"].to_string());
                }
            }
        }
        assert!(bad.is_empty(), "no such article: {bad:?}");
    }

    /// The owner: "always look up these people". Each title that's written in
    /// is there, and is on them: it names verses of theirs.
    #[test]
    #[ignore = "needs the internet; run with --ignored download_urls"]
    fn download_urls_the_article_on_everyone_well_known() {
        let mut wrong = vec![];
        for (id, title) in crate::characters::WIKIPEDIA {
            std::thread::sleep(std::time::Duration::from_millis(1500));
            let w = who(id);
            let j = match patient(&format!("{}?action=parse&format=json&formatversion=2&redirects=1&prop=text&page={}", From::Wikipedia.api(), urlencoding::encode(title))) {
                Ok(j) => j,
                Err(e) => {
                    wrong.push(format!("{id} {title}: {e}"));
                    continue;
                }
            };
            let html = j["parse"]["text"].as_str().unwrap_or("");
            let said = cited(&strip_tags(html));
            let n = |v: &HashSet<(String, u16, u16)>| said.intersection(v).count();
            let (mine, most) = (n(&w.verses), w.others.iter().map(n).max().unwrap_or(0));
            println!("LOOKED {id} {title} -> {}: {mine} of theirs, {most} of others", j["parse"]["title"]);
            // (these four cite no verse in a way we read; each is on them)
            let seen = ["Jesse", "Rebecca", "Bartholomew the Apostle", "Omri"].contains(title);
            if !seen && (mine == 0 || mine < most) {
                // (a list of namesakes cites none of their verses either)
                wrong.push(format!("{id} {title} -> {}: {mine} of theirs, {most} of others", j["parse"]["title"]));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// The real ones, for people the owner looked up.
    #[test]
    #[ignore = "needs the internet; run with --ignored download_urls"]
    fn download_urls_articles_on_people() {
        // (a pause between them, as between two people looking)
        for (id, want) in [("Molech@Lev.18.21", "Moloch"), ("Pagiel@Num.1.13", "Pagiel"), ("Ruth@Rut.1.4", "Book of Ruth"), ("Nicodemus@Jhn.3.1", "Nicodemus"), ("Zechariah@Luk.1.5", "Zechariah, father of John the Baptist")] {
            std::thread::sleep(std::time::Duration::from_secs(3));
            let got = find(&calm(), From::Wikipedia, &who(id)).unwrap_or_else(|e| panic!("{id}: {e}"));
            println!("{id}: {got:?}");
            let name = got.as_ref().map(|p| p.section.as_ref().map_or(p.title.clone(), |s| s.1.clone())).unwrap_or_default();
            assert!(name.starts_with(want), "{id}: {got:?}");
        }
        // the owner's: not Samuel's father
        let got = find(&calm(), From::Wikipedia, &who("Elkanah@1Ch.12.6")).unwrap();
        assert!(got.as_ref().is_none_or(|p| p.title != "Elkanah"), "{got:?}");
        assert!(find(&calm(), From::Britannica, &who("Molech@Lev.18.21")).unwrap().is_some());
    }
}
