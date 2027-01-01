//! The same on your other computers, by way of the notes folder: whatever keeps
//! that folder alike (Syncthing, Nextcloud, a drive) carries this too. Each
//! computer writes one file of its own, `Sync/<name>.json`, with its bookmarks,
//! its reading plan and its place, and reads the others'. No two ever write the
//! same file, so there's nothing for them to clash over. How things look (size,
//! colours, windows) stays with each computer.

use crate::config::{Bookmark, Config};
use crate::ctx::Ctx;
use bible_core::plans::PlanState;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The folder in the notes folder.
pub const FOLDER: &str = "Sync";

/// A bookmark, or that it's been taken away, and when (seconds since 1970).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Mark {
    tags: Vec<String>,
    added: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    gone: bool,
    at: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Plan {
    /// "" for none
    id: String,
    start: String,
    /// when it was begun or dropped
    at: i64,
    /// each day marked: whether it's done, and when that was said
    days: BTreeMap<u16, (bool, i64)>,
}

/// Where someone was reading.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Place {
    /// "John.3.16"
    pub osis: String,
    pub at: i64,
}

/// What a computer writes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Computer {
    pub name: String,
    pub place: Place,
    plan: Plan,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    plans_before: Vec<Plan>,
    bookmarks: BTreeMap<String, Mark>,
    /// how many times it's been written: the settings have the same number,
    /// unless they're from a backup
    writes: u64,
}

/// Where these settings were reading: "John.3.16".
fn place_in(c: &Config) -> Option<String> {
    let at = if c.verse > 0 { format!("{}.{}.{}", c.book, c.chapter, c.verse) } else { format!("{}.{}", c.book, c.chapter) };
    c.reading_begun.then_some(at)
}

impl Computer {
    fn read(p: &Path) -> Option<Computer> {
        serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok()
    }

    /// Notes what's been done here since it last wrote. Never dated before what
    /// it changes: another computer's clock may be ahead.
    fn note(&mut self, c: &Config, now: i64) {
        for b in &c.bookmarks {
            match self.bookmarks.get_mut(&b.osis) {
                Some(m) if !m.gone && m.tags == b.tags => {}
                Some(m) => *m = Mark { tags: b.tags.clone(), added: b.added.clone(), gone: false, at: now.max(m.at + 1) },
                None => {
                    self.bookmarks.insert(b.osis.clone(), Mark { tags: b.tags.clone(), added: b.added.clone(), gone: false, at: now });
                }
            }
        }
        for (osis, m) in self.bookmarks.iter_mut().filter(|(_, m)| !m.gone) {
            if !c.is_bookmarked(osis) {
                *m = Mark { gone: true, at: now.max(m.at + 1), ..Mark::default() };
            }
        }
        let none = PlanState { id: String::new(), start: String::new(), done: vec![] };
        let p = c.plan.as_ref().unwrap_or(&none);
        if (&p.id, &p.start) != (&self.plan.id, &self.plan.start) {
            let at = now.max(self.plan.at + 1);
            let was = std::mem::replace(&mut self.plan, Plan { id: p.id.clone(), start: p.start.clone(), at, days: BTreeMap::new() });
            self.keep_plan(was);
        }
        for d in &p.done {
            let was = self.plan.days.entry(*d).or_insert((true, now));
            if !was.0 {
                *was = (true, now.max(was.1 + 1));
            }
        }
        for (_, was) in self.plan.days.iter_mut().filter(|(d, was)| was.0 && !p.done.contains(d)) {
            *was = (false, now.max(was.1 + 1));
        }
        if let Some(osis) = place_in(c).filter(|o| *o != self.place.osis) {
            self.place = Place { osis, at: now };
        }
    }

    /// A computer that hasn't written here before: what it has is as old as it
    /// says, and where it was reading may be months ago.
    fn first(c: &Config, now: i64) -> Computer {
        let of = |day: &str| day.parse::<chrono::NaiveDate>().ok().and_then(|d| d.and_hms_opt(0, 0, 0)).map_or(0, |d| d.and_utc().timestamp()).min(now);
        let plan = c.plan.as_ref().map(|p| {
            let at = of(&p.start);
            Plan { id: p.id.clone(), start: p.start.clone(), at, days: p.done.iter().map(|d| (*d, (true, at))).collect() }
        });
        Computer {
            bookmarks: c.bookmarks.iter().map(|b| (b.osis.clone(), Mark { tags: b.tags.clone(), added: b.added.clone(), gone: false, at: of(&b.added) })).collect(),
            plan: plan.unwrap_or_default(),
            place: Place { osis: place_in(c).unwrap_or_default(), at: 0 },
            ..Computer::default()
        }
    }

