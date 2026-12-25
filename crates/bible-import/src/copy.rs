//! The safe copy: before anything is read, the chosen files are copied into
//! a folder of the app's own, and only the copies are read. The originals
//! are opened read-only to copy them, and never changed.

use std::io;
use std::path::{Path, PathBuf};

/// How much the copy will take.
pub fn total_bytes(files: &[PathBuf]) -> u64 {
    files
        .iter()
        .map(|f| if is_module(f) { crate::xiphos::module_bytes(f) } else { std::fs::metadata(f).map(|m| m.len()).unwrap_or(0) })
        .sum()
}

/// A SWORD module of the person's own, by its ".conf": copied with its data.
fn is_module(f: &Path) -> bool {
    f.extension().is_some_and(|e| e == "conf") && crate::by_name(f).is_some_and(|(p, _, _)| p == crate::Program::Xiphos)
}

/// Copy `files` into `dest/<program>/`, keeping their names (a second file
/// of the same name gets " (2)"). Returns (original, copy) pairs. Each copy
/// is checked against its original's size; a short one is an error.
pub fn make_copy(files: &[PathBuf], dest: &Path) -> io::Result<Vec<(PathBuf, PathBuf)>> {
    let mut out = vec![];
    for f in files {
        let program = crate::by_name(f).map(|(p, _, _)| p.name()).unwrap_or("Other");
        let dir = dest.join(program);
        std::fs::create_dir_all(&dir)?;
        if is_module(f) {
            out.push((f.clone(), crate::xiphos::copy_module(f, &dir)?));
            continue;
        }
        let name = f.file_name().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no file name"))?;
        let mut to = dir.join(name);
        let mut n = 2;
        let print = crate::places::fingerprint(f);
        while to.exists() {
            // the same file copied before: that copy will do
            if print.is_some() && crate::places::fingerprint(&to) == print && crate::beside(f).is_empty() && crate::beside(&to).is_empty() {
                break;
            }
            let s = name.to_string_lossy();
            let (stem, ext) = s.split_once('.').unwrap_or((&s, ""));
            to = dir.join(if ext.is_empty() { format!("{stem} ({n})") } else { format!("{stem} ({n}).{ext}") });
            n += 1;
        }
        if to.exists() {
            out.push((f.clone(), to));
            continue;
        }
        let copied = std::fs::copy(f, &to)?;
        if copied != std::fs::metadata(f)?.len() {
            return Err(io::Error::other(format!("{} was not copied whole", f.display())));
        }
        // what the program hadn't put in the file yet, beside it
        for (p, end) in crate::beside(f) {
            let mut t = to.as_os_str().to_owned();
            t.push(end);
            std::fs::copy(p, t)?;
        }
        out.push((f.clone(), to));
    }
    Ok(out)
}

/// A file's name without its endings, and without the " (2)" a second copy
/// got here: the notes in it go by the name the person gave them.
pub(crate) fn own_stem(p: &Path) -> String {
    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("Notes");
    let (stem, ext) = name.split_once('.').unwrap_or((name, ""));
    let first = stem.strip_suffix(')').and_then(|s| s.rsplit_once(" (")).filter(|(_, n)| n.parse::<u32>().is_ok()).map(|(s, _)| s);
    match first {
        Some(s) if p.with_file_name(format!("{s}.{ext}")).exists() => s.to_string(),
        _ => stem.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_copy_is_whole_and_the_original_untouched() {
        let d = crate::tests_scratch("copy");
        let src = d.join("win");
        std::fs::create_dir_all(&src).unwrap();
        let notes = crate::sample::esword_study_notes(&src);
        let before = std::fs::read(&notes).unwrap();
        let mtime = std::fs::metadata(&notes).unwrap().modified().unwrap();
        // another of the same name, with other notes in it
        let other = d.join("usb/study.notx");
        std::fs::create_dir_all(other.parent().unwrap()).unwrap();
        std::fs::copy(&notes, &other).unwrap();
        rusqlite::Connection::open(&other).unwrap().execute_batch("CREATE TABLE More (x INT)").unwrap();
        let pairs = make_copy(&[notes.clone(), other, notes.clone()], &d.join("import")).unwrap();
        assert_eq!(pairs[2].1, pairs[0].1, "the same file again: its copy is there already");
        assert_eq!(pairs[0].1, d.join("import/e-Sword/study.notx"));
        assert_eq!(pairs[1].1, d.join("import/e-Sword/study (2).notx"), "a second of the same name");
        assert_eq!(std::fs::read(&pairs[0].1).unwrap(), before);
        assert_eq!(std::fs::read(&notes).unwrap(), before, "the original is unchanged");
        assert_eq!(std::fs::metadata(&notes).unwrap().modified().unwrap(), mtime);
        assert_eq!(total_bytes(&[notes.clone(), notes]), 2 * before.len() as u64);
        // and the copy reads the same
        assert_eq!(crate::read_verse_notes(&pairs[0].1).unwrap().len(), 3);
    }
}
