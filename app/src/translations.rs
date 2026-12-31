//! How a Bible puts one Greek or Hebrew word: every English word it uses for
//! it, with where. From the Strong's numbers in the Bible itself.

use bible_sword::{Kind, Library, Module};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// (book, chapter, verse)
pub type At = (String, u16, u16);

/// One way of putting the word, and each use of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Put {
    pub word: String,
    pub uses: Vec<At>,
}

/// Words a translation adds round the one it's putting ("the love").
const SMALL: &[&str] = &[
    "the", "a", "an", "of", "to", "in", "and", "his", "my", "their", "your", "thy", "our", "her", "is", "be", "shall", "will", "with", "for", "unto", "that", "it", "he", "they",
    // who does it, and the verb's helpers: "ye love", "thou shalt love", "doth … love"
    "i", "ye", "you", "thou", "we", "she", "him", "them", "me", "us", "thee", "have", "hath", "hast", "had", "shalt", "should", "would", "may", "might", "by", "on", "at", "from", "upon", "through", "into", "as", "so", "this", "these", "those", "which", "who", "whom", "do", "doth", "dost", "did", "didst", "let", "am", "are", "art", "was", "were", "been",
];

pub fn has_strongs(m: &Module) -> bool {
    m.conf.all("Feature").contains(&"StrongsNumbers") || m.conf.all("GlobalOptionFilter").iter().any(|f| f.contains("Strongs"))
}

/// The Bible to count in: the one being read if it has Strong's numbers,
/// else the first that does.
pub fn bible_for(reading: Option<Arc<Module>>, lib: &Library) -> Option<Arc<Module>> {
    let fits = |m: &Arc<Module>| m.is_readable() && has_strongs(m);
    reading.filter(fits).or_else(|| lib.of_kind(Kind::Bible).into_iter().find(fits))
}

/// "G0026" and "G26" and "H7225G" by letter and number.
fn number(s: &str) -> Option<(char, u32)> {
    let mut c = s.chars();
    let l = c.next()?.to_ascii_uppercase();
    let digits: String = c.take_while(char::is_ascii_digit).collect();
    matches!(l, 'G' | 'H').then_some(())?;
    Some((l, digits.parse().ok()?))
}

/// The word as counted: small letters, no punctuation or possessive, without
/// the small words before it. True when only small words are left.
fn tidy(text: &str) -> (String, bool) {
    let t = text.to_lowercase().replace(['’', '\''], "'");
    let words: Vec<&str> = t.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric())).map(|w| w.strip_suffix("'s").unwrap_or(w)).filter(|w| !w.is_empty()).collect();
    let big = |w: &&str| !SMALL.contains(w);
    match (words.iter().position(|w| big(&w)), words.iter().rposition(|w| big(&w))) {
        (Some(i), Some(j)) => (words[i..=j].join(" "), false),
        _ => (words.join(" "), true),
    }
}

