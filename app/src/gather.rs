//! Gathers everything the app keeps into the one folder (`folder.rs`), and two
//! such folders into one. People's notes are in there, so:
//!
//! - everything is copied, written out to the disk, read back and compared byte
//!   for byte before anything old is touched;
//! - only then does each old place become a link to where its things are now, so
//!   0.25 goes on working beside this version;
//! - "done" is written after that, and an old file goes only when an identical
//!   one is in the folder at that very moment;
//! - two files that differ are both kept;
//! - if it can't be done, what was copied goes again and all is as it was; cut
//!   off at any point, the next open goes on (the tests try every single step).

use crate::folder::{stick_name, Folder, Identity, Me, Old};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

/// Why it can't be done. Nothing has been moved.
#[derive(Debug, Clone, PartialEq)]
pub enum Why {
    Room { need: u64, free: u64 },
    /// the folder is on a drive that isn't plugged in
    Away(PathBuf),
    /// nothing can be written there
    Closed(PathBuf),
    /// one file can't be read or written
    File(PathBuf, String),
    /// it can't be done safely where these are: they stay as they were
    LeftAlone,
}

/// What's being seen to, in the order the page tells it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    Safety,
    Notes,
    Downloads,
    Settings,
}

/// Called with what's being done, and how much of it is (bytes, of how many).
pub type Say<'a> = &'a dyn Fn(Stage, u64, u64);

/// Left over beyond what's copied, so the disk isn't filled to the brim.
const SPARE: u64 = 20_000_000;

// ----- the disk -----------------------------------------------------------------

/// Everything here that changes a file goes through this, a step at a time: the
/// tests cut it off after each one, as a power cut does.
#[derive(Default)]
pub struct Disk {
    steps: Cell<usize>,
    cut_at: Cell<Option<usize>>,
    dead: Cell<bool>,
    /// (tests) as much room as this
    free: Cell<Option<u64>>,
    /// (tests) after this many steps the disk says no, and goes on saying it
    /// to anything that's written
    full_at: Cell<Option<usize>>,
    /// (tests) a disk that can't change two names over in one go
    slow_swap: bool,
    /// the names in a folder as a stick sees them: the same in any case
    names: RefCell<HashMap<PathBuf, HashMap<String, PathBuf>>>,
}

fn cut() -> io::Error {
    io::Error::other("cut off")
}

impl Disk {
    fn step(&self) -> io::Result<()> {
        if self.dead.get() {
            return Err(cut());
        }
        self.steps.set(self.steps.get() + 1);
        if self.cut_at.get() == Some(self.steps.get()) {
            self.dead.set(true);
            return Err(cut());
        }
        Ok(())
    }

    /// A step that needs room.
    fn write_step(&self) -> io::Result<()> {
        self.step()?;
        match self.full_at.get() {
            Some(n) if self.steps.get() >= n => Err(io::Error::from(io::ErrorKind::StorageFull)),
            _ => Ok(()),
        }
    }

    fn room(&self, at: &Path) -> Option<u64> {
        self.free.get().or_else(|| room(at))
    }

    fn mkdir(&self, dir: &Path, made: &mut Vec<PathBuf>) -> io::Result<()> {
        if dir.is_dir() {
            return Ok(());
        }
        if let Some(p) = dir.parent() {
            self.mkdir(p, made)?;
        }
        self.write_step()?;
        std::fs::create_dir(dir)?;
        made.push(dir.to_path_buf());
        Ok(())
    }

    /// Writes a whole file or none: beside its place, then in it.
    fn write(&self, to: &Path, bytes: &[u8]) -> io::Result<()> {
        let part = to.with_file_name("moving.part");
        self.write_step()?;
        let mut f = std::fs::File::create(&part)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        crate::log::only_mine(&part);
        self.step()?;
        std::fs::rename(&part, to)
    }

    /// Copies a file whole or not at all, and reads it back.
    fn copy(&self, from: &Path, to: &Path) -> io::Result<()> {
        let part = to.with_file_name("moving.part");
        self.copy_by_way_of(&part, from, to).inspect_err(|_| {
            if !self.dead.get() {
                let _ = std::fs::remove_file(&part);
            }
        })
    }

    fn copy_by_way_of(&self, part: &Path, from: &Path, to: &Path) -> io::Result<()> {
        // (one that's being written to, like the log, gets another try)
        for _ in 0..3 {
            self.write_step()?;
            let mut r = std::fs::File::open(from)?;
            let meta = r.metadata()?;
            let mut w = std::fs::File::create(part)?;
            let mut buf = vec![0u8; 256 * 1024];
            let mut half = false;
            loop {
                let k = r.read(&mut buf)?;
                if k == 0 {
                    break;
                }
                if !half {
                    w.write_all(&buf[..k / 2])?;
                    // cut off here, half of it is there
                    self.write_step()?;
                    w.write_all(&buf[k / 2..k])?;
                    half = true;
                } else {
                    w.write_all(&buf[..k])?;
                }
            }
            w.sync_all()?;
            // (a stick can't, and doesn't have to)
            let _ = w.set_permissions(meta.permissions());
            let _ = meta.modified().and_then(|t| w.set_modified(t));
            // read from the disk, not from what's remembered of it
            forget(&w);
            drop(w);
            if same(from, part)? {
                self.step()?;
                return std::fs::rename(part, to);
            }
        }
        Err(io::Error::other("the copy isn’t the same"))
    }

    fn remove(&self, f: &Path) -> io::Result<()> {
        self.step()?;
        std::fs::remove_file(f)
    }

