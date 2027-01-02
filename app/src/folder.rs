//! Where everything the app keeps is, and the only place that says so: no other
//! module builds a path to a file of the app's (a test here checks).
//!
//! It's all in one folder the person can see and copy, `Bible Notes`:
//!
//! ```text
//! Bible/ Studies/ Exports/ Themes/ Sync/      theirs
//! App files (used by Bible)/                  the app's
//!     What is this.txt
//!     Downloads/ Cache/ Import/
//!     Computers/<name>/                       that computer's settings and log
//! ```
//!
//! Only the Bibles and books are elsewhere, in `~/.sword`, which other programs
//! share. Until 0.26 the app's own were in four hidden folders. `gather.rs` moves
//! them; until that's done, or where it can't be, they're used where they are.

use std::path::{Path, PathBuf};
use std::sync::RwLock;

/// The app's own part of the folder. Not hidden: its name says what it is.
pub const APP_FILES: &str = bible_core::notes::APP_FILES;
const COMPUTERS: &str = "Computers";
/// Says whose a computer's folder is, and that the move there is over.
const IDENTITY: &str = "this computer.json";
/// What a folder of the app's was called in each of the old places.
const OURS: &str = "bible-app";

/// The four places everything was in until 0.26, each with the app's name.
#[derive(Debug, Clone, PartialEq)]
pub struct Old {
    pub config: PathBuf,
    pub data: PathBuf,
    pub cache: PathBuf,
    pub state: PathBuf,
}

impl Old {
    /// As the desktop has them (in a Flatpak, its own).
    pub fn here() -> Old {
        let or_temp = |d: Option<PathBuf>| d.unwrap_or_else(std::env::temp_dir).join(OURS);
        let state = std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .or_else(|| dirs::home_dir().map(|h| h.join(".local/state")));
        Old { config: or_temp(dirs::config_dir()), data: or_temp(dirs::data_dir()), cache: or_temp(dirs::cache_dir()), state: or_temp(state) }
    }

    /// The same four under a made-up home.
    #[cfg(test)]
    pub fn under(home: &Path) -> Old {
        let at = |d: &str| home.join(d).join(OURS);
        Old { config: at(".config"), data: at(".local/share"), cache: at(".cache"), state: at(".local/state") }
    }

    /// Whether anyone used the app here before the one folder.
    fn used(&self) -> bool {
        let any = |d: &str| std::fs::read_dir(self.data.join(d)).is_ok_and(|mut r| r.next().is_some());
        self.config.join("config.json").exists()
            || self.data.join("history.json").exists()
            || ["themes", "step", "fathers", "wikipedia", "audio", "stories"].into_iter().any(any)
    }

    /// The notes folder the settings there name, if they do.
    fn notes(&self) -> Option<PathBuf> {
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(self.config.join("config.json")).ok()?).ok()?;
        Some(PathBuf::from(v.get("notes_dir")?.as_str()?))
    }
}

/// The one folder, and which of the computers in it this is.
#[derive(Debug, Clone, PartialEq)]
pub struct Folder {
    pub root: PathBuf,
    pub computer: String,
}

impl Folder {
    pub fn app(&self) -> PathBuf {
        self.root.join(APP_FILES)
    }
    pub fn downloads(&self) -> PathBuf {
        self.app().join("Downloads")
    }
    pub fn cache(&self) -> PathBuf {
        self.app().join("Cache")
    }
    pub fn computers(&self) -> PathBuf {
        self.app().join(COMPUTERS)
    }
    /// This computer's settings and log.
    pub fn mine(&self) -> PathBuf {
        self.computers().join(&self.computer)
    }
    /// The settings as they were before the move.
    pub fn safety(&self) -> PathBuf {
        self.mine().join("Safety copy")
    }
    pub fn says_what_it_is(&self) -> PathBuf {
        self.app().join("What is this.txt")
    }
    pub fn identity_file(&self) -> PathBuf {
        self.mine().join(IDENTITY)
    }
    pub fn identity(&self) -> Option<Identity> {
        serde_json::from_slice(&std::fs::read(self.identity_file()).ok()?).ok()
    }

