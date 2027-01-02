//! Two copies of the same notes: a chapter (or a page of your own) written on
//! two computers before they'd heard of each other, which whatever keeps the
//! folder alike then left both of. A page within Notes lists them; for each,
//! only what differs, side by side with the words that do marked, and a tick on
//! the one to keep, or on both. What isn't kept goes to Sync, Set aside.

use crate::ctx::Ctx;
use crate::i18n::{t, with};
use crate::note_about;
use adw::prelude::*;
use bible_core::notes::{self, About, ChapterNotes, NotesStore};
use bible_core::Ref;
use gtk::glib;
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// What a difference is in.
#[derive(Debug, Clone, PartialEq)]
enum Part {
    /// which note on this, here and there
    Note(About, Option<usize>, Option<usize>),
    /// what's written above the notes
    Above,
    /// the file's own fields (tags…)
    Fields,
    Highlights,
    /// a page of your own, all of it
    Page,
}

#[derive(Debug, Clone, PartialEq)]
struct Diff {
    part: Part,
    title: String,
    here: String,
    there: String,
    /// which to keep: always one, or both
    keep: (bool, bool),
}

/// A file with two copies.
#[derive(Debug, Clone)]
struct Two {
    of: PathBuf,
    copy: PathBuf,
    /// the chapter it's of (0: the whole book); None for a page of your own
    chapter: Option<Ref>,
    name: String,
    differ: usize,
    /// what was done with it
    done: Option<&'static str>,
}

/// The chapter a file is of: where the app puts it, or as it says itself.
fn chapter_of(store: &NotesStore, p: &Path) -> Option<Ref> {
    note_about::chapter_of(store, p).or_else(|| {
        let text = notes::read_text(p).ok()??;
        let field = |k: &str| text.lines().take(12).find_map(|l| l.strip_prefix(k)).map(|v| v.trim().to_string());
        Some(Ref::new(&field("book:")?, field("chapter:")?.parse().ok()?, 0))
    })
}

/// "John 3", "John, whole book", or the name of a page of your own.
pub fn called(store: &NotesStore, p: &Path) -> String {
    match chapter_of(store, p) {
        Some(r) if r.chapter == 0 => note_about::name(&r.book, 0, About::Book),
        Some(r) => r.to_string(),
        None => p.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
    }
}

/// A chapter's highlights as lines to read.
fn highlights(n: &ChapterNotes, name: &dyn Fn(&str) -> String) -> String {
    let mut all: Vec<(u16, usize, String)> = n.highlights.iter().map(|(v, c)| (*v, 0, format!("{v}: {}", name(c)))).collect();
    all.extend(n.ranges.iter().map(|r| (r.verse, r.from + 1, format!("{}: {}, “{}”", r.verse, name(&r.color), r.text))));
    all.sort();
    all.into_iter().map(|x| x.2).collect::<Vec<_>>().join("\n")
}

/// What differs between two copies of a chapter, and how many notes don't.
fn diffs(a: &ChapterNotes, b: &ChapterNotes, r: &Ref, colour: &dyn Fn(&str) -> String) -> (Vec<Diff>, usize) {
    let mut out = vec![];
    let mut add = |part: Part, title: String, here: String, there: String| {
        if here.trim() != there.trim() {
            out.push(Diff { part, title, here: here.trim().into(), there: there.trim().into(), keep: (true, true) });
        }
    };
    add(Part::Above, t("Above the verses"), a.preamble.clone(), b.preamble.clone());
    add(Part::Fields, t("The file’s own fields"), a.front.join("\n"), b.front.join("\n"));
    add(Part::Highlights, t("Highlights"), highlights(a, colour), highlights(b, colour));
    let mut same = 0;
    let about: std::collections::BTreeSet<About> = a.all().iter().chain(&b.all()).map(|n| n.about).collect();
    for on in about {
        let (x, y) = (a.of(on), b.of(on));
        // those that are on both, wherever in the order; then the rest in pairs
        let mut left: Vec<usize> = (0..y.len()).collect();
        let mut alone = vec![];
        for (i, s) in x.iter().enumerate() {
            match left.iter().position(|j| y[*j].trim() == s.trim()) {
                Some(k) => {
                    left.remove(k);
                    same += 1;
                }
                None => alone.push(i),
            }
        }
        for k in 0..alone.len().max(left.len()) {
            let (i, j) = (alone.get(k).copied(), left.get(k).copied());
            let of = |l: &[&str], i: Option<usize>| i.map(|i| l[i].to_string()).unwrap_or_default();
            add(Part::Note(on, i, j), note_about::name(&r.book, r.chapter, on), of(&x, i), of(&y, j));
        }
    }
    (out, same)
}

/// The chapter as it's to be, by what's ticked.
fn settled(a: &ChapterNotes, b: &ChapterNotes, all: &[Diff]) -> ChapterNotes {
    let mut n = a.clone();
    let both = notes::both(a, b);
    let pick = |d: &Diff| match d.keep {
        (true, true) => notes::join(&d.here, &d.there),
        (false, _) => d.there.clone(),
        _ => d.here.clone(),
    };
    for d in all {
        match &d.part {
            Part::Above => n.preamble = pick(d),
            Part::Fields => n.front = if d.keep == (true, true) { both.front.clone() } else if d.keep.0 { a.front.clone() } else { b.front.clone() },
            Part::Highlights => {
                let from = if d.keep == (true, true) { &both } else if d.keep.0 { a } else { b };
                (n.highlights, n.ranges) = (from.highlights.clone(), from.ranges.clone());
            }
            _ => {}
        }
    }
    (n.notes, n.more) = Default::default();
    let about: std::collections::BTreeSet<About> = a.all().iter().chain(&b.all()).map(|n| n.about).collect();
    for on in about {
        let put = |n: &mut ChapterNotes, text: String| {
            if !text.trim().is_empty() {
                n.add(on, &text);
            }
        };
        for (i, text) in a.of(on).into_iter().enumerate() {
            match all.iter().find(|d| matches!(d.part, Part::Note(o, Some(j), _) if o == on && i == j)) {
                Some(d) => put(&mut n, pick(d)),
                None => put(&mut n, text.to_string()),
            }
        }
        for d in all.iter().filter(|d| matches!(d.part, Part::Note(o, None, _) if o == on)) {
            put(&mut n, pick(d));
        }
    }
    n
}