    fn rename(&self, a: &Path, b: &Path) -> io::Result<()> {
        self.step()?;
        std::fs::rename(a, b)
    }

    fn link(&self, to: &Path, at: &Path) -> io::Result<()> {
        self.write_step()?;
        #[cfg(unix)]
        return std::os::unix::fs::symlink(to, at);
        #[cfg(not(unix))]
        return Err(io::Error::other(format!("no links here: {} {}", to.display(), at.display())));
    }

    /// Two names change over in one go, where the disk can.
    fn swap(&self, a: &Path, b: &Path) -> io::Result<bool> {
        if self.slow_swap {
            return Ok(false);
        }
        self.step()?;
        Ok(swap(a, b))
    }

    /// What's called `name` in `dir`, in capitals or not: a stick takes "Hope"
    /// and "hope" for one.
    fn there(&self, dir: &Path, name: &str) -> Option<PathBuf> {
        let exact = dir.join(name);
        if exact.symlink_metadata().is_ok() {
            return Some(exact);
        }
        let mut all = self.names.borrow_mut();
        let names = all.entry(dir.to_path_buf()).or_insert_with(|| {
            std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| (e.file_name().to_string_lossy().to_lowercase(), e.path())).collect()
        });
        names.get(&name.to_lowercase()).filter(|p| p.symlink_metadata().is_ok()).cloned()
    }

    /// Sees to it that what's in `from` is in the folder, as `to` or beside it:
    /// a different file of that name stays, and this one is "… (2)". Returns
    /// where it is, and whether it's been put there now.
    fn put(&self, from: &Path, to: &Path, made: &mut Vec<PathBuf>) -> io::Result<(PathBuf, bool)> {
        let (Some(dir), Some(name)) = (to.parent(), to.file_name()) else { return Err(io::Error::from(io::ErrorKind::InvalidInput)) };
        self.mkdir(dir, made)?;
        let name = stick_name(&name.to_string_lossy());
        let (stem, end) = match name.rsplit_once('.') {
            Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
            _ => (name.clone(), String::new()),
        };
        for i in 1.. {
            let n = if i == 1 { name.clone() } else { format!("{stem} ({i}){end}") };
            match self.there(dir, &n) {
                Some(p) if p.is_file() && same(from, &p)? => return Ok((p, false)),
                Some(_) => {}
                None => {
                    let p = dir.join(&n);
                    self.copy(from, &p)?;
                    if let Some(names) = self.names.borrow_mut().get_mut(dir) {
                        names.insert(n.to_lowercase(), p.clone());
                    }
                    made.push(p.clone());
                    return Ok((p, true));
                }
            }
        }
        unreachable!()
    }
}

#[cfg(target_os = "linux")]
fn swap(a: &Path, b: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let c = |p: &Path| std::ffi::CString::new(p.as_os_str().as_bytes());
    let (Ok(a), Ok(b)) = (c(a), c(b)) else { return false };
    // SAFETY: two names that end in a zero, and nothing else is passed
    unsafe { libc::syscall(libc::SYS_renameat2, libc::AT_FDCWD, a.as_ptr(), libc::AT_FDCWD, b.as_ptr(), 2u32 /* RENAME_EXCHANGE */) == 0 }
}
#[cfg(not(target_os = "linux"))]
fn swap(_: &Path, _: &Path) -> bool {
    false
}

#[cfg(target_os = "linux")]
fn forget(f: &std::fs::File) {
    use std::os::fd::AsRawFd;
    // SAFETY: an open file's own number
    unsafe {
        libc::posix_fadvise(f.as_raw_fd(), 0, 0, libc::POSIX_FADV_DONTNEED);
    }
}
#[cfg(not(target_os = "linux"))]
fn forget(_: &std::fs::File) {}

