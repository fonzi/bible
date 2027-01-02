//! Characters: everyone the Bible names, in the Reading room. The list (by
//! letter, by kind, by search), and a page for each: who they are, their
//! family and every verse that names them. Also what the family tree and the
//! reader say about someone.
//!
//! Only what the source's data gives. Someone is always their own entry:
//! where a name is shared, the first verse that names them is beside it.

use crate::article::Want;
use crate::ctx::Ctx;
use crate::i18n::t;
use crate::sections::folding;
use crate::wiki::{From, Who};
use adw::prelude::*;
use bible_core::people::{people, Kind, Person, Tie, ERAS};
use bible_core::refs::parse_osis;
use gtk::glib;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// How many a page of the list, or a step of the verses, holds.
const PAGE: usize = 50;

/// The filters over the list: a name, and the kind (None: everyone).
const KINDS: [(&str, Option<Kind>); 4] = [("Everyone", None), ("Angels", Some(Kind::Angel)), ("Demons", Some(Kind::Demon)), ("Other gods", Some(Kind::OtherGod))];

/// "Tribe of Levi", or a land.
fn tribe(of: &str) -> String {
    match of.strip_prefix("Tribe of ") {
        Some(name) => format!("{} {}", t("Tribe of"), bible_core::people::said(name)),
        None => t(of),
    }
}

/// In a line: what they were, when, and which tribe or people.
pub fn who(p: &Person) -> String {
    let what = match p.kind {
        Kind::God => return t("In the beginning God created the heaven and the earth"),
        Kind::Angel => return t("Angel"),
        Kind::Demon => return t("Demon"),
        Kind::OtherGod => return t("A god of the nations"),
        Kind::Person if p.people => t("A people"),
        Kind::Person if p.role.is_empty() && p.unsaid => String::new(),
        Kind::Person if p.role.is_empty() => t(if p.woman { "Woman" } else { "Man" }),
        Kind::Person => t(&p.role),
    };
    let mut out = vec![what];
    out.retain(|w| !w.is_empty());
    out.extend(p.tribe.is_empty().then_some(None).unwrap_or(Some(tribe(&p.tribe))));
    out.extend(p.era.map(|e| t(ERAS[e])));
    out.join(" · ")
}

/// Their name; where others share it, with who they are beside it: "Mary
/// (mother of Jesus)", "James (son of Zebedee)". By whichever of the family is
/// named most, and only what no namesake could be called too; else the first
/// verse that names them.
pub fn told_apart(p: &Person) -> String {
    static APART: std::sync::OnceLock<std::collections::HashMap<String, String>> = std::sync::OnceLock::new();
    if people().sharing(&p.name) < 2 {
        return p.name.clone();
    }
    let all = APART.get_or_init(|| {
        let list = &people().list;
        let mut same: std::collections::HashMap<&str, Vec<&Person>> = Default::default();
        for q in list.iter().filter(|q| people().sharing(&q.name) > 1) {
            same.entry(&q.name).or_default().push(q);
        }
        let mut out = std::collections::HashMap::new();
        for them in same.values() {
            let called: Vec<Vec<String>> = them.iter().map(|q| by_family(q)).collect();
            for (n, q) in them.iter().enumerate() {
                let own = called[n].iter().find(|c| called.iter().enumerate().all(|(m, o)| m == n || !o.contains(c)));
                let beside = own.cloned().or_else(|| q.first().map(|r| r.to_string()));
                out.insert(q.id.clone(), beside.map_or(q.name.clone(), |b| format!("{} ({b})", q.name)));
            }
        }
        out
    });
    all.get(&p.id).cloned().unwrap_or_else(|| p.name.clone())
}

/// Whether a verse's words have their name, or another name of theirs: the
/// data has Judah on verses about the Jews, and Judaea, and gives "Jews" and
/// "David" among his names.
pub fn called_in(p: &Person, text: &str) -> bool {
    let his = |n: &&String| p.english != "Judah" || !["Jew", "Jews", "David"].contains(&n.as_str());
    std::iter::once(&p.name).chain(std::iter::once(&p.english)).chain(&p.also).filter(his).any(|n| text.split(|c: char| !c.is_alphabetic()).any(|w| w == n))
}

/// What someone is to each of their family, the best known first: "mother of
/// Jesus". Only what's certain.
fn by_family(p: &Person) -> Vec<String> {
    if p.people || p.unsaid || p.kind != Kind::Person {
        return vec![];
    }
    let list = &people().list;
    let mut all: Vec<(usize, String)> = vec![];
    let mut say = |ties: &[Tie], her: &str, his: &str, weight: usize| {
        for x in ties.iter().filter(|x| !x.perhaps && !x.ancestor) {
            let q = &list[x.who];
            if q.name != p.name && !q.unnamed() && !supposed(p, q) {
                all.push((q.refs.len() * weight, format!("{} {}", t(if p.woman { her } else { his }), q.name)));
            }
        }
    };
    say(&p.parents, "daughter of", "son of", 4);
    say(&p.mates, "wife of", "husband of", 3);
    say(&p.children, "mother of", "father of", 2);
    say(&p.siblings, "sister of", "brother of", 1);
    all.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    all.into_iter().map(|(_, s)| s).collect()
}

/// What one is to the other, in words: "Mary is the mother of Jesus."
fn tie_words(a: &Person, ib: usize) -> Option<String> {
    let b = &people().list[ib];
    if supposed(a, b) {
        let (joseph, jesus) = if a.name == "Jesus" { (b, a) } else { (a, b) };
        return Some(format!("{} {} {}: {}.", jesus.name, t("was the son of"), joseph.name, t("“as was supposed”, Luke 3:23")));
    }
    if people().by_another_name(people().find(&a.id)?, ib) {
        return Some(t("Genesis calls him only the serpent. Revelation calls that serpent the Devil, and Satan: so the line is dotted."));
    }
    if a.kind == Kind::God && b.id == JESUS {
        return Some(t("The text calls Jesus the Son of God."));
    }
    let find = |ties: &[Tie], her: &str, his: &str| {
        ties.iter().find(|x| x.who == ib).map(|x| {
            let what = t(if x.ancestor { "a descendant of" } else if a.woman { her } else { his });
            format!("{} {} {what} {}.", a.name, t(if x.perhaps { "is perhaps" } else { "is" }), b.name)
        })
    };
    find(&a.children, "the mother of", "the father of").or_else(|| find(&a.parents, "a daughter of", "a son of")).or_else(|| find(&a.mates, "the wife of", "the husband of")).or_else(|| find(&a.siblings, "a sister of", "a brother of"))
}

pub const JESUS: &str = "Jesus@Isa.7.14";

/// Two people, and what joins them: what one is to the other, and every verse
/// that names both.
pub fn pair(ctx: &Rc<Ctx>, a: usize, b: usize, go: Rc<dyn Fn(usize)>) -> gtk::Box {
    let list = &people().list;
    let col = gtk::Box::new(gtk::Orientation::Vertical, 10);
    col.set_widget_name("character-pair");
    // the better known second: "Mary and Jesus" (or as the text says it)
    let name = gtk::Label::builder().label(format!("{} {} {}", list[a].name, t("and"), list[b].name)).xalign(0.0).wrap(true).css_classes(["title-2"]).build();
    name.set_widget_name("pair-name");
    col.append(&name);
    if let Some(w) = tie_words(&list[a], b).or_else(|| tie_words(&list[b], a)) {
        let l = gtk::Label::builder().label(w).xalign(0.0).wrap(true).build();
        l.set_widget_name("pair-tie");
        col.append(&l);
    }
    // each of them, a press away
    let who_list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["boxed-list"]).build();
    for i in [a, b] {
        let row = adw::ActionRow::builder().title(glib::markup_escape_text(&told_apart(&list[i]))).subtitle(glib::markup_escape_text(&who(&list[i]))).activatable(true).build();
        row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
        let go = go.clone();
        row.connect_activated(move |_| {
            let go = go.clone();
            glib::idle_add_local_once(move || go(i));
        });
        who_list.append(&row);
    }
    col.append(&who_list);
    let refs = people().both(a, b);
    if refs.is_empty() {
        col.append(&small(&t("No verse names them both: their verses are on each one’s page.")));
    } else {
        let inside = verse_rows(ctx, refs.clone(), vec![a, b], PAGE / 5);
        inside.set_widget_name("pair-verses");
        col.append(&folding(ctx, "pair", "bibleapp-book-symbolic", &t("Named together in"), &count(refs.len()), &inside, false));
    }
    col
}

/// Verses to read, some at first and more as asked, with names in bold.
fn verse_rows(ctx: &Rc<Ctx>, refs: Vec<String>, bold: Vec<usize>, page: usize) -> gtk::Box {
    let b = body();
    let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["boxed-list"]).build();
    let more = gtk::Button::builder().css_classes(["flat"]).halign(gtk::Align::Center).build();
    more.set_widget_name("character-more");
    let shown = Rc::new(Cell::new(0));
    let fill = {
        let (ctx, list, more) = (ctx.clone(), list.downgrade(), more.downgrade());
        move || {
            let (Some(list), Some(more)) = (list.upgrade(), more.upgrade()) else { return };
            let to = (shown.get() + page).min(refs.len());
            let bible = ctx.bible();
            let them: Vec<&Person> = bold.iter().map(|i| &people().list[*i]).collect();
            for r in refs[shown.get()..to].iter().filter_map(|r| parse_osis(r)) {
                let text = bible.as_ref().and_then(|m| m.verse_plain(&r.book, r.chapter, r.verse)).unwrap_or_default();
                let row = adw::ActionRow::builder().title(glib::markup_escape_text(&r.to_string())).subtitle(verse_markup(&them, &text)).activatable(true).build();
                row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
                row.set_tooltip_text(Some(&t("Read it in the Bible")));
                let c = ctx.clone();
                row.connect_activated(move |_| c.open_ref(&r));
                list.append(&row);
            }
            shown.set(to);
            let left = refs.len() - to;
            more.set_visible(left > 0);
            more.set_label(&format!("{} ({left})", t("Show More")));
        }
    };
    fill();
    more.connect_clicked(move |_| fill());
    b.append(&list);
    b.append(&more);
    b
}

