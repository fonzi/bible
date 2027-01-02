//! Bible — offline Bible study for GNOME.
// no console window beside the app on Windows
#![cfg_attr(windows, windows_subsystem = "windows")]
#![allow(clippy::type_complexity)] // GTK callbacks are stored as boxed closures

mod about;
mod accent;
mod audio;
mod bookmarks;
mod clock;
mod books;
mod config;
mod carry;
mod children;
mod crossrefs;
mod crossrefs_data;
mod connections;
mod connections_art;
mod drawing_panel;
mod theme_picker;
mod drawings;
mod ctx;
mod export;
mod fasting;
mod familytree;
mod fathers;
mod fathers_data;
mod folder;
mod gather;
mod onefile;
mod takeaway;
mod upgrade;
mod history;
mod initial;
mod library;
mod i18n;
mod jobs;
mod loader;
mod log;
mod map;
mod mpris;
mod fresh;
mod state;
mod sync;
mod statusbar;
mod stories;
mod studies;
mod studies_view;
mod study_notes;
mod tour;
mod translations;
mod report;
mod tabs;
mod speech;
mod welcome;
mod note_format;
mod note_about;
mod note_print;
mod notes_two;
mod notes_view;
mod plans;
mod peek;
mod pets;
mod prefs;
mod present;
mod reader;
mod render;
mod search;
mod sounds;
mod gallery;
mod hexbox;
mod lang;
mod splash;
mod sections;
mod shelf;
mod characters;
mod colours;
mod suggest;
mod searchprovider;
mod theme;
mod timeline;
mod trail;
mod versemap;
mod versemap_data;
mod today;
mod window;
mod update;
mod wiki;
mod article;
mod authors;
mod wordstudy;
mod journey;
mod atlas;
mod placed;
mod xrefflow;
#[cfg(test)]
mod architecture;
#[cfg(test)]
mod golden;
#[cfg(test)]
mod testutil;
#[cfg(test)]
mod walks;

use adw::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

thread_local! {
    static CTX: RefCell<Option<Rc<ctx::Ctx>>> = const { RefCell::new(None) };
    /// opened from a state file: it runs on its own, and shows it
    static STATE: RefCell<Option<state::State>> = const { RefCell::new(None) };
    /// the last run ended in a crash, and its report wasn't offered yet
    static CRASHED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Run something with the window's context, if the window exists.
pub fn with_ctx(f: impl FnOnce(&Rc<ctx::Ctx>)) {
    if let Some(c) = CTX.with(|c| c.borrow().clone()) {
        f(&c);
    }
}

/// What the settings say before there's a window: the language, the loader,
/// and above all "Work offline".
fn set_up(cfg: &config::Config) {
    i18n::init(&i18n::pick(&cfg.language));
    loader::set_style(&cfg.loader);
    bible_sword::install::set_offline(cfg.offline);
    bible_step::set_offline(cfg.offline);
}

fn ensure_window(app: &adw::Application) -> Rc<ctx::Ctx> {
    if let Some(c) = CTX.with(|c| c.borrow().clone()) {
        if let Some(w) = c.window.get() {
            w.present();
        }
        return c;
    }
    let c = window::build(app, true);
    CTX.with(|cell| *cell.borrow_mut() = Some(c.clone()));
    if let Some(s) = STATE.with(|s| s.borrow().clone()) {
        s.show(&c);
        return c;
    }
    welcome_if_new(&c);
    c
}

/// A new install's first open starts with the welcome; the first after a
/// crash offers its report.
fn welcome_if_new(c: &Rc<ctx::Ctx>) {
    if c.config.borrow().welcomed && CRASHED.with(|x| x.replace(false)) {
        let c = c.clone();
        gtk::glib::idle_add_local_once(move || report::offer(&c));
    }
    if !c.config.borrow().welcomed {
        let c = c.clone();
        gtk::glib::idle_add_local_once(move || welcome::show_welcome(&c));
    }
}

/// Inside Bible.app every library and GTK's data are bundled in
/// Contents/Resources; GTK and GStreamer are told where.
#[cfg(target_os = "macos")]
fn use_app_bundle() {
    use std::env::set_var;
    let Some(macos) = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.to_path_buf())) else {
        return;
    };
    let Some(contents) = macos.parent() else { return };
    let res = contents.join("Resources");
    if contents.file_name().and_then(|n| n.to_str()) != Some("Contents") || !res.join("share").exists() {
        return; // a plain build, using Homebrew's GTK
    }
    let cache = std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Library/Caches/io.github.fonzi.Bible");
    let _ = std::fs::create_dir_all(&cache);
    set_var("XDG_DATA_DIRS", res.join("share"));
    set_var("GSETTINGS_SCHEMA_DIR", res.join("share/glib-2.0/schemas"));
    set_var("GST_PLUGIN_SYSTEM_PATH_1_0", res.join("lib/gstreamer-1.0"));
    set_var("GST_PLUGIN_SCANNER_1_0", macos.join("gst-plugin-scanner"));
    set_var("GST_REGISTRY_1_0", cache.join("gst-registry.bin"));
    // the image loaders' cache needs absolute paths, and the app can live anywhere
    let pb = res.join("lib/gdk-pixbuf-2.0/2.10.0");
    if let Ok(t) = std::fs::read_to_string(pb.join("loaders.cache.in")) {
        let file = cache.join("loaders.cache");
        if std::fs::write(&file, t.replace("@RES@", &res.to_string_lossy())).is_ok() {
            set_var("GDK_PIXBUF_MODULE_FILE", file);
        }
    }
}

