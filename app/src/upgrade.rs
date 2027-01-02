//! The first open after the upgrade: everything goes into one folder
//! (`gather.rs`), and this says so. Before the app's own window, since that
//! reads what's being moved. Also what's shown when the folder isn't there.

use crate::config::Config;
use crate::folder::{self, Folder, Found, Me, Old};
use crate::gather::{self, Disk, Stage, Why};
use crate::i18n::{t, with};
use crate::takeaway::{words, Progress};
use adw::prelude::*;
use gtk::{gio, glib};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// What there is to see to before the window opens.
#[derive(Debug, Clone, PartialEq)]
enum Todo {
    Move { old: Old, to: Folder },
    /// another folder was chosen in 0.25 since
    Change { from: Folder, to: std::path::PathBuf },
    Gone(Folder),
}

thread_local! {
    static TODO: RefCell<Option<Todo>> = const { RefCell::new(None) };
    static OPEN: RefCell<Option<glib::WeakRef<adw::ApplicationWindow>>> = const { RefCell::new(None) };
}

/// Once, as the app starts (in the one that runs, not in a second launch).
pub fn prepare(found: Found) {
    let old = Old::here();
    let me = Me::here(&old);
    let todo = match found {
        Found::Before { .. } if !cfg!(unix) => None,
        Found::Before { old, to, .. } => match Config::load().move_later.as_str() {
            "ask" => None,
            "drive" if !to.root.exists() => None,
            _ => Some(Todo::Move { old, to }),
        },
        Found::Gone(f) => Some(Todo::Gone(f)),
        Found::In(f) => {
            if f.identity().is_none() {
                if let Err(e) = gather::open_new(&old, &f, &me, &Disk::default()) {
                    // nothing can be made there: as it was before the one folder
                    crate::log::error(&format!("{}: {e}", f.root.display()));
                    folder::settle_on(&Found::Before { notes: f.root.clone(), old, to: f });
                }
                None
            } else if let Some(to) = gather::chosen_since(&f) {
                Some(Todo::Change { from: f, to })
            } else {
                // what 0.25 wrote in the old places since comes in, behind the window
                if gather::left_over(&old, &f) {
                    std::thread::spawn(move || {
                        if let Err(w) = gather::move_in(&old, &f, &folder::usual(), &me, &Disk::default(), &|_, _, _| ()) {
                            crate::log::error(&format!("taking in what 0.25 left: {w:?}"));
                        }
                    });
                }
                None
            }
        }
    };
    TODO.with(|x| *x.borrow_mut() = todo);
}

/// Whether something comes before the window; then it's shown, and `then` opens
/// the window after it.
pub fn first(app: &adw::Application, then: impl Fn() + 'static) -> bool {
    if let Some(w) = OPEN.with(|o| o.borrow().as_ref().and_then(|w| w.upgrade())) {
        w.present();
        return true;
    }
    let Some(todo) = TODO.with(|x| x.borrow_mut().take()) else { return false };
    let u = Upgrade::new(app, then);
    match todo {
        Todo::Gone(f) => u.gone(&f),
        todo => u.go(todo),
    }
    u.win.present();
    true
}

struct Upgrade {
    win: adw::ApplicationWindow,
    under: adw::ToolbarView,
    then: Rc<dyn Fn()>,
    /// the settings are from before the rainbow came back
    recoloured: bool,
}

fn big(words: &str, name: &str, main: bool) -> gtk::Button {
    let b = gtk::Button::with_label(words);
    b.add_css_class("pill");
    b.add_css_class(if main { "suggested-action" } else { "flat" });
    b.set_widget_name(name);
    b
}

fn words_of(text: &str, class: &str) -> gtk::Label {
    let l = gtk::Label::builder().label(text).wrap(true).xalign(0.0).build();
    l.add_css_class(class);
    l
}

/// The mark before a step: done, being done, or to come.
fn mark(s: std::cmp::Ordering) -> gtk::CenterBox {
    let b = gtk::CenterBox::new();
    b.set_valign(gtk::Align::Center);
    b.add_css_class("step-mark");
    match s {
        std::cmp::Ordering::Less => {
            b.add_css_class("done");
            b.set_center_widget(Some(&gtk::Image::builder().icon_name("object-select-symbolic").pixel_size(12).build()));
        }
        std::cmp::Ordering::Equal => b.add_css_class("now"),
        std::cmp::Ordering::Greater => {}
    }
    b
}

