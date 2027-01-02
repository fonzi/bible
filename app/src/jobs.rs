//! Every download the app has under way, in one place: the bar along the
//! bottom of the window, Downloading Now in Downloads, and the line beside
//! the button that was pressed all draw from here. "Download All" is one
//! download of many things, one after another.

use crate::ctx::Ctx;
use crate::i18n::t;
use adw::prelude::*;
use bible_core::audio::size;
use bible_sword::install::{self, Watch};
use gtk::{gio, glib};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

pub type Get = Arc<dyn Fn() -> Result<(), String> + Send + Sync>;

/// One thing to download, as part of "Download All".
#[derive(Clone)]
pub struct Item {
    /// the same as where it's downloaded by itself
    pub key: String,
    pub name: String,
    /// how large it is, where that's known
    pub bytes: Option<u64>,
    /// where to ask how large it is, where it isn't
    pub ask: Option<String>,
    /// seconds to leave between one and the next, for a site that minds
    pub wait: u64,
    pub get: Get,
}

struct Job {
    id: u64,
    key: String,
    name: String,
    icon: &'static str,
    watch: Arc<Watch>,
    /// how large it all is, where that's known
    takes: Option<u64>,
    /// how many of how many, where it comes in pieces
    parts: Option<(u64, u64)>,
    /// for "Download All": what it's at, and what's left to come
    all: bool,
    now: Option<(String, String)>,
    left: Vec<String>,
    waiting: bool,
}

/// What didn't download, and the way to try it again.
#[derive(Clone)]
pub struct Failed {
    pub of: String,
    pub icon: &'static str,
    pub item: Item,
    pub why: String,
}

/// How a "Download All" ended, until it's been seen.
#[derive(Clone)]
struct End {
    said: String,
    failed: usize,
    why: String,
    at: std::time::Instant,
}

#[derive(Default)]
struct All {
    jobs: Vec<Job>,
    failed: Vec<Failed>,
    end: Option<End>,
    next: u64,
}

static ALL: Mutex<All> = Mutex::new(All { jobs: vec![], failed: vec![], end: None, next: 1 });
/// Goes up when a download begins, ends or fails: what lists them draws again.
static TURN: AtomicU64 = AtomicU64::new(0);
/// A "Download All" ended since `ended` was asked.
static ENDED: AtomicBool = AtomicBool::new(false);
/// The bar was pressed: Downloads opens at what's coming.
static SHOW: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// the download this thread is on: its number, and whether it's one of many
    static MINE: Cell<Option<(u64, bool)>> = const { Cell::new(None) };
}

fn all() -> MutexGuard<'static, All> {
    ALL.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn turn() -> u64 {
    TURN.load(Relaxed)
}

pub fn ended() -> bool {
    ENDED.swap(false, Relaxed)
}

pub fn wanted() -> bool {
    SHOW.swap(false, Relaxed)
}

/// Whether a download was ended by the person, not by a fault.
pub fn is_stopped(e: &str) -> bool {
    e.contains(install::STOPPED)
}

/// What a page shows of one download.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub id: u64,
    pub name: String,
    pub icon: &'static str,
    pub says: String,
    /// how far, 0 to 1; None while nothing's known
    pub far: Option<f64>,
    pub waiting: bool,
}

fn see(j: &Job) -> Seen {
    let w = &j.watch;
    let (done, of, sum) = (w.done.load(Relaxed), w.of.load(Relaxed), w.sum.load(Relaxed));
    let file = if of > 0 { format!("{} {} {}", size(done), t("of"), size(of.max(done))) } else { size(done) };
    let mut s = Seen { id: j.id, name: j.name.clone(), icon: j.icon, says: String::new(), far: None, waiting: j.waiting };
    if w.stop.load(Relaxed) {
        s.says = t("Stopping…");
    } else if j.waiting {
        s.says = t("Waiting for the one before it");
    } else if j.all {
        let (i, n) = j.parts.unwrap_or_default();
        // the one that's coming counts for as much of it as is here
        let part = if of > 0 { (done as f64 / of as f64).min(1.0) } else { 0.0 };
        s.far = (n > 0).then(|| ((i as f64 + part) / n as f64).min(1.0));
        if n > 0 {
            s.name = format!("{}: {} {} {n}", j.name, (i + 1).min(n), t("of"));
        }
        let much = match j.takes {
            Some(b) if sum > 0 => format!("{} {} {} {}", size(sum), t("of"), t("about"), size(b.max(sum))),
            _ if sum > 0 => size(sum),
            _ => String::new(),
        };
        let now = j.now.as_ref().map(|n| n.1.clone()).unwrap_or_default();
        s.says = [much, now].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
    } else if let Some((i, n)) = j.parts.filter(|p| p.1 > 0) {
        s.far = Some((i as f64 / n as f64).min(1.0));
        s.says = format!("{i} {} {n}", t("of"));
    } else if let Some(b) = j.takes {
        s.far = (sum > 0).then(|| (sum as f64 / b as f64).min(0.99));
        s.says = format!("{} {} {} {}", size(sum), t("of"), t("about"), size(b.max(sum)));
    } else if done > 0 {
        s.far = (of > 0).then(|| (done as f64 / of as f64).min(1.0));
        s.says = file;
    }
    if s.says.is_empty() {
        s.says = t("Asking the site…");
    }
    s
}

