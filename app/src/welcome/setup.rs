//! A new install's setup: a Bible, a daily devotional, the look, and in.
//! Nothing closes until it's done. What's picked downloads while the person
//! carries on, in a strip under every page. Bringing a study over from
//! another app (welcome.rs) is part of the same path.

use crate::ctx::Ctx;
use crate::i18n::t;
use super::{bottom_bar, find_page, guide_button, note, page, seen, Flow};
use adw::prelude::*;
use bible_sword::install::RemoteModule;
use bible_sword::Kind;
use gtk::{gio, glib};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

/// The two Bibles offered first: the module's names (the first a source has
/// is taken), its title, what it is, and Psalm 23:1 as it has it.
const FIRST: [(&[&str], &str, &str, &str); 2] = [
    (&["KJV", "engKJV2006eb"], "King James Version", "Traditional English", "The LORD is my shepherd; I shall not want."),
    (&["engWEB2015eb", "WEB"], "World English Bible", "Modern English, with the Deuterocanon", "Yahweh is my shepherd; I shall lack nothing."),
];

const DEVOTIONALS: [(&[&str], &str, &str); 2] = [
    (&["SME"], "Morning and Evening", "Charles Spurgeon: a reading for the morning and one for the evening"),
    (&["Daily"], "Daily Light", "Verses of Scripture on one subject, morning and evening"),
];

/// Something picked, to download.
#[derive(Clone)]
struct Want {
    names: Vec<String>,
    title: String,
    kind: Kind,
    module: Option<RemoteModule>,
}

/// What's on its way, and the strip that says so under every page.
pub struct Getting {
    pub strip: gtk::Revealer,
    label: gtk::Label,
    bar: gtk::ProgressBar,
    retry: gtk::Button,
    queue: RefCell<Vec<Want>>,
    now: RefCell<Option<Want>>,
    /// what didn't come, and why the last of it didn't
    failed: RefCell<Vec<Want>>,
    why: RefCell<String>,
    /// told when something starts, arrives or fails
    changed: RefCell<Option<Box<dyn Fn()>>>,
    /// the Bible picked last: the one that opens
    bible: RefCell<Option<String>>,
    wired: Cell<bool>,
    catalogue: RefCell<Option<Rc<Vec<RemoteModule>>>>,
}

impl Getting {
    pub fn new() -> Getting {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        row.set_margin_top(8);
        row.set_margin_bottom(8);
        row.set_margin_start(18);
        row.set_margin_end(18);
        let col = gtk::Box::new(gtk::Orientation::Vertical, 4);
        col.set_hexpand(true);
        col.set_valign(gtk::Align::Center);
        let label = gtk::Label::builder().xalign(0.0).wrap(true).css_classes(["caption"]).build();
        label.set_widget_name("setup-getting");
        let bar = gtk::ProgressBar::new();
        bar.update_relation(&[gtk::accessible::Relation::LabelledBy(&[label.upcast_ref()])]);
        col.append(&label);
        col.append(&bar);
        row.append(&col);
        let retry = gtk::Button::with_label(&t("Try Again"));
        retry.set_widget_name("setup-retry");
        retry.set_valign(gtk::Align::Center);
        retry.set_visible(false);
        row.append(&retry);
        let strip = gtk::Revealer::builder().child(&row).reveal_child(false).build();
        Getting {
            strip,
            label,
            bar,
            retry,
            queue: RefCell::default(),
            now: RefCell::default(),
            failed: RefCell::default(),
            why: RefCell::default(),
            changed: RefCell::default(),
            bible: RefCell::default(),
            wired: Cell::new(false),
            catalogue: RefCell::default(),
        }
    }

    /// What didn't come is said until it's tried again.
    fn trouble(&self) -> Option<String> {
        let failed = self.failed.borrow();
        let names: Vec<&str> = failed.iter().map(|w| w.title.as_str()).collect();
        (!names.is_empty()).then(|| format!("{} {}", t("Couldn’t get {}.").replace("{}", &names.join(", ")), self.why.borrow()))
    }

    fn tell(&self) {
        if let Some(f) = self.changed.borrow().as_ref() {
            f();
        }
    }

    fn say(&self, words: &str, fraction: Option<f64>) {
        if self.label.label() != words {
            self.label.set_label(words);
        }
        self.bar.set_visible(fraction.is_some());
        self.bar.set_fraction(fraction.unwrap_or(0.0));
        self.strip.set_reveal_child(true);
    }
}

/// The module of `names` that's here already.
fn here(c: &Ctx, names: &[String]) -> Option<String> {
    let lib = c.lib();
    names.iter().find(|n| lib.get(n).is_some()).cloned()
}

/// Every module the switched-on sources have.
fn catalogue(sources: &[bible_sword::Source]) -> std::io::Result<Vec<RemoteModule>> {
    let mut all = vec![];
    let mut last = None;
    for s in sources.iter().filter(|s| s.enabled) {
        match bible_sword::install::fetch_catalogue(s) {
            Ok(l) => all.extend(l),
            Err(e) => last = Some(e),
        }
    }
    match last {
        Some(e) if all.is_empty() => Err(e),
        _ => Ok(all),
    }
}

/// Picks something: used at once if it's here, else it joins the queue.
fn want(f: &Rc<Flow>, w: Want) {
    if let Some(n) = here(&f.ctx, &w.names) {
        if w.kind == Kind::Bible {
            *f.getting.bible.borrow_mut() = Some(n.clone());
        }
        arrived(f, &w, &n);
        return;
    }
    if w.kind == Kind::Bible {
        *f.getting.bible.borrow_mut() = w.names.first().cloned();
    }
    let same = |o: &Want| o.names == w.names;
    let g = &f.getting;
    if g.now.borrow().as_ref().is_some_and(same) || g.queue.borrow().iter().any(same) {
        return;
    }
    // picked again after it failed: that's the same as Try Again
    g.failed.borrow_mut().retain(|o| !same(o));
    g.queue.borrow_mut().push(w);
    if !g.wired.replace(true) {
        // (weak: the button lives in the flow itself)
        let weak = Rc::downgrade(f);
        g.retry.connect_clicked(move |_| {
            let Some(f) = weak.upgrade() else { return };
            let again = std::mem::take(&mut *f.getting.failed.borrow_mut());
            f.getting.queue.borrow_mut().splice(0..0, again);
            next(&f);
        });
    }
    next(f);
}

