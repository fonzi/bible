//! Through Time: the books where their years are, and the cross-references
//! between them as arches over the years.

use super::links::{all, many, verses, Id, Link, CREDIT};
use super::marks::{arch, Ink, Lay, Mark, Room, Side};
use super::{Ask, Go, Item, Made, Opens, Picture, Scene, Sorry};
use crate::i18n::{t, with};
use bible_core::timeline::timeline;
use bible_core::v11n::kjv;
use bible_core::Ref;
use std::collections::HashMap;
use std::sync::OnceLock;

/// The most arches drawn from one book; the rest are in the list.
const MOST: usize = 16;
/// Two other books are joined, in grey, from this many links on.
const GREY: usize = 250;
const COLOUR: usize = 0;
/// The years drawn, from before Abraham to after the last of the letters.
const YEARS: (f64, f64) = (-2180.0, 130.0);

/// The middle of the years a book is set in, or a letter was written, by its
/// verses. None where no one can say.
pub fn year_of(b: usize) -> Option<f64> {
    let book = &kjv().books[b];
    let (mut sum, mut n) = (0.0, 0.0);
    for c in 1..=book.chapters() {
        if let Some((a, z)) = timeline().when(&book.osis, c) {
            let v = book.verse_count(c) as f64;
            sum += (a + z) as f64 / 2.0 * v;
            n += v;
        }
    }
    (n > 0.0).then(|| sum / n)
}

/// How many links join each two books, either way; the smaller place first.
type Pairs = HashMap<(usize, usize), usize>;

pub fn pairs_of(links: &[Link]) -> Pairs {
    let v = verses();
    let mut out = Pairs::new();
    for l in links {
        let (a, b) = (v.book(l.from), v.book(l.to));
        if a != b {
            *out.entry((a.min(b), a.max(b))).or_default() += 1;
        }
    }
    out
}

fn pairs() -> &'static Pairs {
    static P: OnceLock<Pairs> = OnceLock::new();
    P.get_or_init(|| pairs_of(all()))
}

/// The books joined to one, the most links first.
fn joined(p: &Pairs, me: usize) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = p.iter().filter_map(|((a, b), n)| if *a == me { Some((*b, *n)) } else if *b == me { Some((*a, *n)) } else { None }).collect();
    out.sort_by_key(|(b, n)| (std::cmp::Reverse(*n), *b));
    out
}

struct Arches {
    name: String,
    year: f64,
    /// each book's year and how many links
    to: Vec<(f64, usize)>,
    /// those between the others: year to year, and how many
    others: Vec<(f64, f64, usize)>,
    /// each era's name, its shorter one, and its years
    eras: Vec<(String, String, f64, f64)>,
}

impl Lay for Arches {
    fn lay(&self, r: &Room) -> Vec<Mark> {
        let x = |y: f64| 20.0 + (y.clamp(YEARS.0, YEARS.1) - YEARS.0) / (YEARS.1 - YEARS.0) * (r.w - 40.0);
        // the widest arch, and the years under it, in the middle of the page
        let high = ((r.w - 40.0) / 2.0).min(r.h - 130.0);
        let base = ((r.h + high) / 2.0 - 30.0).min(r.h - 90.0);
        let mut out = vec![];
        for (a, z, n) in &self.others {
            if (x(*a) - x(*z)).abs() > 6.0 {
                out.push(Mark::line(arch(x(*a), x(*z), base, high), (*n as f64 / 500.0).clamp(0.5, 6.0), Ink::Text).alpha(0.16));
            }
        }
        // (the strongest last, over the rest)
        for (i, (y, n)) in self.to.iter().enumerate().rev() {
            out.push(Mark::line(arch(x(self.year), x(*y), base, high), (1.0 + *n as f64 / 260.0).min(12.0), Ink::Theme(COLOUR)).alpha(0.75).of(i));
        }
        for (i, (name, short, a, z)) in self.eras.iter().enumerate() {
            let (a, z) = (x(*a), x(*z));
            out.push(Mark::block(a, base + 8.0, z - a, 26.0, Ink::Era(i)));
            if let Some(s) = [name, short].into_iter().find(|s| !s.is_empty() && (r.wide)(s, 12.0, false, false) + 8.0 < z - a) {
                out.push(r.words(((a + z) / 2.0, base + 21.0), s, 12.0, false, Side::Middle, Ink::OnEra));
            }
        }
        for (i, (y, _)) in self.to.iter().enumerate().rev() {
            out.push(Mark::disc((x(*y), base), 4.0, Ink::Theme(COLOUR)).of(i));
        }
        out.push(Mark::disc((x(self.year), base), 8.0, Ink::Theme(COLOUR)));
        let half = (r.wide)(&self.name, 15.0, true, false) / 2.0;
        let at = x(self.year).clamp(half + 8.0, (r.w - half - 8.0).max(half + 8.0));
        out.push(r.words((at, base + 52.0), &self.name, 15.0, true, Side::Middle, Ink::Theme(COLOUR)));
        for y in [-2000, -1500, -1000, -500, 50] {
            let says = bible_core::timeline::year(y, false);
            let wide = (r.wide)(&says, 12.0, false, false) / 2.0;
            let here = x(y as f64).clamp(wide + 6.0, r.w - wide - 6.0);
            if (here - at).abs() > half + wide + 10.0 {
                out.push(r.words((here, base + 52.0), &says, 12.0, false, Side::Middle, Ink::Text).alpha(0.75));
            }
        }
        out
    }
}