/// Why someone stands where they do on the tree when no time is given for
/// them: said plainly, so the place isn't taken for a date.
pub fn no_date(i: usize) -> Option<String> {
    let list = &people().list;
    let p = &list[i];
    if p.era.is_some() || [Kind::God, Kind::Angel, Kind::Demon].contains(&p.kind) {
        return None;
    }
    let named = |p: &Person| p.first().map(|r| r.to_string()).unwrap_or_default();
    let why = if p.layer == 0 {
        // on Adam's line: after who they come from
        let beside = p.mates.first().or(p.siblings.first()).or(p.children.first()).map(|x| list[x.who].name.clone());
        match (p.up, beside) {
            (Some(u), _) => format!("{} {}{}", t("They stand after"), list[u].name, t(", whose line they’re on.")),
            (None, Some(b)) => format!("{} {b}, {}", t("They stand beside"), t("their family.")),
            (None, None) => t("They stand with their family."),
        }
    } else if p.layer == 1 {
        let mut root = i;
        while let Some(u) = list[root].up {
            root = u;
        }
        // everyone who comes from there
        let kin: Vec<&Person> = list.iter().filter(|q| {
            let mut at = *q;
            while let Some(u) = at.up {
                at = &list[u];
            }
            std::ptr::eq(at, &list[root])
        }).collect();
        if kin.iter().any(|q| q.era.is_some()) {
            t("They stand with their family, whose time is known in part.")
        } else {
            let first = kin.into_iter().filter_map(|q| Some((q.first()?, q))).min_by_key(|(r, _)| order(r)).map(|(_, q)| q).unwrap_or(p);
            format!("{} {}.", t("Their family stands where the text first names one of them:"), named(first))
        }
    } else {
        format!("{} {}.", t("They stand where the text first names them:"), named(p))
    };
    Some(why)
}

/// Where a verse comes in the Bible.
fn order(r: &bible_core::refs::Ref) -> (usize, u16, u16) {
    let books = &bible_core::v11n::kjv().books;
    (books.iter().position(|b| b.osis == r.book).unwrap_or(usize::MAX), r.chapter, r.verse)
}

/// Their family, as rows: what they are to them, and who.
pub fn family(p: &Person) -> Vec<(String, Vec<Tie>)> {
    let list = &people().list;
    let mut out = vec![];
    let (parents, before): (Vec<Tie>, Vec<Tie>) = p.parents.iter().partition(|t| !t.ancestor);
    let mut row = |one: &str, many: &str, ties: Vec<Tie>| {
        if !ties.is_empty() {
            out.push((t(if ties.len() == 1 { one } else { many }), ties));
        }
    };
    row("Parent", "Parents", parents);
    row("Ancestor", "Ancestors", before);
    // by who they are: Jesse was once a wife, for someone the text calls
    // neither man nor woman
    let of = |f: fn(&Person) -> bool| p.mates.iter().all(|t| f(&list[t.who]));
    let (one, many) = if of(|m| m.woman) { ("Wife", "Wives") } else if of(|m| !m.woman && !m.unsaid) { ("Husband", "Husbands") } else { ("Married to", "Married to") };
    row(one, many, p.mates.clone());
    let child = |t: &Tie| list[t.who].woman;
    row(if p.children.iter().all(child) { "Daughter" } else { "Son" }, "Children", p.children.clone());
    row(if p.siblings.iter().all(child) { "Sister" } else { "Brother" }, "Brothers and sisters", p.siblings.clone());
    out
}

/// Joseph and Jesus: father and son "as was supposed", the text says.
pub fn supposed(a: &Person, b: &Person) -> bool {
    let (joseph, jesus) = ("Joseph@Mat.1.16", JESUS);
    (a.id == joseph && b.id == jesus) || (a.id == jesus && b.id == joseph)
}