    /// A plan another took the place of, with the days read in it: in the file,
    /// so it can be had back.
    fn keep_plan(&mut self, p: Plan) {
        if !p.id.is_empty() && p.days.values().any(|d| d.0) {
            self.plans_before.retain(|o| (&o.id, &o.start) != (&p.id, &p.start));
            self.plans_before.push(p);
        }
    }

    /// Takes what's newer from another computer. The first time two meet, a
    /// bookmark has the tags of both.
    fn take(&mut self, o: &Computer, first: bool) {
        for (osis, m) in &o.bookmarks {
            match self.bookmarks.get_mut(osis) {
                Some(h) if first && !h.gone && !m.gone && h.tags != m.tags => {
                    let mut tags = m.tags.clone();
                    tags.extend(h.tags.iter().filter(|t| !m.tags.contains(t)).cloned());
                    let at = if tags == m.tags { m.at } else { m.at.max(h.at) + 1 };
                    *h = Mark { tags, at, ..m.clone() };
                }
                Some(h) if m.at <= h.at => {}
                _ => {
                    self.bookmarks.insert(osis.clone(), m.clone());
                }
            }
        }
        if (&o.plan.id, &o.plan.start) == (&self.plan.id, &self.plan.start) {
            self.plan.at = self.plan.at.max(o.plan.at);
            for (d, m) in &o.plan.days {
                if self.plan.days.get(d).is_none_or(|h| m.1 > h.1) {
                    self.plan.days.insert(*d, *m);
                }
            }
        } else if o.plan.at > self.plan.at {
            let was = std::mem::replace(&mut self.plan, o.plan.clone());
            self.keep_plan(was);
        }
    }