/// Does what's ticked with the two files. The copy is always put aside, and
/// the one it's of too if anything of that isn't kept.
fn settle(root: &Path, two: &Two, all: &[Diff], links: bool) -> std::io::Result<()> {
    let lost = all.iter().any(|d| !d.keep.0 && !d.here.is_empty());
    match &two.chapter {
        Some(r) => {
            let (a, b) = (notes::read_chapter(&two.of, r.chapter)?, notes::read_chapter(&two.copy, r.chapter)?);
            let n = settled(&a, &b, all);
            if lost {
                crate::sync::set_aside(root, &two.of)?;
            }
            if n != a || lost {
                notes::write_chapter(&two.of, &r.book, r.chapter, &n, links)?;
            }
        }
        // a page of your own: each stays, under a name of its own
        None if all.iter().all(|d| d.keep == (true, true)) && !all.is_empty() => {
            let stem = two.of.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let to = (1..).map(|i| two.of.with_file_name(if i == 1 { format!("{stem}, other copy.md") } else { format!("{stem}, other copy {i}.md") })).find(|p| !p.exists());
            return std::fs::rename(&two.copy, to.expect("a free name"));
        }
        None if lost => {
            let text = notes::read_text(&two.copy)?.unwrap_or_default();
            crate::sync::set_aside(root, &two.of)?;
            notes::write_text(&two.of, &text)?;
        }
        None => {}
    }
    crate::sync::set_aside(root, &two.copy)
}

/// A file's two copies read, and what differs.
fn read(two: &Two, colour: &dyn Fn(&str) -> String) -> std::io::Result<(Vec<Diff>, usize)> {
    Ok(match &two.chapter {
        Some(r) => diffs(&notes::read_chapter(&two.of, r.chapter)?, &notes::read_chapter(&two.copy, r.chapter)?, r, colour),
        None => {
            let (here, there) = (notes::read_text(&two.of)?.unwrap_or_default(), notes::read_text(&two.copy)?.unwrap_or_default());
            if here == there { (vec![], 1) } else { (vec![Diff { part: Part::Page, title: two.name.clone(), here, there, keep: (true, true) }], 0) }
        }
    })
}

/// Which of `a` and of `b` aren't in the other: the longest run of the same,
/// in order. Past a size that would take long, all between what begins and
/// ends the same.
fn unlike(a: &[&str], b: &[&str]) -> (Vec<bool>, Vec<bool>) {
    let (mut x, mut y) = (vec![false; a.len()], vec![false; b.len()]);
    let top = a.iter().zip(b).take_while(|(p, q)| p == q).count();
    let end = a[top..].iter().rev().zip(b[top..].iter().rev()).take_while(|(p, q)| p == q).count();
    let (n, m) = (a.len() - top - end, b.len() - top - end);
    let (p, q) = (&a[top..top + n], &b[top..top + m]);
    if n * m > 1_000_000 {
        x[top..top + n].fill(true);
        y[top..top + m].fill(true);
        return (x, y);
    }
    let mut best = vec![0u32; (n + 1) * (m + 1)];
    let at = |i: usize, j: usize| i * (m + 1) + j;
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            best[at(i, j)] = if p[i] == q[j] { best[at(i + 1, j + 1)] + 1 } else { best[at(i + 1, j)].max(best[at(i, j + 1)]) };
        }
    }
    let (mut i, mut j) = (0, 0);
    while i < n || j < m {
        if i < n && j < m && p[i] == q[j] {
            (i, j) = (i + 1, j + 1);
        } else if j >= m || (i < n && best[at(i + 1, j)] >= best[at(i, j + 1)]) {
            x[top + i] = true;
            i += 1;
        } else {
            y[top + j] = true;
            j += 1;
        }
    }
    (x, y)
}

/// A line as it reads: a dot for a list's dash, no marks for bold.
fn as_read(l: &str) -> String {
    let l = notes::unlink(l).replace("**", "").replace("<u>", "").replace("</u>", "");
    match l.strip_prefix("- ") {
        Some(r) => format!("•  {r}"),
        None => l,
    }
}

/// A line's words and what's between them.
fn split(l: &str) -> Vec<&str> {
    let mut out = vec![];
    let mut from = 0;
    let mut was = None;
    for (i, c) in l.char_indices() {
        let word = c.is_alphanumeric() || c == '\'' || c == '’';
        if was.is_some_and(|w| w != word || !word) {
            out.push(&l[from..i]);
            from = i;
        }
        was = Some(word);
    }
    if from < l.len() {
        out.push(&l[from..]);
    }
    out
}

/// At most this many lines on a card, until all of it is asked for.
const LINES: usize = 40;