/// Some of the family as links, `person:12`; `perhaps` where it isn't certain.
fn links(of: &Person, ties: &[Tie]) -> String {
    // the certain first, and "perhaps" after the name it's about: before the
    // first of many, it seemed to be about them all
    let mut ties = ties.to_vec();
    ties.sort_by_key(|t| t.perhaps);
    ties.iter()
        .map(|x| {
            let p = &people().list[x.who];
            let name = format!("<a href=\"person:{}\">{}</a>", x.who, glib::markup_escape_text(&p.name));
            // "Father of Lazarus": a person, but no name
            let name = if p.unnamed() { format!("{name} ({})", t("not named")) } else { name };
            if supposed(of, p) {
                format!("{name} ({})", crate::wiki::verse_links(&glib::markup_escape_text(&t("“as was supposed”, Luke 3:23"))))
            } else if of.siblings.iter().any(|t| t.who == x.who) && people().half(of, p) {
                format!("{name} ({})", t("half"))
            } else if x.perhaps {
                format!("{name} ({})", t("perhaps"))
            } else {
                name
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// A verse with their names in bold.
fn verse_markup(them: &[&Person], text: &str) -> String {
    let all: Vec<&Person> = them.to_vec();
    marked(&all, text, |_, n| format!("<b>{n}</b>"))
}

/// A verse with the one a page is on in bold, and everyone else it names to
/// press.
fn verse_links(own: usize, r: &bible_core::Ref, text: &str) -> String {
    let all = people();
    let p = &all.list[own];
    let god = all.list.iter().position(|q| q.kind == Kind::God);
    let others = all.in_verse(&r.book, r.chapter, r.verse).iter().copied().chain(god).filter(|o| *o != own);
    let them: Vec<&Person> = std::iter::once(p).chain(others.map(|o| &all.list[o])).collect();
    marked(&them, text, |who, n| match all.find(&who.id).filter(|o| *o != own) {
        Some(o) => format!("<a href=\"person:{o}\">{n}</a>"),
        None => format!("<b>{n}</b>"),
    })
}

/// Each of their names in a verse, as `how` writes it.
fn marked(them: &[&Person], text: &str, how: impl Fn(&Person, &str) -> String) -> String {
    let mut names: Vec<(&str, &Person)> = vec![];
    for p in them {
        names.extend(std::iter::once(p.name.as_str()).chain(std::iter::once(p.english.as_str())).chain(p.also.iter().map(String::as_str)).filter(|n| !n.is_empty()).map(|n| (n, *p)));
        if p.kind == Kind::God {
            names.extend(["Jehovah God", "LORD God", "Lord GOD", "Yahweh God", "Jehovah", "Yahweh", "LORD", "Lord", "GOD", "God"].map(|n| (n, *p)));
        }
    }
    // "Jehovah God" before "Jehovah"
    names.sort_by_key(|n| std::cmp::Reverse(n.0.len()));
    let mut out = String::new();
    let mut rest = text;
    'text: while !rest.is_empty() {
        let starts = !out.ends_with(|c: char| c.is_alphanumeric());
        for (n, p) in &names {
            if starts && rest.starts_with(n) && !rest[n.len()..].starts_with(|c: char| c.is_alphanumeric()) {
                out.push_str(&how(p, &glib::markup_escape_text(n)));
                rest = &rest[n.len()..];
                continue 'text;
            }
        }
        let c = rest.chars().next().unwrap();
        out.push_str(&glib::markup_escape_text(&c.to_string()));
        rest = &rest[c.len_utf8()..];
    }
    out
}

/// Where the text calls Jesus the Son of God.
const SON: &[&str] = &["Mark.1.1", "Luke.1.35", "John.3.16", "Rom.1.4"];

/// Why a line comes from God to the angels and demons, in verses.
const MADE: &[&str] = &["Col.1.16", "Gen.1.31"];
const FELL: &[&str] = &["Col.1.16", "Gen.1.31", "2Pet.2.4", "Jude.1.6"];

fn small(text: &str) -> gtk::Label {
    gtk::Label::builder().label(text).xalign(0.0).wrap(true).css_classes(["dim-label"]).build()
}

/// How much of a dictionary's entry a page shows.
const ENTRY: usize = 420;

/// `text` cut after a whole word, if it's longer than `most` letters.
fn cut(text: &str, most: usize) -> Option<String> {
    let at = text.char_indices().nth(most)?.0;
    let end = text[..at].rfind(char::is_whitespace).unwrap_or(at);
    Some(format!("{}…", text[..end].trim_end_matches([',', ';', ':', ' '])))
}

/// "Son of Amram and Jochebed. Brother of Aaron. Husband of Zipporah. Named in
/// 785 verses, from Exodus to Revelation.": what the verses say, and only what
/// is certain.
#[cfg(test)]
pub fn in_words(p: &Person) -> String {
    words_of(p, |_, n| n.to_string())
}

/// The same, with each name as `how` writes it.
fn words_of(p: &Person, how: impl Fn(usize, &str) -> String) -> String {
    let list = &people().list;
    let sure = |ties: &[Tie]| -> Vec<usize> { ties.iter().filter(|x| !x.perhaps && !x.ancestor && !supposed(p, &list[x.who]) && !list[x.who].unnamed()).map(|x| x.who).collect() };
    let and = |who: &[usize]| {
        let n: Vec<String> = who.iter().take(3).map(|q| how(*q, &list[*q].name)).collect();
        let more = who.len().saturating_sub(3);
        match (n.len(), more) {
            (1, _) => n[0].to_string(),
            (_, 0) => format!("{} {} {}", n[..n.len() - 1].join(", "), t("and"), n[n.len() - 1]),
            _ => format!("{} {} {more} {}", n.join(", "), t("and"), t("more")),
        }
    };
    let mut out = vec![];
    let mut say = |what: &str, ties: &[Tie]| {
        let who = sure(ties);
        if !who.is_empty() {
            out.push(format!("{} {}.", t(what), and(&who)));
        }
    };
    if !p.people && !p.unsaid {
        say(if p.woman { "Daughter of" } else { "Son of" }, &p.parents);
        let (halves, whole): (Vec<Tie>, Vec<Tie>) = p.siblings.iter().partition(|x| people().half(p, &list[x.who]));
        say(if p.woman { "Sister of" } else { "Brother of" }, &whole);
        say(if p.woman { "Half-sister of" } else { "Half-brother of" }, &halves);
        say(if p.woman { "Wife of" } else { "Husband of" }, &p.mates);
        say(if p.woman { "Mother of" } else { "Father of" }, &p.children);
    }
    let books = p.books();
    if let (Some(a), Some(z)) = (books.first(), books.last()) {
        let n = p.refs.len();
        let where_ = if books.len() == 1 { format!("{} {}", t("in"), a.0) } else { format!("{} {} {} {}", t("from"), a.0, t("to"), z.0) };
        out.push(format!("{} {}, {where_}.", t("Named in"), count(n)));
    }
    out.join(" ")
}

/// Easton's Bible Dictionary on them, a click away: it's one man's telling,
/// so it's under his name and not on the page as the app's own.
fn easton(ctx: &Rc<Ctx>, all: &'static [String]) -> gtk::Box {
    let l = gtk::Label::builder().use_markup(true).label(crate::wiki::verse_links(&glib::markup_escape_text(&all.join("\n\n")))).xalign(0.0).wrap(true).selectable(true).build();
    l.set_widget_name("character-easton");
    verses_open(ctx, &l);
    let by = gtk::Label::builder().label(t("M. G. Easton, Illustrated Bible Dictionary, 1897, in his own words and by his own lights")).xalign(0.0).wrap(true).css_classes(["caption", "dim-label"]).build();
    let inside = body();
    inside.append(&by);
    inside.append(&l);
    folding(ctx, "easton", "accessories-dictionary-symbolic", &t("Easton’s dictionary"), "1897", &inside, true)
}

/// What's under a folding heading, in from its edge.
fn body() -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 8);
    b.set_margin_start(6);
    b.set_margin_bottom(8);
    b
}

/// The verses that name someone, and those of the others with the name: how
/// an article is known to be about them.
fn known_by(i: usize, same: &[usize]) -> Who {
    let verses = |o: usize| people().list[o].refs.iter().filter_map(|r| parse_osis(r)).map(|r| (r.book, r.chapter, r.verse)).collect::<std::collections::HashSet<_>>();
    let p = &people().list[i];
    let mine = verses(i);
    Who {
        names: std::iter::once(p.english.clone()).chain(p.also.iter().filter(|a| **a != p.english).cloned()).collect(),
        book: p.first().map(|r| r.english_name()).unwrap_or_default(),
        whose: {
            let to = |ties: &[Tie], what: &str| ties.iter().find(|t| !t.ancestor && !people().list[t.who].unnamed()).map(|t| format!("{what} of {}", people().list[t.who].english));
            to(&p.parents, if p.woman { "daughter" } else { "son" }).or_else(|| to(&p.mates, if p.woman { "wife" } else { "husband" })).or_else(|| to(&p.children, if p.woman { "mother" } else { "father" })).unwrap_or_default()
        },
        others: same.iter().map(|o| verses(*o).difference(&mine).cloned().collect()).collect(),
        verses: mine,
    }
}

/// "No date given", in a box of its own: it's the first thing to know of
/// someone found on the tree under a time.
fn undated(i: usize) -> Option<gtk::Box> {
    let why = no_date(i)?;
    let b = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    b.set_widget_name("character-no-date");
    b.add_css_class("no-date");
    let icon = gtk::Image::from_icon_name("dialog-information-symbolic");
    icon.set_valign(gtk::Align::Start);
    let words = gtk::Box::new(gtk::Orientation::Vertical, 2);
    words.append(&gtk::Label::builder().label(t("No date given")).xalign(0.0).css_classes(["heading"]).build());
    words.append(&gtk::Label::builder().label(why).xalign(0.0).wrap(true).build());
    b.append(&icon);
    b.append(&words);
    Some(b)
}

/// The same for someone by their id, for the tests of the articles.
#[cfg(test)]
pub fn who_is(id: &str) -> Who {
    let i = people().find(id).unwrap_or_else(|| panic!("{id}"));
    let same: Vec<usize> = (0..people().list.len()).filter(|o| *o != i && people().list[*o].name == people().list[i].name).collect();
    known_by(i, &same)
}

/// The 1911 Britannica's articles on those it lists under more than their
/// name: each looked up on Wikisource. "Jesus" by itself finds nothing there.
const BRITANNICA: &[(&str, &str)] = &[
    ("Jesus@Isa.7.14", "Jesus Christ"),
    ("Mary@Mat.1.16", "Mary"),
    ("Joseph@Mat.1.16", "Joseph (New Testament)"),
    ("Joseph@Gen.30.24", "Joseph (Old Testament)"),
    ("David@Rut.4.17", "David (king of Judah)"),
    ("Paul@Act.7.58", "Paul, the Apostle"),
    ("Peter@Mat.4.18", "Peter, St"),
    ("John@Mat.4.21", "John, the Apostle"),
    ("John@Mat.3.1", "John the Baptist"),
    ("Andrew@Mat.4.18", "Andrew"),
    ("Bartholomew@Mat.10.3", "Bartholomew, Saint"),
    ("Matthew@Mat.9.9", "Matthew, St"),
    ("Thomas@Mat.10.3", "Thomas, St"),
    ("Judas@Mat.10.4", "Judas Iscariot"),
    ("Mark@Act.12.12", "Mark, St"),
    ("Luke@2Co.13.13", "Luke"),
    ("Stephen@Act.6.5", "Stephen, St"),
    ("Mary_Magdalene@Mat.27.56", "Mary Magdalene"),
    ("Pilate@Mat.27.2", "Pilate, Pontius"),
    ("Satan@Deu.13.13", "Devil"),
];

/// Wikipedia's articles on the best known, whom others share a name with or
/// whom it calls something else. (Each is looked up again by the test
/// `download_urls_the_article_on_everyone_well_known`.)
pub const WIKIPEDIA: &[(&str, &str)] = &[
    ("Israel@Gen.25.26", "Jacob"),
    ("Jesus@Isa.7.14", "Jesus"),
    ("Judah@Gen.29.35", "Judah (son of Jacob)"),
    ("David@Rut.4.17", "David"),
    ("Moses@Exo.2.10", "Moses"),
    ("Aaron@Exo.4.14", "Aaron"),
    ("Levi@Gen.29.34", "Levi"),
    ("Saul@1Sa.9.2", "Saul"),
    ("Abraham@Gen.11.26", "Abraham"),
    ("Solomon@2Sa.5.14", "Solomon"),
    ("Joseph@Gen.30.24", "Joseph (Genesis)"),
    ("Joseph@Mat.1.16", "Saint Joseph"),
    ("Joshua@Exo.17.9", "Joshua"),
    ("Paul@Act.7.58", "Paul the Apostle"),
    ("Peter@Mat.4.18", "Saint Peter"),
    ("Benjamin@Gen.35.18", "Benjamin"),
    ("Ephraim@Gen.41.52", "Ephraim"),
    ("Jeremiah@2Ch.35.25", "Jeremiah"),
    ("Isaac@Gen.17.19", "Isaac"),
    ("Samuel@1Sa.1.20", "Samuel"),
    ("Joab@1Sa.26.6", "Joab"),
    ("Hezekiah@2Ki.16.20", "Hezekiah"),
    ("Manasseh@Gen.41.51", "Manasseh (tribal patriarch)"),
    ("Manasseh@2Ki.20.21", "Manasseh of Judah"),
    ("Absalom@2Sa.3.3", "Absalom"),
    ("Elijah@1Ki.17.1", "Elijah"),
    ("John@Mat.3.1", "John the Baptist"),
    ("John@Mat.4.21", "John the Apostle"),
    ("Nebuchadnezzar@2Ki.24.1", "Nebuchadnezzar II"),
    ("Satan@Deu.13.13", "Satan"),
    ("Reuben@Gen.29.32", "Reuben (son of Jacob)"),
    ("Esau@Gen.25.25", "Esau"),
    ("Jonathan@1Sa.13.2", "Jonathan (son of Saul)"),
    ("Jeroboam@1Ki.11.26", "Jeroboam"),
    ("Jeroboam@2Ki.13.13", "Jeroboam II"),
    ("Ahab@1Ki.16.28", "Ahab"),
    ("Daniel@Ezk.14.14", "Daniel (biblical figure)"),
    ("Baal@Num.25.3", "Baal"),
    ("Jehoshaphat@1Ki.15.24", "Jehoshaphat"),
    ("Eleazar@Exo.6.23", "Eleazar"),
    ("Balaam@Num.22.5", "Balaam"),
    ("Gad@Gen.30.11", "Gad (son of Jacob)"),
    ("Isaiah@2Ki.19.2", "Isaiah"),
    ("Zedekiah@2Ki.24.17", "Zedekiah"),
    ("Abner@1Sa.14.50", "Abner"),
    ("Asa@1Ki.15.8", "Asa of Judah"),
    ("Elisha@1Ki.19.16", "Elisha"),
    ("Job@Job.1.1", "Job (biblical figure)"),
    ("Pilate@Mat.27.2", "Pontius Pilate"),
    ("Gideon@Jdg.6.11", "Gideon"),
    ("Mordecai@Est.2.5", "Mordecai"),
    ("Naphtali@Gen.30.8", "Naphtali"),
    ("Josiah@1Ki.13.2", "Josiah"),
    ("Sarah@Gen.11.29", "Sarah"),
    ("Zebulun@Gen.30.20", "Zebulun"),
    ("Noah@Gen.5.29", "Noah"),
    ("Asher@Gen.30.13", "Asher"),
    ("Jehu@1Ki.19.16", "Jehu"),
    ("Laban@Gen.24.29", "Laban (Bible)"),
    ("Esther@Est.2.7", "Esther"),
    ("Haman@Est.3.1", "Haman"),
    ("Rachel@Gen.29.6", "Rachel"),
    ("Jesse@Rut.4.17", "Jesse"),
    ("Simeon@Gen.29.33", "Simeon (son of Jacob)"),
    ("Rehoboam@1Ki.11.43", "Rehoboam"),
    ("Balak@Num.22.2", "Balak"),
    ("Asherah@Exo.34.13", "Asherah"),
    ("Issachar@Gen.30.18", "Issachar"),
    ("Zadok@2Sa.8.17", "Zadok"),
    ("Korah@Exo.6.21", "Korah"),
    ("Samson@Jdg.13.24", "Samson"),
    ("Abimelech@Jdg.8.31", "Abimelech (Judges)"),
    ("Ahaz@2Ki.15.38", "Ahaz"),
    ("Jehoiakim@2Ki.23.34", "Jehoiakim"),
    ("Amaziah@2Ki.12.21", "Amaziah of Judah"),
    ("Lot@Gen.11.27", "Lot (biblical person)"),
    ("Uzziah@2Ki.14.21", "Uzziah"),
    ("Leah@Gen.29.16", "Leah"),
    ("Ahasuerus@Ezr.4.6", "Ahasuerus"),
    ("Eli@1Sa.1.3", "Eli (biblical figure)"),
    ("Nathan@2Sa.7.2", "Nathan (prophet)"),
    ("Rebekah@Gen.22.23", "Rebecca"),
    ("Abiathar@1Sa.22.20", "Abiathar"),
    ("Caleb@Num.13.6", "Caleb"),
    ("Barnabas@Act.4.36", "Barnabas"),
    ("Adam@Gen.2.19", "Adam"),
    ("Ishmael@Gen.16.11", "Ishmael"),
    ("Zerubbabel@1Ch.3.19", "Zerubbabel"),
    ("Ahaziah@2Ki.8.24", "Ahaziah of Judah"),
    ("Baasha@1Ki.15.16", "Baasha of Israel"),
    ("Jephthah@Jdg.11.1", "Jephthah"),
    ("Joash@2Ki.11.2", "Jehoash of Judah"),
    ("Joash@2Ki.13.9", "Jehoash of Israel"),
    ("Adonijah@2Sa.3.4", "Adonijah"),
    ("Herod@Mat.14.1", "Herod Antipas"),
    ("Jonah@2Ki.14.25", "Jonah"),
    ("Timothy@Act.16.1", "Saint Timothy"),
    ("Benaiah@2Sa.8.18", "Benaiah"),
    ("Hiram@2Sa.5.11", "Hiram I"),
    ("Judas@Mat.10.4", "Judas Iscariot"),
    ("Boaz@Rut.2.1", "Boaz"),
    ("Ezra@Ezr.7.1", "Ezra"),
    ("Jehoiachin@2Ki.24.6", "Jeconiah"),
    ("Og@Num.21.33", "Og"),
    ("Uriah@2Sa.11.3", "Uriah the Hittite"),
    ("Amnon@2Sa.3.2", "Amnon"),
    ("Baruch@Jer.32.12", "Baruch ben Neriah"),
    ("Hazael@1Ki.19.15", "Hazael"),
    ("Jehoram@1Ki.22.50", "Jehoram of Judah"),
    ("Joram@2Ki.1.17", "Jehoram of Israel"),
    ("Joshua@Ezr.2.2", "Joshua the High Priest"),
    ("Abijah@1Ki.14.31", "Abijah of Judah"),
    ("Jezebel@1Ki.16.31", "Jezebel"),
    ("Jotham@2Ki.15.5", "Jotham of Judah"),
    ("Mary@Mat.1.16", "Mary, mother of Jesus"),
    ("Naomi@Rut.1.2", "Naomi (biblical figure)"),
    ("Cyrus@2Ch.36.22", "Cyrus the Great"),
    ("James@Mat.4.21", "James the Great"),
    ("Nabal@1Sa.25.3", "Nabal"),
    ("Naboth@1Ki.21.1", "Naboth"),
    ("Ahithophel@2Sa.15.12", "Ahithophel"),
    ("Shem@Gen.5.32", "Shem"),
    ("Silas@Act.15.22", "Silas"),
    ("Sisera@Jdg.4.2", "Sisera"),
    ("Cain@Gen.4.1", "Cain"),
    ("Michal@1Sa.14.49", "Michal"),
    ("Philip@Act.6.5", "Philip the Evangelist"),
    ("Philip@Mat.10.3", "Philip the Apostle"),
    ("Phinehas@Exo.6.25", "Phinehas"),
    ("Amon@2Ki.21.18", "Amon of Judah"),
    ("Athaliah@2Ki.8.26", "Athaliah"),
    ("Abigail@1Sa.25.3", "Abigail"),
    ("Barak@Jdg.4.6", "Barak"),
    ("Jehoahaz@2Ki.10.35", "Jehoahaz of Israel"),
    ("Mary_Magdalene@Mat.27.56", "Mary Magdalene"),
    ("Mephibosheth@2Sa.4.4", "Mephibosheth"),
    ("Sennacherib@2Ki.18.13", "Sennacherib"),
    ("Festus@Act.24.27", "Porcius Festus"),
    ("Omri@1Ki.16.16", "Omri"),
    ("Ruth@Rut.1.4", "Ruth (biblical figure)"),
    ("Tamar@2Sa.13.1", "Tamar (daughter of David)"),
    ("Agrippa@Act.25.13", "Herod Agrippa II"),
    ("Andrew@Mat.4.18", "Andrew the Apostle"),
    ("Bathsheba@2Sa.11.3", "Bathsheba"),
    ("Gehazi@2Ki.4.12", "Gehazi"),
    ("Hagar@Gen.16.1", "Hagar"),
    ("Ish-bosheth@2Sa.2.8", "Ish-bosheth"),
    ("Martha@Luk.10.38", "Martha"),
    ("Miriam@Exo.15.20", "Miriam"),
    ("Thomas@Mat.10.3", "Thomas the Apostle"),
    ("Titus@2Co.2.13", "Saint Titus"),
    ("Bartholomew@Mat.10.3", "Bartholomew the Apostle"),
    ("Matthew@Mat.9.9", "Matthew the Apostle"),
    ("Mark@Act.12.12", "Mark the Evangelist"),
    ("Luke@2Co.13.13", "Luke the Evangelist"),
    ("Stephen@Act.6.5", "Saint Stephen"),
];

/// The title of the article on someone, where that's known beforehand.
pub fn titled(p: &Person, from: From) -> Option<&'static str> {
    // (his names are in no article's list of verses: these are the ones)
    if p.kind == Kind::God {
        return Some(if from == From::Wikipedia { "God in Abrahamic religions" } else { "God" });
    }
    if from == From::Britannica { BRITANNICA } else { WIKIPEDIA }.iter().find(|b| b.0 == p.id).map(|b| b.1)
}