    /// Puts it in the settings; whether anything there changed.
    fn give(&self, c: &mut Config) -> bool {
        let mut marks: Vec<Bookmark> = c.bookmarks.iter().filter(|b| self.bookmarks.get(&b.osis).is_some_and(|m| !m.gone)).cloned().collect();
        for (osis, m) in self.bookmarks.iter().filter(|(_, m)| !m.gone) {
            match marks.iter_mut().find(|b| b.osis == *osis) {
                Some(b) => b.tags = m.tags.clone(),
                None => marks.push(Bookmark { osis: osis.clone(), tags: m.tags.clone(), added: m.added.clone() }),
            }
        }
        let plan = (!self.plan.id.is_empty()).then(|| PlanState {
            id: self.plan.id.clone(),
            start: self.plan.start.clone(),
            done: self.plan.days.iter().filter(|(_, m)| m.0).map(|(d, _)| *d).collect(),
        });
        let changed = marks != c.bookmarks || plan != c.plan;
        (c.bookmarks, c.plan) = (marks, plan);
        changed
    }
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// A few letters that are this computer's own, so settings copied to another
/// don't make it write to the first one's file.
fn machine() -> String {
    let id = ["/etc/machine-id", "/var/lib/dbus/machine-id"].iter().find_map(|p| std::fs::read_to_string(p).ok());
    // (a hash: the id itself is nobody's business)
    let n = id.unwrap_or_default().trim().bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    format!("{:08x}", n >> 32)
}

/// This computer's file: its name, and a few letters so two of a name differ.
fn mine(c: &mut Config, machine: &str) -> PathBuf {
    if c.machine.is_empty() && !c.computer.is_empty() {
        c.machine = machine.into();
    }
    if c.computer.is_empty() || c.machine != machine {
        let name: String = gtk::glib::host_name().chars().map(|x| if x.is_alphanumeric() || x == '-' { x } else { '-' }).take(40).collect();
        let odd = now() as u64 ^ (std::process::id() as u64) << 20;
        c.computer = format!("{name}-{:04x}", (odd ^ odd >> 16) & 0xffff);
        c.machine = machine.into();
    }
    c.notes_dir.join(FOLDER).join(format!("{}.json", c.computer))
}

/// The other computers that have written here, the last to be used first.
pub fn others(c: &Config) -> Vec<Computer> {
    let me = format!("{}.json", c.computer);
    let mut all: Vec<Computer> = std::fs::read_dir(c.notes_dir.join(FOLDER))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json") && e.file_name().to_string_lossy() != me)
        .filter_map(|e| Computer::read(&e.path()))
        .collect();
    all.sort_by_key(|o| std::cmp::Reverse(o.place.at));
    all
}

/// Writes what's been done here, and takes what's newer elsewhere. Whether
/// anything here changed.
fn step(c: &mut Config, now: i64) -> bool {
    step_on(c, now, &machine())
}

fn step_on(c: &mut Config, now: i64, machine: &str) -> bool {
    let named = (c.computer.clone(), c.machine.clone());
    let file = mine(c, machine);
    let was = Computer::read(&file);
    if was.is_none() && file.exists() {
        // cut short or written by something else: kept beside, and begun again
        let _ = std::fs::rename(&file, file.with_extension("old"));
    }
    let first = was.is_none();
    let mut me = match &was {
        None => Computer::first(c, now),
        // settings from a backup, or that couldn't be saved: what's missing in
        // them wasn't taken away. Only what the file has never heard of is new
        Some(f) if f.writes > c.sync_writes => {
            let mut me = f.clone();
            for (osis, m) in Computer::first(c, now).bookmarks {
                me.bookmarks.entry(osis).or_insert(m);
            }
            me
        }
        Some(f) => {
            let mut me = f.clone();
            me.note(c, now);
            me
        }
    };
    me.name = c.computer.rsplit_once('-').map_or(c.computer.as_str(), |x| x.0).to_string();
    for o in others(c) {
        me.take(&o, first);
    }
    if was.as_ref() != Some(&me) {
        me.writes = me.writes.max(c.sync_writes) + 1;
        let text = serde_json::to_string_pretty(&me).unwrap_or_default();
        if let Err(e) = bible_core::notes::write_text(&file, &text) {
            // nothing taken either: once it's here and not in the file, it would
            // count as done here, and win over what's newer
            crate::log::error(&format!("sync: {}: {e}", file.display()));
            return named != (c.computer.clone(), c.machine.clone());
        }
    }
    let counted = std::mem::replace(&mut c.sync_writes, me.writes) != me.writes;
    me.give(c) || counted || named != (c.computer.clone(), c.machine.clone())
}

/// Syncing is for 0.27, a release of its own (the owner, 1 January 2027): until
/// then nothing is written to `Sync`, offered on Today or shown in Preferences.
pub const OUT: bool = false;

/// Once as the window opens, and each time you leave it or come back.
pub fn run(ctx: &Ctx) {
    if !OUT || !ctx.config.borrow().sync {
        return;
    }
    let mut c = ctx.config.borrow().clone();
    let had = (c.bookmarks.clone(), c.plan.clone());
    if !step(&mut c, now()) {
        return;
    }
    let news = had != (c.bookmarks.clone(), c.plan.clone());
    {
        let mut g = ctx.config.borrow_mut();
        (g.computer, g.machine, g.sync_writes) = (c.computer, c.machine, c.sync_writes);
        (g.bookmarks, g.plan) = (c.bookmarks, c.plan);
    }
    ctx.save_config();
    if news {
        ctx.refresh_all();
    }
}

/// Where another computer went on reading after this one stopped.
pub fn further(c: &Config) -> Option<(String, bible_core::Ref)> {
    if !c.sync || c.computer.is_empty() {
        return None;
    }
    let here = Computer::read(&c.notes_dir.join(FOLDER).join(format!("{}.json", c.computer)))?.place;
    let o = others(c).into_iter().next().filter(|o| o.place.at > here.at && o.place.osis != here.osis)?;
    Some((o.name, bible_core::refs::parse_osis(&o.place.osis)?))
}

/// Copies a syncing program made, with the file each is of: that one was
/// changed on two computers at once.
pub fn copies(notes: &Path) -> Vec<(PathBuf, PathBuf)> {
    fn walk(d: &Path, out: &mut Vec<(PathBuf, PathBuf)>) {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                if !e.file_name().to_string_lossy().starts_with('.') && e.file_name() != FOLDER {
                    walk(&p, out);
                }
            } else if let Some(of) = bible_core::notes::copy_of(&p).filter(|of| of.exists()) {
                out.push((of, p));
            }
        }
    }
    let mut out = vec![];
    walk(notes, &mut out);
    // "Sermon (2)" beside "Sermon" may well be your own; in the chapters'
    // folder, where the app gives the names, it isn't
    out.retain(|(_, c)| !c.to_string_lossy().ends_with(").md") || c.to_string_lossy().contains("conflicted copy") || c.starts_with(notes.join("Bible")));
    out.sort();
    out
}

