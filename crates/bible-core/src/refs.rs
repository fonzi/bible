//! Bible references: parsing ("Jn 3:16", "Rom. 8:28–30", "John.3.16"), formatting,
//! links (bible://John.3.16) and detection inside free text.

use crate::v11n;
use once_cell::sync::Lazy;
use regex::Regex;
use std::collections::HashMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Ref {
    pub book: String, // OSIS id
    pub chapter: u16,
    pub verse: u16,     // 0 = whole chapter
    pub verse_end: u16, // 0 = single verse
}

impl Ref {
    pub fn new(book: &str, chapter: u16, verse: u16) -> Ref {
        Ref {
            book: book.to_string(),
            chapter,
            verse,
            verse_end: 0,
        }
    }

    /// The book as it's called in the app's language ("Juan").
    pub fn book_name(&self) -> String {
        match LOCAL.get().and_then(|l| l.iter().find(|(o, ..)| *o == self.book)) {
            Some((_, name, _)) => name.to_string(),
            None => self.english_name(),
        }
    }

    /// The book as it's said with a chapter: one of the Psalms is a "Salmo".
    pub fn named(&self) -> String {
        if self.book == "Ps" && LOCAL.get().is_some() { "Salmo".into() } else { self.book_name() }
    }

    /// The book in English: what the notes' files are called, whatever the
    /// language, so a folder stays one folder.
    pub fn english_name(&self) -> String {
        v11n::kjv()
            .book(&self.book)
            .map(|b| b.name.clone())
            .or_else(|| {
                v11n::system("KJVA")
                    .book(&self.book)
                    .map(|b| b.name.clone())
            })
            .unwrap_or_else(|| self.book.clone())
    }

    /// bible://John.3.16 or bible://John.3.16-18
    pub fn uri(&self) -> String {
        let mut s = format!("bible://{}.{}", self.book, self.chapter);
        if self.verse > 0 {
            s.push_str(&format!(".{}", self.verse));
            if self.verse_end > self.verse {
                s.push_str(&format!("-{}", self.verse_end));
            }
        }
        s
    }

    pub fn from_uri(uri: &str) -> Option<Ref> {
        let rest = uri.strip_prefix("bible://")?;
        parse_osis(rest)
    }
}

impl fmt::Display for Ref {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.named(), self.chapter)?;
        if self.verse > 0 {
            write!(f, ":{}", self.verse)?;
            if self.verse_end > self.verse {
                write!(f, "–{}", self.verse_end)?;
            }
        }
        Ok(())
    }
}

/// Parse an OSIS reference such as "John.3.16", "John.3.16-John.3.18" or "Ps.23".
pub fn parse_osis(s: &str) -> Option<Ref> {
    let s = s.trim();
    let (first, second) = match s.split_once('-') {
        Some((a, b)) => (a, Some(b)),
        None => (s, None),
    };
    let mut parts = first.split('.');
    let book = parts.next()?.to_string();
    let chapter: u16 = parts.next().and_then(|c| c.parse().ok()).unwrap_or(1);
    let verse: u16 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    let verse_end = second
        .and_then(|b| b.rsplit('.').next())
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    canonical_book(&book).map(|osis| Ref {
        book: osis,
        chapter,
        verse,
        verse_end,
    })
}

fn norm(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .collect::<String>()
        .to_lowercase()
}

