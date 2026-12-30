//! Installed SWORD modules: finding them on disk and reading verse-keyed text
//! (zText, zText4, zCom, zCom4, RawText, RawText4, RawCom, RawCom4).
//!
//! This is an independent implementation of the published SWORD file formats.

use crate::conf::{decode, Conf};
use crate::markup::{self, Span};
use bible_core::refs::Ref;
use bible_core::v11n::{self, System};
use flate2::read::ZlibDecoder;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Bible,
    Commentary,
    Lexicon,
    Devotional,
    Book,
    Other,
}

impl Kind {
    pub fn from_conf(c: &Conf) -> Kind {
        let drv = c.get_or("ModDrv", "").to_ascii_lowercase();
        let cat = c.get_or("Category", "");
        if c.all("Feature").contains(&"DailyDevotion") || cat == "Daily Devotional" {
            return Kind::Devotional;
        }
        // some dictionaries and glossaries are stored like Bibles; their
        // category says what they are
        let c_low = cat.to_ascii_lowercase();
        if c_low.contains("lexicon") || c_low.contains("dictionar") || c_low.contains("glossar") {
            return Kind::Lexicon;
        }
        if drv.contains("text") {
            Kind::Bible
        } else if drv.contains("com") || drv == "rawfiles" {
            // RawFiles: a personal commentary, one file per verse (Xiphos's)
            Kind::Commentary
        } else if drv.contains("ld") {
            Kind::Lexicon
        } else if drv.contains("genbook") {
            Kind::Book
        } else {
            Kind::Other
        }
    }
    pub fn label(&self) -> &'static str {
        match self {
            Kind::Bible => "Bibles",
            Kind::Commentary => "Commentaries",
            Kind::Lexicon => "Dictionaries and lexicons",
            Kind::Devotional => "Devotionals",
            Kind::Book => "Books",
            Kind::Other => "Other",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Driver {
    ZText { size4: bool },
    Raw { size4: bool },
    /// RawFiles: a RawCom index whose entries name the file holding each
    /// verse's text (a personal commentary)
    Files,
    Ld(crate::ld::LdKind),
    GenBook,
    Unsupported,
}

#[derive(Debug, Clone, Copy)]
struct Entry {
    block: u32,
    offset: u32,
    size: u32,
}

#[derive(Default)]
struct Testament {
    loaded: bool,
    entries: Vec<Entry>,
    blocks: Vec<(u32, u32, u32)>, // offset, compressed size, uncompressed size
}

pub struct Module {
    pub name: String,
    pub conf: Conf,
    pub kind: Kind,
    /// SWORD library root that holds mods.d/ and modules/
    pub root: PathBuf,
    pub user_installed: bool,
    driver: Driver,
    data_dir: PathBuf,
    v11n: &'static System,
    /// first letter of BlockType: zText files are named ot.bz?, ot.cz?, ot.vz?
    block_letter: char,
    testaments: Mutex<[Testament; 2]>,
    cache: Mutex<HashMap<(u8, u32), Arc<Vec<u8>>>>,
    ld: std::sync::OnceLock<Option<Arc<crate::ld::Ld>>>,
    book: std::sync::OnceLock<Option<Arc<crate::genbook::GenBook>>>,
    /// every verse in plain words, for searching: read once, then kept
    plain: std::sync::OnceLock<Vec<(Ref, String)>>,
}

impl std::fmt::Debug for Module {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Module({})", self.name)
    }
}

impl Module {
    pub fn open(conf: Conf, root: &Path, user_installed: bool) -> Module {
        let drv = conf.get_or("ModDrv", "").to_ascii_lowercase();
        let compress_ok = conf
            .get_or("CompressType", "ZIP")
            .eq_ignore_ascii_case("ZIP");
        let locked = conf.get("CipherKey").is_some();
        let driver = match drv.as_str() {
            _ if locked => Driver::Unsupported,
            "ztext" | "zcom" if compress_ok => Driver::ZText { size4: false },
            "ztext4" | "zcom4" if compress_ok => Driver::ZText { size4: true },
            "rawtext" | "rawcom" => Driver::Raw { size4: false },
            "rawtext4" | "rawcom4" => Driver::Raw { size4: true },
            "rawfiles" => Driver::Files,
            "rawld" => Driver::Ld(crate::ld::LdKind::Raw { size4: false }),
            "rawld4" => Driver::Ld(crate::ld::LdKind::Raw { size4: true }),
            "zld" if compress_ok => Driver::Ld(crate::ld::LdKind::Z),
            "rawgenbook" => Driver::GenBook,
            _ => Driver::Unsupported,
        };
        // a DataPath reaching outside its library is never read
        let (driver, data_dir) = match conf.data_path() {
            Some(dp) => (driver, root.join(dp)),
            None => (Driver::Unsupported, root.join("mods.d").join("-")),
        };
        let v11n = v11n::system(conf.get_or("Versification", "KJV"));
        let block_letter = block_letter(&conf);
        Module {
            name: conf.name.clone(),
            kind: Kind::from_conf(&conf),
            conf,
            root: root.to_path_buf(),
            user_installed,
            driver,
            data_dir,
            v11n,
            block_letter,
            testaments: Mutex::new([Testament::default(), Testament::default()]),
            cache: Mutex::new(HashMap::new()),
            ld: std::sync::OnceLock::new(),
            book: std::sync::OnceLock::new(),
            plain: Default::default(),
        }
    }

