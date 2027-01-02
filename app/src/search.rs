//! Search the text of an installed Bible, by phrase or Strong's number.

use crate::i18n::{t, with};
use crate::ctx::{page, Ctx, Section};
use adw::prelude::*;
use bible_core::Ref;
use bible_sword::Kind;
use gtk::{gio, glib};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

pub struct Search {
    ctx: Rc<Ctx>,
    root: adw::ToolbarView,
    entry: gtk::SearchEntry,
    tips: gtk::Box,
    dd: gtk::DropDown,
    names: RefCell<Vec<String>>,
    results: gtk::ListBox,
    status: gtk::Label,
    /// with nothing found: the other Bibles to look in
    others: gtk::FlowBox,
    people: gtk::ListBox,
    /// your own notes that have it
    notes: gtk::ListBox,
    /// goes up with each page shown: rows still coming for another stop
    drawn: Cell<u32>,
    filling: Cell<bool>,
    me: RefCell<std::rc::Weak<Search>>,
    bar: gtk::ProgressBar,
    gen: Cell<u64>,
    /// every verse found, shown a page at a time
    hits: RefCell<Vec<(Ref, String)>>,
    query: RefCell<(String, String)>,
    /// the Bible (by its module's name) the results are from
    found_in: RefCell<String>,
    /// nothing had the phrase: these have its words
    by_words: Cell<bool>,
    /// it was asked for in quotes: whole words only
    exact: Cell<bool>,
    /// the other Bibles that do say it, and in how many verses
    elsewhere: RefCell<Vec<(String, usize)>>,
    /// the Bible being read when this page was last shown
    reading: RefCell<String>,
    page: Cell<usize>,
    scroll: gtk::ScrolledWindow,
    /// Previous, "Page 2 of 5", Next: above and below the results
    pagers: [(gtk::Box, gtk::Button, gtk::Label, gtk::Button); 2],
}

/// "light" in quotes, straight or curly: what's between them, meant as a
/// whole word (or phrase).
fn quoted(q: &str) -> Option<&str> {
    let q = q.trim();
    let inner = q.strip_prefix(['"', '“', '”', '„'])?.strip_suffix(['"', '”', '“'])?.trim();
    (!inner.is_empty()).then_some(inner)
}

/// Where `q` stands as whole words in `text` (both in small letters).
fn whole(text: &str, q: &str) -> Option<usize> {
    // (Chinese, Japanese and Thai put no spaces between words: any place will do)
    let spaced = |c: char| !matches!(c as u32, 0x0E00..=0x0EFF | 0x1000..=0x109F | 0x1780..=0x17FF | 0x2E80..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x3FFFF);
    let letter = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() && spaced(c));
    text.match_indices(q).map(|(i, _)| i).find(|i| !letter(text[..*i].chars().next_back()) && !letter(text[i + q.len()..].chars().next()))
}

/// A verse with the words looked for marked, everywhere they stand in it.
fn mark_all(text: &str, lower: &str, q: &str, exact: bool) -> String {
    let (mut out, mut from) = (String::new(), 0);
    // (a letter's small form can take more room: then nothing is marked)
    while lower.len() == text.len() && !q.is_empty() {
        let Some(i) = (if exact { whole(&lower[from..], q) } else { lower[from..].find(q) }).map(|i| from + i) else { break };
        let end = i + q.len();
        if !text.is_char_boundary(i) || !text.is_char_boundary(end) {
            break;
        }
        out.push_str(&format!("{}<span background=\"{}\" bgalpha=\"45%\">{}</span>", glib::markup_escape_text(&text[from..i]), crate::colours::FOUND, glib::markup_escape_text(&text[i..end])));
        from = end;
    }
    out.push_str(&glib::markup_escape_text(&text[from..]));
    out
}

/// "H2617", "G26": a Greek or Hebrew word by its Strong's number.
fn is_strong(q: &str) -> bool {
    let q = q.trim();
    q.starts_with(['G', 'H', 'g', 'h']) && q.len() > 1 && q[1..].chars().all(|c| c.is_ascii_digit())
}

fn no_numbers(abbr: &str, q: &str) -> String {
    format!("The {abbr} has no Strong’s numbers, so it can’t be searched for {}.", q.trim().to_uppercase())
}

/// The most verses listed for a phrase's words, closest first.
const NEAR: usize = 100;

/// Marks the words of `text` that are a form of one searched for.
fn mark_words(text: &str, want: &[String]) -> String {
    let mut out = String::new();
    let mut word = String::new();
    let end = |word: &mut String, out: &mut String| {
        if word.is_empty() {
            return;
        }
        let safe = glib::markup_escape_text(word);
        if want.contains(&bible_sword::module::word_root(word)) {
            out.push_str(&format!("<span background=\"{}\" bgalpha=\"45%\">{safe}</span>", crate::colours::FOUND));
        } else {
            out.push_str(&safe);
        }
        word.clear();
    };
    for c in text.chars() {
        if c.is_alphanumeric() || c == '\'' || c == '’' {
            word.push(c);
        } else {
            end(&mut word, &mut out);
            out.push_str(&glib::markup_escape_text(&c.to_string()));
        }
    }
    end(&mut word, &mut out);
    out
}

/// Verses on one page of results.
pub const PER_PAGE: usize = 500;

