//! The verse map's data, with no interface: where every book and verse sits
//! on the map, which verses match a search, and which links join them.
//! See docs/ARCH-verse-map.md.

use crate::crossrefs_data::VLink;

/// The map is laid out in these units; the view scales it to the window.
pub const MAP_W: f64 = 1000.0;
pub const MAP_H: f64 = 640.0;
/// Rows of books, gaps between blocks.
const ROWS: usize = 7;
const GAP_X: f64 = 3.0;
const GAP_Y: f64 = 5.0;
/// Space for a block's title, in map units.
pub const TITLE_H: f64 = 14.0;

/// One book's block on the map.
#[derive(Clone, Debug)]
pub struct Block {
    pub book: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    /// index of its first chapter in the Bible's chapter list
    pub first_ch: usize,
    /// verses per chapter
    pub verses: Vec<u16>,
}

impl Block {
    pub fn total(&self) -> usize {
        self.verses.iter().map(|&v| v as usize).sum()
    }

    /// The text area under the title.
    pub fn inner(&self) -> (f64, f64, f64, f64) {
        let top = if self.w >= 40.0 { TITLE_H } else { 2.0 };
        (self.x + 2.0, self.y + top, (self.w - 4.0).max(1.0), (self.h - top - 2.0).max(1.0))
    }

    /// How many lines of verses the block holds, and verses per line, so a
    /// block reads left to right, top to bottom, roughly square cells.
    pub fn grid(&self) -> (usize, usize) {
        let (_, _, w, h) = self.inner();
        let n = self.total().max(1) as f64;
        let per_line = ((n * w / h).sqrt()).ceil().max(1.0) as usize;
        let lines = (n / per_line as f64).ceil().max(1.0) as usize;
        (lines, per_line)
    }

    /// Where verse `v` of chapter `c` (1-based, counted from this book's
    /// first chapter) sits: its cell's rectangle.
    pub fn cell(&self, c: usize, v: u16) -> Option<(f64, f64, f64, f64)> {
        if c == 0 || c > self.verses.len() || v == 0 || v > self.verses[c - 1] {
            return None;
        }
        let i = self.verses[..c - 1].iter().map(|&x| x as usize).sum::<usize>() + v as usize - 1;
        let (lines, per_line) = self.grid();
        let (x, y, w, h) = self.inner();
        let (cw, ch) = (w / per_line as f64, h / lines as f64);
        Some((x + (i % per_line) as f64 * cw, y + (i / per_line) as f64 * ch, cw, ch))
    }

    /// The verse (chapter, verse) at a point inside the block.
    pub fn verse_at(&self, px: f64, py: f64) -> Option<(usize, u16)> {
        let (x, y, w, h) = self.inner();
        if px < x || py < y || px >= x + w || py >= y + h {
            return None;
        }
        let (lines, per_line) = self.grid();
        let col = ((px - x) / (w / per_line as f64)) as usize;
        let row = ((py - y) / (h / lines as f64)) as usize;
        let mut i = row * per_line + col;
        for (c, &n) in self.verses.iter().enumerate() {
            if i < n as usize {
                return Some((c + 1, i as u16 + 1));
            }
            i -= n as usize;
        }
        None
    }
}

/// Lay the books out as blocks in reading order, packed into rows so each
/// row holds about the same number of verses and every block's area follows
/// its verse count. `chapters` is the Bible's (book, chapter, verses) list.
pub fn layout(chapters: &[(String, u16, u16)]) -> Vec<Block> {
    let mut books: Vec<Block> = vec![];
    for (i, (b, _c, v)) in chapters.iter().enumerate() {
        match books.last_mut() {
            Some(last) if &last.book == b => last.verses.push(*v),
            _ => books.push(Block { book: b.clone(), x: 0.0, y: 0.0, w: 0.0, h: 0.0, first_ch: i, verses: vec![*v] }),
        }
    }
    let total: usize = books.iter().map(|b| b.total()).sum();
    let rows = ROWS.min(books.len().max(1));
    let row_h = (MAP_H - GAP_Y * (rows - 1) as f64) / rows as f64;
    // split into rows in reading order, close to equal verses per row
    let mut row_of = vec![0usize; books.len()];
    let mut acc = 0usize;
    let mut row = 0usize;
    for (i, b) in books.iter().enumerate() {
        if acc as f64 >= total as f64 / rows as f64 * (row + 1) as f64 && row + 1 < rows {
            row += 1;
        }
        row_of[i] = row;
        acc += b.total();
    }
    for r in 0..rows {
        let idx: Vec<usize> = (0..books.len()).filter(|&i| row_of[i] == r).collect();
        let sum: usize = idx.iter().map(|&i| books[i].total()).sum();
        let avail = MAP_W - GAP_X * (idx.len().saturating_sub(1)) as f64;
        let mut x = 0.0;
        for &i in &idx {
            let w = avail * books[i].total() as f64 / sum.max(1) as f64;
            let b = &mut books[i];
            b.x = x;
            b.y = r as f64 * (row_h + GAP_Y);
            b.w = w;
            b.h = row_h;
            x += w + GAP_X;
        }
    }
    books
}

