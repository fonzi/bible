//! Test mode: "Start like a new install each time".
//!
//! When it's on, each launch runs in an empty profile of its own, made new
//! in a scratch folder, so the welcome, the downloads and the move from
//! e-Sword can be tried again and again. The person's own settings, Bibles
//! and notes are never read or touched. The scratch profile holds a made-up
//! Windows drive with e-Sword and theWord on it (bible-import's samples:
//! public-domain text, made-up notes), for the move from Windows.
//!
//! The switch itself is a file in the real settings folder, since the
//! settings the app sees in test mode are the scratch profile's.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

/// The file whose presence turns test mode on.
const MARK: &str = "start-fresh";
/// The made-up person on the made-up Windows drive.
pub const SAMPLE_USER: &str = "Pat";

static REAL: OnceLock<PathBuf> = OnceLock::new();
static ACTIVE: AtomicBool = AtomicBool::new(false);

/// The real settings folder, as it was before test mode moved things.
pub fn real_settings() -> PathBuf {
    REAL.get_or_init(|| {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("bible-app")
    })
    .clone()
}

/// Whether this launch should start fresh: `--fresh`, or the switch is on.
pub fn wanted(args: &[String]) -> bool {
    args.iter().any(|a| a == "--fresh") || real_settings().join(MARK).exists()
}

/// Whether this launch is running in test mode.
pub fn active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

/// Whether the switch is on for the next launches (`--fresh` aside).
pub fn is_on() -> bool {
    real_settings().join(MARK).exists()
}

/// Turns the switch on or off, in the real settings folder.
pub fn set(on: bool) -> std::io::Result<()> {
    let dir = real_settings();
    let mark = dir.join(MARK);
    if on {
        std::fs::create_dir_all(&dir)?;
        std::fs::write(&mark, "Bible starts like a new install while this file is here.\n")
    } else if mark.exists() {
        std::fs::remove_file(&mark)
    } else {
        Ok(())
    }
}

/// Where the scratch profile goes: a folder of its own for this user.
pub fn scratch() -> PathBuf {
    let who = std::env::var("USER").unwrap_or_else(|_| "user".into());
    std::env::temp_dir().join(format!("bible-fresh-{who}"))
}

/// The made-up Windows drive in the scratch profile, in test mode.
pub fn sample_windows() -> Option<PathBuf> {
    active().then(|| scratch().join("Windows drive"))
}

/// The home folder inside a scratch profile.
fn home(root: &Path) -> PathBuf {
    root.join("home")
}

/// Empties `root` and makes a new profile in it: a home folder with the
/// usual folders, and the made-up Windows drive beside it.
pub fn make(root: &Path) -> std::io::Result<()> {
    // only ever a folder this module made: never empty one that isn't ours
    if root.exists() && !root.join(".bible-fresh").exists() {
        return Err(std::io::Error::other(format!("{} isn't a test profile", root.display())));
    }
    if root.exists() {
        std::fs::remove_dir_all(root)?;
    }
    let h = home(root);
    for d in [".config", ".local/share", ".cache", "Documents"] {
        std::fs::create_dir_all(h.join(d))?;
    }
    std::fs::write(root.join(".bible-fresh"), "A test profile for Bible, made new at each launch.\n")?;
    bible_import::sample::windows_partition(&root.join("Windows drive"), SAMPLE_USER);
    // and a made-up Xiphos in the home folder
    bible_import::sample::xiphos(&h);
    Ok(())
}

/// Points the app at a new scratch profile. Call it first thing in `main`,
/// before any thread starts or any folder is looked up.
pub fn begin() -> std::io::Result<PathBuf> {
    let _ = real_settings(); // remember it before HOME moves
    let root = scratch();
    make(&root)?;
    let h = home(&root);
    std::env::set_var("HOME", &h);
    std::env::set_var("XDG_CONFIG_HOME", h.join(".config"));
    std::env::set_var("XDG_DATA_HOME", h.join(".local/share"));
    std::env::set_var("XDG_CACHE_HOME", h.join(".cache"));
    std::env::set_var("XDG_DOCUMENTS_DIR", h.join("Documents"));
    ACTIVE.store(true, Ordering::Relaxed);
    Ok(root)
}

/// Tests that flip the switch take turns, since it's one file.
#[cfg(test)]
pub static SWITCH: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_profile_is_empty_but_for_the_sample_windows_drive() {
        crate::testutil::isolate();
        let root = std::env::temp_dir().join(format!("bible-fresh-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        make(&root).unwrap();
        // something left from last time is gone the next time
        std::fs::write(home(&root).join(".config/left-over"), "x").unwrap();
        make(&root).unwrap();
        assert!(!home(&root).join(".config/left-over").exists());
        assert!(home(&root).join("Documents").is_dir());
        let es = root.join("Windows drive/Users").join(SAMPLE_USER).join("Documents/e-Sword");
        assert!(es.is_dir(), "the made-up e-Sword folder");
        let found = bible_import::places::scan(&[root.join("Windows drive")], 6);
        assert!(found.iter().any(|f| f.kind == bible_import::Kind::StudyNotes), "{found:?}");
        // a folder it didn't make is never emptied
        let other = std::env::temp_dir().join(format!("bible-not-fresh-{}", std::process::id()));
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(other.join("keep"), "x").unwrap();
        assert!(make(&other).is_err());
        assert!(other.join("keep").exists());
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&other);
    }

    #[test]
    fn the_switch_is_a_file_in_the_real_settings_folder() {
        crate::testutil::isolate();
        let _turn = SWITCH.lock().unwrap_or_else(|e| e.into_inner());
        set(true).unwrap();
        assert!(is_on());
        assert!(wanted(&[]));
        set(false).unwrap();
        assert!(!is_on());
        assert!(!wanted(&[]));
        assert!(wanted(&["bible-app".into(), "--fresh".into()]));
        set(false).unwrap(); // off twice is fine
    }
}
