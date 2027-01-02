//! On the Map: places named in verses that answer each other, joined on the
//! app's own map.

use super::links::{all, many, verses, Id, CREDIT};
use super::{Ask, Go, Item, Made, Opens, Picture, Scene, Sorry};
use crate::i18n::{t, with};
use crate::map::{Bow, Route};
use crate::placed::place_in;
use bible_core::places::{places, Place};
use bible_core::refs::parse_osis;
use bible_sword::Module;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// The most places joined to the one in the middle, and the most joined to
/// each other in grey: the rest are in the list.
const MOST: usize = 11;
const GREY: usize = 8;
const COLOUR: usize = 0;

/// For each two places, by their place in the list, the links (by theirs)
/// from a verse naming one to a verse naming the other.
type Pairs = HashMap<(u16, u16), Vec<u32>>;

/// By name: a place counts where the verse's words have it.
fn pairs_of(named: &HashMap<Id, Vec<u16>>) -> Pairs {
    let mut out = Pairs::new();
    for (i, l) in all().iter().enumerate() {
        let (Some(a), Some(b)) = (named.get(&l.from), named.get(&l.to)) else { continue };
        for p in a {
            for q in b.iter().filter(|q| *q != p) {
                out.entry((*p.min(q), *p.max(q))).or_default().push(i as u32);
            }
        }
    }
    out
}

fn named_by(text: impl Fn(Id) -> Option<String>, name: impl Fn(&Place) -> String) -> HashMap<Id, Vec<u16>> {
    let v = verses();
    let mut read: HashMap<Id, String> = HashMap::new();
    let mut out: HashMap<Id, Vec<u16>> = HashMap::new();
    for (i, p) in places().list.iter().enumerate() {
        let called = name(p);
        for id in p.refs.iter().filter_map(|r| v.id(&parse_osis(r)?)) {
            let words = read.entry(id).or_insert_with(|| text(id).unwrap_or_default());
            let of = out.entry(id).or_default();
            if place_in(words, &called) < words.len() && !of.contains(&(i as u16)) {
                of.push(i as u16);
            }
        }
    }
    out
}

/// One Bible's, once read.
fn pairs(m: &Module) -> Arc<Pairs> {
    static KEPT: Mutex<Option<(String, Arc<Pairs>)>> = Mutex::new(None);
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, p)) = kept.as_ref().filter(|(k, _)| *k == m.name) {
        return p.clone();
    }
    let text = |id| {
        let r = verses().at(id);
        m.verse_plain(&r.book, r.chapter, r.verse)
    };
    let p = Arc::new(pairs_of(&named_by(text, |p| if m.lang() == "es" { p.said().to_string() } else { p.name.clone() })));
    *kept = Some((m.name.clone(), p.clone()));
    p
}

/// The places joined to one, the most links first.
fn joined(p: &Pairs, me: u16) -> Vec<(u16, &Vec<u32>)> {
    let mut out: Vec<(u16, &Vec<u32>)> = p.iter().filter_map(|((a, b), l)| if *a == me { Some((*b, l)) } else if *b == me { Some((*a, l)) } else { None }).collect();
    out.sort_by_key(|(q, l)| (std::cmp::Reverse(l.len()), *q));
    out
}

/// What the map shows: the one in the middle, then each joined to it.
pub struct Drawn {
    me: u16,
    /// each one's place and links, as in the list
    to: Vec<(u16, usize)>,
    /// two of those, by their places here, and their links
    others: Vec<(usize, usize, usize)>,
}

fn wide(n: usize) -> f64 {
    (1.0 + n as f64 / 70.0).min(11.0)
}