/// The colours line, for someone whose highlights changed with the upgrade.
fn colours_line() -> gtk::Widget {
    let l = words_of(&t("The colours are the rainbow again. The set that’s easier to tell apart is in Preferences, under Look."), "dim-label");
    l.set_widget_name("upgrade-colours");
    l.upcast()
}

/// The steps, `at` being the one that's going on.
fn steps(at: Stage) -> gtk::ListBox {
    let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["boxed-list"]).build();
    for (s, title, line) in [
        (Stage::Safety, t("A safety copy of your settings"), t("Kept until you no longer need it")),
        (Stage::Notes, t("Your notes, highlights and studies"), with("Already in {folder}. They stay where they are", &[("folder", &name_of(&folder::notes_now()))])),
        (Stage::Downloads, t("Your downloads"), t("Articles, church fathers, Greek and Hebrew")),
        (Stage::Settings, t("Your settings"), t("Everything stays as you set it")),
    ] {
        let r = adw::ActionRow::builder().title(title).subtitle(glib::markup_escape_text(&line)).focusable(false).build();
        r.add_prefix(&mark(s.cmp(&at)));
        list.append(&r);
    }
    list
}

impl Upgrade {
    fn new(app: &adw::Application, then: impl Fn() + 'static) -> Rc<Upgrade> {
        Upgrade::for_settings(app, then, &Config::load())
    }

    fn for_settings(app: &adw::Application, then: impl Fn() + 'static, cfg: &Config) -> Rc<Upgrade> {
        crate::theme::dress(cfg);
        crate::theme::apply_style(&cfg.style);
        let win = adw::ApplicationWindow::builder().application(app).title(t("Bible")).default_width(1000).default_height(720).width_request(360).height_request(400).build();
        let under = adw::ToolbarView::new();
        under.add_top_bar(&adw::HeaderBar::new());
        win.set_content(Some(&under));
        OPEN.with(|o| *o.borrow_mut() = Some(win.downgrade()));
        Rc::new(Upgrade { win, under, then: Rc::new(then), recoloured: cfg.was_version.is_some_and(|v| v < 4) })
    }

