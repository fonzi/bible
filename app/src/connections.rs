//! Connections: the page that opens every drawing of what points to what,
//! grouped by what you're asking, and the switch at the top of each drawing
//! that lists them all. The drawings have pages of their own (crossrefs.rs,
//! versemap.rs, drawings/); this knows their names and the way to each.

use crate::crossrefs_data::{HIVE, RIPPLES, SANKEY, VERSE_MAP};
use crate::ctx::{page, Ctx, Section};
use crate::i18n::t;
use gtk::prelude::*;
use std::rc::Rc;

/// What a drawing is about.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum About {
    Passages,
    People,
    Words,
}

/// Each group: its name, and the question it answers.
const ABOUT: [(About, &str, &str); 3] = [
    (About::Passages, "Passages", "What does this passage point to, and what points to it?"),
    (About::People, "People, places and time", "Who’s with whom, where, and when?"),
    (About::Words, "Words", "Where is a word at home?"),
];

pub struct Drawing {
    pub id: &'static str,
    pub name: &'static str,
    /// what it shows, in a line
    pub says: &'static str,
    /// the same in a few words, for its card
    pub short: &'static str,
    pub about: About,
    /// the drawing of crossrefs.rs it is
    view: Option<u32>,
}

const fn old(id: &'static str, name: &'static str, says: &'static str, short: &'static str, view: u32) -> Drawing {
    Drawing { id, name, says, short, about: About::Passages, view: Some(view) }
}

const fn new(id: &'static str, name: &'static str, says: &'static str, short: &'static str, about: About) -> Drawing {
    Drawing { id, name, says, short, about, view: None }
}

/// Every one, in the order they're listed.
pub const ALL: &[Drawing] = &[
    old("versemap", "Verse map", "The whole Bible on one page. Show a word or a theme and see where it is.", "The whole Bible on one page", VERSE_MAP),
    old("rainbow", "Rainbow", "An arc for each pair of passages that point to each other.", "An arc for each link", 0),
    old("circle", "Circle", "The same, with the books round a ring.", "The books round a ring", 1),
    old("matrix", "Matrix", "A dot for each link. Clusters are books that quote each other.", "A dot for each link", 2),
    old("ripples", "Ripples", "One verse in the middle, and what it leads to.", "What one verse leads to", RIPPLES),
    old("rivers", "Rivers", "How much flows from one book to another.", "What flows from book to book", SANKEY),
    old("hive", "Hive", "Law, prophets, gospels and letters, joined up.", "Law, prophets, gospels, letters", HIVE),
    new("between", "The Way Between", "From one passage to another by cross-references, in the fewest steps.", "From one passage to another", About::Passages),
    new("back", "What It Points Back To", "A New Testament chapter, and the Old Testament verses it points to.", "A chapter’s Old Testament", About::Passages),
    new("people", "Who’s with Whom", "Someone in the middle, and the people named in the same verses.", "Named in the same verses", About::People),
    new("places", "On the Map", "Places that answer each other, joined on the map.", "Places that answer each other", About::People),
    new("time", "Through Time", "Cross-references laid along the years, from Abraham to the apostles.", "Links along the years", About::People),
    new("quoted", "What the Fathers Quoted", "The chapters the church fathers quote, in the volumes you have.", "Chapter by chapter", About::People),
    new("river", "Word River", "How much there is of a word in each book, from Genesis to Revelation.", "Where it swells and thins", About::Words),
    new("near", "Word Neighbours", "The words found with a word more often than chance would have it.", "The company it keeps", About::Words),
];

/// The id of a drawing of crossrefs.rs.
pub fn of_view(view: u32) -> &'static str {
    ALL.iter().find(|d| d.view == Some(view)).map_or("versemap", |d| d.id)
}

pub fn named(id: &str) -> Option<&'static Drawing> {
    ALL.iter().find(|d| d.id == id)
}

/// Goes to a drawing.
pub fn open(ctx: &Rc<Ctx>, id: &str) {
    match named(id).map(|d| d.view) {
        Some(Some(VERSE_MAP)) => ctx.go("versemap"),
        Some(Some(v)) => ctx.show_xref_view(Some(v)),
        Some(None) => {
            ctx.drawing.set(named(id).map_or("people", |d| d.id));
            ctx.go("drawing");
        }
        None => ctx.go("connections"),
    }
}

/// A button that goes to a drawing.
fn to(ctx: &Rc<Ctx>, d: &'static Drawing, child: &impl IsA<gtk::Widget>, class: &str, chosen: impl Fn() + 'static) -> gtk::Button {
    let go = gtk::Button::builder().child(child).css_classes([class]).tooltip_text(t(d.says)).build();
    go.set_widget_name(&format!("drawing-{}", d.id));
    go.update_property(&[gtk::accessible::Property::Label(&t(d.name)), gtk::accessible::Property::Description(&t(d.says))]);
    let c = ctx.clone();
    go.connect_clicked(move |_| {
        chosen();
        // (once the menu it may be in has closed)
        let c = c.clone();
        gtk::glib::idle_add_local_once(move || open(&c, d.id));
    });
    go
}

