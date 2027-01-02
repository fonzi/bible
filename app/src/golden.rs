//! Golden pictures: each page, and what opens on it, as it's meant to look.
//! The owner: "take golden screenshots in a golden state, and no deviation".
//!
//! tests/golden/states.json lists them: a name, a state (`state.rs`) and what's
//! done in it, step by step. Each is drawn by day and by night and has to be
//! tests/golden/<name>-light.webp and -dark.webp, dot for dot.
//! `scripts/golden.sh` runs them (unpacked to GOLDEN_IN as .png), and shows what
//! differs; with `--accept` it keeps the new ones.

use crate::testutil::{button, descendants, gtk_test, label_texts, pump};
use adw::prelude::*;
use gtk::cairo;
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(serde::Deserialize)]
struct Picture {
    name: String,
    #[serde(default)]
    state: crate::state::State,
    /// "press Installed", "menu More", "right 16", "until text"… (`act`)
    #[serde(default)]
    then: Vec<String>,
    /// what's in the notes folder: the file, and what it says
    #[serde(default)]
    notes: std::collections::BTreeMap<String, String>,
    /// the same in the app's own data folder; "picture" is a drawn one
    #[serde(default)]
    data: std::collections::BTreeMap<String, String>,
    /// a made-up Xiphos in the home folder, to bring notes over from
    #[serde(default)]
    xiphos: bool,
    /// it says something of the computer it's on: kept, for docs/screens.txt,
    /// and not compared
    #[serde(default)]
    loose: bool,
    #[serde(default)]
    size: Option<(i32, i32)>,
}

fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../tests/golden")
}

/// All of them, each with what every one has unless it says otherwise.
fn all() -> Vec<Picture> {
    let text = std::fs::read_to_string(folder().join("states.json")).unwrap();
    let base: serde_json::Value = serde_json::from_str(&text).unwrap();
    let (common, list) = (&base["every"], base["pictures"].as_array().unwrap());
    list.iter()
        .map(|p| {
            let mut p = p.clone();
            if p["state"].is_null() {
                p["state"] = serde_json::json!({});
            }
            for k in ["day", "passage"] {
                if p["state"][k].is_null() && !common[k].is_null() {
                    p["state"][k] = common[k].clone();
                }
            }
            for (k, v) in common["settings"].as_object().unwrap() {
                if p["state"]["settings"][k].is_null() {
                    p["state"]["settings"][k] = v.clone();
                }
            }
            serde_json::from_value(p.clone()).unwrap_or_else(|e| panic!("{e}: {p}"))
        })
        .collect()
}