    /// The folder at `root` for the app as it's installed here: the one it has
    /// there already, or a free name for a new one. Two computers can be called
    /// the same, and a Flatpak beside a package has settings of its own.
    pub fn at(root: &Path, me: &Me) -> Folder {
        let of = |computer: String| Folder { root: root.to_path_buf(), computer };
        let mut names: Vec<String> = std::fs::read_dir(of(String::new()).computers())
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        if let Some(n) = names.iter().find(|n| of(n.to_string()).identity().is_some_and(|i| i.machine == me.machine && i.from == me.from)) {
            return of(n.clone());
        }
        let base = format!("{}-{}", me.host, me.machine.get(..4).unwrap_or("0000"));
        // (one with nothing in it yet but a log is nobody's)
        let taken = |n: &str| names.iter().any(|x| x.to_lowercase() == n.to_lowercase() && (of(x.clone()).identity_file().exists() || of(x.clone()).mine().join("config.json").exists()));
        let name = (1..).map(|i| if i == 1 { base.clone() } else { format!("{base} ({i})") }).find(|n| !taken(n)).unwrap_or(base.clone());
        of(name)
    }

    /// The folder a link in the old place leads to, whether it's there or not.
    fn from_link(config: &Path) -> Option<Folder> {
        let to = std::fs::read_link(config).ok()?;
        let computers = to.parent()?;
        let app = computers.parent()?;
        (computers.file_name()? == COMPUTERS && app.file_name()? == APP_FILES)
            .then(|| Some(Folder { root: app.parent()?.to_path_buf(), computer: to.file_name()?.to_str()?.to_string() }))?
    }
}

/// Whose a computer's folder is.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Identity {
    pub machine: String,
    /// where its settings are, or were, outside the folder
    pub from: String,
    /// everything's here and has been compared: written last
    pub done: bool,
    /// things were moved here from the old places (they're links now)
    pub moved: bool,
}

/// The app as it's installed on this computer.
#[derive(Debug, Clone, PartialEq)]
pub struct Me {
    pub host: String,
    pub machine: String,
    pub from: String,
}

impl Me {
    pub fn here(old: &Old) -> Me {
        let host: String = gtk::glib::host_name().chars().map(|x| if x.is_alphanumeric() || x == '-' { x } else { '-' }).take(40).collect();
        Me { host, machine: machine(), from: old.config.display().to_string() }
    }
}

/// A few letters that are this computer's own, so that settings copied to
/// another don't pass for its.
pub fn machine() -> String {
    let id = ["/etc/machine-id", "/var/lib/dbus/machine-id"].iter().find_map(|p| std::fs::read_to_string(p).ok());
    // (a hash: the id itself is nobody's business)
    format!("{:08x}", bible_import::write::hash(id.unwrap_or_default().trim()) >> 32)
}

/// How things stand as the app opens.
#[derive(Debug, Clone, PartialEq)]
pub enum Found {
    /// everything's in the folder (or nothing is anywhere yet: a new install)
    In(Folder),
    /// still in the old places, or cut off on the way; `to` is where it goes
    Before { old: Old, notes: PathBuf, to: Folder },
    /// it was moved, and the folder isn't there: a drive that's not plugged in
    Gone(Folder),
}

/// Looks, and changes nothing. `usual` is where the folder is unless the
/// person put it elsewhere.
pub fn look(old: &Old, usual: &Path, me: &Me, keeps: &dyn Fn(&Path) -> bool) -> Found {
    if let Some(f) = Folder::from_link(&old.config) {
        if f.mine().is_dir() {
            // (a word about it that can't be read says nothing against it)
            return if f.identity().is_none_or(|i| i.done) { Found::In(f) } else { Found::Before { old: old.clone(), notes: f.root.clone(), to: f } };
        }
        // Documents may have been renamed or the folder moved back by hand
        let back = Folder { root: usual.to_path_buf(), computer: f.computer.clone() };
        return if back.identity().is_some_and(|i| i.done && i.machine == me.machine) { Found::In(back) } else { Found::Gone(f) };
    }
    if old.used() {
        // (a Flatpak forgets what's written in a folder it isn't given)
        let notes = old.notes().filter(|n| keeps(n)).unwrap_or_else(|| usual.to_path_buf());
        let to = Folder::at(&notes, me);
        return Found::Before { old: old.clone(), notes, to };
    }
    Found::In(Folder::at(usual, me))
}