/// What's under way, in the order it was asked for.
pub fn seen() -> Vec<Seen> {
    all().jobs.iter().map(see).collect()
}

pub fn failed() -> Vec<Failed> {
    all().failed.clone()
}

/// How one thing stands, by itself or as one of many.
#[derive(Clone, Debug, PartialEq)]
pub enum Stands {
    Coming(Seen),
    /// further down a "Download All"
    Later,
}

pub fn stands(key: &str) -> Option<Stands> {
    let a = all();
    if let Some(j) = a.jobs.iter().find(|j| j.key == key) {
        return Some(Stands::Coming(see(j)));
    }
    for j in &a.jobs {
        if j.now.as_ref().is_some_and(|n| n.0 == key) {
            let (done, of) = (j.watch.done.load(Relaxed), j.watch.of.load(Relaxed));
            let mut s = see(j);
            s.far = (of > 0).then(|| (done as f64 / of as f64).min(1.0));
            s.says = if of > 0 { format!("{} {} {}", size(done), t("of"), size(of.max(done))) } else { size(done) };
            return Some(Stands::Coming(s));
        }
        if j.left.iter().any(|k| k == key) {
            return Some(Stands::Later);
        }
    }
    None
}

pub fn stop(id: u64) {
    if let Some(j) = all().jobs.iter().find(|j| j.id == id) {
        j.watch.stop.store(true, Relaxed);
    }
}

pub fn stop_all() {
    for j in &all().jobs {
        j.watch.stop.store(true, Relaxed);
    }
}

fn add(a: &mut All, key: &str, name: &str, icon: &'static str, takes: Option<u64>) -> (u64, Arc<Watch>) {
    let (id, watch) = (a.next, Arc::new(Watch::default()));
    a.next += 1;
    a.jobs.push(Job { id, key: key.into(), name: name.into(), icon, watch: watch.clone(), takes, parts: None, all: false, now: None, left: vec![], waiting: false });
    TURN.fetch_add(1, Relaxed);
    (id, watch)
}

/// Off the list, however it ends.
struct Over(u64);
impl Drop for Over {
    fn drop(&mut self) {
        all().jobs.retain(|j| j.id != self.0);
        MINE.with(|m| m.set(None));
        TURN.fetch_add(1, Relaxed);
    }
}

fn with(id: u64, f: impl FnOnce(&mut Job)) {
    if let Some(j) = all().jobs.iter_mut().find(|j| j.id == id) {
        f(j);
    }
}

/// How many of how many, told by a download that comes in pieces.
pub fn parts(done: u64, of: u64) {
    if let Some((id, false)) = MINE.with(|m| m.get()) {
        with(id, |j| j.parts = Some((done, of)));
    }
}

/// Runs one download, off the main thread, where everyone can see and stop
/// it. Inside a "Download All" it's part of that.
pub fn run<T, E: ToString>(key: &str, name: &str, icon: &'static str, takes: Option<u64>, f: impl FnOnce() -> Result<T, E>) -> Result<T, String> {
    if MINE.with(|m| m.get()).is_some() {
        return f().map_err(|e| e.to_string());
    }
    let (id, watch) = {
        let mut a = all();
        if a.jobs.iter().any(|j| j.key == key || j.now.as_ref().is_some_and(|n| n.0 == key)) {
            return Err(t("It’s downloading already"));
        }
        a.failed.retain(|f| f.item.key != key);
        add(&mut a, key, name, icon, takes)
    };
    let _over = Over(id);
    MINE.with(|m| m.set(Some((id, false))));
    install::watching(watch, f).map_err(|e| e.to_string())
}