/// Downloads the next in the queue, one at a time.
fn next(f: &Rc<Flow>) {
    let g = &f.getting;
    if g.now.borrow().is_some() || g.queue.borrow().is_empty() {
        return;
    }
    let w = g.queue.borrow_mut().remove(0);
    *g.now.borrow_mut() = Some(w.clone());
    g.retry.set_visible(false);
    let words = t("Downloading {}. Carry on meanwhile.").replace("{}", &w.title);
    g.say(&words, Some(0.0));
    g.tell();
    let (done, total) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let (weak, d2, t2) = (Rc::downgrade(f), done.clone(), total.clone());
    let tick = glib::timeout_add_local(std::time::Duration::from_millis(200), move || {
        let Some(f) = weak.upgrade() else { return glib::ControlFlow::Break };
        let n = t2.load(Ordering::Relaxed);
        if n == 0 {
            f.getting.bar.pulse();
        } else {
            f.getting.bar.set_fraction(d2.load(Ordering::Relaxed) as f64 / n as f64);
        }
        glib::ControlFlow::Continue
    });
    let sources = f.ctx.config.borrow().sources();
    let f = f.clone();
    glib::spawn_future_local(async move {
        let job = w.clone();
        let res = gio::spawn_blocking(move || -> std::io::Result<String> {
            let m = match job.module {
                Some(m) => m,
                None => {
                    let all = catalogue(&sources)?;
                    job.names
                        .iter()
                        .find_map(|n| all.iter().find(|m| m.name() == n))
                        .cloned()
                        .ok_or_else(|| std::io::Error::other("no source offers it"))?
                }
            };
            let name = m.name().to_string();
            bible_sword::install::install(&m, |a, b| {
                done.store(a, Ordering::Relaxed);
                total.store(b, Ordering::Relaxed);
            })?;
            Ok(name)
        })
        .await;
        tick.remove();
        let ok = matches!(res, Ok(Ok(_)));
        f.getting.now.borrow_mut().take();
        match res {
            Ok(Ok(name)) => arrived(&f, &w, &name),
            Ok(Err(e)) => failed(&f, w, &crate::ctx::download_error(&e.to_string())),
            Err(_) => failed(&f, w, &t("The download stopped.")),
        }
        // said, and gone again
        if ok {
            glib::timeout_future_seconds(6).await;
            let g = &f.getting;
            if g.now.borrow().is_none() && g.failed.borrow().is_empty() {
                g.strip.set_reveal_child(false);
            }
        }
    });
}

/// It's here: read from it, say so, and go on with the next.
fn arrived(f: &Rc<Flow>, w: &Want, name: &str) {
    let (c, g) = (&f.ctx, &f.getting);
    {
        let mut cfg = c.config.borrow_mut();
        match w.kind {
            Kind::Bible => {
                let mut pick = g.bible.borrow_mut();
                // a later pick is on its way: that one opens, unless there's none yet
                let mine = pick.as_ref().is_some_and(|p| w.names.contains(p));
                if mine {
                    *pick = Some(name.into());
                }
                if mine || c.lib().get(&cfg.bible).is_none() {
                    cfg.bible = name.into();
                }
            }
            _ => cfg.devotional = name.into(),
        }
    }
    c.save_config();
    c.rescan();
    // here all along: nothing to say
    if g.now.borrow().is_none() && !g.strip.reveals_child() {
        return next(f);
    }
    let mut words = t("{} is here.").replace("{}", &w.title);
    let trouble = g.trouble();
    g.retry.set_visible(trouble.is_some());
    if let Some(more) = trouble {
        words = format!("{words} {more}");
    }
    g.say(&words, None);
    g.tell();
    if f.dialog.parent().is_none() {
        c.toast(&words);
    } else {
        c.say(&words);
    }
    next(f);
}

fn failed(f: &Rc<Flow>, w: Want, why: &str) {
    let g = &f.getting;
    g.failed.borrow_mut().push(w);
    *g.why.borrow_mut() = why.to_string();
    let words = g.trouble().unwrap_or_default();
    g.say(&words, None);
    g.retry.set_visible(true);
    g.tell();
    if f.dialog.parent().is_none() {
        f.ctx.toast(&words);
    } else {
        f.ctx.say(&words);
    }
    next(f);
}

/// A choice as a card: its title, a line about it, and words from it.
fn card(title: &str, line: &str, words: &str) -> gtk::ToggleButton {
    let col = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let l = |s: &str, class: &str| gtk::Label::builder().label(s).xalign(0.0).wrap(true).css_classes([class]).build();
    if !words.is_empty() {
        let v = l(words, "scripture");
        v.add_css_class("title-4");
        v.set_margin_bottom(6);
        v.set_vexpand(true);
        v.set_valign(gtk::Align::Start);
        v.set_margin_end(6);
        col.append(&v);
    }
    col.append(&l(title, "heading"));
    let d = l(line, "caption");
    d.add_css_class("dim-label");
    col.append(&d);
    col.set_margin_top(10);
    col.set_margin_bottom(10);
    col.set_margin_start(8);
    col.set_margin_end(8);
    let b = gtk::ToggleButton::builder().child(&col).hexpand(true).css_classes(["flat", "gallery-choice", "setup-card"]).build();
    b.update_property(&[gtk::accessible::Property::Label(&format!("{title}. {line}. {words}"))]);
    b
}

/// A quiet button, for the ways past a page.
fn quiet(words: &str, name: &str) -> gtk::Button {
    let b = gtk::Button::builder().label(words).css_classes(["flat"]).valign(gtk::Align::Center).build();
    b.set_widget_name(name);
    b
}

/// A bar with a quiet way past before the page's button.
fn bar(step: &str, past: &gtk::Button, go: &gtk::Button) -> gtk::Widget {
    let bar = bottom_bar(step, go);
    if let Some(b) = bar.downcast_ref::<gtk::Box>() {
        b.insert_child_after(past, go.prev_sibling().as_ref());
    }
    bar
}

/// What a screen reader says on arriving among a step's choices: where you
/// are, and what's asked.
fn heard(body: &gtk::Box, step: &str, asked: &str) {
    body.update_property(&[gtk::accessible::Property::Label(&format!("{}. {}", t(step), t(asked)))]);
}

fn big(words: &str, name: &str) -> gtk::Button {
    let b = gtk::Button::with_label(words);
    b.set_widget_name(name);
    b
}