/// Everything written to the disk `at` is on has reached it.
fn settle_disk(at: &Path) {
    #[cfg(target_os = "linux")]
    if let Ok(f) = std::fs::File::open(at) {
        use std::os::fd::AsRawFd;
        // SAFETY: an open file's own number
        unsafe {
            libc::syncfs(f.as_raw_fd());
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = at;
}

/// How much room there is where `at` is, or will be.
pub fn room(at: &Path) -> Option<u64> {
    use gtk::prelude::FileExt;
    let d = at.ancestors().find(|a| a.exists())?;
    let i = gtk::gio::File::for_path(d).query_filesystem_info("filesystem::free", gtk::gio::Cancellable::NONE).ok()?;
    i.has_attribute("filesystem::free").then(|| i.attribute_uint64("filesystem::free"))
}

/// Byte for byte.
pub fn same(a: &Path, b: &Path) -> io::Result<bool> {
    let (mut a, mut b) = (std::fs::File::open(a)?, std::fs::File::open(b)?);
    if a.metadata()?.len() != b.metadata()?.len() {
        return Ok(false);
    }
    let (mut x, mut y) = (vec![0u8; 256 * 1024], vec![0u8; 256 * 1024]);
    loop {
        let n = a.read(&mut x)?;
        if n == 0 {
            return Ok(b.read(&mut y)? == 0);
        }
        // (one that got shorter meanwhile isn't the same either)
        if b.read_exact(&mut y[..n]).is_err() || x[..n] != y[..n] {
            return Ok(false);
        }
    }
}

// ----- what's where -------------------------------------------------------------

/// A file under some folder, and its place there.
struct At {
    path: PathBuf,
    rel: PathBuf,
    /// not through a link to a folder elsewhere, whose files aren't ours to take
    own: bool,
}

#[derive(Default)]
struct Tree {
    files: Vec<At>,
    /// links to folders elsewhere
    links: Vec<PathBuf>,
}

/// Every file in `dir`, or the one file it is. What's neither a file nor a
/// folder, and a link to nothing, is left where it is.
fn tree(dir: &Path) -> Result<Tree, Why> {
    fn walk(dir: &Path, rel: &Path, own: bool, deep: usize, out: &mut Tree) -> Result<(), Why> {
        let no = |p: &Path, e: io::Error| Why::File(p.to_path_buf(), e.to_string());
        let mut all: Vec<PathBuf> = vec![];
        for e in std::fs::read_dir(dir).map_err(|e| no(dir, e))? {
            all.push(e.map_err(|e| no(dir, e))?.path());
        }
        all.sort();
        for p in all {
            let rel = rel.join(p.file_name().unwrap_or_default());
            let link = p.is_symlink();
            let Ok(m) = std::fs::metadata(&p) else {
                if link {
                    continue;
                }
                return Err(no(&p, io::Error::from(io::ErrorKind::PermissionDenied)));
            };
            if m.is_dir() {
                if deep > 24 {
                    return Err(no(&p, io::Error::other("the folders go round in a circle")));
                }
                walk(&p, &rel, own && !link, deep + 1, out)?;
                if link && own {
                    out.links.push(p);
                }
            } else if m.is_file() {
                out.files.push(At { path: p, rel, own });
            }
        }
        Ok(())
    }
    let mut out = Tree::default();
    if dir.is_dir() {
        walk(dir, Path::new(""), !dir.is_symlink(), 0, &mut out)?;
    } else if dir.is_file() {
        out.files.push(At { path: dir.to_path_buf(), rel: PathBuf::new(), own: true });
    }
    Ok(out)
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Download,
    /// this computer's own: settings and log
    Mine,
}

/// One of the old places, and where its things go.
#[derive(Debug, Clone)]
struct Unit {
    old: PathBuf,
    new: PathBuf,
    kind: Kind,
}

#[derive(Debug, PartialEq)]
enum State {
    /// nothing there, or a link to nothing
    Absent,
    /// a link to where its things are now
    Linked,
    There,
}

impl Unit {
    fn state(&self) -> State {
        if self.old.is_symlink() && std::fs::read_link(&self.old).is_ok_and(|t| t == self.new) {
            State::Linked
        } else if self.old.exists() {
            State::There
        } else {
            State::Absent
        }
    }

    fn beside(&self, end: &str) -> PathBuf {
        let mut n = self.old.file_name().unwrap_or_default().to_os_string();
        n.push(end);
        self.old.with_file_name(n)
    }
    /// the link, before it's in its place
    fn coming(&self) -> PathBuf {
        self.beside(".moving")
    }
    /// What was in the old place, till it's known to be in the folder; oldest
    /// first. (More than one, if 0.25 was opened just as a move was cut off.)
    fn asides(&self) -> Vec<PathBuf> {
        (1..100).map(|i| self.beside(&format!(".moved{i}"))).filter(|p| p.symlink_metadata().is_ok()).collect()
    }
    /// A name to put it aside under.
    fn next_aside(&self) -> PathBuf {
        let last = (1..100).rev().find(|i| self.beside(&format!(".moved{i}")).symlink_metadata().is_ok()).unwrap_or(0);
        self.beside(&format!(".moved{}", last + 1))
    }
    /// A link of the person's own to something that isn't there now.
    fn link_to_a_drive(&self) -> Option<PathBuf> {
        let to = std::fs::read_link(&self.old).ok().filter(|t| !self.old.exists() && *t != self.new)?;
        // (one of ours to where the folder was before isn't)
        let ours = self.new.components().rev().zip(to.components().rev()).take_while(|(a, b)| a == b).count() > 0 && to.components().any(|c| c.as_os_str() == crate::folder::APP_FILES);
        let themes = to.ends_with(crate::folder::themes_name()) && to.parent().is_some_and(|p| p.join(crate::folder::APP_FILES).exists());
        (!ours && !themes).then_some(to)
    }

    fn to(&self, rel: &Path) -> PathBuf {
        if rel.as_os_str().is_empty() {
            return self.new.clone();
        }
        let mut p = self.new.clone();
        p.extend(rel.components().map(|c| stick_name(&c.as_os_str().to_string_lossy())));
        p
    }
}

/// The old places, this computer's settings last: once those are a link, the
/// app finds the folder by it.
fn units(old: &Old, f: &Folder) -> Vec<Unit> {
    let dl = |o: PathBuf, n: PathBuf| Unit { old: o, new: n, kind: Kind::Download };
    let mut v: Vec<Unit> = ["step", "fathers", "wikipedia", "audio", "history.json"].iter().map(|n| dl(old.data.join(n), f.downloads().join(n))).collect();
    // the stories' own files are .md there, and in the notes folder they'd be
    // taken for notes: each gets another ending, and a link of its own
    let (from, to) = (old.data.join("stories/en"), f.downloads().join("stories/en"));
    if from.is_dir() {
        // (one that was cut off between two names has only the second)
        let name = |e: std::fs::DirEntry| {
            let n = e.file_name().to_string_lossy().into_owned();
            from.join(n.split_once(".md.mov").map_or(n.clone(), |(n, _)| format!("{n}.md")))
        };
        let mut words: Vec<PathBuf> = std::fs::read_dir(&from).into_iter().flatten().flatten().map(name).collect();
        words.sort();
        words.dedup();
        for p in words.into_iter().filter(|p| p.extension().is_some_and(|x| x == "md")) {
            let n = to.join(p.with_extension("txt").file_name().unwrap_or_default());
            v.push(dl(p, n));
        }
        v.extend(["pictures", "read"].iter().map(|n| dl(from.join(n), to.join(n))));
    }
    v.push(dl(old.data.join("themes"), f.root.join(crate::folder::themes_name())));
    v.push(dl(old.cache.clone(), f.cache()));
    v.push(Unit { old: old.state.clone(), new: f.mine(), kind: Kind::Mine });
    v.push(Unit { old: old.config.clone(), new: f.mine(), kind: Kind::Mine });
    // (where two are one place, the last has it)
    let at: Vec<PathBuf> = v.iter().map(|u| u.old.clone()).collect();
    let mut i = 0;
    v.retain(|u| {
        i += 1;
        !at[i..].contains(&u.old)
    });
    v
}

/// Finishes what was cut off between one name and the next, so an old place is
/// never missing. Before anything looks at the old places.
pub fn heal(old: &Old) {
    let nowhere = Folder { root: PathBuf::from("/"), computer: String::new() };
    for u in units(old, &nowhere) {
        // the link, where there is one: it was made after all was compared
        let Some(aside) = u.asides().pop() else { continue };
        let linked = u.coming().is_symlink() && u.coming().exists();
        if u.old.symlink_metadata().is_ok() {
            // 0.25 was opened in that blink, and began as if new: what it wrote
            // goes beside the rest, and isn't the one in use
            if !(linked && u.kind == Kind::Mine && u.old == old.config && !u.old.is_symlink()) || std::fs::rename(&u.old, u.next_aside()).is_err() {
                continue;
            }
        }
        let from = if linked { u.coming() } else { aside };
        let _ = std::fs::rename(from, &u.old);
    }
}

// ----- the move -----------------------------------------------------------------

fn why(e: io::Error, at: &Path, f: &Folder, disk: &Disk, need: u64) -> Why {
    let full = matches!(e.kind(), io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded);
    match e.kind() {
        _ if full => Why::Room { need, free: disk.room(&f.root).unwrap_or(0) },
        io::ErrorKind::ReadOnlyFilesystem => Why::Closed(f.root.clone()),
        io::ErrorKind::PermissionDenied if at.starts_with(&f.root) => Why::Closed(f.root.clone()),
        _ => Why::File(at.to_path_buf(), e.to_string()),
    }
}

/// Whether it can be done where these are, before anything is tried.
fn fit(old: &Old, f: &Folder, usual: &Path) -> Result<(), Why> {
    let root = &f.root;
    // a folder lent to a Flatpak through a window of the desktop's: nobody has
    // tried links into one
    let lent = root.starts_with("/run/user") && root.components().any(|c| c.as_os_str() == "doc");
    let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let inside = [&old.config, &old.data, &old.cache, &old.state].into_iter().any(|o| {
        !o.is_symlink() && (real(root).starts_with(real(o)) || real(o).starts_with(real(root)))
    });
    if !root.is_absolute() || lent || inside {
        return Err(Why::LeftAlone);
    }
    let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
    // somebody chose it, so it was there
    if (!root.exists() && root != usual) || crate::folder::waits_for_a_drive(root, &read("/etc/fstab"), &read("/proc/self/mountinfo")) {
        return Err(Why::Away(root.clone()));
    }
    Ok(())
}

/// What's been made in this run, to take away again if it comes to nothing.
struct Run<'a> {
    disk: &'a Disk,
    made: Vec<PathBuf>,
}

impl Run<'_> {
    fn undo(&self) {
        for p in self.made.iter().rev() {
            let part = p.with_file_name("moving.part");
            let _ = std::fs::remove_file(part);
            let _ = if p.is_dir() && !p.is_symlink() { std::fs::remove_dir(p) } else { std::fs::remove_file(p) };
        }
    }

    fn put(&mut self, from: &Path, to: &Path) -> io::Result<PathBuf> {
        self.disk.put(from, to, &mut self.made).map(|x| x.0)
    }

    /// Settings have one place, whatever's in it: what was there has a copy of
    /// its own by now.
    fn put_mine(&mut self, from: &Path, to: &Path) -> io::Result<PathBuf> {
        if let Some(d) = to.parent() {
            self.disk.mkdir(d, &mut self.made)?;
        }
        if !to.exists() {
            self.made.push(to.to_path_buf());
        } else if same(from, to)? {
            return Ok(to.to_path_buf());
        }
        self.disk.copy(from, to)?;
        Ok(to.to_path_buf())
    }
}