/// How much room there is where downloads are kept.
fn room() -> Option<u64> {
    if crate::clock::is_still() {
        return Some(100_000_000_000);
    }
    let mut d = crate::folder::downloads();
    while !d.exists() {
        d = d.parent()?.to_path_buf();
    }
    let i = gio::File::for_path(d).query_filesystem_info("filesystem::free", gio::Cancellable::NONE).ok()?;
    i.has_attribute("filesystem::free").then(|| i.attribute_uint64("filesystem::free"))
}

/// How large they all are, from those whose size is known: a guess for the
/// rest at the same rate, and None where no size is known.
fn total(sizes: &[Option<u64>], of: usize) -> Option<u64> {
    let known: Vec<u64> = sizes.iter().flatten().copied().collect();
    if known.is_empty() {
        return None;
    }
    let sum: u128 = known.iter().map(|&b| b as u128).sum();
    Some((sum * of as u128 / known.len() as u128).min(u64::MAX as u128) as u64)
}

/// "97 not downloaded yet · about 640.0 MB · 212.0 GB free on this computer"
fn line(n: usize, takes: Option<u64>, free: Option<u64>) -> String {
    let mut s = vec![format!("{n} {}", t("not downloaded yet"))];
    s.extend(takes.map(|b| format!("{} {}", t("about"), size(b))));
    s.extend(free.map(|b| format!("{} {}", size(b), t("free on this computer"))));
    s.join(" · ")
}

/// Whether they'd fit, with a little left over.
fn fits(takes: Option<u64>, free: Option<u64>) -> bool {
    match (takes, free) {
        (Some(b), Some(f)) => b.saturating_add(200_000_000) < f,
        _ => true,
    }
}

fn no_room() -> String {
    t("There isn’t enough room for all of them. Get them one at a time, or make some room.")
}

/// How many are asked for their size: enough for a fair guess at the rest.
const ASKED: usize = 12;

/// The whole of a "Download All": its turn, its size, then each in order.
/// What fails is kept to try again; three in a row (no connection, a site
/// that's down) end it.
fn go_through(id: u64, watch: &Watch, what: &str, icon: &'static str, items: &[Item]) -> (usize, Vec<Failed>, String) {
    let stop = || watch.stop.load(Relaxed);
    // one list at a time, in the order they were asked for
    while !stop() && all().jobs.iter().take_while(|j| j.id != id).any(|j| j.all) {
        std::thread::sleep(Duration::from_millis(100));
    }
    with(id, |j| j.waiting = false);
    let sizes: Vec<Option<u64>> = items.iter().map(|i| i.bytes).collect();
    let mut takes = total(&sizes, items.len());
    if takes.is_none() {
        // some from all through the list, not only its beginning
        let asks: Vec<&String> = items.iter().filter_map(|i| i.ask.as_ref()).collect();
        let step = asks.len().div_ceil(ASKED).max(1);
        let said: Vec<Option<u64>> = asks.into_iter().step_by(step).take_while(|_| !stop()).map(|u| install::size_of(u)).collect();
        takes = total(&said, items.len());
    }
    if !fits(takes, room()) {
        return (0, vec![], no_room());
    }
    let n = items.len() as u64;
    let (mut got, mut failed, mut row) = (0, vec![], 0);
    for (i, x) in items.iter().enumerate() {
        if stop() {
            break;
        }
        with(id, |j| {
            j.takes = takes;
            j.parts = Some((i as u64, n));
            j.now = Some((x.key.clone(), x.name.clone()));
            j.left = items[i + 1..].iter().map(|x| x.key.clone()).collect();
            j.watch.done.store(0, Relaxed);
            j.watch.of.store(0, Relaxed);
        });
        // asked for by itself meanwhile: that one will do
        if all().jobs.iter().any(|j| j.key == x.key) {
            got += 1;
            continue;
        }
        match (x.get)() {
            Ok(()) => (got, row) = (got + 1, 0),
            Err(e) if stop() || is_stopped(&e) => break,
            Err(e) => {
                failed.push(Failed { of: what.into(), icon, item: x.clone(), why: crate::ctx::download_error(&e) });
                row += 1;
                if row == 3 {
                    break;
                }
            }
        }
        if i + 1 < items.len() {
            install::pause(Duration::from_secs(x.wait));
        }
    }
    let why = if row == 3 { failed.last().map(|f| f.why.clone()).unwrap_or_default() } else { String::new() };
    (got, failed, why)
}