/// Puts a copy that's been dealt with aside, in Sync: nothing is thrown away.
pub fn set_aside(notes: &Path, copy: &Path) -> std::io::Result<()> {
    let dir = notes.join(FOLDER).join("Set aside");
    std::fs::create_dir_all(&dir)?;
    let name = copy.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let to = (1..).map(|i| if i == 1 { dir.join(format!("{name}.old")) } else { dir.join(format!("{name}.{i}.old")) }).find(|p| !p.exists());
    std::fs::rename(copy, to.unwrap_or_else(|| dir.join(name)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two(name: &str) -> (Config, Config, PathBuf) {
        let d = std::env::temp_dir().join(format!("bible-sync-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let c = |n: &str| Config { notes_dir: d.clone(), computer: format!("{n}-0001"), bookmarks: vec![], plan: None, ..Config::default() };
        (c("desk"), c("lap"), d)
    }
    fn has(c: &Config) -> Vec<&str> {
        let mut v: Vec<&str> = c.bookmarks.iter().map(|b| b.osis.as_str()).collect();
        v.sort();
        v
    }

    #[test]
    fn bookmarks_go_both_ways_and_one_taken_away_stays_away() {
        let (mut a, mut b, d) = two("marks");
        a.toggle_bookmark("John.3.16");
        b.toggle_bookmark("Ps.23.1");
        step(&mut a, 100);
        assert!(step(&mut b, 110), "news from the desk");
        assert_eq!(has(&b), ["John.3.16", "Ps.23.1"]);
        assert!(step(&mut a, 120));
        assert_eq!(has(&a), has(&b));
        // taken away on one, and tagged on the other before that
        a.bookmarks.iter_mut().find(|m| m.osis == "Ps.23.1").unwrap().tags = vec!["rest".into()];
        step(&mut a, 130);
        b.toggle_bookmark("John.3.16");
        step(&mut b, 140);
        step(&mut a, 150);
        assert_eq!(has(&a), ["Ps.23.1"]);
        assert_eq!((has(&b), b.bookmarks[0].tags.clone()), (vec!["Ps.23.1"], vec!["rest".to_string()]));
        // and bookmarked again, it's back on both
        a.toggle_bookmark("John.3.16");
        step(&mut a, 160);
        step(&mut b, 170);
        assert_eq!(has(&b).len(), 2);
        step(&mut b, 180);
        assert!(!step(&mut b, 190), "nothing new, nothing done");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_plan_read_on_two_computers_has_the_days_of_both() {
        let (mut a, mut b, d) = two("plan");
        a.plan = Some(PlanState { id: "nt-90".into(), start: "2026-12-01".into(), done: vec![0, 1] });
        step(&mut a, 100);
        step(&mut b, 110);
        assert_eq!(b.plan.as_ref().unwrap().done, [0, 1], "begun on the desk, there on the laptop");
        b.set_plan_day(2, true);
        a.set_plan_day(3, true);
        a.set_plan_day(0, false);
        step(&mut b, 120);
        step(&mut a, 130);
        step(&mut b, 140);
        assert_eq!(a.plan.as_ref().unwrap().done, [1, 2, 3]);
        assert_eq!(a.plan, b.plan);
        // dropped on one, dropped on both
        b.plan = None;
        step(&mut b, 150);
        step(&mut a, 160);
        assert_eq!(a.plan, None);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_new_computer_takes_everything_and_removes_nothing() {
        let (mut a, _, d) = two("new");
        a.toggle_bookmark("John.3.16");
        step(&mut a, 100);
        let mut c = Config { notes_dir: d.clone(), bookmarks: vec![], plan: None, ..Config::default() };
        assert!(step(&mut c, 200) && !c.computer.is_empty());
        assert_eq!(has(&c), ["John.3.16"]);
        step(&mut a, 210);
        assert_eq!(has(&a), ["John.3.16"]);
        // a file cut short takes nothing with it, on either
        std::fs::write(d.join(FOLDER).join("desk-0001.json"), "{\"name\": \"de").unwrap();
        step(&mut c, 220);
        step(&mut a, 230);
        assert_eq!((has(&a), has(&c)), (vec!["John.3.16"], vec!["John.3.16"]));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn the_other_computer_s_place_is_offered_when_it_s_further_on() {
        let (mut a, mut b, d) = two("place");
        (a.reading_begun, b.reading_begun) = (true, true);
        (a.book, a.chapter, a.verse) = ("John".into(), 3, 16);
        step(&mut a, 100);
        assert_eq!(further(&a), None);
        (b.book, b.chapter, b.verse) = ("Gen".into(), 1, 1);
        step(&mut b, 150);
        assert_eq!(further(&a), None, "who knows when it was last read");
        (b.book, b.chapter, b.verse) = ("John".into(), 5, 1);
        step(&mut b, 200);
        assert_eq!(further(&a).map(|(n, r)| (n, r.to_string())), Some(("lap".into(), "John 5:1".into())));
        assert_eq!(further(&b), None);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn copies_are_found_and_put_aside_never_thrown_away() {
        let (_, _, d) = two("copies");
        let dir = d.join("Bible/43 John");
        std::fs::create_dir_all(&dir).unwrap();
        for f in ["John 03.md", "John 03.sync-conflict-20261231-101500-ABCDEF7.md", "John 04 (1).md"] {
            std::fs::write(dir.join(f), f).unwrap();
        }
        for f in ["Sermon.md", "Sermon (2).md"] {
            std::fs::write(d.join(f), f).unwrap();
        }
        let all = copies(&d);
        assert_eq!(all.len(), 1, "John 04 has no other, and the sermon is your own: {all:?}");
        set_aside(&d, &all[0].1).unwrap();
        assert!(copies(&d).is_empty());
        assert_eq!(std::fs::read_dir(d.join(FOLDER).join("Set aside")).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(d);
    }

    const NOW: i64 = 1_800_000_000;
    fn mark(o: &str, tags: &[&str], added: &str) -> Bookmark {
        Bookmark { osis: o.into(), tags: tags.iter().map(|t| t.to_string()).collect(), added: added.into() }
    }
    fn tags(c: &Config, o: &str) -> Vec<String> {
        c.bookmarks.iter().find(|b| b.osis == o).unwrap_or_else(|| panic!("{o} is gone: {:?}", c.bookmarks)).tags.clone()
    }

    /// QA, 0.26: the second computer's first sync wiped the first one's tags.
    #[test]
    fn two_that_meet_have_the_tags_of_both() {
        let (mut a, mut b, d) = two("meet");
        a.bookmarks = vec![mark("Gen.1.1", &[], "2026-01-01"), mark("John.3.16", &["hope"], "2026-01-02")];
        step(&mut a, NOW);
        b.bookmarks = vec![mark("Gen.1.1", &["first"], "2026-01-01"), mark("John.3.16", &[], "2026-03-01")];
        step(&mut b, NOW + 100);
        step(&mut a, NOW + 200);
        assert_eq!((tags(&a, "John.3.16"), tags(&a, "Gen.1.1")), (vec!["hope".to_string()], vec!["first".to_string()]));
        assert_eq!(tags(&b, "John.3.16"), ["hope"]);
        let _ = std::fs::remove_dir_all(d);
    }

    /// QA: with the other's clock a day fast, a tag typed here went at once.
    #[test]
    fn what_s_done_here_stays_though_the_other_clock_is_ahead() {
        let (mut a, mut b, d) = two("clock");
        b.bookmarks = vec![mark("John.3.16", &[], "2026-01-01"), mark("Ps.23.1", &[], "2026-01-01")];
        step(&mut b, NOW + 86_400);
        b.bookmarks[0].tags = vec!["old".into()];
        step(&mut b, NOW + 86_400);
        step(&mut a, NOW);
        a.bookmarks.iter_mut().find(|m| m.osis == "John.3.16").unwrap().tags = vec!["typed today".into()];
        step(&mut a, NOW + 60);
        assert_eq!(tags(&a, "John.3.16"), ["typed today"]);
        step(&mut b, NOW + 86_500);
        assert_eq!(tags(&b, "John.3.16"), ["typed today"]);
        let _ = std::fs::remove_dir_all(d);
    }

    /// QA: a plan begun long ago on a computer that joins took the other's days.
    #[test]
    fn an_old_plan_that_joins_takes_no_days_away() {
        let (mut a, mut b, d) = two("oldplan");
        let plan = |start: &str, done: Vec<u16>| Some(PlanState { id: "gospels-30".into(), start: start.into(), done });
        a.plan = plan("2026-12-01", (0..25).collect());
        step(&mut a, NOW);
        b.plan = plan("2026-03-01", vec![0]);
        step(&mut b, NOW + 100);
        step(&mut a, NOW + 200);
        assert_eq!(a.plan.as_ref().unwrap().done.len(), 25);
        assert_eq!(a.plan, b.plan);
        assert_eq!(Computer::read(&d.join(FOLDER).join("lap-0001.json")).unwrap().plans_before.len(), 1, "the old one can be had back");
        let _ = std::fs::remove_dir_all(d);
    }

    /// QA: settings copied to a second computer had both write one file, and
    /// each took the other's bookmarks away.
    #[test]
    fn settings_copied_to_another_computer_get_a_file_of_their_own() {
        let (mut a, _, d) = two("copied");
        a.toggle_bookmark("Gen.1.1");
        step_on(&mut a, NOW, "desk");
        let mut b = a.clone();
        b.toggle_bookmark("Rom.8.28");
        step_on(&mut b, NOW + 100, "laptop");
        step_on(&mut a, NOW + 200, "desk");
        assert_ne!(a.computer, b.computer);
        assert_eq!(has(&a), ["Gen.1.1", "Rom.8.28"]);
        a.toggle_bookmark("Gen.1.1");
        step_on(&mut a, NOW + 300, "desk");
        step_on(&mut b, NOW + 400, "laptop");
        assert_eq!(has(&b), ["Rom.8.28"]);
        let _ = std::fs::remove_dir_all(d);
    }

    /// QA: settings from a backup took away what was bookmarked since.
    #[test]
    fn settings_from_a_backup_take_nothing_away() {
        let (mut a, _, d) = two("backup");
        a.toggle_bookmark("Gen.1.1");
        step(&mut a, NOW);
        let mut back = a.clone();
        a.toggle_bookmark("Rom.8.28");
        step(&mut a, NOW + 100);
        step(&mut back, NOW + 200);
        assert_eq!(has(&back), ["Gen.1.1", "Rom.8.28"]);
        // and back in another notes folder for a while, what was marked there stays
        let there = d.with_extension("there");
        let home = std::mem::replace(&mut back.notes_dir, there.clone());
        step(&mut back, NOW + 300);
        back.toggle_bookmark("Ps.23.1");
        step(&mut back, NOW + 400);
        back.notes_dir = home;
        step(&mut back, NOW + 500);
        assert_eq!(has(&back), ["Gen.1.1", "Ps.23.1", "Rom.8.28"]);
        let _ = std::fs::remove_dir_all(d);
        let _ = std::fs::remove_dir_all(there);
    }

    /// QA: while its own file couldn't be written, what it had taken passed for
    /// its own, and won over the newer.
    #[test]
    fn with_no_room_to_write_nothing_is_taken_either() {
        let (mut a, mut b, d) = two("full");
        b.bookmarks = vec![mark("John.3.16", &[], "2026-01-01")];
        step(&mut b, NOW);
        step(&mut a, NOW + 10);
        let stop = d.join(FOLDER).join("desk-0001.md.tmp");
        std::fs::create_dir_all(&stop).unwrap();
        for (i, t) in ["first", "second"].iter().enumerate() {
            b.bookmarks[0].tags = vec![t.to_string()];
            step(&mut b, NOW + 100 * (i as i64 + 1));
            step(&mut a, NOW + 100 * (i as i64 + 1) + 10);
        }
        std::fs::remove_dir(&stop).unwrap();
        step(&mut a, NOW + 300);
        assert_eq!(tags(&a, "John.3.16"), ["second"]);
        let _ = std::fs::remove_dir_all(d);
    }
}
