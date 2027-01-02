//! Word River: how much there is of a few words in each book, by the Greek
//! and Hebrew behind them: the Old Testament's Hebrew, the New's Greek.

use super::links::{many, verses, Id};
use super::marks::{flow, At, Ink, Lay, Mark, Room, Side};
use super::{Ask, Get, Go, Item, Made, Opens, Picture, Scene, Sorry};
use crate::i18n::{t, with};
use bible_core::v11n::kjv;
use bible_sword::{Kind, Module};
use gtk::prelude::*;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

/// One of the words to show: its id, name and colour.
pub const WORDS: [(&str, &str, usize); 4] = [("love", "love", 1), ("law", "law", 0), ("faith", "faith", 2), ("grace", "mercy, grace", 4)];

/// A Greek or Hebrew word: which of those it is, what it's called here, its
/// Strong's number, and how it sounds.
struct Original {
    of: &'static str,
    name: &'static str,
    strong: &'static str,
    sounds: &'static str,
}

const fn word(of: &'static str, name: &'static str, strong: &'static str, sounds: &'static str) -> Original {
    Original { of, name, strong, sounds }
}

/// In the order they lie, top to bottom.
const HEBREW: [Original; 3] = [word("grace", "mercy", "H2617", "ḥesed"), word("law", "law", "H8451", "torah"), word("love", "love", "H157", "’ahab")];
const GREEK: [Original; 4] = [word("law", "law", "G3551", "nomos"), word("faith", "faith", "G4102", "pistis"), word("love", "love", "G26", "agapē"), word("grace", "grace", "G5485", "charis")];

/// The Strong's numbers in a verse as the module has it: "strong:H02617",
/// or "<WG26>".
fn numbers(raw: &str) -> Vec<(char, u32)> {
    let b = raw.as_bytes();
    let mut out = vec![];
    for (i, c) in raw.char_indices().filter(|(_, c)| ['G', 'H'].contains(c)) {
        let before = i.checked_sub(1).map(|i| b[i]);
        if before.is_some_and(|x| x.is_ascii_alphanumeric() && x != b'W') {
            continue;
        }
        let digits: String = raw[i + 1..].chars().take_while(char::is_ascii_digit).collect();
        if let Ok(n) = digits.parse() {
            out.push((c, n));
        }
    }
    out
}

/// Where each word is, once for each time it's there.
type Uses = HashMap<&'static str, Vec<Id>>;

fn uses_in(words: &'static [Original], all: std::ops::Range<Id>, raw: impl Fn(Id) -> Option<String>) -> Uses {
    let want: HashMap<(char, u32), &'static str> = words.iter().filter_map(|w| Some(((w.strong.chars().next()?, w.strong[1..].parse().ok()?), w.strong))).collect();
    let mut out = Uses::new();
    for id in all {
        for n in raw(id).map(|r| numbers(&r)).unwrap_or_default() {
            if let Some(s) = want.get(&n) {
                out.entry(s).or_default().push(id);
            }
        }
    }
    out
}

fn testament(old: bool) -> std::ops::Range<Id> {
    let nt = verses().chapter("Matt", 1).start;
    if old { 0..nt } else { nt..verses().all.len() as Id }
}

/// One Bible's uses of one testament's words, once read.
fn uses(m: &Module, old: bool) -> Arc<Uses> {
    static KEPT: Mutex<Vec<(String, bool, Arc<Uses>)>> = Mutex::new(vec![]);
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(k) = kept.iter().find(|k| k.0 == m.name && k.1 == old) {
        return k.2.clone();
    }
    let u = Arc::new(uses_in(if old { &HEBREW } else { &GREEK }, testament(old), |id| {
        let r = verses().at(id);
        m.raw_entry(&r.book, r.chapter, r.verse)
    }));
    kept.push((m.name.clone(), old, u.clone()));
    u
}

/// How many for each thousand verses, in each book, evened out with the
/// books beside it.
pub fn evened(counts: &[usize], verses: &[usize]) -> Vec<f64> {
    let raw: Vec<f64> = counts.iter().zip(verses).map(|(n, v)| 1000.0 * *n as f64 / (*v).max(1) as f64).collect();
    let last = raw.len().saturating_sub(1);
    (0..raw.len()).map(|i| (raw[i.saturating_sub(1)] + 2.0 * raw[i] + raw[(i + 1).min(last)]) / 4.0).collect()
}

