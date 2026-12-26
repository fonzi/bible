//! The side panel's Church fathers section: what the downloaded volumes say
//! on the verse you're on. The sermons on its passage first, then where it's
//! quoted. With no volume yet, or none that has the verse, it offers the ones
//! whose titles say they're on this book.

use super::*;
use crate::fathers_data::{self, Found};

/// The places of one kind shown before "Show All".
const FEW: usize = 6;

pub struct FathersPanel {
    pub root: gtk::ScrolledWindow,
    body: gtk::Box,
    ctx: Rc<Ctx>,
    /// what the panel is on, so an older look's answer is dropped
    at: RefCell<Option<Ref>>,
    turn: Cell<u32>,
    /// the volumes there were when it was filled, and those on their way
    with: RefCell<(Vec<&'static str>, Vec<String>)>,
    /// volumes you asked for here, till they've come
    asked: RefCell<Vec<&'static str>>,
    /// the count beside the section's title
    note: RefCell<Box<dyn Fn(&str)>>,
    me: Weak<FathersPanel>,
}

fn small(text: &str, dim: bool) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.set_wrap(true);
    l.set_xalign(0.0);
    l.set_max_width_chars(1);
    l.set_hexpand(true);
    if dim {
        l.add_css_class("dim-label");
        l.add_css_class("caption");
    }
    l
}

/// "quoted in 2 places".
pub fn count(n: usize) -> String {
    let t = crate::i18n::t;
    match n {
        0 => String::new(),
        1 => t("in 1 place"),
        n => format!("{} {n} {}", t("in"), t("places")),
    }
}

impl FathersPanel {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<FathersPanel> {
        let body = gtk::Box::new(gtk::Orientation::Vertical, 8);
        body.set_margin_start(14);
        body.set_margin_end(14);
        body.set_margin_top(4);
        body.set_margin_bottom(14);
        let root = gtk::ScrolledWindow::builder().child(&body).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build();
        root.set_widget_name("fathers-panel");
        Rc::new_cyclic(|me| FathersPanel { root, body, ctx: ctx.clone(), at: RefCell::default(), turn: Cell::new(0), with: RefCell::default(), asked: RefCell::default(), note: RefCell::new(Box::new(|_| {})), me: me.clone() })
    }

    /// Where to put "in 2 places".
    /// (the panel's title line shows it)
    pub fn on_note(&self, f: impl Fn(&str) + 'static) {
        *self.note.borrow_mut() = Box::new(f);
    }

    fn clear(&self) {
        while let Some(c) = self.body.first_child() {
            self.body.remove(&c);
        }
        self.root.vadjustment().set_value(0.0);
    }

