//! What It Points Back To: a New Testament chapter's verses, and the Old
//! Testament verses most people agree they point to.

use super::links::{all, many, verses, Id, Link, CREDIT};
use super::marks::{flow, Ink, Lay, Mark, Room, Side};
use super::{Ask, Go, Item, Made, Opens, Picture, Scene, Sorry};
use crate::i18n::{t, with};
use bible_core::v11n::kjv;
use bible_core::Ref;
use std::ops::Range;

/// The most the drawing has room for.
const MOST: usize = 13;
const COLOUR: usize = 0;

/// The first book of the New Testament.
pub fn new_testament() -> usize {
    kjv().book_index("Matt").unwrap_or(39)
}

/// A chapter's links to the Old Testament, the most agreed on first, each of
/// its verses once; and how many there are in all.
pub fn pointing_back(links: &[Link], chapter: Range<Id>) -> (Vec<Link>, usize) {
    let old = verses().chapter("Matt", 1).start;
    let mut found: Vec<Link> = links.iter().filter(|l| chapter.contains(&l.from) && l.to < old).copied().collect();
    let n = found.len();
    found.sort_by_key(|l| (std::cmp::Reverse(l.votes), l.from, l.to));
    let mut seen = std::collections::HashSet::new();
    found.retain(|l| l.votes > 0 && seen.insert(l.to));
    (found, n)
}

pub struct Curves {
    chapter: String,
    heads: String,
    /// the chapter's verses, in order
    from: Vec<String>,
    /// from which of them, to which verse, its words, and its votes; in order
    to: Vec<(usize, String, String, i32, usize)>,
}

impl Lay for Curves {
    fn lay(&self, r: &Room) -> Vec<Mark> {
        let (top, rows) = (62.0, self.to.len());
        // (a few stand near the top, and don't spread to the foot of the page)
        let step = ((r.h - top - 24.0) / (rows.max(2) - 1) as f64).clamp(30.0, 52.0);
        let y = |i: usize| top + i as f64 * step;
        let x = (r.w * 0.2).clamp(96.0, 150.0);
        let over = (r.w * 0.42).clamp(190.0, 320.0);
        let mut out = vec![r.words((16.0, 24.0), &self.chapter, 16.0, true, Side::Start, Ink::Text), r.words((over + 12.0, 24.0), &self.heads, 16.0, true, Side::Start, Ink::Text)];
        // each verse stands in the middle of those it points to, never on
        // the one before it
        let mut at: Vec<f64> = vec![];
        for (v, _) in self.from.iter().enumerate() {
            let mine: Vec<f64> = self.to.iter().enumerate().filter(|(_, l)| l.0 == v).map(|(i, _)| y(i)).collect();
            let mid = mine.iter().sum::<f64>() / mine.len().max(1) as f64;
            at.push(at.last().map_or(mid, |b| mid.max(b + 26.0)));
        }
        for (i, l) in self.to.iter().enumerate() {
            out.push(Mark::line(flow((x, at[l.0]), (over, y(i))), 1.0 + (l.3 as f64 * 0.4).min(12.0), Ink::Theme(COLOUR)).alpha(0.75).of(l.4));
        }
        for (i, l) in self.to.iter().enumerate() {
            out.push(r.words((over + 12.0, y(i) - 8.0), &l.1, 13.5, true, Side::Start, Ink::Text).of(l.4));
            out.push(r.verse((over + 12.0, y(i) + 10.0), &l.2, 13.0, r.w - over - 28.0, Ink::Text).alpha(0.8).of(l.4));
        }
        for (v, name) in self.from.iter().enumerate() {
            out.push(Mark::disc((x, at[v]), 5.0, Ink::Theme(COLOUR)));
            out.push(r.words((x - 12.0, at[v]), name, 14.0, true, Side::End, Ink::Text));
        }
        out
    }
}

/// "Heb.1", if it's a chapter of the New Testament.
fn chapter_of(r: &Ref) -> Option<String> {
    (kjv().book_index(&r.book)? >= new_testament() && !verses().chapter(&r.book, r.chapter).is_empty()).then(|| format!("{}.{}", r.book, r.chapter))
}