/// The other layout: the books as columns side by side in reading order,
/// each as tall as its verse count (the longest book fills the height).
pub fn layout_columns(chapters: &[(String, u16, u16)]) -> Vec<Block> {
    let mut books = layout(chapters);
    let n = books.len().max(1);
    let gap = 2.0;
    let w = (MAP_W - gap * (n - 1) as f64) / n as f64;
    let tallest = books.iter().map(|b| b.total()).max().unwrap_or(1) as f64;
    // room above the columns for the groups' titles (Law, History, ...)
    let top = 22.0;
    for (i, b) in books.iter_mut().enumerate() {
        b.x = i as f64 * (w + gap);
        b.y = top;
        b.w = w;
        b.h = ((MAP_H - top) * b.total() as f64 / tallest).max(TITLE_H + 4.0);
    }
    books
}

/// The block holding chapter index `ch`, and the chapter within its book.
pub fn locate(blocks: &[Block], ch: usize) -> Option<(&Block, usize)> {
    let b = blocks.iter().rev().find(|b| b.first_ch <= ch)?;
    let c = ch - b.first_ch + 1;
    (c <= b.verses.len()).then_some((b, c))
}

/// The links whose both ends are among `marked` verses (chapter index, verse),
/// each pair once.
pub fn links_between(links: &[VLink], marked: &std::collections::HashSet<(u16, u16)>) -> Vec<VLink> {
    let mut out: Vec<VLink> = links
        .iter()
        .filter(|l| marked.contains(&(l[0], l[1])) && marked.contains(&(l[2], l[3])))
        .map(|l| if (l[0], l[1]) <= (l[2], l[3]) { *l } else { [l[2], l[3], l[0], l[1]] })
        .collect();
    out.sort();
    out.dedup();
    out
}

/// The links that start or end in the chapters `from..=to`.
/// The words of a text, lower-cased, letters only ("Lord's" → lord, s).
fn words_of(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty()).map(|w| w.to_lowercase()).collect()
}

/// Every word of a Bible and the verses it's in, as (chapter index, verse),
/// in Bible order: made once per Bible, so a word search is a lookup.
pub type WordIndex = std::collections::HashMap<String, Vec<(u16, u16)>>;

/// Make a word index from each verse's (chapter index, verse, text).
pub fn word_index(verses: impl Iterator<Item = (u16, u16, String)>) -> WordIndex {
    let mut ix: WordIndex = Default::default();
    for (c, v, text) in verses {
        let mut seen: Vec<String> = vec![];
        for w in words_of(&text) {
            if !seen.contains(&w) {
                ix.entry(w.clone()).or_default().push((c, v));
                seen.push(w);
            }
        }
    }
    ix
}

/// One Bible's word index at a time, shared by every page that searches
/// words (the cross-references, the verse map, the suggestions), keyed by
/// the Bible's name and its number of chapters (the Apocrypha changes it).
static WORDS: std::sync::Mutex<Option<(String, std::sync::Arc<WordIndex>)>> = std::sync::Mutex::new(None);
static WORDS_BUILDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn words_key(bible: &str, chapters: usize) -> String {
    format!("{bible} {chapters}")
}

/// Drop the kept word index (tests start from none).
#[cfg(test)]
pub fn forget_words() {
    if let Ok(mut w) = WORDS.lock() {
        *w = None;
    }
}

/// The word index for this key, if it's made.
pub fn cached_words(key: &str) -> Option<std::sync::Arc<WordIndex>> {
    WORDS.lock().ok()?.as_ref().filter(|(k, _)| k == key).map(|(_, ix)| ix.clone())
}

/// Make a Bible's word index (slow: reads every verse) and keep it.
pub fn make_words(m: &bible_sword::Module, chs: &[(String, u16, u16)]) -> std::sync::Arc<WordIndex> {
    let texts = chs.iter().enumerate().flat_map(|(i, (b, c, n))| (1..=*n).filter_map(move |v| m.verse_plain(b, *c, v).map(|t| (i as u16, v, t))));
    let ix = std::sync::Arc::new(word_index(texts));
    if let Ok(mut w) = WORDS.lock() {
        *w = Some((words_key(&m.name, chs.len()), ix.clone()));
    }
    ix
}