const EXTRA: &[(&str, &[&str])] = &[
    ("Gen", &["ge", "gn", "gen", "genesis"]),
    ("Exod", &["ex", "exo", "exod", "exodus"]),
    ("Lev", &["le", "lv", "lev", "leviticus"]),
    ("Num", &["nu", "nm", "num", "numbers"]),
    ("Deut", &["de", "dt", "deu", "deut", "deuteronomy"]),
    ("Josh", &["jos", "josh", "joshua"]),
    ("Judg", &["jdg", "jdgs", "judg", "judges"]),
    ("Ruth", &["ru", "rth", "ruth"]),
    (
        "1Sam",
        &["1sa", "1sam", "1samuel", "isam", "isamuel", "1stsamuel"],
    ),
    (
        "2Sam",
        &["2sa", "2sam", "2samuel", "iisam", "iisamuel", "2ndsamuel"],
    ),
    ("1Kgs", &["1ki", "1kgs", "1kin", "1kings", "ikings", "1stkings"]),
    ("2Kgs", &["2ki", "2kgs", "2kin", "2kings", "iikings", "2ndkings"]),
    (
        "1Chr",
        &["1ch", "1chr", "1chron", "1chronicles", "ichronicles"],
    ),
    (
        "2Chr",
        &["2ch", "2chr", "2chron", "2chronicles", "iichronicles"],
    ),
    ("Ezra", &["ezr", "ezra"]),
    ("Neh", &["ne", "neh", "nehemiah"]),
    ("Esth", &["es", "est", "esth", "esther"]),
    ("Job", &["jb", "job"]),
    ("Ps", &["ps", "psa", "pss", "psalm", "psalms", "psm"]),
    ("Prov", &["pr", "pro", "prv", "prov", "proverbs"]),
    (
        "Eccl",
        &["ec", "ecc", "eccl", "eccles", "ecclesiastes", "qoh"],
    ),
    (
        "Song",
        &[
            "so",
            "sos",
            "song",
            "songofsongs",
            "songofsolomon",
            "cant",
            "canticles",
        ],
    ),
    ("Isa", &["is", "isa", "isaiah"]),
    ("Jer", &["je", "jer", "jeremiah"]),
    ("Lam", &["la", "lam", "lamentations"]),
    ("Ezek", &["eze", "ezek", "ezk", "ezekiel"]),
    ("Dan", &["da", "dn", "dan", "daniel"]),
    ("Hos", &["ho", "hos", "hosea"]),
    ("Joel", &["jl", "joel"]),
    ("Amos", &["am", "amos"]),
    ("Obad", &["ob", "oba", "obad", "obadiah"]),
    ("Jonah", &["jon", "jnh", "jonah"]),
    ("Mic", &["mi", "mic", "micah"]),
    ("Nah", &["na", "nah", "nahum"]),
    ("Hab", &["hab", "habakkuk"]),
    ("Zeph", &["zep", "zeph", "zephaniah"]),
    ("Hag", &["hag", "haggai"]),
    ("Zech", &["zec", "zech", "zechariah"]),
    ("Mal", &["mal", "malachi"]),
    ("Matt", &["mt", "mat", "matt", "matthew"]),
    ("Mark", &["mk", "mar", "mrk", "mark"]),
    ("Luke", &["lk", "luk", "luke"]),
    ("John", &["jn", "jhn", "joh", "john"]),
    ("Acts", &["ac", "act", "acts"]),
    ("Rom", &["ro", "rm", "rom", "romans"]),
    (
        "1Cor",
        &["1co", "1cor", "1corinthians", "icor", "icorinthians"],
    ),
    (
        "2Cor",
        &["2co", "2cor", "2corinthians", "iicor", "iicorinthians"],
    ),
    ("Gal", &["ga", "gal", "galatians"]),
    ("Eph", &["eph", "ephes", "ephesians"]),
    ("Phil", &["php", "phil", "philippians"]),
    ("Col", &["col", "colossians"]),
    (
        "1Thess",
        &["1th", "1thes", "1thess", "1thessalonians", "ithessalonians"],
    ),
    (
        "2Thess",
        &[
            "2th",
            "2thes",
            "2thess",
            "2thessalonians",
            "iithessalonians",
        ],
    ),
    ("1Tim", &["1ti", "1tim", "1timothy", "itimothy"]),
    ("2Tim", &["2ti", "2tim", "2timothy", "iitimothy"]),
    ("Titus", &["tit", "titus"]),
    ("Phlm", &["phm", "phlm", "philem", "philemon"]),
    ("Heb", &["heb", "hebrews"]),
    ("Jas", &["jas", "jam", "jms", "james"]),
    ("1Pet", &["1pe", "1pet", "1peter", "ipeter"]),
    ("2Pet", &["2pe", "2pet", "2peter", "iipeter"]),
    ("1John", &["1jn", "1jo", "1joh", "1john", "ijohn"]),
    ("2John", &["2jn", "2jo", "2joh", "2john", "iijohn"]),
    ("3John", &["3jn", "3jo", "3joh", "3john", "iiijohn"]),
    ("Jude", &["jud", "jude"]),
    ("Rev", &["re", "rev", "revelation", "apoc", "apocalypse"]),
    ("Tob", &["tob", "tobit"]),
    ("Jdt", &["jdt", "judith"]),
    ("Wis", &["wis", "wisdom", "wisdomofsolomon"]),
    ("Sir", &["sir", "sirach", "ecclus", "ecclesiasticus"]),
    ("Bar", &["bar", "baruch"]),
    ("1Macc", &["1mac", "1macc", "1maccabees"]),
    ("2Macc", &["2mac", "2macc", "2maccabees"]),
    ("1Esd", &["1esd", "1esdras"]),
    ("2Esd", &["2esd", "2esdras"]),
    ("PrMan", &["prman", "manasseh", "prayerofmanasseh"]),
];

