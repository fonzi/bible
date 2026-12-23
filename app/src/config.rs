//! User settings, stored as JSON in ~/.config/bible-app/config.json.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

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

/// The highlight colours before 0.19: a palette still using one of these
/// for its own colour moves to the new one; colours a person chose stay.
const OLD_PALETTE: [(&str, &str); 6] =
    [("promises", "#f5c211"), ("christ", "#3584e4"), ("sin", "#e01b24"), ("commands", "#2ec27e"), ("prayer", "#9141ac"), ("history", "#e66100")];

/// Move the highlight colours left at the old defaults to the new ones.
pub fn update_palette(palette: &mut [HighlightColour]) {
    let new = default_palette();
    for c in palette.iter_mut() {
        let was_default = OLD_PALETTE.iter().any(|(id, hex)| *id == c.id && hex.eq_ignore_ascii_case(&c.hex));
        if let Some(n) = new.iter().find(|n| n.id == c.id).filter(|_| was_default) {
            c.hex = n.hex.clone();
        }
    }
}

pub fn default_palette() -> Vec<HighlightColour> {
    [
        // chosen to stay apart for every kind of colour blindness (Okabe-Ito
        // and Paul Tol's sets); the test in config checks it
        ("promises", "Promises", "#f0e442"),
        ("christ", "Christ", "#0077bb"),
        ("sin", "Sin and judgement", "#cc3311"),
        ("commands", "Commands", "#66ccee"),
        ("prayer", "Prayer", "#cc79a7"),
        ("history", "History", "#ee6677"),
    ]
    .iter()
    .map(|(id, n, h)| HighlightColour {
        id: id.to_string(),
        name: n.to_string(),
        hex: h.to_string(),
    })
    .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// "system", "light" or "dark"
    pub style: String,
    pub text_size: f64,
    pub red_letters: bool,
    pub verse_numbers: bool,
    pub show_apocrypha: bool,
    pub feature_tips: bool,
    /// the reading trail's chips under the header
    pub show_trail: bool,
    /// the side panel moves with the verse you're reading
    pub follow_verse: bool,
    /// a right click on a verse shows its cross-references in the side panel
    pub right_click_panel: bool,
    pub notes_dir: PathBuf,
    pub obsidian_links: bool,
    pub tradition: String,
    pub legal_notice: bool,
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
    pub bible: String,
    pub parallel: String,
    pub commentary: String,
    pub book: String,
    pub chapter: u16,
    pub dismissed_tips: Vec<String>,
    /// "devotional" or "off"
    pub daily_card: String,
    pub devotional: String,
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
    /// the reading plan being followed
    pub plan: Option<bible_core::plans::PlanState>,
    /// the section last read in each church fathers volume
    pub fathers_place: std::collections::BTreeMap<String, usize>,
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
            verse_numbers: true,
            show_apocrypha: false,
            feature_tips: true,
            show_trail: true,
            follow_verse: true,
            right_click_panel: true,
            notes_dir: notes,
            obsidian_links: true,
            tradition: "Western".into(),
            legal_notice: true,
            // the desktop's accent, as GNOME apps use; the church year is a choice
            accent: "system".into(),
            fathers_place: Default::default(),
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
            bible: String::new(),
            parallel: String::new(),
            commentary: String::new(),
            book: "John".into(),
            chapter: 1,
            dismissed_tips: vec![],
            daily_card: "devotional".into(),
            plan: None,
            daily_passage: true,
            fasting: false,
            vintage: false,
            splash: false,
            splash_style: "minimal".into(),
            loader: "cross".into(),
            startup_sound: "off".into(),
            defaults_version: DEFAULTS_VERSION,
            bookmarks: vec![],
            devotional: String::new(),
        }
    }
}

const DEFAULTS_VERSION: u32 = 2;

fn path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("bible-app")
        .join("config.json")
}

impl Config {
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
                added: chrono::Local::now().format("%Y-%m-%d").to_string(),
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
        let mut c: Config = std::fs::read_to_string(path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        if c.defaults_version < 1 {
            // the legal notice is opt-out: earlier versions turned it off with one click
            c.legal_notice = true;
        }
        if c.defaults_version < 2 {
            update_palette(&mut c.palette);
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
            let tmp = p.with_extension("json.tmp");
            if std::fs::write(&tmp, s).is_ok() {
                let _ = std::fs::rename(tmp, p);
            }
        }
    }

    pub fn colour(&self, id: &str) -> Option<&HighlightColour> {
        self.palette.iter().find(|c| c.id == id)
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

    #[test]
    fn the_highlight_colours_stay_apart_for_every_kind_of_colour_blindness() {
        let new: Vec<_> = super::default_palette().iter().map(|c| rgb_of(&c.hex)).collect();
        let old: Vec<_> = super::OLD_PALETTE.iter().map(|(_, h)| rgb_of(h)).collect();
        assert!(least_apart(&old) < 15.0, "the old colours ran together: {:.1}", least_apart(&old));
        assert!(least_apart(&new) >= 20.0, "every pair, as anyone sees them: {:.1}", least_apart(&new));
    }

    #[test]
    fn highlights_left_at_the_old_colours_move_and_chosen_ones_stay() {
        let mut p = super::default_palette();
        p[0].hex = "#F5C211".into(); // the old promises colour
        p[2].hex = "#123456".into(); // chosen by hand
        p[3].hex = "#f5c211".into(); // the old promises colour, but for commands: chosen
        super::update_palette(&mut p);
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
}