/// Call `done` with the Bible's word index: at once if it's made, else when
/// it is, made in the background (once, even if several pages ask).
pub fn when_words(m: std::sync::Arc<bible_sword::Module>, chs: Vec<(String, u16, u16)>, done: impl FnOnce(std::sync::Arc<WordIndex>) + 'static) {
    use std::sync::atomic::Ordering;
    let key = words_key(&m.name, chs.len());
    if let Some(ix) = cached_words(&key) {
        done(ix);
        return;
    }
    let mut done = Some(done);
    if !WORDS_BUILDING.swap(true, Ordering::SeqCst) {
        gtk::glib::spawn_future_local(async move {
            let res = gtk::gio::spawn_blocking(move || make_words(&m, &chs)).await;
            WORDS_BUILDING.store(false, Ordering::SeqCst);
            if let (Ok(ix), Some(f)) = (res, done.take()) {
                f(ix);
            }
        });
    } else {
        // another page is making it: wait for it
        gtk::glib::timeout_add_local(std::time::Duration::from_millis(250), move || match cached_words(&key) {
            Some(ix) => {
                if let Some(f) = done.take() {
                    f(ix);
                }
                gtk::glib::ControlFlow::Break
            }
            None if WORDS_BUILDING.load(Ordering::SeqCst) => gtk::glib::ControlFlow::Continue,
            // it was another Bible's: now make this one's
            None => {
                if let Some(f) = done.take() {
                    when_words(m.clone(), chs.clone(), f);
                }
                gtk::glib::ControlFlow::Break
            }
        });
    }
}

/// The verses with every word of `query` (whole words, any case): one
/// lookup per word, then what they have in common.
pub fn find_words(ix: &WordIndex, query: &str) -> Vec<(u16, u16)> {
    let words = words_of(query);
    let Some((first, rest)) = words.split_first() else { return vec![] };
    let mut hits = ix.get(first).cloned().unwrap_or_default();
    for w in rest {
        let other: std::collections::HashSet<&(u16, u16)> = ix.get(w).map(|v| v.iter().collect()).unwrap_or_default();
        hits.retain(|h| other.contains(h));
    }
    hits
}

/// A search for a word (or a few words in a row) as a matcher: whole words
/// only, any case, so "sin" finds "sin" but not "sing" or "business". None
/// when it has no letters.
#[cfg(test)]
pub fn word_matcher(query: &str) -> Option<impl Fn(&str) -> bool> {
    let q = words_of(query);
    if q.is_empty() {
        return None;
    }
    Some(move |text: &str| {
        let t = words_of(text);
        t.windows(q.len()).any(|w| w == q.as_slice())
    })
}