/// Goes on to a download, by way of a word on where a Bible isn't allowed:
/// once, and not where the notice is switched off.
fn once_warned(f: &Rc<Flow>, then: impl Fn(&Rc<Flow>) + 'static) {
    if !f.ctx.config.borrow().warns() {
        return then(f);
    }
    let body = gtk::Box::new(gtk::Orientation::Vertical, 14);
    for words in [
        "Owning or reading a Bible is restricted or illegal in some countries. If that’s so where you are, take care before you go on.",
        "Whoever runs your internet connection may be able to see which site a download comes from.",
        "Once it’s here, everything works offline.",
    ] {
        body.append(&gtk::Label::builder().label(t(words)).wrap(true).xalign(0.0).build());
    }
    let go = big(&t("I Understand"), "setup-understood");
    let past = quiet(&t("Not Now"), "setup-not-here");
    let p = page(&t("Before you download"), &t("Before you download"), "", body.upcast_ref(), Some(&bar("", &past, &go)), "setup-legal");
    let ff = f.clone();
    go.connect_clicked(move |_| {
        ff.ctx.config.borrow_mut().warned();
        ff.ctx.save_config();
        then(&ff);
    });
    let ff = f.clone();
    past.connect_clicked(move |_| ff.nav.push(&how_page(&ff)));
    f.nav.push(&p);
}

/// First: which Bible. `links` leaves out the move from another app when
/// that's what was just done.
pub fn bible_page(f: &Rc<Flow>, links: bool) -> adw::NavigationPage {
    let body = gtk::Box::new(gtk::Orientation::Vertical, 14);
    let two = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    two.set_homogeneous(true);
    two.set_vexpand(false);
    two.set_valign(gtk::Align::Start);
    two.set_accessible_role(gtk::AccessibleRole::Group);
    let pick = Rc::new(Cell::new(0usize));
    let go = big("", "setup-get");
    let name_it = {
        let (f, go) = (f.clone(), go.clone());
        move |i: usize| {
            let names: Vec<String> = FIRST[i].0.iter().map(|s| s.to_string()).collect();
            let key = if here(&f.ctx, &names).is_some() { "Use the {}" } else { "Get the {}" };
            go.set_label(&t(key).replace("{}", FIRST[i].1));
        }
    };
    let mut first: Option<gtk::ToggleButton> = None;
    for (i, (names, title, line, words)) in FIRST.iter().enumerate() {
        let b = card(title, &t(line), words);
        b.set_widget_name(&format!("setup-{}", names[0]));
        match &first {
            Some(o) => b.set_group(Some(o)),
            None => first = Some(b.clone()),
        }
        let (p, n) = (pick.clone(), name_it.clone());
        b.connect_toggled(move |b| {
            if b.is_active() {
                p.set(i);
                n(i);
            }
        });
        b.set_active(i == 0);
        two.append(&b);
    }
    name_it(0);
    body.append(&two);
    let ways = gtk::Box::new(gtk::Orientation::Vertical, 2);
    ways.set_halign(gtk::Align::Start);
    let left = |b: &gtk::Button| {
        if let Some(l) = b.child().and_downcast::<gtk::Label>() {
            l.set_xalign(0.0);
        }
    };
    let other = quiet(&t("Another Bible or language…"), "setup-other");
    left(&other);
    ways.append(&other);
    let ff = f.clone();
    // (its list comes from the same places as the Bibles)
    other.connect_clicked(move |_| once_warned(&ff, |f| f.nav.push(&other_page(f))));
    let file = quiet(&t("A Bible from a file or a USB stick…"), "setup-file");
    file.set_tooltip_text(Some(&t("One saved from this app on another computer, or a SWORD module. Nothing is downloaded")));
    left(&file);
    ways.append(&file);
    let ff = f.clone();
    file.connect_clicked(move |b| {
        let win = b.root().and_downcast::<gtk::Window>();
        let f = ff.clone();
        crate::carry::ask(&ff.ctx, win.as_ref(), move |came| from_file(&f, came));
    });
    if links {
        let bring = quiet(&t("I’m coming from another Bible app…"), "setup-bring");
        bring.set_tooltip_text(Some(&t("Bring your notes over from e-Sword, theWord, MySword, Xiphos or BibleTime")));
        let ff = f.clone();
        bring.connect_clicked(move |_| ff.nav.push(&find_page(&ff)));
        left(&bring);
        ways.append(&bring);
        if crate::folder::whole().is_some() {
            let have = quiet(&t("I already have a Bible Notes folder…"), "setup-folder");
            have.set_tooltip_text(Some(&t("From another computer: on a USB stick, in a folder that’s kept the same, or saved to one file")));
            let ff = f.clone();
            have.connect_clicked(move |_| ff.nav.push(&folder_page(&ff)));
            left(&have);
            ways.append(&have);
        }
    }
    body.append(&ways);
    let past = quiet(&t("Not Now"), "setup-skip");
    let asked = "Which one reads best to you? Both are free, and you can add more at any time.";
    let p = page(
        &t("Your Bible"),
        &t(if links { "Welcome to Bible" } else { "Now, a Bible" }),
        &t(asked),
        body.upcast_ref(),
        Some(&bar(&t("Step 1 of 4"), &past, &go)),
        if links { "setup-bible" } else { "setup-bible-after" },
    );
    heard(&two, "Step 1 of 4", asked);
    let ff = f.clone();
    go.connect_clicked(move |_| {
        let (names, title, ..) = FIRST[pick.get()];
        let w = Want { names: names.iter().map(|s| s.to_string()).collect(), title: title.into(), kind: Kind::Bible, module: None };
        let on = move |f: &Rc<Flow>| {
            want(f, w.clone());
            f.nav.push(&devotional_page(f));
        };
        // (here already: nothing's downloaded)
        if here(&ff.ctx, &names.iter().map(|s| s.to_string()).collect::<Vec<_>>()).is_some() { on(&ff) } else { once_warned(&ff, on) }
    });
    // no Bible now: a devotional can wait too
    let ff = f.clone();
    past.connect_clicked(move |_| ff.nav.push(&how_page(&ff)));
    p
}

