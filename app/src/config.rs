//! User settings, stored as JSON in config.json, in this computer's folder
//! (`folder.rs`).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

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
    /// everything couldn't be moved into one folder, and it was left: "drive"
    /// till the drive is there, "ask" till it's asked for in Preferences
    pub move_later: String,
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
        let notes = crate::folder::notes();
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
            move_later: String::new(),
            devotional: String::new(),
            devotional_wanted: String::new(),
        }
    }
}

const DEFAULTS_VERSION: u32 = 4;

fn path() -> PathBuf {
    crate::folder::settings().join("config.json")
}

/// The settings as this version last wrote them. 0.25 opened in between writes
/// only the ones it knows.
fn kept() -> PathBuf {
    path().with_file_name("config kept.json")
}

/// The settings that go with you to another computer: what you read and with
/// what, your colours, your choices.
pub const GO_WITH_YOU: &[&str] = &[
    "red_letters", "children", "children_at", "bar_off", "verse_numbers", "show_apocrypha", "feature_tips", "show_trail", "right_click_panel",
    "obsidian_links", "note_marks", "tradition", "legal_notice", "read_aloud", "use_recordings", "narrated", "voiced", "feast_greeting",
    "reading_begun", "language", "sources", "palette", "colour_set", "bible", "parallel", "side_by_side", "beside_more", "beside_under",
    "beside_marks", "commentary", "folds", "book", "chapter", "verse", "dismissed_tips", "daily_card", "devotional", "today_off",
    "daily_passage", "fasting", "vintage", "splash", "splash_style", "loader", "plan", "fathers_place", "journeys", "ways", "bookmarks",
];