fn what_is_this() -> String {
    crate::i18n::t("These files belong to Bible, the app you read and study with.\n\nDownloads: what you downloaded, except the Bibles and books.\nComputers: the settings of each computer you use Bible on.\nCache and Import: what Bible works with.\n\nYour own notes, highlights, studies and themes aren’t in here. They’re in the folders beside this one.\n\nTo take everything with you, copy the whole folder this one is in. Best leave the files in here as they are: Bible needs them.\n")
}

fn write_identity(f: &Folder, disk: &Disk, i: &Identity) -> io::Result<()> {
    disk.write(&f.identity_file(), serde_json::to_string_pretty(i).unwrap_or_default().as_bytes())
}

/// Moves what's in the old places into the folder, and leaves links in them.
/// Also goes on with a move that was cut off, and takes in what 0.25 wrote in
/// an old place since. On an error, nothing is moved.
pub fn move_in(old: &Old, f: &Folder, usual: &Path, me: &Me, disk: &Disk, say: Say) -> Result<(), Why> {
    fit(old, f, usual)?;
    heal(old);
    let us = units(old, f);
    // (read before anything is written)
    let was = f.identity();
    let live = was.as_ref().is_some_and(|i| i.done);
    let mut all: Vec<(usize, At, PathBuf)> = vec![];
    if let Some(to) = us.iter().find_map(Unit::link_to_a_drive) {
        return Err(Why::Away(to));
    }
    let own_again = live && us.last().is_some_and(|u| u.state() == State::There);
    for (i, u) in us.iter().enumerate().filter(|(_, u)| u.state() == State::There) {
        for a in tree(&u.old)?.files {
            // (a log 0.25 began again doesn't take the place of this one's)
            let to = if live && u.old == old.state { f.safety().join(&a.rel) } else { u.to(&a.rel) };
            all.push((i, a, to));
        }
    }
    let size = |p: &Path| std::fs::metadata(p).map_or(0, |m| m.len());
    let need: u64 = all.iter().filter(|(_, a, to)| !to.exists() || size(to) != size(&a.path)).map(|(_, a, _)| size(&a.path)).sum();
    if let Some(free) = disk.room(&f.root) {
        if need + SPARE > free {
            return Err(Why::Room { need, free });
        }
    }

    let mut run = Run { disk, made: vec![] };
    let mut at = f.root.clone();
    let total: u64 = all.iter().map(|(_, a, _)| size(&a.path)).sum();
    // where each went
    let mut went: HashMap<PathBuf, PathBuf> = HashMap::new();
    let copied = (|| -> io::Result<()> {
        say(Stage::Safety, 0, total);
        disk.mkdir(&f.mine(), &mut run.made)?;
        if own_again {
            // settings in use here already (0.25 had its own again since)
            for e in std::fs::read_dir(f.mine())?.flatten().filter(|e| e.path().is_file() && e.path() != f.identity_file()) {
                run.put(&e.path(), &f.safety().join(e.file_name()))?;
            }
        }
        if was.is_none() {
            run.made.push(f.identity_file());
        }
        if !live {
            write_identity(f, disk, &Identity { machine: me.machine.clone(), from: me.from.clone(), done: false, moved: true })?;
        }
        if !f.says_what_it_is().exists() {
            run.made.push(f.says_what_it_is());
            disk.write(&f.says_what_it_is(), what_is_this().as_bytes())?;
        }
        for (i, a, _) in &all {
            let u = &us[*i];
            let to = if u.old == old.config { f.safety().join(&a.rel) } else if u.old == old.data.join("themes") { f.safety().join("themes").join(&a.rel) } else { continue };
            at = a.path.clone();
            run.put(&a.path, &to)?;
        }
        say(Stage::Notes, 0, total);
        let mut done = 0;
        for (i, a, to) in &all {
            at = a.path.clone();
            say(if us[*i].kind == Kind::Mine { Stage::Settings } else { Stage::Downloads }, done, total);
            let p = if us[*i].kind == Kind::Mine { run.put_mine(&a.path, to)? } else { run.put(&a.path, to)? };
            went.insert(a.path.clone(), p);
            done += size(&a.path);
        }
        say(Stage::Settings, total, total);
        // every link is made before the first is used: if one can't be, none is
        for u in us.iter().filter(|u| u.state() != State::Linked) {
            at = u.old.clone();
            let folder = if u.new.extension().is_some_and(|x| x == "json" || x == "txt") { u.new.parent().unwrap_or(&u.new) } else { &u.new };
            disk.mkdir(folder, &mut run.made)?;
            if let Some(d) = u.old.parent() {
                disk.mkdir(d, &mut run.made)?;
            }
            // what a move that was cut off left there, out of the way
            if std::fs::read_link(u.coming()).is_ok_and(|t| t == u.new) {
                disk.remove(&u.coming())?;
            } else if u.coming().symlink_metadata().is_ok() {
                disk.rename(&u.coming(), &u.next_aside())?;
            }
            run.made.push(u.coming());
            disk.link(&u.new, &u.coming())?;
        }
        settle_disk(&f.root);
        Ok(())
    })();
    let back = |run: &Run| {
        if !disk.dead.get() {
            run.undo();
            if let Some(i) = &was {
                let _ = write_identity(f, disk, i);
            }
        }
    };
    if let Err(e) = copied {
        let w = why(e, &at, f, disk, need);
        back(&run);
        return Err(w);
    }

    // everything's in the folder, twice looked at: now the old places
    // (and what was in each, if anything was)
    let mut changed: Vec<(&Unit, Option<PathBuf>)> = vec![];
    let switched = (|| -> io::Result<()> {
        for u in &us {
            at = u.old.clone();
            let there = match u.state() {
                State::Linked => continue,
                State::There => true,
                // (a link to nothing may be there)
                State::Absent => false,
            };
            if !there {
                disk.rename(&u.coming(), &u.old)?;
                changed.push((u, None));
                continue;
            }
            let aside = u.next_aside();
            if disk.swap(&u.coming(), &u.old)? {
                changed.push((u, Some(u.coming())));
                disk.rename(&u.coming(), &aside)?;
                changed.pop();
                changed.push((u, Some(aside.clone())));
            } else {
                disk.rename(&u.old, &aside)?;
                changed.push((u, Some(aside.clone())));
                disk.rename(&u.coming(), &u.old)?;
            }
            // what was written there since it was copied
            for a in tree(&aside).map_err(|w| io::Error::other(format!("{w:?}")))?.files {
                at = a.path.clone();
                let was_at = if a.rel.as_os_str().is_empty() { u.old.clone() } else { u.old.join(&a.rel) };
                match went.get(&was_at) {
                    Some(p) if same(&a.path, p)? => {}
                    Some(p) if run.made.contains(p) || u.kind == Kind::Mine => {
                        disk.copy(&a.path, p)?;
                    }
                    _ if u.kind == Kind::Mine => {
                        run.put_mine(&a.path, &u.to(&a.rel))?;
                    }
                    _ => {
                        run.put(&a.path, &u.to(&a.rel))?;
                    }
                }
            }
        }
        settle_disk(&f.root);
        us.iter().filter_map(|u| u.old.parent()).for_each(settle_disk);
        at = f.identity_file();
        write_identity(f, disk, &Identity { machine: me.machine.clone(), from: me.from.clone(), done: true, moved: true })
    })();
    if let Err(e) = switched {
        let w = why(e, &at, f, disk, need);
        if !disk.dead.get() {
            for (u, aside) in changed.iter().rev() {
                // (only ever the link, never what's in it)
                if u.state() == State::Linked {
                    let _ = std::fs::remove_file(&u.old);
                }
                if let Some(a) = aside {
                    let _ = std::fs::rename(a, &u.old);
                }
            }
            back(&run);
        }
        return Err(w);
    }
    // it's done, whatever comes of the tidying: the next open goes on with it
    for u in &us {
        // (cut off before it had its name)
        if u.coming().symlink_metadata().is_ok() {
            let _ = if std::fs::read_link(u.coming()).is_ok_and(|t| t == u.new) { disk.remove(&u.coming()) } else { disk.rename(&u.coming(), &u.next_aside()) };
        }
        for a in u.asides().into_iter().rev() {
            if let Err(e) = take_aside(u, &a, f, &mut run) {
                crate::log::error(&format!("the old {}: {e}", a.display()));
            }
        }
    }
    Ok(())
}