static NAMES: Lazy<HashMap<String, String>> = Lazy::new(|| {
    let mut m = HashMap::new();
    for sys in ["KJVA", "KJV"] {
        for b in &v11n::system(sys).books {
            m.insert(norm(&b.osis), b.osis.clone());
            m.insert(norm(&b.name), b.osis.clone());
            m.insert(norm(&b.abbr), b.osis.clone());
        }
    }
    for (osis, alts) in EXTRA {
        for a in *alts {
            m.insert(a.to_string(), osis.to_string());
        }
    }
    m
});

/// A book: its OSIS id, its name, and how it's shortened.
type Name = (&'static str, &'static str, &'static [&'static str]);

/// The books in Spanish, as the Reina-Valera has them.
const SPANISH: &[Name] = &[
    ("Gen", "Génesis", &["gn", "gé"]),
    ("Exod", "Éxodo", &["éx", "éxo"]),
    ("Lev", "Levítico", &["lv"]),
    ("Num", "Números", &["nm", "núm"]),
    ("Deut", "Deuteronomio", &["dt"]),
    ("Josh", "Josué", &["jos"]),
    ("Judg", "Jueces", &["jue", "jc"]),
    ("Ruth", "Rut", &["rt"]),
    ("1Sam", "1 Samuel", &["1s", "1sm"]),
    ("2Sam", "2 Samuel", &["2s", "2sm"]),
    ("1Kgs", "1 Reyes", &["1r", "1re", "1rey"]),
    ("2Kgs", "2 Reyes", &["2r", "2re", "2rey"]),
    ("1Chr", "1 Crónicas", &["1cr", "1cró"]),
    ("2Chr", "2 Crónicas", &["2cr", "2cró"]),
    ("Ezra", "Esdras", &["esd"]),
    ("Neh", "Nehemías", &["neh"]),
    ("Esth", "Ester", &["est"]),
    ("Job", "Job", &["job"]),
    ("Ps", "Salmos", &["sal", "salmo", "slm"]),
    ("Prov", "Proverbios", &["pr", "prov"]),
    ("Eccl", "Eclesiastés", &["ec", "ecl"]),
    ("Song", "Cantares", &["cnt", "cant", "cantar", "cantardeloscantares"]),
    ("Isa", "Isaías", &["is", "isa"]),
    ("Jer", "Jeremías", &["jr", "jer"]),
    ("Lam", "Lamentaciones", &["lm", "lam"]),
    ("Ezek", "Ezequiel", &["ez", "ezeq"]),
    ("Dan", "Daniel", &["dn", "dan"]),
    ("Hos", "Oseas", &["os", "ose"]),
    ("Joel", "Joel", &["jl"]),
    ("Amos", "Amós", &["am"]),
    ("Obad", "Abdías", &["abd"]),
    ("Jonah", "Jonás", &["jon"]),
    ("Mic", "Miqueas", &["mi", "miq"]),
    ("Nah", "Nahúm", &["nah"]),
    ("Hab", "Habacuc", &["hab"]),
    ("Zeph", "Sofonías", &["sof"]),
    ("Hag", "Hageo", &["hag", "ageo"]),
    ("Zech", "Zacarías", &["zac"]),
    ("Mal", "Malaquías", &["mal"]),
    ("Matt", "Mateo", &["mt", "mat"]),
    ("Mark", "Marcos", &["mc", "mr", "mar"]),
    ("Luke", "Lucas", &["lc", "luc"]),
    ("John", "Juan", &["jn", "jua"]),
    ("Acts", "Hechos", &["hch", "hech"]),
    ("Rom", "Romanos", &["ro", "rom"]),
    ("1Cor", "1 Corintios", &["1co", "1cor"]),
    ("2Cor", "2 Corintios", &["2co", "2cor"]),
    ("Gal", "Gálatas", &["gá", "gál"]),
    ("Eph", "Efesios", &["ef"]),
    ("Phil", "Filipenses", &["fil", "flp"]),
    ("Col", "Colosenses", &["col"]),
    ("1Thess", "1 Tesalonicenses", &["1ts", "1tes"]),
    ("2Thess", "2 Tesalonicenses", &["2ts", "2tes"]),
    ("1Tim", "1 Timoteo", &["1ti", "1tm"]),
    ("2Tim", "2 Timoteo", &["2ti", "2tm"]),
    ("Titus", "Tito", &["tit"]),
    ("Phlm", "Filemón", &["flm"]),
    ("Heb", "Hebreos", &["he", "heb"]),
    ("Jas", "Santiago", &["stg", "sant"]),
    ("1Pet", "1 Pedro", &["1p", "1pe", "1ped"]),
    ("2Pet", "2 Pedro", &["2p", "2pe", "2ped"]),
    ("1John", "1 Juan", &["1jn"]),
    ("2John", "2 Juan", &["2jn"]),
    ("3John", "3 Juan", &["3jn"]),
    ("Jude", "Judas", &["jud"]),
    ("Rev", "Apocalipsis", &["ap", "apoc"]),
    ("Tob", "Tobías", &["tb", "tob"]),
    ("Jdt", "Judit", &["jdt"]),
    ("Wis", "Sabiduría", &["sab"]),
    ("Sir", "Eclesiástico", &["eclo", "sirácida"]),
    ("Bar", "Baruc", &["bar"]),
    ("1Macc", "1 Macabeos", &["1mac"]),
    ("2Macc", "2 Macabeos", &["2mac"]),
    ("PrMan", "Oración de Manasés", &["manasés"]),
];