/// "1,234".
fn thousands(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The page count for `n` results.
pub fn pages(n: usize) -> usize {
    n.div_ceil(PER_PAGE).max(1)
}

/// What the status line says for `n` results on page `page` (from 0).
pub fn status_text(n: usize, page: usize, q: &str, abbr: &str) -> String {
    match n {
        0 => with("No verses in the {abbr} contain “{q}”. It may put it in other words.", &[("abbr", abbr), ("q", q)]),
        1 => with("1 verse in the {abbr}", &[("abbr", abbr)]),
        n if n <= PER_PAGE => with("{n} verses in the {abbr}", &[("abbr", abbr), ("n", &thousands(n))]),
        n => {
            let from = page * PER_PAGE + 1;
            let to = ((page + 1) * PER_PAGE).min(n);
            with("{n} verses in the {abbr} · showing {from}–{to}", &[("abbr", abbr), ("n", &thousands(n)), ("from", &thousands(from)), ("to", &thousands(to))])
        }
    }
}

/// Whether a verse has every one of these words, in any form.
fn has_all(text: &str, roots: &[String]) -> bool {
    let has = bible_sword::module::query_roots(text);
    roots.iter().all(|r| has.contains(r))
}

/// "who is Moses?" is about "moses".
fn the_name(q: &str) -> String {
    let q = q.trim().trim_matches(['?', '"', '“', '”', '.']).to_lowercase();
    ["who is ", "who was ", "who's ", "who’s ", "who are ", "who were "].iter().find_map(|p| q.strip_prefix(p)).unwrap_or(&q).trim().to_string()
}

/// Who a search asks for: "Moses", "who is Moses?", "mary magdalene". The
/// ones with the most verses first.
fn asked_for(q: &str) -> Vec<usize> {
    let name = the_name(q);
    let all = &bible_core::people::people().list;
    if name.is_empty() {
        return vec![];
    }
    let mut who: Vec<usize> = (0..all.len()).filter(|i| all[*i].name.to_lowercase() == name || (!all[*i].unnamed() && all[*i].name.to_lowercase().strip_prefix(name.as_str()).is_some_and(|r| r.starts_with(' '))) || all[*i].also.iter().any(|a| a.to_lowercase() == name)).collect();
    who.sort_by_key(|i| std::cmp::Reverse(all[*i].refs.len()));
    who
}

fn pager() -> (gtk::Box, gtk::Button, gtk::Label, gtk::Button) {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    row.set_halign(gtk::Align::Center);
    let prev = gtk::Button::with_label(&crate::i18n::t("Previous"));
    let next = gtk::Button::with_label(&crate::i18n::t("Next"));
    let label = gtk::Label::new(None);
    label.add_css_class("dim-label");
    label.add_css_class("numeric");
    row.append(&prev);
    row.append(&label);
    row.append(&next);
    row.set_visible(false);
    (row, prev, label, next)
}

/// Whether what's typed is a passage and nothing else: "2 Kings 5", not
/// "verses about 5".
fn whole_ref(q: &str) -> bool {
    let q = q.trim().trim_end_matches(|c: char| c.is_ascii_digit() || " :.,-–".contains(c));
    bible_core::refs::canonical_book(q.trim()).is_some()
}

impl Search {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<Search> {
        let entry = gtk::SearchEntry::new();
        entry.set_widget_name("search-entry");
        entry.set_placeholder_text(Some(crate::i18n::t("Words, a phrase, or a Strong’s number like G25").as_str()));
        entry.set_hexpand(true);
        entry.update_property(&[gtk::accessible::Property::Label(&crate::i18n::t("Search the Bible"))]);
        crate::ctx::click_types(&entry);
        let dd = gtk::DropDown::from_strings(&[]);
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        top.append(&entry);
        top.append(&dd);
        let status = gtk::Label::new(Some(&t("Type and press Enter to search. A reference like “John 3:16” opens it directly.")));
        status.add_css_class("dim-label");
        status.set_xalign(0.0);
        status.set_wrap(true);
        // ideas to start with, shown until there are results
        let tips = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let tips_label = gtk::Label::new(Some(crate::i18n::t("Try one of these").as_str()));
        tips_label.add_css_class("heading");
        tips_label.set_xalign(0.0);
        tips_label.set_margin_top(12);
        tips.append(&tips_label);
        let flow = gtk::FlowBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .max_children_per_line(4)
            .column_spacing(8)
            .row_spacing(8)
            .build();
        tips.append(&flow);
        let bar = gtk::ProgressBar::new();
        bar.set_visible(false);
        let pagers = [pager(), pager()];
        let results = gtk::ListBox::new();
        results.add_css_class("boxed-list");
        results.set_selection_mode(gtk::SelectionMode::None);
        results.set_visible(false);
        let body = gtk::Box::new(gtk::Orientation::Vertical, 12);
        body.append(&top);
        body.append(&bar);
        body.append(&status);
        let others = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).max_children_per_line(4).column_spacing(8).row_spacing(8).build();
        others.set_widget_name("search-others");
        others.set_visible(false);
        body.append(&others);
        // who that is: their page was hard to find
        let people = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["boxed-list"]).visible(false).build();
        people.set_widget_name("search-people");
        body.insert_child_after(&people, Some(&bar));
        let notes = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["boxed-list"]).visible(false).build();
        notes.set_widget_name("search-notes");
        body.insert_child_after(&notes, Some(&people));
        body.append(&tips);
        body.append(&pagers[0].0);
        body.append(&results);
        body.append(&pagers[1].0);
        let clamp = adw::Clamp::builder().maximum_size(860).child(&body).build();
        clamp.set_margin_top(18);
        clamp.set_margin_bottom(24);
        clamp.set_margin_start(18);
        clamp.set_margin_end(18);
        let scroll = gtk::ScrolledWindow::builder()
            .child(&clamp)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build();
        let (root, _) = page(ctx, "Search", "", &scroll);
        let s = Rc::new(Search {
            ctx: ctx.clone(),
            root,
            entry,
            dd,
            names: RefCell::new(vec![]),
            results,
            status,
            others,
            people,
            notes,
            drawn: Cell::new(0),
            filling: Cell::new(false),
            me: RefCell::default(),
            tips: tips.clone(),
            bar,
            gen: Cell::new(0),
            hits: RefCell::new(vec![]),
            query: RefCell::new(Default::default()),
            found_in: RefCell::default(),
            by_words: Cell::new(false),
            exact: Cell::new(false),
            elsewhere: Default::default(),
            reading: RefCell::default(),
            page: Cell::new(0),
            scroll: scroll.clone(),
            pagers,
        });
        for (_, prev, _, next) in &s.pagers {
            for (b, step) in [(prev, -1isize), (next, 1)] {
                let w = Rc::downgrade(&s);
                b.connect_clicked(move |_| {
                    if let Some(s) = w.upgrade() {
                        let p = (s.page.get() as isize + step).clamp(0, pages(s.hits.borrow().len()) as isize - 1) as usize;
                        s.show_page(p);
                    }
                });
            }
        }
        for (label, q, what) in [
            ("John 3:16", "John 3:16", "Opens the verse"),
            ("Psalm 23", "Psalm 23", "Opens the chapter"),
            ("“love one another”", "love one another", "A phrase"),
            ("grace", "grace", "A word"),
            ("Love, in Greek", "G26", "Every verse with agapē, the Greek word for love"),
            ("Mercy, in Hebrew", "H2617", "Every verse with ḥesed, the Hebrew word for steadfast love"),
            ("Faith, in Greek", "G4102", "Every verse with pistis, the Greek word for faith"),
            ("Romans 8", "Romans 8", "Opens the chapter"),
        ] {
            let b = gtk::Button::with_label(label);
            b.add_css_class("pill");
            b.set_tooltip_text(Some(&t(what)));
            let w = Rc::downgrade(&s);
            b.connect_clicked(move |_| {
                if let Some(s) = w.upgrade() {
                    s.entry.set_text(q);
                    s.run();
                }
            });
            flow.insert(&b, -1);
        }
        let w = Rc::downgrade(&s);
        s.entry.connect_activate(move |_| {
            if let Some(s) = w.upgrade() {
                s.run();
            }
        });
        *s.me.borrow_mut() = Rc::downgrade(&s);
        let (ctx2, w) = (ctx.clone(), Rc::downgrade(&s));
        s.results.connect_row_activated(move |_, row| {
            if let Some(r) = bible_core::refs::parse_osis(&row.widget_name()) {
                // the words you clicked are the words you get
                let from = w.upgrade().map(|s| s.found_in.borrow().clone()).unwrap_or_default();
                ctx2.open_ref_in(&r, &from);
            }
        });
        // another Bible picked: the same search in it
        let w = Rc::downgrade(&s);
        s.dd.connect_selected_notify(move |dd| {
            let Some(s) = w.upgrade().filter(|s| !s.filling.get()) else { return };
            let picked = s.names.borrow().get(dd.selected() as usize).cloned();
            let found = s.found_in.borrow().clone();
            if !found.is_empty() && picked.is_some_and(|p| p != found) {
                s.run();
            }
        });
        let w = Rc::downgrade(&s);
        ctx.set_open_search(move |q| {
            if let Some(s) = w.upgrade() {
                s.entry.set_text(q);
                s.run();
            }
        });
        s.refresh();
        s
    }

    fn run(self: &Rc<Self>) {
        let q = self.entry.text().to_string();
        self.tips.set_visible(q.trim().is_empty());
        if q.trim().is_empty() {
            return;
        }
        // a typed reference jumps straight there
        // ("Mt 5" and "Juan 3, 16" too; "grace" and "John" are words)
        let number = q.trim().ends_with(|c: char| c.is_ascii_digit()) && !is_strong(q.trim());
        if let Some(r) = bible_core::refs::parse(&q).filter(|_| number && whole_ref(&q)) {
            // in the Bible chosen here, or the first that has the book
            let lib = self.ctx.lib();
            let has = |n: &String| lib.get(n).is_some_and(|m| m.books().contains(&r.book));
            let names = self.names.borrow().clone();
            let here = names.get(self.dd.selected() as usize).cloned();
            let bible = here.filter(|n| has(n)).or_else(|| names.iter().find(|n| has(n)).cloned()).unwrap_or_default();
            // nothing left under it from the search before
            self.gen.set(self.gen.get() + 1);
            self.bar.set_visible(false);
            self.show_people("");
            self.notes.set_visible(false);
            self.others.set_visible(false);
            self.pagers.iter().for_each(|p| p.0.set_visible(false));
            self.drawn.set(self.drawn.get() + 1);
            while let Some(c) = self.results.first_child() {
                self.results.remove(&c);
            }
            self.results.set_visible(false);
            self.status.set_text(&format!("{} {}", crate::i18n::t("Opened in the Bible:"), r));
            self.ctx.open_ref_in(&r, &bible);
            return;
        }
        let Some(name) = self
            .names
            .borrow()
            .get(self.dd.selected() as usize)
            .cloned()
        else {
            return;
        };
        let Some(m) = self.ctx.lib().get(&name) else {
            return;
        };
        *self.found_in.borrow_mut() = name.clone();
        let gen = self.gen.get() + 1;
        self.gen.set(gen);
        self.bar.set_visible(true);
        self.bar.set_fraction(0.0);
        self.status.set_text(&crate::i18n::t("Searching…"));
        // the last search's verses aren't this one's
        self.drawn.set(self.drawn.get() + 1);
        while let Some(c) = self.results.first_child() {
            self.results.remove(&c);
        }
        self.others.set_visible(false);
        self.pagers.iter().for_each(|p| p.0.set_visible(false));
        self.show_people(&q);
        self.show_notes(&q, gen);
        // "who is Moses" looks for Moses, not for those words
        let q = if self.people.is_visible() && q.trim().to_lowercase().starts_with("who") { the_name(&q) } else { q };
        let (tx, rx) = std::sync::mpsc::channel::<f64>();
        let barc = self.bar.clone();
        let tick = glib::timeout_add_local(std::time::Duration::from_millis(80), move || {
            while let Ok(f) = rx.try_recv() {
                barc.set_fraction(f);
            }
            glib::ControlFlow::Continue
        });
        let w = Rc::downgrade(self);
        let abbr = m.abbreviation();
        let exact_only = quoted(&q).is_some();
        let q = quoted(&q).unwrap_or(&q).to_string();
        self.exact.set(exact_only);
        self.elsewhere.borrow_mut().clear();
        glib::spawn_future_local(async move {
            let qq = q.clone();
            let find = move |m: &bible_sword::Module, q: &str, tell: &mut dyn FnMut(f64)| {
                let mut hits = m.search(q, usize::MAX, |f| tell(f));
                if exact_only && !is_strong(q) {
                    let ql = q.to_lowercase();
                    hits.retain(|(_, t)| whole(&t.to_lowercase(), &ql).is_some());
                }
                hits
            };
            let (hits, by_words) = gio::spawn_blocking(move || {
                let exact = find(&m, &qq, &mut |f| {
                    let _ = tx.send(f);
                });
                if exact.is_empty() {
                    // remembered by its sense: the same words, said another way
                    let near = m.search_words(&qq, NEAR);
                    // or one word of it wrong: the likeliest few
                    let near = if near.is_empty() && !exact_only { m.search_most(&qq, 20) } else { near };
                    (near, true)
                } else {
                    (exact, false)
                }
            })
            .await
            .unwrap_or_default();
            tick.remove();
            let Some(s) = w.upgrade() else { return };
            if s.gen.get() != gen {
                return;
            }
            s.bar.set_visible(false);
            s.by_words.set(by_words && !hits.is_empty());
            let none = by_words || hits.is_empty();
            s.show(&q, &abbr, hits);
            if !none || is_strong(&q) {
                return;
            }
            // a slip of the spelling: said, with the word it's near
            let (m2, q2) = (s.ctx.lib().get(&name), q.clone());
            let meant = if exact_only { None } else { gio::spawn_blocking(move || m2.and_then(|m| m.respelt(&q2))).await.ok().flatten() };
            if s.gen.get() != gen {
                return;
            }
            if let Some(word) = meant {
                s.did_you_mean(&word);
                return;
            }
            // not said here: is it in another Bible you have?
            let lib = s.ctx.lib();
            let others: Vec<_> = s.names.borrow().iter().filter(|n| **n != name).take(6).filter_map(|n| lib.get(n).map(|m| (n.clone(), m))).collect();
            let found = gio::spawn_blocking(move || {
                others.into_iter().map(|(n, m)| (n, find(&m, &q, &mut |_| ()).len())).filter(|(_, n)| *n > 0).collect::<Vec<_>>()
            })
            .await
            .unwrap_or_default();
            if s.gen.get() == gen && !found.is_empty() {
                *s.elsewhere.borrow_mut() = found;
                s.offer_others();
            }
        });
    }

    /// "Did you mean divorce?", in place of the other Bibles to look in.
    fn did_you_mean(&self, words: &str) {
        self.others.remove_all();
        let said = format!("{} “{words}”?", crate::i18n::t("Did you mean"));
        let b = gtk::Button::builder().label(&said).css_classes(["pill", "suggested-action"]).build();
        b.set_widget_name("search-meant");
        let (w, words) = (self.me.borrow().clone(), words.to_string());
        b.connect_clicked(move |_| {
            if let Some(s) = w.upgrade() {
                s.entry.set_text(&words);
                s.run();
            }
        });
        self.others.insert(&b, -1);
        self.others.set_visible(true);
        self.ctx.say(&said);
    }

    /// Your notes with these words, the first few, over the verses.
    fn show_notes(&self, q: &str, gen: u64) {
        self.notes.set_visible(false);
        if is_strong(q) {
            return;
        }
        // (what's being written is looked in too)
        self.ctx.keep_all();
        let (store, w, q) = (self.ctx.notes(), self.me.borrow().clone(), q.to_string());
        glib::spawn_future_local(async move {
            let ask = q.clone();
            let hits = gio::spawn_blocking(move || crate::note_about::find(&store, &ask)).await.unwrap_or_default();
            let Some(s) = w.upgrade().filter(|s| s.gen.get() == gen) else { return };
            while let Some(c) = s.notes.first_child() {
                s.notes.remove(&c);
            }
            let row = |title: &str, sub: &str, icon: &str| {
                let r = adw::ActionRow::builder().title(glib::markup_escape_text(title)).subtitle(glib::markup_escape_text(sub)).subtitle_lines(2).activatable(true).build();
                r.add_prefix(&gtk::Image::from_icon_name(icon));
                r.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
                s.notes.append(&r);
                r
            };
            const FIRST: usize = 3;
            for h in hits.iter().take(FIRST) {
                let title = with("Your note: {name}", &[("name", &h.title)]);
                let (c, at, q) = (s.ctx.clone(), h.at.clone(), q.clone());
                row(&title, &h.words, "document-edit-symbolic").connect_activated(move |_| match &at {
                    Some(at) => c.ask_note(&crate::note_about::Ask { at: at.clone(), new: false, range: false }),
                    // (one of your own pages opens on the Notes page)
                    None => c.find_notes(&q),
                });
            }
            if hits.len() > FIRST {
                let (c, q) = (s.ctx.clone(), q.clone());
                row(&with("All {n} of your notes with this", &[("n", &hits.len().to_string())]), "", "system-search-symbolic").connect_activated(move |_| c.find_notes(&q));
            }
            s.notes.set_visible(!hits.is_empty());
        });
    }

    /// The people of that name, up to four, over the verses.
    fn show_people(&self, q: &str) {
        while let Some(c) = self.people.first_child() {
            self.people.remove(&c);
        }
        let who = asked_for(q);
        for i in who.iter().take(4).copied() {
            let p = &bible_core::people::people().list[i];
            let row = adw::ActionRow::builder()
                .title(glib::markup_escape_text(&format!("{} {}", crate::i18n::t("Who is"), crate::characters::told_apart(p))))
                .subtitle(glib::markup_escape_text(&crate::characters::who(p)))
                .activatable(true)
                .build();
            row.add_prefix(&gtk::Image::from_icon_name("avatar-default-symbolic"));
            row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
            let c = self.ctx.clone();
            row.connect_activated(move |_| c.open_character(i));
            self.people.append(&row);
        }
        self.people.set_visible(!who.is_empty());
        if let Some(i) = who.first() {
            self.ctx.say(&format!("{} {}", bible_core::people::people().list[*i].name, crate::i18n::t("has a page: it comes before the verses")));
        }
    }

    fn show(&self, q: &str, abbr: &str, hits: Vec<(Ref, String)>) {
        *self.hits.borrow_mut() = hits;
        *self.query.borrow_mut() = (q.to_string(), abbr.to_string());
        self.show_page(0);
        self.offer_others();
    }

    /// Nothing in this Bible: a button for each of the others.
    fn offer_others(&self) {
        while let Some(c) = self.others.first_child() {
            self.others.remove(&c);
        }
        let none = self.hits.borrow().is_empty();
        let here = self.dd.selected() as usize;
        let found = self.elsewhere.borrow().clone();
        for (name, n) in &found {
            let Some(i) = self.names.borrow().iter().position(|x| x == name) else { continue };
            let verses = if *n == 1 { crate::i18n::t("1 verse") } else { format!("{n} {}", crate::i18n::t("verses")) };
            let said = format!("{} {}: {verses}", crate::i18n::t("Found in the"), self.ctx.plain_name(name));
            let b = gtk::Button::with_label(&said);
            b.add_css_class("pill");
            b.add_css_class("suggested-action");
            let dd = self.dd.clone();
            b.connect_clicked(move |_| dd.set_selected(i as u32)); // and it searches
            self.others.insert(&b, -1);
            self.ctx.say(&said);
        }
        let mut any = !found.is_empty();
        // (a Strong's number is only in the ones that have them)
        let strong = is_strong(&self.query.borrow().0);
        let lib = self.ctx.lib();
        let fits = |name: &str| !strong || lib.get(name).is_some_and(|m| crate::translations::has_strongs(&m));
        if none && found.is_empty() {
            for (i, name) in self.names.borrow().iter().enumerate().filter(|(i, n)| *i != here && fits(n)).take(6) {
                // two editions of one Bible: which, by the letters
                let plain = self.ctx.plain_name(name);
                let twice = self.names.borrow().iter().filter(|n| self.ctx.plain_name(n) == plain).count() > 1;
                let which = if twice { format!(" ({name})") } else { String::new() };
                let b = gtk::Button::with_label(&format!("{} {plain}{which}", crate::i18n::t("Look in the")));
                b.add_css_class("pill");
                let dd = self.dd.clone();
                b.connect_clicked(move |_| dd.set_selected(i as u32)); // and it searches
                self.others.insert(&b, -1);
                any = true;
            }
        }
        self.others.set_visible(any);
    }

    /// Rows for the hits from `from`, the first few at once and the rest as
    /// it goes: 500 drawn together held the whole window still.
    fn draw_some(&self, from: usize, to: usize) {
        const AT_ONCE: usize = 50;
        let hits = self.hits.borrow();
        let (q, _) = self.query.borrow().clone();
        let near = self.by_words.get().then(|| bible_sword::module::query_roots(&q));
        let strong = is_strong(&q).then(|| self.ctx.lib().get(&self.found_in.borrow())).flatten();
        let ql = q.to_lowercase();
        for (r, text) in hits.iter().take(to).skip(from).take(AT_ONCE) {
            let lower = text.to_lowercase();
            // the text's own apostrophe, whichever was typed
            let ql = if lower.contains('’') { ql.replace('\'', "’") } else { ql.clone() };
            let marked = match (strong.as_ref(), near.as_deref()) {
                // each word that stands for it, whatever the English
                (Some(m), _) => crate::translations::marked(m, &(r.book.clone(), r.chapter, r.verse), q.trim()),
                (_, Some(roots)) => mark_words(text, roots),
                _ => mark_all(text, &lower, &ql, self.exact.get()),
            };
            let row = adw::ActionRow::builder()
                .title(r.to_string())
                .subtitle(marked)
                .activatable(true)
                .build();
            row.set_subtitle_lines(3);
            row.add_css_class("search-hit");
            // read out with its words, not the reference alone
            // (the row's own link to its title would win)
            row.reset_relation(gtk::AccessibleRelation::LabelledBy);
            row.update_property(&[gtk::accessible::Property::Label(&format!("{r}: {text}"))]);
            let mut osis = format!("{}.{}.{}", r.book, r.chapter, r.verse);
            if r.verse == 0 {
                osis = format!("{}.{}", r.book, r.chapter);
            }
            row.set_widget_name(&osis);
            row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
            self.results.append(&row);
        }
        let next = from + AT_ONCE;
        if next < to {
            let (w, turn) = (self.me.borrow().clone(), self.drawn.get());
            glib::timeout_add_local_once(std::time::Duration::from_millis(40), move || {
                if let Some(s) = w.upgrade().filter(|s| s.drawn.get() == turn) {
                    s.draw_some(next, to);
                }
            });
        }
    }

    /// Show page `page` (from 0) of the results.
    fn show_page(&self, page: usize) {
        self.drawn.set(self.drawn.get() + 1);
        while let Some(c) = self.results.first_child() {
            self.results.remove(&c);
        }
        let hits = self.hits.borrow();
        let (q, abbr) = self.query.borrow().clone();
        let n = hits.len();
        let page = page.min(pages(n) - 1);
        self.page.set(page);
        let near = self.by_words.get().then(|| bible_sword::module::query_roots(&q));
        // the Bible itself, when it's a Strong's number that was looked up
        let strong = is_strong(&q).then(|| self.ctx.lib().get(&self.found_in.borrow())).flatten();
        self.status.set_text(&match &near {
            _ if n == 0 && strong.as_ref().is_some_and(|m| !crate::translations::has_strongs(m)) => {
                no_numbers(&abbr, &q)
            }
            Some(roots) if !hits.first().is_some_and(|(_, t)| has_all(t, roots)) => format!("No verse in the {abbr} has all of “{q}”. {} of its words, closest first.", if n == 1 { "This one has most".into() } else { format!("These {n} have most") }),
            Some(_) => format!("No verse in the {abbr} says “{q}” word for word. {} its words, closest first.", if n == 1 { "This one has".into() } else { format!("These {n} have") }),
            None => status_text(n, page, &q, &abbr),
        });
        self.ctx.say(&self.status.text());
        for (row, prev, label, next) in &self.pagers {
            row.set_visible(n > PER_PAGE);
            prev.set_sensitive(page > 0);
            next.set_sensitive(page + 1 < pages(n));
            label.set_text(&format!("Page {} of {}", page + 1, pages(n)));
        }
        drop(hits);
        self.draw_some(page * PER_PAGE, ((page + 1) * PER_PAGE).min(n));
        self.results.set_visible(n > 0);
        // a new page starts at its top
        self.scroll.vadjustment().set_value(0.0);
    }
}

