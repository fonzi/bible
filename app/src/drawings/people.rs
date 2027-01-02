//! Who's with Whom: someone in the middle, and the people named in the same
//! verses round them.

use super::links::{verses, Id};
use super::marks::{bend, Ink, Lay, Mark, Room, Side};
use super::{Ask, Go, Item, Made, Opens, Picture, Scene, Sorry};
use crate::characters::{called_in, count, told_apart, who};
use crate::i18n::{t, with};
use bible_core::people::{people, Kind, Person};
use bible_core::refs::parse_osis;
use bible_sword::Module;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

/// The most people round someone: more, and their names lie on one another.
/// The rest are in the list beside it.
const ROUND: usize = 12;
const COLOUR: usize = 3;
const PETER: &str = "Peter@Mat.4.18";

/// Each person, and the verses that have their name in this Bible's words.
pub type Named = HashMap<usize, Vec<Id>>;

fn counts(p: &Person) -> bool {
    !p.people && !p.unnamed() && matches!(p.kind, Kind::Person | Kind::Angel | Kind::Demon)
}

/// By name: the data has Judah on every verse about the Jews or Judaea.
pub fn named_by(text: impl Fn(Id) -> Option<String>) -> Named {
    let v = verses();
    let mut read: HashMap<Id, String> = HashMap::new();
    let mut out = Named::new();
    for (i, p) in people().list.iter().enumerate().filter(|(_, p)| counts(p)) {
        let mut mine: Vec<Id> = p.refs.iter().filter_map(|r| v.id(&parse_osis(r)?)).filter(|id| called_in(p, read.entry(*id).or_insert_with(|| text(*id).unwrap_or_default()))).collect();
        mine.sort_unstable();
        mine.dedup();
        if !mine.is_empty() {
            out.insert(i, mine);
        }
    }
    out
}

/// One Bible's, once read.
fn named(m: &Module) -> Arc<Named> {
    static KEPT: Mutex<Option<(String, Arc<Named>)>> = Mutex::new(None);
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, n)) = kept.as_ref().filter(|(k, _)| *k == m.name) {
        return n.clone();
    }
    let n = Arc::new(named_by(|id| {
        let r = verses().at(id);
        m.verse_plain(&r.book, r.chapter, r.verse)
    }));
    *kept = Some((m.name.clone(), n.clone()));
    n
}

fn both(a: &[Id], b: &[Id]) -> Vec<Id> {
    let of: HashSet<&Id> = b.iter().collect();
    a.iter().filter(|x| of.contains(x)).copied().collect()
}

/// Everyone named with someone, those named with them most first, with the
/// verses.
pub fn with_them(all: &Named, me: usize) -> Vec<(usize, Vec<Id>)> {
    let Some(mine) = all.get(&me) else { return vec![] };
    let mut out: Vec<(usize, Vec<Id>)> = all.iter().filter(|(i, _)| **i != me).map(|(i, v)| (*i, both(mine, v))).filter(|(_, v)| !v.is_empty()).collect();
    out.sort_by_key(|(i, v)| (std::cmp::Reverse(v.len()), *i));
    out
}

pub struct Round {
    middle: String,
    /// each one's name, what tells them apart, and the verses they share
    people: Vec<(String, String, usize)>,
    /// and with each other: two of them, and in how many verses
    others: Vec<(usize, usize, usize)>,
}

