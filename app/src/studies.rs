//! Studies: a set of tabs kept under a name and a colour, to come back to
//! ("Sunday: so loved", "Advent, four weeks"). Each is a small file in the
//! notes folder, under Studies, so it travels with the notes.

use crate::i18n::t;
use crate::tabs::Tab;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The colours a study can have (in colours.rs, with the app's others).
pub use crate::colours::STUDY_COLOURS as COLOURS;

/// How many studies the switcher shows before "All Studies".
pub const RECENT: usize = 8;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Study {
    pub name: String,
    /// a hex colour from COLOURS
    pub colour: String,
    pub tabs: Vec<Tab>,
    pub active: usize,
    /// when it was last opened (YYYY-MM-DD)
    pub opened: String,
}

impl Study {
    /// "3 tabs · KJV · Matthew Henry": what it holds, in a line.
    /// `short` gives a module's short name ("KJV" for "engKJV2006eb").
    pub fn summary(&self, short: &dyn Fn(&str) -> String) -> String {
        let n = self.tabs.len().max(1);
        let mut parts = vec![if n == 1 { "1 tab".to_string() } else { format!("{n} tabs") }];
        let mut bibles: Vec<&str> = self.tabs.iter().map(|t| t.bible.as_str()).filter(|b| !b.is_empty()).collect();
        bibles.dedup();
        if let Some(b) = bibles.first() {
            parts.push(short(b));
        }
        if let Some(c) = self.tabs.iter().map(|t| t.commentary.as_str()).find(|c| !c.is_empty()) {
            parts.push(short(c));
        }
        parts.join(" · ")
    }

    /// The passages its tabs are at: "John 3", "Numbers 21".
    pub fn passages(&self) -> Vec<String> {
        self.tabs.iter().map(Tab::label).collect()
    }

    /// The same in a line, each once: "Genesis 24 (4 tabs) · Numbers 9".
    pub fn passages_once(&self) -> String {
        let mut seen: Vec<(String, usize)> = vec![];
        for p in self.passages() {
            match seen.iter_mut().find(|(q, _)| *q == p) {
                Some((_, n)) => *n += 1,
                None => seen.push((p, 1)),
            }
        }
        let one = |(p, n): (String, usize)| if n > 1 { format!("{p} ({n} {})", crate::i18n::t("tabs")) } else { p };
        seen.into_iter().map(one).collect::<Vec<_>>().join(" · ")
    }

    /// "Opened today", "Opened 3 days ago", "Opened last month".
    pub fn when(&self, today: chrono::NaiveDate) -> String {
        let Ok(d) = chrono::NaiveDate::parse_from_str(&self.opened, "%Y-%m-%d") else { return String::new() };
        let days = (today - d).num_days();
        match days {
            i64::MIN..=0 => t("Opened today"),
            1 => t("Opened yesterday"),
            2..=13 => t("Opened {} days ago").replace("{}", &days.to_string()),
            14..=30 => t("Opened {} weeks ago").replace("{}", &(days / 7).to_string()),
            31..=61 => t("Opened last month"),
            _ => t("Opened {} months ago").replace("{}", &(days / 30).to_string()),
        }
    }
}

/// The folder the studies live in.
pub fn dir(notes_dir: &Path) -> PathBuf {
    crate::folder::studies(notes_dir)
}

/// The study a file holds, if it's one.
fn read(p: &Path) -> Option<Study> {
    serde_json::from_str::<Study>(&std::fs::read_to_string(p).ok()?).ok().filter(|s| !s.name.trim().is_empty())
}

/// Every study with its file.
fn files(notes_dir: &Path) -> Vec<(PathBuf, Study)> {
    let mut out: Vec<(PathBuf, Study)> = std::fs::read_dir(dir(notes_dir))
        .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).filter_map(|p| read(&p).map(|s| (p, s))).collect())
        .unwrap_or_default();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// The file a study is in, or a free one for a new study: two names can
/// come out the same as file names ("John 3:16" and "John 3-16").
fn path(notes_dir: &Path, name: &str) -> PathBuf {
    if let Some((p, _)) = files(notes_dir).into_iter().find(|(_, s)| s.name == name) {
        return p;
    }
    let base = bible_import::write::file_name(name);
    let free = |n: String| Some(dir(notes_dir).join(format!("{n}.json"))).filter(|p| !p.exists());
    free(base.clone()).or_else(|| (2..).find_map(|i| free(format!("{base} ({i})")))).expect("a free name")
}

