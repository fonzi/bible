//! Helpers for the app's tests.
//!
//! `isolate()` points HOME and the XDG folders at a fresh temporary folder,
//! once per test run, so a test that saves settings or notes never touches
//! the real ones. Every test that makes a `Ctx` calls it first (`ctx()` and
//! `gtk_test` do it for you).

use crate::ctx::Ctx;
use adw::prelude::*;
use std::rc::Rc;
use std::sync::Once;

static ISOLATE: Once = Once::new();

pub fn isolate() {
    ISOLATE.call_once(|| {
        let home = std::env::temp_dir().join(format!("bible-app-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        // a run can't clean up after itself (tests have no "at exit"), so
        // each run clears the folders of runs that have ended
        sweep_stale(&std::env::temp_dir(), std::process::id());
        for sub in [".config", ".local/share", ".cache", "Documents"] {
            std::fs::create_dir_all(home.join(sub)).unwrap();
        }
        // set before any test reads them: every test that reads them calls this first
        std::env::set_var("HOME", &home);
        std::env::set_var("XDG_CONFIG_HOME", home.join(".config"));
        std::env::set_var("XDG_DATA_HOME", home.join(".local/share"));
        std::env::set_var("XDG_CACHE_HOME", home.join(".cache"));
        std::env::set_var("XDG_STATE_HOME", home.join(".local/state"));
        std::env::set_var("XDG_DOCUMENTS_DIR", home.join("Documents"));
        crate::folder::begin();
    });
}

/// Remove the test folders (`bible-app-test-<pid>`) of earlier runs: those
/// whose process has ended (on Linux, no /proc/<pid>), or, where that can't
/// be told, older than a day. Never this run's own folder.
fn sweep_stale(tmp: &std::path::Path, me: u32) {
    let Ok(entries) = std::fs::read_dir(tmp) else { return };
    let proc_known = std::path::Path::new("/proc/self").exists();
    for e in entries.flatten() {
        let name = e.file_name();
        let Some(pid) = name.to_str().and_then(|n| n.strip_prefix("bible-app-test-")).and_then(|p| p.parse::<u32>().ok()) else { continue };
        if pid == me {
            continue;
        }
        let ended = if proc_known {
            !std::path::Path::new(&format!("/proc/{pid}")).exists()
        } else {
            e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age.as_secs() > 24 * 3600)
        };
        if ended {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// Write a small RawLD module (key, text pairs) into the test's ~/.sword.
fn write_rawld(name: &str, conf_extra: &str, entries: &[(&str, &str)]) {
    let home = std::path::PathBuf::from(std::env::var_os("HOME").unwrap());
    let lower = name.to_lowercase();
    let dir = home.join(".sword/modules/lexdict/rawld").join(&lower);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::create_dir_all(home.join(".sword/mods.d")).unwrap();
    let (mut idx, mut dat) = (Vec::new(), Vec::new());
    for (k, v) in entries {
        let e = format!("{k}\n{v}");
        idx.extend_from_slice(&(dat.len() as u32).to_le_bytes());
        idx.extend_from_slice(&(e.len() as u16).to_le_bytes());
        dat.extend_from_slice(e.as_bytes());
    }
    std::fs::write(dir.join(format!("{lower}.idx")), idx).unwrap();
    std::fs::write(dir.join(format!("{lower}.dat")), dat).unwrap();
    std::fs::write(
        home.join(format!(".sword/mods.d/{lower}.conf")),
        format!("[{name}]\nDataPath=./modules/lexdict/rawld/{lower}/{lower}\nModDrv=RawLD\nLang=en\nEncoding=UTF-8\n{conf_extra}"),
    )
    .unwrap();
}

static BOOKS: Once = Once::new();

/// A Ctx whose library also has a small dictionary and a small daily
/// devotional, so the Reading room has something to open.
pub fn ctx_with_books() -> Rc<Ctx> {
    isolate();
    BOOKS.call_once(|| {
        write_rawld(
            "TestDict",
            "Description=Test Dictionary\nSourceType=Plaintext\n",
            &[("AARON", "The brother of Moses."), ("ABBA", "Father."), ("ZION", "A hill in Jerusalem.")],
        );
        write_rawld(
            "TestDaily",
            "Description=Test Devotional\nCategory=Daily Devotional\nSourceType=Plaintext\n",
            &[("01.01", "The first day of the year."), ("12.25", "Christmas Day.")],
        );
        write_rawld(
            "TestNave",
            "Description=Test Topical Bible\nSourceType=Plaintext\n",
            &[("ANGELS", "Heb 1:14; Ps 91:11"), ("TRINITY", "Gen 1:26; Matt 28:19; 2 Cor 13:14")],
        );
    });
    ctx()
}

/// A fresh Ctx with settings kept in the test's own folder.
pub fn ctx() -> Rc<Ctx> {
    isolate();
    let c = Ctx::new();
    // most tests look at the panel; how it starts has one of its own
    c.config.borrow_mut().side_panel = true;
    // (nor on what the test before this one left it on: GitHub runs them all
    // in one go, and one failed there for that)
    c.config.borrow_mut().side_panel_on.clear();
    c
}

/// Whether there is a display to build widgets on (CI runs tests under xvfb-run).
pub fn has_display() -> bool {
    std::env::var_os("DISPLAY").is_some() || std::env::var_os("WAYLAND_DISPLAY").is_some()
}

/// An application as the real one is when it opens its window: started, and on
/// its own.
pub fn app(id: &str) -> adw::Application {
    use gtk::prelude::*;
    // (a name each: run in one go, as GitHub does, two tests with one name
    // got in each other's way)
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let id = format!("{id}.n{}", N.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    let app = adw::Application::builder().application_id(&id).flags(gtk::gio::ApplicationFlags::NON_UNIQUE).build();
    app.register(None::<&gtk::gio::Cancellable>).expect("the test's application starts");
    app
}

/// Run `f` on GTK's one test thread, with libadwaita ready. Skipped, with a
/// note, when there is no display.
pub fn gtk_test<F: FnOnce() + Send + std::panic::UnwindSafe + 'static>(f: F) {
    if !has_display() {
        eprintln!("skipped: no display (run under xvfb-run)");
        return;
    }
    isolate();
    gtk::test_synced(move || {
        let _ = adw::init();
        f()
    });
}

/// Let GTK handle what's waiting (idle callbacks, redraws).
pub fn pump() {
    let ctx = gtk::glib::MainContext::default();
    for _ in 0..50 {
        if !ctx.iteration(false) {
            break;
        }
    }
}

/// The names of a stack's pages, in order.
pub fn stack_names(stack: &gtk::Stack) -> Vec<String> {
    let mut out = vec![];
    let mut c = stack.first_child();
    while let Some(w) = c {
        if let Some(n) = stack.page(&w).name() {
            out.push(n.to_string());
        }
        c = w.next_sibling();
    }
    out
}

/// Every widget under `root` (root included), depth first.
pub fn descendants(root: &gtk::Widget) -> Vec<gtk::Widget> {
    let mut out = vec![root.clone()];
    let mut c = root.first_child();
    while let Some(w) = c {
        out.extend(descendants(&w));
        c = w.next_sibling();
    }
    out
}

/// The texts of every label under `root`.
pub fn label_texts(root: &gtk::Widget) -> Vec<String> {
    descendants(root)
        .into_iter()
        .filter_map(|w| w.downcast::<gtk::Label>().ok())
        .map(|l| l.text().to_string())
        .collect()
}

/// Whether some label under `root` contains `text`.
pub fn has_text(root: &gtk::Widget, text: &str) -> bool {
    label_texts(root).iter().any(|t| t.contains(text))
}

/// The first button under `root` whose label (or a label inside it) or
/// tooltip contains `text`.
pub fn button(root: &gtk::Widget, text: &str) -> Option<gtk::Button> {
    descendants(root).into_iter().filter_map(|w| w.downcast::<gtk::Button>().ok()).find(|b| {
        b.label().is_some_and(|l| l.contains(text))
            || b.tooltip_text().is_some_and(|t| t.contains(text))
            || label_texts(b.upcast_ref()).iter().any(|t| t.contains(text))
    })
}

/// The first widget under `root` with this widget name.
pub fn find_named(root: &gtk::Widget, name: &str) -> Option<gtk::Widget> {
    descendants(root).into_iter().find(|w| w.widget_name() == name)
}

/// Every button under `root`.
pub fn buttons(root: &gtk::Widget) -> Vec<gtk::Button> {
    descendants(root).into_iter().filter_map(|w| w.downcast::<gtk::Button>().ok()).collect()
}

/// How a colour (sRGB, 0–1) looks with each kind of colour blindness, and
/// with normal sight, as CIE L*a*b* (Machado, Oliveira and Fernandes 2009,
/// full severity).
pub fn seen_as(c: (f64, f64, f64)) -> [(f64, f64, f64); 4] {
    const M: [[[f64; 3]; 3]; 4] = [
        [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        [[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]],
        [[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.011820, 0.042940, 0.968881]],
        [[1.255528, -0.076749, -0.178779], [-0.078411, 0.930809, 0.147602], [0.004733, 0.691367, 0.303900]],
    ];
    let lin = |v: f64| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    let l = [lin(c.0), lin(c.1), lin(c.2)];
    M.map(|m| {
        let s: Vec<f64> = (0..3).map(|i| (m[i][0] * l[0] + m[i][1] * l[1] + m[i][2] * l[2]).clamp(0.0, 1.0)).collect();
        let x = 0.4124 * s[0] + 0.3576 * s[1] + 0.1805 * s[2];
        let y = 0.2126 * s[0] + 0.7152 * s[1] + 0.0722 * s[2];
        let z = 0.0193 * s[0] + 0.1192 * s[1] + 0.9505 * s[2];
        let f = |t: f64| if t > 0.008856 { t.cbrt() } else { 7.787 * t + 16.0 / 116.0 };
        let (fx, fy, fz) = (f(x / 0.9505), f(y), f(z / 1.089));
        (116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz))
    })
}

/// The closest two of `colours` come, as anyone sees them (ΔE, CIE 1976).
pub fn least_apart(colours: &[(f64, f64, f64)]) -> f64 {
    let seen: Vec<_> = colours.iter().map(|c| seen_as(*c)).collect();
    let mut least = f64::MAX;
    for i in 0..seen.len() {
        for j in i + 1..seen.len() {
            for (a, b) in seen[i].iter().zip(seen[j].iter()) {
                least = least.min(((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2) + (a.2 - b.2).powi(2)).sqrt());
            }
        }
    }
    least
}

/// An "#rrggbb" colour as sRGB, 0–1.
pub fn rgb_of(hex: &str) -> (f64, f64, f64) {
    let v = u32::from_str_radix(hex.trim_start_matches('#'), 16).expect("a colour");
    (((v >> 16) & 0xff) as f64 / 255.0, ((v >> 8) & 0xff) as f64 / 255.0, (v & 0xff) as f64 / 255.0)
}

/// Buttons that show only a picture and don't say what they do when pointed at.
pub fn wordless(root: &gtk::Widget) -> Vec<String> {
    descendants(root)
        .into_iter()
        .filter(|w| w.is_mapped() && (w.is::<gtk::Button>() || w.is::<gtk::MenuButton>()))
        .filter(|w| !label_texts(w).iter().any(|t| t.chars().any(char::is_alphanumeric)))
        .filter(|w| {
            // it, or what it's a part of (a menu button's own inside, the
            // window's own three, a message's cross, libadwaita's way back, a row that opens)
            let mut p = Some(w.clone());
            while let Some(x) = p.filter(|x| x != root) {
                if x.tooltip_text().is_some_and(|t| !t.trim().is_empty()) || x.is::<gtk::WindowControls>() || x.is::<gtk::DropDown>() || x.is::<gtk::SpinButton>() || x.is::<gtk::ListBoxRow>() || x.css_name() == "toast" || x.has_css_class("back") {
                    return false;
                }
                p = x.parent();
            }
            true
        })
        .map(|w| format!("nothing says what it does: {}.{} “{}”", w.css_name(), w.css_classes().join("."), w.widget_name()))
        .collect()
}

/// Verses named in the writing under `root` that nothing opens: not a link,
/// nor in a button or a row that does. The owner's wife pressed them in one
/// place after another.
pub fn dead_verses(root: &gtk::Widget) -> Vec<String> {
    let opens = |w: &gtk::Widget| {
        let mut p = Some(w.clone());
        while let Some(x) = p.filter(|x| x != root) {
            if x.is::<gtk::Button>() || x.is::<gtk::MenuButton>() || x.is::<gtk::DropDown>() || x.is::<gtk::Editable>() || x.is::<gtk::HeaderBar>() || x.is::<adw::HeaderBar>() || x.downcast_ref::<gtk::ListBoxRow>().is_some_and(|r| r.is_activatable()) {
                return true;
            }
            p = x.parent();
        }
        false
    };
    descendants(root)
        .into_iter()
        .filter(|w| w.is_mapped())
        .filter_map(|w| w.downcast::<gtk::Label>().ok())
        .filter(|l| !opens(l.upcast_ref()))
        .filter_map(|l| {
            let text = l.text().to_string();
            // (how to write one, in quotation marks, on the Search page)
            if text.contains("“John 3:16”") {
                return None;
            }
            let named = bible_core::refs::find_refs(&text).into_iter().filter(|f| f.r.verse > 0).collect::<Vec<_>>();
            // (a heading that's nothing but the verse says where you are)
            let whole = named.len() == 1 && named[0].end - named[0].start == text.trim().len();
            let linked = l.label().matches("<a href=\"bible://").count();
            (!whole && linked < named.len()).then(|| format!("{} of {} open: {} “{}”", linked, named.len(), l.widget_name(), text.chars().take(90).collect::<String>()))
        })
        .collect()
}

/// What's out of shape under `root`, as the eye would see it: round buttons
/// that aren't round, things in one row at different heights or out of line,
/// anything past the edge of what holds it. Empty when all is well.
pub fn crooked(root: &gtk::Widget) -> Vec<String> {
    let mut bad = vec![];
    let name = |w: &gtk::Widget| {
        let t = label_texts(w).into_iter().find(|t| !t.trim().is_empty()).or_else(|| w.tooltip_text().map(|t| t.to_string())).unwrap_or_default();
        format!("{}.{} “{}”", w.css_name(), w.css_classes().join("."), t.chars().take(30).collect::<String>())
    };
    let at = |w: &gtk::Widget| w.compute_bounds(root).map(|b| (b.x(), b.y(), b.width(), b.height()));
    // what scrolls may be longer than what shows it
    let scrolls = |w: &gtk::Widget| {
        let mut p = w.parent();
        while let Some(x) = p {
            if x.is::<gtk::ScrolledWindow>() || x.is::<gtk::Viewport>() || x.is::<gtk::Popover>() || x == *root {
                return x != *root;
            }
            p = x.parent();
        }
        false
    };
    bad.extend(wordless(root));
    let (rw, rh) = (root.width() as f32, root.height() as f32);
    // a closed side panel waits past the edge
    let away = |w: &gtk::Widget| {
        let mut p = Some(w.clone());
        while let Some(x) = p {
            if x.parent().is_some_and(|p| p.is::<adw::OverlaySplitView>()) {
                if x.compute_bounds(root).is_some_and(|b| b.x() >= rw - 2.0 || b.x() + b.width() <= 2.0) {
                    return true;
                }
            }
            p = x.parent();
        }
        false
    };
    for w in descendants(root).into_iter().filter(|w| w != root && !["dimming", "shadow", "outline"].contains(&w.css_name().as_str())).filter(|w| w.is_mapped() && w.width() > 1 && w.height() > 1) {
        let Some((x, y, width, height)) = at(&w) else { continue };
        // white words on no background: by day they can't be seen
        if w.has_css_class("flat") && w.has_css_class("suggested-action") {
            bad.push(format!("flat and suggested: {}", name(&w)));
        }
        if w.has_css_class("circular") && w.is::<gtk::Button>() && (width - height).abs() > 1.0 {
            bad.push(format!("not round, {width}×{height}: {}", name(&w)));
        }
        if !scrolls(&w) && !away(&w) && (x < -1.0 || y < -1.0 || x + width > rw + 1.0 || y + height > rh + 1.0) && w.opacity() > 0.0 {
            bad.push(format!("past the edge, {x},{y} {width}×{height} in {rw}×{rh}: {}", name(&w)));
        }
        // words keep clear of the edge of the box they're drawn on
        if w.is::<gtk::Box>() && (w.has_css_class("card") || w.has_css_class("view")) {
            for l in descendants(&w).into_iter().filter(|l| l.is::<gtk::Label>() && l.is_mapped() && l.width() > 1 && !scrolls(l)) {
                if let Some((lx, ly, lw, lh)) = at(&l) {
                    let least = [lx - x, ly - y, x + width - lx - lw, y + height - ly - lh].into_iter().fold(f32::MAX, f32::min);
                    if least < 4.0 {
                        bad.push(format!("words {least} px from the edge of their box: {}", name(&l)));
                    }
                }
            }
        }
        // text to read is as tall as its words, with no hole under them
        if let Some(t) = w.downcast_ref::<gtk::TextView>().filter(|t| !t.is_editable()) {
            let end = t.iter_location(&t.buffer().end_iter());
            let words = (end.y() + end.height()) as f32;
            if height > words + 30.0 {
                bad.push(format!("a hole of {} px under “{}”", height - words, t.buffer().text(&t.buffer().start_iter(), &t.buffer().end_iter(), false).chars().take(30).collect::<String>()));
            }
        }
        // a notice inside a page that scrolls is all there: it scrolls by
        // itself, and shrank instead of the page growing
        if w.type_().name() == "AdwStatusPage" && w.ancestor(gtk::ScrolledWindow::static_type()).is_some() {
            if let Some(s) = descendants(&w).into_iter().find_map(|x| x.downcast::<gtk::ScrolledWindow>().ok()) {
                let a = s.vadjustment();
                if a.upper() > a.page_size() + 1.0 {
                    bad.push(format!("a notice cut off, {} of {} px: {}", a.page_size(), a.upper(), name(&w)));
                }
            }
        }
        // a chip in the trail is whole, or it isn't there
        if w.is::<gtk::Button>() {
            if let Some((sx, _, sw, _)) = w.ancestor(gtk::ScrolledWindow::static_type()).filter(|s| s.widget_name() == "trail-strip").and_then(|s| at(&s)) {
                if x < sx - 1.0 || x + width > sx + sw + 1.0 {
                    bad.push(format!("a chip cut off, {x}..{} in {sx}..{}: {}", x + width, sx + sw, name(&w)));
                }
            }
        }
        // the tab in front is all in sight, not scrolled behind something
        if (w.has_css_class("reader-tab") && w.has_css_class("front")) || ["tab-new", "tabs-more"].contains(&w.widget_name().as_str()) {
            if let Some((sx, _, sw, _)) = w.ancestor(gtk::ScrolledWindow::static_type()).and_then(|s| at(&s)) {
                if x < sx - 1.0 || x + width > sx + sw + 1.0 {
                    bad.push(format!("cut off in the tabs' row, {x}..{} in {sx}..{}: {}", x + width, sx + sw, name(&w)));
                }
            }
        }
        // the things one under another's side: a row's middles line up
        if w.widget_name() == "tabs-row" || w.widget_name() == "trail-row" || w.has_css_class("player-pill") {
            let mut inside = vec![];
            let mut c = w.first_child();
            while let Some(k) = c {
                c = k.next_sibling();
                // through a scroller or a plain slot to what's in it
                let real = descendants(&k).into_iter().find(|d| d.is_mapped() && (d.is::<gtk::Button>() || d.is::<gtk::MenuButton>() || d.has_css_class("reader-tab") || d.has_css_class("player-pill")));
                inside.extend(real.filter(|r| r.width() > 1).and_then(|r| at(&r).map(|b| (name(&r), b.1 + b.3 / 2.0, b.3))));
            }
            for pair in inside.windows(2) {
                if (pair[0].1 - pair[1].1).abs() > 1.0 {
                    bad.push(format!("out of line by {} px: {} and {}", (pair[0].1 - pair[1].1).abs(), pair[0].0, pair[1].0));
                }
                if w.widget_name() == "tabs-row" && (pair[0].2 - pair[1].2).abs() > 2.0 {
                    bad.push(format!("different heights, {} and {}: {} and {}", pair[0].2, pair[1].2, pair[0].0, pair[1].0));
                }
            }
        }
        if w.widget_name() == "tabs-row" {
            if let Some((px, _, pw, _)) = w.parent().and_then(|p| p.parent()).and_then(|p| at(&p)) {
                if (x - px).abs() > 1.0 || (x + width - px - pw).abs() > 1.0 {
                    bad.push(format!("the tabs' row runs {x}..{}, its page {px}..{}", x + width, px + pw));
                }
            }
        }
    }
    bad.sort();
    bad.dedup();
    bad
}

/// Put `child` in a 1280×800 window and show it, so it gets a real size.
pub fn in_window(child: &impl IsA<gtk::Widget>) -> gtk::Window {
    let w = gtk::Window::builder().default_width(1280).default_height(800).child(child).build();
    w.present();
    for _ in 0..20 {
        pump();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    w
}

/// A D-Bus of the test's own (a dbus-daemon it starts), and two connections
/// to it: one to export on, one to call with. None when there's no
/// dbus-daemon. The daemon stops when the returned guard is dropped.
pub fn private_bus() -> Option<(BusGuard, gtk::gio::DBusConnection, gtk::gio::DBusConnection)> {
    use gtk::gio;
    use std::io::BufRead;
    let mut child = std::process::Command::new("dbus-daemon")
        .args(["--session", "--nofork", "--print-address"])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    let mut line = String::new();
    std::io::BufReader::new(child.stdout.take()?).read_line(&mut line).ok()?;
    let guard = BusGuard(child);
    let flags = gio::DBusConnectionFlags::AUTHENTICATION_CLIENT | gio::DBusConnectionFlags::MESSAGE_BUS_CONNECTION;
    let connect = || gio::DBusConnection::for_address_sync(line.trim(), flags, None, gio::Cancellable::NONE).ok();
    Some((guard, connect()?, connect()?))
}

pub struct BusGuard(std::process::Child);

impl Drop for BusGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn earlier_runs_test_folders_are_cleared_but_not_live_ones() {
        let tmp = std::env::temp_dir().join(format!("bible-app-sweep-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let me = std::process::id();
        // a run that has ended (no such process), this run, a live process,
        // and a folder that isn't a test folder
        let dead = (4_000_000..4_100_000).find(|p| !std::path::Path::new(&format!("/proc/{p}")).exists()).unwrap();
        for n in [format!("bible-app-test-{dead}"), format!("bible-app-test-{me}"), "bible-app-test-1".to_string(), "something-else".to_string()] {
            std::fs::create_dir_all(tmp.join(&n).join("Documents")).unwrap();
        }
        super::sweep_stale(&tmp, me);
        let left = |n: &str| tmp.join(n).exists();
        if std::path::Path::new("/proc/self").exists() {
            assert!(!left(&format!("bible-app-test-{dead}")), "an ended run's folder goes");
            assert!(left("bible-app-test-1"), "a live process's folder stays");
        }
        assert!(left(&format!("bible-app-test-{me}")), "this run's own folder stays");
        assert!(left("something-else"), "other folders are left alone");
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