    /// Dictionary / lexicon / devotional data, for RawLD and zLD modules.
    pub fn ld(&self) -> Option<Arc<crate::ld::Ld>> {
        self.ld
            .get_or_init(|| match self.driver {
                Driver::Ld(k) => crate::ld::Ld::open(&self.data_dir, k).ok().map(Arc::new),
                _ => None,
            })
            .clone()
    }

    /// Table of contents and text, for general books.
    pub fn genbook(&self) -> Option<Arc<crate::genbook::GenBook>> {
        self.book
            .get_or_init(|| match self.driver {
                Driver::GenBook => crate::genbook::GenBook::open(&self.data_dir)
                    .ok()
                    .map(Arc::new),
                _ => None,
            })
            .clone()
    }

    /// Lexicon for Greek or Hebrew Strong's numbers?
    pub fn strongs_lang(&self) -> Option<char> {
        let f = self.conf.all("Feature");
        if f.contains(&"GreekDef") {
            Some('G')
        } else if f.contains(&"HebrewDef") {
            Some('H')
        } else {
            None
        }
    }

    /// The file a module's picture refers to (`<img src="/images/x.jpg">`),
    /// looked up from the module's data folder upwards. Never outside the
    /// module's root.
    pub fn picture(&self, src: &str) -> Option<PathBuf> {
        let rel = src.trim_start_matches("./").trim_start_matches('/');
        if rel.split(['/', '\\']).any(|c| c == "..") {
            return None;
        }
        let mut dir = Some(self.data_dir.as_path());
        while let Some(d) = dir {
            let f = d.join(rel);
            if f.is_file() {
                return Some(f);
            }
            if d == self.root {
                break;
            }
            dir = d.parent().filter(|p| p.starts_with(&self.root));
        }
        None
    }

    pub fn description(&self) -> String {
        self.conf
            .get("Description")
            .unwrap_or(&self.name)
            .to_string()
    }
    pub fn abbreviation(&self) -> String {
        self.conf
            .get("Abbreviation")
            .unwrap_or(&self.name)
            .to_string()
    }
    pub fn lang(&self) -> String {
        self.conf.get_or("Lang", "en").to_string()
    }
    pub fn source_type(&self) -> &str {
        self.conf.get_or("SourceType", "Plaintext")
    }
    pub fn versification(&self) -> &'static System {
        self.v11n
    }
    pub fn is_readable(&self) -> bool {
        match self.driver {
            Driver::Unsupported => false,
            Driver::ZText { .. } | Driver::Raw { .. } | Driver::Files => {
                matches!(self.kind, Kind::Bible | Kind::Commentary)
            }
            Driver::Ld(_) | Driver::GenBook => true,
        }
    }
    pub fn is_locked(&self) -> bool {
        self.conf.get("CipherKey").is_some()
    }
    pub fn license(&self) -> String {
        self.conf
            .get("DistributionLicense")
            .or(self.conf.get("ShortCopyright"))
            .or(self.conf.get("Copyright"))
            .unwrap_or("See module information")
            .to_string()
    }

    /// Number of index entries a testament file should have for this versification.
    fn expected_entries(&self, t: u8) -> usize {
        let books = &self.v11n.books;
        let range = if t == 1 {
            0..self.v11n.ot_books
        } else {
            self.v11n.ot_books..books.len()
        };
        if range.is_empty() {
            return 0;
        }
        2 + books[range]
            .iter()
            .map(|b| 1 + b.verses.iter().map(|v| 1 + *v as usize).sum::<usize>())
            .sum::<usize>()
    }

    fn load_testament(&self, t: u8) -> std::io::Result<()> {
        let mut ts = self.testaments.lock().unwrap_or_else(|e| e.into_inner());
        let slot = &mut ts[(t - 1) as usize];
        if slot.loaded {
            return Ok(());
        }
        slot.loaded = true;
        let pre = if t == 1 { "ot" } else { "nt" };
        match self.driver {
            Driver::ZText { size4 } => {
                let l = self.block_letter;
                let bzv = fs::read(self.data_dir.join(format!("{pre}.{l}zv")))?;
                // trust the file over the driver name: some modules labelled zCom4 use 2-byte sizes
                let expected = self.expected_entries(t);
                let width = if expected > 0 && bzv.len() == expected * 12 {
                    12
                } else if expected > 0 && bzv.len() == expected * 10 {
                    10
                } else if size4 {
                    12
                } else {
                    10
                };
                let size4 = width == 12;
                slot.entries = bzv
                    .chunks_exact(width)
                    .map(|c| Entry {
                        block: u32::from_le_bytes(c[0..4].try_into().unwrap()),
                        offset: u32::from_le_bytes(c[4..8].try_into().unwrap()),
                        size: if size4 {
                            u32::from_le_bytes(c[8..12].try_into().unwrap())
                        } else {
                            u16::from_le_bytes(c[8..10].try_into().unwrap()) as u32
                        },
                    })
                    .collect();
                let bzs = fs::read(self.data_dir.join(format!("{pre}.{l}zs")))?;
                slot.blocks = bzs
                    .chunks_exact(12)
                    .map(|c| {
                        (
                            u32::from_le_bytes(c[0..4].try_into().unwrap()),
                            u32::from_le_bytes(c[4..8].try_into().unwrap()),
                            u32::from_le_bytes(c[8..12].try_into().unwrap()),
                        )
                    })
                    .collect();
            }
            Driver::Raw { .. } | Driver::Files => {
                let size4 = matches!(self.driver, Driver::Raw { size4: true });
                let vss = fs::read(self.data_dir.join(format!("{pre}.vss")))?;
                let width = if size4 { 8 } else { 6 };
                slot.entries = vss
                    .chunks_exact(width)
                    .map(|c| Entry {
                        block: 0,
                        offset: u32::from_le_bytes(c[0..4].try_into().unwrap()),
                        size: if size4 {
                            u32::from_le_bytes(c[4..8].try_into().unwrap())
                        } else {
                            u16::from_le_bytes(c[4..6].try_into().unwrap()) as u32
                        },
                    })
                    .collect();
            }
            _ => {}
        }
        Ok(())
    }

