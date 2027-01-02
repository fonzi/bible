//! Notes on paper, or as a PDF: one note, all of a study's, or everything on a
//! book, with the verses they're on, their highlights and larger type as you
//! choose. The same pages are drawn beside the choices, on the printer and in
//! the PDF (GTK's own printing: nothing leaves the computer unless you print).

use crate::ctx::Ctx;
use crate::i18n::{t, with};
use crate::note_about::At;
use adw::prelude::*;
use bible_core::notes::{About, ChapterNotes};
use gtk::{cairo, pango};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// One note: on the text, or a file of its own (a study's).
#[derive(Debug, Clone, PartialEq)]
pub enum One {
    OnText(At),
    File(PathBuf),
}

/// Where Print was pressed: what there is to choose from.
#[derive(Debug, Clone, Default)]
pub struct From {
    pub note: Option<One>,
    pub study: Option<String>,
    pub book: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum What {
    #[default]
    Note,
    Study,
    Book,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct With {
    verses: bool,
    colours: bool,
    larger: bool,
}

/// What's on the paper, from the top.
#[derive(Debug, Clone, PartialEq)]
enum Piece {
    Title(String),
    Head(String),
    /// the text a note is on, as markup
    Verses(String),
    /// a note, as markup
    Words(String),
}

/// A note's markup for paper: nothing there can be pressed.
fn on_paper(note: &str) -> String {
    let m = crate::note_format::markup(note.trim());
    let mut out = String::new();
    let mut rest = m.as_str();
    while let Some(i) = rest.find("<a href=") {
        out.push_str(&rest[..i]);
        rest = rest[i..].find('>').map_or("", |e| &rest[i + e + 1..]);
    }
    out.push_str(rest);
    out.replace("</a>", "")
}

/// The verses a note is on, with their highlights if they're wanted. (Not a
/// whole chapter's or book's: that's the Bible itself.)
fn verses(ctx: &Ctx, n: &ChapterNotes, at: &At, colours: bool) -> Option<String> {
    let About::Verses(from, to) = at.about else { return None };
    let m = ctx.bible()?;
    let cfg = ctx.config.borrow();
    let mut out: Vec<String> = vec![];
    for v in from..=to {
        let Some(plain) = m.verse_plain(&at.book, at.chapter, v).filter(|t| !t.trim().is_empty()) else { continue };
        let plain = plain.trim();
        let safe = |s: &str| gtk::glib::markup_escape_text(s).to_string();
        let on = |s: &str, id: &str| match cfg.colour(id) {
            Some(c) => format!("<span background=\"{}\" bgalpha=\"45%\">{}</span>", c.hex, safe(s)),
            None => safe(s),
        };
        let words = match n.highlights.get(&v) {
            Some(id) if colours => on(plain, id),
            _ if colours => {
                // (found by their words: another Bible has them elsewhere)
                let mut parts: Vec<(usize, usize, &str)> = n.ranges_for(v).filter(|r| !r.text.is_empty()).filter_map(|r| plain.find(&r.text).map(|i| (i, i + r.text.len(), r.color.as_str()))).collect();
                parts.sort();
                let (mut s, mut done) = (String::new(), 0);
                for (a, b, id) in parts.into_iter() {
                    if a >= done {
                        s.push_str(&safe(&plain[done..a]));
                        s.push_str(&on(&plain[a..b], id));
                        done = b;
                    }
                }
                s + &safe(&plain[done..])
            }
            _ => safe(plain),
        };
        out.push(if to > from { format!("<span size=\"small\">{v}</span>\u{2009}{words}") } else { words });
    }
    (!out.is_empty()).then(|| out.join(" "))
}

/// A note on the text, under its name.
fn on_text(ctx: &Ctx, n: &ChapterNotes, at: &At, text: &str, w: With, out: &mut Vec<Piece>) {
    out.push(Piece::Head(at.name()));
    if let Some(v) = w.verses.then(|| verses(ctx, n, at, w.colours)).flatten() {
        out.push(Piece::Verses(v));
    }
    out.push(Piece::Words(on_paper(text)));
}

/// A chapter's notes in order, each with its place.
pub fn notes_in(n: &ChapterNotes, book: &str, chapter: u16) -> Vec<(At, String)> {
    let mut nth = std::collections::HashMap::new();
    n.all()
        .into_iter()
        .map(|x| {
            let i = nth.entry(x.about).or_insert(0);
            *i += 1;
            (At::new(book, chapter, x.about, *i - 1), x.text)
        })
        .collect()
}

fn pieces(ctx: &Ctx, from: &From, what: What, w: With) -> Vec<Piece> {
    let store = ctx.notes();
    let mut out = vec![];
    match what {
        What::Note => match &from.note {
            Some(One::OnText(at)) => {
                let n = store.load(&at.book, at.file());
                if let Some(text) = n.of(at.about).get(at.nth) {
                    on_text(ctx, &n, at, text, w, &mut out);
                }
            }
            Some(One::File(p)) => {
                let text = bible_core::notes::read_text(p).ok().flatten().unwrap_or_default();
                let (title, body) = crate::note_about::titled(p, &text);
                out.extend([Piece::Title(title), Piece::Words(on_paper(&body))]);
            }
            None => {}
        },
        What::Study => {
            let Some(s) = &from.study else { return out };
            let dir = ctx.config.borrow().notes_dir.clone();
            out.push(Piece::Title(s.clone()));
            for o in crate::study_notes::own(&dir, s) {
                out.extend([Piece::Head(o.title), Piece::Words(on_paper(&o.text))]);
            }
            for (at, text) in crate::study_notes::on_its_text(&store, &dir, s) {
                on_text(ctx, &store.load(&at.book, at.file()), &at, &text, w, &mut out);
            }
        }
        What::Book => {
            let Some(b) = &from.book else { return out };
            out.push(Piece::Title(bible_core::Ref::new(b, 1, 0).book_name()));
            for (n, at, text) in on_book(ctx, b) {
                on_text(ctx, &n, &at, &text, w, &mut out);
            }
        }
    }
    out.retain(|p| !matches!(p, Piece::Words(t) if t.trim().is_empty()));
    out
}

/// Everything written on a book: on the whole of it, then chapter by chapter.
fn on_book(ctx: &Ctx, book: &str) -> Vec<(Rc<ChapterNotes>, At, String)> {
    let store = ctx.notes();
    let last = bible_core::v11n::kjv().book(book).map_or(1, |b| b.chapters());
    let mut out = vec![];
    for c in 0..=last {
        let n = Rc::new(store.load(book, c));
        // (what's written over the verses in a file of your own making too)
        if !n.preamble.trim().is_empty() {
            out.push((n.clone(), At::new(book, c, if c == 0 { About::Book } else { About::Chapter }, 0), n.preamble.clone()));
        }
        out.extend(notes_in(&n, book, c).into_iter().map(|(at, t)| (n.clone(), at, t)));
    }
    out
}

/// How many notes there are of each.
fn count(ctx: &Ctx, from: &From, what: What) -> usize {
    match what {
        What::Note => from.note.is_some() as usize,
        What::Study => from.study.as_ref().map_or(0, |s| {
            let dir = ctx.config.borrow().notes_dir.clone();
            crate::study_notes::own(&dir, s).len() + crate::study_notes::on_its_text(&ctx.notes(), &dir, s).len()
        }),
        What::Book => from.book.as_ref().map_or(0, |b| on_book(ctx, b).len()),
    }
}

const SERIF: &str = "Literata, Source Serif 4, Noto Serif, DejaVu Serif, Serif";
/// Room round the page, in points (72 to an inch).
const EDGE: f64 = 56.0;

/// A line of text and where it goes: points from the paper's top left.
struct Line {
    x: f64,
    /// where the letters stand
    base: f64,
    line: pango::LayoutLine,
    /// the bar beside a verse: its top and its height
    bar: Option<(f64, f64)>,
}

/// Lays the pieces on pages of this size. Text is measured by itself, not by
/// the screen or the printer, so the pages are the same on both.
fn lay(all: &[Piece], (w, h): (f64, f64), larger: bool) -> Vec<Vec<Line>> {
    let c = pangocairo::FontMap::default().create_context();
    pangocairo::functions::context_set_resolution(&c, 72.0);
    let mut o = cairo::FontOptions::new().unwrap();
    o.set_hint_metrics(cairo::HintMetrics::Off);
    o.set_hint_style(cairo::HintStyle::None);
    pangocairo::functions::context_set_font_options(&c, Some(&o));
    let size = if larger { 15.0 } else { 11.0 };
    let bottom = h - EDGE - 24.0;
    let mut pages: Vec<Vec<Line>> = vec![vec![]];
    let mut y = EDGE;
    for (i, p) in all.iter().enumerate() {
        let (text, k, bold, indent, over) = match p {
            Piece::Title(s) => (gtk::glib::markup_escape_text(s).to_string(), 1.6, true, 0.0, 0.0),
            Piece::Head(s) => (gtk::glib::markup_escape_text(s).to_string(), 1.15, true, 0.0, 1.3),
            Piece::Verses(s) => (s.clone(), 1.0, false, 14.0, 0.5),
            Piece::Words(s) => (s.clone(), 1.0, false, 0.0, 0.5),
        };
        let l = pango::Layout::new(&c);
        let mut f = pango::FontDescription::from_string(SERIF);
        f.set_absolute_size(size * k * pango::SCALE as f64);
        f.set_weight(if bold { pango::Weight::Bold } else { pango::Weight::Normal });
        l.set_font_description(Some(&f));
        l.set_width(((w - 2.0 * EDGE - indent) * pango::SCALE as f64) as i32);
        l.set_wrap(pango::WrapMode::WordChar);
        l.set_line_spacing(1.3);
        l.set_markup(&text);
        if y > EDGE {
            y += size * over;
        }
        // a heading stays with what it's over: three lines of that at least
        let keep = if bold { size * 1.3 * 3.5 } else { 0.0 };
        let mut it = l.iter();
        loop {
            let (_, r) = it.line_extents();
            let (top, tall) = (r.y() as f64 / pango::SCALE as f64, r.height() as f64 / pango::SCALE as f64);
            let base = it.baseline() as f64 / pango::SCALE as f64 - top;
            if y + tall + keep > bottom && y > EDGE {
                pages.push(vec![]);
                y = EDGE;
            }
            if let Some(line) = it.line_readonly() {
                pages.last_mut().unwrap().push(Line { x: EDGE + indent, base: y + base, line, bar: matches!(all[i], Piece::Verses(_)).then_some((y, tall)) });
            }
            y += tall;
            if !it.next_line() {
                break;
            }
        }
    }
    pages
}

/// Draws one page. `foot` is the Bible the verses are from, or "".
fn draw(cr: &cairo::Context, pages: &[Vec<Line>], i: usize, (w, h): (f64, f64), foot: &str) {
    let ink = |cr: &cairo::Context, k: f64| {
        let (r, g, b) = crate::colours::INK;
        cr.set_source_rgba(r, g, b, k);
    };
    let Some(page) = pages.get(i) else { return };
    for l in page {
        if let Some((top, tall)) = l.bar {
            ink(cr, 0.4);
            cr.rectangle(EDGE, top, 2.0, tall);
            let _ = cr.fill();
        }
        ink(cr, 1.0);
        cr.move_to(l.x, l.base);
        pangocairo::functions::show_layout_line(cr, &l.line);
    }
    let small = |text: &str| {
        let l = pangocairo::functions::create_layout(cr);
        let mut f = pango::FontDescription::from_string(SERIF);
        f.set_absolute_size(9.0 * pango::SCALE as f64);
        l.set_font_description(Some(&f));
        l.set_text(text);
        l
    };
    ink(cr, 0.7);
    cr.move_to(EDGE, h - EDGE);
    pangocairo::functions::show_layout(cr, &small(foot));
    let n = small(&with("{n} of {all}", &[("n", &(i + 1).to_string()), ("all", &pages.len().to_string())]));
    cr.move_to(w - EDGE - n.pixel_size().0 as f64, h - EDGE);
    pangocairo::functions::show_layout(cr, &n);
}

/// Has GTK print them, or write them to `pdf`.
fn run(all: Vec<Piece>, larger: bool, foot: String, name: &str, pdf: Option<&Path>, over: Option<&gtk::Window>) -> Result<(), String> {
    let op = gtk::PrintOperation::new();
    op.set_unit(gtk::Unit::Points);
    op.set_use_full_page(true);
    op.set_job_name(name);
    op.set_embed_page_setup(true);
    let pages = Rc::new(RefCell::new(vec![]));
    let p = pages.clone();
    op.connect_begin_print(move |op, c| {
        *p.borrow_mut() = lay(&all, (c.width(), c.height()), larger);
        op.set_n_pages(p.borrow().len() as i32);
    });
    op.connect_draw_page(move |_, c, i| draw(&c.cairo_context(), &pages.borrow(), i as usize, (c.width(), c.height()), &foot));
    let how = match pdf {
        Some(f) => {
            op.set_export_filename(f);
            gtk::PrintOperationAction::Export
        }
        None => gtk::PrintOperationAction::PrintDialog,
    };
    op.run(how, over).map(|_| ()).map_err(|e| e.message().to_string())
}

/// The paper this computer prints on, in points.
fn paper() -> (f64, f64) {
    let s = gtk::PageSetup::new();
    (s.paper_width(gtk::Unit::Points), s.paper_height(gtk::Unit::Points))
}

struct Asked {
    ctx: Rc<Ctx>,
    from: From,
    what: Cell<What>,
    with: Cell<With>,
    page: Cell<usize>,
    pages: RefCell<Vec<Vec<Line>>>,
    sheet: gtk::DrawingArea,
    turn: gtk::Box,
    at: gtk::Label,
    colours: adw::SwitchRow,
}

impl Asked {
    fn foot(&self) -> String {
        let some = self.with.get().verses && pieces(&self.ctx, &self.from, self.what.get(), self.with.get()).iter().any(|p| matches!(p, Piece::Verses(_)));
        self.ctx.bible().filter(|_| some).map(|m| self.ctx.plain_name(&m.name)).unwrap_or_default()
    }

    fn fill(&self) {
        *self.pages.borrow_mut() = lay(&pieces(&self.ctx, &self.from, self.what.get(), self.with.get()), paper(), self.with.get().larger);
        self.colours.set_sensitive(self.with.get().verses);
        self.show(0);
    }

    fn show(&self, i: usize) {
        let n = self.pages.borrow().len();
        self.page.set(i.min(n - 1));
        self.turn.set_visible(n > 1);
        self.at.set_text(&with("{n} of {all}", &[("n", &(self.page.get() + 1).to_string()), ("all", &n.to_string())]));
        self.sheet.queue_draw();
    }

    /// The name of what's printed: the job's, and the PDF's.
    fn name(&self) -> String {
        match (self.what.get(), &self.from) {
            (What::Note, From { note: Some(One::OnText(at)), .. }) => at.name(),
            (What::Note, From { note: Some(One::File(p)), .. }) => p.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
            (What::Study, From { study: Some(s), .. }) => s.clone(),
            (_, From { book: Some(b), .. }) => bible_core::Ref::new(b, 1, 0).book_name(),
            _ => t("Notes"),
        }
    }

    fn go(&self, pdf: Option<&Path>, over: Option<&gtk::Window>) -> bool {
        let w = self.with.get();
        let done = run(pieces(&self.ctx, &self.from, self.what.get(), w), w.larger, self.foot(), &self.name(), pdf, over);
        if let Err(e) = &done {
            self.ctx.toast(&format!("{} {e}", t("That couldn’t be done:")));
        }
        done.is_ok()
    }
}

/// "Print Notes": the page as it will be, and what to have on it.
pub fn open(ctx: &Rc<Ctx>, from: From) -> adw::Dialog {
    let sheet = gtk::DrawingArea::builder().hexpand(true).vexpand(true).content_width(300).build();
    sheet.set_widget_name("print-page");
    sheet.update_property(&[gtk::accessible::Property::Label(&t("The page as it will be printed"))]);
    let turn = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    turn.set_halign(gtk::Align::Center);
    turn.set_margin_bottom(10);
    let arrow = |icon: &str, says: &str| {
        let b = gtk::Button::builder().icon_name(icon).tooltip_text(says).css_classes(["flat", "circular"]).build();
        b.update_property(&[gtk::accessible::Property::Label(says)]);
        b
    };
    let (back, on) = (arrow("go-previous-symbolic", &t("Previous page")), arrow("go-next-symbolic", &t("Next page")));
    let at = gtk::Label::builder().css_classes(["numeric"]).build();
    turn.append(&back);
    turn.append(&at);
    turn.append(&on);
    let left = gtk::Box::new(gtk::Orientation::Vertical, 0);
    left.add_css_class("print-desk");
    left.append(&sheet);
    left.append(&turn);

    let side = gtk::Box::new(gtk::Orientation::Vertical, 12);
    crate::ctx::margins(&side, 20);
    let head = |s: &str| gtk::Label::builder().label(s).xalign(0.0).css_classes(["heading"]).build();
    side.append(&head(&t("What to print")));
    let colours = adw::SwitchRow::builder().title(t("Highlights, in colour")).build();
    colours.set_widget_name("print-colours");
    let a = Rc::new(Asked { ctx: ctx.clone(), from, what: Cell::default(), with: Cell::new(With { verses: true, ..With::default() }), page: Cell::new(0), pages: RefCell::default(), sheet: sheet.clone(), turn, at, colours: colours.clone() });
    let mut group: Option<gtk::CheckButton> = None;
    let many = |n: usize| if n == 1 { t("1 note") } else { with("{n} notes", &[("n", &n.to_string())]) };
    let choices = [
        (What::Note, "print-note", t("This note"), a.from.note.as_ref().map(|_| Asked::name(&a))),
        (What::Study, "print-study", t("All of this study’s notes"), a.from.study.as_ref().map(|_| many(count(ctx, &a.from, What::Study)))),
        (What::Book, "print-book", a.from.book.as_ref().map(|b| with("Everything I’ve written on {book}", &[("book", &bible_core::Ref::new(b, 1, 0).book_name())])).unwrap_or_default(), a.from.book.as_ref().map(|_| many(count(ctx, &a.from, What::Book)))),
    ];
    for (what, id, title, sub) in choices {
        let Some(sub) = sub else { continue };
        // (a note not written yet, a book with nothing on it)
        if pieces(ctx, &a.from, what, With::default()).iter().all(|p| matches!(p, Piece::Title(_))) {
            continue;
        }
        let words = gtk::Box::new(gtk::Orientation::Vertical, 1);
        words.set_margin_start(6);
        words.append(&gtk::Label::builder().label(&title).xalign(0.0).wrap(true).css_classes(["heading"]).build());
        words.append(&gtk::Label::builder().label(&sub).xalign(0.0).wrap(true).css_classes(["caption", "dim-label"]).build());
        let b = gtk::CheckButton::builder().child(&words).build();
        b.set_widget_name(id);
        b.update_property(&[gtk::accessible::Property::Label(&format!("{title}, {sub}"))]);
        b.set_group(group.as_ref());
        let w = Rc::downgrade(&a);
        b.connect_toggled(move |b| {
            if let Some(a) = w.upgrade().filter(|_| b.is_active()) {
                a.what.set(what);
                a.fill();
            }
        });
        side.append(&b);
        if group.is_none() {
            a.what.set(what);
            b.set_active(true);
            group = Some(b);
        }
    }
    if group.is_none() {
        side.append(&gtk::Label::builder().label(t("There’s nothing written here yet.")).xalign(0.0).wrap(true).css_classes(["dim-label"]).build());
    }
    let sep = gtk::Separator::new(gtk::Orientation::Horizontal);
    side.append(&sep);
    side.append(&head(&t("With them")));
    let verses = adw::SwitchRow::builder().title(t("The verses each note is on")).active(true).build();
    verses.set_widget_name("print-verses");
    let larger = adw::SwitchRow::builder().title(t("Larger type")).build();
    larger.set_widget_name("print-larger");
    let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["boxed-list"]).build();
    for (r, set) in [(&verses, (|w, on| w.verses = on) as fn(&mut With, bool)), (&colours, |w, on| w.colours = on), (&larger, |w, on| w.larger = on)] {
        list.append(r);
        let w = Rc::downgrade(&a);
        r.connect_active_notify(move |r| {
            if let Some(a) = w.upgrade() {
                let mut now = a.with.get();
                set(&mut now, r.is_active());
                a.with.set(now);
                a.fill();
            }
        });
    }
    side.append(&list);
    let pdf = gtk::Button::with_label(&t("Save as PDF"));
    pdf.set_widget_name("print-pdf");
    let print = gtk::Button::with_label(&t("Print…"));
    print.set_widget_name("print-go");
    print.add_css_class("suggested-action");
    let ends = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    ends.set_halign(gtk::Align::End);
    crate::ctx::margins(&ends, 16);
    ends.append(&pdf);
    ends.append(&print);
    for b in [&pdf, &print] {
        b.set_sensitive(group.is_some());
    }
    let scroll = gtk::ScrolledWindow::builder().child(&side).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build();
    let right = gtk::Box::new(gtk::Orientation::Vertical, 0);
    right.set_size_request(340, -1);
    right.append(&scroll);
    right.append(&ends);
    let both = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    both.append(&left);
    both.append(&right);
    let tv = adw::ToolbarView::new();
    tv.add_top_bar(&adw::HeaderBar::new());
    tv.set_content(Some(&both));
    let d = adw::Dialog::builder().title(t("Print Notes")).content_width(1040).content_height(760).child(&tv).build();
    d.set_widget_name("print-notes");

    let w = Rc::downgrade(&a);
    sheet.set_draw_func(move |_, cr, width, height| {
        let Some(a) = w.upgrade() else { return };
        let (w, h) = paper();
        let (width, height) = (width as f64, height as f64);
        let k = ((width - 48.0) / w).min((height - 48.0) / h).max(0.05);
        cr.translate(((width - w * k) / 2.0).round(), ((height - h * k) / 2.0).round());
        cr.scale(k, k);
        let (r, g, b) = crate::colours::PAPER;
        cr.set_source_rgb(r, g, b);
        cr.rectangle(0.0, 0.0, w, h);
        let _ = cr.fill();
        draw(cr, &a.pages.borrow(), a.page.get(), (w, h), &a.foot());
    });
    for (b, by) in [(&back, -1isize), (&on, 1)] {
        let w = Rc::downgrade(&a);
        b.connect_clicked(move |_| {
            if let Some(a) = w.upgrade() {
                a.show(a.page.get().saturating_add_signed(by));
            }
        });
    }
    let (w, dd) = (Rc::downgrade(&a), d.downgrade());
    print.connect_clicked(move |b| {
        let over = b.root().and_downcast::<gtk::Window>();
        if w.upgrade().is_some_and(|a| a.go(None, over.as_ref())) {
            if let Some(d) = dd.upgrade() {
                d.close();
            }
        }
    });
    let (w, dd) = (Rc::downgrade(&a), d.downgrade());
    pdf.connect_clicked(move |b| {
        let Some(a) = w.upgrade() else { return };
        let over = b.root().and_downcast::<gtk::Window>();
        let f = gtk::FileDialog::builder().title(t("Save as PDF")).initial_name(format!("{}.pdf", bible_import::write::file_name(&a.name()))).build();
        let (o, dd) = (over.clone(), dd.clone());
        f.save(over.as_ref(), gtk::gio::Cancellable::NONE, move |r| {
            let Some(p) = r.ok().and_then(|f| f.path()) else { return };
            if a.go(Some(&p), o.as_ref()) {
                let (c, name) = (a.ctx.clone(), p.file_name().unwrap_or_default().to_string_lossy().into_owned());
                a.ctx.toast_action(&format!("{} {name}", t("Saved")), &t("Open"), move || c.launch(&p));
                if let Some(d) = dd.upgrade() {
                    d.close();
                }
            }
        });
    });
    a.fill();
    // the choices live as long as the dialog
    let keep = RefCell::new(Some(a));
    d.connect_closed(move |_| {
        keep.take();
    });
    d.present(ctx.window.get());
    d
}

#[cfg(test)]
mod tests {
    use super::*;
    use bible_core::notes::RangeHighlight;