/// Both sides to read: the words that differ marked, and lines that don't
/// folded into how many there are.
fn marked(here: &str, there: &str, whole: bool) -> (String, String) {
    let (a, b): (Vec<&str>, Vec<&str>) = (here.lines().collect(), there.lines().collect());
    let (x, y) = unlike(&a, &b);
    // the lines that differ, run by run, each run with the one it's in place of
    let mut words: [std::collections::HashMap<usize, String>; 2] = Default::default();
    let (mut i, mut j) = (0, 0);
    while i < a.len() || j < b.len() {
        let (i0, j0) = (i, j);
        while i < a.len() && x[i] {
            i += 1;
        }
        while j < b.len() && y[j] {
            j += 1;
        }
        for k in 0..(i - i0).max(j - j0) {
            let (p, q) = ((i0 + k < i).then_some(i0 + k), (j0 + k < j).then_some(j0 + k));
            let (l, r) = (split(p.map_or("", |p| a[p])), split(q.map_or("", |q| b[q])));
            let (u, v) = unlike(&l, &r);
            for (side, at, parts, differs) in [(0, p, l, u), (1, q, r, v)] {
                if let Some(at) = at {
                    words[side].insert(at, paint(&parts, &differs));
                }
            }
        }
        if i < a.len() && j < b.len() {
            (i, j) = (i + 1, j + 1);
        } else if (i, j) == (i0, j0) {
            break;
        }
    }
    let show = |lines: &[&str], changed: &[bool], words: &std::collections::HashMap<usize, String>| {
        let mut out: Vec<String> = vec![];
        let mut i = 0;
        while i < lines.len() {
            if changed[i] {
                out.push(words.get(&i).cloned().unwrap_or_default());
                i += 1;
                continue;
            }
            let end = (i..lines.len()).find(|k| changed[*k]).unwrap_or(lines.len());
            // one line round what differs, to see where it is
            let (from, to) = (i + (i > 0) as usize, end - (end < lines.len()) as usize);
            let many = to.saturating_sub(from);
            let plain = |l: &&str| glib::markup_escape_text(l).to_string();
            if many < 3 || whole {
                out.extend(lines[i..end].iter().map(plain));
            } else {
                out.extend(lines[i..from].iter().map(plain));
                out.push(format!("<span alpha=\"75%\">… {} …</span>", with("{n} lines the same", &[("n", &many.to_string())])));
                out.extend(lines[to..end].iter().map(plain));
            }
            i = end;
        }
        if out.len() > LINES + 3 && !whole {
            let more = out.len() - LINES;
            out.truncate(LINES);
            out.push(format!("<span alpha=\"75%\">… {} …</span>", with("{n} more lines", &[("n", &more.to_string())])));
        }
        out.join("\n")
    };
    (show(&a, &x, &words[0]), show(&b, &y, &words[1]))
}

/// A line with the words that differ marked, side by side ones as one.
fn paint(parts: &[&str], differs: &[bool]) -> String {
    let mut on = differs.to_vec();
    // (a space between two of them goes with them, one at an end doesn't)
    for i in 1..on.len().saturating_sub(1) {
        if parts[i].trim().is_empty() {
            on[i] = on[i - 1] && on[i + 1];
        }
    }
    let mut out = String::new();
    let mut i = 0;
    while i < parts.len() {
        let end = (i..parts.len()).find(|k| on[*k] != on[i]).unwrap_or(parts.len());
        let words = glib::markup_escape_text(&parts[i..end].concat());
        out.push_str(&if on[i] { format!("<span background=\"{}\" bgalpha=\"45%\">{words}</span>", crate::colours::FOUND) } else { words.to_string() });
        i = end;
    }
    out
}

pub struct Page {
    ctx: Rc<Ctx>,
    pub root: gtk::Box,
    side: gtk::Box,
    head: gtk::Label,
    left: gtk::Label,
    list: gtk::ListBox,
    title: adw::WindowTitle,
    all: gtk::Button,
    body: gtk::Box,
    scroll: gtk::ScrolledWindow,
    next: gtk::Button,
    files: RefCell<Vec<Two>>,
    at: Cell<usize>,
    now: RefCell<Vec<Diff>>,
    filling: Cell<bool>,
    back: Box<dyn Fn(Option<PathBuf>)>,
    me: RefCell<std::rc::Weak<Page>>,
}