impl Drawn {
    /// The pins, which of the list each is, and the bows between them.
    pub fn route(&self, picked: Option<usize>) -> (Vec<&'static Place>, Vec<Option<usize>>, Route) {
        let list = &places().list;
        let me = &list[self.me as usize];
        // (one whose spot isn't known apart from it has no bow to draw)
        let apart = |i: &usize| {
            let p = &list[self.to[*i].0 as usize];
            (p.lat - me.lat).abs() + (p.lon - me.lon).abs() > 0.03
        };
        let mut on: Vec<usize> = (0..self.to.len()).filter(apart).take(MOST).collect();
        on.extend(picked.filter(|p| !on.contains(p)));
        let mut pins = vec![me];
        let mut items = vec![None];
        let mut route = Route { picked: Some(0), plain: true, ..Default::default() };
        for (a, b, n) in &self.others {
            if let (Some(a), Some(b)) = (on.iter().position(|x| x == a), on.iter().position(|x| x == b)) {
                route.bows.push(Bow { from: a + 1, to: b + 1, width: wide(*n), colour: None, alpha: if picked.is_some() { 0.12 } else { 0.28 } });
            }
        }
        // (the strongest last, over the others)
        for (k, i) in on.iter().enumerate().rev() {
            let alpha = if picked.is_none_or(|p| p == *i) { 0.8 } else { 0.3 };
            route.bows.push(Bow { from: k + 1, to: 0, width: wide(self.to[*i].1), colour: Some(COLOUR), alpha });
        }
        for i in on {
            pins.push(&list[self.to[i].0 as usize]);
            items.push(Some(i));
        }
        (pins, items, route)
    }
}

fn find(typed: &str) -> Vec<usize> {
    let plain = |s: &str| bible_core::refs::plain(&s.to_lowercase());
    let q = plain(typed.trim());
    if q.is_empty() {
        return vec![];
    }
    let mut out: Vec<(bool, std::cmp::Reverse<usize>, usize)> = places().list.iter().enumerate().filter_map(|(i, p)| {
        let of = [plain(p.said()), plain(&p.name)];
        of.iter().any(|n| n.starts_with(&q)).then(|| (!of.contains(&q), std::cmp::Reverse(p.refs.len()), i))
    }).collect();
    out.sort_unstable();
    out.into_iter().map(|x| x.2).collect()
}

/// A place by its name and spot, which no other has.
fn subject(p: &Place) -> String {
    format!("{} {} {}", p.name, p.lat, p.lon)
}

pub fn make(a: &Ask) -> Made {
    let Some(m) = a.bible_with_names() else { return Err(Sorry::no_bible(&t("On the Map reads the places’ names in an English Bible, or one in your language."))) };
    let p = pairs(&m);
    let list = &places().list;
    let at = |s: &str| list.iter().position(|p| subject(p) == s);
    let Some(me) = at(&a.subject).or_else(|| find("Babylon").first().copied()) else { return Err(Sorry { title: t("No places found"), says: String::new(), get: None }) };
    let (me, here, v) = (me as u16, &list[me], verses());
    let to = joined(&p, me);
    let names = |q: u16| list[q as usize].said().to_string();
    let items: Vec<Item> = to
        .iter()
        .map(|(q, links)| {
            let mut of: Vec<u32> = links.to_vec();
            of.sort_by_key(|i| (std::cmp::Reverse(all()[*i as usize].votes), *i));
            let both = with("{one} and {other}", &[("one", here.said()), ("other", &names(*q))]);
            Item {
                name: names(*q),
                detail: with("{n} links", &[("n", &many(links.len()))]),
                title: both,
                says: if links.len() == 1 { t("1 cross-reference joins a verse naming one to a verse naming the other.") } else { with("{n} cross-references join a verse naming one to a verse naming the other.", &[("n", &many(links.len()))]) },
                opens: of.iter().take(40).map(|i| all()[*i as usize]).map(|l| Opens::Pair(v.at(l.from), v.at(l.to))).collect(),
                go: Some((with("Show {name}", &[("name", &names(*q))]), Go::Middle(subject(&list[*q as usize])))),
            }
        })
        .collect();
    let shown = to.len().min(MOST + 4);
    let mut others: Vec<(usize, usize, usize)> = (0..shown).flat_map(|i| (i + 1..shown).map(move |j| (i, j))).filter_map(|(i, j)| {
        let (x, y) = (to[i].0, to[j].0);
        Some((i, j, p.get(&(x.min(y), x.max(y)))?.len()))
    }).collect();
    others.sort_by_key(|o| (std::cmp::Reverse(o.2), o.0, o.1));
    others.truncate(GREY);
    let bar = items.first().map_or_else(|| with("No cross-reference joins a verse naming {name} to one naming another place.", &[("name", here.said())]), |i| format!("{}: {}", i.title, i.says));
    Ok(Scene {
        subject: subject(here),
        title: here.said().to_string(),
        says: if items.is_empty() { bar.clone() } else { with("The places named in verses that are joined to those naming {name}. The {n} joined most are on the map.", &[("name", here.said()), ("n", &MOST.min(items.len()).to_string())]) },
        list: t("The places, the most links first"),
        items,
        bar,
        credit: format!("{CREDIT} · STEPBible.org TIPNR (CC BY 4.0) · Natural Earth"),
        picture: Picture::Map(Drawn { me, to: to.iter().map(|(q, l)| (*q, l.len())).collect(), others }),
    })
}

