//! Problem reports. While the app runs it keeps a short record in its log of
//! what was pressed and which pages and passages were open, so a problem can
//! be repeated; a crash writes where it happened. Never what's typed. It
//! stays on this computer: a report is a text the person reads first, then
//! saves or copies, and sends themselves.

use crate::ctx::Ctx;
use adw::prelude::*;
use gtk::{gdk, glib};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};

pub const ISSUES: &str = "https://github.com/fonzi/bible/issues";
/// The log lines a report carries.
const LINES: usize = 400;

static ON: AtomicBool = AtomicBool::new(true);

/// Gives the person's own words that can be on a button.
type OwnWords = Box<dyn Fn() -> Vec<String>>;

thread_local! {
    static OWN: RefCell<Option<OwnWords>> = const { RefCell::new(None) };
    static LAST: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Keep the record or not (Preferences).
pub fn set_on(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

/// Where to find the words the person wrote that the app shows on buttons
/// (their tags, studies, colour names), so they're left out of the record.
pub fn set_own_words(f: impl Fn() -> Vec<String> + 'static) {
    OWN.with(|o| *o.borrow_mut() = Some(Box::new(f)));
}

/// A button's words without the person's: anything in “quotes”, and their
/// tags, studies and colour names, become "…".
fn without(text: &str, own: &[String]) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('“') {
        out.push_str(before);
        out.push_str("“…”");
        rest = after.split_once('”').map(|(_, r)| r).unwrap_or("");
    }
    out.push_str(rest);
    let mut own: Vec<&str> = own.iter().map(|w| w.trim()).filter(|w| !w.is_empty()).collect();
    own.sort_by_key(|w| std::cmp::Reverse(w.len()));
    for w in own {
        // cut to 40 characters on the button, perhaps
        let cut: String = w.chars().take(30).collect();
        if out.contains(w) {
            out = out.replace(w, "…");
        } else if out.contains(&cut) {
            out = out.split(&cut).next().unwrap_or("").to_string() + "…";
        }
    }
    out
}

/// One thing done, in the log. The same thing again at once is written once.
pub fn did(what: &str) {
    if !ON.load(Ordering::Relaxed) || LAST.with(|l| *l.borrow() == what) {
        return;
    }
    LAST.with(|l| *l.borrow_mut() = what.to_string());
    crate::log::write("DID", what);
}

/// A key worth recording: shortcuts and keys that move or close things. A
/// letter, a digit or anything else that types is None.
pub fn key_name(key: gdk::Key, mods: gdk::ModifierType) -> Option<String> {
    let ctrl = mods.contains(gdk::ModifierType::CONTROL_MASK);
    let alt = mods.contains(gdk::ModifierType::ALT_MASK);
    let types = key.to_unicode().is_some_and(|c| !c.is_control());
    let name = key.name()?.to_string();
    let modifier = ["Control", "Shift", "Alt", "Super", "Meta", "Caps", "ISO_Level", "Num_Lock", "Hyper"].iter().any(|m| name.starts_with(m));
    // AltGr can arrive as Ctrl+Alt, and a Mac's Option key as Alt: both type
    let typed = types && (!ctrl && !alt || ctrl && alt || alt && !key.to_unicode().is_some_and(|c| c.is_ascii()));
    if modifier || typed || matches!(key, gdk::Key::BackSpace | gdk::Key::Delete) || name.starts_with("dead_") || name.starts_with("KP_") {
        return None;
    }
    Some(format!("key {}{}{name}", if ctrl { "Ctrl+" } else { "" }, if alt { "Alt+" } else { "" }))
}

/// What was pressed: the control's kind and the app's own words on it.
/// Rows and text say only where they are, as they can hold what you wrote.
pub fn describe(w: &gtk::Widget) -> String {
    let mut at = Some(w.clone());
    while let Some(x) = at {
        let tip = x.tooltip_text().map(|t| t.to_string());
        if x.is::<gtk::TextView>() || x.is::<gtk::Editable>() {
            return "a box to type in".into();
        }
        // a menu button is a plain one inside: the outer one has the name
        if x.is::<gtk::Button>() && x.parent().is_some_and(|p| p.is::<gtk::MenuButton>()) {
            at = x.parent();
            continue;
        }
        if x.is::<gtk::Button>() || x.is::<gtk::MenuButton>() || x.is::<gtk::Switch>() || x.is::<gtk::DropDown>() || x.is::<gtk::CheckButton>() {
            let kind = x.type_().name().trim_start_matches("Gtk").to_lowercase();
            let id = Some(x.widget_name().to_string()).filter(|n| !n.starts_with("Gtk") && !n.is_empty());
            // the app's own name for it, then its tooltip; a label only when
            // there's neither
            let label = x.downcast_ref::<gtk::Button>().and_then(|b| b.label()).map(|l| l.chars().take(40).collect::<String>());
            let said = id.or_else(|| {
                let own = OWN.with(|o| o.borrow().as_ref().map(|f| f()).unwrap_or_default());
                tip.or(label).map(|t| without(&t, &own))
            });
            return format!("{kind} “{}”", said.unwrap_or_default());
        }
        if let Some(row) = x.downcast_ref::<gtk::ListBoxRow>() {
            if row.widget_name().parse::<u16>().is_ok() {
                return format!("verse {}", row.widget_name());
            }
            let list = row.parent().map(|p| p.widget_name().to_string()).unwrap_or_default();
            return format!("row {} of {list}", row.index());
        }
        at = x.parent();
    }
    w.type_().name().to_string()
}

/// Record what's pressed in a window, its menus and dialogs included.
pub fn watch(win: &gtk::Window) {
    let c = gtk::EventControllerLegacy::new();
    c.set_propagation_phase(gtk::PropagationPhase::Capture);
    c.connect_event(|_, ev| {
        if let Some(b) = ev.downcast_ref::<gdk::ButtonEvent>() {
            if ev.event_type() == gdk::EventType::ButtonPress {
                let hit = ev.surface().and_then(|s| gtk::Native::for_surface(&s)).and_then(|n| {
                    let (x, y) = ev.position()?;
                    let (tx, ty) = n.surface_transform();
                    n.pick(x - tx, y - ty, gtk::PickFlags::DEFAULT)
                });
                let what = hit.map(|w| describe(&w)).unwrap_or_else(|| "outside".into());
                let how = if b.button() == 3 { "right-click" } else { "click" };
                did(&format!("{how} on {what}"));
            }
        }
        glib::Propagation::Proceed
    });
    win.add_controller(c);
    let k = gtk::EventControllerKey::new();
    k.set_propagation_phase(gtk::PropagationPhase::Capture);
    k.connect_key_pressed(|_, key, _, mods| {
        if let Some(n) = key_name(key, mods) {
            did(&n);
        }
        glib::Propagation::Proceed
    });
    win.add_controller(k);
}

/// The log's line when the app closes as it should.
pub const CLOSED: &str = "Bible closed\n";

/// The log ends its last run with a crash (a run starts with "… starting").
pub fn crashed(log: &str) -> bool {
    let last = log.rfind(" starting\n").map(|i| &log[i..]).unwrap_or(log);
    // a background job can stop on its own while the app goes on to close
    // as usual: only a stop without that is worth asking about
    last.contains(" CRASH ") || (last.contains(" PANIC ") && !last.contains(CLOSED))
}

/// A text without the person's name: their home folder is "~".
pub fn scrub(text: &str, home: &str) -> String {
    let user = home.rsplit('/').next().unwrap_or("");
    let t = if home.len() > 1 { text.replace(home, "~") } else { text.to_string() };
    // the name on its own, in a mounted drive's path
    if !user.is_empty() && user != "root" {
        t.replace(&format!("/{user}/"), "/…/")
    } else {
        t
    }
}

/// The report: what the app and the computer are, then the end of the log.
pub fn text() -> String {
    let log = std::fs::read_to_string(crate::log::path()).unwrap_or_default();
    let lines: Vec<&str> = log.lines().collect();
    let tail = lines[lines.len().saturating_sub(LINES)..].join("\n");
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_else(|_| "unknown".into());
    let session = std::env::var("XDG_SESSION_TYPE").unwrap_or_else(|_| "unknown".into());
    let how = if std::path::Path::new("/.flatpak-info").exists() { "Flatpak" } else { "installed or built" };
    let t = format!(
        "What happened (please fill in):\n\n\nBible {} ({how})\nSystem: {}\nDesktop: {desktop}, {session}\nGTK {}.{}.{}, libadwaita {}.{}.{}\n\nThe end of the log (DID lines are what was pressed and opened):\n{tail}\n",
        env!("CARGO_PKG_VERSION"),
        glib::os_info("PRETTY_NAME").map(|s| s.to_string()).unwrap_or_else(|| std::env::consts::OS.into()),
        gtk::major_version(),
        gtk::minor_version(),
        gtk::micro_version(),
        adw::major_version(),
        adw::minor_version(),
        adw::micro_version(),
    );
    scrub(&t, &dirs::home_dir().map(|h| h.display().to_string()).unwrap_or_default())
}

/// The report, to read, change, then save or copy. Nothing is sent.
pub fn open(ctx: &Rc<Ctx>) -> adw::Dialog {
    let t = crate::i18n::t;
    let view = gtk::TextView::builder().monospace(true).wrap_mode(gtk::WrapMode::WordChar).top_margin(10).bottom_margin(10).left_margin(12).right_margin(12).build();
    view.buffer().set_text(&text());
    view.buffer().place_cursor(&view.buffer().iter_at_line(1).unwrap_or(view.buffer().start_iter()));
    let scroll = gtk::ScrolledWindow::builder().child(&view).vexpand(true).css_classes(["card"]).build();
    let say = gtk::Label::new(Some(&t("This is everything the report holds: what you pressed, the pages and passages you opened, and errors. Not what you typed. Bible sends nothing: change or remove what you like, then save or copy it and send it yourself.")));
    say.set_wrap(true);
    say.set_xalign(0.0);
    let save = gtk::Button::with_label(&t("Save…"));
    save.add_css_class("suggested-action");
    save.set_widget_name("report-save");
    let copy = gtk::Button::with_label(&t("Copy"));
    copy.set_widget_name("report-copy");
    let site = gtk::Button::with_label(&t("Where to Send It"));
    site.set_tooltip_text(Some(ISSUES));
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    row.append(&site);
    let gap = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    gap.set_hexpand(true);
    row.append(&gap);
    row.append(&copy);
    row.append(&save);
    let col = gtk::Box::new(gtk::Orientation::Vertical, 12);
    for m in ["start", "end", "top", "bottom"] {
        col.set_property(&format!("margin-{m}"), 18);
    }
    col.append(&say);
    col.append(&scroll);
    col.append(&row);
    let tv = adw::ToolbarView::new();
    tv.add_top_bar(&adw::HeaderBar::new());
    tv.set_content(Some(&col));
    let d = adw::Dialog::builder().title(t("Problem Report")).content_width(720).content_height(620).child(&tv).build();
    d.set_widget_name("problem-report");
    let now = move |v: &gtk::TextView| {
        let b = v.buffer();
        b.text(&b.start_iter(), &b.end_iter(), false).to_string()
    };
    let (v, c) = (view.clone(), ctx.clone());
    copy.connect_clicked(move |b| {
        b.clipboard().set_text(&now(&v));
        c.toast(&t("Report copied"));
    });
    let c = ctx.clone();
    save.connect_clicked(move |b| {
        let name = format!("bible-problem-{}.txt", chrono::Local::now().format("%Y-%m-%d"));
        let fd = gtk::FileDialog::builder().title(t("Save the report")).initial_name(name).build();
        let (v, c) = (view.clone(), c.clone());
        fd.save(b.root().and_downcast_ref::<gtk::Window>(), None::<&gtk::gio::Cancellable>, move |r| {
            if let Some(p) = r.ok().and_then(|f| f.path()) {
                match std::fs::write(&p, now(&v)) {
                    Ok(()) => c.toast(&t("Report saved")),
                    Err(e) => c.toast(&format!("Couldn’t save: {e}")),
                }
            }
        });
    });
    site.connect_clicked(|_| {
        let _ = gtk::gio::AppInfo::launch_default_for_uri(ISSUES, None::<&gtk::gio::AppLaunchContext>);
    });
    d.present(ctx.window.get());
    d
}

/// After a crash, once, offer the report.
pub fn offer(ctx: &Rc<Ctx>) {
    let t = crate::i18n::t;
    let d = adw::AlertDialog::new(
        Some(&t("Bible closed unexpectedly last time")),
        Some(&t("Your notes are saved as you write. A problem report shows what was happening, so it can be fixed. You read it first, and nothing is sent by the app.")),
    );
    d.add_responses(&[("no", &t("Not Now")), ("see", &t("See the Report…"))]);
    d.set_response_appearance("see", adw::ResponseAppearance::Suggested);
    d.set_close_response("no");
    let c = ctx.clone();
    d.connect_response(Some("see"), move |_, _| {
        open(&c);
    });
    d.present(ctx.window.get());
}

/// On a crash outside Rust (GTK itself), write the signal and where it was
/// to the log, then let the system handle it as it would have.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
pub fn catch_crashes() {
    use std::os::fd::IntoRawFd;
    use std::sync::atomic::AtomicI32;
    static FD: AtomicI32 = AtomicI32::new(-1);
    // only calls allowed in a signal handler: write, backtrace (loaded
    // below, before it's needed), signal, raise
    extern "C" fn handler(sig: libc::c_int) {
        let fd = FD.load(Ordering::Relaxed);
        unsafe {
            if fd >= 0 {
                let what: &[u8] = match sig {
                    libc::SIGSEGV => b"now                 CRASH   memory error (SIGSEGV), at:\n",
                    libc::SIGBUS => b"now                 CRASH   memory error (SIGBUS), at:\n",
                    libc::SIGTRAP => b"now                 CRASH   fatal GTK error (SIGTRAP), at:\n",
                    libc::SIGILL => b"now                 CRASH   illegal instruction (SIGILL), at:\n",
                    libc::SIGFPE => b"now                 CRASH   arithmetic error (SIGFPE), at:\n",
                    _ => b"now                 CRASH   aborted (SIGABRT), at:\n",
                };
                libc::write(fd, what.as_ptr().cast(), what.len());
                let mut frames = [std::ptr::null_mut(); 48];
                let n = libc::backtrace(frames.as_mut_ptr(), frames.len() as libc::c_int);
                libc::backtrace_symbols_fd(frames.as_ptr(), n, fd);
            }
            libc::signal(sig, libc::SIG_DFL);
            libc::raise(sig);
        }
    }
    let Ok(f) = std::fs::OpenOptions::new().create(true).append(true).open(crate::log::path()) else { return };
    FD.store(f.into_raw_fd(), Ordering::Relaxed);
    unsafe {
        let mut warm = [std::ptr::null_mut(); 2];
        libc::backtrace(warm.as_mut_ptr(), 2);
        let mut a: libc::sigaction = std::mem::zeroed();
        a.sa_sigaction = handler as extern "C" fn(libc::c_int) as libc::sighandler_t;
        a.sa_flags = libc::SA_ONSTACK;
        libc::sigemptyset(&mut a.sa_mask);
        for s in [libc::SIGSEGV, libc::SIGBUS, libc::SIGFPE, libc::SIGABRT, libc::SIGTRAP, libc::SIGILL] {
            libc::sigaction(s, &a, std::ptr::null_mut());
        }
    }
}

#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
pub fn catch_crashes() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_is_never_recorded_shortcuts_are() {
        let none = gdk::ModifierType::empty();
        for k in [gdk::Key::a, gdk::Key::Z, gdk::Key::_7, gdk::Key::space, gdk::Key::eacute, gdk::Key::BackSpace, gdk::Key::KP_5, gdk::Key::Shift_L, gdk::Key::dead_acute] {
            assert_eq!(key_name(k, none), None, "{k:?}");
        }
        assert_eq!(key_name(gdk::Key::Escape, none).as_deref(), Some("key Escape"));
        assert_eq!(key_name(gdk::Key::f, gdk::ModifierType::CONTROL_MASK).as_deref(), Some("key Ctrl+f"));
        // letters typed with Option (a Mac) or AltGr
        assert_eq!(key_name(gdk::Key::eacute, gdk::ModifierType::ALT_MASK), None);
        assert_eq!(key_name(gdk::Key::at, gdk::ModifierType::ALT_MASK | gdk::ModifierType::CONTROL_MASK), None);
        assert_eq!(key_name(gdk::Key::Left, gdk::ModifierType::ALT_MASK).as_deref(), Some("key Alt+Left"));
    }

    #[test]
    fn only_the_last_run_s_crash_counts() {
        let start = "2026-12-25 08:00:00 INFO    Bible 0.20.0 starting\n";
        assert!(!crashed(start));
        assert!(crashed(&format!("{start}now                 CRASH   memory error (SIGSEGV), at:\n/lib/libgtk-4.so.1(+0x494e34)\n")));
        assert!(!crashed(&format!("{start}now                 CRASH   x\n{start}")), "an older run's was offered already");
        assert!(!crashed(""));
        let panic = format!("{start}2026-12-25 08:01:00 PANIC   in a download\n");
        assert!(crashed(&panic));
        assert!(!crashed(&format!("{panic}2026-12-25 08:09:00 INFO    {CLOSED}")), "the app went on, and closed as it should");
    }

    #[test]
    fn a_report_doesn_t_carry_your_name() {
        let t = scrub("saved /home/fonzibear/Documents/x and /run/media/fonzibear/Windows", "/home/fonzibear");
        assert_eq!(t, "saved ~/Documents/x and /run/media/…/Windows");
        assert_eq!(scrub("/run/media/ana/USB/x", "/home/ana"), "/run/media/…/USB/x", "short names too");
        assert_eq!(scrub("a root cause", "/root"), "a root cause");
        assert_eq!(scrub("x", ""), "x");
    }

    #[test]
    fn what_was_pressed_is_named_but_not_what_was_written() {
        crate::testutil::gtk_test(|| {
            let b = gtk::Button::from_icon_name("go-next-symbolic");
            b.set_tooltip_text(Some("Next chapter"));
            assert_eq!(describe(&b.first_child().unwrap()), "button “Next chapter”");
            // words of the person's own on a button, and a menu button's name
            set_own_words(|| vec!["for Anna’s funeral".into(), "Mum’s verses".into()]);
            for (said, want) in [("#for Anna’s funeral", "button “#…”"), ("Mum’s verses", "button “…”"), ("Word study: “grace”", "button “Word study: “…””"), ("Copy", "button “Copy”")] {
                assert_eq!(describe(gtk::Button::with_label(said).upcast_ref()), want);
            }
            OWN.with(|o| o.borrow_mut().take());
            let m = gtk::MenuButton::builder().icon_name("open-menu-symbolic").tooltip_text("Main menu").build();
            assert_eq!(describe(&m.first_child().unwrap()), "menubutton “Main menu”");
            let e = gtk::Entry::builder().text("my secret").build();
            assert_eq!(describe(e.upcast_ref()), "a box to type in");
            let list = gtk::ListBox::new();
            list.set_widget_name("notes-list");
            let l = gtk::Label::new(Some("My private study"));
            list.append(&l);
            assert_eq!(describe(l.upcast_ref()), "row 0 of notes-list");
            l.parent().unwrap().set_widget_name("16");
            assert_eq!(describe(l.upcast_ref()), "verse 16");
        });
    }

    #[test]
    fn the_report_shows_what_was_done_and_can_be_switched_off() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let _ = std::fs::create_dir_all(crate::log::dir());
            let tag = format!("report-test-{}", std::process::id());
            did(&tag);
            did(&tag);
            let t = text();
            assert_eq!(t.matches(&tag).count(), 1, "the same thing at once, once");
            assert!(t.contains(concat!("Bible ", env!("CARGO_PKG_VERSION"))) && t.contains("GTK 4."));
            set_on(false);
            did(&format!("{tag}-off"));
            set_on(true);
            assert!(!text().contains(&format!("{tag}-off")));
            let d = open(&ctx);
            assert!(crate::testutil::find_named(d.upcast_ref(), "report-save").is_some());
            assert!(crate::testutil::has_text(d.upcast_ref(), "Bible sends nothing"));
            d.force_close();
        });
    }
}