/// The folder of a study's own notes, beside its file and named as that is.
/// None if there's no such study.
pub fn folder(notes_dir: &Path, name: &str) -> Option<PathBuf> {
    files(notes_dir).into_iter().find(|(_, s)| s.name == name).map(|(p, _)| p.with_extension(""))
}

/// Moves a study's notes to its new name's folder; into what's there already,
/// if there's one of that name.
fn move_folder(from: &Path, to: &Path) -> std::io::Result<()> {
    if !from.is_dir() || from == to {
        return Ok(());
    }
    if !to.exists() {
        return std::fs::rename(from, to);
    }
    for e in std::fs::read_dir(from)?.flatten() {
        let p = e.path();
        let (stem, ext) = (p.file_stem().unwrap_or_default().to_string_lossy().into_owned(), p.extension().map(|x| format!(".{}", x.to_string_lossy())).unwrap_or_default());
        let free = (1..).map(|i| to.join(if i == 1 { format!("{stem}{ext}") } else { format!("{stem} {i}{ext}") })).find(|x| !x.exists());
        std::fs::rename(&p, free.expect("a free name"))?;
    }
    std::fs::remove_dir(from)
}

/// Every study, the most recently opened first.
pub fn list(notes_dir: &Path) -> Vec<Study> {
    let mut out: Vec<Study> = files(notes_dir).into_iter().map(|f| f.1).collect();
    out.sort_by(|a, b| b.opened.cmp(&a.opened).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    out
}

pub fn load(notes_dir: &Path, name: &str) -> Option<Study> {
    list(notes_dir).into_iter().find(|s| s.name == name)
}

/// Saves a study, as a file of its own.
pub fn save(notes_dir: &Path, s: &Study) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir(notes_dir))?;
    let p = path(notes_dir, &s.name);
    write(&p, s)?;
    Ok(p)
}

fn write(p: &Path, s: &Study) -> std::io::Result<()> {
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(s).map_err(std::io::Error::other)?)?;
    std::fs::rename(&tmp, p)
}

/// Whether another study already has this name.
pub fn taken(notes_dir: &Path, name: &str) -> bool {
    let want = name.trim().to_lowercase();
    list(notes_dir).iter().any(|s| s.name.trim().to_lowercase() == want)
}

/// Renames a study; false if the new name is taken or empty.
pub fn rename(notes_dir: &Path, old: &str, new: &str) -> std::io::Result<bool> {
    let new = new.trim();
    if new.is_empty() || (new.to_lowercase() != old.to_lowercase() && taken(notes_dir, new)) {
        return Ok(false);
    }
    let Some(mut s) = load(notes_dir, old) else { return Ok(false) };
    if new == old {
        return Ok(true);
    }
    let was = path(notes_dir, old);
    s.name = new.to_string();
    // under its new name first: if that fails, the old one is still there
    let now = save(notes_dir, &s)?;
    if let Err(e) = move_folder(&was.with_extension(""), &now.with_extension("")) {
        let _ = std::fs::remove_file(now);
        return Err(e);
    }
    std::fs::remove_file(was)?;
    Ok(true)
}

/// Removes a study's file. Its tabs' notes are the notes folder's, and stay;
/// so do its own, in their folder.
pub fn remove(notes_dir: &Path, name: &str) -> std::io::Result<()> {
    let Some((p, _)) = files(notes_dir).into_iter().find(|(_, s)| s.name == name) else { return Ok(()) };
    match std::fs::remove_file(p) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// The name a new study starts with: its first passage, made unique.
pub fn default_name(notes_dir: &Path, tabs: &[Tab]) -> String {
    let base = tabs.first().map(Tab::label).unwrap_or_else(|| "My study".into());
    if !taken(notes_dir, &base) {
        return base;
    }
    (2..).map(|i| format!("{base} ({i})")).find(|n| !taken(notes_dir, n)).unwrap_or(base)
}

/// A colour for a new study: the first one no study has yet.
pub fn next_colour(notes_dir: &Path) -> &'static str {
    let used: Vec<String> = list(notes_dir).into_iter().map(|s| s.colour.to_uppercase()).collect();
    COLOURS.iter().map(|c| c.1).find(|c| !used.contains(&c.to_string())).unwrap_or(COLOURS[0].1)
}