    fn block(&self, t: u8, b: u32) -> Option<Arc<Vec<u8>>> {
        if let Some(v) = self.cache.lock().unwrap_or_else(|e| e.into_inner()).get(&(t, b)) {
            return Some(v.clone());
        }
        let (off, csize, _usize) = {
            let ts = self.testaments.lock().unwrap_or_else(|e| e.into_inner());
            *ts[(t - 1) as usize].blocks.get(b as usize)?
        };
        let pre = if t == 1 { "ot" } else { "nt" };
        let mut f =
            File::open(self.data_dir.join(format!("{pre}.{}zz", self.block_letter))).ok()?;
        f.seek(SeekFrom::Start(off as u64)).ok()?;
        let mut comp = vec![0u8; csize as usize];
        f.read_exact(&mut comp).ok()?;
        let mut out = Vec::new();
        ZlibDecoder::new(&comp[..]).read_to_end(&mut out).ok()?;
        let arc = Arc::new(out);
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if cache.len() > 24 {
            cache.clear();
        }
        cache.insert((t, b), arc.clone());
        Some(arc)
    }

    /// Raw markup for a verse, or None if the module has no text there.
    pub fn raw_entry(&self, book: &str, chapter: u16, verse: u16) -> Option<String> {
        let slot = self.v11n.slot_for(book, chapter, verse)?;
        self.load_testament(slot.testament).ok()?;
        let e = {
            let ts = self.testaments.lock().unwrap_or_else(|e| e.into_inner());
            *ts[(slot.testament - 1) as usize].entries.get(slot.index)?
        };
        if e.size == 0 {
            return None;
        }
        let bytes = match self.driver {
            Driver::ZText { .. } => {
                let blk = self.block(slot.testament, e.block)?;
                blk.get(e.offset as usize..(e.offset as usize).checked_add(e.size as usize)?)?
                    .to_vec()
            }
            Driver::Raw { .. } => {
                let pre = if slot.testament == 1 { "ot" } else { "nt" };
                let mut f = File::open(self.data_dir.join(pre)).ok()?;
                f.seek(SeekFrom::Start(e.offset as u64)).ok()?;
                let mut buf = vec![0u8; e.size as usize];
                f.read_exact(&mut buf).ok()?;
                buf
            }
            Driver::Files => {
                let pre = if slot.testament == 1 { "ot" } else { "nt" };
                let mut f = File::open(self.data_dir.join(pre)).ok()?;
                f.seek(SeekFrom::Start(e.offset as u64)).ok()?;
                let mut name = vec![0u8; e.size as usize];
                f.read_exact(&mut name).ok()?;
                let name = String::from_utf8_lossy(&name).trim_end_matches(['\0', '\r', '\n']).to_string();
                // only a plain file name in the module's own folder
                if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.') || name.starts_with('.') {
                    return None;
                }
                fs::read(self.data_dir.join(name)).ok()?
            }
            _ => return None,
        };
        let s = decode(&bytes);
        let s = crate::markup::without_usfm(s.trim_end_matches(['\0', '\r', '\n']));
        if s.trim().is_empty() {
            None
        } else {
            Some(s)
        }
    }

    pub fn render(&self, raw: &str) -> Vec<Span> {
        markup::render(self.source_type(), raw)
    }

    pub fn verse_spans(&self, book: &str, chapter: u16, verse: u16) -> Option<Vec<Span>> {
        self.raw_entry(book, chapter, verse)
            .map(|r| self.render(&r))
    }

    pub fn verse_plain(&self, book: &str, chapter: u16, verse: u16) -> Option<String> {
        self.raw_entry(book, chapter, verse)
            .map(|r| markup::plain(self.source_type(), &r))
    }

    /// All verses of a chapter that have text: (verse number, spans).
    pub fn chapter(&self, book: &str, chapter: u16) -> Vec<(u16, Vec<Span>)> {
        let Some(b) = self.v11n.book(book) else {
            return vec![];
        };
        (1..=b.verse_count(chapter))
            .filter_map(|v| self.verse_spans(book, chapter, v).map(|s| (v, s)))
            .collect()
    }

    /// Commentary entry for a verse; walks back to the nearest preceding entry when a
    /// commentary covers a range of verses with one note.
    pub fn commentary_for(&self, book: &str, chapter: u16, verse: u16) -> Option<(u16, Vec<Span>)> {
        let mut v = verse.max(1);
        loop {
            if let Some(s) = self.verse_spans(book, chapter, v) {
                return Some((v, s));
            }
            if v <= 1 || verse - v >= 12 {
                return None;
            }
            v -= 1;
        }
    }

    /// Whether it has anything at all on a book.
    pub fn covers(&self, book: &str) -> bool {
        self.v11n.book(book).is_some_and(|b| (1..=b.chapters()).any(|c| (0..=b.verse_count(c)).any(|v| self.raw_entry(book, c, v).is_some_and(|e| !e.trim().is_empty()))))
    }

    /// Books this module actually contains, in canonical order.
    pub fn books(&self) -> Vec<String> {
        self.v11n
            .books
            .iter()
            .filter(|b| {
                (1..=b.chapters().min(3)).any(|c| {
                    (1..=b.verse_count(c).min(4)).any(|v| self.raw_entry(&b.osis, c, v).is_some())
                })
            })
            .map(|b| b.osis.clone())
            .collect()
    }

    /// Case-insensitive search through every verse. Strong's numbers ("G25", "H430")
    /// match tagged words. Calls `progress` with a 0..1 fraction now and then.
    pub fn search(
        &self,
        query: &str,
        limit: usize,
        mut progress: impl FnMut(f64),
    ) -> Vec<(Ref, String)> {
        let q = fold(query);
        if q.is_empty() {
            return vec![];
        }
        let strong = {
            let u = query.trim().to_uppercase();
            let mut c = u.chars();
            matches!(c.next(), Some('G') | Some('H'))
                && c.clone().count() > 0
                && c.all(|d| d.is_ascii_digit())
        }
        .then(|| query.trim().to_uppercase());
        let n = self.v11n.books.len();
        let mut out = Vec::new();
        if strong.is_none() {
            // "Mary" before "summary": the word itself first, each in the
            // Bible's order
            let (mut whole, mut inside) = (vec![], vec![]);
            let titles = self.psalm_titles();
            for (r, text) in self.plain_verses(&mut progress) {
                let mut low = fold(text);
                let mut found = text.clone();
                if !low.contains(&q) {
                    // a psalm's title is found too, and shown with its verse
                    let Some(t) = titles.get(&r.chapter).filter(|_| r.verse == 1 && r.book == "Ps") else { continue };
                    found = format!("{t} {text}");
                    low = fold(&found);
                }
                if low.contains(&q) {
                    if has_word(&low, &q) { &mut whole } else { &mut inside }.push((r.clone(), found));
                }
            }
            whole.append(&mut inside);
            whole.truncate(limit);
            progress(1.0);
            return whole;
        }
        for (i, b) in self.v11n.books.iter().enumerate() {
            progress(i as f64 / n as f64);
            for c in 1..=b.chapters() {
                for v in 1..=b.verse_count(c) {
                    let Some(raw) = self.raw_entry(&b.osis, c, v) else {
                        continue;
                    };
                    let hit = match &strong {
                        Some(s) => self.render(&raw).iter().any(|sp| {
                            sp.strong
                                .as_deref()
                                .map(|x| {
                                    x.trim_start_matches(['G', 'H']).trim_start_matches('0')
                                        == s[1..].trim_start_matches('0')
                                        && x.starts_with(&s[..1])
                                })
                                .unwrap_or(false)
                        }),
                        None => markup::plain(self.source_type(), &raw)
                            .to_lowercase()
                            .contains(&q),
                    };
                    if hit {
                        out.push((
                            Ref::new(&b.osis, c, v),
                            markup::plain(self.source_type(), &raw),
                        ));
                        if out.len() >= limit {
                            return out;
                        }
                    }
                }
            }
        }
        progress(1.0);
        out
    }
}