/// The names in the app's language, where it isn't English.
static LOCAL: std::sync::OnceLock<&'static [Name]> = std::sync::OnceLock::new();

/// Books are called, and understood when typed, as they are in this language
/// (once, at the start). English is always understood.
pub fn speak(lang: &str) {
    if lang == "es" {
        let _ = LOCAL.set(SPANISH);
    }
}

/// Whether Spanish is spoken.
pub(crate) fn in_spanish() -> bool {
    LOCAL.get().is_some()
}

/// The letters without their accents: "Génesis" typed in a hurry.
pub fn plain(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            c => c,
        })
        .collect()
}

/// Map any book name or abbreviation to its OSIS id.
pub fn canonical_book(name: &str) -> Option<String> {
    let n = norm(name);
    let n = n
        .replace("first", "1")
        .replace("second", "2")
        .replace("third", "3");
    // "I Kin.", "II Pet.": as older books number them
    let roman = ["III", "II", "I"].iter().find_map(|r| {
        let rest = name.trim().strip_prefix(r).filter(|x| x.starts_with(char::is_whitespace))?;
        Some(format!("{}{}", r.len(), norm(rest)))
    });
    let n = roman.unwrap_or(n);
    let typed = plain(&n);
    // (each name once: worked out anew for each of 687,000 references, the
    // verse map took more than a minute in Spanish, and looked empty)
    static KNOWN: std::sync::OnceLock<HashMap<String, &'static str>> = std::sync::OnceLock::new();
    let local = LOCAL.get().and_then(|l| {
        let known = KNOWN.get_or_init(|| {
            let mut all = HashMap::new();
            for (osis, name, short) in l.iter() {
                for n in std::iter::once(plain(&norm(name))).chain(short.iter().map(|s| plain(s))) {
                    all.entry(n).or_insert(*osis);
                }
            }
            all
        });
        known.get(&typed)
    });
    local.map(|l| l.to_string()).or_else(|| NAMES.get(&n).cloned())
}

