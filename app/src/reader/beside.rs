//! More versions beside the one you read: a heading over each, with its own
//! picker and a way to close it, a plus for one more, side by side or one
//! under another, and what differs from the first marked.

use super::*;
use crate::i18n::{t, with};

/// Under this many pixels a column holds three words a line: then they stand
/// one under another by themselves.
const COLUMN: i32 = 165;
/// How many stand beside the first.
const MOST: usize = 5;

/// The parts of `b` that aren't in `a`, as (from, to) in characters. Words
/// are compared without their case and punctuation, in their order.
pub(super) fn differing(a: &str, b: &str) -> Vec<(usize, usize)> {
    // each word, plain, and where it starts and ends
    let words = |s: &str| {
        let mut out: Vec<(String, usize, usize)> = vec![];
        let mut on = false;
        for (i, c) in s.chars().enumerate() {
            // (an apostrophe within a word is part of it)
            if c.is_alphanumeric() || on && matches!(c, '’' | '\'') {
                if !on {
                    out.push((String::new(), i, i));
                }
                on = true;
                let w = out.last_mut().unwrap();
                if c.is_alphanumeric() {
                    w.0.extend(c.to_lowercase());
                    w.2 = i + 1;
                }
            } else {
                on = false;
            }
        }
        out
    };
    let (a, b) = (words(a), words(b));
    // the longest run of words they share, in order
    let mut len = vec![vec![0u16; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            len[i][j] = if a[i].0 == b[j].0 { len[i + 1][j + 1] + 1 } else { len[i + 1][j].max(len[i][j + 1]) };
        }
    }
    let (mut i, mut out) = (0, vec![]);
    let mut last = false;
    for (j, w) in b.iter().enumerate() {
        while i < a.len() && a[i].0 != w.0 && len[i + 1][j] >= len[i][j + 1] {
            i += 1;
        }
        if i < a.len() && a[i].0 == w.0 {
            i += 1;
            last = false;
        } else if last {
            // words that follow one another are one mark
            let l: &mut (usize, usize) = out.last_mut().unwrap();
            l.1 = w.2;
        } else {
            out.push((w.1, w.2));
            last = true;
        }
    }
    out
}

/// "en" of "en-US".
fn tongue(m: &Module) -> String {
    m.lang().split(['-', '_']).next().unwrap_or("en").to_lowercase()
}

impl Reader {
    /// The versions beside the first, in order.
    pub(super) fn besides(&self) -> Vec<Arc<Module>> {
        let Some(one) = self.parallel() else { return vec![] };
        let (lib, more) = (self.ctx.lib(), self.ctx.config.borrow().beside_more.clone());
        let first = self.primary().map(|m| m.name.clone()).unwrap_or_default();
        let mut out = vec![one];
        for m in more.iter().filter_map(|n| lib.get(n)).filter(|m| m.is_readable() && m.name != first) {
            if out.len() < MOST && !out.iter().any(|x| x.name == m.name) {
                out.push(m);
            }
        }
        out
    }

    /// Other versions beside the first, from now on; with none, it's alone.
    pub(super) fn set_besides(&self, names: &[String]) {
        let Some((one, more)) = names.split_first() else {
            self.ctx.config.borrow_mut().beside_more.clear();
            return self.par_toggle.set_active(false);
        };
        {
            let mut c = self.ctx.config.borrow_mut();
            c.parallel = one.clone();
            c.beside_more = more.to_vec();
        }
        let was = self.filling.replace(true);
        if let Some(i) = self.versions.borrow().iter().position(|n| n == one) {
            self.par_dd.set_selected(i as u32);
        }
        self.filling.set(was);
        self.sync_tab();
        self.ctx.save_config();
        self.draw_besides_soon();
    }

    /// (once the menu it was picked in has closed: it goes with the page)
    fn draw_besides_soon(&self) {
        let w = self.me.borrow().clone();
        glib::timeout_add_local_once(std::time::Duration::from_millis(80), move || {
            if let Some(r) = w.upgrade() {
                // (one under another is a page of another length: the verse
                // keeps its place, not the number of pixels)
                let place = r.place_now();
                r.render();
                if let Some(p) = place {
                    r.back_to_place(p);
                }
                r.fit_soon();
            }
        });
    }