/// Starts a "Download All". Nothing covers the page: the bar at the bottom
/// goes with you.
pub fn begin(ctx: &Rc<Ctx>, what: &str, icon: &'static str, done: &str, items: Vec<Item>) {
    if ctx.config.borrow().offline {
        ctx.toast(&t("Work offline is on. Turn it off in Preferences to download."));
        return;
    }
    let key = format!("all:{what}");
    let (id, watch) = {
        let mut a = all();
        if items.is_empty() || a.jobs.iter().any(|j| j.key == key) {
            return;
        }
        a.failed.retain(|f| !items.iter().any(|i| i.key == f.item.key));
        a.end = None;
        let r = add(&mut a, &key, what, icon, None);
        let j = a.jobs.last_mut().expect("just added");
        (j.all, j.waiting) = (true, true);
        j.left = items.iter().map(|i| i.key.clone()).collect();
        r
    };
    let (c, what, done, of) = (ctx.clone(), what.to_string(), done.to_string(), items.len());
    glib::spawn_future_local(async move {
        let wh = what.clone();
        let res = gio::spawn_blocking(move || {
            let _over = Over(id);
            MINE.with(|m| m.set(Some((id, true))));
            let w = watch.clone();
            let r = install::watching(watch, || go_through(id, &w, &wh, icon, &items));
            (r, w.stop.load(Relaxed))
        })
        .await;
        let ((got, failed, why), stopped) = res.unwrap_or(((0, vec![], t("The download stopped unexpectedly.")), false));
        let said = if got == of { format!("{what}: {done}") } else { format!("{what}: {got} {} {of}{}", t("of"), if stopped { format!(", {}", t("stopped")) } else { String::new() }) };
        {
            let mut a = all();
            a.end = Some(End { said: said.clone(), failed: failed.len(), why, at: std::time::Instant::now() });
            a.failed.extend(failed);
        }
        ENDED.store(true, Relaxed);
        TURN.fetch_add(1, Relaxed);
        // the lists again, with what's here now
        c.rescan();
        c.say(&said);
    });
}

/// Tries again what didn't download.
pub fn try_again(ctx: &Rc<Ctx>, which: Option<&str>) {
    if ctx.config.borrow().offline {
        return ctx.toast(&t("Work offline is on. Turn it off in Preferences to download."));
    }
    let (mut of, mut icon, mut items) = (String::new(), "folder-download-symbolic", vec![]);
    {
        let mut a = all();
        // its list is at it already: what failed stays, to try after
        let busy = a.failed.iter().find(|f| which.is_none_or(|k| k == f.item.key)).is_some_and(|f| a.jobs.iter().any(|j| j.key == format!("all:{}", f.of)));
        if busy {
            drop(a);
            return ctx.toast(&t("It’s downloading already"));
        }
        a.failed.retain(|f| {
            // (one list's at a time: each keeps its name)
            let mine = which.map_or(of.is_empty() || of == f.of, |k| k == f.item.key);
            if mine {
                (of, icon) = (f.of.clone(), f.icon);
                items.push(f.item.clone());
            }
            !mine
        });
    }
    begin(ctx, &of, icon, &t("all downloaded"), items);
}

/// Puts "Download All" at the head of a list, for what's in it that isn't
/// here yet, and says under its title how much that is and how much room
/// there is. Gives the box it's in, for another button beside it.
pub fn offer(ctx: &Rc<Ctx>, g: &adw::PreferencesGroup, what: &str, icon: &'static str, items: Vec<Item>) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    b.set_valign(gtk::Align::Start);
    g.set_header_suffix(Some(&b));
    if items.is_empty() {
        return b;
    }
    let sizes: Vec<Option<u64>> = items.iter().map(|i| i.bytes).collect();
    let (takes, free) = (total(&sizes, items.len()), room());
    let ok = fits(takes, free);
    let mut says = line(items.len(), takes, free);
    if !ok {
        says.push_str(&format!("\n{}", no_room()));
    }
    g.set_description(Some(&match g.description().filter(|d| !d.is_empty()) {
        Some(d) => format!("{d}\n{says}"),
        None => says,
    }));
    let key = format!("all:{what}");
    let get = gtk::Button::with_label(&t("Download All"));
    get.set_widget_name("getall");
    get.set_sensitive(ok);
    get.update_property(&[gtk::accessible::Property::Label(&format!("{}: {what}", t("Download All")))]);
    b.append(&strip(&key, Some(&get)));
    b.append(&get);
    let (c, wh) = (ctx.clone(), what.to_string());
    get.connect_clicked(move |_| begin(&c, &wh, icon, &t("all downloaded"), items.clone()));
    b
}