static REF_RE: Lazy<Regex> = Lazy::new(|| {
    // book (optionally numbered), chapter, optional :verse and range
    Regex::new(
        r"(?x)
        \b(?P<book>(?:[123]|I{1,3})\s?\p{L}{2,}\.?|Song\sof\s(?:Songs|Solomon)|\p{Lu}\p{Ll}{1,}\.?)
        [^\S\n]?(?P<ch>\d{1,3})
        (?:[:.](?P<v>\d{1,3})(?:[^\S\n]?[-–—][^\S\n]?(?P<ve>\d{1,3}))?)?
        \b",
    )
    .unwrap()
});

/// A reference found in free text, with its byte range.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub start: usize,
    pub end: usize,
    pub r: Ref,
}

static ON_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^[;,]\s*(?P<ch>\d{1,3}):(?P<v>\d{1,3})(?:\s?[-–—]\s?(?P<ve>\d{1,3}))?").unwrap());
static HERE_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)\b(?P<what>ch|chap|chapter|v|ver|verse|verses)(?:\.\s?|\s)(?P<n>\d{1,3})(?:\s?[-–—]\s?(?P<e>\d{1,3}))?\b").unwrap());

fn in_book(book: &str, chapter: u16, verse: u16) -> bool {
    v11n::system("KJVA").book(book).is_some_and(|b| chapter > 0 && chapter <= b.chapters() && verse <= b.verse_count(chapter))
}

/// The references that go on from one without naming its book again: "; 22:2"
/// after "Gen 2:9". `at` is where that one ended.
pub fn going_on(text: &str, at: usize, book: &str) -> Vec<Found> {
    let mut out = vec![];
    let mut at = at;
    while let Some(c) = text.get(at..).and_then(|t| ON_RE.captures(t)) {
        let n = |k: &str| c.name(k).and_then(|m| m.as_str().parse::<u16>().ok()).unwrap_or(0);
        if !in_book(book, n("ch"), n("v")) {
            break;
        }
        let end = at + c.get(0).unwrap().end();
        out.push(Found { start: at + c.name("ch").unwrap().start(), end, r: Ref { book: book.into(), chapter: n("ch"), verse: n("v"), verse_end: n("ve") } });
        at = end;
    }
    out
}

/// "ch. 12" and "ver. 4", as a commentary on this chapter says them.
pub fn find_here(text: &str, book: &str, chapter: u16) -> Vec<Found> {
    HERE_RE
        .captures_iter(text)
        .filter_map(|c| {
            let m = c.get(0)?;
            // "Jeremiah chap. 40" is another book's, "verses 1" a heading's
            let before = text[..m.start()].trim_end();
            let word = before.rsplit(char::is_whitespace).next().unwrap_or("");
            if canonical_book(word).is_some() || before.is_empty() || before.ends_with('\n') {
                return None;
            }
            let n: u16 = c["n"].parse().ok()?;
            let to = c.name("e").and_then(|e| e.as_str().parse().ok()).unwrap_or(0);
            let (ch, v, ve) = if c["what"].to_lowercase().starts_with('c') { (n, 0, 0) } else { (chapter, n, to) };
            in_book(book, ch, v).then(|| Found { start: m.start(), end: m.end(), r: Ref { book: book.into(), chapter: ch, verse: v, verse_end: ve } })
        })
        .collect()
}