/// Text as it's searched: "the lord’s" and "the lord's", "Judæa" and "Judaea"
/// are the same, and so are one space and two.
pub fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for w in text.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        for c in w.chars().flat_map(char::to_lowercase) {
            match c {
                '’' | '‘' | 'ʼ' => out.push('\''),
                '“' | '”' => out.push('"'),
                'æ' => out.push_str("ae"),
                'œ' => out.push_str("oe"),
                c => out.push(c),
            }
        }
    }
    out
}

/// How many letters to change, add or take away (or two to swap) to get from
/// one word to the other.
fn edits(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, c) in d[0].iter_mut().enumerate() {
        *c = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let same = usize::from(a[i - 1] != b[j - 1]);
            let mut n = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + same);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                n = n.min(d[i - 2][j - 2] + 1);
            }
            d[i][j] = n;
        }
    }
    d[a.len()][b.len()]
}

/// Whether `text` has `q` as words of its own, not inside a longer one.
fn has_word(text: &str, q: &str) -> bool {
    text.match_indices(q).any(|(i, _)| {
        !text[..i].chars().next_back().is_some_and(char::is_alphanumeric) && !text[i + q.len()..].chars().next().is_some_and(char::is_alphanumeric)
    })
}

/// English words too common to look for.
const COMMON: &[&str] = &[
    "a", "an", "the", "of", "and", "to", "in", "is", "are", "was", "were", "be", "that", "for", "it", "his", "he", "her", "she", "him", "i", "you", "your", "my", "we", "our", "they",
    "their", "them", "this", "with", "on", "as", "at", "by", "from", "so", "us", "me", "do", "does", "did", "not", "or", "but", "what", "who", "how", "about", "says", "verse", "bible",
];

