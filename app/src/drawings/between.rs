//! The Way Between: from one passage to another by cross-references, in as few
//! steps as there are, each step a verse to read.

use super::links::{all, verses, Id, Link, CREDIT};
use super::{Ask, Go, Item, Made, Opens, Picture, Scene, Sorry};
use crate::ctx::Ctx;
use crate::i18n::{t, with};
use adw::prelude::*;
use bible_core::v11n::kjv;
use bible_core::Ref;
use std::cell::{Cell, RefCell};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;
use std::sync::OnceLock;

/// Links fewer people agree on than this aren't gone by.
const AGREED: i32 = 5;

/// Each verse's links, either way round, with their votes.
type Web = HashMap<Id, Vec<(Id, i32)>>;

fn web_of(links: &[Link]) -> Web {
    let mut w = Web::new();
    for l in links.iter().filter(|l| l.votes >= AGREED && l.from != l.to) {
        w.entry(l.from).or_default().push((l.to, l.votes));
        w.entry(l.to).or_default().push((l.from, l.votes));
    }
    w
}

fn web() -> &'static Web {
    static W: OnceLock<Web> = OnceLock::new();
    W.get_or_init(|| web_of(all()))
}

/// The fewest steps from a verse of one passage to a verse of the other;
/// among as few, by the links most agree on. `but`: links gone by already.
fn way(w: &Web, from: Range<Id>, to: Range<Id>, but: &HashSet<(Id, Id)>) -> Option<Vec<Id>> {
    const STEP: u64 = 1_000_000;
    let mut next: BinaryHeap<Reverse<(u64, Id, Id)>> = from.map(|v| Reverse((0, v, v))).collect();
    let mut came: HashMap<Id, Id> = HashMap::new();
    while let Some(Reverse((far, v, by))) = next.pop() {
        if came.contains_key(&v) {
            continue;
        }
        came.insert(v, by);
        if to.contains(&v) {
            let mut out = vec![v];
            let mut at = v;
            while came[&at] != at {
                at = came[&at];
                out.push(at);
            }
            out.reverse();
            return Some(out);
        }
        for (z, n) in w.get(&v).into_iter().flatten() {
            if !came.contains_key(z) && !but.contains(&(v.min(*z), v.max(*z))) {
                next.push(Reverse((far + STEP + STEP / (*n as u64 + 1), *z, v)));
            }
        }
    }
    None
}

/// The first way, and then others that share no link with those before; the
/// one asked for, or the first again once there are no more. Also which it is.
fn nth(w: &Web, from: Range<Id>, to: Range<Id>, n: usize) -> Option<(Vec<Id>, usize)> {
    let first = way(w, from.clone(), to.clone(), &HashSet::new())?;
    let (mut but, mut last) = (HashSet::new(), first.clone());
    for _ in 0..n {
        but.extend(last.windows(2).map(|p| (p[0].min(p[1]), p[0].max(p[1]))));
        match way(w, from.clone(), to.clone(), &but) {
            Some(next) => last = next,
            None => return Some((first, 0)),
        }
    }
    Some((last, n))
}

pub struct Drawn {
    from: (String, u16),
    to: (String, u16),
    /// each verse and its words
    steps: Vec<(Ref, String)>,
    says: String,
    nth: usize,
}

/// "Exod.12>Rev.5>1": from, to, and which of the ways.
fn read(s: &str) -> Option<((String, u16), (String, u16), usize)> {
    let mut p = s.split('>');
    let mut one = || {
        let r = bible_core::refs::parse_osis(p.next()?)?;
        (!verses().chapter(&r.book, r.chapter).is_empty()).then_some((r.book, r.chapter))
    };
    let (a, z) = (one()?, one()?);
    Some((a, z, p.next().and_then(|n| n.parse().ok()).unwrap_or(0)))
}