    /// The volumes you have, without the Quran, which is no father's.
    fn have() -> Vec<&'static str> {
        fathers_data::VOLUMES.iter().map(|v| v.0).filter(|id| fathers_data::is_installed(id)).collect()
    }

    /// Shows what they say on a verse; `None` when no verse is picked.
    pub fn show(&self, at: Option<Ref>) {
        // (a volume may have come or gone since, on the Downloads page)
        if at.is_some() && *self.at.borrow() == at && self.body.first_child().is_some() && *self.with.borrow() == (Self::have(), fathers_data::downloading()) {
            return;
        }
        self.again(at);
    }

    fn again(&self, at: Option<Ref>) {
        *self.at.borrow_mut() = at.clone();
        let turn = self.turn.get().wrapping_add(1);
        self.turn.set(turn);
        self.clear();
        (self.note.borrow())("");
        let Some(at) = at else {
            self.body.append(&small(&crate::i18n::t("Pick a verse to see what the church fathers wrote on it."), true));
            return;
        };
        let have = Self::have();
        *self.with.borrow_mut() = (have.clone(), fathers_data::downloading());
        if have.is_empty() {
            self.offer(&at, 0);
            return;
        }
        // the first look at a volume reads it all: say which, off the main loop
        let wait = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        wait.set_widget_name("fathers-wait");
        wait.set_margin_top(8);
        wait.append(&crate::loader::new(28));
        let said = small("", true);
        wait.append(&said);
        // (a quick look needs no word)
        wait.set_visible(false);
        self.body.append(&wait);
        let w = wait.downgrade();
        glib::timeout_add_local_once(std::time::Duration::from_millis(250), move || {
            if let Some(w) = w.upgrade() {
                w.set_visible(true);
            }
        });
        let me = self.me.clone();
        glib::spawn_future_local(async move {
            let mut all: Vec<Found> = vec![];
            for (i, id) in have.iter().copied().enumerate() {
                let t = crate::i18n::t;
                said.set_text(&format!("{} {}. {} {} {} {}. {}", t("Looking through"), fathers_data::names_of(id).0, t("Volume"), i + 1, t("of"), have.len(), t("Only the first time; after this it’s quick.")));
                let r = at.clone();
                let f = gtk::gio::spawn_blocking(move || fathers_data::found(id, &r.book, r.chapter, r.verse)).await.unwrap_or_default();
                all.extend(f);
                if me.upgrade().is_none_or(|m| m.turn.get() != turn) {
                    return; // you're on another verse by now
                }
            }
            let Some(me) = me.upgrade() else { return };
            me.clear();
            if all.is_empty() {
                me.offer(&at, have.len());
            } else {
                me.list(&at, all);
            }
        });
    }

    fn list(&self, at: &Ref, all: Vec<Found>) {
        (self.note.borrow())(&count(all.len()));
        let (on, quotes): (Vec<Found>, Vec<Found>) = all.into_iter().partition(|f| f.on.is_some());
        // the first one open, to read at once
        let mut first = true;
        for (title, found) in [("On this passage", on), ("Mentions this verse", quotes)] {
            if found.is_empty() {
                continue;
            }
            let h = small(&crate::i18n::t(title), false);
            h.add_css_class("caption-heading");
            h.add_css_class("dim-label");
            h.set_margin_top(6);
            self.body.append(&h);
            let rest = gtk::Box::new(gtk::Orientation::Vertical, 8);
            for (i, f) in found.iter().enumerate() {
                let card = self.card(at, f, std::mem::take(&mut first));
                if i < FEW { self.body.append(&card) } else { rest.append(&card) }
            }
            if found.len() > FEW {
                rest.set_visible(false);
                let b = gtk::Button::with_label(&format!("{} {}", crate::i18n::t("Show all"), found.len()));
                b.add_css_class("flat");
                b.set_halign(gtk::Align::Start);
                b.set_widget_name("fathers-all");
                let r = rest.clone();
                b.connect_clicked(move |b| {
                    r.set_visible(true);
                    b.set_visible(false);
                });
                self.body.append(&b);
                self.body.append(&rest);
            }
        }
        self.body.append(&self.more("Look in More Volumes…"));
        self.body.append(&credit());
    }

    /// One place: whose, where, and on opening it the words and the way there.
    fn card(&self, at: &Ref, f: &Found, open: bool) -> gtk::Expander {
        let (name, series) = fathers_data::names_of(f.at.id);
        // "Augustine: Homilies on John…": who, when the volume is one man's
        let who = name.split_once(": ").map(|(a, _)| a.to_string());
        let head = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let title = small(who.as_deref().unwrap_or(&f.passage.work), false);
        title.add_css_class("heading");
        head.append(&title);
        let mut place = vec![];
        if who.is_some() && f.passage.work != f.passage.part {
            place.push(f.passage.work.trim_end_matches('.').to_string());
        }
        place.push(f.passage.part.trim_end_matches('.').to_string());
        if let Some(on) = &f.on {
            place.push(format!("{} {on}", Ref::new(&at.book, 1, 0).book_name()));
        }
        head.append(&small(&place.join(" · "), true));
        let author = crate::authors::of_work(f.at.id, &f.passage.work);
        if let Some(a) = author {
            let mut said = crate::authors::line(a);
            if let Some(d) = crate::authors::written(f.at.id, &f.passage.work) {
                said.push_str(&format!(" · {} {d}", crate::i18n::t("written")));
            }
            let l = small(&said, true);
            l.set_widget_name("fathers-who");
            head.append(&l);
        }
        let inside = gtk::Box::new(gtk::Orientation::Vertical, 8);
        inside.set_margin_top(6);
        let words = small(&f.passage.text, false);
        words.add_css_class("commentary");
        words.set_selectable(true);
        inside.append(&words);
        inside.append(&small(&series, true));
        let read = gtk::Button::with_label(&crate::i18n::t("Read in Context"));
        read.set_halign(gtk::Align::Start);
        read.set_widget_name("fathers-read");
        read.set_tooltip_text(Some(&crate::i18n::t("Open the book here, in the Reading room")));
        let (c, m) = (self.ctx.clone(), f.at.clone());
        read.connect_clicked(move |_| c.open_volume_at(m.id, m.part, m.para));
        // short, for a narrow panel; its tip names him
        let about = gtk::Button::with_label(&crate::i18n::t("The Author"));
        about.set_tooltip_text(Some(&match author {
            Some(a) => format!("{} {}", crate::i18n::t("About"), a.name),
            None => crate::i18n::t("About the Writers"),
        }));
        about.set_widget_name("fathers-about");
        about.add_css_class("flat");
        about.set_visible(!crate::authors::of_volume(f.at.id).is_empty());
        let (c, id, work) = (self.ctx.clone(), f.at.id, f.passage.work.clone());
        about.connect_clicked(move |_| crate::authors::about(&c, id, Some(&work)));
        // beside each other, or one under the other where the panel's narrow
        // or the font wide
        let row = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).column_spacing(6).row_spacing(6).max_children_per_line(2).halign(gtk::Align::Start).build();
        for b in [&read, &about] {
            let c = gtk::FlowBoxChild::builder().child(b).focusable(false).build();
            b.bind_property("visible", &c, "visible").sync_create().build();
            row.append(&c);
        }
        inside.append(&row);
        let e = gtk::Expander::builder().label_widget(&head).child(&inside).expanded(open).build();
        e.add_css_class("card");
        e.add_css_class("fathers-card");
        e
    }

    /// No volume yet, or none that has the verse: which to get.
    fn offer(&self, at: &Ref, have: usize) {
        let t = crate::i18n::t;
        let card = gtk::Box::new(gtk::Orientation::Vertical, 6);
        card.add_css_class("card");
        card.add_css_class("fathers-card");
        let title = small(
            &match have {
                0 => t("See what the church fathers wrote on a verse"),
                1 => t("Your volume doesn’t quote this verse"),
                n => format!("{} {n} {}", t("Your"), t("volumes don’t quote this verse")),
            },
            false,
        );
        title.add_css_class("heading");
        card.append(&title);
        let book = Ref::new(&at.book, 1, 0).book_name();
        let on: Vec<&'static str> = fathers_data::volumes_on(&at.book).into_iter().filter(|id| !fathers_data::is_installed(id)).collect();
        let mut say = if have == 0 {
            t("Sermons and letters by Christian writers of the first centuries, free to download. Bible finds where they quote the verse you’re on.")
        } else {
            t("Another volume may quote it.")
        };
        if !on.is_empty() {
            say.push_str(&format!(" {} {book}:", t("By their titles, these are about")));
        }
        card.append(&small(&say, true));
        for id in on {
            card.append(&self.get_row(id));
        }
        self.body.append(&card);
        self.body.append(&self.more("See All 37 Volumes…"));
        self.body.append(&credit());
    }

    fn get_row(&self, id: &'static str) -> gtk::Box {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        row.set_margin_top(4);
        let name = fathers_data::names_of(id).0;
        row.append(&small(&name, false));
        let b = gtk::Button::with_label(&crate::i18n::t("Download"));
        b.set_valign(gtk::Align::Center);
        b.set_widget_name("fathers-get");
        b.update_property(&[gtk::accessible::Property::Label(&format!("{} {name}", crate::i18n::t("Download")))]);
        if self.asked.borrow().contains(&id) || fathers_data::is_downloading(id) {
            b.set_sensitive(false);
            b.set_label(&crate::i18n::t("Downloading"));
        }
        let (c, me) = (self.ctx.clone(), self.me.clone());
        b.connect_clicked(move |b| {
            b.set_sensitive(false);
            b.set_label(&crate::i18n::t("Downloading"));
            if let Some(me) = me.upgrade() {
                me.asked.borrow_mut().push(id);
            }
            let (b, c, me) = (b.clone(), c.clone(), me.clone());
            glib::spawn_future_local(async move {
                let done = gtk::gio::spawn_blocking(move || fathers_data::download(id, &mut |_, _| {}).map_err(|e| e.to_string())).await;
                if let Some(me) = me.upgrade() {
                    me.asked.borrow_mut().retain(|x| *x != id);
                }
                match done {
                    Ok(Ok(())) => {
                        c.refresh_one("books");
                        c.refresh_one("library");
                        if let Some(me) = me.upgrade() {
                            let at = me.at.borrow().clone();
                            me.again(at);
                        }
                    }
                    r => {
                        b.set_sensitive(true);
                        b.set_label(&crate::i18n::t("Try again"));
                        if let Ok(Err(e)) = r {
                            c.toast_download_failed(&e);
                        }
                        // another verse's button for it, if you've moved on
                        if let Some(me) = me.upgrade().filter(|_| b.root().is_none()) {
                            let at = me.at.borrow().clone();
                            me.again(at);
                        }
                    }
                }
            });
        });
        row.append(&b);
        row
    }

    fn more(&self, label: &str) -> gtk::Button {
        let b = gtk::Button::with_label(&crate::i18n::t(label));
        b.add_css_class("flat");
        b.set_halign(gtk::Align::Start);
        b.set_widget_name("fathers-more");
        let c = self.ctx.clone();
        b.connect_clicked(move |_| {
            c.volumes_wanted.set(true);
            c.go("library");
        });
        b
    }
}