/// `--check-fonts`: exits with an error unless the fonts the app is designed
/// around can be found. The Windows build runs it, since we can't look.
fn check_fonts() -> gtk::glib::ExitCode {
    use pangocairo::prelude::*;
    let map = pangocairo::FontMap::default();
    let have: Vec<String> = map.list_families().iter().map(|f| f.name().to_string()).collect();
    let mut ok = true;
    // outside GNOME, the system's own fonts stand in for GNOME's
    let wants: &[&str] = if cfg!(windows) {
        &["Segoe UI", "Georgia", "Consolas"]
    } else if cfg!(target_os = "macos") {
        &["Georgia", "Menlo"]
    } else {
        &["Literata", "Adwaita Sans", "Adwaita Mono"]
    };
    for &want in wants {
        let found = have.iter().any(|h| h.eq_ignore_ascii_case(want));
        println!("{} {want}", if found { "found  " } else { "MISSING" });
        ok &= found;
    }
    println!("{} font families in all", have.len());
    if ok { gtk::glib::ExitCode::SUCCESS } else { gtk::glib::ExitCode::FAILURE }
}

fn main() -> gtk::glib::ExitCode {
    #[cfg(target_os = "macos")]
    use_app_bundle();
    if std::env::args().any(|a| a == "--check-fonts") {
        return check_fonts();
    }
    // reads aloud, where the desktop's own program for it isn't to be had
    if std::env::args().nth(1).as_deref() == Some(speech::SAY) {
        let args: Vec<String> = std::env::args().skip(2).collect();
        return if speech::say(&args) { gtk::glib::ExitCode::SUCCESS } else { gtk::glib::ExitCode::FAILURE };
    }
    // where notes and studies are kept, for the check on the finished packages
    if std::env::args().any(|a| a == "--notes-folder") {
        println!("{}", config::Config::load().notes_dir.display());
        return gtk::glib::ExitCode::SUCCESS;
    }
    // how the app stands, to a file or from one
    let after = |flag: &str| state::file_after(flag, std::env::args_os());
    if let Some(file) = after("--save-state") {
        let s = serde_json::to_string_pretty(&state::State::of(&config::Config::load())).unwrap_or_default();
        if let Err(e) = std::fs::write(&file, s + "\n") {
            eprintln!("{}: {e}", file.display());
            return gtk::glib::ExitCode::FAILURE;
        }
        return gtk::glib::ExitCode::SUCCESS;
    }
    if let Some(file) = after("--state") {
        match state::State::read(&file).and_then(|s| s.begin().map(|_| s)) {
            Ok(s) => STATE.with(|x| *x.borrow_mut() = Some(s)),
            Err(e) => {
                eprintln!("{}: {e}", file.display());
                return gtk::glib::ExitCode::FAILURE;
            }
        }
    }
    // test mode: an empty profile of its own, before anything looks up a folder
    let args: Vec<String> = std::env::args().collect();
    if fresh::wanted(&args) {
        if let Err(e) = fresh::begin() {
            // never on the person's own settings and notes instead
            eprintln!("Test mode couldn't start: {e}. Bible isn't opening, to leave your own settings and notes alone. To turn test mode off, remove {}", fresh::real_settings().join("start-fresh").display());
            return gtk::glib::ExitCode::FAILURE;
        }
    }
    // where everything is, and whether it's still to be moved into one folder
    let found = STATE.with(|s| s.borrow().is_none()).then(|| {
        gather::heal(&folder::Old::here());
        folder::begin()
    });
    let crashed = std::fs::read_to_string(log::path()).is_ok_and(|t| report::crashed(&t));
    CRASHED.with(|c| c.set(crashed));
    log::init();
    report::catch_crashes();
    // Only Linux desktops have a D-Bus session for single-instance handling;
    // elsewhere GLib warns "win32 session dbus binary not found" and the
    // like, so each launch simply runs on its own.
    // (test mode runs on its own too, beside a normal window if one is open)
    let flags = if cfg!(target_os = "linux") && !fresh::active() && STATE.with(|s| s.borrow().is_none()) {
        gtk::gio::ApplicationFlags::HANDLES_OPEN
    } else {
        gtk::gio::ApplicationFlags::HANDLES_OPEN | gtk::gio::ApplicationFlags::NON_UNIQUE
    };
    let app = adw::Application::builder()
        .application_id(about::APP_ID)
        .flags(flags)
        .build();
    app.add_main_option(
        "fresh",
        gtk::glib::Char::from(0),
        gtk::glib::OptionFlags::NONE,
        gtk::glib::OptionArg::None,
        "Start like a new install, in an empty profile that isn't kept",
        None,
    );
    for (name, says) in [("state", "Open as a state file says, leaving your own settings alone"), ("save-state", "Write how the app stands to a file")] {
        app.add_main_option(name, gtk::glib::Char::from(0), gtk::glib::OptionFlags::NONE, gtk::glib::OptionArg::Filename, says, Some("FILE"));
    }
    let found = RefCell::new(found);
    app.connect_startup(move |app| {
        if let Some(f) = found.take() {
            upgrade::prepare(f);
        }
        // however the app is started: its icon, a bible:// link, a search
        set_up(&config::Config::load());
        searchprovider::register(app);
        // when running from a source checkout, find the icon next to the binary's data
        if let Some(display) = gtk::gdk::Display::default() {
            let theme = gtk::IconTheme::for_display(&display);
            if cfg!(debug_assertions) {
                theme.add_search_path(concat!(env!("CARGO_MANIFEST_DIR"), "/../data/icons"));
            }
        }
    });
    app.connect_activate(|app| {
        let a = app.clone();
        if !upgrade::first(app, move || open_up(&a)) {
            open_up(app);
        }
    });
    // bible://John.3.16 links, e.g. clicked in Obsidian
    app.connect_open(|app, files, _| {
        let (a, uris) = (app.clone(), files.iter().map(|f| f.uri().to_string()).collect::<Vec<_>>());
        let go = move || {
            let ctx = ensure_window(&a);
            uris.iter().filter_map(|u| bible_core::Ref::from_uri(u)).for_each(|r| {
                ctx.open_ref(&r);
            });
        };
        if !upgrade::first(app, go.clone()) {
            go();
        }
    });
    let code = app.run();
    log::info(report::CLOSED.trim_end());
    code
}