/// Whether what's written in this folder of a sandbox is there next time:
/// it's on something mounted from the computer, not on the sandbox's own
/// disk, which is made in memory each time. `mounts` is /proc/self/mountinfo.
pub fn stays(dir: &Path, mounts: &str) -> bool {
    // (/home can be a link to /var/home; the folder itself may not be there yet)
    let real = dir.ancestors().find_map(|a| Some(a.canonicalize().ok()?.join(dir.strip_prefix(a).ok()?))).unwrap_or_else(|| dir.into());
    mounted(mounts).into_iter().filter(|(at, _)| real.starts_with(at)).max_by_key(|(at, _)| at.components().count()).is_none_or(|(_, kind)| kind != "tmpfs")
}

/// Each place something is mounted at, and its kind; of two at one place the
/// one on top comes last.
fn mounted(mounts: &str) -> Vec<(PathBuf, String)> {
    mounts
        .lines()
        .filter_map(|l| {
            let (left, right) = l.split_once(" - ")?;
            let at = left.split(' ').nth(4)?.replace("\\040", " ").replace("\\011", "\t").replace("\\134", "\\");
            Some((PathBuf::from(at), right.split(' ').next()?.to_string()))
        })
        .collect()
}

/// Whether `dir` is where a drive goes that isn't plugged in: the computer's
/// list of drives (/etc/fstab) has one there, and nothing is mounted.
pub fn waits_for_a_drive(dir: &Path, fstab: &str, mounts: &str) -> bool {
    let on: Vec<PathBuf> = mounted(mounts).into_iter().map(|m| m.0).collect();
    fstab
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| l.split_whitespace().nth(1))
        .map(|at| PathBuf::from(at.replace("\\040", " ")))
        .any(|at| at.parent().is_some() && dir.starts_with(&at) && !on.contains(&at))
}

fn in_flatpak() -> bool {
    Path::new("/.flatpak-info").exists()
}

fn keeps(dir: &Path) -> bool {
    !in_flatpak() || stays(dir, &std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default())
}

/// Whether what's written there is gone when the app closes (a Flatpak that
/// isn't given the folder).
pub fn forgets(dir: &Path) -> bool {
    !keeps(dir)
}

/// Where the folder is unless it's been put elsewhere: in Documents, or in the
/// app's own data where a Flatpak isn't given Documents.
pub fn usual() -> PathBuf {
    let d = dirs::document_dir().or_else(|| dirs::home_dir().map(|h| h.join("Documents"))).unwrap_or_else(|| PathBuf::from(".")).join("Bible Notes");
    if keeps(&d) { d } else { own_notes() }
}

/// For a Flatpak that isn't given the notes folder.
pub fn own_notes() -> PathBuf {
    dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("Bible Notes")
}

// ----- where things are now ---------------------------------------------------

#[derive(Debug, Clone)]
enum Now {
    Old(Old),
    In(Folder),
}

struct Here {
    now: Now,
    /// opened from a state file: its settings aren't yours
    apart: Option<PathBuf>,
}

static HERE: RwLock<Option<Here>> = RwLock::new(None);

/// From here on everything is where this says.
pub fn settle_on(f: &Found) {
    let now = match f {
        Found::In(f) => Now::In(f.clone()),
        // nothing may be made where the folder was: it would pass for it
        Found::Gone(_) => {
            let at = |d: &str| std::env::temp_dir().join(format!("bible-away-{}", std::process::id())).join(d);
            Now::Old(Old { config: at("settings"), data: at("data"), cache: at("cache"), state: at("log") })
        }
        Found::Before { old, .. } => Now::Old(old.clone()),
    };
    *HERE.write().unwrap_or_else(|e| e.into_inner()) = Some(Here { now, apart: None });
    // the library crates keep things too, and ask no one
    bible_core::audio::set_root(recordings());
    bible_step::set_data_dir(step());
    bible_sword::install::set_catalogues(cache().join("catalogue"));
}