struct Stream {
    name: String,
    colour: usize,
    /// how wide it is at each book
    wide: Vec<f64>,
    item: usize,
}

struct Half {
    title: String,
    books: Vec<String>,
    streams: Vec<Stream>,
}

pub struct River(Vec<Half>);

impl Lay for River {
    fn lay(&self, r: &Room) -> Vec<Mark> {
        let mut out = vec![];
        let each = r.h / self.0.len().max(1) as f64;
        for (k, h) in self.0.iter().enumerate() {
            let top = k as f64 * each;
            out.push(r.words((16.0, top + 24.0), &h.title, 14.0, true, Side::Start, Ink::Text));
            // (under it the books' names, leaning)
            let names = h.books.iter().map(|b| (r.wide)(b, 12.0, false, false)).fold(0.0, f64::max) * 0.87 + 22.0;
            let (y0, high) = (top + 42.0, (each - 42.0 - names - 8.0).max(40.0));
            let n = h.books.len();
            let left = 30.0;
            let x = |i: usize| left + (r.w - left - 18.0) * i as f64 / (n.max(2) - 1) as f64;
            let all: Vec<f64> = (0..n).map(|i| h.streams.iter().map(|s| s.wide[i]).sum()).collect();
            let k = high / all.iter().copied().fold(1e-9, f64::max);
            let mut edge: Vec<f64> = all.iter().map(|a| y0 + high / 2.0 - a * k / 2.0).collect();
            let smooth = |ys: &[f64]| -> Vec<At> { (1..n).flat_map(|i| flow((x(i - 1), ys[i - 1]), (x(i), ys[i]))).collect() };
            let mut names = vec![];
            for s in &h.streams {
                let next: Vec<f64> = edge.iter().zip(&s.wide).map(|(e, w)| e + w * k).collect();
                let mut around = smooth(&edge);
                around.extend(smooth(&next).into_iter().rev());
                out.push(Mark::band(around, Ink::Theme(s.colour)).of(s.item));
                out.push(Mark::line(smooth(&next), 1.5, Ink::Page));
                // its name where there's most room for all of it, above and
                // below; with none, its colour is in the panel
                let half = (r.wide)(&s.name, 15.0, true, false) / 2.0 + 3.0;
                let y = |ys: &[f64], at: f64| {
                    let b = ((at - left) / (x(1) - left)).clamp(0.0, (n - 1) as f64);
                    let (i, f) = ((b as usize).min(n - 2), b - (b as usize).min(n - 2) as f64);
                    ys[i] + (ys[i + 1] - ys[i]) * f * f * (3.0 - 2.0 * f)
                };
                let room = |i: usize| {
                    let over = (0..=8).map(|k| x(i) - half + half * k as f64 / 4.0);
                    let (a, z) = over.fold((f64::MIN, f64::MAX), |(a, z), at| (a.max(y(&edge, at)), z.min(y(&next, at))));
                    (z - a, (a + z) / 2.0)
                };
                let fits = |i: &usize| x(*i) - half > left && x(*i) + half < r.w - 18.0;
                if let Some((i, (_, mid))) = (0..n).filter(fits).map(|i| (i, room(i))).filter(|(_, r)| r.0 > 15.0).max_by(|a, b| a.1 .0.total_cmp(&b.1 .0)) {
                    names.push(r.words((x(i), mid), &s.name, 15.0, true, Side::Middle, Ink::On(s.colour)).of(s.item));
                }
                edge = next;
            }
            out.extend(names);
            for (i, b) in h.books.iter().enumerate() {
                out.push(r.leaning((x(i) + 4.0, y0 + high + 12.0), b, 12.0, Ink::Text).alpha(0.75));
            }
        }
        out
    }
}

/// The ids of the words asked for, in their own order; all of them for "".
fn shown(subject: &str) -> Vec<&'static str> {
    let some: Vec<&str> = WORDS.iter().map(|w| w.0).filter(|w| subject.split(' ').any(|s| s == *w)).collect();
    if some.is_empty() { WORDS.iter().map(|w| w.0).collect() } else { some }
}