/// The app opens, or comes to the front.
fn open_up(app: &adw::Application) {
    let first = CTX.with(|c| c.borrow().is_none());
    let cfg = config::Config::load();
    set_up(&cfg);
    if first {
        sounds::play(&cfg.startup_sound);
    }
    // on Christmas Eve and Day, a greeting once, splash or no splash
    let today = clock::today();
    let feast = if first { splash::feast_today(&cfg, today) } else { None };
    if let Some((_, _)) = &feast {
        let mut c = cfg.clone();
        c.feast_seen = today.format("%Y-%m-%d").to_string();
        c.save();
    }
    if first && (cfg.splash || feast.is_some()) && STATE.with(|s| s.borrow().is_none()) {
        // the splash shows while the window is built behind it
        let a = app.clone();
        let (style, verse, ms) = match feast {
            Some((style, name)) => (style.to_string(), (name, String::new()), 2600),
            None if cfg.splash_style == "verse" => (cfg.splash_style.clone(), splash::verse_of_the_day(), 1800),
            None => (cfg.splash_style.clone(), Default::default(), 1800),
        };
        splash::show(app, &style, verse, ms, move || {
            with_ctx(|c| {
                if let Some(w) = c.window.get() {
                    w.present();
                }
            });
            if let Some(c) = CTX.with(|c| c.borrow().clone()) {
                welcome_if_new(&c);
            }
            let _ = &a;
        });
        let a = app.clone();
        gtk::glib::idle_add_local_once(move || {
            let c = window::build(&a, false);
            CTX.with(|cell| *cell.borrow_mut() = Some(c));
        });
        return;
    }
    ensure_window(app);
}