fn credit() -> gtk::Label {
    small(&crate::i18n::t("From the Christian Classics Ethereal Library. Public domain."), true)
}

impl Reader {
    /// The Church fathers section on the verse the panel is on, while it shows.
    pub(super) fn fill_fathers(&self) {
        if !self.panel_stack.is_on("fathers") {
            return;
        }
        let st = self.state.borrow();
        let at = (st.chapter > 0 && st.sel > 0).then(|| Ref::new(&st.book, st.chapter, st.sel));
        drop(st);
        self.fathers.show(at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{button, ctx, descendants, find_named, gtk_test, has_text, pump};

    fn wait_for(p: &FathersPanel, text: &str) -> bool {
        for _ in 0..500 {
            pump();
            if has_text(p.root.upcast_ref(), text) {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        false
    }

    fn put(id: &str) {
        std::fs::create_dir_all(fathers_data::dir()).unwrap();
        let words = "We observe, beloved, that the intimation with which we yesterday excited your attention has brought you together with more alacrity than usual.";
        std::fs::write(
            fathers_data::dir().join(format!("{id}.xml")),
            format!(
                r#"<ThML><ThML.body><div1 title="Homilies on John"><div2 title="Tractate II."><p>{words} So <scripRef osisRef="Bible:John.3.16">John iii. 16</scripRef> says.</p></div2>
<div2 title="Tractate XII."><h3>Chapter <scripRef osisRef="Bible:John.3.6-John.3.21">III. 6-21</scripRef>.</h3><p>{words}</p></div2></div1></ThML.body></ThML>"#
            ),
        )
        .unwrap();
        fathers_data::forget(id);
    }

    #[test]
    fn the_fathers_on_a_verse_the_sermon_on_it_first() {
        gtk_test(|| {
            let id = "npnf107";
            put(id);
            let c = ctx();
            let p = FathersPanel::new(&c);
            let said = Rc::new(RefCell::new(String::new()));
            let s = said.clone();
            p.on_note(move |t| *s.borrow_mut() = t.to_string());
            p.show(Some(Ref::new("John", 3, 16)));
            assert!(wait_for(&p, "Mentions this verse"));
            let root: &gtk::Widget = p.root.upcast_ref();
            assert_eq!(*said.borrow(), "in 2 places");
            let cards: Vec<gtk::Expander> = descendants(root).into_iter().filter_map(|x| x.downcast().ok()).collect();
            assert_eq!(cards.iter().map(|e| e.is_expanded()).collect::<Vec<_>>(), [true, false], "the first is open to read");
            let head = |e: &gtk::Expander| crate::testutil::label_texts(&e.label_widget().unwrap());
            assert_eq!(head(&cards[0]), ["Augustine", "Homilies on John · Tractate XII · John 3:6–21", "354–430 · bishop of Hippo in North Africa"]);
            assert_eq!(head(&cards[1]), ["Augustine", "Homilies on John · Tractate II", "354–430 · bishop of Hippo in North Africa"]);
            // read in context: the volume, at that part and paragraph
            let opened = Rc::new(RefCell::new(String::new()));
            let o = opened.clone();
            c.set_open_volume(move |v| *o.borrow_mut() = v.to_string());
            find_named(cards[0].upcast_ref(), "fathers-read").and_downcast::<gtk::Button>().unwrap().emit_clicked();
            assert_eq!(*opened.borrow(), id);
            assert!(c.volume_para.take().is_some_and(|n| n > 0), "past the heading");
            assert!(p.root.measure(gtk::Orientation::Horizontal, -1).0 <= 320, "a narrow panel holds it");
            // a verse it doesn't have: said so, with others on John
            p.show(Some(Ref::new("John", 1, 1)));
            assert!(wait_for(&p, "Your volume doesn’t quote this verse"));
            assert_eq!(*said.borrow(), "");
            assert!(!has_text(root, "Augustine: Homilies on John and First John, Soliloquies"), "not the one you have");
            fathers_data::remove(id);
        });
    }

    #[test]
    fn with_no_volumes_it_says_what_they_are_and_offers_those_on_the_book() {
        gtk_test(|| {
            for (id, _, _) in fathers_data::VOLUMES {
                fathers_data::remove(id);
            }
            let c = ctx();
            let p = FathersPanel::new(&c);
            let root: &gtk::Widget = p.root.upcast_ref();
            p.show(None);
            assert!(has_text(root, "Pick a verse"));
            p.show(Some(Ref::new("John", 3, 16)));
            assert!(has_text(root, "See what the church fathers wrote on a verse") && has_text(root, "about John:"));
            assert_eq!(descendants(root).iter().filter(|w| w.widget_name() == "fathers-get").count(), fathers_data::volumes_on("John").len());
            button(root, "See All 37 Volumes…").unwrap().emit_clicked();
            assert!(c.volumes_wanted.take(), "Downloads opens at them");
            // asked for, it's asked for on the next verse too
            p.asked.borrow_mut().push(fathers_data::volumes_on("John")[0]);
            p.show(Some(Ref::new("John", 3, 17)));
            let get = find_named(root, "fathers-get").and_downcast::<gtk::Button>().unwrap();
            assert!(!get.is_sensitive() && get.label().as_deref() == Some("Downloading"));
            // begun on the Downloads page, and failed there: it can be asked for again
            p.asked.borrow_mut().clear();
            let id = fathers_data::volumes_on("John")[0];
            let get = || find_named(root, "fathers-get").and_downcast::<gtk::Button>().unwrap();
            let theirs = fathers_data::Fetching::start(id).unwrap();
            p.show(Some(Ref::new("John", 3, 17)));
            assert!(!get().is_sensitive(), "on its way");
            drop(theirs);
            p.show(Some(Ref::new("John", 3, 17)));
            assert!(get().is_sensitive() && get().label().as_deref() == Some("Download"));
            // downloaded elsewhere meanwhile: the same verse shows it
            put("npnf107");
            p.show(Some(Ref::new("John", 3, 16)));
            assert!(wait_for(&p, "Mentions this verse"));
            fathers_data::remove("npnf107");
            p.show(Some(Ref::new("John", 3, 16)));
            assert!(has_text(root, "See what the church fathers wrote on a verse"), "and gone again");
            // a book no volume is about has the way to all of them, and no empty list
            p.show(Some(Ref::new("Jude", 1, 3)));
            assert!(!has_text(root, "about Jude") && button(root, "See All 37 Volumes…").is_some());
        });
    }
}
