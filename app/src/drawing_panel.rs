//! The panel beside each drawing, the same on every one and in one order:
//! what it is, what you're seeing (its key), what can be changed, and what
//! can be done. Only what is so of that drawing: the owner had read, on all
//! six, one page about the others ("what it actually is and represents per
//! view"), and on three it told him to drag and zoom where nothing did.

use crate::ctx::Ctx;
use crate::i18n::t;
use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// A line of a drawing's key.
pub enum Key {
    /// a small sign (connections_art.rs draws it), and what it stands for
    Sign(&'static str, &'static str),
    Words(&'static str),
    /// the colours from near to far
    Far,
    /// the colours of the parts of the Bible
    Parts,
}

/// What a drawing is, and how it's used.
pub struct Guide {
    pub id: &'static str,
    pub says: &'static str,
    pub key: &'static [Key],
    /// what you do, and what it does
    pub acts: &'static [(&'static str, &'static str)],
}

use Key::{Far, Parts, Sign, Words};

const CHAPTERS: &[(&str, &str)] = &[
    ("Click", "a chapter, for its links only"),
    ("Double-click", "to read it"),
    ("Scroll", "to zoom in, down to single verses"),
    ("Drag", "to move"),
    ("Esc", "to see it all again"),
];

/// Every drawing's.
pub const GUIDES: &[Guide] = &[
    Guide {
        id: "versemap",
        says: "The whole Bible on one page, every verse in its place. Show a word or a theme and see where it is.",
        key: &[
            Sign("page", "A block is a book, a line a verse"),
            Sign("marked", "A mark is a verse you’re showing"),
            Sign("thread", "A thread joins two of them"),
            Words("Colour is the part of the Bible:"),
            Parts,
        ],
        acts: &[("Click", "a book, to see what it’s joined to"), ("Double-click", "a verse, to read it"), ("Scroll", "to zoom in to the words"), ("Drag", "to move")],
    },
    Guide {
        id: "rainbow",
        says: "Every place where one passage points to another, drawn as an arc between the two.",
        key: &[
            Sign("arc", "An arc joins two chapters"),
            Words("Its colour is how far apart they are:"),
            Far,
            Sign("bars", "A bar under each chapter: how many verses it has"),
        ],
        acts: CHAPTERS,
    },
    Guide {
        id: "circle",
        says: "The same links with the books in a ring, so you can see which ones lean on each other.",
        key: &[
            Sign("chord", "A line joins two chapters. A thick bundle is two books with many links"),
            Words("Its colour is how far apart they are:"),
            Far,
            Sign("edge", "Round the edge: where one book ends and the next begins"),
        ],
        acts: CHAPTERS,
    },
    Guide {
        id: "matrix",
        says: "The whole Bible across and the whole Bible down. A dot is where one points to the other.",
        key: &[
            Sign("dot", "A dot: the chapter below it points to the chapter at its left"),
            Sign("diagonal", "The diagonal: passages that quote their neighbours"),
            Sign("cluster", "A cluster: two books that echo each other"),
            Words("Colour is how far apart they are:"),
            Far,
        ],
        acts: CHAPTERS,
    },
    Guide {
        id: "ripples",
        says: "One verse in the middle, and everything tied to it, a step at a time.",
        key: &[
            Sign("ring", "First ring: the verses it’s joined to"),
            Sign("rings", "Second and third: what those lead to"),
            Words("Going round is going through the Bible. Colour is the part it’s in:"),
            Parts,
        ],
        acts: &[("Click", "a verse, to put it in the middle"), ("Double-click", "the middle one, to read it"), ("Scroll", "to zoom")],
    },
    Guide {
        id: "rivers",
        says: "How much of the Old Testament runs into the New, book by book.",
        key: &[
            Sign("band", "A band joins two books. Wider is more links"),
            Sign("tall", "A taller book has more links in all"),
            Words("Old Testament on the left, New on the right. Colour is the part of the Bible:"),
            Parts,
        ],
        acts: &[("Click", "a book, to follow its bands. Click it again to see them all")],
    },
    Guide {
        id: "hive",
        says: "Four kinds of writing, and how they speak to each other.",
        key: &[
            Sign("arms", "Four arms: law and history, poetry and prophets, gospels and Acts, letters and Revelation"),
            Sign("row", "A dot is a book. The earlier ones are nearer the middle"),
            Sign("curve", "A curve joins books on two arms. Stronger is more links"),
            Words("Colour is the part of the Bible:"),
            Parts,
        ],
        acts: &[("Click", "a book, to see only its curves. Click it again to see them all"), ("Scroll", "to zoom")],
    },
    Guide {
        id: "between",
        says: "The shortest way from one passage to another, a cross-reference at a time.",
        key: &[
            Sign("step", "Each arrow is a cross-reference between the two verses beside it"),
            Words("Only the links that at least five people agree on. Where two ways are as short, it’s the one most agree on"),
        ],
        acts: &[("Choose", "the passages to begin from and go to"), ("Click", "a verse, to read it"), ("Find Another Way", "for one that shares no link with this")],
    },
    Guide {
        id: "back",
        says: "A New Testament chapter, and the Old Testament verses it quotes or has in mind.",
        key: &[
            Sign("split", "On the left the chapter’s verses, on the right what they point back to"),
            Sign("widths", "A thicker line is one more people agree on"),
        ],
        acts: &[("Click", "a verse, to open it"), ("Find", "another chapter")],
    },
    Guide {
        id: "people",
        says: "Someone in the middle, and round them the people named in the same verses.",
        key: &[
            Sign("spoke", "A line joins two people named in the same verses. Thicker is more verses"),
            Sign("number", "The number is how many verses"),
            Sign("faint", "Grey lines: these people with each other"),
        ],
        acts: &[("Click", "someone, to see the verses"), ("Find", "someone else, to put them in the middle")],
    },
    Guide {
        id: "places",
        says: "A place, and those named in the verses that answer the verses naming it.",
        key: &[
            Sign("bow", "A line joins two places. Thicker is more cross-references from a verse naming one to a verse naming the other"),
            Sign("faint", "Grey: these places with each other"),
        ],
        acts: &[("Click", "a place, for the verses"), ("Find", "another, to start from it"), ("Scroll", "to zoom"), ("Drag", "to move")],
    },
    Guide {
        id: "time",
        says: "The books of the Bible where their years are, and how one is joined to the others.",
        key: &[
            Sign("span", "An arch joins two books, each at the middle of its years. Thicker is more cross-references"),
            Sign("years", "The coloured bar is the years, one colour for each age"),
            Sign("faint", "Grey: the strongest between the other books"),
            Words("Books with no dates aren’t shown"),
        ],
        acts: &[("Click", "an arch or its end, for the verses it joins"), ("Find", "another book")],
    },
    Guide {
        id: "quoted",
        says: "Which chapters the early church’s writers quote, counted in the volumes you’ve downloaded.",
        key: &[
            Sign("block", "A block is a chapter, a row a few books"),
            Sign("shades", "From seldom to often: darker, or by night brighter, is quoted more"),
            Words("A chapter with no colour isn’t quoted in them"),
        ],
        acts: &[("Click", "a chapter, for who quotes it, and to open their page"), ("Find", "a father, for his volume alone")],
    },
    Guide {
        id: "river",
        says: "A few great words, and how much there is of each from book to book.",
        key: &[
            Sign("band", "Wider is more of the word for the book’s length: for each thousand verses, evened out with the books beside it"),
            Words("It’s the Hebrew or Greek word that’s counted, however your Bible puts it"),
        ],
        acts: &[("Click", "a word, for the books that have it most"), ("Tick", "the words to show")],
    },
    Guide {
        id: "near",
        says: "A word in the middle, and round it the words found in the same verses more often than chance would have them there.",
        key: &[
            Sign("tie", "Nearer the middle is a stronger tie"),
            Sign("sizes", "A larger word and a thicker line: more verses with both"),
            Words("Words common everywhere are left out"),
        ],
        acts: &[("Click", "a word, to see the verses"), ("Find", "another word, to put it in the middle")],
    },
];

pub fn guide(id: &str) -> Option<&'static Guide> {
    GUIDES.iter().find(|g| g.id == id)
}

