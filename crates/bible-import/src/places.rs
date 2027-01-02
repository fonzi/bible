//! Where to look: Windows partitions on this computer, Wine and Bottles
//! folders, USB sticks, and the person's own Documents and Downloads. We
//! never search a whole drive: only the folders where e-Sword, theWord and
//! MySword keep their files, found by name.

use crate::{identify, Found};
use std::path::{Path, PathBuf};

/// A disk partition, as `lsblk` lists it.
#[derive(Debug, Clone, PartialEq)]
pub struct Partition {
    /// "/dev/sda3"
    pub device: String,
    pub label: Option<String>,
    pub bytes: u64,
    pub fstype: String,
    /// where it's open, if it is
    pub mount: Option<PathBuf>,
}

impl Partition {
    /// Windows keeps its files on NTFS.
    pub fn is_windows_kind(&self) -> bool {
        matches!(self.fstype.as_str(), "ntfs" | "ntfs3" | "ntfs-3g")
    }
}

/// The partitions in `lsblk -J -b -o PATH,FSTYPE,LABEL,SIZE,MOUNTPOINT` output.
pub fn parse_lsblk(json: &str) -> Vec<Partition> {
    fn walk(v: &serde_json::Value, out: &mut Vec<Partition>) {
        if let Some(list) = v.as_array() {
            for d in list {
                let s = |k: &str| d.get(k).and_then(|x| x.as_str()).map(str::to_string);
                if let (Some(device), Some(fstype)) = (s("path"), s("fstype")) {
                    let bytes = d.get("size").and_then(|x| x.as_u64().or_else(|| x.as_str().and_then(|s| s.parse().ok()))).unwrap_or(0);
                    out.push(Partition { device, label: s("label"), bytes, fstype, mount: s("mountpoint").map(PathBuf::from) });
                }
                if let Some(kids) = d.get("children") {
                    walk(kids, out);
                }
            }
        }
    }
    let mut out = vec![];
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(json) {
        if let Some(b) = v.get("blockdevices") {
            walk(b, &mut out);
        }
    }
    out
}

/// The NTFS partitions on this computer, open or not.
pub fn windows_partitions() -> Vec<Partition> {
    let out = std::process::Command::new("lsblk").args(["-J", "-b", "-o", "PATH,FSTYPE,LABEL,SIZE,MOUNTPOINT"]).output();
    match out {
        Ok(o) if o.status.success() => parse_lsblk(&String::from_utf8_lossy(&o.stdout)).into_iter().filter(|p| p.is_windows_kind()).collect(),
        _ => vec![],
    }
}

/// Does this folder look like the top of a Windows installation?
pub fn looks_like_windows(root: &Path) -> bool {
    ["Windows", "Users", "Program Files", "Documents and Settings"].iter().any(|d| root.join(d).is_dir())
}

/// The `drive_c` folders of Wine, Bottles and CrossOver under `home`.
pub fn wine_drives(home: &Path) -> Vec<PathBuf> {
    let mut out = vec![home.join(".wine").join("drive_c")];
    for parent in [
        home.join(".local/share/wineprefixes"),
        home.join(".var/app/com.usebottles.bottles/data/bottles/bottles"),
        home.join(".local/share/bottles/bottles"),
        home.join(".cxoffice"),
    ] {
        if let Ok(rd) = std::fs::read_dir(parent) {
            out.extend(rd.flatten().map(|e| e.path().join("drive_c")));
        }
    }
    out.retain(|p| p.is_dir());
    out
}

fn children(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_dir() && !p.is_symlink()).collect()).unwrap_or_default()
}

/// A folder named for one of the three programs.
fn program_folder(p: &Path) -> bool {
    let n = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase().replace([' ', '-', '_'], "");
    n.contains("esword") || n.contains("theword") || n.contains("mysword")
}

/// The program folders inside a Windows installation (a partition or Wine's
/// drive_c): under each user's Documents and AppData, and under Program Files.
pub fn program_folders(windows: &Path) -> Vec<PathBuf> {
    let mut parents = vec![windows.join("Program Files"), windows.join("Program Files (x86)")];
    // "users" is Wine's spelling; where the disk ignores case (macOS,
    // Windows) asking for it finds "Users" again, so go by the names that
    // are really there
    let names: Vec<String> = std::fs::read_dir(windows).map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    for users in ["Users", "users", "Documents and Settings"] {
        if !names.iter().any(|n| n == users) {
            continue;
        }
        for u in children(&windows.join(users)) {
            for sub in ["Documents", "My Documents", "AppData/Roaming", "AppData/Local", "Application Data"] {
                parents.push(u.join(sub));
            }
            // OneDrive may keep Documents (under its name in any language)
            for one in children(&u).into_iter().filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("OneDrive"))) {
                parents.extend(children(&one));
                parents.push(one);
            }
        }
    }
    let mut out: Vec<PathBuf> = parents.iter().flat_map(|p| children(p)).filter(|p| program_folder(p)).collect();
    out.sort();
    out.dedup();
    out
}