pub fn make(a: &Ask) -> Made {
    let Some(m) = a.bible.clone() else { return Err(Sorry::no_bible(&t("Download a Bible from Downloads first."))) };
    let (from, to, n) = read(&a.subject).unwrap_or((("Exod".into(), 12), ("Rev".into(), 5), 0));
    let v = verses();
    let name = |p: &(String, u16)| Ref::new(&p.0, p.1, 0).to_string();
    let found = (from != to).then(|| nth(web(), v.chapter(&from.0, from.1), v.chapter(&to.0, to.1), n)).flatten();
    let (steps, which) = found.unwrap_or_default();
    let refs: Vec<Ref> = steps.iter().map(|id| v.at(*id)).collect();
    let says = match steps.len() {
        _ if from == to => t("These are the same chapter. Choose another to go to."),
        0 => t("There’s no way between them by the links most people agree on."),
        1 | 2 => t("1 step: a cross-reference joins these two verses."),
        k => with("{n} steps. Each one is a cross-reference between the two verses beside it.", &[("n", &(k - 1).to_string())]),
    };
    let says = if n > 0 && which == 0 && !steps.is_empty() { format!("{} {says}", t("That’s every way there is without using a link twice. This is the first again.")) } else { says };
    let votes = |a: Id, b: Id| web().get(&a).and_then(|l| l.iter().filter(|(z, _)| *z == b).map(|x| x.1).max()).unwrap_or(0);
    let items = refs
        .iter()
        .enumerate()
        .map(|(i, r)| Item {
            name: format!("{}. {r}", i + 1),
            detail: if i == 0 { t("begins here") } else { with("{n} votes", &[("n", &votes(steps[i - 1], steps[i]).to_string())]) },
            title: r.to_string(),
            says: if i == 0 { with("The way begins here, in {chapter}.", &[("chapter", &name(&from))]) } else { with("A cross-reference joins it to {verse}. {n} votes from readers say so.", &[("verse", &refs[i - 1].to_string()), ("n", &votes(steps[i - 1], steps[i]).to_string())]) },
            opens: if i == 0 { vec![Opens::Verse(r.clone())] } else { vec![Opens::Verse(refs[i - 1].clone()), Opens::Verse(r.clone())] },
            go: Some((t("Read It in the Bible"), Go::Read(r.clone()))),
        })
        .collect::<Vec<_>>();
    let words = |r: &Ref| m.verse_plain(&r.book, r.chapter, r.verse).unwrap_or_default().trim().to_string();
    Ok(Scene {
        subject: format!("{}.{}>{}.{}>{which}", from.0, from.1, to.0, to.1),
        title: with("{from} to {to}", &[("from", &name(&from)), ("to", &name(&to))]),
        says: says.clone(),
        list: if items.is_empty() { t("Choose another passage above the drawing.") } else { t("The way, verse by verse") },
        items,
        bar: t("The shortest way, by the links most people agree on."),
        credit: CREDIT.into(),
        picture: Picture::Way(Drawn { steps: refs.iter().map(|r| (r.clone(), words(r))).collect(), from, to, says, nth: which }),
    })
}

/// The page of it: from where to where, and the verses between.
pub struct Way {
    ctx: Rc<Ctx>,
    pub root: gtk::ScrolledWindow,
    from: gtk::DropDown,
    to: gtk::DropDown,
    other: gtk::Button,
    says: gtk::Label,
    cards: adw::Bin,
    /// the cards' row, and the arrows in it
    row: RefCell<Option<(gtk::Box, Vec<gtk::Image>)>>,
    chapters: Vec<(String, u16)>,
    nth: Cell<usize>,
    /// the menus say what's drawn, and ask for nothing
    filling: Cell<bool>,
    ask: RefCell<Option<Box<dyn Fn(String)>>>,
}