/// Looks at how things stand, and uses them so.
pub fn begin() -> Found {
    let old = Old::here();
    let mut f = look(&old, &usual(), &Me::here(&old), &keeps);
    if !cfg!(unix) {
        // no links there to leave in the old places: as it was
        if let Found::In(to) = &f {
            f = Found::Before { notes: to.root.clone(), old, to: to.clone() };
        }
    }
    settle_on(&f);
    f
}

/// Settings, for this run alone, in a folder of their own.
pub fn settings_apart(dir: &Path) {
    with(|_| ());
    if let Some(h) = HERE.write().unwrap_or_else(|e| e.into_inner()).as_mut() {
        h.apart = Some(dir.to_path_buf());
    }
}

fn with<T>(f: impl FnOnce(&Here) -> T) -> T {
    if HERE.read().unwrap_or_else(|e| e.into_inner()).is_none() {
        #[cfg(test)]
        crate::testutil::isolate();
        #[cfg(not(test))]
        begin();
    }
    f(HERE.read().unwrap_or_else(|e| e.into_inner()).as_ref().expect("just set"))
}

fn either(old: impl FnOnce(&Old) -> PathBuf, new: impl FnOnce(&Folder) -> PathBuf) -> PathBuf {
    with(|h| match &h.now {
        Now::Old(o) => old(o),
        Now::In(f) => new(f),
    })
}

/// The one folder, once everything's in it.
pub fn whole() -> Option<Folder> {
    with(|h| match &h.now {
        Now::In(f) => Some(f.clone()),
        Now::Old(_) => None,
    })
}

/// Where they're kept as the settings have it, moved or not.
pub fn notes_now() -> PathBuf {
    whole().map(|f| f.root).or_else(|| Old::here().notes()).unwrap_or_else(usual)
}

/// Where notes are kept when the settings don't say.
pub fn notes() -> PathBuf {
    whole().map_or_else(usual, |f| f.root)
}

/// This computer's settings.
pub fn settings() -> PathBuf {
    match with(|h| h.apart.clone()) {
        Some(d) => d,
        None => either(|o| o.config.clone(), Folder::mine),
    }
}

/// The folder the log is in.
pub fn log() -> PathBuf {
    either(|o| o.state.clone(), Folder::mine)
}

fn download(name: &str) -> PathBuf {
    either(|o| o.data.join(name), |f| f.downloads().join(name))
}

/// Everything downloaded, but the Bibles and books.
pub fn downloads() -> PathBuf {
    either(|o| o.data.clone(), Folder::downloads)
}
pub fn step() -> PathBuf {
    download("step")
}
pub fn fathers() -> PathBuf {
    download("fathers")
}
pub fn articles() -> PathBuf {
    download("wikipedia")
}
pub fn recordings() -> PathBuf {
    download("audio")
}
pub fn stories() -> PathBuf {
    download("stories").join("en")
}
/// The ending of a story's own file. In the notes folder it can't be a note's.
pub fn story_ending() -> &'static str {
    if whole().is_some() { "txt" } else { "md" }
}
pub fn history() -> PathBuf {
    download("history.json")
}

/// What can be worked out or fetched again.
pub fn cache() -> PathBuf {
    either(|o| o.cache.clone(), Folder::cache)
}

/// The verse map's themes the person made or was given.
pub fn themes() -> PathBuf {
    either(|o| o.data.join("themes"), |f| f.root.join(themes_name()))
}
pub fn themes_name() -> &'static str {
    "Themes"
}

/// The copies that another program's notes are read from.
pub fn import() -> PathBuf {
    either(|_| usual().with_file_name("Bible import"), |f| f.app().join("Import"))
}

// (these go by the notes folder they're given)
pub fn studies(notes: &Path) -> PathBuf {
    notes.join("Studies")
}
pub fn exports(notes: &Path) -> PathBuf {
    notes.join("Exports")
}
/// What's the same on the person's other computers.
pub fn sync(notes: &Path) -> PathBuf {
    notes.join("Sync")
}
/// The chapters' notes: the app names these files.
pub fn chapters(notes: &Path) -> PathBuf {
    notes.join("Bible")
}

pub fn home() -> PathBuf {
    dirs::home_dir().unwrap_or_default()
}

/// The path as people write it: "~/Documents/Bible Notes".
pub fn said(p: &Path) -> String {
    match p.strip_prefix(home()) {
        Ok(r) if home().parent().is_some() => format!("~/{}", r.display()),
        _ => p.display().to_string(),
    }
}