/// Where the article on someone is kept, and the way to get it: false when no
/// article is surely about them.
pub fn article_on(i: usize, from: From) -> (String, std::sync::Arc<dyn Fn() -> std::io::Result<bool> + Send + Sync>) {
    let p = &people().list[i];
    let id: String = p.id.to_lowercase().replace(|c: char| !c.is_ascii_alphanumeric(), "-");
    let key = format!("{}bible-{id}-{}", crate::wiki::PERSON, if from == From::Wikipedia { "wikipedia" } else { "britannica" });
    let title = titled(p, from);
    let k = key.clone();
    let get = std::sync::Arc::new(move || match title {
        Some(title) => crate::wiki::fetch_titled(&k, from, title).map(|_| true),
        None => crate::wiki::fetch_about(&k, from, &told_by(i)),
    });
    (key, get)
}

/// How they're known from the others of the name.
fn told_by(i: usize) -> Who {
    let list = &people().list;
    let p = &list[i];
    let same: Vec<usize> = (0..list.len())
        .filter(|o| {
            // (Mary Magdalene is another Mary)
            let n = &list[*o];
            *o != i && (n.name == p.name || (!n.unnamed() && p.kind == n.kind && n.name.strip_prefix(p.name.as_str()).is_some_and(|r| r.starts_with(' '))))
        })
        .collect();
    known_by(i, &same)
}

/// Two encyclopedias, for the reader to choose: Wikipedia, and the 1911
/// Britannica. Each downloads once and is read here.
fn articles(ctx: &Rc<Ctx>, i: usize) -> Vec<gtk::Box> {
    let p = &people().list[i];
    [(From::Wikipedia, "wikipedia", "Wikipedia", ""), (From::Britannica, "britannica", "Encyclopædia Britannica", "1911")]
        .map(|(from, name, title, year)| {
            let (key, get) = article_on(i, from);
            let want = Want {
                short: None,
                key,
                name: p.name.clone(),
                say: t(if from == From::Wikipedia { "The article on them, with its pictures. It downloads once and then reads offline." } else { "What the encyclopedia of 1911 says of them. It downloads once and then reads offline." }),
                title: String::new(),
                label: t("Get It"),
                none: format!("{title} {} {}: {}", t("has no article on this"), p.name, t("nothing found there names one of their verses.")),
                get,
                others: Some((from, std::sync::Arc::new(move || told_by(i)))),
            };
            let b = body();
            b.set_widget_name(&format!("character-{name}"));
            crate::article::kept_or_offered(ctx, &Rc::new(want), &b);
            folding(ctx, name, "bibleapp-book-symbolic", title, year, &b, false)
        })
        .into()
}