pub fn suggest(_: &Ask, typed: &str) -> Vec<crate::suggest::Item> {
    find(typed).into_iter().take(crate::suggest::MAX).map(|i| &places().list[i]).map(|p| crate::suggest::Item { label: p.said().into(), detail: crate::characters::count(p.refs.len()), text: p.said().into(), word: false }).collect()
}

pub fn meant(_: &Ask, typed: &str) -> Option<String> {
    find(typed).first().map(|i| subject(&places().list[*i]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(n: &str) -> u16 {
        find(n)[0] as u16
    }

    #[test]
    fn a_link_joins_the_places_its_two_verses_name() {
        let id = |s: &str| verses().id(&parse_osis(s).unwrap()).unwrap();
        let l = all().iter().find(|l| l.votes > 5).unwrap();
        let (b, j, e) = (place("Babylon"), place("Jerusalem"), place("Egypt"));
        // both in the first, one in the second: each two are joined once
        let p = pairs_of(&HashMap::from([(l.from, vec![b, e]), (l.to, vec![j, b])]));
        let n = |x: u16, y: u16| p.get(&(x.min(y), x.max(y))).map_or(0, Vec::len);
        let times = all().iter().filter(|x| (x.from, x.to) == (l.from, l.to) || (x.to, x.from) == (l.from, l.to)).count();
        assert_eq!((n(b, j), n(e, j), n(b, e)), (times, times, times));
        assert!(p.values().all(|v| v.len() == times), "no place with itself");
        // and by name: a verse that only means it isn't one naming it
        let named = named_by(|i| Some(if i == id("2Kgs.25.1") { "Nebuchadnezzar king of Babylon came, he, and all his host" } else { "he came" }.into()), |p| p.name.clone());
        assert_eq!(named[&id("2Kgs.25.1")], [b], "the data has Jerusalem too");
    }

    #[test]
    fn the_map_has_the_strongest_and_whatever_is_picked() {
        let (b, others) = (place("Babylon"), ["Jerusalem", "Egypt", "Assyria", "Samaria", "Tyre", "Moab", "Damascus", "Hamath", "Jericho", "Bethel", "Nineveh", "Gaza", "Hebron"]);
        let d = Drawn { me: b, to: std::iter::once((b, 999)).chain(others.iter().enumerate().map(|(i, n)| (place(n), 100 - i))).collect(), others: vec![(1, 2, 50), (1, 13, 5)] };
        let (pins, items, route) = d.route(None);
        assert_eq!((pins.len(), items[0], items[1]), (MOST + 1, None, Some(1)), "not one at the same spot");
        assert_eq!(route.bows.iter().filter(|b| b.colour.is_none()).count(), 1, "both ends are on the map");
        let (pins, items, route) = d.route(Some(13));
        assert_eq!((pins.len(), *items.last().unwrap()), (MOST + 2, Some(13)));
        let strong: Vec<&Bow> = route.bows.iter().filter(|b| b.alpha > 0.5).collect();
        assert_eq!((strong.len(), strong[0].from), (1, MOST + 1));
    }
}