/// Someone who has it all on another computer: their folder, or the one file.
fn folder_page(f: &Rc<Flow>) -> adw::NavigationPage {
    let body = gtk::Box::new(gtk::Orientation::Vertical, 14);
    let g = adw::PreferencesGroup::new();
    let says = note("");
    says.set_widget_name("folder-says");
    says.set_visible(false);
    let go = big(&t("Continue"), "folder-go");
    go.set_sensitive(false);
    let done = {
        let (f, says, go) = (f.clone(), says.clone(), go.clone());
        move |r: Option<String>| {
            if let Some(r) = r {
                says.set_label(&r);
                says.set_visible(true);
                go.set_sensitive(true);
                go.grab_focus();
                f.ctx.say(&r);
            }
        }
    };
    let row = |title: &str, line: &str, name: &str| {
        let r = adw::ActionRow::builder().title(title).subtitle(line).build();
        let b = gtk::Button::with_label(&t("Choose…"));
        b.set_valign(gtk::Align::Center);
        b.set_widget_name(name);
        b.update_property(&[gtk::accessible::Property::Label(&format!("{title}: {}", t("Choose…")))]);
        r.add_suffix(&b);
        g.add(&r);
        b
    };
    let win = |b: &gtk::Button| b.root().and_downcast::<gtk::Window>();
    let copy = row(&t("Copy it to this computer"), &t("From a USB stick, say"), "folder-copy");
    let (c, d) = (f.ctx.clone(), done.clone());
    copy.connect_clicked(move |b| {
        let (c, d) = (c.clone(), d.clone());
        crate::takeaway::ask_folder(&t("Choose the Bible Notes folder"), win(b).as_ref(), move |p| crate::takeaway::bring(&c, p, true, d));
    });
    let stay = row(&t("Use it where it is"), &t("A folder that Syncthing or Nextcloud keeps the same, say"), "folder-stay");
    let (c, d) = (f.ctx.clone(), done.clone());
    stay.connect_clicked(move |b| {
        let (c, d) = (c.clone(), d.clone());
        crate::takeaway::ask_folder(&t("Choose the Bible Notes folder"), win(b).as_ref(), move |p| crate::takeaway::change(&c, p, true, move |ok| d(ok.then(|| t("It’s all here now.")))));
    });
    let file = row(&t("Open a file you saved"), &t("Everything in one file, from Preferences, under Notes"), "folder-file");
    let c = f.ctx.clone();
    file.connect_clicked(move |b| crate::takeaway::open(&c, win(b).as_ref(), true, done.clone()));
    body.append(&g);
    body.append(&says);
    let p = page(
        &t("Your Bible Notes folder"),
        &t("Your Bible Notes folder"),
        &t("Your notes, highlights, studies, settings and downloads come from it. What’s in it doesn’t change."),
        body.upcast_ref(),
        Some(&bottom_bar("", &go)),
        "setup-folder-page",
    );
    // a Bible may still be wanted: they're not in the folder
    let ff = f.clone();
    go.connect_clicked(move |_| {
        if ff.ctx.lib().modules.iter().any(|m| m.kind == Kind::Bible) {
            ff.nav.push(&ready_page(&ff));
        } else {
            ff.nav.pop();
        }
    });
    p
}

/// Files were picked on the first page: their Bible is the one that opens, and
/// it's on to the look, since a devotional would have to be downloaded.
fn from_file(f: &Rc<Flow>, came: crate::carry::Came) {
    let mut not = vec![];
    let bible = match came {
        Ok(crate::carry::Added { names, not: n }) => {
            not = n;
            let lib = f.ctx.lib();
            let bible = lib.modules.iter().find(|m| m.kind == Kind::Bible && names.iter().any(|n| m.name.eq_ignore_ascii_case(n)));
            Ok(bible.map(|m| (m.name.clone(), m.description())))
        }
        Err(e) => Err(e),
    };
    let words = match bible {
        Ok(Some((name, title))) => {
            *f.getting.bible.borrow_mut() = Some(name.clone());
            f.ctx.config.borrow_mut().bible = name;
            f.ctx.save_config();
            f.nav.push(&how_page(f));
            t("{} is here.").replace("{}", &title)
        }
        Ok(None) => t("It’s added, but there’s no Bible in it."),
        Err(e) => format!("{} {e}", t("Couldn’t add it:")),
    };
    let words = if not.is_empty() { words } else { format!("{words} {} {}", t("Couldn’t add it:"), not.join("; ")) };
    f.getting.say(&words, None);
    f.ctx.say(&words);
}

/// Every Bible the sources have, the person's own language first.
fn other_page(f: &Rc<Flow>) -> adw::NavigationPage {
    let body = gtk::Box::new(gtk::Orientation::Vertical, 12);
    let find = gtk::SearchEntry::builder().placeholder_text(t("Find a Bible or a language")).build();
    find.set_widget_name("setup-find");
    body.append(&find);
    let busy = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    busy.append(&crate::loader::new(24));
    busy.append(&gtk::Label::new(Some(&t("Looking at what there is…"))));
    body.append(&busy);
    let list = gtk::ListBox::builder().css_classes(["boxed-list"]).selection_mode(gtk::SelectionMode::None).visible(false).build();
    list.set_widget_name("setup-bibles");
    body.append(&list);
    let said = note("");
    said.set_visible(false);
    body.append(&said);
    let p = page(&t("Another Bible"), &t("Another Bible"), &t("All free. Pick one and it downloads while you carry on."), body.upcast_ref(), None, "setup-other-bibles");
    let shown: Rc<RefCell<Rc<Vec<RemoteModule>>>> = Rc::default();
    // why there's nothing to look through, if there isn't: "nothing by that
    // name" said there was no Spanish Bible, and no Greek
    let lost: Rc<RefCell<String>> = Rc::default();
    let fill = {
        let (f, list, said, shown, find, lost) = (f.clone(), list.clone(), said.clone(), shown.clone(), find.clone(), lost.clone());
        Rc::new(move || {
            if !lost.borrow().is_empty() {
                return; // it's said already, and stays
            }
            list.remove_all();
            let all = shown.borrow().clone();
            let (some, more) = matching(&all, &find.text(), &crate::i18n::pick(&f.ctx.config.borrow().language));
            for m in &some {
                let row = adw::ActionRow::builder()
                    .title(m.description())
                    .subtitle(crate::lang::lang_name(&m.lang()))
                    .use_markup(false)
                    .activatable(true)
                    .build();
                row.add_suffix(&gtk::Image::from_icon_name("folder-download-symbolic"));
                let (f, m) = (f.clone(), m.clone());
                row.connect_activated(move |_| {
                    want(&f, Want { names: vec![m.name().into()], title: m.description(), kind: Kind::Bible, module: Some(m.clone()) });
                    f.nav.push(&devotional_page(&f));
                });
                list.append(&row);
            }
            list.set_visible(!some.is_empty());
            said.set_label(&if some.is_empty() {
                t("Nothing by that name. Try the language, or part of the title.")
            } else {
                t("{} more. Type a name or a language to find them.").replace("{}", &more.to_string())
            });
            said.set_visible(some.is_empty() || more > 0);
        })
    };
    let again = fill.clone();
    let b2 = busy.clone();
    find.connect_search_changed(move |_| {
        if !b2.is_visible() {
            again();
        }
    });
    let have = f.getting.catalogue.borrow().clone();
    if let Some(all) = have {
        busy.set_visible(false);
        *shown.borrow_mut() = all;
        fill();
        return p;
    }
    let sources = f.ctx.config.borrow().sources();
    let f = f.clone();
    glib::spawn_future_local(async move {
        let res = gio::spawn_blocking(move || catalogue(&sources)).await;
        busy.set_visible(false);
        match res {
            Ok(Ok(mut all)) => {
                all.retain(|m| Kind::from_conf(&m.conf) == Kind::Bible);
                let all = Rc::new(all);
                *f.getting.catalogue.borrow_mut() = Some(all.clone());
                *shown.borrow_mut() = all;
                fill();
            }
            Ok(Err(e)) => {
                let why = crate::ctx::download_error(&e.to_string());
                said.set_label(&why);
                said.set_visible(true);
                *lost.borrow_mut() = why;
            }
            Err(_) => {
                said.set_label(&t("The download stopped."));
                said.set_visible(true);
            }
        }
    });
    p
}

