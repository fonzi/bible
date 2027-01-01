//! Three more ways to see the cross-references. None draws all 340,000
//! links at once, so each stays readable.
//!
//! Ripples: one verse in the centre; the first ring holds every verse it
//! cross-references, the second what those reference, and so on outward.
//! A verse's angle is its place in the chosen book order (Bible order
//! unless another is picked), so the same books sit at the same angle on
//! every ring.
//!
//! Sankey: Old Testament books on the left, New Testament books on the
//! right, joined by bands as wide as the cross-references between them.
//!
//! Hive plot: four axes from the centre (Law and history, Poetry and
//! prophets, Gospels and Acts, Letters and Revelation), each book a point
//! along its group's axis, with curves for the links between groups.

use crate::colours::group as group_colour;
use crate::crossrefs_data::{group_of, VLink};
use gtk::prelude::*;
use gtk::{cairo, glib, pango};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Ripples,
    Sankey,
    Hive,
}

/// How far down the Rivers start.
const TOP: f64 = 16.0;

/// How many rings Ripples draws: by the third step most of the Bible is in.
pub const RINGS: usize = 3;

/// A verse: (chapter index, verse).
pub type Verse = (u16, u16);

/// Ripples: each ring's verses with the verse one step in that reached them,
/// in Bible order. Ring 0 is the centre alone.
pub fn ripple_rings(adj: &HashMap<Verse, Vec<Verse>>, centre: Verse, depth: usize) -> Vec<Vec<(Verse, Verse)>> {
    let mut seen: std::collections::HashSet<Verse> = [centre].into_iter().collect();
    let mut rings = vec![vec![(centre, centre)]];
    for _ in 0..depth {
        let mut next: Vec<(Verse, Verse)> = vec![];
        for (v, _) in rings.last().unwrap() {
            for n in adj.get(v).map(|n| n.as_slice()).unwrap_or(&[]) {
                if seen.insert(*n) {
                    next.push((*n, *v));
                }
            }
        }
        if next.is_empty() {
            break;
        }
        next.sort();
        rings.push(next);
    }
    rings
}

/// Every verse's neighbours, in both directions, each once.
pub fn adjacency(vlinks: &[VLink]) -> HashMap<Verse, Vec<Verse>> {
    let mut adj: HashMap<Verse, Vec<Verse>> = HashMap::new();
    for l in vlinks {
        let (a, b) = ((l[0], l[1]), (l[2], l[3]));
        if a == b {
            continue;
        }
        adj.entry(a).or_default().push(b);
        adj.entry(b).or_default().push(a);
    }
    for n in adj.values_mut() {
        n.sort_unstable();
        n.dedup();
    }
    adj
}

/// The books in the order the chapters give, each with its first chapter.
pub fn books(chs: &[(String, u16, u16)]) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = vec![];
    for (i, (b, _, _)) in chs.iter().enumerate() {
        if out.last().is_none_or(|(l, _)| l != b) {
            out.push((b.clone(), i));
        }
    }
    out
}

/// Each chapter's book, as an index into `books`.
fn book_of_chapter(chs: &[(String, u16, u16)]) -> Vec<usize> {
    let mut out = Vec::with_capacity(chs.len());
    let mut k = 0usize;
    for (i, (b, _, _)) in chs.iter().enumerate() {
        if i > 0 && chs[i - 1].0 != *b {
            k += 1;
        }
        out.push(k);
    }
    out
}

/// The cross-references between each pair of books, both directions added
/// together, as (book a, book b, count) with a < b.
pub fn book_pairs(chs: &[(String, u16, u16)], links: &[(u16, u16, u16)]) -> Vec<(usize, usize, u32)> {
    let bk = book_of_chapter(chs);
    let mut m: HashMap<(usize, usize), u32> = HashMap::new();
    for &(a, b, k) in links {
        let (Some(&x), Some(&y)) = (bk.get(a as usize), bk.get(b as usize)) else { continue };
        if x == y {
            continue;
        }
        *m.entry((x.min(y), x.max(y))).or_default() += k as u32;
    }
    let mut v: Vec<_> = m.into_iter().map(|((a, b), c)| (a, b, c)).collect();
    v.sort();
    v
}

/// Sankey: the bands from each Old Testament book to each New Testament book.
/// `nt` is the index of the first New Testament book.
/// Where a ring's name goes: just outside it, down to the right, or round
/// from there to the first place clear of the verses' names.
fn ring_name(named: &[(f64, f64, f64, f64)], (cx, cy): (f64, f64), r: f64, tw: f64, th: f64) -> (f64, f64) {
    let at = |deg: f64| {
        let (c, s) = (deg.to_radians().cos(), deg.to_radians().sin());
        let x = cx + r * c + if c < 0.0 { -4.0 - tw } else { 4.0 };
        (x, cy + r * s + if s < 0.0 { -2.0 - th } else { 2.0 })
    };
    let clear = |&(x, y): &(f64, f64)| named.iter().all(|(nx, ny, nw, nh)| x + tw < *nx - 3.0 || *nx + nw + 3.0 < x || y + th < *ny || ny + nh < y);
    (0..24).map(|i| at(45.0 + i as f64 * 15.0)).find(clear).unwrap_or_else(|| at(45.0))
}

pub fn sankey(pairs: &[(usize, usize, u32)], nt: usize) -> Vec<(usize, usize, u32)> {
    pairs.iter().filter(|(a, b, _)| *a < nt && *b >= nt).copied().collect()
}

/// Hive plot: the four axes, each a part of the Bible.
pub const AXES: [(&str, &[&str]); 4] = [
    ("Law and history", &["Law", "History"]),
    ("Poetry and prophets", &["Poetry", "Prophets"]),
    ("Gospels and Acts", &["Gospels", "Acts"]),
    ("Letters and Revelation", &["Letters", "Revelation"]),
];

/// Which hive axis a book sits on.
pub fn axis_of(osis: &str) -> usize {
    let g = group_of(osis);
    AXES.iter().position(|(_, gs)| gs.contains(&g)).unwrap_or(3)
}

/// A clickable thing in the drawing.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Target {
    Verse(Verse),
    Book(usize),
}

/// A theme on the drawing: its colour, the links between its verses, and them.
pub struct Themed {
    pub colour: (f64, f64, f64),
    pub links: Vec<VLink>,
    pub verses: std::collections::HashSet<Verse>,
}

impl Themed {
    /// How many of its links join each two books, and its verses in each.
    fn by_book(&self, chs: &[(String, u16, u16)]) -> (HashMap<(usize, usize), u32>, HashMap<usize, u32>) {
        let bk = book_of_chapter(chs);
        let (mut pairs, mut each) = (HashMap::new(), HashMap::new());
        for l in &self.links {
            if let (Some(&x), Some(&y)) = (bk.get(l[0] as usize), bk.get(l[2] as usize)) {
                if x != y {
                    *pairs.entry((x.min(y), x.max(y))).or_default() += 1;
                }
            }
        }
        for v in &self.verses {
            if let Some(&b) = bk.get(v.0 as usize) {
                *each.entry(b).or_default() += 1;
            }
        }
        (pairs, each)
    }
}

pub struct Flows {
    /// the drawing with its search box over it
    pub root: gtk::Overlay,
    pub area: gtk::DrawingArea,
    /// Ripples: go to a verse; the Sankey and hive plot: find a book
    pub find: gtk::SearchEntry,
    /// Ripples: draw the outer ring's lines too (off: they're fog)
    pub every_line: gtk::Switch,
    pub every_box: gtk::Box,
    /// each chapter's span (start, end) in the chosen book order, 0..1;
    /// empty for Bible order
    order: RefCell<Vec<(f64, f64)>>,
    kind: Cell<Kind>,
    /// what's shown over the rest, which goes faint
    themes: RefCell<Vec<Themed>>,
    chs: RefCell<Vec<(String, u16, u16)>>,
    links: RefCell<Arc<Vec<(u16, u16, u16)>>>,
    vlinks: RefCell<Arc<Vec<VLink>>>,
    adj: RefCell<Option<Rc<HashMap<Verse, Vec<Verse>>>>>,
    pairs: RefCell<Option<Rc<Vec<(usize, usize, u32)>>>>,
    centre: Cell<Option<Verse>>,
    rings: RefCell<Vec<Vec<(Verse, Verse)>>>,
    /// each ring verse's angle and colour, worked out once per centre and
    /// order rather than on every frame
    looks: RefCell<Option<Rc<HashMap<Verse, (f64, (f64, f64, f64))>>>>,
    /// the book picked in the Sankey or the hive plot
    focus: Cell<Option<usize>>,
    zoom: Cell<f64>,
    hits: RefCell<Vec<(f64, f64, f64, Target)>>,
    on_pick: RefCell<Option<Box<dyn Fn(Verse)>>>,
    on_word: RefCell<Option<Box<dyn Fn(&str) -> bool>>>,
    on_open: RefCell<Option<Box<dyn Fn()>>>,
    on_change: RefCell<Option<Box<dyn Fn()>>>,
}