/// A card's size, the same for all: the owner saw three heights and two
/// widths in one page.
const CARD: (i32, i32) = (128, 168);
const GAP: i32 = 12;

fn card(ctx: &Rc<Ctx>, d: &'static Drawing) -> gtk::Button {
    let inside = gtk::Box::new(gtk::Orientation::Vertical, 4);
    inside.append(&crate::connections_art::picture(d.id));
    inside.append(&gtk::Label::builder().label(t(d.name)).xalign(0.0).wrap(true).width_chars(11).max_width_chars(11).css_classes(["heading"]).build());
    inside.append(&gtk::Label::builder().label(t(d.short)).xalign(0.0).wrap(true).width_chars(11).max_width_chars(13).lines(3).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["caption", "dim-label"]).build());
    let b = to(ctx, d, &inside, "drawing-card", || {});
    b.set_size_request(CARD.0, CARD.1);
    b
}

/// The page's groups: a card for each drawing, with a small picture of it
/// (the owner: "connections should show like this when opened"). Groups of
/// a few stand side by side where there's room, every card in one grid.
fn cards(ctx: &Rc<Ctx>) -> (gtk::Box, Few) {
    let all = gtk::Box::new(gtk::Orientation::Vertical, GAP);
    let few = gtk::Box::new(gtk::Orientation::Horizontal, GAP);
    let mut grids = vec![];
    for (about, name, asks) in ABOUT {
        let mine: Vec<&'static Drawing> = ALL.iter().filter(|d| d.about == about).collect();
        if mine.is_empty() {
            continue;
        }
        let b = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).css_classes(["drawing-group"]).build();
        let head = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        head.append(&gtk::Label::builder().label(t(name)).xalign(0.0).valign(gtk::Align::Baseline).css_classes(["title-4"]).build());
        head.append(&gtk::Label::builder().label(t(asks)).xalign(0.0).valign(gtk::Align::Baseline).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["dim-label"]).build());
        b.append(&head);
        let grid = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).min_children_per_line(2).max_children_per_line(mine.len().min(6) as u32).column_spacing(8).row_spacing(8).homogeneous(true).halign(gtk::Align::Start).valign(gtk::Align::Start).build();
        let (many, count) = (mine.len() > 5, mine.len() as u32);
        for d in mine {
            grid.append(&gtk::FlowBoxChild::builder().child(&card(ctx, d)).focusable(false).build());
        }
        b.append(&grid);
        if many {
            all.append(&b);
        } else {
            few.append(&b);
            grids.push((grid, count));
        }
    }
    if few.first_child().is_some() {
        all.append(&few);
    }
    let few = Few { all: few, grids };
    few.set_narrow(false);
    (all, few)
}

/// The groups of a few: side by side, each in one row, where there's room.
struct Few {
    all: gtk::Box,
    /// and how many are in each
    grids: Vec<(gtk::FlowBox, u32)>,
}

impl Few {
    fn set_narrow(&self, on: bool) {
        self.all.set_orientation(if on { gtk::Orientation::Vertical } else { gtk::Orientation::Horizontal });
        for (g, n) in &self.grids {
            g.set_min_children_per_line(if on { 2 } else { *n });
        }
    }
}

/// The switch's list, a column for each group; `on` is the one that's open.
fn columns(ctx: &Rc<Ctx>, on: &str, chosen: impl Fn() + Clone + 'static) -> gtk::Box {
    let all = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    for (about, name, _) in ABOUT {
        let b = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(2).css_classes(["drawing-group"]).build();
        b.append(&gtk::Label::builder().label(t(name)).xalign(0.0).margin_start(10).margin_bottom(4).css_classes(["caption-heading", "dim-label"]).build());
        for d in ALL.iter().filter(|d| d.about == about) {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            row.append(&gtk::Label::builder().label(t(d.name)).xalign(0.0).hexpand(true).build());
            if on == d.id {
                row.append(&gtk::Image::from_icon_name("object-select-symbolic"));
            }
            let go = to(ctx, d, &row, "flat", chosen.clone());
            go.update_state(&[gtk::accessible::State::Selected(Some(on == d.id))]);
            b.append(&go);
        }
        if b.first_child().is_some_and(|h| h.next_sibling().is_some()) {
            all.append(&b);
        }
    }
    all
}

/// At a drawing's top left: back to the page that shows them all ("I should
/// be able to get back to the connections main view and not just have to
/// rely on the dropdown").
pub fn back(ctx: &Rc<Ctx>) -> gtk::Button {
    let b = gtk::Button::builder().child(&adw::ButtonContent::builder().icon_name("go-previous-symbolic").label(t("Connections")).can_shrink(true).build()).tooltip_text(t("Every drawing, with a picture of each")).build();
    b.set_widget_name("to-connections");
    let c = ctx.clone();
    b.connect_clicked(move |_| c.go("connections"));
    b
}