pub fn links_of_range(links: &[VLink], from: u16, to: u16) -> Vec<VLink> {
    links.iter().filter(|l| (from..=to).contains(&l[0]) || (from..=to).contains(&l[2])).copied().collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_word_index_finds_whole_words_at_once() {
        let ix = super::word_index(
            [(0u16, 1u16, "In the beginning God created"), (0, 2, "And the LORD God formed man"), (1, 1, "Sing unto the LORD"), (1, 2, "for sin is a reproach")]
                .into_iter()
                .map(|(c, v, t)| (c, v, t.to_string())),
        );
        assert_eq!(super::find_words(&ix, "LORD"), [(0, 2), (1, 1)], "any case, in Bible order");
        assert_eq!(super::find_words(&ix, "sin"), [(1, 2)], "not \"Sing\"");
        assert_eq!(super::find_words(&ix, "the LORD God"), [(0, 2)], "every word");
        assert!(super::find_words(&ix, "nothing").is_empty());
        assert!(super::find_words(&ix, "  ").is_empty());
    }

    #[test]
    fn a_word_search_matches_whole_words_only() {
        let m = super::word_matcher("sin").unwrap();
        assert!(m("he that is without sin among you"));
        assert!(m("Sin lieth at the door"), "any case");
        assert!(m("for sin: and"), "beside punctuation");
        assert!(!m("And the Hivite, and the Arkite, and the Sinite,"), "not inside a word (Genesis 10:17)");
        assert!(!m("and thou shalt be a blessing:"), "not inside a word (Genesis 12:2)");
        assert!(!m("about my Father's business"));
        // a few words in a row
        let p = super::word_matcher("by grace").unwrap();
        assert!(p("For by grace are ye saved"));
        assert!(!p("grace by faith"), "in that order");
        assert!(super::word_matcher("  ").is_none());
        assert!(super::word_matcher("123").is_none());
    }

    use super::*;

    fn bible() -> Vec<(String, u16, u16)> {
        // three books: 2 chapters of 10, 1 of 5, 3 of 20
        let mut v = vec![];
        for c in 1..=2 {
            v.push(("Gen".to_string(), c, 10));
        }
        v.push(("Ruth".to_string(), 1, 5));
        for c in 1..=3 {
            v.push(("Ps".to_string(), c, 20));
        }
        v
    }

    #[test]
    fn every_book_gets_one_block_in_reading_order() {
        let b = layout(&bible());
        let names: Vec<&str> = b.iter().map(|b| b.book.as_str()).collect();
        assert_eq!(names, ["Gen", "Ruth", "Ps"]);
        assert_eq!(b[2].first_ch, 3);
        assert_eq!(b[2].total(), 60);
    }

    #[test]
    fn blocks_stay_on_the_map_and_never_overlap() {
        let b = layout(&bible());
        for x in &b {
            assert!(x.x >= 0.0 && x.y >= 0.0 && x.x + x.w <= MAP_W + 0.01 && x.y + x.h <= MAP_H + 0.01, "{x:?}");
        }
        for (i, a) in b.iter().enumerate() {
            for c in &b[i + 1..] {
                let apart = a.x + a.w <= c.x || c.x + c.w <= a.x || a.y + a.h <= c.y || c.y + c.h <= a.y;
                assert!(apart, "{} and {} overlap", a.book, c.book);
            }
        }
    }

    #[test]
    fn every_verse_has_its_own_cell_and_is_found_again() {
        let b = layout(&bible());
        for blk in &b {
            for (c, &n) in blk.verses.iter().enumerate() {
                for v in 1..=n {
                    let (x, y, w, h) = blk.cell(c + 1, v).unwrap();
                    assert_eq!(blk.verse_at(x + w / 2.0, y + h / 2.0), Some((c + 1, v)), "{} {}:{}", blk.book, c + 1, v);
                }
            }
        }
        assert!(b[0].cell(3, 1).is_none() && b[0].cell(1, 11).is_none());
    }

    #[test]
    fn columns_stand_side_by_side_as_tall_as_their_books() {
        let b = layout_columns(&bible());
        assert!(b.windows(2).all(|w| w[0].x + w[0].w <= w[1].x), "left to right, no overlap");
        let ps = b.iter().find(|x| x.book == "Ps").unwrap();
        assert!((ps.y + ps.h - MAP_H).abs() < 0.01, "the longest book fills the height");
        let gen = b.iter().find(|x| x.book == "Gen").unwrap();
        assert!(gen.h < ps.h);
        for blk in &b {
            let (x, y, w, h) = blk.cell(1, 1).unwrap();
            assert_eq!(blk.verse_at(x + w / 2.0, y + h / 2.0), Some((1, 1)));
        }
    }

    #[test]
    fn chapters_are_found_in_their_book() {
        let b = layout(&bible());
        let (blk, c) = locate(&b, 4).unwrap();
        assert_eq!((blk.book.as_str(), c), ("Ps", 2));
        assert!(locate(&b, 9).is_none());
    }

    #[test]
    fn links_between_marked_verses_count_once() {
        let marked: std::collections::HashSet<(u16, u16)> = [(0, 1), (3, 5)].into_iter().collect();
        let links = vec![[0, 1, 3, 5], [3, 5, 0, 1], [0, 1, 2, 2]];
        assert_eq!(links_between(&links, &marked), vec![[0, 1, 3, 5]]);
        assert_eq!(links_of_range(&links, 2, 2).len(), 1);
    }

    #[test]
    fn the_real_bible_fills_seven_rows() {
        crate::testutil::isolate();
        let lib = bible_sword::Library::scan();
        let Some(m) = lib.get("engKJV2006eb").or_else(|| lib.get("KJV")) else { return };
        let b = layout(&crate::crossrefs_data::chapters(&m));
        assert_eq!(b.len(), 66);
        let rows: std::collections::BTreeSet<i64> = b.iter().map(|x| x.y.round() as i64).collect();
        assert_eq!(rows.len(), 7);
    }
}