    /// Whether `n` versions stand one under another: as chosen, or for want
    /// of room.
    pub(super) fn stands_under(&self, n: usize) -> bool {
        let room = self.content_stack.width();
        self.ctx.config.borrow().beside_under || n > 2 && room > 0 && (room - 60) / (n as i32) < COLUMN
    }

    /// The window has another width: do they still stand the right way?
    pub(super) fn besides_fit(&self) {
        let n = self.besides().len() + 1;
        if n > 2 && self.state.borrow().chapter > 0 && self.piled.get() != self.stands_under(n) {
            self.draw_besides_soon();
        }
    }

    /// Which parts of a version's verse to mark: what isn't in the first's.
    pub(super) fn marks_in(&self, first: &Module, plain: &str, other: &Module, spans: &[bible_sword::Span], dark: bool) -> Vec<(usize, usize, String)> {
        if !self.ctx.config.borrow().beside_marks || tongue(first) != tongue(other) {
            return vec![];
        }
        let said = spans_to_markup(spans, &Style { red_letters: false, highlight: None, dark, ranges: &[], module: &other.name }).2;
        differing(plain, &said).into_iter().map(|(a, b)| (a, b, "#e5a50a".to_string())).collect()
    }

    /// The headings over the columns, which stay while the text scrolls.
    pub(super) fn head_besides(&self, first: &Arc<Module>, others: &[Arc<Module>], book: &str) {
        // (not from under the menu that's open on them: when it closes)
        if self.besides_open.get() {
            return self.heads_stale.set(true);
        }
        self.heads_stale.set(false);
        while let Some(c) = self.beside_bar.first_child() {
            self.beside_bar.remove(&c);
        }
        self.beside_clamp.set_visible(!others.is_empty());
        if others.is_empty() {
            return;
        }
        let under = self.piled.get();
        self.beside_clamp.set_maximum_size(self.clamp.maximum_size());
        let cols = gtk::Box::new(gtk::Orientation::Horizontal, if under { 12 } else { 28 });
        cols.set_homogeneous(!under);
        cols.set_hexpand(true);
        if under {
            let l = gtk::Label::builder().label(format!("{} {}", others.len() + 1, t("versions"))).css_classes(["dim-label", "caption-heading"]).xalign(0.0).hexpand(true).build();
            cols.append(&l);
        } else {
            let l = gtk::Label::builder().label(format!("{} · {}", first.abbreviation(), first.description())).css_classes(["dim-label", "caption-heading"]).ellipsize(gtk::pango::EllipsizeMode::End).width_chars(4).xalign(0.0).hexpand(true).build();
            l.set_tooltip_text(Some(&first.description()));
            cols.append(&l);
            for (i, m) in others.iter().enumerate() {
                cols.append(&self.beside_head(i, m, book));
            }
        }
        self.beside_bar.append(&cols);
        let plus = gtk::MenuButton::builder().icon_name("list-add-symbolic").css_classes(["flat", "circular", "beside-plus"]).valign(gtk::Align::Center).tooltip_text(t("More versions, and how they stand")).build();
        plus.set_widget_name("beside-plus");
        plus.set_popover(Some(&self.beside_menu(first, others)));
        self.beside_bar.append(&plus);
    }