/// The Bibles for what's typed, and how many more there are: with nothing
/// typed, those in the person's language, or the others if there are none.
/// A locked one needs a key bought elsewhere: not for a first Bible.
fn matching(all: &[RemoteModule], typed: &str, lang: &str) -> (Vec<RemoteModule>, usize) {
    const SHOW: usize = 40;
    let q = typed.trim().to_lowercase();
    let mine = |m: &RemoteModule| m.lang().split(['-', '_']).next().unwrap_or("").eq_ignore_ascii_case(lang);
    let mut hits: Vec<&RemoteModule> = all
        .iter()
        .filter(|m| m.conf.get("CipherKey").is_none())
        .filter(|m| q.is_empty() || m.description().to_lowercase().contains(&q) || m.name().to_lowercase().contains(&q) || crate::lang::lang_name(&m.lang()).to_lowercase().contains(&q))
        .collect();
    hits.sort_by_key(|m| (!mine(m), crate::lang::lang_name(&m.lang()).to_lowercase(), m.description().to_lowercase()));
    hits.dedup_by(|a, b| a.name() == b.name());
    let more = hits.len().saturating_sub(SHOW);
    (hits.into_iter().take(SHOW).cloned().collect(), more)
}

/// Second: a short reading for each day, or none.
fn devotional_page(f: &Rc<Flow>) -> adw::NavigationPage {
    let body = gtk::Box::new(gtk::Orientation::Vertical, 8);
    body.set_accessible_role(gtk::AccessibleRole::Group);
    let was = f.devotional.get();
    let go = big(&t("Continue"), "setup-devotional-go");
    let mut first: Option<gtk::ToggleButton> = None;
    let choices = DEVOTIONALS.iter().map(|d| (d.0[0], d.1, d.2)).chain([("none", "None for now", "You can add one later, from Downloads")]);
    for (i, (id, title, line)) in choices.enumerate() {
        let b = card(&t(title), &t(line), "");
        b.set_widget_name(&format!("setup-{id}"));
        match &first {
            Some(o) => b.set_group(Some(o)),
            None => first = Some(b.clone()),
        }
        let p = f.clone();
        b.connect_toggled(move |b| {
            if b.is_active() {
                p.devotional.set((i < DEVOTIONALS.len()).then_some(i));
            }
        });
        // nothing is downloaded that wasn't picked
        b.set_active(i == was.unwrap_or(DEVOTIONALS.len()));
        body.append(&b);
    }
    let past = quiet(&t("Skip"), "setup-devotional-skip");
    let p = page(
        &t("A daily devotional"),
        &t("A short reading for each day?"),
        &t("It shows on the Today page. Both are free."),
        body.upcast_ref(),
        Some(&bar(&t("Step 2 of 4"), &past, &go)),
        "setup-devotional",
    );
    heard(&body, "Step 2 of 4", "A short reading for each day?");
    let ff = f.clone();
    go.connect_clicked(move |_| {
        // kept, so that Today knows it was picked even if it never came
        ff.ctx.config.borrow_mut().devotional_wanted = ff.devotional.get().map(|i| DEVOTIONALS[i].1.to_string()).unwrap_or_default();
        ff.ctx.save_config();
        if let Some(i) = ff.devotional.get() {
            let (names, title, _) = DEVOTIONALS[i];
            want(&ff, Want { names: names.iter().map(|s| s.to_string()).collect(), title: title.into(), kind: Kind::Devotional, module: None });
        }
        ff.nav.push(&how_page(&ff));
    });
    let ff = f.clone();
    past.connect_clicked(move |_| ff.nav.push(&how_page(&ff)));
    p
}

/// Third: which tour, if any. Every page is at the side whatever's picked.
/// (The owner: "we don't hide stuff from people".)
fn how_page(f: &Rc<Flow>) -> adw::NavigationPage {
    use crate::ctx::Which;
    let body = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    body.set_homogeneous(true);
    body.set_valign(gtk::Align::Start);
    body.set_accessible_role(gtk::AccessibleRole::Group);
    let which = Rc::new(Cell::new(Which::Basics));
    let mut first: Option<gtk::ToggleButton> = None;
    for (id, title, what, on) in [
        ("basics", "Show Me the Basics", "Five steps: getting around, going to a passage, what you can do with a verse, and more to read.", Which::Basics),
        ("all", "Show Me Everything", "Each page in turn: the map, connections, the timeline, the reading room, studies and the rest.", Which::Everything),
    ] {
        let b = card(&t(title), &t(what), "");
        b.set_widget_name(&format!("setup-how-{id}"));
        match &first {
            Some(o) => b.set_group(Some(o)),
            None => first = Some(b.clone()),
        }
        b.set_active(on == which.get());
        let which = which.clone();
        b.connect_toggled(move |b| {
            if b.is_active() {
                which.set(on);
            }
        });
        body.append(&b);
    }
    const SAYS: &str = "A short tour starts once you’re set up. You can leave it at any step, and Guide Me in the menu has it again.";
    let go = big(&t("Continue"), "setup-how-go");
    let past = quiet(&t("No Tour"), "setup-how-skip");
    let p = page(&t("Show you around"), &t("How do you want to start?"), &t(SAYS), body.upcast_ref(), Some(&bar(&t("Step 3 of 4"), &past, &go)), "setup-how");
    heard(&body, "Step 3 of 4", "How do you want to start?");
    for (b, yes) in [(&go, true), (&past, false)] {
        let (ff, which) = (f.clone(), which.clone());
        b.connect_clicked(move |_| {
            ff.ctx.tour_next.set(yes.then(|| which.get()));
            ff.nav.push(&look_page(&ff));
        });
    }
    p
}

/// Said before the last step's choices, so that whom they're no use to can
/// go past them.
const LOOKS: &str = "This is only how it looks. What you pick shows at once, and Skip leaves it as it is.";