/// What was put aside goes, file by file, each once an identical one is in the
/// folder. What can't be read stays.
fn take_aside(u: &Unit, aside: &Path, f: &Folder, run: &mut Run) -> io::Result<()> {
    let linked = aside.is_symlink();
    let t = tree(aside).map_err(|w| io::Error::other(format!("{w:?}")))?;
    for a in &t.files {
        let to = u.to(&a.rel);
        let here = to.is_file() && same(&a.path, &to)?;
        if !here {
            // (older settings don't take the place of those in use)
            let to = if u.kind == Kind::Mine { f.safety().join(&a.rel) } else { to };
            run.put(&a.path, &to)?;
        }
        if a.own && !linked {
            run.disk.remove(&a.path)?;
        }
    }
    if linked {
        // somebody's own link to a folder elsewhere: that folder stays
        return run.disk.remove(aside);
    }
    for l in &t.links {
        run.disk.remove(l)?;
    }
    fn empty(d: &Path, disk: &Disk) -> io::Result<()> {
        for e in std::fs::read_dir(d)?.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())) {
            empty(&e.path(), disk)?;
        }
        disk.step()?;
        // (one with something left in it stays)
        let _ = std::fs::remove_dir(d);
        Ok(())
    }
    if aside.is_dir() { empty(aside, run.disk) } else { Ok(()) }
}