/// Installed topical indexes the verse map can take themes from: Nave's
/// Topical Bible and others like it. Not Torrey's: its entries carry no
/// references this app can place, so every topic came out empty.
pub fn topical_sources(lib: &bible_sword::Library) -> Vec<std::sync::Arc<bible_sword::Module>> {
    let mut out: Vec<_> = lib
        .of_kind(bible_sword::Kind::Lexicon)
        .into_iter()
        .filter(|m| {
            let d = m.description().to_lowercase();
            let n = m.name.to_lowercase();
            !n.contains("torrey") && (n.contains("nave") || d.contains("topical"))
        })
        .collect();
    out.sort_by_key(|m| m.description().to_lowercase());
    out
}

/// The verses a topical entry lists: its tagged references (osisRef or
/// passage attributes) and any references written in its text.
pub fn theme_refs(raw: &str, source_type: &str) -> Vec<bible_core::refs::Ref> {
    use bible_core::refs::{find_refs, parse_osis};
    let mut out: Vec<bible_core::refs::Ref> = vec![];
    for attr in ["osisRef=\"", "passage=\""] {
        let mut rest = raw;
        while let Some(i) = rest.find(attr) {
            rest = &rest[i + attr.len()..];
            let end = rest.find('"').unwrap_or(rest.len());
            let val = &rest[..end];
            // OSIS ("Gen.1.26 Gen.2.7"), or written out ("Ge 1:26; 2:7, 9")
            let mut osis = false;
            for one in val.split([' ', ';']) {
                let first = one.split('-').next().unwrap_or("");
                // only what looks like OSIS ("Gen.1.26"), not a bare "Ge"
                if !first.contains('.') {
                    continue;
                }
                if let Some(r) = parse_osis(first) {
                    out.push(r);
                    osis = true;
                }
            }
            if !osis {
                out.extend(ref_list(val));
            }
        }
    }
    // paragraphs and line breaks as line ends, so a heading and the first
    // reference after it don't run together ("CREATORGe 1:1")
    let spaced = raw.replace("</p>", "</p>\n").replace("<br>", "\n").replace("<br/>", "\n").replace("<br />", "\n").replace("</li>", "</li>\n");
    let plain = bible_sword::markup::plain(source_type, &spaced);
    out.extend(find_refs(&plain).into_iter().map(|f| f.r));
    // lists that carry the book on ("Ge 1:26; 2:7"), as older indexes write them
    out.extend(ref_list(&plain));
    out.retain(|r| r.chapter > 0);
    out.sort_by(|a, b| (a.book.as_str(), a.chapter, a.verse).cmp(&(b.book.as_str(), b.chapter, b.verse)));
    out.dedup_by(|a, b| a.book == b.book && a.chapter == b.chapter && a.verse == b.verse);
    out
}

/// References in a written list, where a book carries on to the references
/// after it: "Ge 1:26; 2:7, 9; Ps 8:5" is Genesis 1:26, 2:7, 2:9 and Psalm 8:5.
pub fn ref_list(text: &str) -> Vec<bible_core::refs::Ref> {
    use bible_core::refs::{parse, Ref};
    let mut out = vec![];
    let mut book: Option<String> = None;
    let mut chapter: u16 = 0;
    for piece in text.split([';', '\n']) {
        for (i, part) in piece.split(',').enumerate() {
            let part = part.trim().trim_end_matches(['.', ')']).trim_start_matches('(');
            let first = part.split(['-', '–']).next().unwrap_or("").trim();
            if first.is_empty() {
                continue;
            }
            if first.chars().any(|c| c.is_alphabetic()) {
                // a book named: read it whole, or the reference at its end
                // ("GOD, THE CREATOR Ge 1:1")
                let words: Vec<&str> = first.split_whitespace().collect();
                let tail = |n: usize| (words.len() >= n).then(|| words[words.len() - n..].join(" "));
                let found = parse(first).filter(|r| r.chapter > 0).or_else(|| [2, 3].into_iter().filter_map(tail).find_map(|t| parse(&t).filter(|r| r.chapter > 0)));
                if let Some(r) = found {
                    book = Some(r.book.clone());
                    chapter = r.chapter;
                    out.push(r);
                } else {
                    book = None;
                }
                continue;
            }
            let Some(b) = book.clone() else { continue };
            if let Some((c, v)) = first.split_once(':') {
                // "2:7": a new chapter in the same book
                if let (Ok(c), Ok(v)) = (c.trim().parse::<u16>(), v.trim().parse::<u16>()) {
                    chapter = c;
                    out.push(Ref::new(&b, c, v));
                }
            } else if let Ok(v) = first.parse::<u16>() {
                // "9" after a comma: another verse of the same chapter
                if i > 0 && chapter > 0 {
                    out.push(Ref::new(&b, chapter, v));
                }
            }
        }
    }
    out
}