pub fn make(a: &Ask) -> Made {
    let read = |s: &str| bible_core::refs::parse_osis(s).filter(|r| chapter_of(r).is_some());
    let Some(m) = a.bible.clone() else { return Err(Sorry::no_bible(&t("Download a Bible from Downloads first."))) };
    // to begin with: the chapter you're reading, where it's in the New Testament
    let here = a.here.as_ref().and_then(chapter_of).filter(|_| a.subject.is_empty());
    let at = |s: &str| {
        let r = read(s)?;
        Some((pointing_back(all(), verses().chapter(&r.book, r.chapter)), r)).filter(|((l, _), _)| !l.is_empty() || !a.subject.is_empty())
    };
    let Some(((found, n), r)) = at(&a.subject).or_else(|| at(here.as_deref()?)).or_else(|| at("Heb.1")) else { return Err(Sorry { title: t("No chapter found"), says: String::new(), get: None }) };
    let chapter = Ref::new(&r.book, r.chapter, 0);
    let v = verses();
    let text = |id: Id| {
        let r = v.at(id);
        m.verse_plain(&r.book, r.chapter, r.verse).unwrap_or_default().trim().to_string()
    };
    let shown = &found[..found.len().min(MOST)];
    let mut order: Vec<usize> = (0..shown.len()).collect();
    order.sort_by_key(|i| (shown[*i].from, shown[*i].to));
    let mut from: Vec<Id> = shown.iter().map(|l| l.from).collect();
    from.sort_unstable();
    from.dedup();
    let picture = Curves {
        chapter: chapter.to_string(),
        heads: t("What it points back to"),
        from: from.iter().map(|id| with("verse {n}", &[("n", &v.at(*id).verse.to_string())])).collect(),
        to: order.iter().map(|i| (*i, shown[*i])).map(|(i, l)| (from.iter().position(|f| *f == l.from).unwrap_or(0), v.at(l.to).to_string(), text(l.to), l.votes, i)).collect(),
    };
    let agree = |n: i32| if n == 1 { t("1 vote") } else { with("{n} votes", &[("n", &n.to_string())]) };
    let items = found
        .iter()
        .map(|l| Item {
            name: v.at(l.to).to_string(),
            detail: format!("{} · {}", with("verse {n}", &[("n", &v.at(l.from).verse.to_string())]), agree(l.votes)),
            title: v.at(l.to).to_string(),
            says: with("{from} points back to it. {votes} from readers say so.", &[("from", &v.at(l.from).to_string()), ("votes", &agree(l.votes))]),
            opens: vec![Opens::Verse(v.at(l.from)), Opens::Verse(v.at(l.to))],
            go: Some((t("Read It in the Bible"), Go::Read(v.at(l.to)))),
        })
        .collect::<Vec<_>>();
    let bar = if found.is_empty() {
        with("No links from {chapter} to the Old Testament that readers agree on.", &[("chapter", &chapter.to_string())])
    } else {
        with("The {n} most agreed on, of {all} Old Testament links in {chapter}.", &[("n", &shown.len().to_string()), ("all", &many(n)), ("chapter", &chapter.to_string())])
    };
    Ok(Scene { subject: format!("{}.{}", r.book, r.chapter), title: chapter.to_string(), says: bar.clone(), list: t("The Old Testament verses, the most agreed on first"), items, bar, credit: CREDIT.into(), picture: Picture::Marks(Box::new(picture)) })
}

/// The New Testament's chapters, and how many verses each has.
fn chapters() -> Vec<(String, u16, u16)> {
    kjv().books.iter().skip(new_testament()).flat_map(|b| (1..=b.chapters()).map(|c| (b.osis.clone(), c, b.verse_count(c)))).collect()
}

pub fn suggest(_: &Ask, typed: &str) -> Vec<crate::suggest::Item> {
    crate::suggest::passages(&chapters(), typed)
}

pub fn meant(_: &Ask, typed: &str) -> Option<String> {
    let r = bible_core::refs::parse(typed).or_else(|| Some(Ref::new(&bible_core::refs::canonical_book(typed.trim())?, 1, 0)))?;
    chapter_of(&Ref { chapter: r.chapter.max(1), ..r })
}

#[cfg(test)]
mod tests {
    use super::super::marks::{letters, untidy, Shape};
    use super::*;

    /// As worked out apart from the app, in Python: 139 links, Psalms 45:6 the
    /// most agreed on, with 16 votes.
    #[test]
    fn hebrews_1_points_back_to_the_psalms_first() {
        let v = verses();
        let (found, n) = pointing_back(all(), v.chapter("Heb", 1));
        assert_eq!(n, 139);
        let first: Vec<(String, String, i32)> = found.iter().take(3).map(|l| (v.at(l.from).to_string(), v.at(l.to).to_string(), l.votes)).collect();
        assert_eq!(first, [("Hebrews 1:8".into(), "Psalms 45:6".into(), 16), ("Hebrews 1:5".into(), "Psalms 2:7".into(), 14), ("Hebrews 1:7".into(), "Psalms 104:4".into(), 11)]);
        let to: std::collections::HashSet<Id> = found.iter().map(|l| l.to).collect();
        assert_eq!(to.len(), found.len(), "each once");
        assert!(found.iter().all(|l| v.book(l.to) < new_testament()));
    }

    #[test]
    fn only_the_new_testament_has_chapters_here() {
        let a = |t: &str| meant(&Ask { subject: String::new(), bible: None, lib: std::sync::Arc::new(bible_sword::Library::scan_roots(&[])), here: None }, t);
        assert_eq!(a("Hebrews 2").as_deref(), Some("Heb.2"));
        assert_eq!(a("rom").as_deref(), Some("Rom.1"));
        assert_eq!(a("Genesis 1"), None);
        assert_eq!(a("Hebrews 40"), None);
    }

    #[test]
    fn the_curves_keep_their_words_apart() {
        for (from, rows) in [(7, 13), (13, 13), (1, 1), (2, 3)] {
            let c = Curves {
                chapter: "1 Thessalonians 5".into(),
                heads: "What it points back to".into(),
                from: (0..from).map(|v| format!("verse {v}")).collect(),
                to: (0..rows).map(|i| (i * from / rows, format!("1 Chronicles 17:{i}"), "He shall build an house for my name; and he shall be my son, and I will be his father".into(), i as i32, i)).collect(),
            };
            for (w, h) in [(660.0, 700.0), (1040.0, 700.0), (560.0, 560.0)] {
                let marks = c.lay(&Room { w, h, wide: &letters });
                assert!(untidy(&marks, w, h).is_empty(), "{from}/{rows} {w}×{h}: {:#?}", untidy(&marks, w, h));
                assert_eq!(marks.iter().filter(|m| matches!(m.shape, Shape::Line(_))).count(), rows);
            }
        }
    }
}