/// Those that stay with the computer: its screen, its voices, its windows, what
/// it may do on the internet, and where things are on it.
#[cfg(test)]
pub const STAY_HERE: &[&str] = &[
    "style", "text_size", "accent", "friend", "friend_is", "friend_at", "side_panel", "side_panel_on", "notes_dir", "voice", "voice_lang",
    "speech_rate", "feast_seen", "tabs", "active_tab", "current_study", "welcomed", "record_actions", "check_updates", "offline",
    "update_checked", "startup_sound", "defaults_version", "devotional_wanted", "sync", "computer", "machine", "sync_writes", "move_later",
];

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
        let read = |p: &std::path::Path| std::fs::read(p).ok().map(|b| String::from_utf8_lossy(&b).into_owned());
        let text = read(&p);
        // before anything is saved over it, keep a file we can't read whole
        if text.as_deref().is_some_and(|t| serde_json::from_str::<Config>(t).is_err()) {
            let _ = std::fs::copy(&p, p.with_extension("json.bad"));
        }
        let text = text.map(|t| match read(&kept()) {
            Some(k) => Config::filled(t, &k),
            None => t,
        });
        let mut c = Config::from_text(text);
        // notes, highlights and studies go where they stay
        if crate::folder::forgets(&c.notes_dir) {
            c.notes_dir = crate::folder::own_notes();
        }
        c
    }

    /// Settings 0.25 wrote, with the newer ones it doesn't know as they were.
    fn filled(text: String, kept: &str) -> String {
        use serde_json::Value;
        let (Ok(Value::Object(mut now)), Ok(Value::Object(was))) = (serde_json::from_str(&text), serde_json::from_str(kept)) else { return text };
        let v = |m: &serde_json::Map<String, Value>| m.get("defaults_version").and_then(Value::as_u64).unwrap_or(0);
        if v(&now) >= v(&was) {
            return text;
        }
        now.insert("defaults_version".into(), v(&was).into());
        for (k, x) in was {
            now.entry(k).or_insert(x);
        }
        Value::Object(now).to_string()
    }

    /// What a new computer starts with: another's settings, without those that
    /// stay there. `notes` is the folder here.
    pub fn going_with_you(text: &str, notes: &std::path::Path) -> Option<String> {
        serde_json::from_str::<serde_json::Value>(text).ok()?;
        let mut c = Config { notes_dir: notes.into(), ..Config::default() };
        c.take_along(text);
        serde_json::to_string_pretty(&c).ok()
    }

    /// Takes the settings that go with you from another computer's file.
    pub fn take_along(&mut self, text: &str) {
        let of = |c: &Config| match serde_json::to_value(c) {
            Ok(serde_json::Value::Object(m)) => m,
            _ => Default::default(),
        };
        let (theirs, mut c) = (of(&Config::from_text(Some(text.into()))), of(self));
        for k in GO_WITH_YOU {
            if let Some(v) = theirs.get(*k) {
                c.insert(k.to_string(), v.clone());
            }
        }
        if let Ok(n) = serde_json::from_value(serde_json::Value::Object(c)) {
            *self = Config { was_version: self.was_version, ..n };
        }
    }

    /// Takes the bookmarks, the plan and the ticks another computer's file has
    /// and this one doesn't.
    pub fn add_from(&mut self, text: &str) {
        let o = Config::from_text(Some(text.into()));
        for b in o.bookmarks {
            if !self.is_bookmarked(&b.osis) {
                self.bookmarks.push(b);
            }
        }
        for c in o.palette {
            if !self.palette.iter().any(|m| m.id == c.id) {
                self.palette.push(c);
            }
        }
        self.plan = self.plan.take().or(o.plan);
        for (k, v) in o.journeys {
            self.journeys.entry(k).or_insert(v);
        }
        for (k, v) in o.ways {
            self.ways.entry(k).or_insert(v);
        }
        for (k, v) in o.fathers_place {
            self.fathers_place.entry(k).or_insert(v);
        }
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
            // the pages it had already need no introduction
            c.dismissed_tips.extend(["timeline", "books", "search", "studies", "library"].map(|p| format!("met-{p}")));
        }
        c.was_version = existed.then_some(c.defaults_version);
        if had_panel {
            c.side_panel = true;
        }
        c.defaults_version = DEFAULTS_VERSION;
        c
    }

    pub fn save(&self) {
        let p = path();
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        if let Ok(s) = serde_json::to_string_pretty(self) {
            for p in [p, kept()] {
                let tmp = p.with_extension("json.tmp");
                if std::fs::write(&tmp, &s).is_ok() {
                    crate::log::only_mine(&tmp);
                    let _ = std::fs::rename(tmp, p);
                }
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

    fn names(c: &Config) -> std::collections::BTreeSet<String> {
        serde_json::to_value(c).unwrap().as_object().unwrap().keys().cloned().collect()
    }

    /// A new setting has to be thought about: does it go with you to another
    /// computer, or stay on this one?
    #[test]
    fn every_setting_goes_with_you_or_stays_here() {
        crate::testutil::isolate();
        let all = names(&Config::default());
        for k in &all {
            let n = [GO_WITH_YOU, STAY_HERE].iter().flat_map(|l| l.iter()).filter(|x| *x == k).count();
            assert_eq!(n, 1, "“{k}” belongs in GO_WITH_YOU or in STAY_HERE, and in one of them");
        }
        assert!(GO_WITH_YOU.iter().chain(STAY_HERE).all(|k| all.contains(*k)), "one that's no longer a setting");
    }

    /// 0.25's settings, every one changed from how it comes.
    fn file_of_0_25() -> serde_json::Value {
        serde_json::from_str(include_str!("config/0.25.json")).unwrap()
    }

    /// As 0.25 reads a file: what it knows, and nothing of a kind it can't take.
    fn as_0_25_reads(new: &serde_json::Value) -> serde_json::Value {
        fn kind(a: &serde_json::Value, b: &serde_json::Value, at: &str) {
            use serde_json::Value::*;
            match (a, b) {
                (Object(a), Object(b)) => b.iter().for_each(|(k, b)| if let Some(a) = a.get(k) { kind(a, b, &format!("{at}.{k}")) }),
                (Array(a), Array(b)) => a.iter().zip(b).for_each(|(a, b)| kind(a, b, at)),
                // (one that may not be there)
                (_, Null) if at == "settings.plan" => {}
                (Number(a), Number(b)) => assert!(a.is_f64() || !b.is_f64(), "{at}"),
                _ => assert_eq!(std::mem::discriminant(a), std::mem::discriminant(b), "0.25 can't read {at}: {b}"),
            }
        }
        let was = file_of_0_25();
        let known: serde_json::Map<_, _> = new.as_object().unwrap().iter().filter(|(k, _)| was.get(k).is_some()).map(|(k, v)| (k.clone(), v.clone())).collect();
        let known = serde_json::Value::Object(known);
        kind(&was, &known, "settings");
        known
    }

    #[test]
    fn every_setting_of_0_25_is_read_here_and_every_one_goes_back() {
        crate::testutil::isolate();
        let was = file_of_0_25();
        // (the file names every setting 0.25 had that's still one)
        let new_since = ["beside_more", "beside_under", "beside_marks", "voice_lang", "ways", "sync", "computer", "machine", "sync_writes", "move_later"];
        for k in names(&Config::default()).iter().filter(|k| !new_since.contains(&k.as_str())) {
            assert!(was.get(k).is_some(), "config/0.25.json doesn't have “{k}”");
        }
        let plain = serde_json::to_value(Config::default()).unwrap();
        for (k, v) in was.as_object().unwrap().iter().filter(|(k, _)| k.as_str() != "follow_verse") {
            assert!(plain.get(k).is_some_and(|p| p != v) || k == "colour_set", "“{k}” is as it comes: that proves nothing");
        }
        let c = Config::from_text(Some(was.to_string()));
        assert_eq!(c.was_version, Some(3));
        let back = as_0_25_reads(&serde_json::to_value(&c).unwrap());
        for (k, v) in was.as_object().unwrap() {
            match k.as_str() {
                // gone since; the rainbow is how it comes again; the file's own number
                "follow_verse" | "colour_set" | "palette" | "defaults_version" => {}
                // the pages it had are known already
                "dismissed_tips" => assert!(v.as_array().unwrap().iter().all(|t| back[k].as_array().unwrap().contains(t)), "{k}"),
                _ => assert_eq!(back.get(k), Some(v), "{k}"),
            }
        }
        // the palette: its names and those chosen by hand, and the rest in the rainbow's
        assert_eq!(c.colour("own-123456").unwrap().hex, "#123456");
        assert!(c.palette.iter().any(|p| p.id == "promises" && p.name == "Promises of God" && p.hex == "#f5c211"), "{:?}", c.palette);
    }

    /// 0.25 opened in between writes only what it knows. What's new since is as
    /// it was, and the rainbow isn't brought back a second time.
    #[test]
    fn the_settings_0_25_doesn_t_know_outlast_it() {
        crate::testutil::isolate();
        let mut c = Config { chapter: 3, beside_more: vec!["ASV".into()], computer: "desk-1".into(), sync_writes: 7, sync: false, ..Config::default() };
        c.colour_set = crate::colours::SAFE.into();
        crate::colours::switch_palette(&mut c.palette, false);
        c.ways.insert("Paul".into(), vec!["Acts.13.4".into()]);
        let kept = serde_json::to_string(&c).unwrap();
        let mut old = as_0_25_reads(&serde_json::to_value(&c).unwrap());
        old["chapter"] = 9.into();
        old["defaults_version"] = 3.into();
        let n = Config::from_text(Some(Config::filled(old.to_string(), &kept)));
        assert_eq!((n.chapter, n.beside_more.len(), n.computer.as_str(), n.sync_writes, n.sync), (9, 1, "desk-1", 7, false));
        assert_eq!((n.colour_set.as_str(), &n.palette, n.was_version), (crate::colours::SAFE, &c.palette, Some(4)));
        assert_eq!(n.ways, c.ways);
        // this version's own file is taken as it is
        let own = Config { chapter: 5, sync: true, ..c.clone() };
        assert!(Config::from_text(Some(Config::filled(serde_json::to_string(&own).unwrap(), &kept))).sync);
    }

    #[test]
    fn a_new_computer_gets_what_goes_with_you() {
        crate::testutil::isolate();
        let text = Config::going_with_you(&file_of_0_25().to_string(), std::path::Path::new("/here/Bible Notes")).unwrap();
        let (c, plain, was) = (serde_json::from_str::<serde_json::Value>(&text).unwrap(), serde_json::to_value(Config::default()).unwrap(), file_of_0_25());
        for k in STAY_HERE.iter().filter(|k| **k != "notes_dir") {
            assert_eq!(c[k], plain[k], "{k} stays");
        }
        for k in GO_WITH_YOU.iter().filter(|k| was.get(**k).is_some() && !["palette", "colour_set", "dismissed_tips"].contains(*k)) {
            assert_eq!(c[k], was[k], "{k} goes along");
        }
        assert_eq!(c["notes_dir"], "/here/Bible Notes");
        // and where there are settings already, only what's missing is added
        let mut here = Config { bible: "ASV".into(), ..Config::default() };
        here.toggle_bookmark("Gen.1.1");
        here.add_from(&file_of_0_25().to_string());
        assert_eq!((here.bible.as_str(), here.bookmarks.len()), ("ASV", 2));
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