/// What your own Bible dictionary says under this name, in its words; or
/// where to get one. An entry goes by the name, so it can be about others too.
fn dictionary(ctx: &Rc<Ctx>, p: &Person, shared: bool, narrow: bool) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 6);
    b.set_widget_name("character-dictionary");
    let plain: Vec<_> = ctx.lib().of_kind(bible_sword::Kind::Lexicon).into_iter().filter(|m| m.strongs_lang().is_none() && m.is_readable()).collect();
    let entry = plain.iter().find_map(|m| {
        let (key, raw) = m.ld()?.get(&p.english)?;
        let text = bible_sword::markup::plain(m.source_type(), &raw).split_whitespace().collect::<Vec<_>>().join(" ");
        (key.trim().eq_ignore_ascii_case(&p.english) && !text.is_empty()).then(|| (m.clone(), key, text))
    });
    if let Some((m, key, text)) = entry {
        let inside = body();
        if shared {
            inside.append(&small(&format!("{} {}.", t("Its entry for everyone named"), p.name)));
        }
        let short = cut(&text, ENTRY);
        let l = gtk::Label::builder().use_markup(true).label(crate::wiki::verse_links(&glib::markup_escape_text(short.as_deref().unwrap_or(&text)))).xalign(0.0).wrap(true).selectable(true).build();
        verses_open(ctx, &l);
        inside.append(&l);
        if short.is_some() {
            let all = gtk::Button::builder().label(t("Read It All")).halign(gtk::Align::Start).build();
            let c = ctx.clone();
            let (m, key) = (m.clone(), key.clone());
            all.connect_clicked(move |_| c.open_book(&m.name, Some(&key)));
            inside.append(&all);
        }
        b.append(&folding(ctx, "dictionary", "accessories-dictionary-symbolic", &m.description(), "", &inside, false));
    } else if plain.is_empty() && !narrow {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        row.append(&gtk::Label::builder().label(t("A Bible dictionary tells you more about people, places and things. Several are free.")).xalign(0.0).wrap(true).hexpand(true).css_classes(["dim-label"]).build());
        let get = gtk::Button::builder().label(t("Get One")).valign(gtk::Align::Center).build();
        get.set_widget_name("character-get-dictionary");
        let c = ctx.clone();
        get.connect_clicked(move |_| c.open_downloads(bible_sword::Kind::Lexicon));
        row.append(&get);
        b.append(&row);
    } else {
        b.set_visible(false);
    }
    b
}

/// The verses that name them: the first, and more as asked.
fn verses(ctx: &Rc<Ctx>, i: usize, narrow: bool) -> gtk::Box {
    let p = &people().list[i];
    let b = body();
    let n = p.refs.len();
    if !narrow {
        let books: Vec<String> = p.books().into_iter().map(|(b, n)| format!("{n} {} {b}", t("in"))).collect();
        if books.len() > 1 {
            b.append(&small(&books.join(", ")));
        }
    }
    let rows = verse_rows(ctx, p.refs.clone(), vec![i], if narrow { PAGE / 5 } else { PAGE });
    if let Some(l) = rows.first_child() {
        l.set_widget_name("character-verses");
    }
    b.append(&rows);
    folding(ctx, "verses", "bibleapp-book-symbolic", &t("Mentioned in"), &count(n), &b, false)
}

/// How many of those named with someone a page shows at first.
const WITH: usize = 12;

/// Who is named in the same verses, each opening at a press; then those of
/// another time. Not "who they met": the text has no list of that.
fn together(ctx: &Rc<Ctx>, i: usize, go: &Rc<dyn Fn(usize)>) -> Option<gtk::Box> {
    let (with, others) = people().together(i);
    if with.is_empty() && others.is_empty() {
        return None;
    }
    let b = body();
    b.set_widget_name("character-together");
    let part = |head: &str, all: Vec<(usize, Vec<String>)>| {
        if all.is_empty() {
            return;
        }
        b.append(&small(head));
        let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["boxed-list"]).build();
        let all = Rc::new(all);
        let left = all.len().saturating_sub(WITH);
        let more = gtk::Button::builder().label(format!("{} ({left})", t("Show More"))).css_classes(["flat"]).halign(gtk::Align::Start).visible(left > 0).build();
        let fill = {
            let (list, all, go, ctx) = (list.clone(), all.clone(), go.clone(), ctx.clone());
            move |from: usize, to: usize| {
                for (o, verses) in &all[from..to.min(all.len())] {
                    let first = parse_osis(&verses[0]).map(|r| r.to_string()).unwrap_or_default();
                    let says = if verses.len() == 1 { first } else { format!("{} · {} {first}", count(verses.len()), t("first in")) };
                    // opens to those verses, and to who it is
                    let row = adw::ExpanderRow::builder().title(glib::markup_escape_text(&told_apart(&people().list[*o]))).subtitle(glib::markup_escape_text(&says)).build();
                    let to = gtk::Button::builder().icon_name("go-next-symbolic").css_classes(["flat"]).valign(gtk::Align::Center).tooltip_text(format!("{} {}", t("Go to"), people().list[*o].name)).build();
                    to.set_widget_name("together-go");
                    row.add_suffix(&to);
                    let (go, o) = (go.clone(), *o);
                    to.connect_clicked(move |_| {
                        let go = go.clone();
                        glib::idle_add_local_once(move || go(o));
                    });
                    let (c, verses, filled) = (ctx.clone(), verses.clone(), Cell::new(false));
                    row.connect_expanded_notify(move |r| {
                        if r.is_expanded() && !filled.replace(true) {
                            r.add_row(&verse_rows(&c, verses.clone(), vec![i, o], PAGE / 5));
                        }
                    });
                    list.append(&row);
                }
            }
        };
        fill(0, WITH);
        more.connect_clicked(move |m| {
            fill(WITH, usize::MAX);
            m.set_visible(false);
        });
        b.append(&list);
        b.append(&more);
    };
    let n = with.len();
    part(&t("In the same verses:"), with);
    part(&t("In the same verses, but of another time:"), others);
    Some(folding(ctx, "together", "avatar-default-symbolic", &t("Named together"), &if n > 0 { n.to_string() } else { String::new() }, &b, false))
}

/// The verses something on the tree is drawn from, to open.
fn why(ctx: &Rc<Ctx>, refs: &[&str]) -> gtk::Expander {
    let note = gtk::Expander::new(Some(&t("The verses for that")));
    note.set_widget_name("character-why");
    let inside = gtk::Box::new(gtk::Orientation::Vertical, 6);
    inside.set_margin_top(6);
    let bible = ctx.bible();
    for r in refs.iter().filter_map(|r| parse_osis(r)) {
        let text = bible.as_ref().and_then(|m| m.verse_plain(&r.book, r.chapter, r.verse)).unwrap_or_default();
        let row = gtk::Button::builder().css_classes(["flat"]).child(&gtk::Label::builder().use_markup(true).label(format!("<b>{}</b> {}", glib::markup_escape_text(&r.to_string()), glib::markup_escape_text(&text))).wrap(true).xalign(0.0).build()).build();
        let c = ctx.clone();
        row.connect_clicked(move |_| c.open_ref(&r));
        inside.append(&row);
    }
    note.set_child(Some(&inside));
    note
}

pub fn count(n: usize) -> String {
    if n == 1 {
        t("1 verse")
    } else {
        format!("{n} {}", t("verses"))
    }
}

/// The verses in a label's words open.
pub fn verses_open(ctx: &Rc<Ctx>, l: &gtk::Label) {
    pressed(ctx, l, &(Rc::new(|_| {}) as Rc<dyn Fn(usize)>));
}

/// The names and verses in a page's writing open who and what they say.
fn pressed(ctx: &Rc<Ctx>, l: &gtk::Label, go: &Rc<dyn Fn(usize)>) {
    let (c, go) = (ctx.clone(), go.clone());
    l.connect_activate_link(move |l, uri| {
        // (once the press is over: the page it's on is made anew)
        if let Some(i) = uri.strip_prefix("person:").and_then(|i| i.parse().ok()) {
            let go = go.clone();
            glib::idle_add_local_once(move || go(i));
        } else if let Some(r) = bible_core::Ref::from_uri(uri) {
            crate::peek::at(&c, l, &r);
        }
        glib::Propagation::Stop
    });
}