/// Find Bible references in text ("see Rom. 5:8 and 1 Jn 4:9–10").
pub fn find_refs(text: &str) -> Vec<Found> {
    let mut out = Vec::new();
    for c in REF_RE.captures_iter(text) {
        let book = c.name("book").unwrap().as_str();
        let Some(osis) = canonical_book(book) else {
            continue;
        };
        let ch: u16 = c["ch"].parse().unwrap_or(0);
        let Some(b) = v11n::system("KJVA").book(&osis) else {
            continue;
        };
        if ch == 0 || ch > b.chapters() {
            continue;
        }
        // bare "Is 5" style hits are too noisy without a verse
        let v: u16 = c
            .name("v")
            .and_then(|m| m.as_str().parse().ok())
            .unwrap_or(0);
        if v == 0 && book.len() <= 3 {
            continue;
        }
        let ve: u16 = c
            .name("ve")
            .and_then(|m| m.as_str().parse().ok())
            .unwrap_or(0);
        let m = c.get(0).unwrap();
        out.push(Found {
            start: m.start(),
            end: m.end(),
            r: Ref {
                book: osis,
                chapter: ch,
                verse: v,
                verse_end: ve,
            },
        });
        if v > 0 {
            let last = out.last().map(|f| (f.end, f.r.book.clone()));
            if let Some((end, book)) = last {
                out.extend(going_on(text, end, &book));
            }
        }
    }
    out
}

/// "Juan 3, 16-18" as "Juan 3:16-18"; None if it isn't written so.
fn with_comma(t: &str) -> Option<String> {
    static RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^(.*\p{L}\.?\s*\d{1,3}),\s*(\d{1,3}(?:\s*[-–]\s*\d{1,3})?)$").unwrap());
    let c = RE.captures(t)?;
    Some(format!("{}:{}", &c[1], &c[2]))
}

