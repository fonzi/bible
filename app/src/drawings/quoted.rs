//! What the Fathers Quoted: every chapter of the Bible, shaded by how often
//! the volumes you've downloaded cite it. Only those are counted.

use super::links::many;
use super::marks::{Ink, Lay, Mark, Room, Side};
use super::{Ask, Get, Go, Item, Made, Opens, Picture, Scene, Sorry};
use crate::fathers_data::{chapters_cited, installed, names_of, Mention, QURAN};
use crate::i18n::{t, with};
use bible_core::v11n::kjv;
use bible_core::Ref;
use std::collections::HashMap;

const COLOUR: usize = 0;
/// The books in each row, by the first of each.
const ROWS: [&str; 7] = ["Gen", "Josh", "1Chr", "Ps", "Jer", "Matt", "Rom"];
/// From seldom to often.
const SHADES: [f64; 5] = [0.15, 0.3, 0.5, 0.75, 1.0];

/// The fathers' volumes here.
pub fn volumes() -> Vec<&'static str> {
    installed().into_iter().filter(|id| *id != QURAN).collect()
}

/// Which shade: by how many times as often, for a few chapters are quoted
/// hundreds of times and most a few.
pub fn shade(n: usize, most: usize) -> usize {
    let part = (1.0 + n as f64).ln() / (1.0 + most.max(1) as f64).ln();
    ((part * SHADES.len() as f64).ceil() as usize).clamp(1, SHADES.len()) - 1
}

/// A chapter by its book's place, and how often each volume cites it, the one
/// that does most first.
type Cited = Vec<((usize, u16), Vec<(usize, Mention)>)>;

fn total(c: &[(usize, Mention)]) -> usize {
    c.iter().map(|x| x.0).sum()
}

/// The chapters cited, the most often first.
fn cited(each: Vec<HashMap<(String, u16), (usize, Mention)>>) -> Cited {
    let mut by: HashMap<(usize, u16), Vec<(usize, Mention)>> = HashMap::new();
    for ((book, chapter), found) in each.into_iter().flatten() {
        // (the Apocrypha too is quoted, and isn't in the drawing)
        let Some(b) = kjv().book_index(&book).filter(|b| (1..=kjv().books[*b].chapters()).contains(&chapter)) else { continue };
        by.entry((b, chapter)).or_default().push(found);
    }
    let mut out: Cited = by.into_iter().collect();
    for (_, c) in &mut out {
        c.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.id.cmp(b.1.id)));
    }
    out.sort_by(|a, b| total(&b.1).cmp(&total(&a.1)).then(a.0.cmp(&b.0)));
    out
}

pub struct Blocks {
    /// each chapter cited: its place in the list, and how often
    cited: HashMap<(usize, u16), (usize, usize)>,
    most: usize,
}

impl Lay for Blocks {
    fn lay(&self, r: &Room) -> Vec<Mark> {
        let books = &kjv().books;
        let at = |osis: &str| kjv().book_index(osis).unwrap_or(books.len());
        let mut out = vec![];
        let step = ((r.h - 24.0) / ROWS.len() as f64).min(104.0);
        let high = (step - 30.0).max(14.0);
        const GAP: f64 = 5.0;
        for (k, first) in ROWS.iter().enumerate() {
            let row = at(first)..ROWS.get(k + 1).map_or(books.len(), |n| at(n));
            let chapters: usize = books[row.clone()].iter().map(|b| b.chapters() as usize).sum();
            let wide = (r.w - 40.0 - GAP * (row.len() - 1) as f64) / chapters as f64;
            let (mut x, y) = (20.0, 12.0 + k as f64 * step);
            let mut said = 0.0;
            for b in row {
                let n = books[b].chapters();
                for c in 1..=n {
                    let m = Mark::block(x + (c - 1) as f64 * wide, y + 20.0, wide, high, Ink::Text).alpha(0.06);
                    out.push(match self.cited.get(&(b, c)) {
                        Some((i, k)) => Mark { ink: Ink::Theme(COLOUR), alpha: SHADES[shade(*k, self.most)], ..m }.of(*i),
                        None => m,
                    });
                }
                // (a name where it has room before the next one's)
                let name = &books[b].abbr;
                let w = (r.wide)(name, 12.0, true, false);
                if x >= said && x + w <= r.w - 4.0 && w <= n as f64 * wide + GAP {
                    out.push(r.words((x, y + 9.0), name, 12.0, true, Side::Start, Ink::Text));
                    said = x + w + 6.0;
                }
                x += n as f64 * wide + GAP;
            }
        }
        out
    }
}

fn times(n: usize) -> String {
    if n == 1 { t("once") } else { with("{n} times", &[("n", &many(n))]) }
}