/// Words that only look as if they had an ending.
const WHOLE: &[&str] = &[
    "priest", "forest", "harvest", "tempest", "request", "conquest", "interest", "honest", "earnest", "manifest", "molest", "protest", "breakfast", "elisabeth", "nazareth", "bethlehem",
    "evening", "morning", "nothing", "something", "spring", "string", "darling", "lightning", "hundred", "wicked", "sacred", "naked", "wretched", "moses", "jesus", "james", "judas", "thomas",
];

/// Forms no ending explains.
const IRREGULAR: &[(&str, &str)] = &[
    ("gave", "give"), ("given", "give"), ("came", "come"), ("went", "go"), ("gone", "go"), ("saith", "say"), ("said", "say"), ("sent", "send"), ("made", "make"), ("knew", "know"),
    ("known", "know"), ("saw", "see"), ("seen", "see"), ("spoke", "speak"), ("spake", "speak"), ("spoken", "speak"), ("wrote", "write"), ("written", "write"), ("died", "die"), ("dying", "die"),
    ("children", "child"), ("men", "man"), ("women", "woman"), ("feet", "foot"), ("brethren", "brother"), ("fell", "fall"), ("fallen", "fall"), ("lost", "lose"), ("found", "find"),
    ("begotten", "beget"), ("begat", "beget"), ("chosen", "choose"), ("chose", "choose"), ("taught", "teach"), ("brought", "bring"), ("bought", "buy"), ("wives", "wife"), ("lives", "life"), ("knives", "knife"), ("wolves", "wolf"), ("calves", "calf"), ("leaves", "leaf"), ("loaves", "loaf"), ("thieves", "thief"), ("rose", "rise"), ("risen", "rise"),
];

/// What a word's forms share: love, loves, loved, loveth and loving are one.
pub fn word_root(w: &str) -> String {
    let w = fold(w);
    let w = w.strip_suffix("'s").or_else(|| w.strip_suffix("’s")).unwrap_or(&w).to_string();
    // "priest" isn't a form of "pri", nor "forest" of "for"
    if let Some(whole) = WHOLE.iter().find(|n| **n == w || w.strip_suffix('s') == Some(n)) {
        return whole.to_string();
    }
    let mut r = IRREGULAR.iter().find(|(f, _)| *f == w).map(|(_, b)| b.to_string()).unwrap_or(w);
    for end in ["ing", "eth", "est", "ed", "es", "s"] {
        if r.is_ascii() && r.ends_with(end) && r.len() >= end.len() + 3 && !(end == "s" && r.ends_with("ss")) {
            r.truncate(r.len() - end.len());
            break;
        }
    }
    // stopped, stop; carries, carry; love, lov(ed)
    let b = r.as_bytes();
    if r.is_ascii() && b.len() > 3 && b[b.len() - 1] == b[b.len() - 2] && !b"lsaeo".contains(&b[b.len() - 1]) {
        r.pop();
    }
    if r.is_ascii() && r.len() > 3 {
        if r.ends_with('e') {
            r.pop();
        }
        if r.ends_with('y') {
            r.pop();
            r.push('i');
        }
    }
    r
}

fn roots_of(text: &str) -> Vec<String> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '’')).filter(|w| !w.is_empty()).map(word_root).collect()
}

/// The words of a search worth looking for, by their roots; none when a
/// phrase has only one.
pub fn query_roots(query: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for w in query.split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '’')).filter(|w| !w.is_empty()) {
        if COMMON.contains(&w.to_lowercase().as_str()) {
            continue;
        }
        let r = word_root(w);
        if !out.contains(&r) {
            out.push(r);
        }
    }
    // "remain in me" is more than "remain": too little to go by
    if out.len() == 1 && query.split_whitespace().count() > 1 {
        out.clear();
    }
    out
}

/// How close together a verse has all the words: the length in words of the
/// shortest stretch that holds each of them. None when one is missing.
fn closeness(verse: &[String], want: &[String]) -> Option<usize> {
    let mut last: Vec<Option<usize>> = vec![None; want.len()];
    let mut best: Option<usize> = None;
    for (i, w) in verse.iter().enumerate() {
        let Some(k) = want.iter().position(|x| x == w) else { continue };
        last[k] = Some(i);
        if let Some(first) = last.iter().copied().collect::<Option<Vec<_>>>().and_then(|v| v.into_iter().min()) {
            let len = i - first + 1;
            best = Some(best.map_or(len, |b| b.min(len)));
        }
    }
    best
}