    /// One version's heading: its picker, and a cross.
    fn beside_head(&self, i: usize, m: &Arc<Module>, book: &str) -> gtk::Box {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        // (the picker first: it takes its name as the choice is made)
        let dd = gtk::DropDown::from_strings(&[]);
        let pick = build::version_picker(&dd, &self.version_notes, "Version");
        dd.set_model(self.par_dd.model().as_ref());
        if let Some(at) = self.versions.borrow().iter().position(|n| *n == m.name) {
            dd.set_selected(at as u32);
        }
        pick.add_css_class("flat");
        pick.set_widget_name(&format!("beside-{}", i + 1));
        let w = self.me.borrow().clone();
        dd.connect_selected_notify(move |dd| {
            let Some(r) = w.upgrade() else { return };
            let Some(name) = r.versions.borrow().get(dd.selected() as usize).cloned() else { return };
            let mut names: Vec<String> = r.besides().iter().map(|m| m.name.clone()).collect();
            // one that's there already changes places with this one
            if let Some(j) = names.iter().position(|n| *n == name) {
                names.swap(i, j);
            } else if let Some(n) = names.get_mut(i) {
                *n = name;
            }
            r.set_besides(&names);
        });
        // (the button holds the choice's list; the choice itself isn't shown)
        dd.set_visible(false);
        row.append(&dd);
        row.append(&pick);
        // a version without this book (the Septuagint has no Acts) says so
        if !m.books().iter().any(|b| b == book) {
            let l = gtk::Label::builder().label(with("No {book} in it", &[("book", &Ref::new(book, 1, 0).book_name())])).css_classes(["dim-label", "caption"]).ellipsize(gtk::pango::EllipsizeMode::End).build();
            row.append(&l);
        }
        let gap = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        gap.set_hexpand(true);
        row.append(&gap);
        let x = gtk::Button::builder().icon_name("window-close-symbolic").css_classes(["flat", "circular", "beside-plus"]).valign(gtk::Align::Center).build();
        let said = format!("{} {}", t("Close"), m.abbreviation());
        x.set_tooltip_text(Some(&said));
        x.set_widget_name(&format!("beside-close-{}", i + 1));
        let w = self.me.borrow().clone();
        x.connect_clicked(move |_| {
            let Some(r) = w.upgrade() else { return };
            let mut names: Vec<String> = r.besides().iter().map(|m| m.name.clone()).collect();
            if i < names.len() {
                names.remove(i);
            }
            r.set_besides(&names);
        });
        row.append(&x);
        row
    }

