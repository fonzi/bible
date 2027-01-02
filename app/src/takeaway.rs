//! Taking it all with you: another place for the folder, a second folder
//! brought in, everything saved to one file and opened from one. What's done is
//! in `gather.rs` and `onefile.rs`; here it's asked for and told.

use crate::ctx::Ctx;
use crate::folder::{self, Found, Me, Old};
use crate::gather::{self, Disk, Stage, Why};
use crate::i18n::{t, with};
use adw::prelude::*;
use gtk::{gio, glib};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

/// How far it is: what's being done, and how much of it is.
pub type Progress = Arc<Mutex<(Option<Stage>, u64, u64)>>;

/// Why it couldn't be done: a few words, the rest of it, and what to do.
pub fn words(w: &Why) -> (String, String, String) {
    let size = |b: u64| glib::format_size(b).to_string();
    let place = |p: &Path| p.parent().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    match w {
        Why::Room { need, free } => (
            t("there isn’t enough room"),
            with("Your downloads need {need} in {place} and {free} is free.", &[("need", &size(*need)), ("free", &size(*free)), ("place", &place(&folder::notes_now()))]),
            t("Free some room and try again, or leave it."),
        ),
        Why::Away(p) => (
            t("the folder isn’t there"),
            with("It’s {path}, and may be on a drive that isn’t plugged in.", &[("path", &folder::said(p))]),
            t("Plug the drive in and try again, or leave it."),
        ),
        Why::Closed(p) => (
            t("nothing can be saved in the folder"),
            with("It’s {path}, and this computer only lets it be read.", &[("path", &folder::said(p))]),
            t("Allow changes to the folder and try again, or leave it."),
        ),
        Why::File(p, e) => (
            t("one file stopped it"),
            with("It’s {path}: {why}.", &[("path", &folder::said(p)), ("why", e)]),
            t("Look at that file and try again, or leave it."),
        ),
        Why::LeftAlone => (t("that folder can’t be used"), t("It’s the same folder, one inside the other, or one this app is only lent."), t("Choose another folder.")),
    }
}

fn said(w: &Why) -> String {
    let (few, rest, _) = words(w);
    with("It couldn’t be done: {few}. {rest}", &[("few", &few), ("rest", &rest)])
}

/// Does `work` off the window's thread, with the window waiting under it, so
/// nothing is written meanwhile.
fn at_work<T: Send + 'static>(ctx: &Rc<Ctx>, title: &str, work: impl FnOnce(&Progress) -> T + Send + std::panic::UnwindSafe + 'static, then: impl FnOnce(Option<T>) + 'static) {
    ctx.keep_all();
    let col = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(18).margin_top(30).margin_bottom(30).margin_start(30).margin_end(30).build();
    let loader = crate::loader::new(48);
    loader.set_halign(gtk::Align::Center);
    col.append(&loader);
    col.append(&gtk::Label::builder().label(title).wrap(true).justify(gtk::Justification::Center).css_classes(["title-3"]).build());
    let p: Progress = Arc::default();
    let far = p.clone();
    col.append(&crate::loader::line(move || far.lock().ok().map(|p| (p.1, p.2)).filter(|p| p.1 > 0)));
    let d = adw::Dialog::builder().title(title).child(&col).can_close(false).content_width(420).build();
    d.set_widget_name("takeaway-busy");
    d.present(ctx.window.get());
    glib::spawn_future_local(async move {
        let done = gio::spawn_blocking(move || work(&p)).await.ok();
        d.force_close();
        then(done);
    });
}

fn into(p: &Progress) -> impl Fn(Stage, u64, u64) + '_ {
    |s, a, b| {
        if let Ok(mut p) = p.lock() {
            *p = (Some(s), a, b);
        }
    }
}

fn tell(ctx: &Ctx, w: Option<&Why>) {
    ctx.toast(&w.map_or_else(|| t("It stopped."), said));
}

fn downloading(ctx: &Ctx) -> bool {
    let on = !crate::jobs::seen().is_empty();
    if on {
        ctx.toast(&t("Something is downloading. Try again when it’s done."));
    }
    on
}

/// The settings another computer had: all that go with you for someone new
/// here, else only the bookmarks and ticks that aren't here yet.
fn settings_too(ctx: &Ctx, new_here: bool) {
    let Some(text) = folder::whole().and_then(|f| gather::last_used(&f)) else { return };
    let mut c = ctx.config.borrow().clone();
    if new_here {
        c.take_along(&text);
    } else {
        c.add_from(&text);
    }
    *ctx.config.borrow_mut() = c;
    ctx.save_config();
}