impl Module {
    /// Every verse in plain words. The first time it's read from the disk, by
    /// a few threads at once; a search after that has it at hand.
    fn plain_verses(&self, tell: &mut dyn FnMut(f64)) -> &[(Ref, String)] {
        self.plain.get_or_init(|| {
            let books = &self.v11n.books;
            let hands = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 6);
            let next = std::sync::atomic::AtomicUsize::new(0);
            let (tx, rx) = std::sync::mpsc::channel();
            let mut read: Vec<(usize, Vec<(Ref, String)>)> = vec![];
            std::thread::scope(|s| {
                for _ in 0..hands {
                    let (tx, next) = (tx.clone(), &next);
                    s.spawn(move || loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(b) = books.get(i) else { break };
                        let verses = (1..=b.chapters()).flat_map(|c| (1..=b.verse_count(c)).map(move |v| (c, v)));
                        let has = verses.filter_map(|(c, v)| self.raw_entry(&b.osis, c, v).map(|raw| (Ref::new(&b.osis, c, v), markup::plain(self.source_type(), &raw)))).collect();
                        let _ = tx.send((i, has));
                    });
                }
                drop(tx);
                for (n, got) in rx.iter().enumerate() {
                    read.push(got);
                    tell((n + 1) as f64 / books.len() as f64);
                }
            });
            read.sort_by_key(|(i, _)| *i);
            read.into_iter().flat_map(|(_, v)| v).collect()
        })
    }

    /// The psalms' own titles ("A Song of degrees."), by psalm: part of the
    /// text, though they have no verse. Headings an editor added aren't.
    fn psalm_titles(&self) -> HashMap<u16, String> {
        let Some(b) = self.v11n.book("Ps") else { return HashMap::new() };
        let one = |c: u16| {
            let raw = self.raw_entry("Ps", c, 1).filter(|raw| raw.contains("type=\"psalm\""))?;
            let words: String = self.render(&raw).iter().filter(|s| s.title && s.note.is_none()).map(|s| s.text.as_str()).collect();
            let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
            (!words.is_empty()).then_some((c, words))
        };
        (1..=b.chapters()).filter_map(one).collect()
    }

    /// Verses with all the words of a search but one ("quiet small voice"),
    /// closest together first: for one half remembered.
    pub fn search_most(&self, query: &str, limit: usize) -> Vec<(Ref, String)> {
        let mut want = query_roots(query);
        if want.len() < 3 {
            return vec![];
        }
        // a whole paragraph pasted in: its first words are enough to go by
        want.truncate(12);
        let fewer: Vec<Vec<String>> = (0..want.len()).map(|k| want.iter().enumerate().filter(|(i, _)| *i != k).map(|(_, w)| w.clone()).collect()).collect();
        let mut out: Vec<(usize, Ref, String)> = vec![];
        for (r, text) in self.plain_verses(&mut |_| {}) {
            let roots = roots_of(text);
            if let Some(n) = fewer.iter().filter_map(|w| closeness(&roots, w)).min() {
                out.push((n, r.clone(), text.clone()));
            }
        }
        out.sort_by_key(|(n, _, _)| *n);
        out.into_iter().take(limit).map(|(_, r, t)| (r, t)).collect()
    }

    /// The same words as this Bible spells them, when one isn't in it:
    /// "divorse" is "divorce". None when they all are, or nothing is near.
    pub fn respelt(&self, query: &str) -> Option<String> {
        let mut seen: HashMap<String, usize> = HashMap::new();
        for (_, t) in self.plain_verses(&mut |_| {}) {
            for w in fold(t).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()) {
                *seen.entry(w.to_string()).or_default() += 1;
            }
        }
        let mut changed = false;
        let out: Vec<String> = fold(query)
            .split_whitespace()
            .map(|w| {
                if w.len() < 4 || seen.contains_key(w) || !w.chars().all(char::is_alphabetic) {
                    return w.to_string();
                }
                let far = if w.chars().count() < 7 { 1 } else { 2 };
                let near = seen.iter().filter(|(s, _)| s.len().abs_diff(w.len()) <= far).filter_map(|(s, n)| Some((edits(w, s)).min(9)).filter(|d| *d <= far).map(|d| (d, std::cmp::Reverse(*n), s))).min();
                near.map_or(w.to_string(), |(_, _, s)| {
                    changed = true;
                    s.clone()
                })
            })
            .collect();
        changed.then(|| out.join(" "))
    }

    /// Verses with every word of a search in any of its forms, in any order,
    /// the ones that have them closest together first: for a phrase no verse
    /// has word for word.
    pub fn search_words(&self, query: &str, limit: usize) -> Vec<(Ref, String)> {
        let want = query_roots(query);
        if want.is_empty() {
            return vec![];
        }
        let mut out: Vec<(usize, Ref, String)> = vec![];
        let titles = self.psalm_titles();
        for (r, text) in self.plain_verses(&mut |_| {}) {
            if let Some(n) = closeness(&roots_of(text), &want) {
                out.push((n, r.clone(), text.clone()));
            } else if let Some(t) = titles.get(&r.chapter).filter(|_| r.verse == 1 && r.book == "Ps") {
                let all = format!("{t} {text}");
                if let Some(n) = closeness(&roots_of(&all), &want) {
                    out.push((n, r.clone(), all));
                }
            }
        }
        // (a stable sort: as close as each other, they stay in the Bible's order)
        out.sort_by_key(|(n, _, _)| *n);
        out.into_iter().take(limit).map(|(_, r, t)| (r, t)).collect()
    }
}