impl Page {
    /// `back` is told the last file settled, to open it.
    pub fn new(ctx: &Rc<Ctx>, back: impl Fn(Option<PathBuf>) + 'static) -> Rc<Page> {
        let head = gtk::Label::builder().label(t("Changed on two computers")).xalign(0.0).wrap(true).css_classes(["caption", "dim-label"]).build();
        let left = gtk::Label::builder().xalign(0.0).wrap(true).css_classes(["heading"]).build();
        let top = gtk::Box::new(gtk::Orientation::Vertical, 2);
        top.set_margin_start(14);
        top.set_margin_end(10);
        top.set_margin_top(12);
        top.set_margin_bottom(6);
        top.append(&head);
        top.append(&left);
        let list = gtk::ListBox::new();
        list.add_css_class("navigation-sidebar");
        list.set_widget_name("two-list");
        let side = gtk::Box::new(gtk::Orientation::Vertical, 0);
        side.set_size_request(232, -1);
        side.append(&top);
        side.append(&gtk::ScrolledWindow::builder().child(&list).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build());

        let hb = adw::HeaderBar::new();
        let leave = gtk::Button::builder().child(&adw::ButtonContent::builder().icon_name("go-previous-symbolic").label(t("Notes")).can_shrink(true).build()).tooltip_text(t("Back to Notes")).build();
        leave.set_widget_name("two-back");
        hb.pack_start(&leave);
        let title = adw::WindowTitle::new("", "");
        hb.set_title_widget(Some(&title));
        let all = gtk::Button::new();
        all.set_widget_name("two-keep-all");
        hb.pack_end(&all);
        let body = gtk::Box::new(gtk::Orientation::Vertical, 10);
        body.set_widget_name("two-body");
        crate::ctx::margins(&body, 18);
        let scroll = gtk::ScrolledWindow::builder().child(&adw::Clamp::builder().maximum_size(980).child(&body).build()).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build();
        let b = |words: String, id: &str| {
            let b = gtk::Button::with_label(&words);
            b.set_widget_name(id);
            // (a long name gives way, not the page)
            b.child().and_downcast::<gtk::Label>().inspect(|l| l.set_ellipsize(gtk::pango::EllipsizeMode::End));
            b
        };
        let later = b(t("Not Now"), "two-later");
        let (mine, theirs) = (b(t("All from Your Notes"), "two-mine"), b(t("All from the Other"), "two-theirs"));
        let next = b(String::new(), "two-next");
        next.add_css_class("suggested-action");
        let foot = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        foot.add_css_class("toolbar");
        foot.append(&later);
        let gap = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        gap.set_hexpand(true);
        foot.append(&gap);
        foot.append(&mine);
        foot.append(&theirs);
        foot.append(&next);
        let main = adw::ToolbarView::new();
        main.add_top_bar(&hb);
        main.set_content(Some(&scroll));
        main.add_bottom_bar(&foot);
        main.set_hexpand(true);
        let root = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        root.append(&side);
        root.append(&gtk::Separator::new(gtk::Orientation::Vertical));
        root.append(&main);
        let p = Rc::new(Page { ctx: ctx.clone(), root, side, head, left, list, title, all, body, scroll, next, files: RefCell::default(), at: Cell::new(0), now: RefCell::default(), filling: Cell::new(false), back: Box::new(back), me: RefCell::default() });
        *p.me.borrow_mut() = Rc::downgrade(&p);
        let on = |b: &gtk::Button, f: fn(&Rc<Page>)| {
            let w = Rc::downgrade(&p);
            b.connect_clicked(move |_| {
                if let Some(p) = w.upgrade() {
                    f(&p);
                }
            });
        };
        on(&leave, |p| p.leave());
        on(&later, |p| p.leave());
        on(&mine, |p| p.tick_all((true, false)));
        on(&theirs, |p| p.tick_all((false, true)));
        on(&p.next.clone(), |p| p.go_on());
        on(&p.all.clone(), |p| p.keep_all());
        let w = Rc::downgrade(&p);
        p.list.connect_row_selected(move |_, r| {
            if let (Some(p), Some(r)) = (w.upgrade().filter(|p| !p.filling.get()), r) {
                p.open(r.index() as usize);
            }
        });
        p
    }

    /// Half a screen: the list gives way to what's compared.
    pub fn set_narrow(&self, on: bool) {
        self.side.set_size_request(if on { 170 } else { 232 }, -1);
    }

    fn root_dir(&self) -> PathBuf {
        self.ctx.config.borrow().notes_dir.clone()
    }

    fn colour(&self) -> impl Fn(&str) -> String {
        let c = self.ctx.config.borrow().clone();
        move |id: &str| c.colour(id).map_or(id.to_string(), |c| c.name)
    }

    /// Every file with two copies, as they are now.
    pub fn show(&self) {
        let store = self.ctx.notes();
        let colour = self.colour();
        let files = crate::sync::copies(&self.root_dir()).into_iter().map(|(of, copy)| {
            let mut two = Two { chapter: chapter_of(&store, &of), name: called(&store, &of), of, copy, differ: 0, done: None };
            two.differ = read(&two, &colour).map_or(0, |d| d.0.len());
            two
        });
        *self.files.borrow_mut() = files.collect();
        self.fill_list();
        self.open(0);
    }

    fn left(&self) -> usize {
        self.files.borrow().iter().filter(|f| f.done.is_none()).count()
    }

    fn says(f: &Two) -> String {
        match f.done {
            Some("both") => t("Done: both kept"),
            Some("mine") => t("Done: yours"),
            Some("theirs") => t("Done: the other"),
            Some(_) => t("Done: some of each"),
            None if f.differ == 1 => t("1 difference"),
            None if f.differ == 0 => t("The same on both"),
            None => with("{n} differences", &[("n", &f.differ.to_string())]),
        }
    }