/// All there is on someone: on their page, and (narrower) beside the tree.
/// `go` opens someone else; `tree` shows them there.
pub fn about(ctx: &Rc<Ctx>, i: usize, narrow: bool, go: Rc<dyn Fn(usize)>, tree: Option<Rc<dyn Fn(usize)>>) -> gtk::Box {
    let p = &people().list[i];
    let b = gtk::Box::new(gtk::Orientation::Vertical, if narrow { 10 } else { 16 });
    let name = gtk::Label::builder().label(&p.name).xalign(0.0).wrap(true).css_classes([if narrow { "title-2" } else { "title-1" }]).build();
    name.set_widget_name("character-name");
    b.append(&name);
    b.append(&small(&who(p)));
    // who they were, before anything else: the newcomer and the pastor read
    // three lines of labels and a verse before "Son of Terah"
    if p.kind == Kind::Person {
        let words = words_of(p, |o, n| format!("<a href=\"person:{o}\">{}</a>", glib::markup_escape_text(n)));
        let l = gtk::Label::builder().use_markup(true).label(words).xalign(0.0).wrap(true).build();
        l.set_widget_name("character-facts");
        pressed(ctx, &l, &go);
        b.append(&l);
    }
    if let Some(w) = undated(i) {
        b.append(&w);
    }
    let mut also: Vec<&str> = p.also.iter().map(|a| if p.english == "Paul" && a == "Saul" && p.name != p.english { "Saulo" } else { bible_core::people::said(a) }).filter(|a| *a != p.name).collect();
    also.dedup();
    if !also.is_empty() {
        b.append(&small(&format!("{} {}", t("Also called"), also.join(", "))));
    }
    if let Some(r) = p.first().filter(|_| p.kind != Kind::God) {
        let at = small("");
        at.set_markup(&format!("{} <a href=\"{}\">{}</a>", glib::markup_escape_text(&t(if p.unnamed() { "Not named in the text. First mentioned in" } else { "First named in" })), r.uri(), glib::markup_escape_text(&r.to_string())));
        at.set_widget_name("character-at");
        pressed(ctx, &at, &go);
        b.append(&at);
        // that verse often says who they are: "a man of the Pharisees, named
        // Nicodemus, a ruler of the Jews"
        let text = ctx.bible().and_then(|m| m.verse_plain(&r.book, r.chapter, r.verse)).filter(|x| !x.trim().is_empty());
        if let Some(text) = text {
            let l = gtk::Label::builder().use_markup(true).label(verse_links(i, &r, text.trim())).xalign(0.0).wrap(true).css_classes(["character-first"]).build();
            l.set_widget_name("character-first");
            pressed(ctx, &l, &go);
            b.append(&l);
        }
    }
    if let Some(all) = p.easton() {
        b.append(&easton(ctx, all));
    }
    // others of the same name: which one is this?
    let same: Vec<usize> = (0..people().list.len()).filter(|o| {
        // (Mary Magdalene is another Mary)
        let n = &people().list[*o];
        *o != i && (n.name == p.name || (!n.unnamed() && p.kind == n.kind && n.name.strip_prefix(p.name.as_str()).is_some_and(|r| r.starts_with(' '))))
    }).collect();
    if !same.is_empty() {
        let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["navigation-sidebar"]).build();
        for o in &same {
            let q = &people().list[*o];
            let row = gtk::ListBoxRow::builder().child(&gtk::Label::builder().label(format!("{}\n{}", told_apart(q), who(q))).xalign(0.0).build()).build();
            list.append(&row);
        }
        let pop = gtk::Popover::builder()
            .child(&gtk::ScrolledWindow::builder().child(&list).propagate_natural_height(true).propagate_natural_width(true).max_content_height(360).hscrollbar_policy(gtk::PolicyType::Never).build())
            .build();
        let of_them = same.clone();
        let words = if same.len() == 1 { format!("{} {}", t("There’s another"), p.name) } else { format!("{} {} {}", same.len(), t("others are called"), p.name) };
        let menu = gtk::MenuButton::builder().label(words).popover(&pop).halign(gtk::Align::Start).build();
        menu.set_widget_name("character-same");
        let go = go.clone();
        list.connect_row_activated(move |_, r| {
            pop.popdown();
            let (go, o) = (go.clone(), of_them[r.index() as usize]);
            glib::idle_add_local_once(move || go(o));
        });
        b.append(&menu);
    }

    let fam = family(p);
    let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["boxed-list"]).build();
    list.set_widget_name("character-family");
    for (what, ties) in &fam {
        let l = gtk::Label::builder().use_markup(true).label(links(p, ties)).xalign(0.0).wrap(true).hexpand(true).build();
        pressed(ctx, &l, &go);
        // several names in one label are read as one: say which Tab is on
        let keys = gtk::EventControllerKey::new();
        let c = ctx.clone();
        keys.connect_key_released(move |k, _, _, _| {
            let l = k.widget().and_downcast::<gtk::Label>();
            if let Some(i) = l.and_then(|l| l.current_uri()).and_then(|u| u.strip_prefix("person:")?.parse::<usize>().ok()) {
                c.say(&told_apart(&people().list[i]));
            }
        });
        if ties.len() > 1 {
            l.add_controller(keys);
        }
        let r = gtk::Box::new(gtk::Orientation::Vertical, 2);
        for (side, by) in [(12, 0), (12, 1)] {
            if by == 0 {
                r.set_margin_start(side);
                r.set_margin_end(side);
            } else {
                r.set_margin_top(8);
                r.set_margin_bottom(8);
            }
        }
        r.append(&gtk::Label::builder().label(what).xalign(0.0).css_classes(["caption", "dim-label"]).build());
        r.append(&l);
        list.append(&gtk::ListBoxRow::builder().child(&r).activatable(false).build());
    }
    if !fam.is_empty() {
        let inside = body();
        inside.append(&list);
        b.append(&folding(ctx, "family", "system-users-symbolic", &t("Family"), "", &inside, false));
    }
    if let Some(w) = together(ctx, i, &go) {
        b.append(&w);
    }
    if p.id == JESUS {
        b.append(&small(&t("On the family tree a line leads here from God: the text calls him the Son of God.")));
        b.append(&why(ctx, SON));
    }
    if [Kind::Angel, Kind::Demon].contains(&p.kind) {
        if p.up_perhaps {
            b.append(&small(&t("Who or what this is, churches read in different ways.")));
        }
        let fell = p.kind == Kind::Demon;
        b.append(&small(&t("On the family tree a line leads here from God: made by him, not born of him.")));
        b.append(&why(ctx, if fell { FELL } else { MADE }));
    }
    let does = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    if let Some(tree) = tree {
        let see = gtk::Button::with_label(&t("Family Tree"));
        see.set_widget_name("character-tree");
        see.connect_clicked(move |_| tree(i));
        does.append(&see);
    }
    if does.first_child().is_some() {
        b.append(&does);
    }
    if !p.people && !p.unnamed() && p.kind != Kind::God && p.easton().is_none() {
        b.append(&dictionary(ctx, p, !same.is_empty(), narrow));
    }
    if !p.people && !p.unnamed() {
        for a in articles(ctx, i) {
            b.append(&a);
        }
    }
    b.append(&verses(ctx, i, narrow));
    b.append(&gtk::Label::builder().label(bible_core::people::CREDIT).xalign(0.0).wrap(true).css_classes(["caption", "dim-label"]).build());
    b
}

pub struct Characters {
    ctx: Rc<Ctx>,
    pub root: gtk::Stack,
    search: gtk::SearchEntry,
    kinds: Vec<gtk::ToggleButton>,
    letter: gtk::DropDown,
    list: gtk::ListBox,
    scroll: gtk::ScrolledWindow,
    prev: gtk::Button,
    next: gtk::Button,
    place: gtk::Label,
    page: gtk::ScrolledWindow,
    back: gtk::Button,
    /// who the list holds now, and from which one the page starts
    found: RefCell<Vec<usize>>,
    from: Cell<usize>,
    open: Cell<Option<usize>>,
    /// who was open before, for Back
    trail: RefCell<Vec<usize>>,
    tree: RefCell<Option<Rc<dyn Fn(usize)>>>,
    quiet: Cell<bool>,
    /// opened from a verse: Back goes there
    from_reader: Cell<bool>,
}