/// Every way `m` puts a Strong's number, most used first. Reads the whole
/// testament: run it off the main loop.
pub fn puts(m: &Module, strong: &str) -> Vec<Put> {
    let Some(want) = number(strong) else { return vec![] };
    let digits = want.1.to_string();
    let mut by: BTreeMap<String, Vec<At>> = BTreeMap::new();
    // the small words of a verse that has the word itself too
    let mut pieces: Vec<(String, At)> = vec![];
    // small words standing alone, and what they may be the end of
    let mut behind: BTreeMap<(String, u16, u16, String), String> = BTreeMap::new();
    for (bi, b) in m.versification().books.iter().enumerate() {
        // Greek words are in the New Testament, Hebrew in the Old
        let slot = m.versification().slot(bi, 1, 1).map(|s| s.testament);
        if slot != Some(if want.0 == 'G' { 2 } else { 1 }) {
            continue;
        }
        for c in 1..=b.chapters() {
            for v in 1..=b.verse_count(c) {
                let Some(raw) = m.raw_entry(&b.osis, c, v).filter(|r| r.contains(&digits)) else { continue };
                let spans = m.render(&raw);
                let mut hits: Vec<(String, bool)> = vec![];
                for (i, s) in spans.iter().enumerate() {
                    if !s.strong.as_deref().is_some_and(|x| x.split(|c: char| !c.is_ascii_alphanumeric()).filter_map(number).any(|n| n == want)) {
                        continue;
                    }
                    let (w, small) = tidy(&s.text);
                    if w.is_empty() {
                        continue;
                    }
                    if small {
                        // some mark only the last word of several: "is
                        // committed unto me"
                        let from = spans[..i].iter().rposition(|p| p.strong.is_some()).map_or(0, |k| k + 1);
                        let whole: String = spans[from..=i].iter().map(|p| p.text.as_str()).collect();
                        if let (whole, false) = tidy(&whole) {
                            behind.insert((b.osis.clone(), c, v, w.clone()), whole);
                        }
                    }
                    hits.push((w, small));
                }
                // "the same love" is one word in two pieces: "the" isn't another
                let real = hits.iter().any(|h| !h.1);
                for (w, small) in hits {
                    let at = (b.osis.clone(), c, v);
                    if small && real {
                        pieces.push((w, at));
                    } else {
                        by.entry(w).or_default().push(at);
                    }
                }
            }
        }
    }
    // a word that is itself one of them ("have", "do", "I"): they're its uses
    let small: usize = by.iter().filter(|(w, _)| w.split(' ').all(|w| SMALL.contains(&w))).map(|(_, u)| u.len()).sum();
    if small > by.values().map(Vec::len).sum::<usize>() / 2 {
        for (w, at) in pieces {
            by.entry(w).or_default().push(at);
        }
        for u in by.values_mut() {
            let order = |at: &At| (m.versification().books.iter().position(|b| b.osis == at.0), at.1, at.2);
            u.sort_by_key(order);
        }
    } else {
        let alone: Vec<String> = by.keys().filter(|w| w.split(' ').all(|w| SMALL.contains(&w))).cloned().collect();
        for w in alone {
            for at in by.remove(&w).unwrap_or_default() {
                let whole = behind.get(&(at.0.clone(), at.1, at.2, w.clone())).cloned().unwrap_or_else(|| w.clone());
                by.entry(whole).or_default().push(at);
            }
        }
    }
    let mut out: Vec<Put> = by.into_iter().map(|(word, uses)| Put { word, uses }).collect();
    out.sort_by(|a, b| b.uses.len().cmp(&a.uses.len()).then(a.word.cmp(&b.word)));
    out
}

/// The testament's books in Bible order, with every use in each and how many
/// of them are `put`'s.
pub fn per_book(m: &Module, all: &[Put], put: &Put, greek: bool) -> Vec<(String, usize, usize)> {
    let v = m.versification();
    v.books
        .iter()
        .enumerate()
        .filter(|(i, _)| v.slot(*i, 1, 1).map(|s| s.testament) == Some(if greek { 2 } else { 1 }))
        .map(|(_, b)| {
            let n = |p: &Put| p.uses.iter().filter(|u| u.0 == b.osis).count();
            (b.osis.clone(), all.iter().map(n).sum(), n(put))
        })
        .collect()
}

/// The verses of a rendering, each once.
pub fn verses(put: &Put) -> Vec<At> {
    let mut seen = BTreeSet::new();
    put.uses.iter().filter(|u| seen.insert((*u).clone())).cloned().collect()
}