/// Keeps everything in another folder from now on.
pub fn change(ctx: &Rc<Ctx>, to: PathBuf, new_here: bool, then: impl FnOnce(bool) + 'static) {
    let Some(f) = folder::whole() else { return };
    if to == f.root || downloading(ctx) {
        return;
    }
    ctx.save_config();
    let c = ctx.clone();
    at_work(
        ctx,
        &t("Copying everything to the new folder"),
        move |p| {
            let old = Old::here();
            gather::change_folder(&old, &f, &to, &Me::here(&old), &Disk::default(), &into(p))
        },
        move |r| {
            match &r {
                Some(Ok((new, _))) => {
                    folder::settle_on(&Found::In(new.clone()));
                    c.config.borrow_mut().notes_dir = new.root.clone();
                    settings_too(&c, new_here);
                    c.save_config();
                    c.refresh_all();
                    c.toast(&t("Everything is in the new folder. The one before is still there, as it was."));
                }
                Some(Err(w)) => tell(&c, Some(w)),
                None => tell(&c, None),
            }
            then(matches!(r, Some(Ok(_))));
        },
    );
}

/// What came, said in a line.
fn came(c: &gather::Came, works: usize) -> String {
    if *c == gather::Came::default() && works == 0 {
        return t("Everything in it was here already.");
    }
    let mut s = vec![t("It’s all here now.")];
    if c.joined > 0 {
        s.push(t("Chapters with notes in both have both."));
    }
    if c.both > 0 {
        s.push(t("Where two files differ, you have the two."));
    }
    s.join(" ")
}

/// Adds what's in another Bible Notes folder to this one.
pub fn bring(ctx: &Rc<Ctx>, from: PathBuf, new_here: bool, then: impl FnOnce(Option<String>) + 'static) {
    let Some(f) = folder::whole() else { return };
    if !gather::looks_like_one(&from) {
        ctx.toast(&t("There are no notes of Bible’s in that folder."));
        return then(None);
    }
    let c = ctx.clone();
    at_work(ctx, &t("Adding what’s in that folder"), move |p| gather::bring_in(&from, &f.root, &Disk::default(), &into(p)), move |r| finish(&c, r.map(|r| r.map(|x| (x, vec![]))), new_here, then));
}

fn finish(c: &Rc<Ctx>, r: Option<Result<(gather::Came, Vec<String>), Why>>, new_here: bool, then: impl FnOnce(Option<String>)) {
    match r {
        Some(Ok((x, works))) => {
            settings_too(c, new_here);
            crate::sync::run(c);
            c.rescan();
            c.refresh_all();
            let says = came(&x, works.len());
            c.toast(&says);
            then(Some(says));
        }
        Some(Err(w)) => {
            tell(c, Some(&w));
            then(None);
        }
        None => {
            tell(c, None);
            then(None);
        }
    }
}

/// Saves everything to one file, where the person says.
pub fn save(ctx: &Rc<Ctx>, win: Option<&gtk::Window>) {
    if downloading(ctx) {
        return;
    }
    let name = format!("Bible Notes {}.zip", crate::clock::today().format("%Y-%m-%d"));
    let d = gtk::FileDialog::builder().title(t("Save everything to one file")).initial_name(name).build();
    let ctx = ctx.clone();
    d.save(win, gio::Cancellable::NONE, move |r| {
        let (Some(to), Some(f)) = (r.ok().and_then(|f| f.path()), folder::whole()) else { return };
        let mine = bible_sword::module::user_root();
        let works: Vec<_> = ctx.lib().modules.iter().filter(|m| m.root == mine).cloned().collect();
        let c = ctx.clone();
        ctx.save_config();
        at_work(
            &ctx,
            &t("Saving everything to one file"),
            move |p| crate::onefile::save(&f, &works, &to, &into(p)),
            move |r| match r {
                Some(Ok(left)) if left.is_empty() => c.toast(&t("Everything is saved.")),
                Some(Ok(left)) => c.toast(&t("Saved, without these, whose licence doesn’t let them be copied: {}").replace("{}", &left.join(", "))),
                Some(Err(w)) => tell(&c, Some(&w)),
                None => tell(&c, None),
            },
        );
    });
}