/// The studies matching a search, by name or by a passage in them.
pub fn find<'a>(all: &'a [Study], q: &str) -> Vec<&'a Study> {
    let q = q.trim().to_lowercase();
    all.iter().filter(|s| q.is_empty() || s.name.to_lowercase().contains(&q) || s.passages().iter().any(|p| p.to_lowercase().contains(&q))).collect()
}

/// Chips in rows of `per_row` (a FlowBox inside a button miscounts its
/// height, so the rows are laid out here).
pub fn chip_rows(labels: &[(String, &str)], per_row: usize) -> gtk::Box {
    use gtk::prelude::*;
    let col = gtk::Box::new(gtk::Orientation::Vertical, 4);
    for chunk in labels.chunks(per_row.max(1)) {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        for (text, class) in chunk {
            let l = gtk::Label::new(Some(text));
            l.add_css_class(class);
            l.set_ellipsize(gtk::pango::EllipsizeMode::End);
            row.append(&l);
        }
        col.append(&row);
    }
    col
}

/// A study's colour as a small square with a dark edge, so even yellow shows.
pub fn swatch(hex: &str, size: i32) -> gtk::DrawingArea {
    use gtk::prelude::*;
    let a = gtk::DrawingArea::new();
    a.set_content_width(size);
    a.set_content_height(size);
    a.set_valign(gtk::Align::Center);
    a.set_halign(gtk::Align::Center);
    let rgba = gtk::gdk::RGBA::parse(hex).unwrap_or(gtk::gdk::RGBA::new(0.9, 0.62, 0.0, 1.0));
    a.set_draw_func(move |_, cr, w, h| {
        let (w, h) = (w as f64, h as f64);
        let r = (w.min(h) * 0.22).max(2.0);
        cr.new_sub_path();
        cr.arc(w - r - 0.5, r + 0.5, r, -std::f64::consts::FRAC_PI_2, 0.0);
        cr.arc(w - r - 0.5, h - r - 0.5, r, 0.0, std::f64::consts::FRAC_PI_2);
        cr.arc(r + 0.5, h - r - 0.5, r, std::f64::consts::FRAC_PI_2, std::f64::consts::PI);
        cr.arc(r + 0.5, r + 0.5, r, std::f64::consts::PI, 1.5 * std::f64::consts::PI);
        cr.close_path();
        cr.set_source_rgba(rgba.red().into(), rgba.green().into(), rgba.blue().into(), 1.0);
        let _ = cr.fill_preserve();
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.55);
        cr.set_line_width(1.0);
        let _ = cr.stroke();
    });
    a
}