fn stop_button(name: &str) -> gtk::Button {
    let b = gtk::Button::builder().icon_name("window-close-symbolic").tooltip_text(t("Stop")).valign(gtk::Align::Center).css_classes(["flat", "circular"]).build();
    b.set_widget_name(name);
    b
}

fn progress(width: i32) -> gtk::ProgressBar {
    gtk::ProgressBar::builder().valign(gtk::Align::Center).pulse_step(0.06).width_request(width).build()
}

fn fill(bar: &gtk::ProgressBar, far: Option<f64>) {
    match far {
        Some(f) => bar.set_fraction(f),
        None => bar.pulse(),
    }
}

/// How far one download is, beside its button: a line that fills, how much
/// is here, and a way to stop. It shows only while that's coming, and the
/// button only while it isn't.
pub fn strip(key: &str, instead_of: Option<&gtk::Button>) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    b.set_widget_name("job-strip");
    b.set_valign(gtk::Align::Center);
    let col = gtk::Box::new(gtk::Orientation::Vertical, 4);
    col.set_valign(gtk::Align::Center);
    col.set_hexpand(true);
    let bar = progress(130);
    let says = gtk::Label::builder().xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).max_width_chars(26).css_classes(["caption", "dim-label", "numeric"]).build();
    col.append(&bar);
    col.append(&says);
    let x = stop_button("job-stop");
    b.append(&col);
    b.append(&x);
    let id = Rc::new(Cell::new(0));
    let i = id.clone();
    x.connect_clicked(move |b| {
        b.set_sensitive(false);
        stop(i.get());
    });
    // (a whole list's words are in the bar at the bottom)
    if key.starts_with("all:") {
        col.remove(&says);
        bar.set_width_request(100);
    }
    let (key, btn) = (key.to_string(), instead_of.map(|b| b.downgrade()));
    let draw = move |b: &gtk::Box| {
        let now = stands(&key);
        let on = now.is_some();
        if b.is_visible() != on {
            b.set_visible(on);
            x.set_sensitive(true);
        }
        if let Some(w) = btn.as_ref().and_then(|w| w.upgrade()) {
            if w.is_visible() == on {
                w.set_visible(!on);
            }
        }
        match now {
            Some(Stands::Coming(s)) => {
                id.set(s.id);
                bar.set_visible(!s.waiting);
                x.set_visible(true);
                fill(&bar, s.far);
                says.set_text(&s.says);
            }
            Some(Stands::Later) => {
                bar.set_visible(false);
                x.set_visible(false);
                says.set_text(&t("Waiting"));
            }
            None => {}
        }
    };
    draw(&b);
    let w = b.downgrade();
    glib::timeout_add_local(Duration::from_millis(250), move || {
        let Some(b) = w.upgrade() else { return glib::ControlFlow::Break };
        draw(&b);
        glib::ControlFlow::Continue
    });
    b
}