impl Lay for Round {
    fn lay(&self, r: &Room) -> Vec<Mark> {
        let (cx, cy) = (r.w / 2.0, r.h / 2.0);
        let n = self.people.len().max(1);
        let size = |k: usize| (9.0 + (k as f64).sqrt() * 2.2).min(30.0);
        // names and their discs stay in sight on every side
        let (rx, ry) = ((cx - 92.0).clamp(60.0, 330.0), (cy - 66.0).clamp(60.0, 290.0));
        let spot = |i: usize| {
            let a = -std::f64::consts::FRAC_PI_2 + i as f64 * std::f64::consts::TAU / n as f64;
            (cx + rx * a.cos(), cy + ry * a.sin())
        };
        let mut out = vec![];
        for (a, b, k) in &self.others {
            let (p, q) = (spot(*a), spot(*b));
            let by = ((p.0 + q.0) / 2.0 * 0.72 + cx * 0.28, (p.1 + q.1) / 2.0 * 0.72 + cy * 0.28);
            out.push(Mark::line(bend(p, by, q), (0.8 + (*k as f64).sqrt() * 0.6).min(7.0), Ink::Text).alpha(0.22));
        }
        for (i, (_, _, k)) in self.people.iter().enumerate() {
            out.push(Mark::line(vec![(cx, cy), spot(i)], (1.5 + *k as f64 * 0.32).min(18.0), Ink::Theme(COLOUR)).alpha(0.8).of(i));
        }
        for (i, (name, apart, k)) in self.people.iter().enumerate() {
            let (at, d) = (spot(i), size(*k));
            out.push(Mark::disc(at, d, Ink::Theme(COLOUR)).edge(2.5).of(i));
            out.push(r.words(at, &k.to_string(), 12.5, true, Side::Middle, Ink::Text).of(i));
            // above it on the upper half, below on the lower
            let lines: Vec<(&str, f64, bool)> = std::iter::once((name.as_str(), 14.0, true)).chain((!apart.is_empty()).then_some((apart.as_str(), 12.0, false))).collect();
            let up = at.1 < cy - 10.0;
            for (k, (words, px, bold)) in lines.iter().enumerate() {
                let y = if up { at.1 - d - 12.0 - (lines.len() - 1 - k) as f64 * 16.0 } else { at.1 + d + 12.0 + k as f64 * 16.0 };
                let half = (r.wide)(words, *px, *bold, false) / 2.0 + 4.0;
                out.push(r.words((at.0.clamp(half, (r.w - half).max(half)), y), words, *px, *bold, Side::Middle, Ink::Text).of(i));
            }
        }
        let wide = (r.wide)(&self.middle, 17.0, true, false);
        let big = (wide / 2.0 + 10.0).clamp(38.0, 62.0);
        out.push(Mark::disc((cx, cy), big, Ink::Theme(COLOUR)));
        out.push(r.words((cx, cy), &self.middle, 17.0 * ((big * 2.0 - 12.0) / wide).min(1.0), true, Side::Middle, Ink::On(COLOUR)));
        out
    }
}

/// "John", and "(son of Zebedee)" where more than one in the drawing is.
fn in_two(p: &Person, shared: bool) -> (String, String) {
    let whole = told_apart(p);
    match whole.split_once(" (").filter(|_| shared) {
        Some((n, rest)) => (n.into(), format!("({rest}")),
        None => (p.name.clone(), String::new()),
    }
}

pub fn make(a: &Ask) -> Made {
    let Some(m) = a.bible_with_names() else { return Err(Sorry::no_bible(&t("Who’s with Whom reads the names in an English Bible, or one in your language."))) };
    let all = named(&m);
    let list = &people().list;
    let Some(me) = people().find(&a.subject).filter(|i| all.contains_key(i)).or_else(|| people().find(PETER).filter(|i| all.contains_key(i))) else {
        return Err(Sorry { title: t("No names found"), says: with("The names couldn’t be found in the words of the {bible}.", &[("bible", &m.description())]), get: None });
    };
    let found = with_them(&all, me);
    let (v, own) = (verses(), &list[me]);
    let round = &found[..found.len().min(ROUND)];
    let mut named: HashMap<&str, usize> = HashMap::from([(own.name.as_str(), 1)]);
    for (i, _) in round {
        *named.entry(list[*i].name.as_str()).or_default() += 1;
    }
    let mut others = vec![];
    for (a, (i, _)) in round.iter().enumerate() {
        for (b, (j, _)) in round.iter().enumerate().skip(a + 1) {
            let n = both(&all[i], &all[j]).len();
            if n > 0 {
                others.push((a, b, n));
            }
        }
    }
    let called = |i: usize| told_apart(&list[i]);
    let picture = Round {
        middle: own.name.clone(),
        people: round
            .iter()
            .map(|(i, v)| {
                let (n, apart) = in_two(&list[*i], named[list[*i].name.as_str()] > 1);
                (n, apart, v.len())
            })
            .collect(),
        others,
    };
    let items = found
        .iter()
        .map(|(i, at)| Item {
            name: called(*i),
            detail: count(at.len()),
            title: with("{one} and {other}", &[("one", &own.name), ("other", &called(*i))]),
            says: if at.len() == 1 { t("Named together in one verse.") } else { with("Named together in {n} verses. A thicker line is more verses.", &[("n", &at.len().to_string())]) },
            opens: at.iter().map(|id| Opens::Verse(v.at(*id))).collect(),
            go: Some((with("Put {name} in the Middle", &[("name", &list[*i].name)]), Go::Middle(list[*i].id.clone()))),
        })
        .collect::<Vec<_>>();
    let n = all[&me].len();
    let in_how_many = if n == 1 { with("{name} is named in one verse.", &[("name", &called(me))]) } else { with("{name} is named in {n} verses.", &[("name", &called(me)), ("n", &n.to_string())]) };
    let more = if found.len() > ROUND { format!(" {}", with("The {n} named with them most are in the drawing, and all of them are here.", &[("n", &ROUND.to_string())])) } else { String::new() };
    Ok(Scene {
        subject: own.id.clone(),
        title: called(me),
        says: format!("{in_how_many}{more}"),
        list: if items.is_empty() { t("No one else is named in the same verses.") } else { t("In the same verses") },
        items,
        bar: in_how_many,
        credit: "STEPBible.org TIPNR (CC BY 4.0)".into(),
        picture: Picture::Marks(Box::new(picture)),
    })
}