/// The colour choice: a round button for each colour, one ticked, and a +
/// for one of your own. `made` are the ones you've made already, for the
/// highlights: (name, hex).
pub fn colour_picker(chosen: &str, made: &[(String, String)], on_pick: impl Fn(&str) + 'static) -> gtk::Box {
    use gtk::prelude::*;
    use std::rc::Rc;
    let col = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    row.set_widget_name("study-colours");
    row.update_property(&[gtk::accessible::Property::Label(&crate::i18n::t("Colour"))]);
    col.append(&row);
    let on_pick = Rc::new(on_pick);
    let round = |name: &str| {
        let b = gtk::ToggleButton::new();
        b.add_css_class("flat");
        b.add_css_class("circular");
        b.add_css_class("study-colour");
        b.set_tooltip_text(Some(name));
        b.update_property(&[gtk::accessible::Property::Label(name)]);
        b
    };
    let mut first: Option<gtk::ToggleButton> = None;
    let usual = COLOURS.iter().map(|(n, h)| (n.to_string(), h.to_string()));
    for (name, hex) in usual.chain(made.iter().cloned()) {
        let b = round(&name);
        b.set_child(Some(&swatch(&hex, 18)));
        b.set_active(chosen.eq_ignore_ascii_case(&hex));
        if let Some(f) = &first {
            b.set_group(Some(f));
        } else {
            first = Some(b.clone());
        }
        let f = on_pick.clone();
        b.connect_toggled(move |b| {
            if b.is_active() {
                f(&hex);
            }
        });
        row.append(&b);
    }
    // your own: shown once there is one, beside the +
    let mine = round("");
    mine.set_widget_name("study-own");
    mine.set_group(first.as_ref());
    let wear = {
        let m = mine.clone();
        move |hex: &str| {
            m.set_child(Some(&swatch(hex, 18)));
            m.set_tooltip_text(Some(&hex.to_uppercase()));
            m.update_property(&[gtk::accessible::Property::Label(&hex.to_uppercase())]);
            m.set_visible(true);
            m.set_active(true);
        }
    };
    mine.set_visible(false);
    row.append(&mine);
    let own_hex = crate::theme::parse_hex(chosen).filter(|h| !COLOURS.iter().map(|c| c.1).chain(made.iter().map(|m| m.1.as_str())).any(|c| c.eq_ignore_ascii_case(h)));
    let kept = Rc::new(std::cell::RefCell::new(own_hex.clone().unwrap_or_default()));
    if let Some(h) = &own_hex {
        wear(h);
    }
    let (f, k) = (on_pick.clone(), kept.clone());
    mine.connect_toggled(move |b| {
        if b.is_active() && !k.borrow().is_empty() {
            let hex = k.borrow().clone();
            f(&hex);
        }
    });
    let plus = gtk::ToggleButton::builder().icon_name("list-add-symbolic").valign(gtk::Align::Center).css_classes(["flat", "circular"]).build();
    plus.set_widget_name("own-colour");
    let tip = crate::i18n::t("A colour of your own");
    plus.set_tooltip_text(Some(&tip));
    plus.update_property(&[gtk::accessible::Property::Label(&tip)]);
    row.append(&plus);
    let m = mine.downgrade();
    let (own_root, own) = crate::hexbox::HexBox::new("study", move |hex| {
        let was_on = m.upgrade().is_some_and(|m| m.is_active());
        *kept.borrow_mut() = hex.to_string();
        // switching to it says so itself
        if m.upgrade().is_some() {
            wear(hex);
        }
        if was_on {
            on_pick(hex);
        }
    });
    if let Some(h) = &own_hex {
        own.show(Some(h), h);
    }
    let rev = gtk::Revealer::builder().child(&own_root).visible(false).build();
    let (r, o) = (rev.clone(), Rc::downgrade(&own));
    plus.connect_toggled(move |b| {
        r.set_visible(b.is_active());
        r.set_reveal_child(b.is_active());
        if let (true, Some(o)) = (b.is_active(), o.upgrade()) {
            o.grab_focus();
        }
    });
    col.append(&rev);
    col
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tab(book: &str, ch: u16) -> Tab {
        Tab { book: book.into(), chapter: ch, bible: "KJV".into(), commentary: "MHC".into(), ..Default::default() }
    }

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("bible-studies-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn a_study_is_kept_found_renamed_and_removed() {
        let d = scratch("keep");
        assert!(list(&d).is_empty());
        let s = Study { name: "Sunday: so loved".into(), colour: "#E69F00".into(), tabs: vec![tab("John", 3), tab("Num", 21)], active: 0, opened: "2026-12-24".into() };
        let p = save(&d, &s).unwrap();
        assert!(p.starts_with(d.join("Studies")) && p.extension().is_some_and(|x| x == "json"), "{p:?}");
        assert_eq!(load(&d, "Sunday: so loved"), Some(s.clone()));
        assert_eq!(s.summary(&|n| n.to_string()), "2 tabs · KJV · MHC");
        assert_eq!(s.passages(), ["John 3", "Numbers 21"]);
        assert!(taken(&d, "sunday: SO loved"));
        assert!(rename(&d, "Sunday: so loved", "Christmas Day").unwrap());
        assert!(load(&d, "Sunday: so loved").is_none() && load(&d, "Christmas Day").is_some());
        save(&d, &Study { name: "Advent".into(), opened: "2026-12-01".into(), ..Default::default() }).unwrap();
        assert!(!rename(&d, "Advent", "christmas day").unwrap(), "a name taken is refused");
        assert!(!rename(&d, "Advent", "  ").unwrap(), "and an empty one");
        assert_eq!(list(&d).iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Christmas Day", "Advent"], "most recent first");
        assert_eq!(find(&list(&d), "numbers").len(), 1, "found by a passage in it");
        remove(&d, "Advent").unwrap();
        remove(&d, "Advent").unwrap();
        assert_eq!(list(&d).len(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn long_and_alike_names_never_cost_a_study() {
        let d = scratch("alike");
        save(&d, &Study { name: "Advent".into(), ..Default::default() }).unwrap();
        // 288 bytes in Korean: longer than a file's name can be
        let long = "경건생활".repeat(24);
        assert!(rename(&d, "Advent", &long).unwrap());
        assert_eq!(list(&d)[0].name, long, "kept whole, under a shorter file name");
        // the same file name, two studies
        for (name, colour) in [("John 3:16", "a"), ("John 3-16", "b")] {
            save(&d, &Study { name: name.into(), colour: colour.into(), ..Default::default() }).unwrap();
        }
        assert_eq!(load(&d, "John 3:16").unwrap().colour, "a");
        save(&d, &Study { name: "John 3-16".into(), colour: "c".into(), ..Default::default() }).unwrap();
        assert_eq!((load(&d, "John 3-16").unwrap().colour.as_str(), list(&d).len()), ("c", 3));
        // renamed to the other's file name, and to other capitals
        assert!(rename(&d, "John 3-16", "john 3-16").unwrap());
        remove(&d, "john 3-16").unwrap();
        assert_eq!(load(&d, "John 3:16").unwrap().colour, "a", "the other stays");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_new_study_gets_a_free_name_and_colour() {
        let d = scratch("names");
        assert_eq!(default_name(&d, &[tab("John", 3)]), "John 3");
        assert_eq!(next_colour(&d), "#E69F00");
        save(&d, &Study { name: "John 3".into(), colour: "#E69F00".into(), ..Default::default() }).unwrap();
        assert_eq!(default_name(&d, &[tab("John", 3)]), "John 3 (2)");
        assert_eq!(next_colour(&d), "#56B4E9");
        assert_eq!(default_name(&d, &[]), "My study");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn when_a_study_was_opened_is_said_plainly() {
        let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
        let at = |d: &str| Study { opened: d.into(), ..Default::default() }.when(today);
        assert_eq!(at("2026-12-24"), "Opened today");
        assert_eq!(at("2026-12-23"), "Opened yesterday");
        assert_eq!(at("2026-12-21"), "Opened 3 days ago");
        assert_eq!(at("2026-11-20"), "Opened last month");
        assert_eq!(at("2026-08-01"), "Opened 4 months ago");
        assert_eq!(at(""), "");
    }

    #[test]
    fn a_study_can_have_a_colour_of_your_own() {
        use crate::testutil::{find_named, gtk_test, pump};
        use gtk::prelude::*;
        gtk_test(|| {
            let got = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
            let g = got.clone();
            let p = colour_picker("#E69F00", &[], move |h| g.borrow_mut().push(h.to_string()));
            let win = crate::testutil::in_window(&p);
            let on: &gtk::Widget = p.upcast_ref();
            let mine = find_named(on, "study-own").and_downcast::<gtk::ToggleButton>().unwrap();
            assert!(!mine.get_visible(), "none yet");
            find_named(on, "own-colour").and_downcast::<gtk::ToggleButton>().unwrap().set_active(true);
            let code = find_named(on, "study-code").and_downcast::<gtk::Entry>().unwrap();
            for text in ["#0F8B8D", "123456"] {
                code.set_text(text);
                pump();
                pump();
            }
            assert_eq!(*got.borrow(), ["#0f8b8d", "#123456"], "each heard once");
            assert!(mine.get_visible() && mine.is_active());
            win.close();
            // and it's there again next time
            let p = colour_picker("#123456", &[], |_| {});
            assert!(find_named(p.upcast_ref(), "study-own").and_downcast::<gtk::ToggleButton>().unwrap().is_active());
            // one made for the highlights is offered, by its name (the pastor
            // had to type his series' colour twice)
            let p = colour_picker("#8E44AD", &[("Romans series".into(), "#8e44ad".into())], |_| {});
            let there = crate::testutil::descendants(p.upcast_ref()).into_iter().filter_map(|w| w.downcast::<gtk::ToggleButton>().ok()).find(|b| b.tooltip_text().as_deref() == Some("Romans series")).unwrap();
            assert!(there.is_active() && !find_named(p.upcast_ref(), "study-own").unwrap().get_visible());
        });
    }
}