/// Whether there's anything in the old places: 0.25 was used again, or putting
/// things away was cut off.
pub fn left_over(old: &Old, f: &Folder) -> bool {
    units(old, f).iter().any(|u| u.state() == State::There || !u.asides().is_empty() || u.coming().symlink_metadata().is_ok())
}

// ----- a new install --------------------------------------------------------------

/// A folder for someone new here, or one that came from another computer: this
/// one gets its own place in it, and starts with the settings that go with you.
pub fn open_new(old: &Old, f: &Folder, me: &Me, disk: &Disk) -> io::Result<()> {
    let mut made = vec![];
    disk.mkdir(&f.mine(), &mut made)?;
    if !f.says_what_it_is().exists() {
        disk.write(&f.says_what_it_is(), what_is_this().as_bytes())?;
    }
    let mine = f.mine().join("config.json");
    if !mine.exists() {
        if let Some(c) = last_used(f).and_then(|t| crate::config::Config::going_with_you(&t, &f.root)) {
            disk.write(&mine, c.as_bytes())?;
        }
    }
    // (in the usual place it's found without)
    if let Err(e) = point(old, f, disk) {
        if f.root != crate::folder::usual() {
            return Err(e);
        }
        crate::log::error(&format!("no link to the folder: {e}"));
    }
    write_identity(f, disk, &Identity { machine: me.machine.clone(), from: me.from.clone(), done: true, moved: false })
}

/// The settings that go with you, from the computer last used with this folder.
pub fn last_used(f: &Folder) -> Option<String> {
    let mut all: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(f.computers())
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| *p != f.mine())
        .filter_map(|p| Some((std::fs::metadata(p.join("config.json")).ok()?.modified().ok()?, p.join("config.json"))))
        .collect();
    all.sort();
    std::fs::read_to_string(all.pop()?.1).ok()
}

/// The settings' old place leads to the folder, so it's found wherever it is.
fn point(old: &Old, f: &Folder, disk: &Disk) -> io::Result<()> {
    let u = units(old, f).pop().expect("the settings' place");
    if u.state() == State::Linked || !cfg!(unix) {
        return Ok(());
    }
    if let Some(d) = u.old.parent() {
        disk.mkdir(d, &mut vec![])?;
    }
    if u.old.is_dir() && !u.old.is_symlink() {
        // (an empty one, or what test mode left: nothing anyone set)
        let mut run = Run { disk, made: vec![] };
        take_aside(&u, &u.old, f, &mut run)?;
    }
    if u.coming().is_symlink() {
        disk.remove(&u.coming())?;
    }
    disk.link(&u.new, &u.coming())?;
    disk.rename(&u.coming(), &u.old)
}