/// Fourth: light or dark, the colour, and the animations.
fn look_page(f: &Rc<Flow>) -> adw::NavigationPage {
    let c = &f.ctx;
    let cfg = c.config.borrow().clone();
    let body = gtk::Box::new(gtk::Orientation::Vertical, 18);
    body.set_accessible_role(gtk::AccessibleRole::Group);
    let group = |title: &str| adw::PreferencesGroup::builder().title(t(title)).build();

    let g = group("Light or dark");
    let three = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    three.add_css_class("linked");
    three.set_homogeneous(true);
    let mut first: Option<gtk::ToggleButton> = None;
    for (id, name) in [("system", "As the desktop"), ("light", "Light"), ("dark", "Dark")] {
        let b = gtk::ToggleButton::with_label(&t(name));
        b.set_widget_name(&format!("setup-style-{id}"));
        match &first {
            Some(o) => b.set_group(Some(o)),
            None => first = Some(b.clone()),
        }
        b.set_active(cfg.style == id || (id == "system" && cfg.style != "light" && cfg.style != "dark"));
        let c = c.clone();
        b.connect_toggled(move |b| {
            if b.is_active() {
                c.config.borrow_mut().style = id.into();
                c.save_config();
                crate::theme::apply_style(id);
                c.prefs_stale.set(true);
                c.refresh_all();
            }
        });
        three.append(&b);
    }
    g.add(&three);
    body.append(&g);

    let g = group("Colour");
    let stale = c.clone();
    g.add(&crate::accent::chooser(c, move || stale.prefs_stale.set(true)));
    body.append(&g);

    // all of them, from the same place as Preferences has them
    let g = adw::PreferencesGroup::new();
    let cc = c.clone();
    g.add(&crate::gallery::splashes(c, move || {
        cc.config.borrow_mut().splash = true;
        cc.prefs_stale.set(true);
    }));
    let cc = c.clone();
    g.add(&crate::gallery::loaders(c, move || cc.prefs_stale.set(true)));
    body.append(&g);

    let go = big(&t("Continue"), "setup-look-go");
    let past = quiet(&t("Skip"), "setup-look-skip");
    let p = page(&t("Make it yours"), &t("Make it yours"), &t(LOOKS), body.upcast_ref(), Some(&bar(&t("Step 4 of 4"), &past, &go)), "setup-look");
    heard(&body, "Step 4 of 4", LOOKS);
    for b in [&go, &past] {
        let ff = f.clone();
        b.connect_clicked(move |_| ff.nav.push(&ready_page(&ff)));
    }
    p
}

/// The end: into the app, or around it.
fn ready_page(f: &Rc<Flow>) -> adw::NavigationPage {
    let body = gtk::Box::new(gtk::Orientation::Vertical, 12);
    let still = note("");
    still.set_widget_name("setup-still");
    body.append(&still);
    body.append(&note(&t("Open Preferences at any time to change what you picked, or to bring notes over from another Bible app.")));
    // nothing else says so, and without a mouse there's no finding out
    let keys = t("By keyboard: F6 goes between the sidebar, the page and the side panel. The Menu key opens a verse’s choices. Ctrl+? lists every key.");
    let by_keys = note(&keys);
    by_keys.set_widget_name("setup-keys");
    body.append(&by_keys);
    let go = big("", "setup-start");
    go.update_property(&[gtk::accessible::Property::Description(&keys)]);
    let around = guide_button(f);
    let p = page(&t("Ready"), &t("You’re all set"), &t("What you download works offline."), body.upcast_ref(), Some(&bar("", &around, &go)), "setup-ready");
    // it follows the download, which may end while this page is open
    let reading = Rc::new(Cell::new(true));
    let show = {
        let (w, still, go, reading) = (Rc::downgrade(f), still.downgrade(), go.downgrade(), reading.clone());
        move || {
            let (Some(f), Some(still), Some(go)) = (w.upgrade(), still.upgrade(), go.upgrade()) else { return };
            let any = f.ctx.lib().modules.iter().any(|m| m.kind == Kind::Bible);
            let bible = |w: &Want| w.kind == Kind::Bible;
            let coming = f.getting.now.borrow().as_ref().is_some_and(bible) || f.getting.queue.borrow().iter().any(bible);
            still.set_visible(!any);
            still.set_label(&t(if coming { "Your Bible is still downloading. It opens by itself when it’s here." } else { "There’s no Bible here yet. Downloads has them all, free." }));
            reading.set(any || coming);
            go.set_label(&t(if any || coming { "Start Reading" } else { "Open Downloads" }));
        }
    };
    show();
    *f.getting.changed.borrow_mut() = Some(Box::new(show));
    let f = f.clone();
    go.connect_clicked(move |_| {
        seen(&f.ctx);
        // the keyboard goes where you've been sent: closing gave it back to
        // whatever had it before, the Search button
        let c = f.ctx.clone();
        f.dialog.connect_closed(move |_| {
            let c = c.clone();
            glib::timeout_add_local_once(std::time::Duration::from_millis(60), move || {
                c.focus_text();
                if let Some(w) = c.window.get().filter(|_| c.tour_next.get().is_some()) {
                    let _ = WidgetExt::activate_action(w, "app.guide", None);
                }
            });
        });
        f.dialog.close();
        f.ctx.go(if reading.get() { "bible" } else { "library" });
    });
    p
}