pub fn make(a: &Ask) -> Made {
    let on = shown(&a.subject);
    // the Bible that's open, or another that has the numbers
    let mut bibles: Vec<Arc<Module>> = a.bible.iter().cloned().collect();
    bibles.extend(a.lib.of_kind(Kind::Bible).into_iter().filter(|m| a.bible.as_ref().is_none_or(|b| b.name != m.name)));
    bibles.retain(|m| m.is_readable() && crate::translations::has_strongs(m));
    let (v, books) = (verses(), &kjv().books);
    let (mut halves, mut items, mut from) = (vec![], vec![], vec![]);
    for old in [true, false] {
        let Some((m, used)) = bibles.iter().map(|m| (m, uses(m, old))).find(|(_, u)| !u.is_empty()) else { continue };
        let all = testament(old);
        let mine = v.book(all.start)..v.book(all.end - 1) + 1;
        let lengths: Vec<usize> = mine.clone().map(|b| v.in_book(b)).collect();
        let mut streams = vec![];
        for o in if old { &HEBREW[..] } else { &GREEK[..] }.iter().filter(|o| on.contains(&o.of)) {
            let at = used.get(o.strong).cloned().unwrap_or_default();
            let counts: Vec<usize> = mine.clone().map(|b| at.iter().filter(|id| v.book(**id) == b).count()).collect();
            let mut most: Vec<usize> = (0..counts.len()).filter(|i| counts[*i] > 0).collect();
            let rate = |i: usize| 1000.0 * counts[i] as f64 / lengths[i] as f64;
            most.sort_by(|a, b| rate(*b).total_cmp(&rate(*a)));
            let name = |i: usize| bible_core::Ref::new(&books[mine.start + i].osis, 1, 0).book_name();
            let first = |i: usize| at.iter().find(|id| v.book(**id) == mine.start + i).map(|id| v.at(*id));
            let part = t(if old { "Old Testament" } else { "New Testament" });
            streams.push(Stream { name: t(o.name), colour: WORDS.iter().find(|w| w.0 == o.of).map_or(0, |w| w.2), wide: evened(&counts, &lengths), item: items.len() });
            let most_in = most.first().map_or_else(String::new, |i| with("For its length, {book} has it most.", &[("book", &name(*i))]));
            items.push(Item {
                name: format!("{}, {}", t(o.name), t(if old { "Hebrew" } else { "Greek" })),
                detail: with("{n} times", &[("n", &many(at.len()))]),
                title: with("“{word}” in the {part}", &[("word", &t(o.name)), ("part", &part)]),
                says: format!("{} {most_in}", with(if old { "The Hebrew word {sounds}, {n} times." } else { "The Greek word {sounds}, {n} times." }, &[("sounds", o.sounds), ("n", &many(at.len()))])),
                opens: most.iter().filter_map(|i| Some(Opens::Said(with("{book}: {n}, for each thousand verses {rate}", &[("book", &name(*i)), ("n", &counts[*i].to_string()), ("rate", &format!("{:.0}", rate(*i)))]), first(*i)?))).collect(),
                go: Some((t("Study This Word"), Go::Study(o.strong.into()))),
            });
        }
        let name = m.description().split(" with ").next().unwrap_or_default().trim().to_string();
        if !from.contains(&name) {
            from.push(name);
        }
        halves.push(Half { title: t(if old { "Old Testament, in Hebrew" } else { "New Testament, in Greek" }), books: mine.map(|b| books[b].abbr.clone()).collect(), streams });
    }
    // (faith alone has no Hebrew here: that half would be empty)
    halves.retain(|h| !h.streams.is_empty());
    if halves.is_empty() {
        return Err(Sorry {
            title: t("Word River needs a Bible with Strong’s numbers"),
            says: t("They say which Greek or Hebrew word is behind each word. None of your Bibles has them. The King James Version in Downloads does."),
            get: Some(Get::Bible),
        });
    }
    let counted = with("Counted by the Strong’s numbers in the {bible}.", &[("bible", &from.join(", "))]);
    Ok(Scene {
        subject: on.join(" "),
        title: t("The words, book by book"),
        says: format!("{counted} {}", t("Press a word for the books that have it most.")),
        list: t("The words"),
        items,
        bar: t("For each thousand verses, evened out between books."),
        credit: counted,
        picture: Picture::Marks(Box::new(River(halves))),
    })
}