/// The key to the books' colours: each part of the Bible in its colour.
fn parts_markup() -> String {
    crate::colours::groups()
        .iter()
        // (the square and its name stay on one line)
        .map(|(n, c)| format!("<span foreground=\"{}\">■</span>\u{a0}{}", crate::colours::css(*c), t(n)))
        .collect::<Vec<_>>()
        .join("   ")
}

fn words(s: &str, class: &[&str]) -> gtk::Label {
    gtk::Label::builder().label(t(s)).xalign(0.0).wrap(true).max_width_chars(36).css_classes(class.iter().map(|c| c.to_string()).collect::<Vec<_>>()).build()
}

pub struct Panel {
    pub root: gtk::ScrolledWindow,
    /// back to what's picked, when something is
    pub to_pick: gtk::Button,
    /// its controls: the page's own, put in with `row` or `change`
    pub change: gtk::Box,
    says: gtk::Label,
    key: gtk::Box,
    acts: gtk::Grid,
    pub parts: gtk::Label,
    far: gtk::Box,
    id: Cell<&'static str>,
    signs: RefCell<Vec<gtk::DrawingArea>>,
}

impl Panel {
    pub fn new(ctx: &Rc<Ctx>, id: &'static str) -> Rc<Panel> {
        let all = gtk::Box::new(gtk::Orientation::Vertical, 12);
        crate::ctx::margins(&all, 18);
        let to_pick = gtk::Button::builder().visible(false).halign(gtk::Align::Start).css_classes(["pill"]).build();
        to_pick.set_widget_name("panel-to-pick");
        all.append(&to_pick);
        let says = gtk::Label::builder().xalign(0.0).wrap(true).max_width_chars(32).css_classes(["body", "drawing-says"]).build();
        says.set_widget_name("drawing-says");
        all.append(&says);
        let section = |name: &str, b: &gtk::Widget| {
            let part = gtk::Box::new(gtk::Orientation::Vertical, 10);
            part.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
            part.append(&words(name, &["heading", "dim-label"]));
            part.append(b);
            all.append(&part);
        };
        let key = gtk::Box::new(gtk::Orientation::Vertical, 9);
        key.set_widget_name("drawing-key");
        section("What you’re seeing", key.upcast_ref());
        let change = gtk::Box::new(gtk::Orientation::Vertical, 8);
        change.set_widget_name("drawing-change");
        section("Change it", change.upcast_ref());
        let acts = gtk::Grid::builder().row_spacing(7).column_spacing(12).build();
        acts.set_widget_name("drawing-acts");
        section("What you can do", acts.upcast_ref());
        let root = gtk::ScrolledWindow::builder().child(&all).hscrollbar_policy(gtk::PolicyType::Never).width_request(340).vexpand(true).build();
        let parts = gtk::Label::builder().xalign(0.0).wrap(true).max_width_chars(36).build();
        let far = gtk::Box::new(gtk::Orientation::Vertical, 3);
        let ramp = crate::connections_art::ramp();
        far.append(&ramp);
        let ends = gtk::CenterBox::new();
        for (i, s) in ["close together", "half the Bible", "far ends"].iter().enumerate() {
            let l = words(s, &["caption", "dim-label"]);
            l.set_wrap(false);
            match i {
                0 => ends.set_start_widget(Some(&l)),
                1 => ends.set_center_widget(Some(&l)),
                _ => ends.set_end_widget(Some(&l)),
            }
        }
        far.append(&ends);
        let p = Rc::new(Panel { root, to_pick, change, says, key, acts, parts, far, id: Cell::new(""), signs: RefCell::default() });
        p.show(id);
        let w = Rc::downgrade(&p);
        ctx.on_colours(move || {
            let Some(p) = w.upgrade() else { return };
            p.parts.set_markup(&parts_markup());
            ramp.queue_draw();
            p.signs.borrow().iter().for_each(gtk::DrawingArea::queue_draw);
        });
        p
    }