pub(crate) fn block_letter(conf: &Conf) -> char {
    match conf
        .get_or("BlockType", "BOOK")
        .to_ascii_uppercase()
        .chars()
        .next()
    {
        Some('C') => 'c',
        Some('V') => 'v',
        _ => 'b',
    }
}

/// All SWORD library roots we look in, user-writable one first.
pub fn default_roots() -> Vec<(PathBuf, bool)> {
    let mut v = Vec::new();
    if let Ok(p) = std::env::var("SWORD_PATH") {
        // the path separator is ; on Windows, : elsewhere
        let sep = if cfg!(windows) { ';' } else { ':' };
        for part in p.split(sep).filter(|s| !s.is_empty()) {
            v.push((PathBuf::from(part), false));
        }
    }
    v.push((user_root(), true));
    if cfg!(unix) {
        v.push((PathBuf::from("/usr/share/sword"), false));
        v.push((PathBuf::from("/usr/local/share/sword"), false));
    }
    v
}

/// The directory new modules are installed into: ~/.sword on Linux and
/// macOS (shared with other SWORD apps), %APPDATA%\Sword on Windows (where
/// Xiphos and other Windows SWORD apps keep theirs).
pub fn user_root() -> PathBuf {
    // in a Flatpak, modules go in the app's own sandboxed data folder
    // (~/.var/app/io.github.fonzi.Bible/data/sword)
    if std::path::Path::new("/.flatpak-info").exists() {
        if let Some(d) = std::env::var_os("XDG_DATA_HOME") {
            return PathBuf::from(d).join("sword");
        }
    }
    if cfg!(windows) {
        if let Some(a) = std::env::var_os("APPDATA") {
            return PathBuf::from(a).join("Sword");
        }
    }
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".sword")
}

#[derive(Default)]
pub struct Library {
    pub modules: Vec<Arc<Module>>,
}

impl Library {
    pub fn scan() -> Library {
        Library::scan_roots(&default_roots())
    }