impl Way {
    pub fn new(ctx: &Rc<Ctx>, ask: impl Fn(String) + 'static) -> Rc<Way> {
        let chapters: Vec<(String, u16)> = kjv().books.iter().flat_map(|b| (1..=b.chapters()).map(|c| (b.osis.clone(), c))).collect();
        let names: Vec<String> = chapters.iter().map(|(b, c)| Ref::new(b, *c, 0).to_string()).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let menu = |id: &str, tip: &str| {
            let d = gtk::DropDown::builder()
                .model(&gtk::StringList::new(&names))
                .expression(gtk::PropertyExpression::new(gtk::StringObject::static_type(), gtk::Expression::NONE, "string"))
                .enable_search(true)
                .search_match_mode(gtk::StringFilterMatchMode::Substring)
                .tooltip_text(t(tip))
                .build();
            d.set_widget_name(id);
            d.update_property(&[gtk::accessible::Property::Label(&t(tip))]);
            crate::ctx::escape_closes(&d);
            d
        };
        let (from, to) = (menu("way-from", "The passage to begin from"), menu("way-to", "The passage to go to"));
        let other = gtk::Button::builder().label(t("Find Another Way")).hexpand(true).halign(gtk::Align::End).build();
        other.set_widget_name("way-other");
        let head = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        head.append(&gtk::Label::new(Some(&t("From"))));
        head.append(&from);
        head.append(&gtk::Label::new(Some(&t("to"))));
        head.append(&to);
        head.append(&other);
        let says = gtk::Label::builder().xalign(0.0).wrap(true).css_classes(["dim-label"]).build();
        says.set_widget_name("way-says");
        let cards = adw::Bin::new();
        let all = gtk::Box::new(gtk::Orientation::Vertical, 18);
        crate::ctx::margins(&all, 24);
        all.append(&head);
        all.append(&says);
        all.append(&cards);
        let root = gtk::ScrolledWindow::builder().child(&all).hscrollbar_policy(gtk::PolicyType::Never).build();
        let w = Rc::new(Way { ctx: ctx.clone(), root, from, to, other, says, cards, row: RefCell::default(), chapters, nth: Cell::new(0), filling: Cell::new(false), ask: RefCell::new(Some(Box::new(ask))) });
        for d in [&w.from, &w.to] {
            let me = Rc::downgrade(&w);
            d.connect_selected_notify(move |_| {
                if let Some(w) = me.upgrade().filter(|w| !w.filling.get()) {
                    w.asks(0);
                }
            });
        }
        let me = Rc::downgrade(&w);
        w.other.connect_clicked(move |_| {
            if let Some(w) = me.upgrade() {
                w.asks(w.nth.get() + 1);
            }
        });
        // (once it's laid out: turning the row round in the middle of that
        // would ask for it again)
        let me = Rc::downgrade(&w);
        w.root.hadjustment().connect_page_size_notify(move |_| {
            let me = me.clone();
            gtk::glib::idle_add_local_once(move || {
                if let Some(w) = me.upgrade() {
                    w.arrange();
                }
            });
        });
        w
    }

    /// Side by side where there's room to read them, else one under another.
    fn arrange(&self) {
        if let Some((row, arrows)) = self.row.borrow().as_ref() {
            let beside = self.root.hadjustment().page_size() - 48.0 >= (arrows.len() + 1) as f64 * 190.0;
            row.set_orientation(if beside { gtk::Orientation::Horizontal } else { gtk::Orientation::Vertical });
            for a in arrows {
                a.set_icon_name(Some(if beside { "go-next-symbolic" } else { "go-down-symbolic" }));
            }
        }
    }

    fn asks(&self, n: usize) {
        let at = |d: &gtk::DropDown| self.chapters.get(d.selected() as usize).map(|(b, c)| format!("{b}.{c}"));
        if let (Some(a), Some(z), Some(f)) = (at(&self.from), at(&self.to), self.ask.borrow().as_ref()) {
            f(format!("{a}>{z}>{n}"));
        }
    }