    /// A page: what it says, what's under it, and its buttons, the main one last.
    fn page(&self, name: &str, heading: &str, text: &str, parts: &[gtk::Widget], buttons: &[gtk::Button]) {
        let col = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(20).valign(gtk::Align::Center).margin_top(24).margin_bottom(24).margin_start(24).margin_end(24).build();
        col.set_widget_name(name);
        let top = gtk::Box::new(gtk::Orientation::Vertical, 8);
        top.append(&words_of(heading, "title-1"));
        top.append(&words_of(text, "body"));
        col.append(&top);
        parts.iter().for_each(|p| col.append(p));
        if !buttons.is_empty() {
            let row = gtk::Box::builder().spacing(12).halign(gtk::Align::End).build();
            buttons.iter().for_each(|b| row.append(b));
            col.append(&row);
        }
        let clamp = adw::Clamp::builder().maximum_size(648).child(&col).build();
        let scroll = gtk::ScrolledWindow::builder().child(&clamp).vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).build();
        self.under.set_content(Some(&scroll));
        if let Some(b) = buttons.last() {
            self.win.set_default_widget(Some(b));
            b.grab_focus();
        }
        self.win.announce(&format!("{heading}. {text}"), gtk::AccessibleAnnouncementPriority::Medium);
    }

    /// The app's own window, and this one goes.
    fn open(&self) {
        // (the new one first: with none left the app would end)
        OPEN.with(|o| o.borrow_mut().take());
        crate::set_up(&Config::load());
        (self.then)();
        self.win.close();
    }

    fn moving(&self, at: Stage, far: Progress) {
        let bar = gtk::ProgressBar::new();
        bar.update_property(&[gtk::accessible::Property::Label(&t("Moving everything into one folder"))]);
        let holds = adw::Bin::builder().child(&steps(at)).build();
        self.page(
            "upgrade-moving",
            &t("Moving everything into one folder"),
            &t("Your notes, settings and downloads were in several places on this computer. Bible is putting them together, so you can copy them all at once, to a USB stick or another computer."),
            &[holds.clone().upcast(), bar.clone().upcast(), words_of(&t("Nothing is deleted. If this stops halfway, it carries on next time."), "body").upcast()],
            &[],
        );
        let (now, holds) = (Cell::new(at), holds.downgrade());
        let show = move |bar: &gtk::ProgressBar| {
            let (stage, done, of) = far.lock().map(|p| *p).unwrap_or_default();
            bar.set_fraction(if of > 0 { done as f64 / of as f64 } else { 0.0 });
            if let (Some(s), Some(h)) = (stage.filter(|s| *s != now.get()), holds.upgrade()) {
                now.set(s);
                h.set_child(Some(&steps(s)));
            }
        };
        show(&bar);
        let b = bar.downgrade();
        glib::timeout_add_local(Duration::from_millis(80), move || match b.upgrade().filter(|b| b.is_mapped() || b.root().is_some()) {
            Some(b) => {
                show(&b);
                glib::ControlFlow::Continue
            }
            None => glib::ControlFlow::Break,
        });
    }

    fn go(self: &Rc<Self>, todo: Todo) {
        let far: Progress = Default::default();
        self.moving(Stage::Safety, far.clone());
        let began = Instant::now();
        let u = self.clone();
        // (closed halfway, it goes on next time)
        glib::spawn_future_local(async move {
            let what = todo.clone();
            let r = gio::spawn_blocking(move || {
                let say = |s, a, b| {
                    if let Ok(mut p) = far.lock() {
                        *p = (Some(s), a, b);
                    }
                };
                match what {
                    Todo::Move { old, to } => gather::move_in(&old, &to, &folder::usual(), &Me::here(&old), &Disk::default(), &say).map(|_| to),
                    Todo::Change { from, to } => {
                        let old = Old::here();
                        gather::change_folder(&old, &from, &to, &Me::here(&old), &Disk::default(), &say).map(|x| x.0)
                    }
                    Todo::Gone(f) => Err(Why::Away(f.root)),
                }
            })
            .await
            .unwrap_or_else(|_| Err(Why::File(folder::notes_now(), t("it stopped"))));
            // long enough to be read at all
            if let Some(rest) = Duration::from_millis(1200).checked_sub(began.elapsed()) {
                glib::timeout_future(rest).await;
            }
            match r {
                Ok(f) => {
                    folder::settle_on(&Found::In(f.clone()));
                    crate::log::info("everything is in one folder");
                    u.done(&f);
                }
                Err(Why::LeftAlone) => {
                    crate::log::info("not moved into one folder: where these are, it can't be done safely");
                    u.open();
                }
                Err(w) => {
                    crate::log::error(&format!("not moved into one folder: {w:?}"));
                    u.not(todo, &w);
                }
            }
        });
    }

    fn done(self: &Rc<Self>, f: &Folder) {
        let (name, usual) = (name_of(&f.root), f.root == folder::usual());
        let at = if usual && !folder::forgets(&f.root) && f.root != folder::own_notes() {
            with("It’s called {name}, in your Documents.", &[("name", &name)])
        } else {
            with("It’s called {name}: {path}.", &[("name", &name), ("path", &folder::said(&f.root))])
        };
        let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["boxed-list"]).build();
        for (icon, title, line) in [
            ("document-edit-symbolic", t("Yours"), t("Notes, highlights, studies, themes")),
            ("folder-symbolic", folder::APP_FILES.to_string(), t("Downloads and settings. Best left as they are")),
        ] {
            let r = adw::ActionRow::builder().title(title).subtitle(line).focusable(false).build();
            r.add_prefix(&gtk::Image::from_icon_name(icon));
            list.append(&r);
        }
        let show = big(&t("Show the Folder"), "upgrade-show", false);
        let root = f.root.clone();
        show.connect_clicked(move |_| {
            let _ = gio::AppInfo::launch_default_for_uri(&gio::File::for_path(&root).uri(), None::<&gio::AppLaunchContext>);
        });
        let go = big(&t("Continue"), "upgrade-continue", true);
        let u = self.clone();
        go.connect_clicked(move |_| u.open());
        let mut parts: Vec<gtk::Widget> = vec![list.upcast()];
        parts.extend(self.recoloured.then(colours_line));
        self.page(
            "upgrade-done",
            &t("Everything is in one folder"),
            &format!("{at} {} {}", t("To take it all with you, copy that folder."), if bible_sword::module::user_root().ends_with(".sword") { t("Your Bibles stay in .sword, which other Bible apps use too.") } else { t("Your Bibles stay where they are.") }),
            &parts,
            &[show, go],
        );
    }

    fn not(self: &Rc<Self>, todo: Todo, w: &Why) {
        let (few, rest, tip) = words(w);
        let drive = matches!(w, Why::Away(_));
        let later = if drive { t("Bible sees to it by itself once the drive is there.") } else { t("You can do this later in Preferences, under Notes.") };
        let tip = words_of(&format!("{tip} {later}"), "warning-bar");
        // (the class has a margin for a page's edge)
        tip.add_css_class("upgrade-tip");
        let again = big(&t("Try Again"), "upgrade-again", false);
        let u = self.clone();
        again.connect_clicked(move |_| u.go(todo.clone()));
        let go = big(&t("Open Bible"), "upgrade-open", true);
        let u = self.clone();
        go.connect_clicked(move |_| {
            let mut c = Config::load();
            c.move_later = if drive { "drive" } else { "ask" }.into();
            c.save();
            u.open();
        });
        let mut parts: Vec<gtk::Widget> = vec![tip.upcast()];
        parts.extend(self.recoloured.then(colours_line));
        self.page(
            "upgrade-not",
            &with("Not moved yet: {why}", &[("why", &few)]),
            &format!("{rest} {}", t("Everything is still where it was, and Bible works as before.")),
            &parts,
            &[again, go],
        );
    }

    /// It was all moved, and the folder isn't there now.
    fn gone(self: &Rc<Self>, f: &Folder) {
        let tip = words_of(&t("Plug the drive in and try again. If you moved the folder, choose where it is now. Or start without it: you can bring the two together later, in Preferences under Notes."), "warning-bar");
        tip.add_css_class("upgrade-tip");
        let (choose, without, again) = (big(&t("Choose the Folder…"), "upgrade-choose", false), big(&t("Start Without It"), "upgrade-without", false), big(&t("Try Again"), "upgrade-again", true));
        let (u, was) = (self.clone(), f.clone());
        again.connect_clicked(move |_| {
            if let found @ Found::In(_) = folder::begin() {
                prepare(found);
                u.open();
            } else {
                u.win.announce(&t("It still isn’t there."), gtk::AccessibleAnnouncementPriority::Medium);
                u.gone(&was);
            }
        });
        let lead = |u: &Rc<Upgrade>, was: &Folder, root: &std::path::Path| {
            let old = Old::here();
            match gather::lead_to(&old, was, root, &Me::here(&old), &Disk::default()) {
                Ok(f) => {
                    folder::settle_on(&Found::In(f));
                    u.open();
                }
                Err(e) => u.win.announce(&e.to_string(), gtk::AccessibleAnnouncementPriority::High),
            }
        };
        let (u, was) = (self.clone(), f.clone());
        choose.connect_clicked(move |_| {
            let (v, was) = (u.clone(), was.clone());
            crate::takeaway::ask_folder(&t("Choose the Bible Notes folder"), Some(u.win.upcast_ref()), move |p| lead(&v, &was, &p));
        });
        let (u, was) = (self.clone(), f.clone());
        without.connect_clicked(move |_| lead(&u, &was, &folder::usual()));
        self.page(
            "upgrade-gone",
            &with("Your {name} folder isn’t there", &[("name", &name_of(&f.root))]),
            &with("Everything is kept in it: {path}. It may be on a drive that isn’t plugged in.", &[("path", &folder::said(&f.root))]),
            &[tip.upcast()],
            &[choose, without, again],
        );
    }
}

fn name_of(p: &std::path::Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// One of its pages, for a golden picture: nothing is moved.
#[cfg(test)]
pub fn show(app: &adw::Application, which: &str) -> adw::ApplicationWindow {
    let u = Upgrade::for_settings(app, || (), &Config { was_version: Some(if which == "done" { 3 } else { 4 }), ..Config::load() });
    let f = Folder { root: folder::usual(), computer: "desk-ab12".into() };
    match which {
        "moving" => u.moving(Stage::Downloads, std::sync::Arc::new(std::sync::Mutex::new((Some(Stage::Downloads), 62, 100)))),
        "done" => u.done(&f),
        "gone" => u.gone(&Folder { root: "/media/ann/STICK/Bible Notes".into(), ..f }),
        _ => u.not(Todo::Gone(f), &Why::Room { need: 1_400_000_000, free: 600_000_000 }),
    }
    u.win.present();
    u.win.clone()
}