/// The switch at the top of a drawing: its name, and every other under it.
pub fn switch(ctx: &Rc<Ctx>, on: &str) -> gtk::MenuButton {
    let b = gtk::MenuButton::builder().tooltip_text(t("Another drawing")).build();
    b.set_widget_name("drawing-switch");
    b.add_css_class("heading");
    switched(ctx, &b, on);
    b
}

/// The switch says another drawing is open now.
pub fn switched(ctx: &Rc<Ctx>, b: &gtk::MenuButton, on: &str) {
    let name = named(on).map_or_else(String::new, |d| t(d.name));
    b.set_label(&name);
    b.update_property(&[gtk::accessible::Property::Label(&format!("{}: {name}", t("Drawing")))]);
    let pop = gtk::Popover::new();
    let p = pop.downgrade();
    let all = columns(ctx, on, move || {
        if let Some(p) = p.upgrade() {
            p.popdown();
        }
    });
    let b_ = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let first = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    first.append(&gtk::Image::from_icon_name("view-grid-symbolic"));
    first.append(&gtk::Label::new(Some(&t("All Connections"))));
    let first = gtk::Button::builder().child(&first).css_classes(["flat"]).build();
    first.set_widget_name("drawing-all");
    first.update_property(&[gtk::accessible::Property::Label(&t("All Connections"))]);
    let (c, p) = (ctx.clone(), pop.downgrade());
    first.connect_clicked(move |_| {
        if let Some(p) = p.upgrade() {
            p.popdown();
        }
        let c = c.clone();
        gtk::glib::idle_add_local_once(move || c.go("connections"));
    });
    b_.append(&first);
    b_.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    b_.append(&all);
    crate::ctx::margins(&b_, 6);
    pop.set_child(Some(&b_));
    b.set_popover(Some(&pop));
}

pub struct Connections {
    ctx: Rc<Ctx>,
    root: adw::ToolbarView,
    count: gtk::Label,
    few: Few,
}

impl Connections {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<Connections> {
        let b = gtk::Box::new(gtk::Orientation::Vertical, 18);
        crate::ctx::margins(&b, 12);
        let count = gtk::Label::builder().xalign(0.0).wrap(true).css_classes(["dim-label"]).build();
        b.append(&count);
        let (all, few) = cards(ctx);
        b.append(&all);
        let scroll = gtk::ScrolledWindow::builder().child(&adw::Clamp::builder().maximum_size(1240).tightening_threshold(1240).child(&b).build()).hscrollbar_policy(gtk::PolicyType::Never).build();
        let (root, _) = page(ctx, "Connections", "", &scroll);
        Rc::new(Connections { ctx: ctx.clone(), root, count, few })
    }
}

impl Section for Connections {
    fn id(&self) -> &'static str {
        "connections"
    }
    fn title(&self) -> &'static str {
        crate::i18n::ts("Connections")
    }
    fn icon(&self) -> &'static str {
        "view-grid-symbolic"
    }
    fn widget(&self) -> gtk::Widget {
        self.root.clone().upcast()
    }
    fn set_narrow(&self, on: bool) {
        self.few.set_narrow(on);
    }
    fn shown(&self) {
        let n = crate::crossrefs_data::grouped(bible_core::crossrefs::all().len());
        self.count.set_text(&t("{n} places where one passage points to another.").replace("{n}", &n));
        let _ = &self.ctx;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{find_named, gtk_test, label_texts, pump};

    #[test]
    fn every_drawing_has_one_name_and_a_way_to_it() {
        for d in ALL {
            assert_eq!(ALL.iter().filter(|x| x.id == d.id || x.name == d.name).count(), 1, "{}", d.id);
            assert!(!d.says.is_empty());
        }
        for (v, name) in crate::crossrefs_data::VIEWS.iter().enumerate() {
            assert_eq!(named(of_view(v as u32)).unwrap().name, *name, "the same name everywhere");
        }
    }

    #[test]
    fn the_page_lists_them_all_and_the_switch_does_too() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let asked = Rc::new(std::cell::RefCell::new(vec![]));
            let a = asked.clone();
            ctx.set_show_xref_view(move |v| a.borrow_mut().push(v));
            let p = Connections::new(&ctx);
            p.shown();
            let words = label_texts(p.root.upcast_ref());
            let s = switch(&ctx, "matrix");
            assert_eq!(s.label().as_deref(), Some("Matrix"));
            let menu = s.popover().unwrap();
            for d in ALL {
                assert!(words.iter().any(|w| w == d.name), "{} isn’t on the page", d.name);
                assert!(find_named(menu.upcast_ref(), &format!("drawing-{}", d.id)).is_some(), "{} isn’t under the switch", d.name);
            }
            find_named(menu.upcast_ref(), "drawing-circle").and_downcast::<gtk::Button>().unwrap().emit_clicked();
            pump();
            assert_eq!(asked.borrow().as_slice(), [Some(1)]);
        });
    }
}
