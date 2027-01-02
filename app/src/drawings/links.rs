//! The built-in cross-references by verse number, with how many people agree
//! on each, and the sums the drawings share. Read once, off the main loop.

use bible_core::v11n::kjv;
use bible_core::Ref;
use std::sync::OnceLock;

/// A verse by its place in the King James Version's order.
pub type Id = u32;

/// From a verse to another, and the votes for it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Link {
    pub from: Id,
    pub to: Id,
    pub votes: i32,
}

/// Every verse, in order: its book's place, chapter and number.
pub struct Verses {
    pub all: Vec<(u8, u16, u16)>,
    /// where each chapter begins, by book
    starts: Vec<Vec<Id>>,
}

pub fn verses() -> &'static Verses {
    static V: OnceLock<Verses> = OnceLock::new();
    V.get_or_init(|| {
        let (mut all, mut starts) = (vec![], vec![]);
        for (b, book) in kjv().books.iter().enumerate() {
            let mut of = vec![];
            for c in 1..=book.chapters() {
                of.push(all.len() as Id);
                all.extend((1..=book.verse_count(c)).map(|v| (b as u8, c, v)));
            }
            starts.push(of);
        }
        Verses { all, starts }
    })
}

impl Verses {
    pub fn id(&self, r: &Ref) -> Option<Id> {
        let b = kjv().book_index(&r.book)?;
        if r.verse == 0 || r.verse > kjv().books[b].verse_count(r.chapter) {
            return None;
        }
        Some(self.starts[b][r.chapter as usize - 1] + r.verse as Id - 1)
    }

    pub fn at(&self, id: Id) -> Ref {
        let (b, c, v) = self.all[id as usize];
        Ref::new(&kjv().books[b as usize].osis, c, v)
    }

    pub fn book(&self, id: Id) -> usize {
        self.all[id as usize].0 as usize
    }

    /// The verses of a chapter.
    pub fn chapter(&self, book: &str, chapter: u16) -> std::ops::Range<Id> {
        let found = kjv().book_index(book).and_then(|b| Some((*self.starts[b].get((chapter as usize).checked_sub(1)?)?, kjv().books[b].verse_count(chapter))));
        found.map_or(0..0, |(s, n)| s..s + n as Id)
    }

    /// How many verses a book has.
    pub fn in_book(&self, b: usize) -> usize {
        kjv().books[b].verses.iter().map(|n| *n as usize).sum()
    }
}

/// Every link. Slow the first time: off the main loop.
pub fn all() -> &'static [Link] {
    static L: OnceLock<Vec<Link>> = OnceLock::new();
    L.get_or_init(|| {
        let v = verses();
        let id = |s: &str| {
            let mut p = s.split('-').next()?.split('.');
            v.id(&Ref::new(p.next()?, p.next()?.parse().ok()?, p.next()?.parse().ok()?))
        };
        bible_core::crossrefs::all().iter().filter_map(|(a, b, n)| Some(Link { from: id(a)?, to: id(b)?, votes: *n })).collect()
    })
}

pub const CREDIT: &str = "OpenBible.info (CC BY 4.0)";

/// "1,229"
pub fn many(n: usize) -> String {
    crate::crossrefs_data::grouped(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verses_are_numbered_there_and_back() {
        let v = verses();
        assert_eq!(v.all.len(), 31_102);
        for r in ["Gen.1.1", "Ps.119.176", "John.3.16", "Rev.22.21"] {
            let r = bible_core::refs::parse_osis(r).unwrap();
            assert_eq!(v.at(v.id(&r).unwrap()), r);
        }
        assert_eq!(v.id(&Ref::new("John", 3, 99)), None);
        assert_eq!(v.chapter("John", 3).len(), 36);
        assert!(v.chapter("John", 22).is_empty());
        assert!(all().len() > 343_000, "{}", all().len());
    }
}