impl Flows {
    pub fn new() -> Rc<Flows> {
        let area = gtk::DrawingArea::new();
        area.set_hexpand(true);
        area.set_vexpand(true);
        let find = gtk::SearchEntry::builder()
            .placeholder_text(crate::i18n::t("Go to a verse, like Col 1:16").as_str())
            .width_chars(16)
            .build();
        let root = gtk::Overlay::new();
        root.set_child(Some(&area));
        let every_line = gtk::Switch::builder().valign(gtk::Align::Center).build();
        let every_label = gtk::Label::new(Some(crate::i18n::t("Show every line").as_str()));
        every_label.set_mnemonic_widget(Some(&every_line));
        let every_box = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        every_box.append(&every_label);
        every_box.append(&every_line);
        every_label.set_hexpand(true);
        every_label.set_xalign(0.0);
        every_box.set_tooltip_text(Some(crate::i18n::t("Draw the lines to the outer ring too: thousands of them, so the picture gets busy").as_str()));
        let f = Rc::new(Flows {
            root,
            area: area.clone(),
            find: find.clone(),
            every_line: every_line.clone(),
            every_box,
            order: RefCell::new(vec![]),
            kind: Cell::new(Kind::Ripples),
            themes: RefCell::default(),
            chs: RefCell::new(vec![]),
            links: RefCell::new(Arc::new(vec![])),
            vlinks: RefCell::new(Arc::new(vec![])),
            adj: RefCell::new(None),
            pairs: RefCell::new(None),
            centre: Cell::new(None),
            rings: RefCell::new(vec![]),
            looks: RefCell::new(None),
            focus: Cell::new(None),
            zoom: Cell::new(1.0),
            hits: RefCell::new(vec![]),
            on_pick: RefCell::new(None),
            on_open: RefCell::new(None),
            on_word: RefCell::new(None),
            on_change: RefCell::new(None),
        });
        let w = Rc::downgrade(&f);
        area.set_draw_func(move |_, cr, wd, ht| {
            if let Some(f) = w.upgrade() {
                f.draw(cr, wd as f64, ht as f64);
            }
        });
        let click = gtk::GestureClick::new();
        let w = Rc::downgrade(&f);
        click.connect_released(move |_, n, x, y| {
            if let Some(f) = w.upgrade() {
                f.click(x, y, n);
            }
        });
        area.add_controller(click);
        let scroll = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
        let w = Rc::downgrade(&f);
        scroll.connect_scroll(move |_, _, dy| {
            if let Some(f) = w.upgrade() {
                f.zoom_by(1.15f64.powf(-dy));
            }
            glib::Propagation::Stop
        });
        area.add_controller(scroll);
        let a = area.clone();
        every_line.connect_active_notify(move |_| a.queue_draw());
        let w = Rc::downgrade(&f);
        find.connect_activate(move |e| {
            if let Some(f) = w.upgrade() {
                f.go_to(&e.text());
            }
        });
        let w = Rc::downgrade(&f);
        find.connect_search_changed(move |e| {
            if let Some(f) = w.upgrade() {
                // typing again clears the "not found" mark
                e.remove_css_class("error");
                let _ = f;
            }
        });
        f
    }

    /// Ripples: centre the verse typed ("Col 1:16", "john 3:16"; a chapter
    /// alone starts at its first verse). The Sankey and hive plot: pick the
    /// book typed. False, and the box marked, if it isn't in this Bible.
    pub fn go_to(&self, text: &str) -> bool {
        let found = self.find_target(text);
        match found {
            Some(Target::Verse(v)) => self.pick(v),
            Some(Target::Book(b)) => {
                self.focus.set(Some(b));
                self.changed();
            }
            None => {}
        }
        // not a verse or a book: a word, shown as a theme is
        let word = found.is_none() && !text.trim().is_empty() && self.on_word.borrow().as_ref().is_some_and(|f| f(text));
        if found.is_some() || word {
            self.find.remove_css_class("error");
        } else {
            self.find.add_css_class("error");
        }
        found.is_some() || word
    }

    pub fn set_on_word(&self, f: impl Fn(&str) -> bool + 'static) {
        *self.on_word.borrow_mut() = Some(Box::new(f));
    }

    fn find_target(&self, text: &str) -> Option<Target> {
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        let chs = self.chs.borrow();
        let bks = books(&chs);
        if self.kind.get() != Kind::Ripples {
            // a book: by its code or name, or the book of a passage typed
            let t = text.to_lowercase();
            let by_name = bks.iter().position(|(b, _)| b.to_lowercase() == t || book_name(b).to_lowercase() == t);
            let by_ref = || bible_core::refs::parse(text).and_then(|r| bks.iter().position(|(b, _)| *b == r.book));
            return by_name.or_else(by_ref).map(Target::Book);
        }
        let r = bible_core::refs::parse(text)?;
        let c = chs.iter().position(|(b, ch, _)| *b == r.book && *ch == r.chapter.max(1))?;
        let verses = chs[c].2.max(1);
        Some(Target::Verse((c as u16, r.verse.clamp(1, verses))))
    }

    /// The chosen book order: each chapter's (start, end) between 0 and 1.
    /// Empty: Bible order.
    /// A new colour set: forget the colours worked out in the old one and
    /// draw again.
    pub fn recolour(&self) {
        *self.looks.borrow_mut() = None;
        self.area.queue_draw();
    }

    pub fn set_order(&self, spans: Vec<(f64, f64)>) {
        if *self.order.borrow() != spans {
            *self.order.borrow_mut() = spans;
            *self.looks.borrow_mut() = None;
            self.area.queue_draw();
        }
    }

    /// Where a chapter starts in the chosen order.
    fn chapter_at(&self, c: usize) -> f64 {
        let n = self.chs.borrow().len().max(1);
        self.order.borrow().get(c).map(|s| s.0).unwrap_or(c as f64 / n as f64)
    }

    /// The books, in the chosen order (by where each book's first chapter sits).
    fn books_in_order(&self, among: impl Iterator<Item = usize>) -> Vec<usize> {
        let bks = books(&self.chs.borrow());
        let mut v: Vec<usize> = among.collect();
        v.sort_by(|a, b| self.chapter_at(bks[*a].1).total_cmp(&self.chapter_at(bks[*b].1)).then(a.cmp(b)));
        v
    }

    pub fn set_kind(&self, k: Kind) {
        self.kind.set(k);
        let hint = match k {
            Kind::Ripples => "Go to a verse, like Col 1:16",
            Kind::Sankey | Kind::Hive => "Find a book",
        };
        self.find.set_placeholder_text(Some(crate::i18n::t(hint).as_str()));
        self.every_box.set_visible(k == Kind::Ripples);
        self.find.remove_css_class("error");
        self.zoom.set(1.0);
        self.area.queue_draw();
    }

    /// Shows these over the rest (none: the whole drawing again).
    pub fn set_themes(&self, t: Vec<Themed>) {
        *self.themes.borrow_mut() = t;
        self.area.queue_draw();
    }

    pub fn kind(&self) -> Kind {
        self.kind.get()
    }

    /// This Bible's chapters, chapter links and verse links.
    pub fn set_data(&self, chs: Vec<(String, u16, u16)>, links: Arc<Vec<(u16, u16, u16)>>, vlinks: Arc<Vec<VLink>>) {
        let same = *self.chs.borrow() == chs && Arc::ptr_eq(&self.vlinks.borrow(), &vlinks) && Arc::ptr_eq(&self.links.borrow(), &links);
        if same {
            return;
        }
        *self.chs.borrow_mut() = chs;
        *self.links.borrow_mut() = links;
        *self.vlinks.borrow_mut() = vlinks;
        *self.adj.borrow_mut() = None;
        *self.pairs.borrow_mut() = None;
        self.focus.set(None);
        self.recompute();
    }