/// What the bar along the bottom of the window shows while anything
/// downloads: what, how far, and a way to stop. Show opens all of it.
pub fn bar(ctx: &Rc<Ctx>) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    b.set_widget_name("download-bar");
    b.set_visible(false);
    let icon = gtk::Image::from_icon_name("folder-download-symbolic");
    let name = gtk::Label::builder().ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["caption-heading", "numeric"]).build();
    let line = progress(160);
    let says = gtk::Label::builder().xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["caption", "numeric"]).build();
    let small = |label: &str, id: &str| {
        let b = gtk::Button::builder().label(t(label)).valign(gtk::Align::Center).css_classes(["caption-heading"]).build();
        b.set_widget_name(id);
        b
    };
    let (again, show, x) = (small("Try Again", "bar-again"), small("Show", "bar-show"), stop_button("bar-stop"));
    b.append(&icon);
    b.append(&name);
    b.append(&line);
    b.append(&says);
    b.append(&again);
    b.append(&show);
    b.append(&x);
    let c = ctx.clone();
    show.connect_clicked(move |_| {
        SHOW.store(true, Relaxed);
        all().end = None;
        c.go("library");
    });
    let c = ctx.clone();
    again.connect_clicked(move |_| try_again(&c, None));
    x.connect_clicked(move |_| {
        let mut a = all();
        match a.jobs.iter().find(|j| !j.waiting).or(a.jobs.first()) {
            Some(j) => j.watch.stop.store(true, Relaxed),
            None => a.end = None,
        }
    });
    let draw = move |r: &gtk::Box| {
        let (jobs, end) = (seen(), all().end.clone());
        if let Some(j) = jobs.iter().find(|j| !j.waiting).or(jobs.first()) {
            icon.set_icon_name(Some("folder-download-symbolic"));
            name.set_text(&j.name);
            line.set_visible(true);
            fill(&line, j.far);
            says.set_text(&if jobs.len() > 1 { format!("{} · {} {} {}", j.says, t("and"), jobs.len() - 1, t("more")) } else { j.says.clone() });
            again.set_visible(false);
            show.set_visible(true);
            x.set_tooltip_text(Some(&t("Stop")));
            r.set_visible(true);
        } else if let Some(e) = end {
            // done is said and gone; what failed stays until it's seen
            if e.failed == 0 && e.why.is_empty() && e.at.elapsed().as_secs() >= 8 {
                all().end = None;
                r.set_visible(false);
                return;
            }
            let bad = e.failed > 0 || !e.why.is_empty();
            icon.set_icon_name(Some(if bad { "dialog-warning-symbolic" } else { "object-select-symbolic" }));
            name.set_text(&e.said);
            line.set_visible(false);
            let n = (e.failed > 0).then(|| format!("{} {}", e.failed, t("didn’t download")));
            says.set_text(&n.into_iter().chain((!e.why.is_empty()).then_some(e.why)).collect::<Vec<_>>().join(". "));
            again.set_visible(e.failed > 0);
            show.set_visible(true);
            x.set_tooltip_text(Some(&t("Close")));
            r.set_visible(true);
        } else {
            r.set_visible(false);
        }
    };
    let w = b.downgrade();
    glib::timeout_add_local(Duration::from_millis(250), move || {
        let Some(b) = w.upgrade() else { return glib::ControlFlow::Break };
        draw(&b);
        glib::ControlFlow::Continue
    });
    b
}