impl Section for Search {
    fn id(&self) -> &'static str {
        "search"
    }
    fn title(&self) -> &'static str { crate::i18n::ts("Search") }
    fn icon(&self) -> &'static str {
        "system-search-symbolic"
    }
    fn widget(&self) -> gtk::Widget {
        self.root.clone().upcast()
    }
    fn shown(&self) {
        // in the Bible you're reading, if you've changed it since
        let now = self.ctx.config.borrow().bible.clone();
        if self.reading.replace(now.clone()) != now {
            if let Some(i) = self.names.borrow().iter().position(|n| *n == now) {
                self.dd.set_selected(i as u32);
            }
        }
        self.entry.grab_focus();
        // what you searched before gives way to what you type
        self.entry.select_region(0, -1);
    }
    fn refresh(&self) {
        let lib = self.ctx.lib();
        let bibles: Vec<_> = lib
            .of_kind(Kind::Bible)
            .into_iter()
            .filter(|m| m.is_readable())
            .collect();
        let labels: Vec<String> = crate::ctx::module_labels(&bibles);
        let lr: Vec<&str> = labels.iter().map(|s| s.as_str()).collect();
        let names: Vec<String> = bibles.iter().map(|m| m.name.clone()).collect();
        // the Bible that was searched stays the one shown, with its verses;
        // and filling the menu isn't picking from it: that ran the last
        // search again, and opened a passage typed here a while ago
        let found = self.found_in.borrow().clone();
        let cur = if names.contains(&found) { found } else { self.ctx.config.borrow().bible.clone() };
        self.filling.set(true);
        self.dd.set_model(Some(&gtk::StringList::new(&lr)));
        if let Some(i) = names.iter().position(|n| *n == cur) {
            self.dd.set_selected(i as u32);
        }
        *self.names.borrow_mut() = names;
        self.filling.set(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::testutil::{ctx_with_books, gtk_test, has_text, pump};

    #[test]
    fn every_place_a_word_stands_is_marked() {
        let v = "Charity suffereth long; charity envieth not; charity vaunteth not & so on";
        let m = mark_all(v, &v.to_lowercase(), "charity", false);
        assert_eq!(m.matches("<span").count(), 3, "{m}");
        assert!(gtk::pango::parse_markup(&m, '\0').is_ok_and(|p| p.1 == v));
        let v = "delight in the light";
        assert_eq!(mark_all(v, v, "light", true).matches("<span").count(), 1);
    }

    #[test]
    fn words_in_quotes_are_whole_words() {
        assert_eq!(quoted("“light”"), Some("light"));
        assert_eq!((quoted("\"light"), quoted("\"\""), quoted("light")), (None, None, None));
        assert_eq!(whole("delight in the light", "light"), Some(15));
        assert_eq!(whole("lightly", "light"), None);
        // no spaces between words in Chinese
        assert_eq!(whole("神就是光", "光"), Some("神就是".len()));
    }

    fn wait_for(s: &Search, gone: &str) {
        for _ in 0..2000 {
            pump();
            if s.status.text() != gone {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    #[test]
    fn a_word_search_runs_and_lists_its_verses() {
        gtk_test(|| {
            let ctx = ctx_with_books();
            if ctx.bible().is_none() {
                return;
            }
            let s = Search::new(&ctx);
            s.refresh();
            assert!(!s.names.borrow().is_empty(), "the installed Bibles are offered");
            assert!(s.tips.is_visible(), "ideas until there's a query");
            s.entry.set_text("God");
            s.run();
            wait_for(&s, "Searching…");
            assert!(!s.tips.is_visible());
            assert!(s.status.text().contains("verse"), "{}", s.status.text());
            assert!(s.results.first_child().is_some(), "results listed");
        });
    }

    /// Four of six people never found the page about the one they searched for.
    #[test]
    fn a_name_offers_who_that_is_before_the_verses() {
        let names = |q: &str| asked_for(q).into_iter().map(|i| bible_core::people::people().list[i].id.clone()).collect::<Vec<_>>();
        assert_eq!(names("who is Moses?"), ["Moses@Exo.2.10"]);
        assert_eq!(names("mary magdalene"), ["Mary_Magdalene@Mat.27.56"]);
        assert!(names("Mary").len() > 4 && names("Mary")[0] == "Mary@Mat.1.16", "{:?}", names("Mary"));
        assert!(names("still small voice").is_empty());
        gtk_test(|| {
            let ctx = ctx_with_books();
            if ctx.bible().is_none() {
                return;
            }
            let s = Search::new(&ctx);
            s.refresh();
            s.entry.set_text("Mary");
            s.run();
            assert!(s.people.is_visible() && has_text(s.people.upcast_ref(), "Who is Mary (mother of Jesus)"), "{:?}", crate::testutil::label_texts(s.people.upcast_ref()));
            wait_for(&s, "Searching…");
            let first = s.hits.borrow()[0].1.clone();
            assert!(first.contains("Mary"), "not “summary”: {first}");
            // one word of it wrong: still found
            s.entry.set_text("quiet small voice");
            s.run();
            assert!(!s.people.is_visible() && !s.others.is_visible(), "nothing left of the last one");
            wait_for(&s, "Searching…");
            assert!(s.hits.borrow().iter().take(5).any(|(r, _)| r.to_string() == "1 Kings 19:12"), "{:?}", s.hits.borrow().iter().take(5).map(|h| h.0.to_string()).collect::<Vec<_>>());
            assert!(s.status.text().contains("has all of"), "{}", s.status.text());
        });
    }

    /// QA: a bookmark added in the Bible ran the last search again, in another
    /// Bible, and opened a passage typed here a while before.
    #[test]
    fn a_refresh_searches_nothing_and_opens_nothing() {
        gtk_test(|| {
            let ctx = ctx_with_books();
            ctx.config.borrow_mut().bible = "engKJV2006eb".into();
            let s = Search::new(&ctx);
            let Some(web) = s.names.borrow().iter().position(|n| n == "engWEB2015eb") else { return };
            s.dd.set_selected(web as u32);
            s.entry.set_text("love is patient");
            s.run();
            wait_for(&s, "Searching…");
            let now = |s: &Search| (s.found_in.borrow().clone(), s.status.text().to_string(), s.dd.selected(), s.gen.get());
            let before = now(&s);
            s.refresh();
            assert_eq!(now(&s), before);
            let opened = Rc::new(Cell::new(0));
            let o = opened.clone();
            ctx.set_open_ref(move |_| o.set(o.get() + 1));
            s.entry.set_text("John 3:16");
            s.run();
            s.refresh();
            assert_eq!(opened.get(), 1);
        });
    }

    #[test]
    fn the_sense_of_a_verse_finds_it() {
        gtk_test(|| {
            let ctx = ctx_with_books();
            if ctx.bible().is_none() {
                return;
            }
            let s = Search::new(&ctx);
            s.refresh();
            s.entry.set_text("God loves the world");
            s.run();
            wait_for(&s, "Searching…");
            assert_eq!(s.results.first_child().map(|r| r.widget_name().to_string()).as_deref(), Some("John.3.16"));
            assert!(s.status.text().contains("word for word"), "{}", s.status.text());
            assert!(!s.others.is_visible(), "something was found here");
            // an exact phrase says nothing of the kind
            s.entry.set_text("loved the world");
            s.run();
            wait_for(&s, "Searching…");
            assert!(!s.status.text().contains("word for word"), "{}", s.status.text());
        });
        let m = mark_words("For God so loved <us>", &bible_sword::module::query_roots("God loves"));
        assert_eq!(m.matches("<span").count(), 2);
        assert!(m.contains("&lt;us&gt;") && m.contains(">loved</span>"), "{m}");
    }

    #[test]
    fn picking_another_bible_searches_it() {
        gtk_test(|| {
            let ctx = ctx_with_books();
            let has = |n: &str| ctx.lib().get(n).is_some();
            if !has("engKJV2006eb") || !has("engWEB2015eb") {
                return;
            }
            ctx.config.borrow_mut().bible = "engKJV2006eb".into();
            let s = Search::new(&ctx);
            s.entry.set_text("love is patient");
            s.run();
            wait_for(&s, "Searching…");
            assert!(s.status.text().contains("KJV"), "{}", s.status.text());
            let web = s.names.borrow().iter().position(|n| n == "engWEB2015eb").unwrap();
            s.dd.set_selected(web as u32);
            wait_for(&s, "Searching…");
            assert!(s.status.text().contains("WEB"), "{}", s.status.text());
            let opened = Rc::new(RefCell::new(String::new()));
            let (o, c) = (opened.clone(), Rc::downgrade(&ctx));
            ctx.set_open_ref(move |r| *o.borrow_mut() = format!("{r} in {}", c.upgrade().and_then(|c| c.bible_wanted.borrow().clone()).unwrap_or_default()));
            s.results.first_child().and_downcast::<gtk::ListBoxRow>().unwrap().emit_activate();
            assert_eq!(*opened.borrow(), "1 Corinthians 13:4 in engWEB2015eb");
        });
    }

    #[test]
    fn a_strong_s_number_marks_its_words_and_says_when_a_bible_has_none() {
        gtk_test(|| {
            let ctx = ctx_with_books();
            if ctx.lib().get("engKJV2006eb").is_none() || ctx.lib().get("engWEB2015eb").is_none() {
                return;
            }
            ctx.config.borrow_mut().bible = "engKJV2006eb".into();
            let s = Search::new(&ctx);
            s.entry.set_text("H2617");
            s.run();
            wait_for(&s, "Searching…");
            assert_eq!(s.status.text(), "241 verses in the KJV");
            let first = s.results.first_child().and_downcast::<adw::ActionRow>().unwrap();
            let drawn: Vec<String> = crate::testutil::descendants(first.upcast_ref()).into_iter().filter_map(|w| w.downcast::<gtk::Label>().ok()).map(|l| l.label().to_string()).collect();
            assert!(drawn.iter().any(|l| l.contains("<b><u>mercy</u></b>")), "{drawn:?}");
            let at = |n: &str| s.names.borrow().iter().position(|x| x == n).unwrap() as u32;
            s.dd.set_selected(at("engWEB2015eb"));
            wait_for(&s, "Searching…");
            assert_eq!(s.status.text(), "167 verses in the WEB", "it has them too");
            assert_eq!(no_numbers("AKJV", " h2617 "), "The AKJV has no Strong’s numbers, so it can’t be searched for H2617.");
            assert!(!is_strong("Habakkuk") && !is_strong("G") && is_strong("g26"));
        });
    }

    #[test]
    fn nothing_found_says_so_and_a_blank_query_does_nothing() {
        gtk_test(|| {
            let ctx = ctx_with_books();
            let s = Search::new(&ctx);
            s.show("zzyzx", "KJV", vec![]);
            assert!(s.status.text().contains("No verses in the KJV contain"));
            s.show("God", "KJV", vec![(bible_core::refs::Ref::new("Gen", 1, 1), "In the beginning God".into())]);
            assert_eq!(s.status.text(), "1 verse in the KJV");
            assert!(has_text(s.results.upcast_ref(), "In the beginning God") || s.results.first_child().is_some());
            s.entry.set_text("   ");
            s.run();
            assert!(s.tips.is_visible());
        });
    }

    #[test]
    fn many_results_come_in_pages_of_500() {
        gtk_test(|| {
            let ctx = ctx_with_books();
            let s = Search::new(&ctx);
            let hits: Vec<_> = (0..1234u16).map(|i| (bible_core::refs::Ref::new("Ps", 119, i % 176 + 1), format!("love {i}"))).collect();
            s.show("love", "KJV", hits);
            let rows = |s: &Search| crate::testutil::descendants(s.results.upcast_ref()).into_iter().filter(|w| w.has_css_class("search-hit")).count();
            assert_eq!(rows(&s), 50, "the first few at once");
            let all_of = |s: &Search, n: usize| {
                let t = std::time::Instant::now();
                while rows(s) < n && t.elapsed().as_secs() < 10 {
                    crate::testutil::pump();
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                rows(s)
            };
            assert_eq!(all_of(&s, 500), 500);
            assert_eq!(s.status.text(), "1,234 verses in the KJV · showing 1–500");
            let (row, prev, label, next) = &s.pagers[0];
            assert!(row.is_visible() && s.pagers[1].0.is_visible(), "above and below the results");
            assert!(!prev.is_sensitive() && next.is_sensitive());
            assert_eq!(label.text(), "Page 1 of 3");
            next.emit_clicked();
            assert_eq!(s.status.text(), "1,234 verses in the KJV · showing 501–1,000");
            s.pagers[1].3.emit_clicked();
            assert_eq!(all_of(&s, 234), 234, "the last page has the rest");
            assert_eq!(s.status.text(), "1,234 verses in the KJV · showing 1,001–1,234");
            assert!(!s.pagers[0].3.is_sensitive(), "no page after the last");
            assert!(has_text(s.results.upcast_ref(), "love 1233"));
            s.pagers[0].1.emit_clicked();
            assert_eq!(s.page.get(), 1);
            // a new search starts on its first page; a short one has no pager
            s.show("grace", "KJV", vec![(bible_core::refs::Ref::new("Eph", 2, 8), "by grace".into())]);
            assert_eq!(s.page.get(), 0);
            assert!(!s.pagers[0].0.is_visible());
        });
    }

    #[test]
    fn counting_pages_and_saying_where_you_are() {
        assert_eq!((pages(0), pages(500), pages(501), pages(1500)), (1, 1, 2, 3));
        assert_eq!(status_text(500, 0, "x", "KJV"), "500 verses in the KJV");
        assert_eq!(status_text(31102, 62, "x", "KJV"), "31,102 verses in the KJV · showing 31,001–31,102");
        assert_eq!(thousands(1000000), "1,000,000");
    }

    #[test]
    fn a_typed_reference_opens_it() {
        gtk_test(|| {
            let ctx = ctx_with_books();
            let opened = Rc::new(RefCell::new(None));
            let o = opened.clone();
            ctx.set_open_ref(move |r| *o.borrow_mut() = Some(r.to_string()));
            let s = Search::new(&ctx);
            s.entry.set_text("John 3:16");
            s.run();
            assert_eq!(opened.borrow().as_deref(), Some("John 3:16"));
        });
    }
}