    pub fn set_centre(&self, v: Option<Verse>) {
        if self.centre.get() != v {
            self.centre.set(v);
            self.recompute();
        }
    }

    pub fn centre(&self) -> Option<Verse> {
        self.centre.get()
    }

    pub fn set_on_pick(&self, f: impl Fn(Verse) + 'static) {
        *self.on_pick.borrow_mut() = Some(Box::new(f));
    }
    pub fn set_on_open(&self, f: impl Fn() + 'static) {
        *self.on_open.borrow_mut() = Some(Box::new(f));
    }
    pub fn set_on_change(&self, f: impl Fn() + 'static) {
        *self.on_change.borrow_mut() = Some(Box::new(f));
    }

    /// Centre the ripples on a verse, as a click on its dot does, and tell the page.
    pub fn pick(&self, v: Verse) {
        self.set_centre(Some(v));
        if let Some(f) = self.on_pick.borrow().as_ref() {
            f(v);
        }
        self.changed();
    }

    pub fn reset(&self) {
        self.zoom.set(1.0);
        self.focus.set(None);
        self.changed();
    }

    pub fn zoom_by(&self, f: f64) {
        self.zoom.set((self.zoom.get() * f).clamp(0.5, 6.0));
        self.area.queue_draw();
    }

    fn changed(&self) {
        self.area.queue_draw();
        if let Some(f) = self.on_change.borrow().as_ref() {
            f();
        }
    }

    fn adj(&self) -> Rc<HashMap<Verse, Vec<Verse>>> {
        if self.adj.borrow().is_none() {
            *self.adj.borrow_mut() = Some(Rc::new(adjacency(&self.vlinks.borrow())));
        }
        self.adj.borrow().clone().unwrap()
    }

    fn pairs(&self) -> Rc<Vec<(usize, usize, u32)>> {
        if self.pairs.borrow().is_none() {
            *self.pairs.borrow_mut() = Some(Rc::new(book_pairs(&self.chs.borrow(), &self.links.borrow())));
        }
        self.pairs.borrow().clone().unwrap()
    }

    fn recompute(&self) {
        let rings = match self.centre.get() {
            Some(c) if !self.vlinks.borrow().is_empty() => ripple_rings(&self.adj(), c, RINGS),
            _ => vec![],
        };
        *self.rings.borrow_mut() = rings;
        *self.looks.borrow_mut() = None;
        self.area.queue_draw();
    }

    /// How many verses each ring holds, the centre's ring first (always 1).
    pub fn ring_sizes(&self) -> Vec<usize> {
        self.rings.borrow().iter().map(|r| r.len()).collect()
    }

    /// A passage's name: "Colossians 1:16", or "Colossians 1" for verse 0.
    fn name(&self, v: Verse) -> String {
        let chs = self.chs.borrow();
        let Some((b, c, _)) = chs.get(v.0 as usize) else { return String::new() };
        let book = book_name(b);
        if v.1 == 0 { format!("{book} {c}") } else { format!("{book} {c}:{}", v.1) }
    }

    fn short(&self, v: Verse) -> String {
        let chs = self.chs.borrow();
        let Some((b, c, _)) = chs.get(v.0 as usize) else { return String::new() };
        format!("{b} {c}:{}", v.1)
    }

    /// What the view shows, for the line under it.
    pub fn summary(&self) -> String {
        match self.kind.get() {
            Kind::Ripples => match self.centre.get() {
                None => "Pick a verse in the Rainbow, Circle or Matrix, or read one, to see its ripples".into(),
                Some(c) => {
                    let sizes = self.ring_sizes();
                    let steps: Vec<String> = sizes
                        .iter()
                        .skip(1)
                        .enumerate()
                        .map(|(i, n)| match i {
                            0 => format!("{n} referenced directly"),
                            1 => format!("{n} at two steps"),
                            _ => format!("{n} at three"),
                        })
                        .collect();
                    if steps.is_empty() {
                        format!("{}: no cross-references", self.name(c))
                    } else {
                        format!("{} · {} · click a verse to centre it, double-click to read it", self.name(c), steps.join(", "))
                    }
                }
            },
            Kind::Sankey | Kind::Hive => {
                let bks = books(&self.chs.borrow());
                match self.focus.get() {
                    Some(b) => {
                        let pairs = self.pairs();
                        let mut with: Vec<(usize, u32)> = pairs
                            .iter()
                            .filter(|(x, y, _)| *x == b || *y == b)
                            .filter(|(x, y, _)| self.kind.get() == Kind::Hive || (self.is_ot(*x) != self.is_ot(*y)))
                            .filter(|(x, y, _)| self.kind.get() == Kind::Sankey || axis_of(&bks[*x].0) != axis_of(&bks[*y].0))
                            .map(|(x, y, c)| (if *x == b { *y } else { *x }, *c))
                            .collect();
                        with.sort_by_key(|w| std::cmp::Reverse(w.1));
                        let top: Vec<String> = with.iter().take(4).map(|(o, c)| format!("{} {c}", book_name(&bks[*o].0))).collect();
                        format!("{}: most linked with {} · click elsewhere to see all", book_name(&bks[b].0), top.join(", "))
                    }
                    None if self.kind.get() == Kind::Sankey => {
                        "Old Testament books on the left, New Testament on the right; a band's width is how many cross-references join them · click a book".into()
                    }
                    None => "Each axis is a part of the Bible, each point a book (earlier in the book order nearer the centre); curves join books in different parts · click a book".into(),
                }
            }
        }
    }

    fn nt_book(&self) -> usize {
        books(&self.chs.borrow()).iter().position(|(b, _)| b == "Matt").unwrap_or(usize::MAX)
    }

    fn is_ot(&self, book: usize) -> bool {
        book < self.nt_book()
    }

    fn click(&self, x: f64, y: f64, n: i32) {
        let hit = self
            .hits
            .borrow()
            .iter()
            .filter(|(hx, hy, r, _)| (hx - x).hypot(hy - y) <= *r)
            .min_by(|a, b| (a.0 - x).hypot(a.1 - y).total_cmp(&(b.0 - x).hypot(b.1 - y)))
            .map(|h| h.3);
        match hit {
            Some(Target::Verse(v)) => {
                if n >= 2 && self.centre.get() == Some(v) {
                    if let Some(f) = self.on_open.borrow().as_ref() {
                        f();
                    }
                    return;
                }
                self.pick(v);
            }
            Some(Target::Book(b)) => {
                self.focus.set(if self.focus.get() == Some(b) { None } else { Some(b) });
                self.changed();
            }
            None => {
                if self.focus.get().is_some() {
                    self.focus.set(None);
                    self.changed();
                }
            }
        }
    }

    /// Where a verse sits round the rings: its place in the Bible, 0..1.
    pub fn place(&self, v: Verse) -> f64 {
        let chs = self.chs.borrow();
        let n = chs.len().max(1) as f64;
        let verses = chs.get(v.0 as usize).map(|c| c.2.max(1)).unwrap_or(1) as f64;
        let into = (v.1.max(1) - 1) as f64 / verses;
        match self.order.borrow().get(v.0 as usize) {
            // in the chosen order: that far into the chapter's span
            Some(&(a, b)) => a + (b - a) * into,
            None => (v.0 as f64 + into) / n,
        }
    }

    pub fn draw(&self, cr: &cairo::Context, w: f64, h: f64) {
        self.hits.borrow_mut().clear();
        // the page's own text colour, so a theme of your own (a dark
        // background in light mode, say) gets readable text too
        let c = self.area.color();
        let fg: Fg = (c.red() as f64, c.green() as f64, c.blue() as f64);
        let pl = pangocairo::functions::create_layout(cr);
        match self.kind.get() {
            Kind::Ripples => self.draw_ripples(cr, &pl, w, h, fg),
            Kind::Sankey => self.draw_sankey(cr, &pl, w, h, fg),
            Kind::Hive => self.draw_hive(cr, &pl, w, h, fg),
        }
    }

    fn label(cr: &cairo::Context, pl: &pango::Layout, text: &str, size: f64, bold: bool) -> (f64, f64) {
        let mut font = pango::FontDescription::from_string("Sans");
        font.set_size((size * pango::SCALE as f64) as i32);
        if bold {
            font.set_weight(pango::Weight::Bold);
        }
        pl.set_font_description(Some(&font));
        pl.set_text(text);
        let (tw, th) = pl.pixel_size();
        let _ = cr;
        (tw as f64, th as f64)
    }