/// Downloading Now, first in Downloads: everything on its way with a way to
/// stop each, and what didn't come with why. None when there's neither.
pub fn list(ctx: &Rc<Ctx>) -> Option<(adw::PreferencesGroup, usize)> {
    let (jobs, bad) = (seen(), failed());
    if jobs.is_empty() && bad.is_empty() {
        return None;
    }
    let g = adw::PreferencesGroup::builder().title(t("Downloading now")).build();
    if jobs.is_empty() {
        g.set_description(Some(&t("Nothing is on its way. These didn’t download.")));
    } else {
        g.set_description(Some(&t("It goes on while you read.")));
        let stop = gtk::Button::builder().label(t("Stop All")).valign(gtk::Align::Start).build();
        stop.set_widget_name("jobs-stop-all");
        stop.connect_clicked(|_| stop_all());
        g.set_header_suffix(Some(&stop));
    }
    for j in &jobs {
        let row = gtk::ListBoxRow::builder().activatable(false).build();
        row.set_widget_name("job-row");
        let b = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        for m in [gtk::Box::set_margin_start, gtk::Box::set_margin_end, gtk::Box::set_margin_top, gtk::Box::set_margin_bottom] {
            m(&b, 12);
        }
        b.append(&gtk::Image::from_icon_name(j.icon));
        let col = gtk::Box::new(gtk::Orientation::Vertical, 5);
        col.set_hexpand(true);
        let name = gtk::Label::builder().xalign(0.0).wrap(true).build();
        let says = gtk::Label::builder().xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["caption", "dim-label", "numeric"]).build();
        let bar = progress(-1);
        bar.set_hexpand(true);
        col.append(&name);
        col.append(&says);
        col.append(&bar);
        b.append(&col);
        let x = stop_button("job-stop");
        let id = j.id;
        x.connect_clicked(move |b| {
            b.set_sensitive(false);
            stop(id);
        });
        b.append(&x);
        row.set_child(Some(&b));
        g.add(&row);
        let draw = move || {
            let Some(j) = seen().into_iter().find(|j| j.id == id) else { return };
            name.set_text(&j.name);
            says.set_text(&j.says);
            bar.set_visible(!j.waiting);
            fill(&bar, j.far);
        };
        draw();
        let w = row.downgrade();
        glib::timeout_add_local(Duration::from_millis(250), move || {
            if w.upgrade().is_none() {
                return glib::ControlFlow::Break;
            }
            draw();
            glib::ControlFlow::Continue
        });
    }
    for f in &bad {
        let row = adw::ActionRow::builder().title(glib::markup_escape_text(&f.item.name)).subtitle(glib::markup_escape_text(&format!("{} · {}", f.of, f.why))).build();
        row.add_prefix(&gtk::Image::from_icon_name("dialog-warning-symbolic"));
        let b = gtk::Button::builder().label(t("Try Again")).valign(gtk::Align::Center).build();
        let (c, k) = (ctx.clone(), f.item.key.clone());
        b.connect_clicked(move |_| try_again(&c, Some(&k)));
        row.add_suffix(&b);
        g.add(&row);
    }
    Some((g, jobs.len() + bad.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{find_named, gtk_test, has_text, pump};

    fn item(name: &str, bytes: Option<u64>, get: impl Fn() -> Result<(), String> + Send + Sync + 'static) -> Item {
        Item { key: format!("test:{name}"), name: name.into(), bytes, ask: None, wait: 0, get: Arc::new(get) }
    }

    fn until(what: &str, f: impl Fn() -> bool) {
        for _ in 0..300 {
            pump();
            if f() {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("never: {what}");
    }

    /// Holds a download until it's let go, or stopped.
    fn held(go: &Arc<AtomicBool>) -> impl Fn() -> Result<(), String> + Send + Sync + 'static {
        let go = go.clone();
        move || {
            while !go.load(Relaxed) {
                if install::stopped() {
                    return Err(install::STOPPED.into());
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            Ok(())
        }
    }

    #[test]
    fn it_says_how_much_there_is_and_how_much_room() {
        assert_eq!(total(&[Some(10), Some(30)], 2), Some(40));
        // those that don't say count as much as the others
        assert_eq!(total(&[Some(10), None, Some(30)], 3), Some(60));
        assert_eq!(total(&[None], 1), None);
        // a size that's absurd isn't a crash
        assert_eq!(total(&[Some(u64::MAX), Some(u64::MAX)], 2), Some(u64::MAX));
        assert_eq!(line(97, Some(640_000_000), Some(212_000_000_000)), "97 not downloaded yet · about 640.0 MB · 212.0 GB free on this computer");
        assert!(fits(Some(1), Some(1_000_000_000)) && !fits(Some(900_000_000), Some(1_000_000_000)) && fits(None, Some(1)));
        assert!(room().is_some_and(|b| b > 0));
    }

    /// The owner: "have a download all in each tab and give how much space",
    /// and "instead of a modal … at the bottom, where the user can continue
    /// using the app but a tiny download bar shows".
    #[test]
    fn download_all_goes_on_in_a_bar_at_the_bottom_with_nothing_over_the_page() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            all().end = None; // (what another test's download ended as)
            let win = adw::ApplicationWindow::builder().default_width(900).default_height(700).build();
            let _ = ctx.window.set(win.clone());
            let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
            let g = adw::PreferencesGroup::builder().title("Bibles").build();
            let (go, got) = (Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(vec![])));
            let g2 = got.clone();
            let items = vec![item("KJV", Some(5_000_000), held(&go)), item("ASV", Some(5_000_000), move || { g2.lock().unwrap().push("ASV"); Ok(()) }), item("Broken", None, || Err("status code 500".into()))];
            offer(&ctx, &g, "Bibles", "bibleapp-book-symbolic", items);
            page.append(&g);
            let row = strip("test:ASV", None);
            page.append(&row);
            let bar = bar(&ctx);
            page.append(&bar);
            win.set_content(Some(&page));
            win.present();
            pump();
            assert!(g.description().unwrap().starts_with("3 not downloaded yet · about 15.0 MB · "), "{:?}", g.description());
            assert!(!bar.is_visible() && !row.is_visible());
            let get = find_named(g.upcast_ref(), "getall").and_downcast::<gtk::Button>().unwrap();
            get.emit_clicked();
            until("the bar", || bar.is_visible() && has_text(bar.upcast_ref(), "Bibles: 1 of 3"));
            assert!(win.visible_dialog().is_none(), "nothing over the page");
            until("the button gives way", || !get.is_visible());
            until("a later one says so", || row.is_visible() && has_text(row.upcast_ref(), "Waiting"));
            assert_eq!(seen().len(), 1);
            let (now, n) = list(&ctx).expect("Downloading now");
            assert!(n == 1 && has_text(now.upcast_ref(), "Bibles: 1 of 3"));
            go.store(true, Relaxed);
            until("the end", || seen().is_empty() && has_text(bar.upcast_ref(), "Bibles: 2 of 3"));
            assert_eq!(*got.lock().unwrap(), ["ASV"]);
            assert!(has_text(bar.upcast_ref(), "1 didn’t download") && get.is_visible());
            assert!(ended() && !ended(), "the list is told, once");
            // what failed is kept, with why and a way to try again
            assert_eq!(failed().iter().map(|f| f.item.name.as_str()).collect::<Vec<_>>(), ["Broken"]);
            assert!(has_text(list(&ctx).unwrap().0.upcast_ref(), "Bibles · The site turned the download down. Try again later."));
            find_named(bar.upcast_ref(), "bar-again").and_downcast::<gtk::Button>().unwrap().emit_clicked();
            assert!(failed().is_empty(), "on its way again");
            until("again", || !failed().is_empty() && seen().is_empty());
            find_named(bar.upcast_ref(), "bar-stop").and_downcast::<gtk::Button>().unwrap().emit_clicked();
            until("closed", || !bar.is_visible());
            all().failed.clear();
        });
    }

    #[test]
    fn a_download_can_be_stopped_and_two_lists_take_turns() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let go = Arc::new(AtomicBool::new(false));
            begin(&ctx, "First", "folder-download-symbolic", "all downloaded", vec![item("a", None, held(&go)), item("b", None, held(&go))]);
            begin(&ctx, "Second", "folder-download-symbolic", "all downloaded", vec![item("c", None, || Ok(()))]);
            begin(&ctx, "First", "folder-download-symbolic", "all downloaded", vec![item("a", None, held(&go))]);
            assert_eq!(seen().len(), 2, "the same list twice is one");
            until("the first begins", || seen().first().is_some_and(|s| s.name == "First: 1 of 2"));
            assert!(seen()[1].waiting);
            // one by itself goes on beside them
            let g = go.clone();
            let alone = gio::spawn_blocking(move || run("test:moses", "Moses", "accessories-dictionary-symbolic", None, held(&g)));
            until("the one", || matches!(stands("test:moses"), Some(Stands::Coming(_))));
            stop(seen()[0].id);
            until("the first stops and the second goes", || seen().len() == 1);
            assert!(failed().is_empty(), "stopped isn't failed");
            stop_all();
            until("all stopped", || seen().is_empty());
            let e = glib::MainContext::default().block_on(alone).unwrap().unwrap_err();
            assert!(is_stopped(&e), "{e}");
        });
    }

    #[test]
    fn many_failures_in_a_row_end_it_and_say_why() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let n = Arc::new(AtomicU64::new(0));
            let items = (0..9).map(|i| { let n = n.clone(); item(&i.to_string(), None, move || { n.fetch_add(1, Relaxed); Err("dns".into()) }) }).collect();
            begin(&ctx, "Books", "folder-download-symbolic", "all downloaded", items);
            until("the end", || all().end.is_some());
            assert_eq!(n.load(Relaxed), 3);
            assert!(all().end.as_ref().unwrap().why.contains("not connected"));
            all().failed.clear();
        });
    }

    #[test]
    fn trying_again_offline_keeps_what_failed() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            begin(&ctx, "Books", "folder-download-symbolic", "all downloaded", vec![item("lost", None, || Err("dns".into()))]);
            until("the end", || all().end.is_some());
            assert_eq!(all().failed.len(), 1);
            ctx.config.borrow_mut().offline = true;
            try_again(&ctx, None);
            assert_eq!(all().failed.len(), 1, "still there to try");
            assert!(all().jobs.is_empty(), "and nothing was fetched");
            ctx.config.borrow_mut().offline = false;
            all().failed.clear();
        });
    }
}