// ----- two folders into one ---------------------------------------------------------

/// What came of bringing another folder in.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Came {
    /// files that weren't here
    pub new: usize,
    /// chapters with notes in both, now with the notes of both
    pub joined: usize,
    /// files that differ: both are here
    pub both: usize,
}

/// Brings everything in `from` into `to`. Nothing in `from` changes, and nothing
/// in `to` goes: a chapter with notes in both gets both, anything else that
/// differs is kept beside. Doing it twice adds nothing.
pub fn bring_in(from: &Path, to: &Path, disk: &Disk, say: Say) -> Result<Came, Why> {
    apart(from, to)?;
    bring_all_but(None, from, to, disk, say)
}

/// The same from a folder of the app's own inside this one: a file unpacked.
pub fn bring_apart(from: &Path, to: &Path, disk: &Disk, say: Say) -> Result<Came, Why> {
    bring_all_but(None, from, to, disk, say)
}

/// Neither is in the other.
fn apart(from: &Path, to: &Path) -> Result<(), Why> {
    let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    if real(from).starts_with(real(to)) || real(to).starts_with(real(from)) { Err(Why::LeftAlone) } else { Ok(()) }
}

/// Everything in a folder but what can be worked out again, each file with its
/// place in it.
pub fn worth_keeping(root: &Path) -> Result<Vec<(PathBuf, PathBuf)>, Why> {
    Ok(kept_files(root)?.into_iter().map(|a| (a.path, a.rel)).collect())
}

fn kept_files(root: &Path) -> Result<Vec<At>, Why> {
    let app = Path::new(crate::folder::APP_FILES);
    let mut all = tree(root)?.files;
    // (and a half isn't a file)
    all.retain(|a| !a.rel.starts_with(app.join("Cache")) && !a.rel.starts_with(app.join("Import/opening")) && a.path.file_name().is_some_and(|n| n != "moving.part"));
    Ok(all)
}

/// Whether it has anything of the app's in it, or notes.
pub fn looks_like_one(d: &Path) -> bool {
    use crate::folder::{chapters, studies};
    d.join(crate::folder::APP_FILES).is_dir() || chapters(d).is_dir() || studies(d).is_dir() || std::fs::read_dir(d).into_iter().flatten().flatten().any(|e| e.path().extension().is_some_and(|x| x == "md"))
}

/// How much is in a folder, in bytes.
pub fn size_of(d: &Path) -> u64 {
    tree(d).map_or(0, |t| t.files.iter().filter_map(|a| a.path.metadata().ok()).map(|m| m.len()).sum())
}

/// `but`: the computer whose own files the caller sees to.
fn bring_all_but(but: Option<&Folder>, from: &Path, to: &Path, disk: &Disk, say: Say) -> Result<Came, Why> {
    let f = Folder { root: to.to_path_buf(), computer: String::new() };
    let app = Path::new(crate::folder::APP_FILES);
    let mut all = kept_files(from)?;
    all.retain(|a| but.is_none_or(|f| !a.path.starts_with(f.mine())));
    let size = |p: &Path| std::fs::metadata(p).map_or(0, |m| m.len());
    let total: u64 = all.iter().map(|a| size(&a.path)).sum();
    let need: u64 = all.iter().filter(|a| size(&to.join(&a.rel)) != size(&a.path)).map(|a| size(&a.path)).sum();
    if let Some(free) = disk.room(to) {
        if need + SPARE > free {
            return Err(Why::Room { need, free });
        }
    }
    let (mut came, mut done, mut made) = (Came::default(), 0, vec![]);
    for a in &all {
        let stage = if a.rel.starts_with(app.join("Downloads")) { Stage::Downloads } else if a.rel.starts_with(app) { Stage::Settings } else { Stage::Notes };
        say(stage, done, total);
        done += size(&a.path);
        // (the person's own names stay as they gave them)
        let at = to.join(&a.rel);
        let mut one = || -> io::Result<()> {
            if at.is_file() {
                if same(&a.path, &at)? {
                    return Ok(());
                }
                if a.rel.starts_with(crate::folder::chapters(Path::new(""))) {
                    if let Some(news) = join_chapter(&a.path, &at, to, disk)? {
                        came.joined += usize::from(news);
                        return Ok(());
                    }
                }
                // (a log is only about the computer it's on)
                if a.rel.starts_with(app) && a.rel.extension().is_some_and(|x| x == "log") {
                    return Ok(());
                }
                if a.rel.starts_with(crate::folder::sync(Path::new(""))) && writes(&a.path).is_some() {
                    // the same computer's file, earlier or later: the later has it all
                    if writes(&a.path) > writes(&at) {
                        disk.copy(&a.path, &at)?;
                    }
                    return Ok(());
                }
            }
            let fresh = !at.exists();
            if fresh {
                if let Some(d) = at.parent() {
                    disk.mkdir(d, &mut made)?;
                }
                if disk.there(at.parent().unwrap_or(to), &a.rel.file_name().unwrap_or_default().to_string_lossy()).is_none() {
                    disk.copy(&a.path, &at)?;
                    came.new += 1;
                    return Ok(());
                }
            }
            if disk.put(&a.path, &at, &mut made)?.1 {
                came.both += 1;
            }
            Ok(())
        };
        one().map_err(|e| why(e, &a.path, &f, disk, need))?;
    }
    say(Stage::Settings, total, total);
    settle_disk(to);
    Ok(came)
}

/// How many times a computer's file in Sync has been written.
fn writes(p: &Path) -> Option<u64> {
    serde_json::from_slice::<serde_json::Value>(&std::fs::read(p).ok()?).ok()?.get("writes")?.as_u64()
}