/// Opens one that was saved so, here or on another computer.
pub fn open(ctx: &Rc<Ctx>, win: Option<&gtk::Window>, new_here: bool, then: impl FnOnce(Option<String>) + 'static) {
    let filter = gtk::FileFilter::new();
    filter.set_name(Some(&t("A file Bible saved (.zip)")));
    filter.add_pattern("*.zip");
    let filters = gio::ListStore::new::<gtk::FileFilter>();
    filters.append(&filter);
    let d = gtk::FileDialog::builder().title(t("Open a file you saved")).filters(&filters).build();
    let ctx = ctx.clone();
    d.open(win, gio::Cancellable::NONE, move |r| {
        let (Some(file), Some(f)) = (r.ok().and_then(|f| f.path()), folder::whole()) else { return };
        let (c, lib) = (ctx.clone(), ctx.lib());
        at_work(
            &ctx,
            &t("Opening what you saved"),
            move |p| crate::onefile::open(&file, &f, &bible_sword::module::user_root(), &|n| lib.get(n).is_some(), &Disk::default(), &into(p)),
            move |r| finish(&c, r, new_here, then),
        );
    });
}

/// Asks for a folder.
pub fn ask_folder(title: &str, win: Option<&gtk::Window>, then: impl FnOnce(PathBuf) + 'static) {
    let d = gtk::FileDialog::builder().title(title).modal(true).build();
    d.select_folder(win, gio::Cancellable::NONE, move |r| {
        if let Some(p) = r.ok().and_then(|f| f.path()) {
            then(p);
        }
    });
}

fn row(title: &str, line: &str, button: &str, name: &str) -> (adw::ActionRow, gtk::Button) {
    let r = adw::ActionRow::builder().title(title).subtitle(line).build();
    let b = gtk::Button::with_label(button);
    b.set_valign(gtk::Align::Center);
    b.set_widget_name(name);
    b.update_property(&[gtk::accessible::Property::Label(&format!("{title}: {button}"))]);
    r.add_suffix(&b);
    (r, b)
}

/// The rows in Preferences, under Notes.
pub fn group(ctx: &Rc<Ctx>) -> adw::PreferencesGroup {
    let g = adw::PreferencesGroup::builder().title(t("Take everything with you")).build();
    let win = |b: &gtk::Button| b.root().and_downcast::<gtk::Window>();
    if folder::whole().is_none() {
        let (r, b) = row(&t("Move everything into one folder"), &t("Your notes, settings and downloads together, to copy or back up. Bible closes and opens again"), &t("Move"), "takeaway-move");
        let c = ctx.clone();
        b.connect_clicked(move |_| {
            c.config.borrow_mut().move_later.clear();
            c.save_config();
            crate::update::restart();
        });
        g.add(&r);
        return g;
    }
    g.set_description(Some(&t("Your notes, settings and downloads are all in the notes folder. Copy it to a USB stick or another computer, and everything goes along.")));
    let (r, b) = row(&t("Save everything to one file"), &t("With the Bibles and books that may be copied"), &t("Save…"), "takeaway-save");
    let c = ctx.clone();
    b.connect_clicked(move |b| save(&c, win(b).as_ref()));
    g.add(&r);
    let (r, b) = row(&t("Open a file you saved"), &t("What’s in it is added to what’s here"), &t("Open…"), "takeaway-open");
    let c = ctx.clone();
    b.connect_clicked(move |b| open(&c, win(b).as_ref(), false, |_| ()));
    g.add(&r);
    let (r, b) = row(&t("Add another Bible Notes folder"), &t("From a stick or another computer. Nothing in it changes"), &t("Choose…"), "takeaway-bring");
    let c = ctx.clone();
    b.connect_clicked(move |b| {
        let c = c.clone();
        ask_folder(&t("Choose the Bible Notes folder"), win(b).as_ref(), move |p| bring(&c, p, false, |_| ()));
    });
    g.add(&r);
    g
}

/// Where the folder is, and how large, once that's been counted.
pub fn size_in(row: &adw::ActionRow) {
    let Some(f) = folder::whole() else { return };
    let at = folder::said(&f.root);
    row.set_subtitle(&glib::markup_escape_text(&at));
    // (golden pictures: the same on every computer)
    if crate::clock::is_still() {
        return;
    }
    let row = row.downgrade();
    glib::spawn_future_local(async move {
        let n = gio::spawn_blocking(move || gather::size_of(&f.root)).await.unwrap_or(0);
        if let Some(r) = row.upgrade() {
            r.set_subtitle(&glib::markup_escape_text(&format!("{at} · {}", glib::format_size(n))));
        }
    });
}