    /// What the plus opens: which versions, how they stand, and the marks.
    fn beside_menu(&self, first: &Arc<Module>, others: &[Arc<Module>]) -> gtk::Popover {
        let col = gtk::Box::new(gtk::Orientation::Vertical, 10);
        col.set_size_request(310, -1);
        let head = gtk::Label::builder().label(with("Beside the {bible}", &[("bible", &first.abbreviation())])).css_classes(["heading"]).xalign(0.0).build();
        col.append(&head);
        let list = gtk::Box::new(gtk::Orientation::Vertical, 2);
        let picked: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(others.iter().map(|m| m.name.clone()).collect()));
        let lib = self.ctx.lib();
        let mut all: Vec<Arc<Module>> = self.versions.borrow().iter().filter(|n| **n != first.name).filter_map(|n| lib.get(n)).collect();
        // yours first
        all.sort_by_key(|m| others.iter().position(|o| o.name == m.name).unwrap_or(usize::MAX));
        let boxes: Rc<RefCell<Vec<gtk::CheckButton>>> = Rc::default();
        let full = |boxes: &[gtk::CheckButton], n: usize| boxes.iter().for_each(|b| b.set_sensitive(b.is_active() || n < MOST));
        for m in all {
            let l = gtk::Label::builder().label(format!("{}  {}", m.abbreviation(), m.description())).ellipsize(gtk::pango::EllipsizeMode::End).max_width_chars(36).xalign(0.0).build();
            let b = gtk::CheckButton::builder().child(&l).active(others.iter().any(|o| o.name == m.name)).tooltip_text(m.description()).build();
            b.set_widget_name(&format!("beside-pick-{}", m.name));
            let (picked, w, name, boxes2) = (picked.clone(), self.me.borrow().clone(), m.name.clone(), Rc::downgrade(&boxes));
            b.connect_toggled(move |b| {
                let mut p = picked.borrow_mut();
                p.retain(|n| *n != name);
                if b.is_active() {
                    p.push(name.clone());
                }
                if let Some(all) = boxes2.upgrade() {
                    full(&all.borrow(), p.len());
                }
                // the page changes behind the menu, which stays: you can tick
                // several (with none left, the first is alone once it closes)
                if let Some(r) = w.upgrade() {
                    r.besides_picked.replace(Some(p.clone()));
                    if !p.is_empty() {
                        let p = p.clone();
                        r.set_besides(&p);
                    }
                }
            });
            list.append(&b);
            boxes.borrow_mut().push(b);
        }
        full(&boxes.borrow(), others.len());
        col.append(&gtk::ScrolledWindow::builder().child(&list).hscrollbar_policy(gtk::PolicyType::Never).propagate_natural_height(true).max_content_height(260).build());
        let (under, marks) = {
            let c = self.ctx.config.borrow();
            (c.beside_under, c.beside_marks)
        };
        let ways = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        ways.add_css_class("linked");
        ways.set_homogeneous(true);
        let side = gtk::ToggleButton::builder().label(t("Side by side")).active(!under).build();
        let below = gtk::ToggleButton::builder().label(t("One under another")).active(under).group(&side).build();
        below.set_widget_name("beside-under");
        ways.append(&side);
        ways.append(&below);
        col.append(&ways);
        let w = self.me.borrow().clone();
        below.connect_toggled(move |b| {
            if let Some(r) = w.upgrade() {
                r.ctx.config.borrow_mut().beside_under = b.is_active();
                r.ctx.save_config();
                r.draw_besides_soon();
            }
        });
        let mark = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        let words = gtk::Box::new(gtk::Orientation::Vertical, 0);
        words.set_hexpand(true);
        words.append(&gtk::Label::builder().label(t("Mark what differs")).xalign(0.0).build());
        words.append(&gtk::Label::builder().label(t("In versions of the same language as the first")).css_classes(["dim-label", "caption"]).wrap(true).xalign(0.0).build());
        mark.append(&words);
        let sw = gtk::Switch::builder().valign(gtk::Align::Center).active(marks).build();
        sw.set_widget_name("beside-marks");
        sw.update_property(&[gtk::accessible::Property::Label(&t("Mark what differs"))]);
        mark.append(&sw);
        col.append(&mark);
        let w = self.me.borrow().clone();
        sw.connect_active_notify(move |s| {
            if let Some(r) = w.upgrade() {
                r.ctx.config.borrow_mut().beside_marks = s.is_active();
                r.ctx.save_config();
                r.draw_besides_soon();
            }
        });
        let pop = gtk::Popover::builder().child(&col).build();
        let w = self.me.borrow().clone();
        pop.connect_closed(move |_| {
            let Some(r) = w.upgrade() else { return };
            r.besides_open.set(false);
            if r.besides_picked.take().is_some_and(|names| names.is_empty()) {
                return r.set_besides(&[]);
            }
            let w = r.me.borrow().clone();
            glib::timeout_add_local_once(std::time::Duration::from_millis(80), move || {
                if let Some(r) = w.upgrade().filter(|r| r.heads_stale.get() && !r.besides_open.get()) {
                    if let Some(m) = r.primary() {
                        let book = r.state.borrow().book.clone();
                        r.head_besides(&m, &r.besides(), &book);
                    }
                    r.fit_soon();
                }
            });
        });
        let w = self.me.borrow().clone();
        pop.connect_show(move |_| {
            if let Some(r) = w.upgrade() {
                r.besides_open.set(true);
            }
        });
        pop
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{ctx_with_books, find_named, gtk_test, in_window, pump};