    /// The angle and colour of every verse on the rings.
    fn looks(&self) -> Rc<HashMap<Verse, (f64, (f64, f64, f64))>> {
        if let Some(l) = self.looks.borrow().clone() {
            return l;
        }
        let mut m = HashMap::new();
        {
            let chs = self.chs.borrow();
            for ring in self.rings.borrow().iter() {
                for (v, _) in ring {
                    let a = self.place(*v) * std::f64::consts::TAU - std::f64::consts::FRAC_PI_2;
                    let c = group_colour(group_of(chs.get(v.0 as usize).map(|c| c.0.as_str()).unwrap_or("")));
                    m.insert(*v, (a, c));
                }
            }
        }
        let l = Rc::new(m);
        *self.looks.borrow_mut() = Some(l.clone());
        l
    }

    fn draw_ripples(&self, cr: &cairo::Context, pl: &pango::Layout, w: f64, h: f64, fg: Fg) {
        let (cx, cy) = (w / 2.0, h / 2.0);
        let rmax = w.min(h) * 0.44 * self.zoom.get();
        let rings = self.rings.borrow();
        let Some(&(centre, _)) = rings.first().and_then(|r| r.first()) else {
            let (tw, th) = Self::label(cr, pl, "Pick a verse to see its ripples", 13.0, false);
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.6);
            cr.move_to(cx - tw / 2.0, cy - th / 2.0);
            pangocairo::functions::show_layout(cr, pl);
            return;
        };
        let themes = self.themes.borrow();
        let depth = rings.len().saturating_sub(1).max(1);
        let radius = |k: usize| rmax * k as f64 / depth as f64;
        let looks = self.looks();
        let angle = |v: Verse| looks.get(&v).map(|l| l.0).unwrap_or(0.0);
        let at = |v: Verse, k: usize| {
            let a = angle(v);
            (cx + radius(k) * a.cos(), cy + radius(k) * a.sin())
        };
        // the rings themselves
        cr.set_line_width(1.0);
        for k in 1..=depth {
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.12);
            cr.new_path();
            cr.arc(cx, cy, radius(k), 0.0, std::f64::consts::TAU);
            let _ = cr.stroke();
        }
        // threads from each verse back to the one that reached it, fainter outward
        let colour = |v: Verse| looks.get(&v).map(|l| l.1).unwrap_or((0.5, 0.5, 0.5));
        // the third ring's threads (thousands) are fog unless asked for:
        // its dots say enough
        let every = self.every_line.is_active();
        for (k, ring) in rings.iter().enumerate().skip(1).take(if every { 3 } else { 2 }) {
            let alpha = match k {
                1 => 0.55,
                2 => 0.07,
                _ => 0.035,
            } * if themes.is_empty() { 1.0 } else { 0.35 };
            cr.set_line_width(match k {
                1 => 1.2,
                2 => 0.6,
                _ => 0.4,
            });
            // one path per colour: thousands of lines stroke at once
            let mut by_colour: Vec<((f64, f64, f64), Vec<(Verse, Verse)>)> = vec![];
            for (v, parent) in ring {
                let c = colour(*v);
                match by_colour.iter_mut().find(|(k, _)| *k == c) {
                    Some((_, l)) => l.push((*v, *parent)),
                    None => by_colour.push((c, vec![(*v, *parent)])),
                }
            }
            // the outer ring's faint haze needn't be smoothed: far quicker
            cr.set_antialias(if k >= 3 { cairo::Antialias::None } else { cairo::Antialias::Default });
            for ((r, g, b), lines) in by_colour {
                cr.set_source_rgba(r, g, b, alpha);
                for (v, parent) in lines {
                    let (x0, y0) = at(parent, k - 1);
                    let (x1, y1) = at(v, k);
                    cr.move_to(x0, y0);
                    cr.line_to(x1, y1);
                    let _ = cr.stroke();
                }
            }
        }
        cr.set_antialias(cairo::Antialias::Default);
        // a theme's: the line that reaches each of its verses, in its colour
        for t in themes.iter() {
            cr.set_source_rgba(t.colour.0, t.colour.1, t.colour.2, 0.8);
            cr.set_line_width(1.6);
            for (k, ring) in rings.iter().enumerate().skip(1) {
                for (v, parent) in ring.iter().filter(|(v, _)| t.verses.contains(v)) {
                    let ((x0, y0), (x1, y1)) = (at(*parent, k - 1), at(*v, k));
                    cr.move_to(x0, y0);
                    cr.line_to(x1, y1);
                }
            }
            let _ = cr.stroke();
        }
        // the verses: larger near the centre
        let mut hits = self.hits.borrow_mut();
        for (k, ring) in rings.iter().enumerate().skip(1) {
            let size: f64 = match (k, ring.len()) {
                (1, n) if n <= 60 => 5.0,
                (1, _) => 3.5,
                (2, n) if n <= 400 => 3.0,
                _ => 1.6,
            };
            for (v, _) in ring {
                let (x, y) = at(*v, k);
                let mine = themes.iter().find(|t| t.verses.contains(v));
                let (r, g, b) = mine.map_or_else(|| colour(*v), |t| t.colour);
                let size = if mine.is_some() { size.max(4.5) } else { size };
                cr.set_source_rgba(r, g, b, if mine.is_some() || themes.is_empty() { 0.95 } else { 0.3 });
                cr.new_path();
                cr.arc(x, y, size, 0.0, std::f64::consts::TAU);
                let _ = cr.fill();
                hits.push((x, y, size.max(4.0), Target::Verse(*v)));
            }
        }
        // the first ring named, where there's room
        let mut named: Vec<(f64, f64, f64, f64)> = vec![];
        if let Some(ring) = rings.get(1) {
            if ring.len() <= 80 {
                let mut placed: Vec<(f64, f64)> = vec![];
                for (v, _) in ring {
                    let a = angle(*v);
                    let (x, y) = at(*v, 1);
                    let (tw, th) = Self::label(cr, pl, &self.short(*v), 9.0, false);
                    let lx = if a.cos() >= 0.0 { x + 8.0 } else { x - 8.0 - tw };
                    let ly = y - th / 2.0;
                    if placed.iter().any(|(px, py)| (px - lx).abs() < tw && (py - ly).abs() < th) {
                        continue;
                    }
                    placed.push((lx, ly));
                    named.push((lx, ly, tw, th));
                    cr.set_source_rgba(fg.0, fg.1, fg.2, 0.8);
                    cr.move_to(lx, ly);
                    pangocairo::functions::show_layout(cr, pl);
                }
            }
        }
        // the centre
        let (r, g, b) = colour(centre);
        cr.set_source_rgb(r, g, b);
        cr.new_path();
        cr.arc(cx, cy, 8.0, 0.0, std::f64::consts::TAU);
        let _ = cr.fill();
        hits.push((cx, cy, 10.0, Target::Verse(centre)));
        let (tw, _) = Self::label(cr, pl, &self.name(centre), 12.0, true);
        // behind the centre's name: the opposite of the text, so it reads
        let bg = if luminance(fg) > 0.5 { 0.12 } else { 0.97 };
        cr.set_source_rgba(bg, bg, bg, 0.85);
        rounded(cr, cx - tw / 2.0 - 6.0, cy + 12.0, tw + 12.0, 22.0, 6.0);
        let _ = cr.fill();
        cr.set_source_rgba(fg.0, fg.1, fg.2, 0.95);
        cr.move_to(cx - tw / 2.0, cy + 14.0);
        pangocairo::functions::show_layout(cr, pl);
        // ring names
        for k in 1..=depth {
            let text = match k {
                1 => "1 step",
                2 => "2 steps",
                _ => "3 steps",
            };
            let (tw, th) = Self::label(cr, pl, text, 8.5, false);
            // where no verse's name is under it ("Ps 2:7" was)
            let (x, y) = ring_name(&named, (cx, cy), radius(k), tw, th);
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.45);
            cr.move_to(x, y);
            pangocairo::functions::show_layout(cr, pl);
        }
    }

    fn draw_sankey(&self, cr: &cairo::Context, pl: &pango::Layout, w: f64, h: f64, fg: Fg) {
        let bks = books(&self.chs.borrow());
        let nt = self.nt_book();
        if bks.is_empty() || nt >= bks.len() {
            return;
        }
        let bands = sankey(&self.pairs(), nt);
        let mut total = vec![0u32; bks.len()];
        for (a, b, c) in &bands {
            total[*a] += c;
            total[*b] += c;
        }
        let sum: u32 = bands.iter().map(|b| b.2).sum();
        if sum == 0 {
            return;
        }
        let (top, bottom) = (TOP, h - 16.0);
        let label_w = 110.0;
        let (lx, rx) = (label_w, w - label_w);
        let node_w = 10.0;
        // each side: its books stacked, gaps between, heights by flow
        let side = |range: std::ops::Range<usize>| {
            let gap = 2.0;
            let n = range.len() as f64;
            let scale = ((bottom - top) - gap * (n - 1.0)) / sum as f64;
            let mut y = top;
            let mut out = vec![(0.0, 0.0); bks.len()];
            for b in self.books_in_order(range) {
                let hgt = (total[b] as f64 * scale).max(1.0);
                out[b] = (y, hgt);
                y += hgt + gap;
            }
            (out, scale)
        };
        let (left, scale_l) = side(0..nt);
        let (right, scale_r) = side(nt..bks.len());
        let scale = scale_l.min(scale_r);
        // bands, each stacked inside its two nodes in the other side's order
        let mut used_l = vec![0.0; bks.len()];
        let mut used_r = vec![0.0; bks.len()];
        let focus = self.focus.get();
        let mut drawn: Vec<(f64, f64, f64, f64, f64, f64, (f64, f64, f64), f64)> = vec![];
        let themes = self.themes.borrow();
        let by: Vec<_> = themes.iter().map(|t| t.by_book(&self.chs.borrow())).collect();
        let mut marked: Vec<(f64, f64, f64, (f64, f64, f64))> = vec![];
        // within each book, bands stack in the order of the books they reach
        let mut bands = bands;
        bands.sort_by(|p, q| left[p.0].0.total_cmp(&left[q.0].0).then(right[p.1].0.total_cmp(&right[q.1].0)));
        for (a, b, c) in &bands {
            let t = *c as f64 * scale;
            let ya = left[*a].0 + used_l[*a];
            used_l[*a] += t;
            let yb = right[*b].0 + used_r[*b];
            used_r[*b] += t;
            let alpha = match focus {
                Some(f) if f == *a || f == *b => 0.7,
                Some(_) => 0.05,
                None => 0.32,
            } * if themes.is_empty() { 1.0 } else { 0.25 };
            for (i, (pairs, _)) in by.iter().enumerate() {
                if let Some(n) = pairs.get(&(*a, *b)).filter(|_| focus.is_none_or(|f| f == *a || f == *b)) {
                    // as wide as its share of the band, and never too thin to see
                    let wide = (t * *n as f64 / (*c).max(1) as f64).max(1.6);
                    marked.push((ya + t / 2.0, yb + t / 2.0, wide, themes[i].colour));
                }
            }
            drawn.push((lx + node_w, ya, rx, yb, t, *c as f64, group_colour(group_of(&bks[*a].0)), alpha));
        }
        // the faint ones first, the picked book's on top
        drawn.sort_by(|p, q| p.7.total_cmp(&q.7));
        for (x0, y0, x1, y1, t, _, (r, g, b), alpha) in drawn {
            let mx = (x0 + x1) / 2.0;
            cr.set_source_rgba(r, g, b, alpha);
            cr.move_to(x0, y0);
            cr.curve_to(mx, y0, mx, y1, x1, y1);
            cr.line_to(x1, y1 + t);
            cr.curve_to(mx, y1 + t, mx, y0 + t, x0, y0 + t);
            cr.close_path();
            let _ = cr.fill();
        }
        for (y0, y1, wide, (r, g, b)) in marked {
            let (x0, mx) = (lx + node_w, (lx + node_w + rx) / 2.0);
            cr.set_source_rgba(r, g, b, 0.85);
            cr.set_line_width(wide);
            cr.move_to(x0, y0);
            cr.curve_to(mx, y0, mx, y1, rx, y1);
            let _ = cr.stroke();
        }
        // the books
        let mut hits = self.hits.borrow_mut();
        for (b, (name, _)) in bks.iter().enumerate() {
            let (left_side, (y, hgt)) = if b < nt { (true, left[b]) } else { (false, right[b]) };
            let x = if left_side { lx } else { rx };
            let (r, g, bl) = group_colour(group_of(name));
            let on = focus.is_none_or(|f| f == b) && (by.is_empty() || by.iter().any(|(_, e)| e.contains_key(&b)));
            cr.set_source_rgba(r, g, bl, if on { 1.0 } else { 0.35 });
            cr.rectangle(x, y, node_w, hgt);
            let _ = cr.fill();
            hits.push((x + node_w / 2.0, y + hgt / 2.0, (hgt / 2.0).max(6.0), Target::Book(b)));
            // a name where the book is tall enough, or picked
            if hgt >= 7.0 || focus == Some(b) {
                let (tw, th) = Self::label(cr, pl, &book_name(name), 8.5, focus == Some(b));
                let tx = if left_side { x - 6.0 - tw } else { x + node_w + 6.0 };
                cr.set_source_rgba(fg.0, fg.1, fg.2, if on { 0.85 } else { 0.4 });
                cr.move_to(tx, y + hgt / 2.0 - th / 2.0);
                pangocairo::functions::show_layout(cr, pl);
            }
        }
    }

    fn draw_hive(&self, cr: &cairo::Context, pl: &pango::Layout, w: f64, h: f64, fg: Fg) {
        let bks_chs = self.chs.borrow().clone();
        let bks = books(&bks_chs);
        if bks.is_empty() {
            return;
        }
        let (cx, cy) = (w / 2.0, h / 2.0);
        let rmax = w.min(h) * 0.42 * self.zoom.get();
        let r0 = rmax * 0.12;
        // up, right, down, left
        let angle = |axis: usize| -std::f64::consts::FRAC_PI_2 + axis as f64 * std::f64::consts::FRAC_PI_2;
        // each book's place along its axis, earliest nearest the centre
        let mut on_axis: Vec<Vec<usize>> = vec![vec![]; AXES.len()];
        for b in self.books_in_order(0..bks.len()) {
            on_axis[axis_of(&bks[b].0)].push(b);
        }
        let mut pos = vec![(0usize, 0.0f64); bks.len()];
        for (a, list) in on_axis.iter().enumerate() {
            for (k, b) in list.iter().enumerate() {
                let t = if list.len() > 1 { k as f64 / (list.len() - 1) as f64 } else { 0.5 };
                pos[*b] = (a, r0 + (rmax - r0) * t);
            }
        }
        let point = |b: usize| {
            let (a, r) = pos[b];
            (cx + r * angle(a).cos(), cy + r * angle(a).sin())
        };
        // the links between parts, faint first
        let pairs = self.pairs();
        let max = pairs.iter().map(|p| p.2).max().unwrap_or(1) as f64;
        let focus = self.focus.get();
        // (a curve, how wide, how strong, and a theme's colour)
        let mut curves: Vec<(usize, usize, f64, f64, Option<(f64, f64, f64)>)> = vec![];
        let themes = self.themes.borrow();
        let by: Vec<_> = themes.iter().map(|t| t.by_book(&bks_chs)).collect();
        for (a, b, c) in pairs.iter() {
            if pos[*a].0 == pos[*b].0 {
                continue; // within one part: the Circle shows those
            }
            let wgt = (*c as f64).ln_1p() / max.ln_1p();
            let alpha = match focus {
                Some(f) if f == *a || f == *b => 0.25 + wgt * 0.6,
                Some(_) => 0.015,
                None => 0.02 + wgt * wgt * 0.35,
            } * if themes.is_empty() { 1.0 } else { 0.2 };
            curves.push((*a, *b, wgt, alpha, None));
        }
        curves.sort_by(|p, q| p.3.total_cmp(&q.3));
        for ((pairs, _), t) in by.iter().zip(themes.iter()) {
            let most = pairs.values().copied().max().unwrap_or(1) as f64;
            for ((a, b), n) in pairs {
                if pos[*a].0 != pos[*b].0 && focus.is_none_or(|f| f == *a || f == *b) {
                    curves.push((*a, *b, 0.3 + 0.7 * *n as f64 / most, 0.85, Some(t.colour)));
                }
            }
        }
        for (a, b, wgt, alpha, mine) in curves {
            let (x0, y0) = point(a);
            let (x1, y1) = point(b);
            let (aa, ra) = pos[a];
            let (ab, rb) = pos[b];
            // control points turn each end towards the other axis; links
            // between opposite axes swing round the side (clockwise from the
            // earlier part) instead of all crossing in the middle
            let d = (ab as i32 - aa as i32).rem_euclid(4);
            let (ta, tb, k) = match d {
                1 => (std::f64::consts::FRAC_PI_4, -std::f64::consts::FRAC_PI_4, 0.9),
                3 => (-std::f64::consts::FRAC_PI_4, std::f64::consts::FRAC_PI_4, 0.9),
                _ => (std::f64::consts::FRAC_PI_2 * 0.8, -std::f64::consts::FRAC_PI_2 * 0.8, 1.15),
            };
            let ca = angle(aa) + ta;
            let cb = angle(ab) + tb;
            let (c0x, c0y) = (cx + ra * k * ca.cos(), cy + ra * k * ca.sin());
            let (c1x, c1y) = (cx + rb * k * cb.cos(), cy + rb * k * cb.sin());
            let (r, g, bl) = mine.unwrap_or_else(|| group_colour(group_of(&bks[a].0)));
            cr.set_source_rgba(r, g, bl, alpha);
            cr.set_line_width(0.6 + wgt * 2.2);
            cr.move_to(x0, y0);
            cr.curve_to(c0x, c0y, c1x, c1y, x1, y1);
            let _ = cr.stroke();
        }
        // the axes and their names
        cr.set_line_width(2.0);
        for (a, (name, _)) in AXES.iter().enumerate() {
            let (dx, dy) = (angle(a).cos(), angle(a).sin());
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.35);
            cr.move_to(cx + r0 * 0.6 * dx, cy + r0 * 0.6 * dy);
            cr.line_to(cx + (rmax + 6.0) * dx, cy + (rmax + 6.0) * dy);
            let _ = cr.stroke();
            let (tw, th) = Self::label(cr, pl, name, 10.0, true);
            let (tx, ty) = (cx + (rmax + 18.0) * dx, cy + (rmax + 18.0) * dy);
            let tx = if dx.abs() < 0.1 { tx - tw / 2.0 } else if dx > 0.0 { tx - tw } else { tx };
            let ty = if dy.abs() < 0.1 { ty + 8.0 } else if dy > 0.0 { ty - th } else { ty };
            cr.set_source_rgba(fg.0, fg.1, fg.2, 0.8);
            cr.move_to(tx, ty);
            pangocairo::functions::show_layout(cr, pl);
        }
        // the books: a theme's four with the most of it are named, one on each arm
        let mut named: Vec<usize> = vec![];
        let mut most: Vec<(u32, usize)> = by.iter().flat_map(|(_, e)| e.iter().map(|(b, n)| (*n, *b))).collect();
        most.sort_by_key(|(n, b)| (std::cmp::Reverse(*n), *b));
        for (_, b) in most {
            if !named.iter().any(|o| pos[*o].0 == pos[b].0) {
                named.push(b);
            }
        }
        let mut hits = self.hits.borrow_mut();
        for (b, (name, _)) in bks.iter().enumerate() {
            let (x, y) = point(b);
            let (r, g, bl) = group_colour(group_of(name));
            // a theme's books in its colour, larger the more of its verses they
            // have, and the first few named
            let mine = by.iter().zip(themes.iter()).find_map(|((_, e), t)| e.get(&b).map(|n| (*n, t.colour)));
            let on = focus.is_none_or(|f| f == b) && (themes.is_empty() || mine.is_some());
            let (r, g, bl) = mine.map_or((r, g, bl), |m| m.1);
            let size = match mine {
                Some((n, _)) => 4.0 + (n as f64).sqrt().min(6.0),
                None if focus == Some(b) => 6.0,
                None => 4.0,
            };
            cr.set_source_rgba(r, g, bl, if on { 1.0 } else { 0.4 });
            cr.new_path();
            cr.arc(x, y, size, 0.0, std::f64::consts::TAU);
            let _ = cr.fill();
            hits.push((x, y, size.max(7.0), Target::Book(b)));
            if focus == Some(b) || named.contains(&b) {
                let (tw, th) = Self::label(cr, pl, &book_name(name), 10.0, true);
                // (along an arm that lies flat, over the dot and not along it)
                let (tx, ty) = if pos[b].0 % 2 == 0 { (x + size + 5.0, y - th / 2.0) } else { (x - tw / 2.0, y - size - th - 2.0) };
                let bg = if luminance(fg) > 0.5 { 0.12 } else { 0.97 };
                cr.set_source_rgba(bg, bg, bg, 0.8);
                rounded(cr, tx - 3.0, ty - 1.0, tw + 6.0, th + 2.0, 4.0);
                let _ = cr.fill();
                cr.set_source_rgba(fg.0, fg.1, fg.2, 0.95);
                cr.move_to(tx, ty);
                pangocairo::functions::show_layout(cr, pl);
            }
        }
    }
}