    pub fn show(&self, d: &Drawn) {
        self.filling.set(true);
        for (menu, at) in [(&self.from, &d.from), (&self.to, &d.to)] {
            if let Some(i) = self.chapters.iter().position(|c| c == at) {
                menu.set_selected(i as u32);
            }
        }
        self.filling.set(false);
        self.nth.set(d.nth);
        self.other.set_sensitive(!d.steps.is_empty());
        self.says.set_text(&d.says);
        let n = d.steps.len();
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let mut arrows = vec![];
        for (i, (r, words)) in d.steps.iter().enumerate() {
            if i > 0 {
                let a = gtk::Image::from_icon_name("go-next-symbolic");
                a.add_css_class("dim-label");
                row.append(&a);
                arrows.push(a);
            }
            let inside = gtk::Box::new(gtk::Orientation::Vertical, 8);
            inside.append(&gtk::Label::builder().label(r.to_string()).xalign(0.0).wrap(true).css_classes(["heading"]).build());
            inside.append(&gtk::Label::builder().label(words).xalign(0.0).yalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).width_chars(12).css_classes(["serif"]).build());
            let b = gtk::Button::builder().child(&inside).hexpand(true).tooltip_text(with("Open {name}", &[("name", &r.to_string())])).css_classes(["drawing-card", "way-card"]).build();
            b.set_widget_name("way-step");
            if i == 0 || i + 1 == n {
                b.add_css_class("way-end");
            }
            let (c, r) = (self.ctx.clone(), r.clone());
            b.connect_clicked(move |b| crate::peek::at(&c, b, &r));
            row.append(&b);
        }
        row.set_valign(gtk::Align::Start);
        self.cards.set_child(Some(&row));
        *self.row.borrow_mut() = Some((row, arrows));
        self.arrange();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps(a: (&str, u16), z: (&str, u16), n: usize) -> Vec<String> {
        let v = verses();
        nth(web(), v.chapter(a.0, a.1), v.chapter(z.0, z.1), n).unwrap().0.iter().map(|i| v.at(*i).to_string()).collect()
    }

    /// The same as worked out apart from the app, in Python.
    #[test]
    fn the_way_is_the_shortest_by_what_most_agree_on() {
        assert_eq!(steps(("Gen", 22), ("John", 3), 0), ["Genesis 22:12", "John 3:16"]);
        assert_eq!(steps(("Exod", 12), ("Rev", 5), 0), ["Exodus 12:5", "1 Peter 1:19", "Revelation 13:8", "Revelation 5:12"]);
        assert_eq!(steps(("Ruth", 1), ("Rom", 8), 0), ["Ruth 1:18", "1 Corinthians 15:58", "1 Thessalonians 1:3", "Romans 8:25"]);
    }

    #[test]
    fn another_way_uses_no_link_again_and_ends_with_the_first() {
        let l = |from, to, votes| Link { from, to, votes };
        // 0 to 3: by 1, by 2, and one link only four agree on
        let w = web_of(&[l(0, 1, 9), l(1, 3, 9), l(0, 2, 6), l(3, 2, 6), l(0, 3, 4)]);
        let at = |n| nth(&w, 0..1, 3..4, n).unwrap();
        assert_eq!(at(0), (vec![0, 1, 3], 0), "the one more agree on");
        assert_eq!(at(1), (vec![0, 2, 3], 1));
        assert_eq!(at(2), (vec![0, 1, 3], 0), "no more: the first again");
        assert!(nth(&w, 0..1, 7..8, 0).is_none());
        assert_ne!(steps(("Exod", 12), ("Rev", 5), 0), steps(("Exod", 12), ("Rev", 5), 1));
    }

    #[test]
    fn what_s_asked_for_is_two_chapters_that_are_there() {
        assert_eq!(read("Exod.12>Rev.5>2"), Some((("Exod".into(), 12), ("Rev".into(), 5), 2)));
        assert_eq!(read("Exod.12>Rev.55"), None);
        assert_eq!(read(""), None);
    }
}
