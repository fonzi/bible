//! How the app stands, in one JSON file: the settings that aren't as they come,
//! the page and the passage that are open, and the day. `bible-app --state
//! x.json` opens it just so, without touching your own settings; `bible-app
//! --save-state x.json` writes how yours is. The golden pictures
//! (tests/golden) are each a state and what it looks like.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct State {
    /// the page: "today", "bible", "library"… (the sidebar's ids)
    pub page: String,
    /// "John 3:16"
    #[serde(skip_serializing_if = "String::is_empty")]
    pub passage: String,
    /// 2026-04-05: as if it were that day
    #[serde(skip_serializing_if = "Option::is_none")]
    pub day: Option<String>,
    /// the settings that differ from a new install's
    pub settings: Map<String, Value>,
}

impl State {
    pub fn read(file: &Path) -> std::io::Result<State> {
        serde_json::from_str(&std::fs::read_to_string(file)?).map_err(std::io::Error::other)
    }

    pub fn day(&self) -> Option<chrono::NaiveDate> {
        self.day.as_deref().and_then(|d| d.parse().ok())
    }

    /// The settings of a new install, with this state's in them. One the app
    /// doesn't know, or can't read, is an error: it wouldn't be this state.
    pub fn config(&self) -> std::io::Result<crate::config::Config> {
        let plain = serde_json::to_value(crate::config::Config::default()).map_err(std::io::Error::other)?;
        let Value::Object(mut all) = plain else { return Err(std::io::Error::other("no settings")) };
        for (k, v) in &self.settings {
            if all.insert(k.clone(), v.clone()).is_none() {
                return Err(std::io::Error::other(format!("there's no setting “{k}”")));
            }
        }
        serde_json::from_value(Value::Object(all)).map_err(std::io::Error::other)
    }

    /// How these settings leave the app standing.
    pub fn of(c: &crate::config::Config) -> State {
        let map = |c: &crate::config::Config| match serde_json::to_value(c) {
            Ok(Value::Object(m)) => m,
            _ => Map::new(),
        };
        let (plain, mut mine) = (map(&crate::config::Config::default()), map(c));
        // what's this computer's own, and not how the app stands
        let own = ["notes_dir", "computer", "machine", "sync_writes"];
        mine.retain(|k, v| plain.get(k) != Some(v) && !own.contains(&k.as_str()));
        let passage = bible_core::Ref::new(&c.book, c.chapter.max(1), 0).to_string();
        State { page: "bible".into(), passage, day: None, settings: mine }
    }

    /// Opens the page and the passage, in a window that's built.
    pub fn show(&self, ctx: &std::rc::Rc<crate::ctx::Ctx>) {
        if let Some(r) = bible_core::refs::parse(&self.passage) {
            ctx.open_ref(&r);
        }
        if !self.page.is_empty() {
            ctx.go(&self.page);
        }
    }

    /// Puts it in a settings folder of its own, for this run alone.
    pub fn begin(&self) -> std::io::Result<()> {
        let mut c = self.config()?;
        let dir = std::env::temp_dir().join(format!("bible-state-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("bible-app"))?;
        // (its own folder first: nothing may be written to yours)
        std::env::set_var("XDG_CONFIG_HOME", &dir);
        // (and never to your notes, even if it was saved from your settings)
        c.notes_dir = dir.join("Bible Notes");
        c.sync = false;
        c.save();
        crate::clock::pretend(self.day());
        Ok(())
    }
}

/// The file given with an option, as "--state x.json" or "--state=x.json".
pub fn file_after(flag: &str, args: impl Iterator<Item = std::ffi::OsString>) -> Option<std::path::PathBuf> {
    let mut args = args.skip(1);
    while let Some(a) = args.next() {
        if a == flag {
            return args.next().map(Into::into);
        }
        if let Some(f) = a.to_str().and_then(|a| a.strip_prefix(flag)?.strip_prefix('=')) {
            return Some(f.into());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// QA, 0.26: "--state=x.json" opened, and wrote to, your own profile.
    #[test]
    fn the_file_is_read_whichever_way_it_s_given() {
        let of = |a: &[&str]| file_after("--state", a.iter().map(|a| a.into())).map(|p| p.display().to_string());
        assert_eq!(of(&["bible-app", "--state", "x.json"]).as_deref(), Some("x.json"));
        assert_eq!(of(&["bible-app", "--state=x.json"]).as_deref(), Some("x.json"));
        assert_eq!(of(&["bible-app", "--stated=x.json"]), None);
        assert_eq!(of(&["bible-app", "bible://John.3.16"]), None);
    }

    #[test]
    fn a_state_saved_from_your_settings_has_nothing_of_this_computer_s() {
        let c = crate::config::Config { notes_dir: "/home/me/Notes".into(), computer: "desk-1".into(), machine: "m".into(), sync_writes: 4, chapter: 9, ..Default::default() };
        let s = State::of(&c);
        assert!(["notes_dir", "computer", "machine", "sync_writes"].iter().all(|k| !s.settings.contains_key(*k)), "{:?}", s.settings);
    }

    #[test]
    fn a_state_is_only_what_differs_and_reads_back_the_same() {
        crate::testutil::isolate();
        let c = crate::config::Config { book: "John".into(), chapter: 3, friend: true, friend_is: "lion".into(), ..Default::default() };
        let s = State::of(&c);
        assert_eq!((s.page.as_str(), s.passage.as_str()), ("bible", "John 3"));
        assert!(s.settings.len() < 6 && s.settings["friend_is"] == "lion", "{:?}", s.settings);
        let f = std::env::temp_dir().join(format!("state-{}.json", std::process::id()));
        std::fs::write(&f, serde_json::to_string_pretty(&s).unwrap()).unwrap();
        let back = State::read(&f).unwrap();
        assert_eq!(back, s);
        assert_eq!(serde_json::to_value(back.config().unwrap()).unwrap(), serde_json::to_value(&c).unwrap());
        // a setting there isn't: said, not passed over
        std::fs::write(&f, r#"{"page": "today", "settings": {"freind": true}}"#).unwrap();
        assert!(State::read(&f).unwrap().config().unwrap_err().to_string().contains("freind"));
        let _ = std::fs::remove_file(&f);
    }
}