/// Parse a typed reference ("john 3:16", "Ps 23"). Used by the "go to" box.
pub fn parse(text: &str) -> Option<Ref> {
    let t = text.trim();
    // "Juan 3, 16", as Spanish writes it
    let comma = LOCAL.get().and_then(|_| with_comma(t));
    let t = comma.as_deref().unwrap_or(t);
    let mut cap = String::new();
    for (i, ch) in t.char_indices() {
        if i == 0
            || t[..i].ends_with(|c: char| c.is_ascii_digit() || c == ' ')
                && t[..i].trim().chars().all(|c| c.is_ascii_digit())
        {
            cap.extend(ch.to_uppercase());
        } else {
            cap.push(ch);
        }
    }
    let t = cap.as_str();
    if let Some(f) = find_refs(t).into_iter().next() {
        return Some(f.r);
    }
    // "John 3" / "Genesis" without verse
    let re = Regex::new(r"^(?P<book>.+?)\s*(?P<ch>\d+)?$").ok()?;
    let c = re.captures(t)?;
    let osis = canonical_book(c.name("book")?.as_str())?;
    let ch = c
        .name("ch")
        .and_then(|m| m.as_str().parse().ok())
        .unwrap_or(1);
    // "Jude 5" is a verse: Jude has only one chapter
    if ch > 1 && crate::v11n::kjv().book(&osis).is_some_and(|b| b.chapters() == 1) {
        return Some(Ref::new(&osis, 1, ch));
    }
    Some(Ref::new(&osis, ch, 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (its own words: the language is set once for a whole run)
    #[test]
    fn every_book_has_a_spanish_name_and_none_is_two_books() {
        for b in &v11n::kjv().books {
            assert!(SPANISH.iter().any(|(o, ..)| *o == b.osis), "{}", b.osis);
        }
        let mut seen = std::collections::HashMap::new();
        for (o, name, short) in SPANISH {
            for s in std::iter::once(&norm(name).as_str()).chain(short.iter()) {
                if let Some(was) = seen.insert(plain(s), *o) {
                    assert_eq!(was, *o, "{s}");
                }
            }
        }
        assert_eq!(with_comma("Juan 3, 16").as_deref(), Some("Juan 3:16"));
        assert_eq!(with_comma("1 Cor 13,4-7").as_deref(), Some("1 Cor 13:4-7"));
        assert_eq!(with_comma("faith, hope"), None);
        // and what's found in a text may have an accent
        assert!(REF_RE.is_match("véase Génesis 1:3"));
        assert_eq!(find_refs("see Rom. 5:8 and 1 Jn 4:9").len(), 2);
    }

    /// The owner's wife: a commentary's links "break down". Only a reference
    /// with its book's name right before it was one.
    #[test]
    fn a_reference_that_goes_on_from_another_is_found_too() {
        let of = |t: &str| find_refs(t).into_iter().map(|f| (t[f.start..f.end].to_string(), f.r.uri().replace("bible://", ""))).collect::<Vec<_>>();
        let named = |t: &str| of(t).into_iter().map(|x| x.1).collect::<Vec<_>>();
        assert_eq!(named("the Tree of life, Rev 2:7; 22:2, 14:13."), ["Rev.2.7", "Rev.22.2", "Rev.14.13"]);
        assert_eq!(of("Rev 2:7; 22:2")[1].0, "22:2", "the link is the numbers, not the semicolon");
        assert_eq!(named("Rom 5:8; 1 Jn 4:9"), ["Rom.5.8", "1John.4.9"], "another book's number isn't a chapter");
        assert_eq!(named("I Kin. 11:1, II Kin. 18:17 and I Pet. 2:8"), ["1Kgs.11.1", "2Kgs.18.17", "1Pet.2.8"]);
        assert_eq!(named("Ps 2:7; 200:1"), ["Ps.2.7"], "there's no such psalm");
        assert!(named("at 10:30, or 22:15").is_empty(), "a time of day");
        let here = |t: &str| find_here(t, "Gen", 9).into_iter().map(|f| f.r.uri().replace("bible://", "")).collect::<Vec<_>>();
        assert_eq!(here("a great nation, ch. 12; thus, ver. 5, and verses 8-10"), ["Gen.12", "Gen.9.5", "Gen.9.8-10"]);
        assert!(here("see Jeremiah chap. 40").is_empty() && here("Verses 1-8").is_empty() && here("ver. 65").is_empty());
    }

    #[test]
    fn a_number_after_a_book_of_one_chapter_is_a_verse() {
        for (t, to) in [("Jude 5", "Jude 1:5"), ("obadiah 4", "Obadiah 1:4"), ("Philemon 6", "Philemon 1:6"), ("3 John 4", "3 John 1:4"), ("Jude 1", "Jude 1"), ("Jude", "Jude 1"), ("John 5", "John 5")] {
            assert_eq!(parse(t).unwrap().to_string(), to, "{t}");
        }
    }

    #[test]
    fn parses_common_forms() {
        assert_eq!(parse("John 3:16"), Some(Ref::new("John", 3, 16)));
        assert_eq!(parse("jn 3:16").unwrap().book, "John");
        assert_eq!(parse("1 Cor 13").unwrap(), Ref::new("1Cor", 13, 0));
        assert_eq!(parse("Psalm 23"), Some(Ref::new("Ps", 23, 0)));
        let r = parse("Rom. 8:28–30").unwrap();
        assert_eq!(
            (r.book.as_str(), r.chapter, r.verse, r.verse_end),
            ("Rom", 8, 28, 30)
        );
        assert_eq!(parse_osis("John.3.16-John.3.18").unwrap().verse_end, 18);
    }

    #[test]
    fn finds_refs_in_prose() {
        // a list: one reference a line, not a range into the next
        let f = find_refs("- John 10:28\n- 1 John 5:13: that ye may know");
        assert_eq!(f.iter().map(|x| x.r.to_string()).collect::<Vec<_>>(), ["John 10:28", "1 John 5:13"]);
        let f = find_refs("Compare Rom 5:8, 1 Jn 4:9–10 and Eph. 2:8. Is it true?");
        let got: Vec<String> = f.iter().map(|x| x.r.to_string()).collect();
        assert_eq!(got, vec!["Romans 5:8", "1 John 4:9–10", "Ephesians 2:8"]);
    }

    #[test]
    fn uri_round_trip() {
        let r = Ref {
            book: "John".into(),
            chapter: 3,
            verse: 16,
            verse_end: 18,
        };
        assert_eq!(r.uri(), "bible://John.3.16-18");
        assert_eq!(Ref::from_uri(&r.uri()).unwrap().verse_end, 18);
    }
}
