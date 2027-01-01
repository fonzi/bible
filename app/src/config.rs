//! User settings, stored as JSON in ~/.config/bible-app/config.json.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// A journey as you left it: its first and last chapter, and the stops
/// ("13:4 Seleucia").
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Kept {
    pub from: u16,
    pub to: u16,
    pub stops: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SourceCfg {
    pub name: String,
    pub url: String,
    pub enabled: bool,
    #[serde(default)]
    pub custom: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HighlightColour {
    pub id: String,
    pub name: String,
    pub hex: String,
}

/// What the id of a highlight colour of your own starts with; its code follows.
const OWN: &str = "own-";

impl HighlightColour {
    pub fn is_own(&self) -> bool {
        self.id.starts_with(OWN)
    }
}

pub fn default_palette() -> Vec<HighlightColour> {
    // the bright ones (the owner, 1 January 2027: "a rainbow by default");
    // Preferences has a set that stays apart for every kind of colour blindness
    // named for what they look like: what they stand for is yours to say
    let names = crate::colours::NAMES.map(|n| n.1);
    crate::colours::HIGHLIGHTS
        .iter()
        .zip(names)
        .map(|((id, _, hex), n)| HighlightColour { id: id.to_string(), name: n.to_string(), hex: hex.to_string() })
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// "system", "light" or "dark"
    pub style: String,
    pub text_size: f64,
    pub red_letters: bool,
    /// a little friend over the app: there or not, which, and where (parts of
    /// the window, 0 to 1)
    pub friend: bool,
    pub friend_is: String,
    pub friend_at: (f64, f64),
    /// the children's page, in the sidebar
    pub children: bool,
    /// where their Bible is: book and chapter
    pub children_at: (String, u16),
    /// what the bar at the bottom doesn't tell (`statusbar::PARTS`)
    pub bar_off: Vec<String>,
    pub verse_numbers: bool,
    pub show_apocrypha: bool,
    pub feature_tips: bool,
    /// the reading trail's chips under the header
    pub show_trail: bool,
    /// a right click on a verse shows its cross-references in the side panel
    pub right_click_panel: bool,
    /// the side panel was open when you left
    pub side_panel: bool,
    /// and what it was on: "notes", "xrefs"
    pub side_panel_on: String,
    pub notes_dir: PathBuf,
    pub obsidian_links: bool,
    /// the note editors show the Markdown marks (faded); off, they show
    /// only on the line being edited
    pub note_marks: bool,
    pub tradition: String,
    pub legal_notice: bool,
    /// a button in the player reads any translation aloud
    pub read_aloud: bool,
    /// a speech-dispatcher voice by name; empty: the text's language picks
    pub voice: String,
    /// the language that voice speaks: other languages keep their own
    pub voice_lang: String,
    /// -100 (slowest) to 100 (fastest)
    pub speech_rate: i32,
    /// a recording plays instead of the voice where there is one
    pub use_recordings: bool,
    /// play a recording even beside another version than it reads
    pub narrated: bool,
    /// the computer's voice reads, also where a recording could
    pub voiced: bool,
    /// a greeting on the first open of Christmas Eve and Day
    pub feast_greeting: bool,
    /// the day the feast greeting last showed (YYYY-MM-DD)
    pub feast_seen: String,
    /// the reader's tabs, and which one is in front (none: just the one)
    pub tabs: Vec<crate::tabs::Tab>,
    pub active_tab: usize,
    /// the study the tabs belong to, by name ("": none)
    pub current_study: String,
    /// the welcome has been seen (it shows on a new install's first open)
    pub welcomed: bool,
    /// keep what was pressed and opened in the log, for problem reports
    #[serde(default = "yes")]
    pub record_actions: bool,
    /// the Bible has been opened at least once ("Pick up where you left off");
    /// true for settings from before this was kept
    #[serde(default = "yes")]
    pub reading_begun: bool,
    /// look for a new version once a day
    pub check_updates: bool,
    /// never touch the network (the internet kill switch)
    pub offline: bool,
    /// interface language: "" follows the desktop, else a code like "es"
    pub language: String,
    /// the day updates were last checked (YYYY-MM-DD)
    pub update_checked: String,
    pub sources: Vec<SourceCfg>,
    pub palette: Vec<HighlightColour>,
    /// "classic" (the rainbow, the default) or "safe" (easier to tell apart)
    pub colour_set: String,
    pub bible: String,
    pub parallel: String,
    /// a second Bible shown beside it (each tab keeps its own)
    pub side_by_side: bool,
    /// and more after it, how they stand, and whether what differs is marked
    pub beside_more: Vec<String>,
    pub beside_under: bool,
    pub beside_marks: bool,
    pub commentary: String,
    /// headings folded, or opened, other than they start: "family", "easton"
    pub folds: Vec<String>,
    pub book: String,
    pub chapter: u16,
    /// the verse at the top of the page when you left it (0: the chapter's top)
    pub verse: u16,
    pub dismissed_tips: Vec<String>,
    /// "devotional" or "off"
    pub daily_card: String,
    pub devotional: String,
    /// cards of Today that are switched off (the passage, the devotional and
    /// the fasting calendar keep the settings they had before all could be)
    pub today_off: Vec<String>,
    /// built-in passage of the day on Today
    pub daily_passage: bool,
    /// fasting calendar on Today (opt in)
    pub fasting: bool,
    /// classic typography: decorated initials, old-style type, on the normal page (opt in)
    pub vintage: bool,
    /// splash screen at start (opt in) and its style
    pub splash: bool,
    pub splash_style: String,
    /// loading animation: an id from loader::STYLES
    pub loader: String,
    /// accent colour: "season" (follows the liturgical colour of the day),
    /// "system" (the desktop's), or one of theme::ACCENTS
    pub accent: String,
    /// a short hymn when the app opens (opt in): an id from sounds::SOUNDS
    pub startup_sound: String,
    /// bumped when a default must be applied again to existing configs; a
    /// file without it predates them all
    #[serde(default)]
    pub defaults_version: u32,
    /// what that was in the file just read: none for a new install
    #[serde(skip)]
    pub was_version: Option<u32>,
    /// the reading plan being followed
    pub plan: Option<bible_core::plans::PlanState>,
    /// the section last read in each church fathers volume
    pub fathers_place: std::collections::BTreeMap<String, usize>,
    /// Places in Order: each book's chapters and the stops ticked in it
    pub journeys: std::collections::BTreeMap<String, Kept>,
    /// the stops you ticked for someone followed on the map
    pub ways: std::collections::BTreeMap<String, Vec<String>>,
    /// the devotional picked in the first setup, till it's here: its title
    pub devotional_wanted: String,
    /// bookmarks, plan and place are kept in the notes folder too, for your
    /// other computers (`sync.rs`)
    #[serde(default = "yes")]
    pub sync: bool,
    /// what this computer's file is called there
    pub computer: String,
    /// which computer that was, and how many times its file's been written
    pub machine: String,
    pub sync_writes: u64,
    /// bookmarked verses, "John.3.16", with their tags
    pub bookmarks: Vec<Bookmark>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Bookmark {
    pub osis: String,
    pub tags: Vec<String>,
    /// "2026-11-16"
    pub added: String,
}

fn yes() -> bool {
    true
}

impl Default for Config {
    fn default() -> Self {
        let notes = dirs::document_dir()
            .or_else(|| dirs::home_dir().map(|h| h.join("Documents")))
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Bible Notes");
        Config {
            style: "system".into(),
            text_size: 15.0,
            red_letters: true,
            bar_off: vec![],
            friend: false,
            friend_is: "raven".into(),
            friend_at: (0.985, 0.94),
            children: false,
            children_at: ("Gen".into(), 1),
            verse_numbers: true,
            show_apocrypha: false,
            feature_tips: true,
            show_trail: true,
            right_click_panel: false,
            side_panel: false,
            side_panel_on: String::new(),
            notes_dir: notes,
            obsidian_links: true,
            note_marks: true,
            tradition: "Western".into(),
            legal_notice: true,
            welcomed: false,
            reading_begun: false,
            record_actions: true,
            tabs: vec![],
            active_tab: 0,
            current_study: String::new(),
            feast_greeting: true,
            feast_seen: String::new(),
            read_aloud: true,
            voice: String::new(),
            voice_lang: String::new(),
            speech_rate: 0,
            use_recordings: true,
            narrated: false,
            voiced: false,
            // the desktop's accent, as GNOME apps use; the church year is a choice
            accent: "system".into(),
            fathers_place: Default::default(),
            journeys: Default::default(),
            ways: Default::default(),
            verse: 0,
            check_updates: true,
            offline: false,
            language: String::new(),
            update_checked: String::new(),
            sources: bible_sword::install::default_sources()
                .into_iter()
                .map(|s| SourceCfg {
                    name: s.name,
                    url: s.url,
                    enabled: s.enabled,
                    custom: false,
                })
                .collect(),
            palette: default_palette(),
            colour_set: crate::colours::CLASSIC_SET.into(),
            bible: String::new(),
            parallel: String::new(),
            side_by_side: false,
            beside_more: vec![],
            beside_under: false,
            beside_marks: false,
            commentary: String::new(),
            folds: vec![],
            book: "John".into(),
            chapter: 1,
            dismissed_tips: vec![],
            daily_card: "devotional".into(),
            today_off: vec![],
            plan: None,
            daily_passage: true,
            fasting: false,
            vintage: false,
            splash: false,
            splash_style: "minimal".into(),
            loader: "cross".into(),
            startup_sound: "off".into(),
            defaults_version: DEFAULTS_VERSION,
            was_version: None,
            bookmarks: vec![],
            sync: true,
            computer: String::new(),
            machine: String::new(),
            sync_writes: 0,
            devotional: String::new(),
            devotional_wanted: String::new(),
        }
    }
}

const DEFAULTS_VERSION: u32 = 4;

fn path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("bible-app")
        .join("config.json")
}

/// Whether what's written in this folder of a sandbox is there next time:
/// it's on something mounted from the computer, not on the sandbox's own
/// disk, which is made in memory each time. `mounts` is /proc/self/mountinfo.
fn stays(dir: &Path, mounts: &str) -> bool {
    // (/home can be a link to /var/home; the folder itself may not be there yet)
    let real = dir.ancestors().find_map(|a| Some(a.canonicalize().ok()?.join(dir.strip_prefix(a).ok()?))).unwrap_or_else(|| dir.into());
    let on = mounts
        .lines()
        .filter_map(|l| {
            let (left, right) = l.split_once(" - ")?;
            let at = left.split(' ').nth(4)?.replace("\\040", " ").replace("\\011", "\t").replace("\\134", "\\");
            Some((PathBuf::from(at), right.split(' ').next()?.to_string()))
        })
        .filter(|(at, _)| real.starts_with(at))
        // the innermost; of two at one place, the one on top
        .max_by_key(|(at, _)| at.components().count());
    on.is_none_or(|(_, kind)| kind != "tmpfs")
}

/// A card on Today, as Preferences lists it.
pub struct TodayCard {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
}

const fn today_card(id: &'static str, name: &'static str, about: &'static str) -> TodayCard {
    TodayCard { id, name, about }
}

pub const TODAY_CARDS: [TodayCard; 9] = [
    today_card("year", "Church year", "The day, its colour in church, and the feasts coming up"),
    today_card("reading", "Pick up where you left off", "The passage you were reading"),
    today_card("happening", "What’s happening", "When and where your chapter takes place"),
    today_card("passage", "Passage of the day", "From your own Bible, nothing to download"),
    today_card("plan", "Reading plan", "Today’s reading, once you’ve chosen a plan"),
    today_card("devotional", "Daily devotional", "Today’s entry from a devotional you’ve downloaded"),
    today_card("fasting", "Fasting calendar", "Fast and abstinence days for your tradition, with a month view"),
    today_card("history", "Church history", "What happened on this day"),
    today_card("have", "What you have", "How many Bibles and commentaries, at the bottom"),
];

impl Config {
    /// Where a Bible isn't allowed is still to be said before a download.
    pub fn warns(&self) -> bool {
        self.legal_notice && !self.dismissed_tips.iter().any(|t| t == "legal")
    }

    /// It's been read: Preferences can bring it back.
    pub fn warned(&mut self) {
        if self.warns() {
            self.dismissed_tips.push("legal".into());
        }
    }

    /// Whether a card of Today is switched on.
    pub fn shows(&self, card: &str) -> bool {
        match card {
            "passage" => self.daily_passage,
            "devotional" => self.daily_card != "off",
            "fasting" => self.fasting,
            c => !self.today_off.iter().any(|x| x == c),
        }
    }

    pub fn set_shows(&mut self, card: &str, on: bool) {
        match card {
            "passage" => self.daily_passage = on,
            "devotional" => self.daily_card = if on { "devotional" } else { "off" }.into(),
            "fasting" => self.fasting = on,
            c => {
                self.today_off.retain(|x| x != c);
                if !on {
                    self.today_off.push(c.into());
                }
            }
        }
    }

    pub fn is_bookmarked(&self, osis: &str) -> bool {
        self.bookmarks.iter().any(|b| b.osis == osis)
    }

    /// Add or remove a bookmark; returns whether it is now bookmarked.
    pub fn toggle_bookmark(&mut self, osis: &str) -> bool {
        if self.is_bookmarked(osis) {
            self.bookmarks.retain(|b| b.osis != osis);
            false
        } else {
            self.bookmarks.push(Bookmark {
                osis: osis.to_string(),
                tags: vec![],
                added: crate::clock::today().format("%Y-%m-%d").to_string(),
            });
            true
        }
    }

    /// Mark a day of the current reading plan finished or not.
    pub fn set_plan_day(&mut self, day: usize, done: bool) {
        let Some(p) = self.plan.as_mut() else { return };
        p.done.retain(|d| *d as usize != day);
        if done {
            p.done.push(day as u16);
            p.done.sort();
        }
    }

    pub fn load() -> Config {
        let p = path();
        let text = std::fs::read(&p).ok().map(|b| String::from_utf8_lossy(&b).into_owned());
        // before anything is saved over it, keep a file we can't read whole
        if text.as_deref().is_some_and(|t| serde_json::from_str::<Config>(t).is_err()) {
            let _ = std::fs::copy(&p, p.with_extension("json.bad"));
        }
        let mut c = Config::from_text(text);
        if Path::new("/.flatpak-info").exists() {
            c.keep_notes_for_good(&std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default());
        }
        c
    }

    /// What can be read of a damaged settings file: each setting (and each
    /// bookmark, tab or source) that makes sense, without the ones that don't.
    fn salvage(text: &str) -> Option<Config> {
        use serde_json::{Map, Value};
        let Value::Object(all) = serde_json::from_str(text).ok()? else { return None };
        let fits = |k: &str, v: &Value| {
            let one: Map<String, Value> = [(k.to_string(), v.clone())].into_iter().collect();
            serde_json::from_value::<Config>(Value::Object(one)).is_ok()
        };
        let good = all
            .into_iter()
            .filter_map(|(k, v)| {
                if fits(&k, &v) {
                    return Some((k, v));
                }
                let Value::Array(items) = v else { return None };
                let items = items.into_iter().filter(|i| fits(&k, &Value::Array(vec![i.clone()]))).collect();
                Some((k, Value::Array(items))).filter(|(k, v)| fits(k, v))
            })
            .collect();
        serde_json::from_value(Value::Object(good)).ok()
    }

    /// The settings in a config file's text, or a new install's with none.
    fn from_text(text: Option<String>) -> Config {
        let existed = text.is_some();
        // it used to open by itself: for someone used to that, it still does
        let had_panel = text.as_ref().is_some_and(|t| !t.contains("\"side_panel\""));
        let mut c: Config = text.and_then(|s| serde_json::from_str(&s).ok().or_else(|| Config::salvage(&s))).unwrap_or_default();
        if existed && c.defaults_version < 3 {
            // the welcome is for new installs, not for people already using it
            c.welcomed = true;
        }
        if c.defaults_version < 1 {
            // the legal notice is opt-out: earlier versions turned it off with one click
            c.legal_notice = true;
        }
        if existed && c.defaults_version < 4 {
            // the rainbow is how it comes; what 0.19 to 0.25 had is a switch in
            // Preferences, and the page after an upgrade says so
            c.colour_set = crate::colours::CLASSIC_SET.into();
            crate::colours::switch_palette(&mut c.palette, true);
        }
        c.was_version = existed.then_some(c.defaults_version);
        if had_panel {
            c.side_panel = true;
        }
        c.defaults_version = DEFAULTS_VERSION;
        c
    }

    /// Notes, highlights and studies go where they stay. In a Flatpak a folder
    /// that isn't shared with the computer can be written to all the same, and
    /// is gone when the app closes: then they go in the app's own folder.
    fn keep_notes_for_good(&mut self, mounts: &str) {
        if !stays(&self.notes_dir, mounts) {
            if let Some(d) = dirs::data_dir() {
                self.notes_dir = d.join("Bible Notes");
            }
        }
    }

    pub fn save(&self) {
        let p = path();
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let tmp = p.with_extension("json.tmp");
            if std::fs::write(&tmp, s).is_ok() {
                crate::log::only_mine(&tmp);
                let _ = std::fs::rename(tmp, p);
            }
        }
    }

    /// The highlight colour with this id. One of your own carries its code in
    /// its id, so notes from another computer show in it here too.
    pub fn colour(&self, id: &str) -> Option<HighlightColour> {
        self.palette.iter().find(|c| c.id == id).cloned().or_else(|| {
            let hex = crate::theme::parse_hex(id.strip_prefix(OWN)?.get(..6)?)?;
            Some(HighlightColour { id: id.to_string(), name: hex.to_uppercase(), hex })
        })
    }

    /// The colours a verse's menu offers: the usual ones, and the last six
    /// of your own.
    pub fn menu_palette(&self) -> Vec<HighlightColour> {
        let (own, mut usual): (Vec<_>, Vec<_>) = self.palette.iter().cloned().partition(HighlightColour::is_own);
        usual.extend(own.iter().skip(own.len().saturating_sub(6)).cloned());
        usual
    }

    /// Your own highlight colours a menu offers, by name and code.
    pub fn made_colours(&self) -> Vec<(String, String)> {
        self.menu_palette().into_iter().filter(HighlightColour::is_own).map(|c| (c.name, c.hex)).collect()
    }

    /// The id of a colour of your own, kept with the others if it's new.
    pub fn own_colour(&mut self, hex: &str) -> String {
        if let Some(c) = self.palette.iter().find(|c| c.hex.eq_ignore_ascii_case(hex)) {
            return c.id.clone();
        }
        // (no # in it: that starts a comment in a note's front matter)
        let base = format!("{OWN}{}", hex.trim_start_matches('#').to_lowercase());
        let mut id = base.clone();
        let mut n = 2;
        while self.palette.iter().any(|c| c.id == id) {
            id = format!("{base}-{n}");
            n += 1;
        }
        self.palette.push(HighlightColour { id: id.clone(), name: hex.to_uppercase(), hex: hex.to_lowercase() });
        id
    }

    /// Whether the bar at the bottom tells this (`statusbar::PARTS`).
    pub fn bar_shows(&self, part: &str) -> bool {
        !self.bar_off.iter().any(|p| p == part)
    }

    pub fn set_bar_shows(&mut self, part: &str, on: bool) {
        self.bar_off.retain(|p| p != part);
        if !on {
            self.bar_off.push(part.into());
        }
    }

    pub fn sources(&self) -> Vec<bible_sword::Source> {
        self.sources
            .iter()
            .filter(|s| s.enabled)
            .map(|s| bible_sword::Source {
                name: s.name.clone(),
                url: s.url.clone(),
                enabled: true,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::testutil::{least_apart, rgb_of};

    /// The folders of a Flatpak as Linux lists them, with and without
    /// Documents/Bible Notes shared.
    #[cfg(target_os = "linux")]
    fn sandbox(shared: bool) -> String {
        let mut m = String::from(
            "601 500 0:60 /newroot / rw,nosuid,nodev,relatime - tmpfs tmpfs rw,uid=1000\n\
             640 601 8:2 /home/ann/.var/app/io.github.fonzi.Bible /home/ann/.var/app/io.github.fonzi.Bible rw,relatime - ext4 /dev/sda2 rw\n\
             650 601 0:45 / /run/user/1000/doc rw,relatime - fuse.portal portal rw\n",
        );
        if shared {
            m += "660 601 8:2 /home/ann/Documents/Bible\\040Notes /home/ann/Documents/Bible\\040Notes rw,relatime - ext4 /dev/sda2 rw\n";
        }
        m
    }

    /// The owner, 29 December 2026: studies were gone each time the Flatpak
    /// was opened. So were notes and highlights: Documents wasn't shared.
    #[cfg(target_os = "linux")]
    #[test]
    fn notes_and_studies_are_never_put_where_a_flatpak_forgets_them() {
        crate::testutil::isolate();
        let notes = "/home/ann/Documents/Bible Notes";
        assert!(!stays(Path::new(notes), &sandbox(false)));
        assert!(stays(Path::new(notes), &sandbox(true)));
        assert!(!stays(Path::new("/home/ann/Documents/Bible Notes 2"), &sandbox(true)));
        for d in ["/home/ann/.var/app/io.github.fonzi.Bible/data/Bible Notes", "/run/user/1000/doc/3f2a/Notes"] {
            assert!(stays(Path::new(d), &sandbox(false)), "{d}");
        }
        let mut c = Config { notes_dir: notes.into(), ..Default::default() };
        c.keep_notes_for_good(&sandbox(true));
        assert_eq!(c.notes_dir, Path::new(notes), "shared: where they are");
        c.keep_notes_for_good(&sandbox(false));
        assert_eq!(c.notes_dir, dirs::data_dir().unwrap().join("Bible Notes"), "not shared: the app's own folder");
    }

    /// The Flatpak is given the folder the app keeps notes and studies in.
    #[test]
    fn the_flatpak_shares_the_notes_folder() {
        let m: serde_json::Value = serde_json::from_str(include_str!("../../packaging/flatpak/io.github.fonzi.Bible.json")).unwrap();
        let folder = Config::default().notes_dir.file_name().unwrap().to_string_lossy().into_owned();
        let want = format!("--filesystem=xdg-documents/{folder}:create");
        assert!(m["finish-args"].as_array().unwrap().iter().any(|a| a == want.as_str()), "{want}");
    }

    #[test]
    fn one_bad_setting_costs_only_itself() {
        let c = Config::from_text(Some(r#"{"chapter": -1, "text_size": 21.0, "notes_dir": "/data/My Notes", "bookmarks": [{"osis": "John.3.16", "tags": ["hope"]}, {"osis": 7}], "defaults_version": 3, "welcomed": true}"#.into()));
        assert_eq!((c.chapter, c.text_size, c.notes_dir), (1, 21.0, PathBuf::from("/data/My Notes")));
        assert_eq!(c.bookmarks.iter().map(|b| b.osis.as_str()).collect::<Vec<_>>(), ["John.3.16"]);
        assert!(c.welcomed && c.reading_begun, "not taken for a new install");
        let cut = Config::from_text(Some(r#"{"chapter": 3, "text_si"#.into()));
        assert_eq!(cut.chapter, Config::default().chapter, "nothing to read: the defaults");
    }

    #[test]
    fn the_highlight_colours_stay_apart_for_every_kind_of_colour_blindness() {
        // (those of the easier set, which is a switch in Preferences)
        let new: Vec<_> = crate::colours::HIGHLIGHTS.iter().map(|(_, h, _)| rgb_of(h)).collect();
        let old: Vec<_> = crate::colours::HIGHLIGHTS.iter().map(|(_, _, h)| rgb_of(h)).collect();
        assert!(least_apart(&old) < 15.0, "the old colours ran together: {:.1}", least_apart(&old));
        assert!(least_apart(&new) >= 20.0, "every pair, as anyone sees them: {:.1}", least_apart(&new));
    }

    #[test]
    fn highlights_left_at_the_old_colours_move_and_chosen_ones_stay() {
        let mut p = super::default_palette();
        p[0].hex = "#F5C211".into(); // the old promises colour
        p[2].hex = "#123456".into(); // chosen by hand
        p[3].hex = "#f5c211".into(); // the old promises colour, but for commands: chosen
        crate::colours::switch_palette(&mut p, false);
        assert_eq!(p[0].hex, "#f0e442");
        assert_eq!(p[2].hex, "#123456");
        assert_eq!(p[3].hex, "#f5c211");
        // a file from before the defaults were versioned gets them too
        let c: super::Config = serde_json::from_str(r##"{"palette":[{"id":"sin","name":"Sin","hex":"#e01b24"}]}"##).unwrap();
        assert_eq!(c.defaults_version, 0);
    }

    use super::*;

    fn with_plan() -> Config {
        Config {
            plan: Some(bible_core::plans::PlanState { id: "x".into(), start: "2026-01-01".into(), done: vec![] }),
            ..Config::default()
        }
    }

    #[test]
    fn the_welcome_is_for_new_installs_only() {
        assert!(!Config::from_text(None).welcomed, "a new install sees it");
        // a new install opens on the text alone; for someone here already
        // the side panel is as it was
        assert!(!Config::from_text(None).side_panel);
        assert!(Config::from_text(Some(r#"{"bible": "KJV", "defaults_version": 3}"#.into())).side_panel);
        let older = r#"{"bible": "KJV", "defaults_version": 2}"#;
        assert!(Config::from_text(Some(older.into())).welcomed, "someone already using the app doesn't");
        // once seen, it stays seen; not yet seen, it waits
        let mut c = Config::from_text(None);
        let saved = serde_json::to_string(&c).unwrap();
        assert!(!Config::from_text(Some(saved)).welcomed);
        c.welcomed = true;
        assert!(Config::from_text(Some(serde_json::to_string(&c).unwrap())).welcomed);
    }

    #[test]
    fn a_bookmark_toggles_on_and_off() {
        let mut c = Config::default();
        assert!(!c.is_bookmarked("John.3.16"));
        assert!(c.toggle_bookmark("John.3.16"));
        assert!(c.is_bookmarked("John.3.16"));
        assert_eq!(c.bookmarks.len(), 1);
        assert!(!c.toggle_bookmark("John.3.16"));
        assert!(!c.is_bookmarked("John.3.16"));
        assert!(c.bookmarks.is_empty());
    }

    #[test]
    fn a_new_bookmark_is_dated_today_with_no_tags() {
        let mut c = Config::default();
        c.toggle_bookmark("Ps.23.1");
        let b = &c.bookmarks[0];
        assert!(b.tags.is_empty());
        assert_eq!(b.added, chrono::Local::now().format("%Y-%m-%d").to_string());
    }

    #[test]
    fn bookmarks_are_kept_apart_by_verse() {
        let mut c = Config::default();
        c.toggle_bookmark("Gen.1.1");
        c.toggle_bookmark("Gen.1.2");
        c.toggle_bookmark("Gen.1.1");
        assert!(!c.is_bookmarked("Gen.1.1"));
        assert!(c.is_bookmarked("Gen.1.2"));
    }

    #[test]
    fn plan_days_stay_sorted_and_unique() {
        let mut c = with_plan();
        c.set_plan_day(5, true);
        c.set_plan_day(2, true);
        c.set_plan_day(5, true);
        assert_eq!(c.plan.as_ref().unwrap().done, [2, 5]);
    }

    #[test]
    fn a_plan_day_can_be_unmarked() {
        let mut c = with_plan();
        c.set_plan_day(3, true);
        c.set_plan_day(3, false);
        assert!(c.plan.as_ref().unwrap().done.is_empty());
    }

    #[test]
    fn marking_a_day_without_a_plan_does_nothing() {
        let mut c = Config { plan: None, ..Config::default() };
        c.set_plan_day(1, true);
        assert!(c.plan.is_none());
    }

    #[test]
    fn a_highlight_colour_of_your_own_is_kept_once_and_known_anywhere() {
        let mut c = Config::default();
        let usual = c.palette.len();
        let id = c.own_colour("#0F8B8D");
        assert_eq!(id, "own-0f8b8d");
        assert_eq!(c.own_colour("#0f8b8d"), id, "the same one again");
        assert_eq!(c.palette.len(), usual + 1);
        assert_eq!(c.own_colour(&c.palette[0].hex.clone()), "promises", "one of the usual ones");
        // changed to another code since: the first code makes a new one
        c.palette[usual].hex = "#ffffff".into();
        assert_eq!(c.own_colour("#0f8b8d"), "own-0f8b8d-2");
        // another computer, which never saw it
        let there = Config::default().colour("own-0f8b8d-2").unwrap();
        assert_eq!((there.hex.as_str(), there.name.as_str()), ("#0f8b8d", "#0F8B8D"));
        assert!(Config::default().colour("own-nonsense").is_none() && Config::default().colour("own-é8b8d1").is_none());
        for i in 0..9 {
            c.own_colour(&format!("#10101{i}"));
        }
        assert_eq!(c.menu_palette().len(), usual + 6);
        assert_eq!(c.menu_palette().last().unwrap().hex, "#101018");
    }

    /// The owner: "a rainbow by default and the easy colors should be off".
    #[test]
    fn the_rainbow_is_how_it_comes_and_the_easier_set_a_choice() {
        assert_eq!(Config::default().colour_set, "classic");
        assert_eq!(Config::default().palette[0].hex, "#f5c211");
        // someone on 0.25: the rainbow, once, and their own colour stays
        let old = Config::from_text(Some(r##"{"defaults_version": 3, "colour_set": "safe", "palette": [{"id": "christ", "name": "Blue", "hex": "#0077bb"}, {"id": "sin", "name": "Mine", "hex": "#123456"}]}"##.into()));
        assert_eq!((old.colour_set.as_str(), old.was_version), ("classic", Some(3)));
        assert_eq!(old.palette.iter().map(|c| c.hex.as_str()).collect::<Vec<_>>(), ["#3584e4", "#123456"]);
        // and who then picks the easier set keeps it
        let kept = Config::from_text(Some(r#"{"defaults_version": 4, "colour_set": "safe"}"#.into()));
        assert_eq!(kept.colour_set, "safe");
    }
}