/// A verse as markup, every word that puts this Strong's number in bold and
/// underlined (so not by colour alone).
pub fn marked(m: &Module, at: &At, strong: &str) -> String {
    let Some(want) = number(strong) else { return String::new() };
    let mut out = String::new();
    for s in m.verse_spans(&at.0, at.1, at.2).unwrap_or_default().iter().filter(|s| !s.title && s.note.is_none()) {
        let hit = s.strong.as_deref().is_some_and(|x| x.split(|c: char| !c.is_ascii_alphanumeric()).filter_map(number).any(|n| n == want));
        if s.br && !out.is_empty() && !out.ends_with(' ') {
            out.push(' ');
        }
        let words = s.text.trim();
        if hit && !words.is_empty() {
            // the spaces round it stay plain
            let lead = &s.text[..s.text.len() - s.text.trim_start().len()];
            let tail = &s.text[s.text.trim_end().len()..];
            out.push_str(&format!("{lead}<b><u>{}</u></b>{tail}", gtk::glib::markup_escape_text(words)));
        } else {
            out.push_str(&gtk::glib::markup_escape_text(&s.text));
        }
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A simulated pastor: "me" was given as a way of putting "believe". Two
    /// verses mark only the end of "is committed unto me".
    #[test]
    fn a_small_word_at_the_end_of_several_stands_for_them_all() {
        let lib = Library::scan();
        let Some(m) = lib.get("engKJV2006eb") else { return };
        let all = puts(&m, "G4100");
        assert!(!all.iter().any(|p| p.word == "me"), "{:?}", all.iter().map(|p| &p.word).collect::<Vec<_>>());
        let of = all.iter().find(|p| p.uses.contains(&("Gal".into(), 2, 7))).expect("Galatians 2:7");
        assert_eq!(of.word, "committed");
        // "I" is what "I" is
        assert_eq!(puts(&m, "G1473")[0].word.split(' ').count(), 1);
    }

    #[test]
    fn words_are_counted_without_the_small_ones_round_them() {
        assert_eq!(tidy("the love"), ("love".into(), false));
        assert_eq!(tidy("love’s"), ("love".into(), false));
        assert_eq!(tidy("feasts of charity,"), ("feasts of charity".into(), false));
        assert_eq!(tidy("the"), ("the".into(), true));
        assert_eq!(tidy("Thou shalt love"), ("love".into(), false));
        assert_eq!(tidy("lovest thou"), ("lovest".into(), false));
        assert_eq!(tidy("doth"), ("doth".into(), true), "a piece of “doth … love”");
        assert_eq!(number("G0026"), number("G26"));
        assert_eq!(number("H7225G"), Some(('H', 7225)));
        assert_eq!(number("robinson"), None);
    }

    #[test]
    fn the_kjv_puts_agape_as_love_and_charity() {
        let ctx = crate::testutil::ctx_with_books();
        let Some(m) = bible_for(ctx.library.borrow().get("engKJV2006eb"), &ctx.library.borrow()) else { return };
        if m.name != "engKJV2006eb" {
            return;
        }
        let p = puts(&m, "G26");
        let n = |w: &str| p.iter().find(|x| x.word == w).map(|x| x.uses.len()).unwrap_or(0);
        assert_eq!((n("love"), n("charity"), n("charitably"), n("dear")), (86, 28, 1, 1), "{:?}", p.iter().map(|x| (&x.word, x.uses.len())).collect::<Vec<_>>());
        assert_eq!(p.iter().map(|x| x.uses.len()).sum::<usize>(), 116);
        assert_eq!(p[0].word, "love", "most used first");
        let books = per_book(&m, &p, &p[1], true);
        assert_eq!(books.len(), 27);
        assert_eq!(books.iter().find(|b| b.0 == "1Cor"), Some(&("1Cor".into(), 14, 12)));
        assert!(books.iter().take(4).all(|b| b.2 == 0), "no charity in the Gospels");
        assert!(verses(&p[1]).len() < 28, "1 Corinthians 13:4 has it three times, listed once");
        assert!(puts(&m, "nonsense").is_empty());
        // the verb: its helpers aren't other translations of it
        let p = puts(&m, "G25");
        let words: Vec<&str> = p.iter().map(|x| x.word.as_str()).collect();
        assert!(!words.iter().any(|w| ["doth", "ye love", "thou shalt love", "i have loved"].contains(w)), "{words:?}");
        // and a word that is one of them keeps every use
        let p = puts(&m, "G2192");
        assert_eq!(p[0].word, "have");
        let v = marked(&m, &("1Cor".into(), 13, 4), "G26");
        assert_eq!(v.matches("<b><u>").count(), 3, "charity, three times: {v}");
        assert!(gtk::pango::parse_markup(&v, '\0').is_ok());
    }
}