pub fn make(a: &Ask) -> Made {
    let here = volumes();
    if here.is_empty() {
        return Err(Sorry {
            title: t("No church fathers here yet"),
            says: t("This counts what the early Christian writers quote, in the volumes you have. Download one, and it’s drawn from that."),
            get: Some(Get::Volume),
        });
    }
    let one = here.iter().find(|id| **id == a.subject);
    let of: Vec<&'static str> = one.map_or(here.clone(), |id| vec![id]);
    let found = cited(of.iter().map(|id| chapters_cited(id)).collect());
    let all: usize = found.iter().map(|c| total(&c.1)).sum();
    let who = one.map_or_else(|| t("Any father"), |id| names_of(id).0);
    let counted = match of.as_slice() {
        [id] => with("Counted in one volume: {name}.", &[("name", &names_of(id).0)]),
        more => with("Counted in the {n} volumes you’ve downloaded.", &[("n", &more.len().to_string())]),
    };
    let items: Vec<Item> = found
        .iter()
        .map(|((b, c), by)| {
            let chapter = Ref::new(&kjv().books[*b].osis, *c, 0);
            let n = total(by);
            Item {
                name: chapter.to_string(),
                detail: times(n),
                title: chapter.to_string(),
                says: if n == 1 { t("Quoted once. Press the name to open the page.") } else { with("Quoted {n} times. Press a name to open the first page that does.", &[("n", &many(n))]) },
                opens: by.iter().map(|(k, at)| Opens::Volume(format!("{}, {}", names_of(at.id).0, times(*k)), at.clone())).collect(),
                go: Some((t("Read the Chapter"), Go::Read(chapter))),
            }
        })
        .collect();
    let most = found.first().map_or(1, |c| total(&c.1));
    let blocks = Blocks { cited: found.iter().enumerate().map(|(i, (at, by))| (*at, (i, total(by)))).collect(), most };
    Ok(Scene {
        subject: one.map_or_else(String::new, |id| id.to_string()),
        title: who,
        says: format!("{counted} {}", with("{n} quotations, from {chapters} chapters.", &[("n", &many(all)), ("chapters", &many(found.len()))])),
        list: if items.is_empty() { t("No verse is marked as quoted in it.") } else { t("The chapters, the most quoted first") },
        items,
        bar: format!("{} {counted}", t("Each block is a chapter.")),
        credit: "Christian Classics Ethereal Library".into(),
        picture: Picture::Marks(Box::new(blocks)),
    })
}

fn find(typed: &str) -> Vec<&'static str> {
    let plain = |s: &str| bible_core::refs::plain(&s.to_lowercase());
    let q = plain(typed.trim());
    volumes().into_iter().filter(|id| !q.is_empty() && plain(&names_of(id).0).contains(&q)).collect()
}

pub fn suggest(_: &Ask, typed: &str) -> Vec<crate::suggest::Item> {
    find(typed).into_iter().take(crate::suggest::MAX).map(|id| crate::suggest::Item { label: names_of(id).0, detail: String::new(), text: names_of(id).0, word: false }).collect()
}

pub fn meant(_: &Ask, typed: &str) -> Option<String> {
    find(typed).first().map(|id| id.to_string())
}

#[cfg(test)]
mod tests {
    use super::super::marks::{letters, untidy, Shape};
    use super::*;

    #[test]
    fn what_each_volume_cites_is_counted_by_chapter() {
        let at = |id, part| Mention { id, part, para: 0, at: 0 };
        let one = HashMap::from([(("John".to_string(), 3), (4, at("anf01", 1))), (("Tob".to_string(), 1), (9, at("anf01", 2)))]);
        let two = HashMap::from([(("John".to_string(), 3), (6, at("anf02", 5))), (("Ps".to_string(), 1), (2, at("anf02", 6)))]);
        let c = cited(vec![one, two]);
        let b = |o| kjv().book_index(o).unwrap();
        assert_eq!(c.iter().map(|(k, v)| (*k, total(v))).collect::<Vec<_>>(), [((b("John"), 3), 10), ((b("Ps"), 1), 2)], "most first, and no Apocrypha");
        assert_eq!(c[0].1[0].1, at("anf02", 5), "the one that cites it most, first");
    }

    #[test]
    fn darker_is_never_less_often() {
        for most in [1, 2, 7, 400] {
            let s: Vec<usize> = (1..=most).map(|n| shade(n, most)).collect();
            assert!(s.windows(2).all(|w| w[0] <= w[1]) && *s.last().unwrap() == 4, "{most}: {s:?}");
        }
        assert_eq!(shade(1, 400), 0);
    }

    /// Nothing is shaded that isn't counted: the picture agreed on had an
    /// example's shading.
    #[test]
    fn every_chapter_has_a_block_and_only_those_cited_have_colour() {
        let b = kjv().book_index("John").unwrap();
        let blocks = Blocks { cited: HashMap::from([((b, 3), (0, 12)), ((b, 4), (1, 1))]), most: 12 };
        for (w, h) in [(660.0, 700.0), (1040.0, 700.0), (560.0, 420.0)] {
            let marks = blocks.lay(&Room { w, h, wide: &letters });
            assert!(untidy(&marks, w, h).is_empty(), "{w}×{h}: {:#?}", untidy(&marks, w, h));
            let all: Vec<&Mark> = marks.iter().filter(|m| matches!(m.shape, Shape::Block(..))).collect();
            assert_eq!(all.len(), 1189);
            let lit: Vec<&&Mark> = all.iter().filter(|m| m.ink != Ink::Text).collect();
            assert_eq!(lit.iter().map(|m| (m.item, m.alpha)).collect::<Vec<_>>(), [(Some(0), 1.0), (Some(1), 0.3)]);
        }
    }
}