    fn fill_list(&self) {
        self.filling.set(true);
        while let Some(c) = self.list.first_child() {
            self.list.remove(&c);
        }
        for f in self.files.borrow().iter() {
            let words = gtk::Box::new(gtk::Orientation::Vertical, 2);
            words.set_hexpand(true);
            words.append(&gtk::Label::builder().label(&f.name).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["heading"]).build());
            words.append(&gtk::Label::builder().label(Self::says(f)).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["caption", "dim-label"]).build());
            let tick = gtk::Image::from_icon_name("object-select-symbolic");
            tick.set_visible(f.done.is_some());
            let b = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            b.set_margin_top(4);
            b.set_margin_bottom(4);
            b.append(&words);
            b.append(&tick);
            self.list.append(&gtk::ListBoxRow::builder().child(&b).build());
        }
        self.filling.set(false);
        self.say_left();
    }

    fn say_left(&self) {
        let (left, all) = (self.left(), self.files.borrow().len());
        self.left.set_text(&if all == 1 { t("1 chapter or page") } else { with("{left} left of {all}", &[("left", &left.to_string()), ("all", &all.to_string())]) });
        self.head.set_visible(all > 0);
        self.all.set_label(&with("Keep Both for All {n}", &[("n", &left.to_string())]));
        self.all.set_visible(left > 1);
    }

    /// A row's words again, its file done.
    fn mark_done(&self, i: usize) {
        let files = self.files.borrow();
        let Some(words) = self.list.row_at_index(i as i32).and_then(|r| r.child()).and_then(|b| b.first_child()) else { return };
        if let Some(l) = words.last_child().and_downcast::<gtk::Label>() {
            l.set_text(&Self::says(&files[i]));
        }
        words.next_sibling().inspect(|t| t.set_visible(files[i].done.is_some()));
    }

    /// The next one still to do after this.
    fn after(&self, i: usize) -> Option<usize> {
        let f = self.files.borrow();
        (i + 1..f.len()).chain(0..i.min(f.len())).find(|k| f[*k].done.is_none())
    }

    fn open(&self, i: usize) {
        while let Some(c) = self.body.first_child() {
            self.body.remove(&c);
        }
        self.scroll.vadjustment().set_value(0.0);
        self.at.set(i);
        self.now.borrow_mut().clear();
        let Some(two) = self.files.borrow().get(i).cloned() else { return };
        self.filling.set(true);
        self.list.select_row(self.list.row_at_index(i as i32).as_ref());
        self.filling.set(false);
        self.title.set_title(&two.name);
        let words = |s: &str| gtk::Label::builder().label(s).xalign(0.0).wrap(true).css_classes(["dim-label"]).build();
        let next = self.after(i).map(|k| self.files.borrow()[k].name.clone());
        self.next.set_label(&next.map_or(t("Done"), |n| with("Next: {name}", &[("name", &n)])));
        self.next.child().and_downcast::<gtk::Label>().inspect(|l| l.set_ellipsize(gtk::pango::EllipsizeMode::End));
        if two.done.is_some() {
            self.body.append(&words(&Self::says(&two)));
            self.body.append(&words(&t("What you didn’t keep is in Sync, Set aside, in your notes folder.")));
            return;
        }
        let (all, same) = match read(&two, &self.colour()) {
            Ok(x) => x,
            Err(e) => {
                self.body.append(&words(&format!("{} {e}", t("This file can’t be opened here:"))));
                return;
            }
        };
        if same > 0 && two.chapter.is_some() {
            self.body.append(&self.same_ones(&two, same));
        }
        if all.is_empty() {
            self.body.append(&words(&t("They’re the same. The other copy can go to Set aside.")));
        }
        let when = |p: &Path| {
            std::fs::metadata(p).and_then(|m| m.modified()).ok().filter(|_| !crate::clock::is_still()).map(chrono::DateTime::<chrono::Local>::from).map_or(String::new(), |d| {
                let day = match (crate::clock::today() - d.date_naive()).num_days() {
                    0 => t("today"),
                    1 => t("yesterday"),
                    _ => crate::i18n::date(d.date_naive(), crate::i18n::Date::MonthDay),
                };
                format!(", {day} {}", d.format("%-H:%M"))
            })
        };
        let sides = (format!("{}{}", t("In your notes"), when(&two.of)), format!("{}{}", t("The other copy"), when(&two.copy)));
        *self.now.borrow_mut() = all.clone();
        for (k, d) in all.iter().enumerate() {
            self.body.append(&gtk::Label::builder().label(&d.title).xalign(0.0).wrap(true).css_classes(["heading"]).margin_top(6).build());
            self.body.append(&self.pair(k, d, &sides));
        }
        if !all.is_empty() {
            let how = if two.chapter.is_some() { t("Tick one, or both to keep them one under the other. Nothing is lost: what you don’t keep goes to Set aside, in Sync, in your notes folder.") } else { t("Tick one, or both to keep each as a page of its own. Nothing is lost: what you don’t keep goes to Set aside, in Sync, in your notes folder.") };
            self.body.append(&words(&how));
        }
    }

    /// "14 notes are the same on both", and which, when it's opened.
    fn same_ones(&self, two: &Two, same: usize) -> gtk::Box {
        let col = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        row.set_halign(gtk::Align::Center);
        let said = if same == 1 { t("1 note is the same on both") } else { with("{n} notes are the same on both", &[("n", &same.to_string())]) };
        row.append(&gtk::Label::new(Some(&said)));
        let arrow = gtk::Image::from_icon_name("pan-down-symbolic");
        row.append(&arrow);
        let b = gtk::ToggleButton::builder().child(&row).build();
        b.set_widget_name("two-same");
        let list = gtk::Label::builder().xalign(0.0).wrap(true).selectable(true).visible(false).build();
        let two = two.clone();
        let l = list.clone();
        b.connect_toggled(move |b| {
            arrow.set_icon_name(Some(if b.is_active() { "pan-up-symbolic" } else { "pan-down-symbolic" }));
            l.set_visible(b.is_active());
            let Some(r) = two.chapter.as_ref().filter(|_| b.is_active()) else { return };
            let (Ok(x), Ok(y)) = (notes::read_chapter(&two.of, r.chapter), notes::read_chapter(&two.copy, r.chapter)) else { return };
            // (a line of each: they're all in Notes)
            let some = x.all().into_iter().filter(|n| y.of(n.about).iter().any(|o| o.trim() == n.text.trim()));
            l.set_markup(&some.map(|n| {
                let words = crate::note_format::plain_words(&n.text);
                let short: String = words.chars().take(120).collect();
                format!("<b>{}</b>  {}{}", glib::markup_escape_text(&note_about::name(&r.book, r.chapter, n.about)), glib::markup_escape_text(&short), if words.chars().count() > 120 { "…" } else { "" })
            }).collect::<Vec<_>>().join("\n"));
        });
        col.append(&b);
        col.append(&list);
        col
    }

    /// One difference: the two beside each other, a tick on each.
    fn pair(&self, k: usize, d: &Diff, sides: &(String, String)) -> gtk::Box {
        // without Markdown's marks, unless they are what differs
        let read = |s: &str| s.lines().map(as_read).collect::<Vec<_>>().join("\n");
        let (mut here, mut there) = (read(&d.here), read(&d.there));
        if here == there || d.part == Part::Fields {
            (here, there) = (d.here.clone(), d.there.clone());
        }
        let (a, b) = marked(&here, &there, false);
        let col = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        row.set_homogeneous(true);
        let card = |side: usize, text: &str, raw: &str, whose: &str| {
            let c = gtk::CheckButton::builder().child(&gtk::Label::builder().label(whose).xalign(0.0).wrap(true).css_classes(["caption-heading"]).build()).active(true).build();
            c.set_valign(gtk::Align::Start);
            c.set_widget_name(&format!("two-{}-{k}", if side == 0 { "here" } else { "there" }));
            c.update_property(&[gtk::accessible::Property::Label(&format!("{}: {whose}", d.title))]);
            let l = gtk::Label::builder().use_markup(true).label(text).xalign(0.0).yalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).selectable(true).build();
            if raw.is_empty() {
                l.set_text(&t("Nothing here"));
                l.add_css_class("dim-label");
            }
            let b = gtk::Box::new(gtk::Orientation::Vertical, 6);
            b.add_css_class("card");
            b.add_css_class("note-card");
            b.add_css_class("note-now");
            b.append(&c);
            b.append(&l);
            row.append(&b);
            (b, c, l)
        };
        let (x, y) = (card(0, &a, &d.here, &sides.0), card(1, &b, &d.there, &sides.1));
        for (mine, other, side) in [(&x, &y, 0), (&y, &x, 1)] {
            let (w, b, o) = (self.me.borrow().clone(), mine.0.clone(), other.1.downgrade());
            mine.1.connect_toggled(move |c| {
                let on = c.is_active();
                if on { b.add_css_class("note-now") } else { b.remove_css_class("note-now") }
                if let Some(p) = w.upgrade() {
                    if let Some(d) = p.now.borrow_mut().get_mut(k) {
                        if side == 0 { d.keep.0 = on } else { d.keep.1 = on }
                    }
                }
                // one of them is always kept
                if let Some(o) = o.upgrade().filter(|o| !on && !o.is_active()) {
                    o.set_active(true);
                }
            });
        }
        col.append(&row);
        // what was folded, if anything was
        let all = marked(&here, &there, true);
        if all != (a, b) {
            let more = gtk::Button::builder().label(t("Show All of It")).halign(gtk::Align::Start).css_classes(["flat"]).build();
            more.set_widget_name("two-show-all");
            let (l, m) = (x.2.clone(), y.2.clone());
            more.connect_clicked(move |b| {
                l.set_markup(&all.0);
                m.set_markup(&all.1);
                b.set_visible(false);
            });
            col.append(&more);
        }
        col
    }

    fn tick_all(&self, keep: (bool, bool)) {
        for c in all_checks(self.body.upcast_ref()) {
            let on = if c.widget_name().starts_with("two-here") { keep.0 } else { keep.1 };
            if on {
                c.set_active(true);
            }
        }
        for c in all_checks(self.body.upcast_ref()) {
            let on = if c.widget_name().starts_with("two-here") { keep.0 } else { keep.1 };
            c.set_active(on);
        }
    }

    /// Does what's ticked, and on to the next; after the last, back to Notes.
    fn go_on(&self) {
        let i = self.at.get();
        let next = self.after(i);
        if self.files.borrow().get(i).is_some_and(|f| f.done.is_none()) {
            let all = self.now.borrow().clone();
            if !self.finish(i, &all) {
                return;
            }
        }
        match next {
            Some(k) => self.open(k),
            None => self.leave(),
        }
    }

    fn finish(&self, i: usize, all: &[Diff]) -> bool {
        let two = self.files.borrow()[i].clone();
        let links = self.ctx.config.borrow().obsidian_links;
        // written again since it was shown: shown again, not done by halves
        let now = read(&two, &self.colour()).map(|x| x.0).unwrap_or_default();
        let same = now.len() == all.len() && now.iter().zip(all).all(|(a, b)| a.here == b.here && a.there == b.there);
        if !same {
            self.ctx.toast(&t("This was changed just now. Look at it again."));
            self.open(i);
            return false;
        }
        if let Err(e) = settle(&self.root_dir(), &two, all, links) {
            self.ctx.toast(&format!("{} {e}", t("That couldn’t be done:")));
            return false;
        }
        let how = match all {
            a if a.iter().all(|d| d.keep == (true, true)) => "both",
            a if a.iter().all(|d| d.keep == (true, false)) => "mine",
            a if a.iter().all(|d| d.keep == (false, true)) => "theirs",
            _ => "some",
        };
        self.files.borrow_mut()[i].done = Some(how);
        self.mark_done(i);
        self.say_left();
        true
    }

    /// Both of everything that's left.
    fn keep_all(&self) {
        let todo: Vec<usize> = (0..self.files.borrow().len()).filter(|i| self.files.borrow()[*i].done.is_none()).collect();
        for i in todo {
            let two = self.files.borrow()[i].clone();
            let all = match read(&two, &self.colour()) {
                Ok(x) => x.0,
                Err(e) => {
                    // that one waits, the others go on
                    self.ctx.toast(&format!("{}: {e}", two.name));
                    continue;
                }
            };
            self.finish(i, &all);
        }
        if self.left() == 0 {
            self.ctx.toast(&t("Both are kept, everywhere."));
            self.leave();
        } else {
            self.open(self.after(self.at.get()).unwrap_or(0));
        }
    }

    fn leave(&self) {
        let last = self.files.borrow().get(self.at.get()).map(|f| f.of.clone()).filter(|p| p.exists());
        (self.back)(last);
    }
}