/// The text colour the drawings use.
type Fg = (f64, f64, f64);

fn luminance((r, g, b): Fg) -> f64 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn rounded(cr: &cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    use std::f64::consts::PI;
    // one path for the four corners: a fresh path starts here, not between them
    cr.new_path();
    cr.arc(x + w - r, y + r, r, -PI / 2.0, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, PI / 2.0);
    cr.arc(x + r, y + h - r, r, PI / 2.0, PI);
    cr.arc(x + r, y + r, r, PI, 1.5 * PI);
    cr.close_path();
}

/// A book's English name from its OSIS code.
fn book_name(osis: &str) -> String {
    bible_core::Ref::new(osis, 1, 0).book_name()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn adj_of(links: &[VLink]) -> HashMap<Verse, Vec<Verse>> {
        adjacency(links)
    }

    #[test]
    fn ripples_ring_by_ring_each_verse_once() {
        // 0:1 → 1:1 and 2:1; 1:1 → 3:1; 3:1 → 4:1, and 2:1 → 3:1 again
        let links = [[0, 1, 1, 1], [0, 1, 2, 1], [1, 1, 3, 1], [2, 1, 3, 1], [3, 1, 4, 1]];
        let rings = ripple_rings(&adj_of(&links), (0, 1), 3);
        let ring = |k: usize| rings[k].iter().map(|(v, _)| *v).collect::<Vec<_>>();
        assert_eq!(ring(0), [(0, 1)], "the centre");
        assert_eq!(ring(1), [(1, 1), (2, 1)], "what it references directly");
        assert_eq!(ring(2), [(3, 1)], "what those reference, once though two lead there");
        assert_eq!(ring(3), [(4, 1)]);
        // each verse remembers the one that reached it
        assert!([(1, 1), (2, 1)].contains(&rings[2][0].1));
        assert_eq!(rings[3][0].1, (3, 1));
    }

    #[test]
    fn links_count_in_both_directions() {
        // a verse referenced by others has them as its ring too
        let links = [[5, 2, 0, 1], [6, 3, 0, 1]];
        let rings = ripple_rings(&adj_of(&links), (0, 1), 2);
        assert_eq!(rings[1].iter().map(|r| r.0).collect::<Vec<_>>(), [(5, 2), (6, 3)]);
        assert_eq!(rings.len(), 2, "nothing further out: stops early");
    }

    #[test]
    fn a_verse_with_no_links_is_alone() {
        let rings = ripple_rings(&adj_of(&[[1, 1, 2, 1]]), (9, 9), 3);
        assert_eq!(rings.len(), 1);
    }

    fn chs() -> Vec<(String, u16, u16)> {
        ["Gen", "Gen", "Ps", "Isa", "Matt", "Matt", "Rom", "Rev"].iter().map(|b| (b.to_string(), 1, 20)).collect()
    }

    #[test]
    fn book_pairs_add_both_directions_and_skip_a_books_own() {
        // Gen→Gen (own), Gen(0)→Matt(4) 3, Matt(5)→Gen(1) 2, Isa→Matt 5
        let pairs = book_pairs(&chs(), &[(0, 1, 9), (0, 4, 3), (5, 1, 2), (3, 4, 5)]);
        let bks = books(&chs());
        let name = |i: usize| bks[i].0.as_str();
        let got: Vec<(&str, &str, u32)> = pairs.iter().map(|(a, b, c)| (name(*a), name(*b), *c)).collect();
        assert_eq!(got, [("Gen", "Matt", 5), ("Isa", "Matt", 5)]);
    }

    #[test]
    fn the_sankey_keeps_only_old_to_new() {
        let bks = books(&chs());
        let nt = bks.iter().position(|b| b.0 == "Matt").unwrap();
        // Gen-Ps (both Old), Isa-Matt (across), Matt-Rom (both New)
        let pairs = vec![(0, 1, 4), (2, 3, 7), (3, 4, 2)];
        assert_eq!(sankey(&pairs, nt), [(2, 3, 7)]);
    }

    #[test]
    fn every_book_has_a_hive_axis() {
        assert_eq!(axis_of("Gen"), 0);
        assert_eq!(axis_of("2Kgs"), 0);
        assert_eq!(axis_of("Ps"), 1);
        assert_eq!(axis_of("Mal"), 1);
        assert_eq!(axis_of("John"), 2);
        assert_eq!(axis_of("Acts"), 2);
        assert_eq!(axis_of("Col"), 3);
        assert_eq!(axis_of("Rev"), 3);
    }

    /// Draw into an image and say how many pixels were drawn.
    fn drawn_pixels(f: &Flows, w: i32, h: i32) -> usize {
        let mut s = cairo::ImageSurface::create(cairo::Format::ARgb32, w, h).unwrap();
        {
            let cr = cairo::Context::new(&s).unwrap();
            f.draw(&cr, w as f64, h as f64);
        }
        s.flush();
        let n = s.data().unwrap().chunks(4).filter(|p| p[3] > 0).count();
        n
    }

    fn sample() -> Rc<Flows> {
        let f = Flows::new();
        let links = Arc::new(vec![(0, 4, 3), (3, 4, 5), (2, 6, 2), (3, 7, 1), (6, 7, 4)]);
        let vlinks = Arc::new(vec![[3, 1, 4, 2], [3, 1, 6, 5], [4, 2, 7, 1], [0, 1, 3, 1]]);
        f.set_data(chs(), links, vlinks);
        f
    }

    /// "the hive should be able to show themes too as well as river", and Ripples.
    #[test]
    fn a_theme_stands_out_on_ripples_rivers_and_hive() {
        crate::testutil::gtk_test(|| {
            let f = sample();
            f.set_centre(Some((3, 1)));
            let magenta = (1.0, 0.0, 1.0);
            let count = |f: &Flows| {
                let mut s = cairo::ImageSurface::create(cairo::Format::ARgb32, 800, 600).unwrap();
                let cr = cairo::Context::new(&s).unwrap();
                cr.set_source_rgb(1.0, 1.0, 1.0);
                let _ = cr.paint();
                f.draw(&cr, 800.0, 600.0);
                drop(cr);
                let d = s.data().unwrap();
                d.chunks(4).filter(|p| p[2] > 200 && p[0] > 200 && p[1] < 110).count()
            };
            for k in [Kind::Ripples, Kind::Sankey, Kind::Hive] {
                f.set_kind(k);
                f.set_themes(vec![]);
                assert_eq!(count(&f), 0, "{k:?}");
                f.set_themes(vec![Themed { colour: magenta, links: vec![[3, 1, 4, 2], [3, 1, 6, 5]], verses: [(3, 1), (4, 2), (6, 5)].into_iter().collect() }]);
                assert!(count(&f) > 60, "{k:?}: {}", count(&f));
            }
        });
    }

    #[test]
    fn ripples_centre_on_a_verse_and_recentre_on_a_click() {
        crate::testutil::gtk_test(|| {
            let f = sample();
            assert_eq!(f.ring_sizes(), Vec::<usize>::new(), "nothing until a verse is picked");
            assert!(f.summary().starts_with("Pick a verse"));
            f.set_centre(Some((3, 1)));
            assert_eq!(f.ring_sizes(), [1, 3, 1], "Isa 1:1: three direct, one more at two steps");
            assert!(f.summary().contains("3 referenced directly"), "{}", f.summary());
            assert!(drawn_pixels(&f, 600, 500) > 500);
            // click the dot for Matt 1:2 (chapter 4): it becomes the centre
            let picked = Rc::new(Cell::new(None));
            let p = picked.clone();
            f.set_on_pick(move |v| p.set(Some(v)));
            let (x, y, _, _) = *f.hits.borrow().iter().find(|h| h.3 == Target::Verse((4, 2))).expect("a dot for Matt 1:2");
            f.click(x, y, 1);
            assert_eq!(f.centre(), Some((4, 2)));
            assert_eq!(picked.get(), Some((4, 2)), "the page hears of the new centre");
            // a double-click on the centre opens it
            let opened = Rc::new(Cell::new(false));
            let o = opened.clone();
            f.set_on_open(move || o.set(true));
            f.drawn_and(600, 500);
            let (x, y, _, _) = *f.hits.borrow().iter().find(|h| h.3 == Target::Verse((4, 2))).unwrap();
            f.click(x, y, 2);
            assert!(opened.get());
        });
    }

    #[test]
    fn the_sankey_and_hive_draw_and_a_click_picks_a_book() {
        crate::testutil::gtk_test(|| {
            let f = sample();
            for k in [Kind::Sankey, Kind::Hive] {
                f.set_kind(k);
                f.reset();
                assert!(drawn_pixels(&f, 800, 600) > 2000, "{k:?} draws");
                let bks = books(&f.chs.borrow());
                let isa = bks.iter().position(|b| b.0 == "Isa").unwrap();
                let (x, y, _, _) = *f.hits.borrow().iter().find(|h| h.3 == Target::Book(isa)).expect("Isaiah is clickable");
                f.click(x, y, 1);
                assert!(f.summary().starts_with("Isaiah: most linked with Matthew"), "{k:?}: {}", f.summary());
                // clicking empty space shows everything again
                f.click(1.0, 1.0, 1);
                assert!(!f.summary().starts_with("Isaiah"));
            }
        });
    }

    #[test]
    fn show_every_line_draws_the_outer_rings_lines_too() {
        crate::testutil::gtk_test(|| {
            // a centre whose third ring is busy: 0:1 → 1..=4 → 10..=40 → 100..
            let mut links: Vec<VLink> = vec![];
            for a in 1..=4u16 {
                links.push([0, 1, a, 1]);
                for b in 0..8u16 {
                    let b2 = a * 10 + b;
                    links.push([a, 1, b2, 1]);
                    for c in 0..8u16 {
                        links.push([b2, 1, 400 + b2 * 8 + c, 1]);
                    }
                }
            }
            let f = Flows::new();
            let chs: Vec<(String, u16, u16)> = (0..1000).map(|i| (["Gen", "Ps", "Matt", "Rom"][i * 4 / 1000].to_string(), 1, 1)).collect();
            f.set_data(chs, Arc::new(vec![]), Arc::new(links));
            f.set_centre(Some((0, 1)));
            assert_eq!(f.ring_sizes(), [1, 4, 32, 256]);
            assert!(!f.every_line.is_active(), "off by default");
            assert!(f.every_box.is_visible());
            let off = drawn_pixels(&f, 700, 700);
            f.every_line.set_active(true);
            let on = drawn_pixels(&f, 700, 700);
            assert!(on > off + 500, "the outer ring's lines are drawn: {off} → {on}");
            f.every_line.set_active(false);
            assert_eq!(drawn_pixels(&f, 700, 700), off, "and gone again");
            // only Ripples has rings
            f.set_kind(Kind::Sankey);
            assert!(!f.every_box.is_visible());
            f.set_kind(Kind::Ripples);
            assert!(f.every_box.is_visible());
        });
    }

    #[test]
    fn the_drawn_rings_follow_a_new_order_and_a_new_centre() {
        crate::testutil::gtk_test(|| {
            let f = sample();
            f.set_centre(Some((3, 1)));
            let dot = |f: &Flows, v: Verse| {
                drawn_pixels(f, 600, 500);
                f.hits.borrow().iter().find(|h| h.3 == Target::Verse(v)).map(|h| (h.0.round(), h.1.round()))
            };
            let before = dot(&f, (4, 2)).expect("Matt 1:2 on the first ring");
            f.set_order(reversed());
            let after = dot(&f, (4, 2)).unwrap();
            assert_ne!(before, after, "redrawn in the new order, not from the old positions");
            // a new centre: its own rings, not the old ones
            f.set_centre(Some((0, 1)));
            assert_eq!(dot(&f, (0, 1)), Some((300.0, 250.0)), "Gen 1:1 in the middle");
            assert_ne!(dot(&f, (3, 1)), Some((300.0, 250.0)), "Isa 1:1 out on the first ring");
        });
    }

    #[test]
    fn text_follows_the_pages_own_colour() {
        crate::testutil::gtk_test(|| {
            let f = sample();
            f.set_centre(Some((3, 1)));
            // a theme that sets light text, whatever the system's mode
            let css = gtk::CssProvider::new();
            css.load_from_string(".ripple-test { color: rgb(250, 250, 250); }");
            gtk::style_context_add_provider_for_display(&gtk::gdk::Display::default().unwrap(), &css, gtk::STYLE_PROVIDER_PRIORITY_USER);
            f.area.add_css_class("ripple-test");
            let c = f.area.color();
            assert!(c.red() > 0.95, "the page's colour is the theme's");
            // the centre's name, drawn: its brightest pixels are that light text
            let mut s = cairo::ImageSurface::create(cairo::Format::ARgb32, 600, 500).unwrap();
            {
                let cr = cairo::Context::new(&s).unwrap();
                f.draw(&cr, 600.0, 500.0);
            }
            s.flush();
            let stride = s.stride() as usize;
            let data = s.data().unwrap();
            // the name sits just under the centre, on its own small panel
            let mut sums: Vec<u32> = vec![];
            for y in 262..284 {
                for x in 240..360 {
                    let i = y * stride + x * 4;
                    if data[i + 3] > 200 {
                        sums.push(data[i] as u32 + data[i + 1] as u32 + data[i + 2] as u32);
                    }
                }
            }
            sums.sort();
            let panel = sums[sums.len() / 2]; // most of the area is the panel
            let text = *sums.last().unwrap();
            assert!(panel < 200, "a dark panel behind light text ({panel})");
            assert!(text > 650, "light text on it ({text})");
            assert!(luminance((0.98, 0.98, 0.98)) > 0.5 && luminance((0.1, 0.1, 0.1)) < 0.5);
            gtk::style_context_remove_provider_for_display(&gtk::gdk::Display::default().unwrap(), &css);
        });
    }

    #[test]
    fn a_rounded_panel_is_one_whole_shape() {
        let mut s = cairo::ImageSurface::create(cairo::Format::ARgb32, 100, 40).unwrap();
        {
            let cr = cairo::Context::new(&s).unwrap();
            cr.set_source_rgb(1.0, 0.0, 0.0);
            rounded(&cr, 10.0, 10.0, 80.0, 20.0, 5.0);
            let _ = cr.fill();
        }
        s.flush();
        let filled = s.data().unwrap().chunks(4).filter(|p| p[3] > 128).count();
        // 80 × 20 less the four rounded corners
        assert!(filled > 1500 && filled <= 1600, "{filled} pixels");
    }

    #[test]
    fn ripples_go_to_the_verse_typed() {
        crate::testutil::gtk_test(|| {
            let f = sample();
            let heard = Rc::new(Cell::new(None));
            let h = heard.clone();
            f.set_on_pick(move |v| h.set(Some(v)));
            assert!(f.go_to("Isa 1:1"));
            assert_eq!(f.centre(), Some((3, 1)));
            assert_eq!(heard.get(), Some((3, 1)), "the page hears of it, as from a click");
            assert!(f.go_to("isaiah 1:2"), "lower case and full names");
            assert_eq!(f.centre(), Some((3, 2)));
            assert!(f.go_to("Matt 1"), "a chapter alone: its first verse");
            assert_eq!(f.centre(), Some((4, 1)));
            assert!(f.go_to("Rev 1:99"), "a verse past the end: the last one");
            assert_eq!(f.centre(), Some((7, 20)));
            // not in this Bible: nothing moves, and the box says so
            assert!(!f.go_to("Tobit 1:1"));
            assert!(!f.go_to("nonsense"));
            assert_eq!(f.centre(), Some((7, 20)));
            assert!(f.find.has_css_class("error"));
            assert!(f.go_to("Gen 1:3"));
            assert!(!f.find.has_css_class("error"), "found again: unmarked");
        });
    }

    #[test]
    fn the_sankey_and_hive_find_the_book_typed() {
        crate::testutil::gtk_test(|| {
            let f = sample();
            for k in [Kind::Sankey, Kind::Hive] {
                f.set_kind(k);
                assert_eq!(f.find.placeholder_text().as_deref(), Some("Find a book"));
                for typed in ["Isaiah", "isa", "Isa 53:5"] {
                    f.reset();
                    assert!(f.go_to(typed), "{k:?}: {typed}");
                    assert!(f.summary().starts_with("Isaiah:"), "{k:?}: {typed}: {}", f.summary());
                }
                assert!(!f.go_to("Tobit"));
            }
            f.set_kind(Kind::Ripples);
            assert_eq!(f.find.placeholder_text().as_deref(), Some("Go to a verse, like Col 1:16"));
        });
    }

    /// The order of `chs()` reversed: the last chapter first.
    fn reversed() -> Vec<(f64, f64)> {
        let n = chs().len();
        (0..n).map(|c| {
            let slot = (n - 1 - c) as f64;
            (slot / n as f64, (slot + 1.0) / n as f64)
        }).collect()
    }

    #[test]
    fn ripples_place_verses_in_the_chosen_order() {
        crate::testutil::gtk_test(|| {
            let f = sample();
            let gen = f.place((0, 1));
            let rev = f.place((7, 1));
            assert!(gen < rev, "Bible order: Genesis before Revelation");
            f.set_order(reversed());
            assert!(f.place((0, 1)) > f.place((7, 1)), "reversed: Revelation first");
            // a verse sits that far into its chapter's span
            assert!((f.place((7, 11)) - (0.0 + 0.125 * 0.5)).abs() < 1e-9, "{}", f.place((7, 11)));
            f.set_order(vec![]);
            assert_eq!(f.place((0, 1)), gen, "back to Bible order");
        });
    }

    /// Where each book was drawn, from what's clickable.
    fn book_points(f: &Flows) -> HashMap<String, (f64, f64)> {
        let bks = books(&f.chs.borrow());
        f.hits.borrow().iter().filter_map(|h| match h.3 {
            Target::Book(b) => Some((bks[b].0.clone(), (h.0, h.1))),
            _ => None,
        }).collect()
    }

    #[test]
    fn the_sankey_stacks_each_side_in_the_chosen_order() {
        crate::testutil::gtk_test(|| {
            let f = sample();
            f.set_kind(Kind::Sankey);
            drawn_pixels(&f, 800, 600);
            let p = book_points(&f);
            assert!(p["Gen"].1 < p["Isa"].1 && p["Matt"].1 < p["Rev"].1, "Bible order, top down");
            f.set_order(reversed());
            drawn_pixels(&f, 800, 600);
            let p = book_points(&f);
            assert!(p["Isa"].1 < p["Gen"].1 && p["Rev"].1 < p["Matt"].1, "reversed on both sides");
            assert!(p["Gen"].0 < p["Rev"].0, "still the Old Testament on the left");
        });
    }

    /// "1 step" was written over "Ps 2:7".
    #[test]
    fn a_rings_name_keeps_clear_of_the_verses() {
        let usual = ring_name(&[], (400.0, 300.0), 100.0, 40.0, 14.0);
        let (x, y) = ring_name(&[(usual.0 - 10.0, usual.1 + 2.0, 60.0, 14.0)], (400.0, 300.0), 100.0, 40.0, 14.0);
        assert!((x, y) != usual && (y > usual.1 + 16.0 || y + 14.0 < usual.1 + 2.0 || x + 40.0 < usual.0 - 10.0), "{x} {y}");
    }

    #[test]
    fn the_hive_orders_each_axis_by_the_chosen_order() {
        crate::testutil::gtk_test(|| {
            let f = sample();
            f.set_kind(Kind::Hive);
            let from_centre = |f: &Flows, b: &str| {
                drawn_pixels(f, 800, 600);
                let (x, y) = book_points(f)[b];
                (x - 400.0).hypot(y - 300.0)
            };
            // Psalms and Isaiah share the Poetry and prophets axis
            assert!(from_centre(&f, "Ps") < from_centre(&f, "Isa"), "Bible order: Psalms nearer the centre");
            f.set_order(reversed());
            assert!(from_centre(&f, "Isa") < from_centre(&f, "Ps"), "reversed: Isaiah nearer");
        });
    }

    impl Flows {
        fn drawn_and(&self, w: i32, h: i32) {
            let _ = drawn_pixels(self, w, h);
        }
    }
}