    pub fn scan_roots(roots: &[(PathBuf, bool)]) -> Library {
        let mut seen = std::collections::HashSet::new();
        let mut modules = Vec::new();
        for (root, user) in roots {
            let Ok(rd) = fs::read_dir(root.join("mods.d")) else {
                continue;
            };
            let mut files: Vec<PathBuf> = rd
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().map(|x| x == "conf").unwrap_or(false))
                .collect();
            files.sort();
            for f in files {
                let Ok(bytes) = fs::read(&f) else { continue };
                let Some(conf) = Conf::parse(&decode(&bytes)) else {
                    continue;
                };
                if conf.name.eq_ignore_ascii_case("globals")
                    || !seen.insert(conf.name.to_lowercase())
                {
                    continue;
                }
                modules.push(Arc::new(Module::open(conf, root, *user)));
            }
        }
        modules.sort_by_key(|a| a.description().to_lowercase());
        Library { modules }
    }

    pub fn get(&self, name: &str) -> Option<Arc<Module>> {
        self.modules
            .iter()
            .find(|m| m.name.eq_ignore_ascii_case(name))
            .cloned()
    }

    pub fn of_kind(&self, k: Kind) -> Vec<Arc<Module>> {
        self.modules
            .iter()
            .filter(|m| m.kind == k)
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    /// QA: a typed apostrophe found nothing, "Judea" one verse of 31, and
    /// "forest" every "for".
    #[test]
    fn letters_apart() {
        for (a, b, n) in [("divorse", "divorce", 1), ("sheperd", "shepherd", 1), ("recieve", "receive", 1), ("same", "same", 0), ("abc", "xyz", 3)] {
            assert_eq!(super::edits(a, b), n, "{a} {b}");
        }
    }

    #[test]
    fn words_are_matched_as_people_type_them() {
        assert_eq!(super::fold("The  LORD’s Judæa"), "the lord's judaea");
        for (a, b, same) in [("priests", "priest", true), ("wives", "wife", true), ("forest", "for", false), ("harvests", "harvest", true), ("loveth", "loved", true), ("lord’s", "lord's", true)] {
            assert_eq!(super::word_root(a) == super::word_root(b), same, "{a}, {b}");
        }
    }

    use super::*;

    fn lib() -> Library {
        Library::scan_roots(&[(PathBuf::from("/usr/share/sword"), false)])
    }

    #[test]
    fn reads_kjv_john_3_16() {
        let l = lib();
        let Some(m) = l.get("engKJV2006eb") else {
            eprintln!("KJV module not installed; skipping");
            return;
        };
        let t = m.verse_plain("John", 3, 16).unwrap();
        assert!(t.starts_with("For God so loved the world"), "{t}");
        assert!(t.contains("everlasting life"));
        let g = m.verse_plain("Gen", 1, 1).unwrap();
        assert!(g.starts_with("In the beginning God created"), "{g}");
        let r = m.verse_plain("Rev", 22, 21).unwrap();
        assert!(r.contains("grace"), "{r}");
        let spans = m.verse_spans("John", 3, 16).unwrap();
        assert!(spans.iter().any(|s| s.strong.is_some()));
        assert_eq!(m.chapter("John", 3).len(), 36);
    }

    #[test]
    fn red_letters_and_commentary() {
        let l = lib();
        if let Some(m) = l.get("engKJV2006eb") {
            let spans = m.verse_spans("John", 3, 3).unwrap();
            assert!(spans.iter().any(|s| s.red), "{spans:?}");
        }
        if let Some(c) = l.get("MHCC") {
            let (_, spans) = c.commentary_for("John", 3, 16).unwrap();
            let text: String = spans.iter().map(|s| s.text.as_str()).collect();
            assert!(text.len() > 50, "{text}");
        }
    }

    #[test]
    fn other_formats_and_versifications() {
        let l = lib();
        if let Some(m) = l.get("GerLut1545") {
            let t = m.verse_plain("John", 3, 16).unwrap();
            assert!(t.contains("Gott"), "{t}");
        }
        if let Some(m) = l.get("TR") {
            let t = m.verse_plain("John", 3, 16).unwrap();
            assert!(
                t.contains("θεος")
                    || t.contains("θεὸς")
                    || t.contains("Θεός")
                    || t.contains("θεός"),
                "{t}"
            );
            assert!(!m.books().contains(&"Gen".to_string()));
        }
        if let Some(m) = l.get("engWEB2015eb") {
            assert_eq!(m.versification().name, "NRSVA");
            assert!(m.verse_plain("Tob", 1, 1).is_some());
            assert!(m
                .verse_plain("John", 3, 16)
                .unwrap()
                .contains("God so loved"));
        }
    }

    #[test]
    fn dictionaries_devotionals_books() {
        let roots = [
            (
                PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/testdata")),
                false,
            ),
            (PathBuf::from("/usr/share/sword"), false),
        ];
        let l = Library::scan_roots(&roots);
        let dev = l.get("TestDev").expect("test devotional");
        assert_eq!(dev.kind, Kind::Devotional);
        let (_, t) = dev.ld().unwrap().for_date(11, 16).unwrap();
        assert!(t.contains("November the sixteenth"), "{t}");
        let lex = l.get("TestLex").unwrap();
        assert_eq!(lex.strongs_lang(), Some('G'));
        let (k, t) = lex.ld().unwrap().get("G25").unwrap();
        assert_eq!(k, "G0025");
        assert!(t.contains("to love"));
        assert!(lex.ld().unwrap().get("H430").unwrap().1.contains("elohim"));
        let book = l.get("TestBook").unwrap();
        let gb = book.genbook().unwrap();
        let paths: Vec<&str> = gb.nodes.iter().map(|n| n.path.as_str()).collect();
        assert_eq!(
            paths,
            vec![
                "",
                "/Book I",
                "/Book I/Chapter 1",
                "/Book I/Chapter 2",
                "/Book II",
                "/Book II/Chapter 1"
            ]
        );
        let i = gb.find("/Book I/Chapter 1").unwrap();
        assert!(gb.text(i).unwrap().contains("knowledge of God"));
        assert_eq!(gb.next_with_text(i, true), Some(i + 1));
        if let Some(sg) = l.get("StrongsGreek") {
            let (k, t) = sg.ld().unwrap().get("G25").unwrap();
            assert_eq!(k, "00025");
            assert!(t.to_lowercase().contains("love"), "{t}");
        }
    }

    #[test]
    fn a_word_s_forms_share_a_root() {
        for (a, b) in [("love", "loveth"), ("loves", "loved"), ("loving", "love"), ("carry", "carried"), ("stop", "stopped"), ("gave", "give"), ("Kings", "king"), ("shepherd's", "shepherds"), ("died", "die"), ("cities", "city"), ("bless", "blessed")] {
            assert_eq!(word_root(a), word_root(b), "{a}, {b}");
        }
        for (a, b) in [("world", "word"), ("god", "good"), ("cross", "crown"), ("son", "sun")] {
            assert_ne!(word_root(a), word_root(b), "{a}, {b}");
        }
        assert_eq!(query_roots("the of and"), Vec::<String>::new());
        assert_eq!(query_roots("remain in me"), Vec::<String>::new(), "one word of a phrase says too little");
        assert_eq!(query_roots("loveth").len(), 1);
    }

    #[test]
    fn a_phrase_said_another_way_finds_its_verse_first() {
        let l = lib();
        for bible in ["engKJV2006eb", "engWEB2015eb"] {
            let Some(m) = l.get(bible) else { continue };
            for q in ["God loves the world", "love world god"] {
                assert!(m.search(q, 5, |_| {}).is_empty());
                let first = m.search_words(q, 5).first().map(|(r, _)| r.to_string());
                assert_eq!(first.as_deref(), Some("John 3:16"), "{bible}: {q}");
            }
            assert!(m.search_words("zzyzx love", 5).is_empty());
        }
    }

    #[test]
    fn search_finds_phrase_and_strongs() {
        let l = lib();
        let Some(m) = l.get("engKJV2006eb") else {
            return;
        };
        let hits = m.search("only begotten", 50, |_| {});
        let refs: Vec<String> = hits.iter().map(|(r, _)| r.to_string()).collect();
        assert!(refs.contains(&"John 3:16".to_string()), "{refs:?}");
        assert_eq!(refs.len(), 6, "{refs:?}");
    }
}