/// The person's Documents, Downloads and Desktop by the names they have in
/// their language ("Dokumente"), from ~/.config/user-dirs.dirs.
fn user_dirs(home: &Path) -> Vec<PathBuf> {
    let text = std::fs::read_to_string(home.join(".config/user-dirs.dirs")).unwrap_or_default();
    text.lines()
        .filter_map(|l| l.trim().split_once('='))
        .filter(|(k, _)| ["XDG_DOCUMENTS_DIR", "XDG_DOWNLOAD_DIR", "XDG_DESKTOP_DIR"].contains(k))
        .map(|(_, v)| {
            let v = v.trim_matches('"');
            v.strip_prefix("$HOME").map(|r| home.join(r.trim_start_matches('/'))).unwrap_or_else(|| PathBuf::from(v))
        })
        .collect()
}

/// Every folder worth looking in, given the open Windows partitions.
pub fn search_roots(home: &Path, partitions: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = vec![];
    for w in partitions.iter().cloned().chain(wine_drives(home)) {
        out.extend(program_folders(&w));
    }
    // files copied to the home folder or a USB stick, by hand
    for p in ["Documents", "Downloads", "Desktop"].map(|d| home.join(d)).into_iter().chain(user_dirs(home)) {
        if p.is_dir() && p != home && !out.contains(&p) {
            out.push(p);
        }
    }
    let user = home.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    for media in [PathBuf::from("/media").join(&user), PathBuf::from("/run/media").join(&user)] {
        out.extend(children(&media));
    }
    out
}

/// A file's size and a hash of all of it: two backups of the same notes can
/// differ only near the end, and both must come over.
pub(crate) fn fingerprint(p: &Path) -> Option<String> {
    use std::hash::Hasher;
    use std::io::Read;
    let mut f = std::fs::File::open(p).ok()?;
    let mut buf = vec![0; 1 << 20];
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let mut len = 0;
    loop {
        match f.read(&mut buf).ok()? {
            0 => return Some(format!("{len}:{:x}", h.finish())),
            n => {
                h.write(&buf[..n]);
                len += n;
            }
        }
    }
}

/// The files in these folders (and their folders, `depth` deep), each
/// identified; the person's own work first.
pub fn scan(roots: &[PathBuf], depth: usize) -> Vec<Found> {
    let mut found = vec![];
    let mut seen = std::collections::HashSet::new();
    for r in roots {
        walk(r, depth, &mut found, &mut seen);
    }
    found.sort_by(|a, b| (!a.kind.is_own_work(), a.program, a.kind, &a.title).cmp(&(!b.kind.is_own_work(), b.program, b.kind, &b.title)));
    found
}

/// `scan`, and Xiphos's things in the home folder (kept in hidden folders
/// the scan doesn't look in), each once.
pub fn scan_all(home: &Path, roots: &[PathBuf], depth: usize) -> Vec<Found> {
    let mut found = scan(roots, depth);
    for x in crate::xiphos::find(home) {
        if !found.iter().any(|f| f.path == x.path) {
            found.push(x);
        }
    }
    found.sort_by(|a, b| (!a.kind.is_own_work(), a.program, a.kind, &a.title).cmp(&(!b.kind.is_own_work(), b.program, b.kind, &b.title)));
    found
}