    /// Says what this drawing is, and how it's used.
    pub fn show(&self, id: &'static str) {
        let Some(g) = guide(id).filter(|_| self.id.get() != id) else { return };
        self.id.set(id);
        self.says.set_text(&t(g.says));
        while let Some(c) = self.key.first_child() {
            self.key.remove(&c);
        }
        while let Some(c) = self.acts.first_child() {
            self.acts.remove(&c);
        }
        self.signs.borrow_mut().clear();
        self.parts.set_markup(&parts_markup());
        for k in g.key {
            match k {
                Sign(sign, what) => {
                    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
                    let a = crate::connections_art::sign(sign);
                    row.append(&a);
                    let l = words(what, &[]);
                    l.set_max_width_chars(28);
                    l.set_hexpand(true);
                    row.append(&l);
                    self.key.append(&row);
                    self.signs.borrow_mut().push(a);
                }
                Words(s) => self.key.append(&words(s, &[])),
                Far => self.key.append(&self.far),
                Parts => self.key.append(&self.parts),
            }
        }
        for (i, (act, what)) in g.acts.iter().enumerate() {
            let a = words(act, &["heading"]);
            a.set_valign(gtk::Align::Start);
            a.set_wrap(false);
            self.acts.attach(&a, 0, i as i32, 1, 1);
            let w = words(what, &[]);
            w.set_max_width_chars(24);
            w.set_hexpand(true);
            self.acts.attach(&w, 1, i as i32, 1, 1);
        }
    }

