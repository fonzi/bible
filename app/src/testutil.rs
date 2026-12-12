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
        std::env::set_var("XDG_DOCUMENTS_DIR", home.join("Documents"));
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
    Ctx::new()
}

/// A fresh Ctx with settings kept in the test's own folder.
pub fn ctx() -> Rc<Ctx> {
    isolate();
    Ctx::new()
}

/// Whether there is a display to build widgets on (CI runs tests under xvfb-run).
pub fn has_display() -> bool {
    std::env::var_os("DISPLAY").is_some() || std::env::var_os("WAYLAND_DISPLAY").is_some()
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