/// The notes came over: a Bible next if there's none, else the look.
pub fn after_import(f: &Rc<Flow>) {
    let any = f.ctx.lib().modules.iter().any(|m| m.kind == Kind::Bible);
    let picked = f.getting.bible.borrow().is_some();
    f.nav.push(&if any || picked { how_page(f) } else { bible_page(f, false) });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ctx::find_named;
    use crate::testutil::{crooked, ctx, gtk_test, has_text, pump};
    use super::super::flow;

    fn button(on: &gtk::Widget, name: &str) -> gtk::Button {
        find_named(on, name).unwrap_or_else(|| panic!("{name}")).downcast().unwrap()
    }

    fn on(f: &Rc<Flow>) -> (String, gtk::Widget) {
        pump();
        let p = f.nav.visible_page().unwrap();
        (p.widget_name().to_string(), p.upcast())
    }

    /// The setup, with its downloads failing at once (tests are offline).
    fn started() -> (Rc<Ctx>, Rc<Flow>, gtk::Window) {
        let ctx = ctx();
        {
            let mut c = ctx.config.borrow_mut();
            c.welcomed = false;
            // no source: nothing goes out
            c.sources.clear();
        }
        let f = flow(&ctx);
        f.setup.set(true);
        f.nav.add(&bible_page(&f, true));
        let win = gtk::Window::builder().default_width(1000).default_height(760).build();
        win.present();
        f.dialog.present(Some(&win));
        pump();
        (ctx, f, win)
    }

    /// Rosa and Nikos, offline: "Nothing by that name", for "Spanish" and for
    /// "Greek". The list never came, and that's what it says.
    #[test]
    fn a_list_that_never_came_isn_t_a_name_not_found() {
        gtk_test(|| {
            let (ctx, f, win) = started();
            ctx.config.borrow_mut().sources = vec![crate::config::SourceCfg { name: "none".into(), url: "http://127.0.0.1:9/none".into(), enabled: true, custom: true }];
            f.nav.push(&other_page(&f));
            let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
            let (_, page) = on(&f);
            let find: gtk::SearchEntry = find_named(&page, "setup-find").unwrap().downcast().unwrap();
            while has_text(&page, "Looking at what there is…") && std::time::Instant::now() < until {
                pump();
            }
            find.set_text("Spanish");
            for _ in 0..60 {
                pump();
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            assert!(!has_text(&page, "Nothing by that name. Try the language, or part of the title."));
            win.destroy();
        });
    }

    /// The owner: "startup import from USB": no internet, a Bible all the same.
    #[test]
    fn a_bible_from_a_file_is_the_one_that_opens() {
        gtk_test(|| {
            let (ctx, f, win) = started();
            let page = on(&f).1;
            assert!(button(&page, "setup-file").is_visible());
            from_file(&f, Err("This zip has no SWORD module in it".into()));
            assert_eq!(on(&f).0, "setup-bible", "still where you choose");
            assert!(f.getting.label.label().contains("no SWORD module"));
            from_file(&f, Ok(crate::carry::Added { names: vec!["testdict".into()], not: vec![] }));
            assert_eq!(on(&f).0, "setup-bible", "a dictionary isn't a Bible");
            // (the file's name is in small letters, the Bible's isn't)
            let web = ctx.lib().get("engWEB2015eb").map(|m| m.name.clone()).expect("the tests' WEB");
            from_file(&f, Ok(crate::carry::Added { names: vec![web.to_lowercase()], not: vec![] }));
            assert_eq!(on(&f).0, "setup-how");
            assert_eq!(ctx.config.borrow().bible, web);
            win.destroy();
        });
    }

    /// The owner: adding a devotional closed the intro and left him in
    /// Downloads. Nothing closes until the end, whichever way he goes.
    #[test]
    fn nothing_closes_until_the_end_and_every_page_goes_on_and_back() {
        gtk_test(|| {
            let (ctx, f, win) = started();
            let (tag, p) = on(&f);
            assert_eq!(tag, "setup-bible");
            assert!(has_text(&p, "The LORD is my shepherd; I shall not want."));
            assert!(button(&p, "setup-get").label().unwrap().contains("King James Version"));
            // the other one reads better to him: the button says so
            find_named(&p, "setup-engWEB2015eb").and_downcast::<gtk::ToggleButton>().unwrap().set_active(true);
            assert!(button(&p, "setup-get").label().unwrap().contains("World English Bible"));
            button(&p, "setup-get").emit_clicked();
            // the owner: "clicking that big GET Button should come with a
            // warning about countries that deem the bible illegal"
            if on(&f).0 == "setup-devotional" {
                // (this Bible is on the computer that runs the test: as if not)
                f.nav.pop();
                once_warned(&f, |f| f.nav.push(&devotional_page(f)));
            }
            let (tag, p) = on(&f);
            assert_eq!(tag, "setup-legal");
            assert!(f.getting.now.borrow().is_none() && ctx.config.borrow().warns(), "nothing goes out before it's read");
            assert_eq!(crooked(&p), Vec::<String>::new());
            button(&p, "setup-understood").emit_clicked();
            assert!(!ctx.config.borrow().warns(), "once is enough");
            let (tag, p) = on(&f);
            assert_eq!(tag, "setup-devotional");
            assert!(f.dialog.parent().is_some() && !ctx.config.borrow().welcomed, "still open");
            find_named(&p, "setup-SME").and_downcast::<gtk::ToggleButton>().unwrap().set_active(true);
            button(&p, "setup-devotional-go").emit_clicked();
            assert_eq!(on(&f).0, "setup-how");
            assert!(f.dialog.parent().is_some(), "still open after a devotional");
            f.nav.pop();
            assert_eq!(on(&f).0, "setup-devotional");
            button(&on(&f).1, "setup-devotional-skip").emit_clicked();
            assert!(find_named(&on(&f).1, "setup-how-basics").and_downcast::<gtk::ToggleButton>().unwrap().is_active());
            button(&on(&f).1, "setup-how-go").emit_clicked();
            assert_eq!(ctx.tour_next.get(), Some(crate::ctx::Which::Basics));
            button(&on(&f).1, "setup-look-go").emit_clicked();
            let (tag, p) = on(&f);
            assert_eq!(tag, "setup-ready");
            assert!(!ctx.config.borrow().welcomed);
            button(&p, "setup-start").emit_clicked();
            pump();
            assert!(ctx.config.borrow().welcomed, "seen once done");
            win.close();
        });
    }

    #[test]
    fn a_download_that_fails_says_so_and_can_be_tried_again() {
        gtk_test(|| {
            let (_ctx, f, win) = started();
            let w = Want { names: vec!["Nowhere".into()], title: "Nowhere Bible".into(), kind: Kind::Bible, module: None };
            want(&f, w);
            for _ in 0..300 {
                pump();
                if !f.getting.failed.borrow().is_empty() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            assert!(f.getting.label.label().starts_with("Couldn’t get Nowhere Bible."), "{}", f.getting.label.label());
            assert!(f.getting.retry.is_visible() && !f.getting.bar.is_visible());
            f.getting.retry.emit_clicked();
            assert!(f.getting.now.borrow().is_some(), "trying again");
            assert!(!f.getting.retry.is_visible());
            win.close();
        });
    }

    #[test]
    fn what_arrives_is_what_opens() {
        gtk_test(|| {
            let (ctx, f, win) = started();
            let have = ctx.lib().modules.iter().find(|m| m.kind == Kind::Bible).map(|m| m.name.clone()).expect("a Bible in the test library");
            ctx.config.borrow_mut().bible = "Nothing".into();
            let w = |n: &str| Want { names: vec![n.into()], title: n.into(), kind: Kind::Bible, module: None };
            // here already: used at once, nothing to download
            want(&f, w(&have));
            assert_eq!(ctx.config.borrow().bible, have);
            assert!(f.getting.now.borrow().is_none() && !f.getting.strip.reveals_child());
            // a devotional is the one Today reads
            f.getting.strip.set_reveal_child(true);
            arrived(&f, &Want { kind: Kind::Devotional, ..w("SME") }, "SME");
            assert_eq!(ctx.config.borrow().devotional, "SME");
            assert!(f.getting.label.label().contains("is here"));
            win.close();
        });
    }

    #[test]
    fn the_look_is_kept_and_no_page_is_crooked() {
        gtk_test(|| {
            let (ctx, f, win) = started();
            for make in [&(|f: &Rc<Flow>| bible_page(f, false)) as &dyn Fn(&Rc<Flow>) -> adw::NavigationPage, &devotional_page, &how_page, &look_page, &ready_page] {
                f.nav.push(&make(&f));
                let (tag, p) = on(&f);
                let start = std::time::Instant::now();
                while start.elapsed().as_millis() < 500 {
                    pump();
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                assert_eq!(crooked(&p), Vec::<String>::new(), "{tag}");
            }
            f.nav.pop();
            let (_, p) = on(&f);
            find_named(&p, "setup-style-dark").and_downcast::<gtk::ToggleButton>().unwrap().set_active(true);
            assert_eq!(ctx.config.borrow().style, "dark");
            assert!(ctx.prefs_stale.get(), "Preferences shows it too");
            // the owner: "this is missing more that we have": all of them
            let n = |id: &str| crate::testutil::descendants(&find_named(&p, id).unwrap()).into_iter().filter(|w| w.is::<gtk::ToggleButton>()).count();
            assert_eq!((n("splashes"), n("loaders")), (crate::splash::STYLES.len(), crate::loader::STYLES.len()));
            crate::theme::apply_style("system");
            win.close();
        });
    }

    #[test]
    fn a_language_is_found_and_the_person_s_own_comes_first() {
        let m = |name: &str, desc: &str, lang: &str| RemoteModule {
            source: bible_sword::install::default_sources().remove(0),
            conf: bible_sword::conf::Conf::parse(&format!("[{name}]\nDescription={desc}\nLang={lang}\nModDrv=zText\nDataPath=./modules/texts/ztext/x/\n")).unwrap(),
        };
        let all = [m("GerLut", "Lutherbibel", "de"), m("KJV", "King James Version", "en"), m("SpaRV1909", "Reina-Valera 1909", "es")];
        let names = |q: &str, l: &str| matching(&all, q, l).0.iter().map(|m| m.name().to_string()).collect::<Vec<_>>();
        assert_eq!(names("", "es")[0], "SpaRV1909");
        assert_eq!(names("deutsch", "en"), ["GerLut"]);
        assert_eq!(names("king", "es"), ["KJV"]);
        assert!(names("klingon", "en").is_empty());
    }

    fn till(f: &Rc<Flow>, ok: impl Fn(&Rc<Flow>) -> bool) -> bool {
        for _ in 0..400 {
            pump();
            if ok(f) {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        false
    }
    fn w(n: &str, kind: Kind) -> Want {
        Want { names: vec![n.into()], title: n.into(), kind, module: None }
    }
    fn idle(f: &Rc<Flow>) -> bool {
        f.getting.now.borrow().is_none() && f.getting.queue.borrow().is_empty()
    }

    #[test]
    fn two_failed_downloads_are_both_tried_again() {
        gtk_test(|| {
            let (_c, f, win) = started();
            want(&f, w("ABible", Kind::Bible));
            want(&f, w("ADevotional", Kind::Devotional));
            assert!(till(&f, idle));
            f.getting.retry.emit_clicked();
            let mut again: Vec<String> = f.getting.now.borrow().iter().chain(f.getting.queue.borrow().iter()).map(|w| w.title.clone()).collect();
            again.sort();
            assert_eq!(again, ["ABible", "ADevotional"]);
            win.close();
        });
    }

    #[test]
    fn a_failed_bible_is_still_said_after_the_devotional_arrives() {
        gtk_test(|| {
            let (_c, f, win) = started();
            want(&f, w("ABible", Kind::Bible));
            assert!(till(&f, idle));
            assert!(f.getting.retry.is_visible());
            *f.getting.now.borrow_mut() = Some(w("SME", Kind::Devotional));
            f.getting.now.borrow_mut().take();
            arrived(&f, &w("SME", Kind::Devotional), "SME");
            assert!(f.getting.retry.is_visible(), "strip now says: {}", f.getting.label.label());
            win.close();
        });
    }

    #[test]
    fn the_last_page_follows_the_download() {
        gtk_test(|| {
            let (_c, f, win) = started();
            *f.getting.now.borrow_mut() = Some(w("ABible", Kind::Bible));
            *f.ctx.library.borrow_mut() = std::sync::Arc::new(bible_sword::Library { modules: vec![], ..Default::default() });
            f.nav.push(&ready_page(&f));
            let (_, p) = on(&f);
            assert!(has_text(&p, "Your Bible is still downloading. It opens by itself when it’s here."));
            f.getting.now.borrow_mut().take();
            failed(&f, w("ABible", Kind::Bible), "No network.");
            pump();
            assert!(!has_text(&p, "Your Bible is still downloading. It opens by itself when it’s here."), "still says it's on its way");
            win.close();
        });
    }

    /// "Can't see": her devotional was forgotten after Back.
    #[test]
    fn the_devotional_picked_is_still_picked_after_going_back() {
        gtk_test(|| {
            let (_c, f, win) = started();
            let id = format!("setup-{}", DEVOTIONALS[0].0[0]);
            let choice = |p: &adw::NavigationPage| crate::testutil::find_named(p.upcast_ref(), &id).and_downcast::<gtk::ToggleButton>().unwrap();
            choice(&devotional_page(&f)).set_active(true);
            assert!(choice(&devotional_page(&f)).is_active());
            win.close();
        });
    }

    /// "Can't see": nothing said that F6 and the Menu key are there.
    #[test]
    fn the_last_page_gives_the_keys() {
        gtk_test(|| {
            let (_c, f, win) = started();
            let last = ready_page(&f);
            let keys = crate::testutil::find_named(last.upcast_ref(), "setup-keys").and_downcast::<gtk::Label>().unwrap();
            assert!(keys.text().contains("F6") && keys.text().contains("Menu key"));
            win.close();
        });
    }

    #[test]
    fn a_locked_bible_isnt_offered() {
        let m = |name: &str, extra: &str| RemoteModule {
            source: bible_sword::install::default_sources().remove(0),
            conf: bible_sword::conf::Conf::parse(&format!("[{name}]\nDescription={name}\nLang=en\nModDrv=zText\nDataPath=./modules/texts/ztext/x/\n{extra}")).unwrap(),
        };
        let all = [m("Open", ""), m("Bought", "CipherKey=\n")];
        assert_eq!(matching(&all, "", "en").0.iter().map(|m| m.name().to_string()).collect::<Vec<_>>(), ["Open"]);
    }
}