/// An era's name in less room, where it has one.
fn shorter(title: &str) -> String {
    match title {
        "Israel in Egypt" => t("Egypt"),
        "Divided kingdom" => t("Two kingdoms"),
        "Persian period" => t("Persia"),
        "Greek period" => t("Greece"),
        _ => String::new(),
    }
}

fn name(b: usize) -> String {
    Ref::new(&kjv().books[b].osis, 1, 0).book_name()
}

pub fn make(a: &Ask) -> Made {
    let book = |s: &str| kjv().book_index(s).and_then(|b| Some((b, year_of(b)?)));
    let Some((me, year)) = book(&a.subject).or_else(|| book("Isa")) else { return Err(Sorry { title: t("No dates found"), says: String::new(), get: None }) };
    let v = verses();
    let dated: Vec<Option<f64>> = (0..kjv().books.len()).map(year_of).collect();
    let to: Vec<(usize, usize, f64)> = joined(pairs(), me).into_iter().filter_map(|(b, n)| Some((b, n, dated[b]?))).collect();
    // the links most agree on, for each of them
    let mut best: HashMap<usize, Vec<&Link>> = HashMap::new();
    for l in all() {
        let (p, q) = (v.book(l.from), v.book(l.to));
        if (p == me) != (q == me) {
            best.entry(if p == me { q } else { p }).or_default().push(l);
        }
    }
    let mine = name(me);
    let items: Vec<Item> = to
        .iter()
        .map(|(b, n, _)| {
            let mut of = best.remove(b).unwrap_or_default();
            of.sort_by_key(|l| (std::cmp::Reverse(l.votes), l.from, l.to));
            let mut seen = std::collections::HashSet::new();
            let pair = |l: &Link| if v.book(l.from) == me { (l.from, l.to) } else { (l.to, l.from) };
            let opens = of.into_iter().map(pair).filter(|p: &(Id, Id)| seen.insert(*p)).take(40).map(|(p, q)| Opens::Pair(v.at(p), v.at(q))).collect();
            Item {
                name: name(*b),
                detail: with("{n} links", &[("n", &many(*n))]),
                title: with("{one} and {other}", &[("one", &mine), ("other", &name(*b))]),
                says: with("{n} cross-references join them. These are the ones most people agree on.", &[("n", &many(*n))]),
                opens,
                go: Some((with("Show {name}", &[("name", &name(*b))]), Go::Middle(kjv().books[*b].osis.clone()))),
            }
        })
        .collect();
    let drawn: Vec<(f64, usize)> = to.iter().take(MOST).map(|(_, n, y)| (*y, *n)).collect();
    let others = pairs().iter().filter(|((p, q), n)| **n >= GREY && *p != me && *q != me).filter_map(|((p, q), n)| Some((dated[*p]?, dated[*q]?, *n))).collect();
    let eras = timeline().eras.iter().filter(|e| (e.start as f64) < 100.0).map(|e| (t(&e.title), shorter(&e.title), e.start as f64, (e.end as f64).min(YEARS.1))).collect();
    let none: Vec<String> = (0..dated.len()).filter(|b| dated[*b].is_none()).map(name).collect();
    let strongest: Vec<String> = to.iter().take(4).map(|(b, n, _)| format!("{} {}", name(*b), many(*n))).collect();
    Ok(Scene {
        subject: kjv().books[me].osis.clone(),
        title: mine.clone(),
        says: with("The years are those the book is set in, or a letter was written. Not shown, with no dates to go by: {books}.", &[("books", &none.join(", "))]),
        list: t("The books it’s joined to, the most links first"),
        items,
        bar: with("Strongest from {book}: {others}. Books with no dates aren’t shown.", &[("book", &mine), ("others", &strongest.join(", "))]),
        credit: CREDIT.into(),
        picture: Picture::Marks(Box::new(Arches { name: mine, year, to: drawn, others, eras })),
    })
}