/// A switch for each word, with its colour: the last one on stays on.
pub fn chips(subject: &str, ask: impl Fn(String) + 'static) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let (on, ask) = (shown(subject), Rc::new(ask));
    let was = Rc::new(std::cell::RefCell::new(on.join(" ")));
    let all: Vec<gtk::CheckButton> = WORDS
        .iter()
        .map(|(id, name, colour)| {
            let c = gtk::CheckButton::builder().active(on.contains(id)).hexpand(true).build();
            let inside = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            inside.append(&crate::connections_art::swatch(*colour));
            inside.append(&gtk::Label::new(Some(&t(name))));
            c.set_child(Some(&inside));
            c.update_property(&[gtk::accessible::Property::Label(&t(name))]);
            c.set_widget_name(&format!("river-{id}"));
            b.append(&c);
            c
        })
        .collect();
    for c in &all {
        let (others, ask, was) = (all.iter().map(|c| c.downgrade()).collect::<Vec<_>>(), ask.clone(), was.clone());
        c.connect_toggled(move |c| {
            let on: Vec<&str> = WORDS.iter().zip(&others).filter(|(_, c)| c.upgrade().is_some_and(|c| c.is_active())).map(|(w, _)| w.0).collect();
            if on.is_empty() {
                c.set_active(true);
            } else if *was.borrow() != on.join(" ") {
                // (not for the last one, back on by itself)
                *was.borrow_mut() = on.join(" ");
                ask(on.join(" "));
            }
        });
    }
    b
}

#[cfg(test)]
mod tests {
    use super::super::marks::{letters, untidy, Shape};
    use super::*;

    #[test]
    fn strong_s_numbers_are_read_however_a_bible_writes_them() {
        assert_eq!(numbers(r#"<w lemma="strong:H02617 strong:H0853" morph="strongMorph:TH8804 robinson:N-GSF">mercy</w> of God G5"#), [('H', 2617), ('H', 853), ('G', 5)]);
        assert_eq!(numbers("love<WG26><WTG5656>"), [('G', 26)]);
        assert!(numbers("And God said, Glory").is_empty());
    }

    /// The counts worked out apart from the app, in Python.
    #[test]
    fn the_king_james_version_s_words_are_all_counted() {
        let lib = bible_sword::Library::scan();
        let Some(m) = lib.get("engKJV2006eb") else { return };
        let n = |u: &Uses, s: &str| u[s].len();
        let (h, g) = (uses(&m, true), uses(&m, false));
        assert_eq!((n(&h, "H2617"), n(&h, "H8451"), n(&h, "H157")), (248, 219, 208));
        assert_eq!((n(&g, "G3551"), n(&g, "G4102"), n(&g, "G26"), n(&g, "G5485")), (198, 247, 117, 156));
    }

    #[test]
    fn it_s_by_the_length_of_a_book_and_evened_out() {
        assert_eq!(evened(&[1, 1], &[1000, 500]), [1.25, 1.75]);
        assert_eq!(evened(&[0, 4, 0], &[1000; 3]), [1.0, 2.0, 1.0]);
    }

    #[test]
    fn the_streams_lie_against_one_another_in_sight() {
        let s = |colour, item, f: fn(usize) -> f64| Stream { name: "mercy".into(), colour, wide: (0..39).map(f).collect(), item };
        let half = || Half { title: "Old Testament, in Hebrew".into(), books: kjv().books[..39].iter().map(|b| b.abbr.clone()).collect(), streams: vec![s(0, 0, |i| (i % 7) as f64), s(1, 1, |i| (i % 5) as f64 + 1.0), s(2, 2, |_| 0.0)] };
        for (w, h) in [(660.0, 700.0), (1040.0, 700.0), (560.0, 560.0)] {
            let marks = River(vec![half(), half()]).lay(&Room { w, h, wide: &letters });
            assert!(untidy(&marks, w, h).is_empty(), "{w}×{h}: {:#?}", untidy(&marks, w, h));
            let bands: Vec<&Mark> = marks.iter().filter(|m| matches!(m.shape, Shape::Band(_))).collect();
            assert_eq!(bands.len(), 6);
            // where one ends the next begins
            let (Shape::Band(a), Shape::Band(b)) = (&bands[0].shape, &bands[1].shape) else { panic!() };
            assert!((a.last().unwrap().1 - b[0].1).abs() < 1e-6);
        }
    }

    #[test]
    fn one_word_or_all_of_them() {
        assert_eq!(shown(""), ["love", "law", "faith", "grace"]);
        assert_eq!(shown("grace law"), ["law", "grace"]);
    }
}