/// The notes of both in one, where nothing of either is lost by it: a verse
/// highlighted in two colours isn't for us to settle. The one that was here is
/// kept in Sync too.
///
/// None if it can't be; else whether there was anything new in it.
fn join_chapter(from: &Path, at: &Path, root: &Path, disk: &Disk) -> io::Result<Option<bool>> {
    use bible_core::notes;
    let Some(text) = notes::read_text(at).ok().flatten() else { return Ok(None) };
    let field = |k: &str| text.lines().take(12).find_map(|l| l.strip_prefix(k)).map(|v| v.trim().to_string());
    let (Some(book), Some(chapter)) = (field("book:"), field("chapter:").and_then(|c| c.parse::<u16>().ok())) else { return Ok(None) };
    let Some(r) = bible_core::refs::parse(&format!("{book} {chapter}")) else { return Ok(None) };
    let (Ok(here), Ok(there)) = (notes::read_chapter(at, chapter), notes::read_chapter(from, chapter)) else { return Ok(None) };
    let clash = there.highlights.iter().any(|(v, c)| here.highlights.get(v).is_some_and(|h| h != c))
        || there.ranges.iter().any(|t| here.ranges.iter().any(|h| h != t && h.verse == t.verse && h.from < t.to && t.from < h.to));
    // (a field of the front matter with one thing here and another there)
    let n = notes::both(&here, &there);
    let front = |a: &notes::ChapterNotes, b: &notes::ChapterNotes| {
        let (mut x, mut y) = (notes::both(a, b).front, notes::both(b, a).front);
        x.sort();
        y.sort();
        x == y
    };
    if clash || (here.front != there.front && !there.front.is_empty() && !here.front.is_empty() && !front(&here, &there)) {
        return Ok(None);
    }
    if n == here {
        return Ok(Some(false));
    }
    let mut made = vec![];
    let mut aside = at.file_name().unwrap_or_default().to_os_string();
    aside.push(".old");
    disk.put(at, &crate::folder::sync(root).join("Set aside").join(aside), &mut made)?;
    disk.step()?;
    let links = text.contains("](bible://");
    notes::write_chapter(at, &r.book, r.chapter, &n, links)?;
    Ok(Some(true))
}

/// Puts everything in another folder (`to`), and has the app use that one. The
/// one it was in stays as it is.
pub fn change_folder(old: &Old, f: &Folder, to: &Path, me: &Me, disk: &Disk, say: Say) -> Result<(Folder, Came), Why> {
    if to.starts_with("/run/user") {
        return Err(Why::LeftAlone);
    }
    apart(&f.root, to)?;
    let came = bring_all_but(Some(f), &f.root, to, disk, say)?;
    let new = Folder { root: to.to_path_buf(), computer: f.computer.clone() };
    let moved = f.identity().is_some_and(|i| i.moved);
    let end = || -> io::Result<()> {
        // the settings as they are now, whatever was there
        let mut run = Run { disk, made: vec![] };
        disk.mkdir(&new.mine(), &mut run.made)?;
        for a in tree(&f.mine()).map_err(|w| io::Error::other(format!("{w:?}")))?.files {
            run.put_mine(&a.path, &new.mine().join(&a.rel))?;
        }
        write_identity(&new, disk, &Identity { machine: me.machine.clone(), from: me.from.clone(), done: true, moved })?;
        settle_disk(to);
        relink(old, f, &new, disk)
    };
    end().map_err(|e| why(e, to, &new, disk, 0))?;
    Ok((new, came))
}

/// What was a link into the one folder is a link into the other, each in one go.
fn relink(old: &Old, f: &Folder, new: &Folder, disk: &Disk) -> io::Result<()> {
    for (o, u) in units(old, f).into_iter().zip(units(old, new)) {
        if o.state() == State::Linked || (o.old == old.config && o.state() != State::There) {
            if u.coming().is_symlink() {
                disk.remove(&u.coming())?;
            }
            disk.link(&u.new, &u.coming())?;
            disk.rename(&u.coming(), &u.old)?;
        }
    }
    Ok(())
}

/// The folder `f` isn't where it was: from now on it's the one at `root`, found
/// again or begun.
pub fn lead_to(old: &Old, f: &Folder, root: &Path, me: &Me, disk: &Disk) -> io::Result<Folder> {
    let same = Folder { root: root.to_path_buf(), computer: f.computer.clone() };
    let new = if same.mine().join("config.json").exists() { same } else { Folder::at(root, me) };
    disk.mkdir(&new.mine(), &mut vec![])?;
    relink(old, f, &new, disk)?;
    if new.identity().is_none_or(|i| !i.done) {
        open_new(old, &new, me, disk)?;
    }
    // the settings say where it is too
    let mine = new.mine().join("config.json");
    if let Some(serde_json::Value::Object(mut c)) = std::fs::read(&mine).ok().and_then(|b| serde_json::from_slice(&b).ok()) {
        c.insert("notes_dir".into(), root.display().to_string().into());
        disk.write(&mine, serde_json::to_string_pretty(&c).unwrap_or_default().as_bytes())?;
    }
    Ok(new)
}

/// The folder the settings name, if it isn't this one: another was chosen in
/// 0.25 since.
pub fn chosen_since(f: &Folder) -> Option<PathBuf> {
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(f.mine().join("config.json")).ok()?).ok()?;
    Some(PathBuf::from(v.get("notes_dir")?.as_str()?)).filter(|d| *d != f.root && d.is_dir())
}

#[cfg(test)]
#[path = "gather/profiles.rs"]
mod profiles;