/// Mark these references on the map: (chapter index, verse), with a whole
/// chapter marked by its first verse.
pub fn mark_refs(chapters: &[(String, u16, u16)], refs: &[bible_core::refs::Ref]) -> std::collections::HashSet<(u16, u16)> {
    let index: std::collections::HashMap<(&str, u16), usize> =
        chapters.iter().enumerate().map(|(i, (b, c, _))| ((b.as_str(), *c), i)).collect();
    refs.iter()
        .filter_map(|r| index.get(&(r.book.as_str(), r.chapter)).map(|&i| (i as u16, r.verse.max(1))))
        .collect()
}

#[cfg(test)]
mod theme_tests {
    use super::*;

    #[test]
    fn tagged_and_written_references_are_both_read() {
        let raw = r#"<scripRef passage="Gen 1:26">Ge 1:26</scripRef> and <reference osisRef="Matt.28.19-Matt.28.20">Mt 28:19</reference>; see also 2 Cor 13:14."#;
        let refs = theme_refs(raw, "ThML");
        let names: Vec<String> = refs.iter().map(|r| format!("{}.{}.{}", r.book, r.chapter, r.verse)).collect();
        assert!(names.contains(&"Matt.28.19".to_string()), "{names:?}");
        assert!(names.contains(&"2Cor.13.14".to_string()), "{names:?}");
        assert_eq!(names.len(), names.iter().collect::<std::collections::HashSet<_>>().len(), "no duplicates");
    }

    #[test]
    fn references_land_on_their_chapters() {
        let chs = vec![("Gen".to_string(), 1, 31), ("Matt".to_string(), 28, 20)];
        let refs = vec![bible_core::refs::Ref::new("Matt", 28, 19), bible_core::refs::Ref::new("Rev", 1, 1)];
        let m = mark_refs(&chs, &refs);
        assert_eq!(m.into_iter().collect::<Vec<_>>(), vec![(1, 19)], "a book this Bible lacks is skipped");
    }
}

/// A theme someone made or was given: a name, where its list comes from, and
/// its verses as OSIS references. Saved as a small JSON file that can be
/// shared; the app adds no verses of its own.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct OwnTheme {
    pub name: String,
    /// where the list comes from, in the maker's words (a book and page, a URL)
    #[serde(default)]
    pub source: String,
    pub refs: Vec<String>,
}

impl OwnTheme {
    /// Read references written any common way, one or many per line
    /// ("Ps 82:1", "Gen.1.26", "Deut 32:8-9"), into OSIS references.
    pub fn parse_refs(text: &str) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        for word in text.split(|c: char| c.is_whitespace() || c == ',' || c == ';') {
            // only the dotted OSIS form here ("Gen.1.26"); a bare book name isn't a verse
            if !(word.contains('.') && word.chars().any(|c| c.is_ascii_digit())) {
                continue;
            }
            if let Some(r) = bible_core::refs::parse_osis(word.split('-').next().unwrap_or(word)) {
                if r.chapter > 0 {
                    out.push(format!("{}.{}.{}", r.book, r.chapter, r.verse.max(1)));
                }
            }
        }
        // each piece between commas, semicolons or lines, as one reference ("Ps 82")
        for piece in text.split([',', ';', '\n']) {
            let piece = piece.trim();
            let first = piece.split(['-', '–']).next().unwrap_or(piece).trim();
            if let Some(r) = bible_core::refs::parse(first) {
                if r.chapter > 0 {
                    out.push(format!("{}.{}.{}", r.book, r.chapter, r.verse.max(1)));
                }
            }
        }
        for f in bible_core::refs::find_refs(text) {
            out.push(format!("{}.{}.{}", f.r.book, f.r.chapter, f.r.verse.max(1)));
        }
        out.sort();
        out.dedup();
        out
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// A theme from a shared file; refuses one with no name or no verses.
    pub fn from_json(text: &str) -> Result<OwnTheme, String> {
        let t: OwnTheme = serde_json::from_str(text).map_err(|e| format!("not a theme file: {e}"))?;
        if t.name.trim().is_empty() {
            return Err("the theme has no name".into());
        }
        let refs: Vec<String> = t.refs.iter().filter(|r| bible_core::refs::parse_osis(r).is_some()).cloned().collect();
        if refs.is_empty() {
            return Err("the theme lists no verses this app can read".into());
        }
        Ok(OwnTheme { refs, ..t })
    }