impl Characters {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<Characters> {
        let search = gtk::SearchEntry::builder().placeholder_text(t("Find someone")).hexpand(true).build();
        search.set_widget_name("character-search");
        search.update_property(&[gtk::accessible::Property::Label(&t("Find someone"))]);
        let kinds_box = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        kinds_box.add_css_class("linked");
        let mut kinds: Vec<gtk::ToggleButton> = vec![];
        for (name, _) in KINDS {
            let b = gtk::ToggleButton::with_label(&t(name));
            b.set_group(kinds.first());
            b.set_active(kinds.is_empty());
            kinds_box.append(&b);
            kinds.push(b);
        }
        let letters: Vec<String> = std::iter::once(t("A to Z")).chain(('A'..='Z').map(String::from)).collect();
        let letter = gtk::DropDown::from_strings(&letters.iter().map(String::as_str).collect::<Vec<_>>());
        letter.set_tooltip_text(Some(&t("Names starting with a letter")));
        letter.set_widget_name("character-letter");
        let bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        bar.append(&search);
        bar.append(&letter);
        let list = gtk::ListBox::new();
        list.add_css_class("boxed-list");
        list.set_selection_mode(gtk::SelectionMode::None);
        list.set_widget_name("character-list");
        let icon = |name: &str, tip: &str| {
            let b = gtk::Button::from_icon_name(name);
            b.set_tooltip_text(Some(&t(tip)));
            b
        };
        let (prev, next) = (icon("go-previous-symbolic", "Previous page"), icon("go-next-symbolic", "Next page"));
        prev.set_widget_name("character-prev");
        next.set_widget_name("character-next");
        let place = gtk::Label::new(None);
        place.add_css_class("dim-label");
        let foot = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        foot.set_halign(gtk::Align::Center);
        foot.append(&prev);
        foot.append(&place);
        foot.append(&next);
        let col = gtk::Box::new(gtk::Orientation::Vertical, 12);
        kinds_box.set_halign(gtk::Align::Start);
        col.append(&bar);
        // (slides, where fonts are wide and the window isn't)
        col.append(&gtk::ScrolledWindow::builder().child(&kinds_box).vscrollbar_policy(gtk::PolicyType::Never).propagate_natural_width(true).build());
        col.append(&list);
        col.append(&foot);
        let wrap = |child: &gtk::Box| {
            let c = adw::Clamp::builder().maximum_size(760).child(child).margin_top(18).margin_bottom(36).margin_start(18).margin_end(18).build();
            gtk::ScrolledWindow::builder().child(&c).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).hexpand(true).build()
        };
        let scroll = wrap(&col);
        let page = wrap(&gtk::Box::new(gtk::Orientation::Vertical, 0));
        let back = gtk::Button::builder().child(&adw::ButtonContent::builder().icon_name("go-previous-symbolic").label(t("Back")).build()).css_classes(["flat"]).halign(gtk::Align::Start).margin_start(12).margin_top(6).build();
        back.set_widget_name("character-back");
        let one = gtk::Box::new(gtk::Orientation::Vertical, 0);
        one.append(&back);
        one.append(&page);
        let root = gtk::Stack::new();
        root.set_hexpand(true);
        root.add_named(&scroll, Some("list"));
        root.add_named(&one, Some("one"));
        let me = Rc::new(Characters {
            ctx: ctx.clone(),
            root,
            search,
            kinds,
            letter,
            list,
            scroll,
            prev,
            next,
            place,
            page,
            back,
            found: RefCell::new(vec![]),
            from: Cell::new(0),
            open: Cell::new(None),
            trail: RefCell::new(vec![]),
            tree: RefCell::new(None),
            quiet: Cell::new(false),
            from_reader: Cell::new(false),
        });
        let w = Rc::downgrade(&me);
        let again = move || {
            if let Some(m) = w.upgrade().filter(|m| !m.quiet.get()) {
                m.fill();
            }
        };
        for k in &me.kinds {
            let a = again.clone();
            k.connect_toggled(move |k| {
                if k.is_active() {
                    a();
                }
            });
        }
        let a = again.clone();
        me.letter.connect_selected_notify(move |_| a());
        let w = Rc::downgrade(&me);
        // Down: to who was found (it went backwards along the kinds)
        let down = gtk::EventControllerKey::new();
        down.set_propagation_phase(gtk::PropagationPhase::Capture);
        let list = me.list.downgrade();
        down.connect_key_pressed(move |_, k, _, _| {
            let first = list.upgrade().filter(|_| k == gtk::gdk::Key::Down).and_then(|l| l.row_at_index(0));
            if first.is_some_and(|r| r.grab_focus()) { glib::Propagation::Stop } else { glib::Propagation::Proceed }
        });
        me.search.add_controller(down);
        crate::ctx::click_types(&me.search);
        me.search.connect_search_changed(move |_| {
            again();
            // how many: the list changes in silence
            if let Some(m) = w.upgrade().filter(|m| m.search.is_mapped() && !m.search.text().is_empty()) {
                m.ctx.say(&m.place.label());
            }
        });
        let w = Rc::downgrade(&me);
        me.search.connect_activate(move |_| {
            if let Some(m) = w.upgrade() {
                m.fill(); // Enter before the typing settled
                let first = m.found.borrow().first().copied();
                if let Some(i) = first {
                    m.show(i);
                }
            }
        });
        for (b, by) in [(&me.prev, -1i64), (&me.next, 1)] {
            let w = Rc::downgrade(&me);
            b.connect_clicked(move |_| {
                if let Some(m) = w.upgrade() {
                    m.turn(by);
                }
            });
        }
        let w = Rc::downgrade(&me);
        me.list.connect_row_activated(move |_, r| {
            if let Some(m) = w.upgrade() {
                let i = m.found.borrow().get(m.from.get() + r.index() as usize).copied();
                if let Some(i) = i {
                    m.show(i);
                }
            }
        });
        let w = Rc::downgrade(&me);
        me.back.connect_clicked(move |_| {
            if let Some(m) = w.upgrade() {
                m.go_back();
            }
        });
        me.fill();
        me
    }

    /// What "Family Tree" on someone's page does.
    pub fn set_tree(&self, f: impl Fn(usize) + 'static) {
        *self.tree.borrow_mut() = Some(Rc::new(f));
    }

    /// Who the search, the kind and the letter leave.
    fn fill(&self) {
        let list = &people().list;
        let words = self.search.text().trim().to_string();
        let list_all = |m: &Self| {
            m.quiet.set(true);
            m.kinds[0].set_active(true);
            m.letter.set_selected(0);
            m.quiet.set(false);
        };
        let kind = self.kinds.iter().position(|k| k.is_active()).and_then(|i| KINDS[i].1);
        let letter = self.letter.selected().checked_sub(1).map(|n| (b'A' + n as u8) as char);
        let mut found = if words.is_empty() { (0..list.len()).collect() } else { people().search(&words) };
        found.retain(|i| {
            let p = &list[*i];
            kind.is_none_or(|k| k == p.kind) && letter.is_none_or(|l| p.name.starts_with(l))
        });
        // a name typed while only the angels show: someone is still found
        if found.is_empty() && (kind.is_some() || letter.is_some()) && !people().search(&words).is_empty() {
            list_all(self);
            return self.fill();
        }
        *self.found.borrow_mut() = found;
        self.from.set(0);
        self.draw();
    }

    fn turn(&self, by: i64) {
        let last = self.found.borrow().len().saturating_sub(1) / PAGE;
        let at = (self.from.get() / PAGE) as i64 + by;
        self.from.set(at.clamp(0, last as i64) as usize * PAGE);
        self.draw();
        self.scroll.vadjustment().set_value(0.0);
        self.ctx.say(&self.place.label());
        if let Some(r) = self.list.row_at_index(0) {
            r.grab_focus();
        }
    }

    fn draw(&self) {
        while let Some(r) = self.list.first_child() {
            self.list.remove(&r);
        }
        let found = self.found.borrow();
        let from = self.from.get();
        for i in found.iter().skip(from).take(PAGE) {
            let p = &people().list[*i];
            let row = adw::ActionRow::builder().title(glib::markup_escape_text(&told_apart(p))).subtitle(glib::markup_escape_text(&who(p))).activatable(true).build();
            if p.kind != Kind::God {
                row.add_suffix(&gtk::Label::builder().label(count(p.refs.len())).css_classes(["dim-label", "numeric"]).build());
            }
            row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
            self.list.append(&row);
        }
        let n = found.len();
        self.list.set_visible(n > 0);
        self.prev.set_visible(n > PAGE);
        self.next.set_visible(n > PAGE);
        self.prev.set_sensitive(from > 0);
        self.next.set_sensitive(from + PAGE < n);
        self.place.set_label(&match n {
            0 => t("No one by that name"),
            _ if n > PAGE => format!("{}–{} {} {n}", from + 1, (from + PAGE).min(n), t("of")),
            1 => t("1 character"),
            _ => format!("{n} {}", t("characters")),
        });
    }

    /// Someone's page.
    pub fn show(self: &Rc<Self>, i: usize) {
        if let Some(was) = self.open.get().filter(|w| *w != i) {
            self.trail.borrow_mut().push(was);
        }
        self.put(i);
    }

    fn put(self: &Rc<Self>, i: usize) {
        // whose page this is (a screen reader heard only "Back, button")
        let p = &people().list[i];
        self.ctx.say(&format!("{}. {}", told_apart(p), who(p)));
        self.open.set(Some(i));
        let w = Rc::downgrade(self);
        let go = Rc::new(move |i| {
            if let Some(m) = w.upgrade() {
                m.show(i);
            }
        });
        let col = about(&self.ctx, i, false, go, self.tree.borrow().clone());
        if let Some(c) = self.page.child().and_then(|v| v.first_child()).and_downcast::<adw::Clamp>().or_else(|| crate::ctx::find_type::<adw::Clamp>(self.page.upcast_ref())) {
            c.set_child(Some(&col));
        }
        self.page.vadjustment().set_value(0.0);
        self.root.set_visible_child_name("one");
        self.back.grab_focus();
    }

    fn go_back(self: &Rc<Self>) {
        let was = self.trail.borrow_mut().pop();
        match was {
            Some(i) => self.put(i),
            // (come back to by the sidebar, it's nobody's way out)
            None if self.from_reader.get() && !self.ctx.character_from.borrow().is_empty() => {
                self.list_again();
                // where they were asked for: a verse, or a search
                let from = self.ctx.character_from.borrow().clone();
                if from == "bible" {
                    self.ctx.go("bible");
                    self.ctx.focus_text();
                } else {
                    self.ctx.go(&from);
                }
            }
            None => {
                self.list_again();
                self.search.grab_focus();
            }
        }
    }

    /// Someone's page, from a verse in the reader.
    pub fn show_from_reader(self: &Rc<Self>, i: usize) {
        self.list_again();
        self.from_reader.set(true);
        self.put(i);
    }

    /// The keyboard goes to the search.
    pub fn start(&self) {
        // what was typed before is picked, so typing starts again
        self.search.grab_focus();
        self.search.select_region(0, -1);
    }

    /// The list, as it was.
    pub fn list_again(&self) {
        self.from_reader.set(false);
        self.open.set(None);
        self.trail.borrow_mut().clear();
        self.root.set_visible_child_name("list");
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_title_known_beforehand_is_someone_s() {
        let list = &super::people().list;
        for (id, title) in super::WIKIPEDIA {
            let p = &people().list[people().find(id).unwrap_or_else(|| panic!("{id}"))];
            assert_eq!(super::titled(p, crate::wiki::From::Wikipedia), Some(*title));
        }
        for (id, title) in super::BRITANNICA {
            let p = list.iter().find(|p| p.id == *id).unwrap_or_else(|| panic!("nobody is {id}"));
            assert_eq!(super::titled(p, crate::wiki::From::Britannica), Some(*title));
        }
    }

    use super::*;
    use crate::testutil::{descendants, find_named, gtk_test, has_text, label_texts};

    fn id(s: &str) -> usize {
        people().find(s).unwrap()
    }

    #[test]
    fn who_they_are_comes_from_the_data() {
        let p = &people().list;
        assert_eq!(who(&p[id("Ruth@Rut.1.4")]), "Woman · Moab · Before the monarchy");
        assert_eq!(who(&p[id("David@Rut.4.17")]), "King · Tribe of Judah · United monarchy");
        assert_eq!(who(&p[id("Gabriel@Dan.8.16")]), "Angel");
        assert_eq!(told_apart(&p[id("Zechariah@Luk.1.5")]), "Zechariah (father of John)");
        assert_eq!(told_apart(&p[id("Ruth@Rut.1.4")]), "Ruth");
        // the owner: "two MARYS?"
        for (who, says) in [("Mary@Mat.1.16", "Mary (mother of Jesus)"), ("James@Mat.4.21", "James (son of Zebedee)"), ("Joseph@Mat.1.16", "Joseph (husband of Mary)")] {
            assert_eq!(told_apart(&p[id(who)]), says);
        }
        // and no two are called the same
        let mut seen = std::collections::HashMap::new();
        for q in p.iter() {
            if let Some(o) = seen.insert(told_apart(q), &q.id) {
                // (three Elnathans in one verse, Ezra 8:16: the text has no more)
                let verse = |id: &str| id.trim_end_matches(|c: char| c.is_ascii_lowercase()).to_string();
                assert_eq!(verse(o), verse(&q.id), "both {}", told_apart(q));
            }
        }
    }

    #[test]
    fn family_is_named_for_what_it_is() {
        let of = |s: &str| family(&people().list[id(s)]).into_iter().map(|(w, t)| (w, t.len())).collect::<Vec<_>>();
        assert_eq!(of("Ruth@Rut.1.4"), [("Husbands".to_string(), 2), ("Son".into(), 1)]);
        assert!(links(&people().list[id("Mary@Mat.1.16")], &people().list[id("Mary@Mat.1.16")].parents).contains("</a> (perhaps)"));
        // a doubt about one isn't about the rest
        let kids = links(&people().list[id("Jesse@Rut.4.17")], &people().list[id("Jesse@Rut.4.17")].children);
        assert!(kids.ends_with("Abigail</a> (perhaps)") && kids.matches("perhaps").count() == 1, "{kids}");
    }

    #[test]
    fn a_name_is_bold_in_its_verse_and_only_as_a_word() {
        let p = &people().list[id("Ruth@Rut.1.4")];
        assert_eq!(verse_markup(&[p], "So Naomi & Ruth, not Ruthless"), "So Naomi &amp; <b>Ruth</b>, not Ruthless");
    }

    #[test]
    fn the_list_is_paged_searched_and_filtered() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let c = Characters::new(&ctx);
            let win = crate::testutil::in_window(&c.root);
            let rows = || descendants(c.list.upcast_ref()).into_iter().filter(|w| w.is::<adw::ActionRow>()).count();
            assert_eq!(rows(), PAGE);
            assert!(c.place.label().starts_with(&format!("1–50 of {}", people().list.len())), "{}", c.place.label());
            c.next.emit_clicked();
            assert!(c.place.label().starts_with("51–100"));
            c.kinds[1].set_active(true);
            assert_eq!(rows(), 5, "{:?}", label_texts(c.list.upcast_ref()));
            c.kinds[2].set_active(true);
            assert!(has_text(c.list.upcast_ref(), "Satan") && has_text(c.list.upcast_ref(), "Lucifer"));
            c.kinds[0].set_active(true);
            c.search.set_text("zechariah");
            c.fill();
            assert!(c.found.borrow().len() >= 29 && has_text(c.list.upcast_ref(), "Zechariah (father of John)"));
            // Moses is found though only the angels showed (a newcomer was told
            // there's no one by that name)
            c.search.set_text("");
            c.kinds[1].set_active(true);
            c.search.set_text("moses");
            c.fill();
            assert!(c.kinds[0].is_active() && has_text(c.list.upcast_ref(), "Moses"));
            c.search.set_text("nobody at all");
            c.fill();
            assert!(!c.list.is_visible() && c.place.label() == "No one by that name");
            win.close();
        });
    }

    /// The owner's wife pressed "Jehovah" in Adam's verse, and Abel and Cain in
    /// what's said of him: only the names under Family did anything.
    #[test]
    fn names_in_the_writing_open_who_they_are() {
        let (adam, eve) = (id("Adam@Gen.2.19"), people().list.iter().position(|p| p.name == "Eve").unwrap());
        let god = people().list.iter().position(|p| p.kind == Kind::God).unwrap();
        let v = verse_links(adam, &bible_core::Ref::new("Gen", 2, 19), "the ground Jehovah God formed, and Adam gave names");
        assert_eq!(v, format!("the ground <a href=\"person:{god}\">Jehovah God</a> formed, and <b>Adam</b> gave names"));
        gtk_test(move || {
            let went = Rc::new(Cell::new(None));
            let w = went.clone();
            let page = about(&crate::testutil::ctx(), adam, true, Rc::new(move |i| w.set(Some(i))), None);
            let facts = find_named(page.upcast_ref(), "character-facts").and_downcast::<gtk::Label>().unwrap();
            assert!(facts.label().contains(&format!("<a href=\"person:{eve}\">Eve</a>")) && facts.label().matches("person:").count() >= 4, "{}", facts.label());
            assert!(facts.emit_by_name::<bool>("activate-link", &[&format!("person:{eve}")]));
            crate::testutil::pump();
            assert_eq!(went.get(), Some(eve));
            let at = find_named(page.upcast_ref(), "character-at").and_downcast::<gtk::Label>().unwrap();
            assert!(at.label().contains("bible://Gen.2.19"), "{}", at.label());
        });
    }

    /// Facts, and no one's opinion: Easton's is there under his name, closed.
    #[test]
    fn a_page_says_who_they_were_in_plain_facts() {
        let of = |s: &str| in_words(&people().list[id(s)]);
        assert!(of("Moses@Exo.2.10").starts_with("Son of Amram and Jochebed. Brother of ") && of("Moses@Exo.2.10").contains("Husband of Zipporah."), "{}", of("Moses@Exo.2.10"));
        assert!(of("Moses@Exo.2.10").ends_with("verses, from Exodus to Revelation."), "{}", of("Moses@Exo.2.10"));
        assert_eq!(of("Nicodemus@Jhn.3.1"), "Named in 5 verses, in John.");
        assert!(!of("Jesus@Isa.7.14").contains("Son of Joseph"), "as was supposed: the family below says so");
        gtk_test(|| {
            let c = Characters::new(&crate::testutil::ctx());
            c.show(id("Mary@Mat.1.16"));
            let words = || find_named(c.root.upcast_ref(), "character-easton").unwrap();
            let shut = |w: gtk::Widget| !w.ancestor(gtk::Revealer::static_type()).unwrap().property::<bool>("visible");
            assert!(shut(words()), "closed to begin with");
            // opened, it stays so for whoever comes next; and closed again
            for closed in [false, true] {
                find_named(c.root.upcast_ref(), "fold-easton").and_downcast::<gtk::Button>().unwrap().emit_clicked();
                c.show(id("Moses@Exo.2.10"));
                assert_eq!(shut(words()), closed);
                c.show(id("Mary@Mat.1.16"));
            }
        });
    }

    #[test]
    fn a_page_opens_with_the_verse_that_says_who_they_are() {
        assert_eq!(cut("one two three", 9).as_deref(), Some("one two…"));
        assert_eq!(cut("one two", 9), None);
        gtk_test(|| {
            let ctx = crate::testutil::ctx_with_books();
            if ctx.bible().is_none() {
                return;
            }
            let c = Characters::new(&ctx);
            c.show(id("Nicodemus@Jhn.3.1"));
            let first = find_named(c.root.upcast_ref(), "character-first").and_downcast::<gtk::Label>().unwrap();
            assert!(first.text().contains("Pharisees"), "{}", first.text());
            let none = ctx.lib().of_kind(bible_sword::Kind::Lexicon).iter().all(|m| m.strongs_lang().is_some());
            assert_eq!(find_named(c.root.upcast_ref(), "character-get-dictionary").is_some(), none, "offers a dictionary only when there's none");
        });
    }

    #[test]
    fn a_page_leads_to_their_family_and_back() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let c = Characters::new(&ctx);
            let win = crate::testutil::in_window(&c.root);
            let name = || find_named(c.root.upcast_ref(), "character-name").and_downcast::<gtk::Label>().unwrap().label().to_string();
            c.show(id("Ruth@Rut.1.4"));
            assert_eq!(name(), "Ruth");
            assert!(has_text(c.root.upcast_ref(), "13 verses") && has_text(c.root.upcast_ref(), "Ruth 1:4"));
            c.show(id("Boaz@Rut.2.1"));
            assert_eq!(name(), "Boaz");
            c.back.emit_clicked();
            assert_eq!(name(), "Ruth");
            c.back.emit_clicked();
            assert_eq!(c.root.visible_child_name().as_deref(), Some("list"));
            // many verses come in steps
            c.show(id("David@Rut.4.17"));
            let list = find_named(c.root.upcast_ref(), "character-verses").unwrap();
            let rows = || descendants(&list).into_iter().filter(|w| w.is::<adw::ActionRow>()).count();
            assert_eq!(rows(), PAGE);
            find_named(c.root.upcast_ref(), "character-more").and_downcast::<gtk::Button>().unwrap().emit_clicked();
            assert_eq!(rows(), 2 * PAGE);
            // from a verse, Back goes to the verse
            c.show_from_reader(id("Ruth@Rut.1.4"));
            c.show(id("Boaz@Rut.2.1"));
            c.back.emit_clicked();
            assert!(name() == "Ruth" && c.from_reader.get());
            c.back.emit_clicked();
            assert!(!c.from_reader.get() && c.root.visible_child_name().as_deref() == Some("list"));
            // Lucifer's page doesn't settle what the churches don't
            c.show(id("Lucifer@Isa.14.12"));
            assert!(has_text(c.root.upcast_ref(), "churches read in different ways"));
            // Satan's page says why, in verses
            c.show(id("Satan@Deu.13.13"));
            assert!(find_named(c.root.upcast_ref(), "character-why").is_some());
            win.close();
        });
    }

    /// The owner: "when clicked make it obvious there's no date and that's
    /// why they're there".
    #[test]
    fn who_has_no_date_says_so_and_why_they_stand_there() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let p = people();
            let page = |i: usize| about(&ctx, i, true, Rc::new(|_| {}), None);
            let none = |i: usize| find_named(page(i).upcast_ref(), "character-no-date");
            let alone = (0..p.list.len()).find(|i| p.list[*i].layer == 2 && p.list[*i].era.is_none()).unwrap();
            let note = none(alone).expect("a note on the page");
            assert!(crate::testutil::has_text(&note, "No date given"));
            let first = p.list[alone].first().unwrap().to_string();
            assert!(no_date(alone).unwrap().contains(&first), "{:?}", no_date(alone));
            for id in ["Moses@Exo.2.10", "LORD@Gen.1.1", "Lucifer@Isa.14.12"] {
                assert!(none(p.find(id).unwrap()).is_none(), "{id}");
            }
            // everyone without a date has a reason
            for i in 0..p.list.len() {
                let q = &p.list[i];
                assert_eq!(no_date(i).is_some(), q.era.is_none() && [Kind::Person, Kind::OtherGod].contains(&q.kind), "{}", q.id);
            }
        });
    }
}