    fn wait(ms: u64) {
        let t = std::time::Instant::now();
        while t.elapsed() < std::time::Duration::from_millis(ms) {
            pump();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    #[test]
    fn what_differs_is_marked_and_nothing_else() {
        let cut = |a: &str, b: &str| differing(a, b).into_iter().map(|(x, y)| b.chars().skip(x).take(y - x).collect::<String>()).collect::<Vec<_>>();
        assert_eq!(cut("he gave his only begotten Son, that whosoever believeth in him", "He gave his one and only Son, that whoever believes in him"), ["one and", "whoever believes"]);
        assert!(cut("In the beginning, God", "in the beginning God").is_empty(), "case and commas aren't words");
        assert_eq!(cut("God sent not his Son", "God didn’t send his Son"), ["didn’t send"]);
        assert_eq!(cut("", "all new"), ["all new"]);
        assert!(cut("all gone", "").is_empty());
    }

    /// The owner: "more side by side".
    #[test]
    fn three_versions_each_with_its_picker_and_its_cross() {
        gtk_test(|| {
            let c = ctx_with_books();
            // a third: the World English Bible under another name
            let (from, home) = (std::path::Path::new("/usr/share/sword"), std::path::PathBuf::from(std::env::var("HOME").unwrap()).join(".sword"));
            let Ok(conf) = std::fs::read_to_string(from.join("mods.d/engWEB2015eb.conf")) else { return };
            let to = home.join("modules/texts/ztext/third");
            std::fs::create_dir_all(&to).unwrap();
            for f in std::fs::read_dir(from.join("modules/texts/ztext/engWEB2015eb")).unwrap().flatten() {
                std::fs::copy(f.path(), to.join(f.file_name())).unwrap();
            }
            std::fs::write(home.join("mods.d/third.conf"), conf.replace("[engWEB2015eb]", "[Third]").replace("ztext/engWEB2015eb", "ztext/third")).unwrap();
            c.rescan();
            let bibles: Vec<String> = c.lib().of_kind(Kind::Bible).into_iter().filter(|m| m.is_readable()).map(|m| m.name.clone()).collect();
            let first = c.config.borrow().bible.clone();
            let others: Vec<String> = bibles.into_iter().filter(|n| *n != first).take(2).collect();
            assert_eq!(others.len(), 2);
            let r = Reader::new(&c);
            let win = in_window(&r.root);
            win.set_default_size(1280, 800);
            r.open(&Ref::new("John", 3, 16));
            r.par_toggle.set_active(true);
            r.set_besides(&others);
            wait(500);
            let labels = |r: &Reader| find::scripture_labels(r.row_for(16).unwrap().upcast_ref()).len();
            assert_eq!(labels(&r), 3);
            assert!(!r.piled.get());
            let bar = |n: &str| find_named(r.beside_bar.upcast_ref(), n);
            assert!(bar("beside-1").is_some() && bar("beside-2").is_some() && bar("beside-3").is_none());
            let name = bar("beside-2").and_downcast::<gtk::MenuButton>().unwrap().child().and_downcast::<gtk::Label>().unwrap();
            assert!(!name.text().is_empty(), "the picker says which");
            // the tab keeps them
            assert_eq!(r.snapshot().more, others[1..]);
            // one under another, chosen in the menu, once it closes
            let plus = bar("beside-plus").and_downcast::<gtk::MenuButton>().unwrap();
            plus.popup();
            wait(200);
            let menu: gtk::Widget = plus.popover().unwrap().upcast();
            find_named(&menu, "beside-under").and_downcast::<gtk::ToggleButton>().unwrap().set_active(true);
            find_named(&menu, "beside-marks").and_downcast::<gtk::Switch>().unwrap().set_active(true);
            wait(500);
            assert!(r.piled.get() && menu.is_visible(), "at once, and the menu stays");
            plus.popdown();
            wait(500);
            assert!(r.piled.get() && labels(&r) == 3);
            let marked = find::scripture_labels(r.row_for(16).unwrap().upcast_ref())[1..].iter().any(|l| l.label().contains("background"));
            assert!(marked, "what differs from the first");
            c.config.borrow_mut().beside_under = false;
            r.render();
            // a cross closes one, and the last leaves the first alone
            for left in [2, 1] {
                find_named(r.beside_bar.upcast_ref(), "beside-close-1").and_downcast::<gtk::Button>().unwrap().emit_clicked();
                wait(400);
                assert_eq!(labels(&r), left);
            }
            assert!(!r.par_toggle.is_active() && !r.beside_clamp.is_visible());
            c.config.borrow_mut().beside_marks = false;
            win.close();
            std::fs::remove_file(home.join("mods.d/third.conf")).unwrap();
        });
    }
}