    /// A notes folder of its own, with a study.
    fn some(name: &str) -> (Rc<Ctx>, PathBuf) {
        let ctx = crate::testutil::ctx_with_books();
        let d = std::env::temp_dir().join(format!("bible-print-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        ctx.config.borrow_mut().notes_dir = d.clone();
        let st = ctx.notes();
        st.update("John", 3, |n| {
            n.add(About::verse(16), "The **gift** comes first. Compare Eph 2:8.");
            n.add(About::Verses(14, 15), "The lifted serpent");
            n.add(About::Chapter, "He comes by night");
        })
        .unwrap();
        st.update("John", 4, |n| { n.add(About::verse(7), "at the well"); }).unwrap();
        st.update("John", 0, |n| { n.add(About::Book, "signs & wonders"); }).unwrap();
        let tab = crate::tabs::Tab { book: "John".into(), chapter: 3, ..Default::default() };
        crate::studies::save(&d, &crate::studies::Study { name: "Born".into(), tabs: vec![tab], ..Default::default() }).unwrap();
        crate::study_notes::save(&mut crate::study_notes::new(&d, "Born"), "Again?", "See John 3:3").unwrap();
        (ctx, d)
    }

    fn heads(p: &[Piece]) -> Vec<&str> {
        p.iter().filter_map(|p| match p { Piece::Title(s) | Piece::Head(s) => Some(s.as_str()), _ => None }).collect()
    }

    #[test]
    fn each_choice_has_its_notes_and_no_others() {
        crate::testutil::gtk_test(|| {
            let (ctx, d) = some("choice");
            let from = From { note: Some(One::OnText(At::new("John", 3, About::verse(16), 0))), study: Some("Born".into()), book: Some("John".into()) };
            let plain = With::default();
            assert_eq!(heads(&pieces(&ctx, &from, What::Note, plain)), ["John 3:16"]);
            assert_eq!(heads(&pieces(&ctx, &from, What::Study, plain)), ["Born", "Again?", "John 3, whole chapter", "John 3:14–15", "John 3:16"]);
            assert_eq!(heads(&pieces(&ctx, &from, What::Book, plain)), ["John", "John, whole book", "John 3, whole chapter", "John 3:14–15", "John 3:16", "John 4:7"]);
            assert_eq!((count(&ctx, &from, What::Study), count(&ctx, &from, What::Book)), (4, 5));
            let words = pieces(&ctx, &from, What::Note, plain);
            assert_eq!(words[1], Piece::Words("The <b>gift</b> comes first. Compare Eph 2:8.".into()), "nothing to press on paper");
            let _ = std::fs::remove_dir_all(d);
        });
    }

    #[test]
    fn the_verses_and_their_highlights_come_when_asked_for() {
        crate::testutil::gtk_test(|| {
            let (ctx, d) = some("verses");
            let Some(m) = ctx.bible() else { return };
            let id = ctx.config.borrow().palette[0].id.clone();
            let first = m.verse_plain("John", 3, 14).unwrap();
            let word = first.split_whitespace().nth(2).unwrap().to_string();
            ctx.notes().update("John", 3, |n| {
                n.highlights.insert(16, id.clone());
                n.add_range(RangeHighlight { verse: 14, from: 0, to: 4, color: id.clone(), text: word.clone() });
            }).unwrap();
            let from = From { study: Some("Born".into()), ..From::default() };
            let said = |w: With| pieces(&ctx, &from, What::Study, w).into_iter().filter_map(|p| match p { Piece::Verses(s) => Some(s), _ => None }).collect::<Vec<_>>();
            assert!(said(With::default()).is_empty());
            let v = said(With { verses: true, ..With::default() });
            assert_eq!(v.len(), 2, "on the passage and the verse, not the whole chapter");
            assert!(v[0].contains(&word) && !v[0].contains("background"), "{}", v[0]);
            let v = said(With { verses: true, colours: true, larger: false });
            assert!(v[0].contains(&format!("bgalpha=\"45%\">{word}</span>")), "{}", v[0]);
            assert!(v[1].starts_with("<span background"), "{}", v[1]);
            let _ = std::fs::remove_dir_all(d);
        });
    }

    #[test]
    fn a_long_note_goes_on_over_the_pages_and_nothing_falls_off() {
        crate::testutil::gtk_test(|| {
            let long = vec!["A line of it, and a few more words to fill the line.\n"; 300].concat();
            let all = [Piece::Title("T".into()), Piece::Words(long), Piece::Head("Last".into()), Piece::Words("end".into())];
            let size = (595.0, 842.0);
            let pages = lay(&all, size, false);
            assert!(pages.len() > 4 && lay(&all, size, true).len() > pages.len(), "larger type takes more paper");
            for p in &pages {
                assert!(p.iter().all(|l| l.base > EDGE && l.base < size.1 - EDGE - 20.0) && !p.is_empty());
            }
            assert!(pages.iter().map(Vec::len).sum::<usize>() >= 303);
            // a heading is never the last thing on a page
            for n in 30..60 {
                let p = lay(&[Piece::Words("x\n".repeat(n) + "x"), Piece::Head("H".into()), Piece::Words("a\nb\nc".into())], size, false);
                let last = p.last().unwrap();
                assert!(last.len() >= 4, "{n}: {}", last.len());
            }
        });
    }

    #[test]
    fn a_pdf_is_written_with_no_printer_and_no_question() {
        crate::testutil::gtk_test(|| {
            let (ctx, d) = some("pdf");
            let from = From { book: Some("John".into()), ..From::default() };
            let f = d.join("John.pdf");
            run(pieces(&ctx, &from, What::Book, With { verses: true, colours: true, larger: true }), true, "King James Version".into(), "John", Some(&f), None).unwrap();
            let b = std::fs::read(&f).unwrap();
            assert!(b.starts_with(b"%PDF") && b.len() > 2000, "{} bytes", b.len());
            assert!(run(vec![Piece::Title("x".into())], false, String::new(), "x", Some(&d.join("no/such/x.pdf")), None).is_err() || !d.join("no/such/x.pdf").exists());
            let _ = std::fs::remove_dir_all(d);
        });
    }
}