pub fn suggest(_: &Ask, typed: &str) -> Vec<crate::suggest::Item> {
    let list = &people().list;
    people().search(typed).into_iter().filter(|i| counts(&list[*i])).take(crate::suggest::MAX).map(|i| crate::suggest::Item { label: told_apart(&list[i]), detail: who(&list[i]), text: told_apart(&list[i]), word: true }).collect()
}

/// Who is meant: the one told apart so, or the best known by that name.
pub fn meant(_: &Ask, typed: &str) -> Option<String> {
    let list = &people().list;
    let typed = typed.trim();
    let exact = typed.contains('(').then(|| list.iter().find(|p| counts(p) && told_apart(p) == typed)).flatten();
    exact.or_else(|| people().search(typed).into_iter().map(|i| &list[i]).find(|p| counts(p))).map(|p| p.id.clone())
}

#[cfg(test)]
mod tests {
    use super::super::marks::{letters, untidy};
    use super::*;

    /// The data has Judah on Acts 12:3, which says "the Jews".
    #[test]
    fn only_those_whose_name_is_in_the_verse_are_with_someone() {
        let id = |s: &str| verses().id(&parse_osis(s).unwrap()).unwrap();
        let words: HashMap<Id, &str> = [("Acts.12.3", "And because he saw it pleased the Jews, he proceeded further to take Peter also."), ("Matt.17.1", "And after six days Jesus taketh Peter, James, and John his brother"), ("Mark.1.29", "they entered into the house of Simon and Andrew, with James and John.")].map(|(r, w)| (id(r), w)).into();
        let all = named_by(|i| words.get(&i).map(|w| w.to_string()));
        let peter = people().find(PETER).unwrap();
        assert_eq!(all[&peter].len(), 3, "Simon is another name of his");
        let with = with_them(&all, peter);
        let names: Vec<(&str, usize)> = with.iter().map(|(i, v)| (people().list[*i].name.as_str(), v.len())).collect();
        assert!(names.contains(&("John", 2)) && names.contains(&("James", 2)) && names.contains(&("Andrew", 1)) && names.contains(&("Jesus", 1)), "{names:?}");
        assert!(!names.iter().any(|n| n.0 == "Judah"), "{names:?}");
        assert!(names.windows(2).all(|w| w[0].1 >= w[1].1), "most first: {names:?}");
    }

    #[test]
    fn a_full_round_fits_with_no_name_on_another() {
        let one = |n: &str, a: &str, k| (n.to_string(), a.to_string(), k);
        let people = vec![
            one("Jesus", "", 41), one("John", "(son of Zebedee)", 21), one("James", "(son of Zebedee)", 12), one("Andrew", "", 10), one("John", "(father of Andrew)", 5), one("Zebedee", "", 4),
            one("Philip", "", 3), one("Moses", "", 3), one("Elijah", "", 3), one("Nebuchadnezzar", "", 90), one("Thomas", "", 2), one("Bartholomew", "", 2),
        ];
        let round = Round { middle: "Nebuchadnezzar".into(), people, others: vec![(0, 1, 20), (3, 7, 1)] };
        for (w, h) in [(700.0, 690.0), (1040.0, 700.0), (560.0, 560.0)] {
            let marks = round.lay(&Room { w, h, wide: &letters });
            assert!(untidy(&marks, w, h).is_empty(), "{w}×{h}: {:#?}", untidy(&marks, w, h));
            // the thicker line is more verses
            let wide = |i| marks.iter().find(|m| m.item == Some(i) && matches!(m.shape, super::super::marks::Shape::Line(_))).unwrap().width;
            assert!(wide(0) > wide(1) && wide(1) > wide(10));
        }
    }
}