/// A name that any stick or drive can hold (FAT and exFAT refuse some signs,
/// a dot or a space at the end, and a few old names of devices).
pub fn stick_name(name: &str) -> String {
    let t: String = name.chars().map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() { '-' } else { c }).collect();
    let t = t.trim_end_matches(['.', ' ']);
    let stem = t.split('.').next().unwrap_or("").trim_end().to_uppercase();
    let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.ends_with(|c: char| c.is_ascii_digit()));
    match t {
        "" => "-".into(),
        t if device => format!("_{t}"),
        t => t.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rs(dir: PathBuf, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                rs(p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }

    /// The code of a file without its tests and comments.
    fn code(text: &str) -> String {
        let mut out = String::new();
        let mut lines = text.lines();
        while let Some(l) = lines.next() {
            // a test's own module or helper: to the brace that closes it
            if l.trim() == "#[cfg(test)]" {
                let indent = l.len() - l.trim_start().len();
                for l in lines.by_ref() {
                    let end = l.trim_end();
                    if l.len() - l.trim_start().len() == indent && (end.ends_with('}') || end.ends_with(';') || end.ends_with("};")) {
                        break;
                    }
                }
                continue;
            }
            if !l.trim_start().starts_with("//") {
                out.push_str(l);
                out.push('\n');
            }
        }
        out
    }

    /// "Everything lives in the notes folder": so nobody else may say where
    /// anything is. A new file of the app's gets its place in this module.
    #[test]
    fn no_other_module_says_where_a_file_goes() {
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut files = vec![];
        rs(here.join("src"), &mut files);
        for c in ["bible-core", "bible-step", "bible-sword", "bible-import"] {
            rs(here.join("../crates").join(c).join("src"), &mut files);
        }
        // the desktop's folders, however they're asked for, and the app's own by name
        let marks = ["dirs::", "user_data_dir", "user_config_dir", "user_cache_dir", "user_state_dir", "user_special_dir", "tmp_dir(", "temp_dir", "XDG_CONFIG", "XDG_DATA_HOME", "XDG_CACHE", "XDG_STATE", "XDG_DOCUMENTS", "\"HOME\"", "LOCALAPPDATA", "bible-app/", "\"bible-app\"", "\"Exports\"", "\"Studies\"", "\"Themes\"", "\"Sync\"", "\"Bible Notes\"", "App files"];
        let may = [
            ("folder.rs", &marks[..]),
            // test mode: a made-up home, and the switch that turns it on
            ("fresh.rs", &["temp_dir", "XDG_CONFIG", "XDG_DATA_HOME", "XDG_CACHE", "XDG_STATE", "XDG_DOCUMENTS", "\"HOME\""]),
            // the state file's own settings, for one run
            ("state.rs", &["temp_dir", "\"Bible Notes\""]),
            // the libraries packed in Bible.app
            ("main.rs", &["temp_dir", "\"HOME\""]),
            // where the Bibles and books are: ~/.sword
            ("module.rs", &["XDG_DATA_HOME", "\"HOME\""]),
            // (its name to the sites it asks, and what stands in for a folder nobody set)
            ("install.rs", &["bible-app/", "temp_dir"]),
            ("audio.rs", &["temp_dir"]),
            ("lib.rs", &["temp_dir"]),
            // reads the desktop's own list of folders
            ("places.rs", &["XDG_DOCUMENTS"]),
            // the notes reader passes the app's part over
            ("notes.rs", &["App files"]),
            // what the folder is called in the one file
            ("onefile.rs", &["\"Bible Notes\""]),
            // the page's title
            ("studies_view.rs", &["\"Studies\""]),
            ("sections.rs", &["\"Studies\""]),
            ("window.rs", &["\"Studies\""]),
            ("tour.rs", &["\"Studies\""]),
        ];
        let mut bad = vec![];
        for f in files {
            let name = f.file_name().unwrap().to_string_lossy().into_owned();
            if ["testutil.rs", "walks.rs", "golden.rs", "architecture.rs", "sample.rs", "odd.rs", "profiles.rs", "elsewhere.rs", "keeps.rs"].contains(&name.as_str()) {
                continue;
            }
            let ok: Vec<&str> = may.iter().filter(|m| m.0 == name).flat_map(|m| m.1.iter().copied()).collect();
            for l in code(&std::fs::read_to_string(&f).unwrap()).lines() {
                for m in marks.iter().filter(|m| l.contains(**m) && !ok.contains(m)) {
                    bad.push(format!("{}: {m}: {}", f.display(), l.trim()));
                }
            }
        }
        assert!(bad.is_empty(), "these say where a file goes; folder.rs should:\n{}", bad.join("\n"));
    }

    #[test]
    fn names_are_ones_a_stick_can_hold() {
        for (a, b) in [("John 3:16?.json", "John 3-16-.json"), ("Hope. ", "Hope"), ("con.json", "_con.json"), ("COM1", "_COM1"), ("Comfort.json", "Comfort.json"), ("...", "-"), ("Ἀγάπη.json", "Ἀγάπη.json"), ("a\tb", "a-b")] {
            assert_eq!(stick_name(a), b);
            assert_eq!(stick_name(b), b, "and it stays so");
        }
        for f in [APP_FILES, "What is this.txt", IDENTITY, "Safety copy", COMPUTERS] {
            assert_eq!(stick_name(f), f);
        }
    }

    #[test]
    fn a_drive_that_s_not_plugged_in_is_waited_for() {
        let fstab = "# drives\nUUID=1 / ext4 defaults 0 1\nUUID=2 /mnt/My\\040drive ext4 noauto 0 2\n";
        let only = "29 1 8:2 / / rw - ext4 /dev/sda2 rw\n";
        let both = format!("{only}40 29 8:17 / /mnt/My\\040drive rw - ext4 /dev/sdb1 rw\n");
        assert!(waits_for_a_drive(Path::new("/mnt/My drive/Bible Notes"), fstab, only));
        assert!(!waits_for_a_drive(Path::new("/mnt/My drive/Bible Notes"), fstab, &both));
        assert!(!waits_for_a_drive(Path::new("/home/ann/Documents/Bible Notes"), fstab, only));
    }

    /// The folders of a Flatpak as Linux lists them, with and without
    /// Documents/Bible Notes shared.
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
        let notes = "/home/ann/Documents/Bible Notes";
        assert!(!stays(Path::new(notes), &sandbox(false)));
        assert!(stays(Path::new(notes), &sandbox(true)));
        assert!(!stays(Path::new("/home/ann/Documents/Bible Notes 2"), &sandbox(true)));
        for d in ["/home/ann/.var/app/io.github.fonzi.Bible/data/Bible Notes", "/run/user/1000/doc/3f2a/Notes"] {
            assert!(stays(Path::new(d), &sandbox(false)), "{d}");
        }
        // settings that name a folder it isn't given: everything goes in its own
        let home = std::env::temp_dir().join(format!("bible-sandbox-{}", std::process::id()));
        let old = Old::under(&home);
        std::fs::create_dir_all(&old.config).unwrap();
        std::fs::write(old.config.join("config.json"), format!(r#"{{"notes_dir": "{notes}"}}"#)).unwrap();
        let me = Me { host: "desk".into(), machine: "ab12cd34".into(), from: "x".into() };
        let own = home.join("data/Bible Notes");
        for (shared, want) in [(true, Path::new(notes)), (false, &own)] {
            let Found::Before { notes, to, .. } = look(&old, &own, &me, &|d| stays(d, &sandbox(shared))) else { panic!("it's been used") };
            assert_eq!((notes.as_path(), to.root.as_path()), (want, want));
        }
        let _ = std::fs::remove_dir_all(home);
    }

    /// The Flatpak is given the folder the app keeps everything in.
    #[test]
    fn the_flatpak_shares_the_notes_folder() {
        let m: serde_json::Value = serde_json::from_str(include_str!("../../packaging/flatpak/io.github.fonzi.Bible.json")).unwrap();
        crate::testutil::isolate();
        let want = format!("--filesystem=xdg-documents/{}:create", usual().file_name().unwrap().to_string_lossy());
        assert!(m["finish-args"].as_array().unwrap().iter().any(|a| a == want.as_str()), "{want}");
    }
}