    pub fn verses(&self) -> Vec<bible_core::refs::Ref> {
        self.refs.iter().filter_map(|r| bible_core::refs::parse_osis(r)).collect()
    }
}

/// Where your themes are kept.
pub fn themes_dir() -> std::path::PathBuf {
    #[cfg(test)]
    if let Some(p) = THEMES_AT.with(|t| t.borrow().clone()) {
        return p;
    }
    dirs::data_dir().unwrap_or_else(|| ".".into()).join("bible-app").join("themes")
}

#[cfg(test)]
thread_local! {
    static THEMES_AT: std::cell::RefCell<Option<std::path::PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// In tests: give this thread an empty themes folder of its own.
#[cfg(test)]
pub fn fresh_themes(name: &str) {
    crate::testutil::isolate();
    let p = std::env::temp_dir().join(format!("bible-app-test-{}", std::process::id())).join("themes").join(name);
    let _ = std::fs::remove_dir_all(&p);
    THEMES_AT.with(|t| *t.borrow_mut() = Some(p));
}

fn file_name(name: &str) -> String {
    let safe: String = name.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    format!("{}.json", safe.trim_matches('-'))
}

/// The file a theme of this name is in, or a free one for a new theme: two
/// names can come out the same as a file's ("Hope" and "Hope!").
fn theme_path(name: &str) -> std::path::PathBuf {
    let dir = themes_dir();
    let holds = |p: &std::path::Path| std::fs::read_to_string(p).ok().and_then(|t| OwnTheme::from_json(&t).ok()).map(|t| t.name);
    if let Some(p) = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).find(|p| holds(p).as_deref() == Some(name)) {
        return p;
    }
    let file = file_name(name);
    let base = file.trim_end_matches(".json").to_string();
    (1..).map(|i| dir.join(if i == 1 { file.clone() } else { format!("{base}-{i}.json") })).find(|p| !p.exists()).expect("a free name")
}

/// Save (or replace) a theme in your themes folder.
pub fn save_theme(t: &OwnTheme) -> std::io::Result<std::path::PathBuf> {
    let dir = themes_dir();
    std::fs::create_dir_all(&dir)?;
    let path = theme_path(&t.name);
    std::fs::write(&path, t.to_json())?;
    Ok(path)
}

pub fn delete_theme(t: &OwnTheme) -> std::io::Result<()> {
    std::fs::remove_file(theme_path(&t.name))
}

/// Every saved theme, by name; unreadable files are skipped.
pub fn load_themes() -> Vec<OwnTheme> {
    let mut out: Vec<OwnTheme> = std::fs::read_dir(themes_dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| std::fs::read_to_string(e.path()).ok())
        .filter_map(|t| OwnTheme::from_json(&t).ok())
        .collect();
    out.sort_by_key(|t| t.name.to_lowercase());
    out
}

#[cfg(test)]
mod own_theme_tests {
    use super::*;

    fn council() -> OwnTheme {
        OwnTheme { name: "Divine council".into(), source: "My notes, p. 12".into(), refs: OwnTheme::parse_refs("Ps 82:1, Deut 32:8-9; 1 Kgs 22:19\nJob.1.6") }
    }

    #[test]
    fn references_are_read_however_they_are_written() {
        let r = council().refs;
        for want in ["Ps.82.1", "Deut.32.8", "1Kgs.22.19", "Job.1.6"] {
            assert!(r.contains(&want.to_string()), "{want} in {r:?}");
        }
        assert_eq!(r.len(), 4, "no duplicates: {r:?}");
    }

    #[test]
    fn book_names_alone_are_not_verses() {
        assert!(OwnTheme::parse_refs("Psalms Deut Genesis").is_empty());
        assert!(OwnTheme::parse_refs("").is_empty());
        assert_eq!(OwnTheme::parse_refs("Ps 82; Gen.1.26"), ["Gen.1.26", "Ps.82.1"], "a whole chapter is marked by its first verse");
    }

    #[test]
    fn a_theme_survives_a_round_trip_through_json() {
        let t = council();
        assert_eq!(OwnTheme::from_json(&t.to_json()).unwrap(), t);
    }

