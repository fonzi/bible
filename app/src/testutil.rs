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
