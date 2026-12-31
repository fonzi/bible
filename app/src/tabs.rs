//! Tabs in the reader: each keeps its own passage, its Bibles and its
//! reading trail. The model only; the reader draws the row of tabs.

use serde::{Deserialize, Serialize};

/// One tab: where it is and what it reads with.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Tab {
    pub book: String,
    pub chapter: u16,
    pub verse: u16,
    pub bible: String,
    /// the Bible beside it, and whether it shows
    pub parallel: String,
    pub side_by_side: bool,
    /// the ones after it
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub more: Vec<String>,
    pub commentary: String,
    /// where the page was: the verse at its top, and how far into it (in
    /// thousandths)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seen: Option<(u16, u16)>,
    /// the passages this tab has opened, oldest first ("John.3.16")
    pub trail: Vec<String>,
    /// opened beside a study, and not part of it: links move this tab
    /// instead of the study's own
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub beside: bool,
}

impl Tab {
    /// "John 3", as the tab says it.
    pub fn label(&self) -> String {
        bible_core::Ref::new(&self.book, self.chapter, 0).to_string()
    }
}

/// Tabs past this many fold into "N more ▾" (fewer while something plays,
/// since the player shares the row).
pub const SHOWN: usize = 5;
pub const SHOWN_PLAYING: usize = 2;

/// The open tabs and which one is in front.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Tabs {
    pub items: Vec<Tab>,
    pub active: usize,
}

impl Tabs {
    pub fn new(items: Vec<Tab>, active: usize) -> Tabs {
        let active = active.min(items.len().saturating_sub(1));
        Tabs { items, active }
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// A tab's name in the row: its passage, with the verse too when another
    /// tab is in the same chapter.
    pub fn name(&self, i: usize) -> String {
        let t = &self.items[i];
        let twin = self.items.iter().enumerate().any(|(j, o)| j != i && o.book == t.book && o.chapter == t.chapter);
        if twin && t.verse > 0 {
            bible_core::Ref::new(&t.book, t.chapter, t.verse).to_string()
        } else {
            t.label()
        }
    }

    /// The row of tabs shows once there are two.
    pub fn shows(&self) -> bool {
        self.items.len() > 1
    }

    /// Opens `tab` after the one in front, and brings it to the front.
    pub fn open(&mut self, tab: Tab) -> usize {
        let at = if self.items.is_empty() { 0 } else { self.active + 1 };
        self.items.insert(at, tab);
        self.active = at;
        at
    }

    /// Closes tab `i`. The one in front stays in front if it's another;
    /// closing the front one brings its right-hand neighbour forward (or the
    /// left one, at the end). The last tab is never closed: there's always one.
    pub fn close(&mut self, i: usize) -> bool {
        if self.items.len() <= 1 || i >= self.items.len() {
            return false;
        }
        self.items.remove(i);
        if i < self.active || self.active >= self.items.len() {
            self.active = self.active.saturating_sub(1);
        }
        true
    }

    /// Brings tab `i` to the front; false if there's no such tab.
    pub fn select(&mut self, i: usize) -> bool {
        if i < self.items.len() {
            self.active = i;
            true
        } else {
            false
        }
    }

    /// The tab after (or before) the one in front, round the end.
    pub fn step(&mut self, d: i32) -> usize {
        let n = self.items.len().max(1) as i32;
        self.active = (self.active as i32 + d).rem_euclid(n) as usize;
        self.active
    }

    /// Which tabs show in the row and how many fold into "N more": the
    /// one in front always shows.
    pub fn shown(&self, room: usize) -> (Vec<usize>, Vec<usize>) {
        let all: Vec<usize> = (0..self.items.len()).collect();
        if all.len() <= room {
            return (all, vec![]);
        }
        let mut shown: Vec<usize> = all[..room].to_vec();
        if !shown.contains(&self.active) {
            shown[room - 1] = self.active;
        }
        let folded = all.into_iter().filter(|i| !shown.contains(i)).collect();
        (shown, folded)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(book: &str, ch: u16) -> Tab {
        Tab { book: book.into(), chapter: ch, ..Default::default() }
    }

    #[test]
    fn a_tab_opens_beside_the_one_in_front() {
        let mut tabs = Tabs::new(vec![t("John", 3)], 0);
        assert!(!tabs.shows(), "one tab: no row of tabs");
        tabs.open(t("Num", 21));
        assert_eq!((tabs.len(), tabs.active), (2, 1));
        assert!(tabs.shows());
        tabs.select(0);
        tabs.open(t("1John", 4));
        assert_eq!(tabs.items.iter().map(Tab::label).collect::<Vec<_>>(), ["John 3", "1 John 4", "Numbers 21"]);
        assert_eq!(tabs.active, 1);
    }

    #[test]
    fn closing_keeps_the_right_tab_in_front_and_never_the_last() {
        let mut tabs = Tabs::new(vec![t("Gen", 1), t("Exod", 1), t("Lev", 1)], 1);
        assert!(tabs.close(0), "a tab to the left");
        assert_eq!((tabs.items[tabs.active].book.as_str(), tabs.active), ("Exod", 0), "the same tab stays in front");
        assert!(tabs.close(0), "the one in front: its neighbour comes forward");
        assert_eq!(tabs.items[tabs.active].book, "Lev");
        assert!(!tabs.close(0), "the last tab stays");
        let mut tabs = Tabs::new(vec![t("Gen", 1), t("Exod", 1)], 1);
        tabs.close(1);
        assert_eq!(tabs.active, 0, "closing the last one in the row brings the left one");
    }

    #[test]
    fn stepping_goes_round_and_extra_tabs_fold() {
        let mut tabs = Tabs::new((1..=7).map(|c| t("Ps", c)).collect(), 0);
        assert_eq!(tabs.step(-1), 6);
        assert_eq!(tabs.step(1), 0);
        let (shown, folded) = tabs.shown(SHOWN);
        assert_eq!((shown.len(), folded.len()), (5, 2));
        tabs.select(6);
        let (shown, _) = tabs.shown(SHOWN_PLAYING);
        assert!(shown.contains(&6), "the one in front always shows");
        assert_eq!(shown.len(), SHOWN_PLAYING);
        assert_eq!(Tabs::new(vec![], 3).active, 0);
    }

    #[test]
    fn tabs_keep_across_a_restart() {
        let tab = Tab { book: "John".into(), chapter: 3, verse: 16, bible: "KJV".into(), parallel: "WEB".into(), side_by_side: true, seen: Some((4, 250)), more: vec!["ASV".into()], commentary: "MHC".into(), trail: vec!["Num.21".into(), "John.3".into()], beside: false };
        let back: Tab = serde_json::from_str(&serde_json::to_string(&tab).unwrap()).unwrap();
        assert_eq!(back, tab);
        let old: Tab = serde_json::from_str(r#"{"book":"Gen","chapter":1}"#).unwrap();
        assert!(old.trail.is_empty() && !old.side_by_side);
    }
}