    #[test]
    fn broken_or_empty_files_are_refused() {
        assert!(OwnTheme::from_json("not json").is_err());
        assert!(OwnTheme::from_json(r#"{"name":"","refs":["Gen.1.1"]}"#).is_err());
        assert!(OwnTheme::from_json(r#"{"name":"X","refs":["nonsense"]}"#).is_err());
        let ok = OwnTheme::from_json(r#"{"name":"X","refs":["Gen.1.1","nonsense"]}"#).unwrap();
        assert_eq!(ok.refs, ["Gen.1.1"], "unreadable references are dropped");
        assert_eq!(ok.source, "", "source is optional");
    }

    #[test]
    fn a_second_bible_s_words_come_too() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx_with_books();
            let two: Vec<_> = ctx.lib().of_kind(bible_sword::Kind::Bible).into_iter().filter(|m| m.is_readable()).take(2).collect();
            if two.len() < 2 {
                return;
            }
            let got = std::rc::Rc::new(std::cell::Cell::new(0));
            for m in two {
                let g = got.clone();
                // one chapter is enough to index
                when_words(m, vec![("John".into(), 3, 36)], move |_| g.set(g.get() + 1));
            }
            let t = std::time::Instant::now();
            while got.get() < 2 && t.elapsed().as_secs() < 30 {
                crate::testutil::pump();
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            assert_eq!(got.get(), 2);
            super::forget_words();
        });
    }

    #[test]
    fn themes_with_names_alike_keep_a_file_each() {
        fresh_themes("alike");
        for n in ["Hope", "Hope!", "Faith/Works", "Faith Works"] {
            save_theme(&OwnTheme { name: n.into(), ..council() }).unwrap();
        }
        let names = || load_themes().into_iter().map(|t| t.name).collect::<Vec<_>>();
        assert_eq!(names(), ["Faith Works", "Faith/Works", "Hope", "Hope!"]);
        save_theme(&OwnTheme { name: "Hope!".into(), source: "changed".into(), ..council() }).unwrap();
        assert_eq!(names().len(), 4, "saved again, it replaces itself");
        delete_theme(&OwnTheme { name: "Hope!".into(), ..council() }).unwrap();
        assert_eq!(names(), ["Faith Works", "Faith/Works", "Hope"], "and only itself goes");
    }

    #[test]
    fn themes_are_saved_listed_and_deleted() {
        fresh_themes("save-list-delete");
        let t = OwnTheme { name: "Test theme for saving".into(), ..council() };
        let p = save_theme(&t).unwrap();
        assert!(p.ends_with("test-theme-for-saving.json"));
        assert!(load_themes().contains(&t));
        delete_theme(&t).unwrap();
        assert!(!load_themes().contains(&t));
    }
}


#[cfg(test)]
mod ref_list_tests {
    use super::*;

    fn names(v: Vec<bible_core::refs::Ref>) -> Vec<String> {
        v.into_iter().map(|r| format!("{}.{}.{}", r.book, r.chapter, r.verse)).collect()
    }

    #[test]
    fn a_book_carries_on_through_a_list() {
        assert_eq!(names(ref_list("Ge 1:26; 2:7, 9; Ps 8:5")), ["Gen.1.26", "Gen.2.7", "Gen.2.9", "Ps.8.5"]);
        assert_eq!(names(ref_list("Joh 3:16-18; 1Jo 4:8")), ["John.3.16", "1John.4.8"]);
        assert!(ref_list("no references here").is_empty());
        assert!(ref_list("2:7, 9").is_empty(), "no book named: nothing guessed");
    }

    #[test]
    fn thml_index_entries_are_read_however_they_write_references() {
        // a passage attribute written out, with the book carried on
        let raw = r#"<scripRef passage="Ge 1:26; 2:7">Ge 1:26; 2:7</scripRef>"#;
        assert_eq!(names(theme_refs(raw, "ThML")), ["Gen.1.26", "Gen.2.7"]);
        // references only in the text, as older indexes have them
        let raw = "<p>GOD, THE CREATOR</p><p>Ge 1:1; Ps 33:6, 9; Joh 1:3</p>";
        assert_eq!(names(theme_refs(raw, "ThML")), ["Gen.1.1", "John.1.3", "Ps.33.6", "Ps.33.9"]);
        // OSIS references still read as before
        let raw = r#"<reference osisRef="Gen.1.26">"#;
        assert_eq!(names(theme_refs(raw, "OSIS")), ["Gen.1.26"]);
    }

    #[test]
    fn torreys_is_not_a_theme_source() {
        // its entries carry no references the app can place: left out even if installed
        let d = |name: &str, desc: &str| -> bool { let n = name.to_lowercase(); let d = desc.to_lowercase(); !n.contains("torrey") && (n.contains("nave") || d.contains("topical")) };
        assert!(!d("Torrey", "R. A. Torrey's New Topical Textbook"));
        assert!(d("Nave", "Nave's Topical Bible"));
        assert!(d("TestNave", "Test Topical Bible"));
    }

}