fn dated_by_name(typed: &str) -> Vec<usize> {
    let plain = |s: &str| bible_core::refs::plain(&s.to_lowercase());
    let q = plain(typed.trim());
    (0..kjv().books.len()).filter(|b| !q.is_empty() && year_of(*b).is_some() && plain(&name(*b)).starts_with(&q)).collect()
}

pub fn suggest(_: &Ask, typed: &str) -> Vec<crate::suggest::Item> {
    dated_by_name(typed)
        .into_iter()
        .take(crate::suggest::MAX)
        .map(|b| {
            let y = year_of(b).unwrap_or(0.0).round() as i32;
            crate::suggest::Item { label: name(b), detail: bible_core::timeline::year(y, true), text: name(b), word: false }
        })
        .collect()
}

pub fn meant(_: &Ask, typed: &str) -> Option<String> {
    let b = dated_by_name(typed).first().copied().or_else(|| kjv().book_index(&bible_core::refs::canonical_book(typed.trim())?).filter(|b| year_of(*b).is_some()))?;
    Some(kjv().books[b].osis.clone())
}

#[cfg(test)]
mod tests {
    use super::super::marks::{letters, untidy, Shape};
    use super::*;

    fn at(osis: &str) -> usize {
        kjv().book_index(osis).unwrap()
    }

    /// As worked out apart from the app, in Python: Isaiah's strongest.
    #[test]
    fn isaiah_is_joined_to_jeremiah_most() {
        let to = joined(pairs(), at("Isa"));
        let of = |b: &str| to.iter().find(|(x, _)| *x == at(b)).unwrap().1;
        assert_eq!((of("Jer"), of("Ezek"), of("Rev"), of("Matt")), (3462, 1879, 1229, 1173));
        assert!(to.windows(2).all(|w| w[0].1 >= w[1].1));
    }

    #[test]
    fn a_book_no_one_can_date_has_no_year_and_isn_t_offered() {
        assert!(year_of(at("Job")).is_none() && year_of(at("Ps")).is_none());
        assert_eq!(year_of(at("Isa")), Some(-710.5));
        assert!(year_of(at("Matt")).unwrap() > 20.0, "most of it is the ministry");
        assert!(dated_by_name("psalms").is_empty() && !dated_by_name("isa").is_empty());
    }

    #[test]
    fn the_years_and_names_under_the_arches_keep_apart() {
        for b in ["Gen", "Isa", "Rev", "1Thess", "Mal", "Exod"] {
            let arches = Arches { name: name(at(b)), year: year_of(at(b)).unwrap(), to: vec![(-600.0, 3000), (29.0, 900), (95.0, 400)], others: vec![(-2000.0, 60.0, 900)], eras: timeline().eras.iter().filter(|e| e.start < 100).map(|e| (e.title.clone(), shorter(&e.title), e.start as f64, (e.end as f64).min(130.0))).collect() };
            for (w, h) in [(660.0, 700.0), (1040.0, 700.0), (560.0, 560.0), (1600.0, 500.0)] {
                let marks = arches.lay(&Room { w, h, wide: &letters });
                assert!(untidy(&marks, w, h).is_empty(), "{b} {w}×{h}: {:#?}", untidy(&marks, w, h));
                assert_eq!(marks.iter().filter(|m| m.item.is_some() && matches!(m.shape, Shape::Line(_))).count(), 3);
            }
        }
    }
}