fn walk(dir: &Path, depth: usize, found: &mut Vec<Found>, seen: &mut std::collections::HashSet<String>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            // (nor in the app's own copies of what was brought over before)
            let hidden = p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with('.') || n == bible_core::notes::APP_FILES);
            if depth > 0 && !hidden {
                walk(&p, depth - 1, found, seen);
            }
        } else if ft.is_file() && crate::by_name(&p).is_some() {
            // the same file twice (a backup copy in another folder) counts once
            let module = p.extension().is_some_and(|e| e == "conf");
            let key = if module { crate::xiphos::module_print(&p) } else { fingerprint(&p) }.unwrap_or_else(|| p.to_string_lossy().into_owned());
            if seen.insert(key) {
                if let Some(f) = identify(&p) {
                    found.push(f);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Kind, Program};

    #[test]
    fn lsblk_lists_partitions_and_windows_ones_are_ntfs() {
        let json = r#"{"blockdevices":[{"path":"/dev/sda","fstype":null,"label":null,"size":500107862016,"mountpoint":null,"children":[
            {"path":"/dev/sda1","fstype":"vfat","label":"SYSTEM","size":104857600,"mountpoint":"/boot/efi"},
            {"path":"/dev/sda3","fstype":"ntfs","label":"Windows","size":254000000000,"mountpoint":null},
            {"path":"/dev/sda4","fstype":"ntfs","label":"Data","size":"466000000000","mountpoint":"/run/media/fonzi/Data"},
            {"path":"/dev/sda5","fstype":"ext4","label":null,"size":100000000000,"mountpoint":"/"}]}]}"#;
        let parts = parse_lsblk(json);
        let win: Vec<_> = parts.iter().filter(|p| p.is_windows_kind()).collect();
        assert_eq!(win.len(), 2);
        assert_eq!((win[0].label.as_deref(), win[0].bytes, win[0].mount.is_none()), (Some("Windows"), 254000000000, true), "not open yet");
        assert_eq!(win[1].mount.as_deref(), Some(Path::new("/run/media/fonzi/Data")));
        assert_eq!(win[1].bytes, 466000000000, "sizes as strings too");
        assert!(parse_lsblk("not json").is_empty());
    }

    #[test]
    fn a_windows_partition_is_searched_only_in_the_programs_folders() {
        let d = crate::tests_scratch("places");
        let root = crate::sample::windows_partition(&d.join("part"), "fonzi");
        // something that isn't ours, which must not be looked at
        std::fs::create_dir_all(root.join("Users/fonzi/Documents/Taxes")).unwrap();
        std::fs::write(root.join("Users/fonzi/Documents/Taxes/2025.notx"), "not ours").unwrap();
        assert!(looks_like_windows(&root));
        let folders = program_folders(&root);
        assert_eq!(folders.len(), 2, "{folders:?}");
        let found = scan(&folders, 2);
        assert!(found.iter().all(|f| !f.path.to_string_lossy().contains("Taxes")));
        // own work first: study notes, topic notes
        assert!(found[0].kind.is_own_work() && found[1].kind.is_own_work(), "{found:?}");
        let es: Vec<_> = found.iter().filter(|f| f.program == Program::ESword).collect();
        assert_eq!(es.len(), 8, "notes, topics, prayers, memory verses, a verse list, a commentary and two Bibles");
        assert_eq!(es.iter().filter(|f| f.locked).count(), 1, "the locked Bible is found, and marked");
        assert!(found.iter().any(|f| f.program == Program::TheWord && f.kind == Kind::Bible && f.count == 7957));
    }

    #[test]
    fn a_backup_copy_of_the_same_file_is_found_once() {
        let d = crate::tests_scratch("dupes");
        let a = d.join("e-Sword");
        let b = d.join("e-Sword backup");
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        let notes = crate::sample::esword_study_notes(&a);
        std::fs::copy(&notes, b.join("study.notx")).unwrap();
        crate::sample::esword_topic_notes(&b);
        let found = scan(&[a, b], 1);
        assert_eq!(found.iter().filter(|f| f.kind == Kind::StudyNotes).count(), 1, "{found:?}");
        assert_eq!(found.len(), 2);
    }

    #[test]
    fn xiphos_is_looked_for_in_the_home_folder_too() {
        let d = crate::tests_scratch("places-xiphos");
        let home = d.join("home");
        crate::sample::xiphos(&home);
        let found = scan_all(&home, &search_roots(&home, &[]), 2);
        let xi: Vec<_> = found.iter().filter(|f| f.program == Program::Xiphos).collect();
        assert_eq!(xi.len(), 5, "the StudyPad file in Documents is found once: {xi:?}");
        assert_eq!(found.iter().filter(|f| matches!(f.program, Program::BibleTime | Program::Sword)).count(), 2);
    }

    #[test]
    fn wine_and_the_home_folder_are_looked_in() {
        let d = crate::tests_scratch("wine");
        let home = d.join("home/fonzi");
        let drive = home.join(".wine/drive_c");
        crate::sample::esword_study_notes(&{
            let p = drive.join("users/fonzi/Documents/e-Sword");
            std::fs::create_dir_all(&p).unwrap();
            p
        });
        std::fs::create_dir_all(home.join("Downloads")).unwrap();
        crate::sample::mysword_journal(&home.join("Downloads"));
        let roots = search_roots(&home, &[]);
        assert!(roots.iter().any(|r| r.ends_with("e-Sword")), "{roots:?}");
        let found = scan(&roots, 2);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found.iter().any(|f| f.program == Program::MySword && f.kind == Kind::Journal));
    }
}