fn wait(ms: u64) {
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(ms) {
        pump();
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// What the window shows, with the menus open over it.
fn draw(win: &adw::ApplicationWindow) -> cairo::ImageSurface {
    let (w, h) = (win.width(), win.height());
    let shot = cairo::ImageSurface::create(cairo::Format::ARgb32, w, h).unwrap();
    let cr = cairo::Context::new(&shot).unwrap();
    let paint = |what: &gtk::Widget, w: i32, h: i32| {
        let s = gtk::Snapshot::new();
        gtk::WidgetPaintable::new(Some(what)).snapshot(&s, w as f64, h as f64);
        if let Some(n) = s.to_node() {
            n.draw(&cr);
        }
    };
    paint(win.upcast_ref(), w, h);
    // another window over it: the shortcuts, or a chapter shown full screen
    for o in gtk::Window::list_toplevels().into_iter().filter_map(|o| o.downcast::<gtk::Window>().ok()).filter(|o| o.is_mapped() && o != win.upcast_ref::<gtk::Window>()) {
        let (ow, oh) = (o.width(), o.height());
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.35);
        cr.paint().unwrap();
        let k = (w as f64 / ow as f64).min(h as f64 / oh as f64).min(1.0);
        cr.save().unwrap();
        cr.translate((w as f64 - ow as f64 * k) / 2.0, (h as f64 - oh as f64 * k) / 2.0);
        cr.scale(k, k);
        let (ww, hh) = (ow, oh);
        let s = gtk::Snapshot::new();
        gtk::WidgetPaintable::new(Some(&o)).snapshot(&s, ww as f64, hh as f64);
        if let Some(n) = s.to_node() {
            n.draw(&cr);
        }
        cr.restore().unwrap();
    }
    for p in descendants(win.upcast_ref()).into_iter().filter_map(|w| w.downcast::<gtk::Popover>().ok()).filter(|p| p.is_mapped()) {
        let Some(s) = p.surface().and_then(|s| s.downcast::<gtk::gdk::Popup>().ok()) else { continue };
        cr.save().unwrap();
        cr.translate(s.position_x() as f64, s.position_y() as f64);
        paint(p.upcast_ref(), p.width(), p.height());
        cr.restore().unwrap();
    }
    drop(cr);
    shot
}

fn bytes(s: &mut cairo::ImageSurface) -> Vec<u8> {
    s.flush();
    s.data().unwrap().to_vec()
}

/// Dots that may differ: another processor rounds the edge of a curve its own
/// way now and then (one dot of a million, on GitHub's).
const ROUNDING: usize = 3;

/// The picture once it stands still: what's worked out behind the page is in.
fn settled(win: &adw::ApplicationWindow) -> cairo::ImageSurface {
    let (mut was, mut same, t) = (vec![], 0, Instant::now());
    loop {
        wait(150);
        // (they come and go by the clock)
        for bar in descendants(win.upcast_ref()).iter().filter(|w| w.is::<gtk::Scrollbar>() && w.has_css_class("overlay-indicator")) {
            bar.set_opacity(0.0);
        }
        let mut s = draw(win);
        let now = bytes(&mut s);
        // (a page that says it's at work isn't done, however still it stands)
        let at_work = descendants(win.upcast_ref()).iter().any(|w| w.is_mapped() && (w.has_css_class("busy-card") || w.is::<gtk::Spinner>()));
        same = if now == was && !at_work { same + 1 } else { 0 };
        if same >= 3 {
            return s;
        }
        assert!(t.elapsed().as_secs() < 30, "it never stands still");
        was = now;
    }
}

/// Presses a pointer's button on a widget, wherever that's listened for.
fn point(w: &gtk::Widget, which: u32, at: (f64, f64)) {
    let mut on = Some(w.clone());
    while let Some(o) = on {
        let list = o.observe_controllers();
        for g in (0..list.n_items()).filter_map(|i| list.item(i).and_downcast::<gtk::GestureClick>()) {
            if g.button() == which {
                let p = w.compute_point(&o, &gtk::graphene::Point::new(at.0 as f32, at.1 as f32)).unwrap();
                let (x, y) = (p.x() as f64, p.y() as f64);
                g.emit_by_name::<()>("pressed", &[&1i32, &x, &y]);
                g.emit_by_name::<()>("released", &[&1i32, &x, &y]);
                return;
            }
        }
        on = o.parent();
    }
    panic!("nothing listens for that on “{}”", w.widget_name());
}

fn act(ctx: &std::rc::Rc<crate::ctx::Ctx>, win: &adw::ApplicationWindow, step: &str) {
    let root: gtk::Widget = win.clone().upcast();
    let (what, on) = step.split_once(' ').unwrap_or((step, ""));
    let seen = || descendants(&root).into_iter().filter(|w| w.is_mapped());
    // by its name in the code, or by its tooltip ("More: copy it…" is "More")
    let called = |w: &gtk::Widget| w.widget_name() == on || w.tooltip_text().is_some_and(|t| t.split([':', '(']).next().map(str::trim) == Some(on));
    let missing = || -> ! { panic!("“{step}”: not there. On the page: {:?}", label_texts(&root)) };
    match what {
        "go" => ctx.go(on),
        "view" => ctx.show_xref_view(on.parse().ok()),
        "draw" => crate::connections::open(ctx, on),
        "read" => {
            ctx.open_ref(&bible_core::refs::parse(on).unwrap_or_else(|| missing()));
        }
        "welcome" => crate::welcome::show_welcome(ctx),
        // the first open after an upgrade: a window before the app's own
        "upgrade" => {
            crate::upgrade::show(&win.application().and_downcast().unwrap(), on);
            wait(400);
        }
        "word" => ctx.open_word_study(on),
        "do" => {
            win.application().unwrap().activate_action(on, None);
            wait(500);
        }
        // a window of its own, as large as the screen it would fill
        "wait" => wait(on.parse().unwrap()),
        "full" => {
            for o in gtk::Window::list_toplevels().into_iter().filter_map(|o| o.downcast::<gtk::Window>().ok()).filter(|o| o.is_mapped() && o != win.upcast_ref::<gtk::Window>()) {
                // (nothing here makes a window fill the screen: shown again, at its size)
                o.set_visible(false);
                o.unfullscreen();
                o.set_default_size(win.width(), win.height());
                o.present();
            }
            wait(600);
        }
        "report" => {
            crate::report::open(ctx);
        }
        "article" => crate::article::open(ctx, on),
        "journey" => {
            let (book, chapter) = on.split_once(' ').unwrap_or_else(|| missing());
            ctx.open_journey(book, chapter.parse().unwrap());
        }
        "volume" => ctx.open_volume(on),
        "peek" => {
            let at = "16";
            let row = seen().find(|w| w.widget_name() == at && w.height() > 30).unwrap_or_else(|| missing());
            crate::peek::at(ctx, &row, &bible_core::refs::parse(on).unwrap());
        }
        "shut" => seen().filter_map(|w| w.downcast::<gtk::Popover>().ok()).collect::<Vec<_>>().into_iter().for_each(|p| p.popdown()),
        // what's coming, and what wouldn't: "going" waits for ever
        "get" => {
            let item = |name: &str, why: Option<&'static str>| crate::jobs::Item { key: format!("golden:{name}"), name: name.into(), bytes: Some(4_000_000), ask: None, wait: 0, get: std::sync::Arc::new(move || why.map_or_else(|| loop { std::thread::sleep(std::time::Duration::from_secs(1)) }, |w| Err(w.to_string()))) };
            let items = if on == "fails" { vec![item("Matthew Henry", Some("status code 500"))] } else { vec![item("Matthew Henry", None), item("World English Bible", None)] };
            ctx.config.borrow_mut().offline = false;
            crate::jobs::begin(ctx, "Commentaries", "folder-download-symbolic", "all downloaded", items);
            wait(900);
        }
        // the article's own, larger
        "picture" => {
            let b = seen().filter_map(|w| w.downcast::<gtk::Button>().ok()).find(|b| descendants(b.upcast_ref()).iter().any(|w| w.is::<gtk::Picture>()));
            b.unwrap_or_else(|| missing()).emit_clicked();
        }
        "person" => ctx.open_character(on.parse().unwrap()),
        "press" => {
            if let Some(t) = seen().filter(called).find_map(|w| w.downcast::<gtk::ToggleButton>().ok()) {
                t.set_active(!t.is_active());
                wait(250);
                return;
            }
            if let Some(c) = seen().filter(called).find_map(|w| w.downcast::<gtk::CheckButton>().ok()) {
                c.set_active(true);
                wait(250);
                return;
            }
            let by_name = seen().filter(called).find_map(|w| w.downcast::<gtk::Button>().ok());
            if let Some(b) = by_name.or_else(|| button(&root, on).filter(|b| b.is_mapped())) {
                b.emit_clicked();
            } else if let Some(e) = seen().filter_map(|w| w.downcast::<adw::ExpanderRow>().ok()).find(|e| e.title() == on) {
                e.set_expanded(true);
            } else {
                let row = seen().filter_map(|w| w.downcast::<gtk::ListBoxRow>().ok()).find(|r| called(r.upcast_ref()) || label_texts(r.upcast_ref()).iter().any(|t| t == on));
                let Some(row) = row else { missing() };
                if let Some(l) = row.parent().and_downcast::<gtk::ListBox>().filter(|l| l.selection_mode() != gtk::SelectionMode::None) {
                    l.select_row(Some(&row));
                }
                match row.parent().and_downcast::<gtk::ListBox>() {
                    Some(l) if !row.is::<adw::ActionRow>() => l.emit_by_name::<()>("row-activated", &[&row]),
                    _ => {
                        row.emit_activate();
                    }
                }
            }
        }
        "menu" => seen().filter(called).find_map(|w| w.downcast::<gtk::MenuButton>().ok()).unwrap_or_else(|| missing()).popup(),
        "right" | "click" => {
            let row = seen().find(|w| called(w)).unwrap_or_else(|| missing());
            // (a verse's words, not its number)
            let w = descendants(&row).into_iter().find(|w| w.is::<gtk::Label>() && w.has_css_class("scripture")).unwrap_or(row);
            let at = (w.width() as f64 * 0.3, w.height() as f64 * 0.3);
            point(&w, if what == "right" { 3 } else { 1 }, at);
        }
        "type" => {
            let e = seen().find_map(|w| w.downcast::<gtk::SearchEntry>().ok()).unwrap_or_else(|| missing());
            e.set_text(on);
            e.emit_by_name::<()>("search-changed", &[]);
            e.emit_activate();
        }
        "tab" => {
            let s = seen().filter_map(|w| w.downcast::<gtk::Stack>().ok()).find(|s| s.child_by_name(on).is_some());
            if let Some(s) = s {
                s.set_visible_child_name(on);
            } else {
                let v = seen().filter_map(|w| w.downcast::<adw::ViewStack>().ok()).find(|s| s.child_by_name(on).is_some());
                v.unwrap_or_else(|| missing()).set_visible_child_name(on);
            }
        }
        "prefs" => {
            let page = ["general", "look", "reading", "notes", "today", "downloads", "help"].into_iter().find(|p| *p == on);
            ctx.prefs_page.set(Some(page.unwrap_or_else(|| missing())));
            ctx.go("prefs");
        }
        "until" => {
            let t = Instant::now();
            // (on the page: a hidden one's words came before its drawing did)
            let here = || seen().filter_map(|w| w.downcast::<gtk::Label>().ok()).any(|l| l.text().contains(on)) || seen().filter(|w| !w.is::<gtk::Label>()).any(|w| w.downcast_ref::<gtk::Button>().and_then(|b| b.label()).is_some_and(|l| l.contains(on)));
            while !here() {
                assert!(t.elapsed().as_secs() < 40, "“{on}” never came: {:?}", label_texts(&root));
                wait(100);
            }
        }
        _ => panic!("“{step}”: no such step"),
    }
    wait(250);
}

/// How many dots differ, and a picture of where: in red, over a faint one.
fn differs(old: &mut cairo::ImageSurface, new: &mut cairo::ImageSurface) -> (usize, cairo::ImageSurface) {
    let (w, h) = (new.width(), new.height());
    let mut out = cairo::ImageSurface::create(cairo::Format::ARgb32, w, h).unwrap();
    if (old.width(), old.height()) != (w, h) {
        return ((w * h) as usize, out);
    }
    let (a, b) = (bytes(old), bytes(new));
    let mut n = 0;
    let mut o = out.data().unwrap();
    for (i, (x, y)) in a.chunks(4).zip(b.chunks(4)).enumerate() {
        let bad = x.iter().zip(y).any(|(x, y)| x.abs_diff(*y) > 2);
        n += usize::from(bad);
        let faint = (190 + (y[0] as u32 + y[1] as u32 + y[2] as u32) / 12) as u8;
        o[i * 4..i * 4 + 4].copy_from_slice(&if bad { [0, 0, 230, 255] } else { [faint, faint, faint, 255] });
    }
    drop(o);
    (n, out)
}

/// Hills under a sky: a picture of no one's, for an article that has one.
fn landscape() -> cairo::ImageSurface {
    let s = cairo::ImageSurface::create(cairo::Format::ARgb32, 900, 560).unwrap();
    let cr = cairo::Context::new(&s).unwrap();
    for (y, c) in [(0.0, (0.80, 0.88, 0.95)), (300.0, (0.72, 0.76, 0.60)), (400.0, (0.58, 0.63, 0.42)), (480.0, (0.44, 0.49, 0.30))] {
        cr.set_source_rgb(c.0, c.1, c.2);
        cr.move_to(0.0, y);
        if y > 0.0 {
            cr.curve_to(250.0, y - 90.0, 500.0, y + 60.0, 900.0, y - 40.0);
        } else {
            cr.line_to(900.0, 0.0);
        }
        cr.line_to(900.0, 560.0);
        cr.line_to(0.0, 560.0);
        let _ = cr.fill();
    }
    drop(cr);
    s
}

fn read(p: &std::path::Path) -> Option<cairo::ImageSurface> {
    cairo::ImageSurface::create_from_png(&mut std::fs::File::open(p).ok()?).ok()
}

fn write(s: &cairo::ImageSurface, p: &std::path::Path) {
    s.write_to_png(&mut std::fs::File::create(p).unwrap()).unwrap();
}

#[test]
fn every_golden_picture_has_a_name_of_its_own_and_a_state_that_reads() {
    crate::testutil::isolate();
    let mut names = std::collections::HashSet::new();
    for p in all() {
        p.state.config().unwrap_or_else(|e| panic!("{}: {e}", p.name));
        assert!(p.state.day().is_some(), "{}: a day", p.name);
        assert!(names.insert(p.name.clone()), "twice: {}", p.name);
    }
}

/// One of them, GOLDEN=<name>; as it should be in GOLDEN_IN, as it is in GOLDEN_OUT.
#[test]
#[ignore = "run by scripts/golden.sh"]
fn golden() {
    gtk_test(|| {
        let want = std::env::var("GOLDEN").expect("GOLDEN=<name>");
        let dir = |v: &str| PathBuf::from(std::env::var(v).unwrap_or_else(|_| panic!("{v}=<folder>")));
        let (kept, out) = (dir("GOLDEN_IN"), dir("GOLDEN_OUT"));
        let p = all().into_iter().find(|p| p.name == want).unwrap_or_else(|| panic!("no picture “{want}”"));
        let s = gtk::Settings::default().unwrap();
        s.set_gtk_enable_animations(false);
        s.set_gtk_cursor_blink(false);
        s.set_gtk_font_name(Some("Adwaita Sans 11"));
        s.set_gtk_xft_antialias(1);
        s.set_gtk_xft_hinting(0);
        s.set_gtk_decoration_layout(Some(":minimize,maximize,close"));
        gtk::IconTheme::for_display(&gtk::gdk::Display::default().unwrap()).add_search_path(concat!(env!("CARGO_MANIFEST_DIR"), "/../data/icons"));
        let mut c = p.state.config().unwrap();
        crate::i18n::init(&crate::i18n::pick(&c.language));
        crate::testutil::ctx_with_books();
        // (a folder whose name is always the same: it's shown in Preferences)
        c.notes_dir = PathBuf::from("/tmp/bible-golden").join(&p.name).join("Bible Notes");
        let _ = std::fs::remove_dir_all(&c.notes_dir);
        std::fs::create_dir_all(&c.notes_dir).unwrap();
        for (file, text) in &p.notes {
            std::fs::create_dir_all(c.notes_dir.join(file).parent().unwrap()).unwrap();
            std::fs::write(c.notes_dir.join(file), text).unwrap();
        }
        for (file, text) in &p.data {
            let to = crate::folder::downloads().join(file);
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            if text == "picture" {
                write(&landscape(), &to);
            } else {
                std::fs::write(to, text).unwrap();
            }
        }
        if p.xiphos {
            bible_import::sample::xiphos(&crate::folder::home());
        }
        c.save();
        crate::clock::pretend(p.state.day());
        // (nothing depends on what the internet says today)
        bible_sword::install::set_offline(true);
        crate::stories::put_samples();
        let app = crate::testutil::app("org.test.golden");
        let ctx = crate::window::build(&app, false);
        let win = ctx.window.get().unwrap().clone();
        let size = p.size.unwrap_or((1280, 800));
        win.set_default_size(size.0, size.1);
        let style = adw::StyleManager::default();
        style.set_color_scheme(adw::ColorScheme::ForceLight);
        win.present();
        wait(400);
        p.state.show(&ctx);
        wait(300);
        for step in &p.then {
            act(&ctx, &win, step);
        }
        let mut bad = vec![];
        for (scheme, end) in [(adw::ColorScheme::ForceLight, "light"), (adw::ColorScheme::ForceDark, "dark")] {
            style.set_color_scheme(scheme);
            wait(200);
            let mut new = settled(&win);
            let file = format!("{want}-{end}.png");
            write(&new, &out.join(&file));
            match read(&kept.join(&file)) {
                None => bad.push(format!("{end}: no golden picture yet")),
                Some(mut old) => {
                    let (mut n, mut diff) = differs(&mut old, &mut new);
                    // a slow computer stands still halfway too: it's looked at
                    // again before it's called different
                    for _ in 0..3 {
                        if n <= ROUNDING {
                            break;
                        }
                        wait(2000);
                        new = settled(&win);
                        write(&new, &out.join(&file));
                        (n, diff) = differs(&mut old, &mut new);
                    }
                    if n > ROUNDING {
                        write(&diff, &out.join(format!("{want}-{end}.differs.png")));
                        bad.push(format!("{end}: {n} dots differ"));
                    }
                }
            }
        }
        if p.loose && bad.iter().all(|b| b.ends_with("differ")) {
            return;
        }
        assert!(bad.is_empty(), "{}", bad.join("; "));
    });
}

/// docs/screens.txt is the tree of every screen, drawn for the owner: a page
/// that's added here and not there would be missing from it.
#[test]
fn every_picture_is_in_the_tree_of_screens() {
    let tree = std::fs::read_to_string("../docs/screens.txt").unwrap();
    let in_tree: Vec<&str> = tree.lines().filter(|l| l.contains(" | ") && !l.starts_with('#')).filter_map(|l| l.rsplit(" | ").next()).map(str::trim).collect();
    let same: Vec<&str> = tree.lines().filter_map(|l| l.strip_prefix("same:")).flat_map(str::split_whitespace).collect();
    let all: serde_json::Value = serde_json::from_str(&std::fs::read_to_string("../tests/golden/states.json").unwrap()).unwrap();
    let names: Vec<&str> = all["pictures"].as_array().unwrap().iter().filter_map(|p| p["name"].as_str()).collect();
    let missing: Vec<&&str> = names.iter().filter(|n| !in_tree.contains(n) && !same.iter().any(|s| s == *n || s.strip_suffix('*').is_some_and(|s| n.starts_with(s)))).collect();
    assert!(missing.is_empty(), "not in docs/screens.txt: {missing:?}");
    let gone: Vec<&&str> = in_tree.iter().skip(1).filter(|n| **n != "-" && !names.contains(n)).collect();
    assert!(gone.is_empty(), "in docs/screens.txt with no picture: {gone:?}");
}