fn all_checks(w: &gtk::Widget) -> Vec<gtk::CheckButton> {
    let mut out = vec![];
    let mut c = w.first_child();
    while let Some(x) = c {
        c = x.next_sibling();
        match x.clone().downcast::<gtk::CheckButton>() {
            Ok(b) => out.push(b),
            Err(_) => out.extend(all_checks(&x)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{find_named, gtk_test, label_texts, pump};

    fn chapter(f: impl FnOnce(&mut ChapterNotes)) -> ChapterNotes {
        let mut n = ChapterNotes::default();
        f(&mut n);
        n
    }
    fn john() -> Ref {
        Ref::new("John", 3, 0)
    }
    fn plain(id: &str) -> String {
        id.to_string()
    }

    #[test]
    fn only_what_differs_is_shown_and_each_is_kept_as_ticked() {
        let a = chapter(|n| {
            n.add(About::verse(1), "the same");
            n.add(About::verse(16), "desk");
            n.add(About::Verses(14, 18), "passage, desk");
            n.add(About::Chapter, "only here");
            n.preamble = "mine".into();
            n.highlights.insert(16, "x".into());
        });
        let b = chapter(|n| {
            n.add(About::verse(1), "the same");
            n.add(About::verse(16), "laptop");
            n.add(About::Verses(14, 18), "passage, laptop");
            n.add(About::verse(20), "only there");
            n.preamble = "mine".into();
            n.highlights.insert(17, "y".into());
        });
        let (mut d, same) = diffs(&a, &b, &john(), &plain);
        assert_eq!(d.iter().map(|d| d.title.as_str()).collect::<Vec<_>>(), ["Highlights", "John 3, whole chapter", "John 3:14–18", "John 3:16", "John 3:20"]);
        assert_eq!(same, 1);
        let n = settled(&a, &b, &d);
        assert_eq!((n.notes[&16].as_str(), n.of(About::Verses(14, 18))), ("desk\n\nlaptop", vec!["passage, desk\n\npassage, laptop"]));
        assert_eq!((n.notes[&20].as_str(), n.of(About::Chapter), n.highlights.len(), n.notes[&1].as_str()), ("only there", vec!["only here"], 2, "the same"));
        d.iter_mut().for_each(|d| d.keep = (true, false));
        assert_eq!(settled(&a, &b, &d), a);
        d.iter_mut().for_each(|d| d.keep = (false, true));
        assert_eq!(settled(&a, &b, &d), b);
        d[3].keep = (true, false);
        assert_eq!(settled(&a, &b, &d).notes[&16], "desk");
    }

    #[test]
    fn several_notes_on_the_same_verse_are_matched_by_their_words() {
        let a = chapter(|n| ["one", "two", "three"].iter().for_each(|t| { n.add(About::verse(16), t); }));
        let b = chapter(|n| ["two", "one", "four", "five"].iter().for_each(|t| { n.add(About::verse(16), t); }));
        let (d, same) = diffs(&a, &b, &john(), &plain);
        assert_eq!((same, d.len()), (2, 2));
        assert_eq!((d[0].here.as_str(), d[0].there.as_str(), d[1].there.as_str()), ("three", "four", "five"));
        assert_eq!(settled(&a, &b, &d).of(About::verse(16)), ["one", "two", "three\n\nfour", "five"]);
    }

    #[test]
    fn the_words_that_differ_are_marked_and_the_rest_is_folded() {
        let (a, b) = marked("The gift comes first. Compare Eph 2:8.", "The gift is his Son. Compare Eph 2:8.", false);
        let strip = |s: &str| s.replace(&format!("<span background=\"{}\" bgalpha=\"45%\">", crate::colours::FOUND), "[").replace("</span>", "]");
        assert_eq!((strip(&a).as_str(), strip(&b).as_str()), ("The gift [comes first]. Compare Eph 2:8.", "The gift [is his Son]. Compare Eph 2:8."));
        let long = |w: &str| (0..11).map(|i| format!("line {i}")).chain([w.to_string()]).chain((0..6).map(|i| format!("end {i}"))).collect::<Vec<_>>().join("\n");
        let (a, _) = marked(&long("- who believes"), &long("- whoever believes"), false);
        assert_eq!(a.lines().count(), 5, "{a}");
        assert!(a.contains("… 10 lines the same …") && a.contains("line 10\n") && a.contains("end 0\n") && a.contains("… 5 lines the same …"), "{a}");
        assert!(strip(&a).contains("- [who] believes"), "{a}");
        // Markdown, and marks, are only text here
        assert!(marked("a <b> & c", "a <b> & d", false).0.starts_with("a &lt;b&gt; &amp; "));
        // a very long one, all of it other words: quick, and cut short
        let (x, y) = ("word one\n".repeat(20_000), "other two\n".repeat(20_000));
        let t = std::time::Instant::now();
        let (a, _) = marked(&x, &y, false);
        assert!(t.elapsed().as_secs() < 5, "{:?}", t.elapsed());
        assert_eq!(a.lines().count(), LINES + 1);
    }

    fn file(d: &Path, f: &str, text: &str) -> PathBuf {
        let p = d.join(f);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, text).unwrap();
        p
    }
    /// Every file under a folder, its words together.
    fn everything(d: &Path) -> String {
        std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| if e.path().is_dir() { everything(&e.path()) } else { std::fs::read_to_string(e.path()).unwrap_or_default() }).collect()
    }

    /// The page on a folder of its own, in a window.
    fn page(name: &str, fill: impl FnOnce(&Path)) -> (Rc<Ctx>, Rc<Page>, PathBuf, gtk::Window, Rc<Cell<bool>>) {
        let ctx = crate::testutil::ctx();
        let d = std::env::temp_dir().join(format!("bible-two-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        fill(&d);
        ctx.config.borrow_mut().notes_dir = d.clone();
        let left = Rc::new(Cell::new(false));
        let l = left.clone();
        let p = Page::new(&ctx, move |_| l.set(true));
        let win = crate::testutil::in_window(&p.root);
        p.show();
        pump();
        (ctx, p, d, win, left)
    }

    #[test]
    fn hundreds_of_chapters_and_a_very_long_note_stay_quick() {
        gtk_test(|| {
            let long = |w: &str| format!("## 1:1\n{}{w}\n", "A line that is the same on both computers.\n".repeat(5000));
            let (_ctx, p, d, win, left) = page("many", |d| {
                let st = NotesStore::new(d);
                let books: Vec<String> = bible_core::v11n::kjv().books.iter().flat_map(|b| (1..=b.chapters()).map(|c| st.chapter_path(&b.osis, c)).collect::<Vec<_>>()).take(300).map(|p| p.strip_prefix(d).unwrap().to_string_lossy().into_owned()).collect();
                for (i, f) in books.iter().enumerate() {
                    let c: u16 = f.trim_end_matches(".md").rsplit(' ').next().unwrap().parse().unwrap();
                    let text = |w: &str| if i == 0 { long(w) } else { format!("## {c}:1\nnote {i} from the {w}\n") };
                    file(d, f, &text("desk"));
                    file(d, &f.replace(".md", ".sync-conflict-20261231-101500-ABCDEF7.md"), &text("laptop"));
                }
            });
            assert_eq!(p.files.borrow().len(), 300);
            assert_eq!(p.left.text(), "300 left of 300");
            let t = std::time::Instant::now();
            p.open(0);
            assert!(t.elapsed().as_millis() < 1500, "{:?}", t.elapsed());
            let said = label_texts(p.body.upcast_ref()).join("\n");
            assert!(said.contains("lines the same") && said.lines().count() < 40, "{said}");
            let t = std::time::Instant::now();
            p.keep_all();
            assert!(t.elapsed().as_secs() < 30, "{:?}", t.elapsed());
            assert!(left.get() && crate::sync::copies(&d).is_empty());
            let all = everything(&d.join("Bible"));
            assert!((1..300).all(|i| all.contains(&format!("note {i} from the desk")) && all.contains(&format!("note {i} from the laptop"))));
            win.close();
            let _ = std::fs::remove_dir_all(d);
        });
    }

    #[test]
    fn what_isn_t_ticked_is_set_aside_and_nothing_is_lost() {
        gtk_test(|| {
            let (_ctx, p, d, win, left) = page("ticks", |d| {
                file(d, "Bible/43 John/John 03.md", "## 3:14-18\npassage desk\n\n## 3:16\nfrom the desk\n\n## 3:18\nsame\n");
                file(d, "Bible/43 John/John 03.sync-conflict-20261231-101500-ABCDEF7.md", "## 3:14-18\npassage laptop\n\n## 3:16\nfrom the laptop\n\n## 3:18\nsame\n");
                file(d, "Bible/43 John/John.md", "## Whole book\nbook desk\n");
                file(d, "Bible/43 John/John (1).md", "## Whole book\nbook laptop\n");
                file(d, "Sermon.md", "sermon desk\n");
                file(d, "Sermon (conflicted copy 2026-12-31).md", "sermon laptop\n");
            });
            assert_eq!(p.files.borrow().iter().map(|f| f.name.clone()).collect::<Vec<_>>(), ["John 3", "John, whole book", "Sermon"]);
            let tick = |n: &str| find_named(p.body.upcast_ref(), n).and_downcast::<gtk::CheckButton>().unwrap();
            assert!(find_named(p.body.upcast_ref(), "two-same").is_some());
            tick("two-there-1").set_active(false);
            tick("two-here-0").set_active(false);
            // the last tick can't go: the other comes on
            tick("two-there-0").set_active(false);
            assert!(tick("two-here-0").is_active());
            tick("two-there-0").set_active(true);
            tick("two-here-0").set_active(false);
            p.go_on();
            let n = notes::read_chapter(&d.join("Bible/43 John/John 03.md"), 3).unwrap();
            assert_eq!((n.of(About::Verses(14, 18)), n.notes[&16].as_str(), n.notes[&18].as_str()), (vec!["passage laptop"], "from the desk", "same"));
            let aside = everything(&d.join("Sync/Set aside"));
            assert!(aside.contains("passage desk") && aside.contains("from the laptop"), "{aside}");
            assert_eq!(p.left.text(), "2 left of 3");
            assert!(p.list.row_at_index(0).is_some_and(|r| label_texts(r.upcast_ref()).contains(&"Done: some of each".to_string())));
            // the whole book's: both, one under the other
            assert_eq!(p.at.get(), 1);
            p.go_on();
            assert_eq!(notes::read_chapter(&d.join("Bible/43 John/John.md"), 0).unwrap().of(About::Book), ["book desk\n\nbook laptop"]);
            // a page of your own: the other's, and this one's set aside
            p.tick_all((false, true));
            p.go_on();
            assert!(left.get());
            assert_eq!(std::fs::read_to_string(d.join("Sermon.md")).unwrap(), "sermon laptop\n");
            assert!(everything(&d.join("Sync/Set aside")).contains("sermon desk"));
            assert!(crate::sync::copies(&d).is_empty());
            win.close();
            let _ = std::fs::remove_dir_all(d);
        });
    }

    #[test]
    fn written_again_while_it_s_looked_at_it_s_shown_again() {
        gtk_test(|| {
            let (_ctx, p, d, win, left) = page("again", |d| {
                file(d, "Bible/43 John/John 03.md", "## 3:16\ndesk\n");
                file(d, "Bible/43 John/John 03 (1).md", "## 3:16\nlaptop\n");
            });
            p.tick_all((false, true));
            file(&d, "Bible/43 John/John 03.md", "## 3:16\ndesk, and an hour's work\n");
            p.go_on();
            assert!(!left.get() && !crate::sync::copies(&d).is_empty());
            assert!(label_texts(p.body.upcast_ref()).join("").contains("an hour's work"));
            win.close();
            let _ = std::fs::remove_dir_all(d);
        });
    }
}