    /// Nothing to change: no heading over nothing.
    pub fn changes(&self) {
        if let Some(part) = self.change.parent() {
            part.set_visible(self.change.first_child().is_some());
        }
    }

    /// A control with its name before it, under Change it.
    pub fn row(&self, name: &str, w: &(impl IsA<gtk::Widget> + IsA<gtk::Accessible>)) -> gtk::Box {
        let r = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        let l = words(name, &[]);
        l.set_hexpand(true);
        l.set_max_width_chars(18);
        w.update_property(&[gtk::accessible::Property::Label(&t(name))]);
        w.set_halign(gtk::Align::End);
        w.set_valign(gtk::Align::Center);
        r.append(&l);
        r.append(w);
        self.change.append(&r);
        r
    }
}

/// The zoom, on the drawing itself, in the corner each leaves clear: smaller,
/// all of it, larger.
pub fn zoom(all: &str) -> (gtk::Box, [gtk::Button; 3]) {
    let b = gtk::Box::builder().halign(gtk::Align::Start).valign(gtk::Align::Start).margin_start(12).margin_top(12).css_classes(["linked", "drawing-zoom"]).build();
    b.set_widget_name("zoom-buttons");
    let out = gtk::Button::builder().icon_name("zoom-out-symbolic").tooltip_text(t("Zoom out")).build();
    let fit = gtk::Button::builder().label(t(all)).tooltip_text(t("See it all again (Esc)")).build();
    let on = gtk::Button::builder().icon_name("zoom-in-symbolic").tooltip_text(t("Zoom in (or scroll over the drawing)")).build();
    for w in [&out, &fit, &on] {
        b.append(w);
    }
    (b, [out, fit, on])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{find_named, gtk_test, label_texts};

    #[test]
    fn every_drawing_says_what_it_is_and_only_what_is_so_of_it() {
        for d in crate::connections::ALL {
            let g = guide(d.id).unwrap_or_else(|| panic!("{} says nothing of itself", d.id));
            assert!(!g.key.is_empty() && !g.acts.is_empty(), "{}", d.id);
            for k in g.key {
                if let Sign(s, _) = k {
                    assert!(crate::connections_art::SIGNS.contains(s), "no picture of {s}");
                }
            }
        }
        let mut said: Vec<&str> = vec!["What you’re seeing", "Change it", "What you can do", "Order of the books", "Show a theme", "Choose", "Words from", "The books", "Whole Bible", "Fit", "close together", "half the Bible", "far ends"];
        for g in GUIDES {
            said.push(g.says);
            said.extend(g.acts.iter().flat_map(|a| [a.0, a.1]));
            said.extend(g.key.iter().filter_map(|k| if let Sign(_, s) | Words(s) = k { Some(*s) } else { None }));
        }
        said.extend(crate::connections::ALL.iter().flat_map(|d| [d.name, d.says, d.short]));
        let left: Vec<&&str> = said.iter().filter(|s| !crate::i18n::in_spanish(s)).collect();
        assert!(left.is_empty(), "not in Spanish: {left:#?}");
        // Rivers neither zooms nor moves, and only the first three go down to verses
        let does = |id: &str, act: &str| guide(id).unwrap().acts.iter().any(|a| a.0 == act);
        assert!(!does("rivers", "Scroll") && !does("rivers", "Drag") && !does("hive", "Drag") && !does("ripples", "Drag"));
        assert!(!does("rivers", "Double-click") && !does("hive", "Double-click"), "a book there isn't opened");
        gtk_test(|| {
            let p = Panel::new(&crate::testutil::ctx(), "rainbow");
            let all = |p: &Panel| label_texts(p.root.upcast_ref()).join("|");
            assert!(all(&p).contains("An arc joins two chapters"));
            p.show("rivers");
            let said = all(&p);
            assert!(said.contains("A band joins two books") && !said.contains("arc") && !said.contains("zoom"), "{said}");
            assert!(p.parts.text().contains("Law") && p.parts.is_ancestor(&p.root));
            assert!(find_named(p.root.upcast_ref(), "drawing-says").is_some());
        });
    }
}
