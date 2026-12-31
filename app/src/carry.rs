//! A Bible by hand: brought in from a file (on a USB stick, say), and saved to
//! one for a computer without the internet. Only what may be passed on is.

use crate::ctx::Ctx;
use crate::i18n::t;
use bible_sword::{install, module, Module};
use gtk::prelude::*;
use gtk::{gio, glib};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

/// Whether its licence lets anyone pass it on. One that doesn't say, or that
/// says only "Copyrighted" or names who may, stays here.
pub fn may_pass_on(m: &Module) -> bool {
    let Some(l) = m.conf.get("DistributionLicense").map(|l| l.to_lowercase()) else { return false };
    !m.is_locked()
        // (leave given to one, by name, isn't leave for you)
        && !l.contains("granted to crosswire")
        && ["public domain", "creative commons", "cc by", "cc0", "gfdl", "free documentation license", "gpl", "general public license", "freely distributable", "free non-commercial distribution", "distribute non-commercially"]
            .iter()
            .any(|w| l.contains(w))
}

/// What came of adding files: the modules now here, or why there are none.
pub type Came = Result<Added, String>;

#[derive(Debug, Default, Clone)]
pub struct Added {
    pub names: Vec<String>,
    /// a file that couldn't be added, and why
    pub not: Vec<String>,
}

/// Asks for one or more files, adds what's in them, and tells `then`. Closed
/// without a choice, nothing happens.
pub fn ask(ctx: &Rc<Ctx>, win: Option<&gtk::Window>, then: impl Fn(Came) + 'static) {
    let filter = gtk::FileFilter::new();
    filter.set_name(Some(&t("Bibles and books in SWORD format (.zip)")));
    filter.add_pattern("*.zip");
    filter.add_pattern("*.ZIP");
    let filters = gio::ListStore::new::<gtk::FileFilter>();
    filters.append(&filter);
    let dialog = gtk::FileDialog::builder().title(t("Add from a file")).accept_label(t("Add")).filters(&filters).build();
    let ctx = ctx.clone();
    dialog.open_multiple(win, gio::Cancellable::NONE, move |res| {
        let Ok(files) = res else { return };
        let paths = (0..files.n_items()).filter_map(|i| files.item(i).and_downcast::<gio::File>()?.path()).collect();
        bring(&ctx, paths, then);
    });
}

/// Adds the modules in these files, off the window's thread.
pub fn bring(ctx: &Rc<Ctx>, files: Vec<PathBuf>, then: impl Fn(Came) + 'static) {
    let ctx = ctx.clone();
    glib::spawn_future_local(async move {
        let came = gio::spawn_blocking(move || {
            add(&files, &module::user_root())
        })
        .await
        .unwrap_or_else(|_| Err(t("It stopped.")));
        if came.is_ok() {
            ctx.rescan();
            ctx.refresh_all();
        }
        then(came);
    });
}

fn add(files: &[PathBuf], root: &std::path::Path) -> Came {
    let mut all = Added::default();
    for f in files {
        match install::import_zip(f, root) {
            Ok(n) => all.names.extend(n),
            Err(e) => all.not.push(format!("{}: {e}", f.file_name().unwrap_or_default().to_string_lossy())),
        }
    }
    if all.names.is_empty() { Err(all.not.join("\n")) } else { Ok(all) }
}

/// Asks where, and saves `m` there as one file.
pub fn save(ctx: &Rc<Ctx>, win: Option<&gtk::Window>, m: &Arc<Module>) {
    let name = format!("{}.zip", m.name);
    let dialog = gtk::FileDialog::builder().title(t("Save a copy")).initial_name(name).build();
    let (ctx, m) = (ctx.clone(), m.clone());
    dialog.save(win, gio::Cancellable::NONE, move |res| {
        let Some(path) = res.ok().and_then(|f| f.path()) else { return };
        let (ctx, m) = (ctx.clone(), m.clone());
        glib::spawn_future_local(async move {
            let to = path.clone();
            let title = m.description();
            let done = gio::spawn_blocking(move || install::export_zip(&m, &to)).await;
            match done {
                Ok(Ok(())) => ctx.toast(&t("{} is saved. On the other computer: Downloads, or the first screen, “from a file”.").replace("{}", &title)),
                Ok(Err(e)) => ctx.toast(&format!("{} {e}", t("Couldn’t save it:"))),
                Err(_) => ctx.toast(&t("Couldn’t save it.")),
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// QA, 0.26: of two files, the one that couldn't be read wasn't mentioned.
    #[test]
    fn a_file_that_can_t_be_added_is_named() {
        let d = std::env::temp_dir().join(format!("carry-bad-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("letter.zip"), "not a zip").unwrap();
        let e = add(&[d.join("letter.zip")], &d).unwrap_err();
        assert!(e.starts_with("letter.zip: "), "{e}");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn only_what_may_be_passed_on_is() {
        let free = |l: &str| {
            let root = std::env::temp_dir().join(format!("carry-{}-{}", std::process::id(), l.len()));
            std::fs::create_dir_all(root.join("mods.d")).unwrap();
            std::fs::write(root.join("mods.d/x.conf"), format!("[X]\nDataPath=./modules/texts/ztext/x/\nModDrv=zText\n{l}")).unwrap();
            let lib = bible_sword::Library::scan_roots(&[(root.clone(), true)]);
            let m = lib.modules.first().cloned();
            let _ = std::fs::remove_dir_all(&root);
            may_pass_on(&m.expect("a module"))
        };
        assert!(free("DistributionLicense=Public Domain\n"));
        assert!(free("DistributionLicense=Creative Commons: BY-SA 4.0\n"));
        assert!(free("DistributionLicense=Copyrighted; Free non-commercial distribution\n"));
        assert!(!free("DistributionLicense=Copyrighted\n"));
        assert!(!free("DistributionLicense=Copyrighted; Permission to distribute granted to CrossWire\n"));
        assert!(!free("DistributionLicense=Copyrighted; Permission to distribute non-commercially granted to CrossWire\n"));
        assert!(free("DistributionLicense=GFDL\n"));
        assert!(!free(""), "it doesn't say");
        assert!(!free("DistributionLicense=Public Domain\nCipherKey=\n"), "locked");
    }
}
