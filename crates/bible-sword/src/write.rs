//! Writing the two kinds of SWORD module people make themselves: a personal
//! commentary (RawFiles: one file per verse) and a general book of sections
//! (RawGenBook: prayer lists and journals). Used for the samples that test
//! bringing Xiphos's over, and the test mode's made-up Xiphos.

use std::fs;
use std::io;
use std::path::Path;

/// A personal commentary in `dir`: each verse's text in its own numbered
/// file, named in a RawCom index (ot/ot.vss, nt/nt.vss).
pub fn personal(dir: &Path, v11n: &bible_core::v11n::System, notes: &[(&str, u16, u16, &str)]) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let mut index: [Vec<u8>; 2] = [vec![], vec![]];
    let mut data: [Vec<u8>; 2] = [vec![], vec![]];
    let mut at: [Vec<(usize, String)>; 2] = [vec![], vec![]];
    for (i, (book, chapter, verse, text)) in notes.iter().enumerate() {
        let slot = v11n.slot_for(book, *chapter, *verse).ok_or_else(|| io::Error::other(format!("no {book} {chapter}:{verse}")))?;
        let name = format!("{i:07}");
        fs::write(dir.join(&name), text)?;
        at[(slot.testament - 1) as usize].push((slot.index, name));
    }
    for t in 0..2 {
        let slots = at[t].iter().map(|(i, _)| *i).max().map(|m| m + 1).unwrap_or(0);
        for s in 0..slots {
            match at[t].iter().find(|(i, _)| *i == s) {
                Some((_, name)) => {
                    index[t].extend((data[t].len() as u32).to_le_bytes());
                    index[t].extend((name.len() as u16).to_le_bytes());
                    data[t].extend(name.as_bytes());
                }
                None => index[t].extend([0u8; 6]),
            }
        }
        let pre = if t == 0 { "ot" } else { "nt" };
        fs::write(dir.join(format!("{pre}.vss")), &index[t])?;
        fs::write(dir.join(pre), &data[t])?;
    }
    fs::write(dir.join("incfile"), (notes.len() as u32 + 1).to_le_bytes())?;
    Ok(())
}

/// A general book at `prefix` (.idx, .dat, .bdt) of sections given by their
/// paths ("/Growth", "/Outline/Point 1"), in reading order, each parent
/// before its children.
pub fn genbook(prefix: &Path, sections: &[(&str, &str)]) -> io::Result<()> {
    if let Some(d) = prefix.parent() {
        fs::create_dir_all(d)?;
    }
    // node 0 is the unnamed root
    let mut names = vec![String::new()];
    let mut parents: Vec<i32> = vec![-1];
    let mut paths = vec![String::new()];
    let mut texts = vec![String::new()];
    for (path, text) in sections {
        let path = path.trim_end_matches('/');
        let (up, name) = path.rsplit_once('/').unwrap_or(("", path));
        let parent = paths.iter().position(|p| p == up).ok_or_else(|| io::Error::other(format!("{path}: its parent comes first")))?;
        names.push(name.to_string());
        parents.push(parent as i32);
        paths.push(path.to_string());
        texts.push(text.to_string());
    }
    let n = names.len();
    let first_child = |p: usize| (0..n).find(|&i| parents[i] == p as i32).map(|i| (i * 4) as i32).unwrap_or(-1);
    let next_sibling = |i: usize| (i + 1..n).find(|&j| parents[j] == parents[i]).map(|j| (j * 4) as i32).unwrap_or(-1);
    let (mut idx, mut dat, mut bdt) = (vec![], vec![], vec![]);
    for i in 0..n {
        idx.extend((dat.len() as u32).to_le_bytes());
        let parent = if parents[i] < 0 { -1 } else { parents[i] * 4 };
        dat.extend(parent.to_le_bytes());
        dat.extend(next_sibling(i).to_le_bytes());
        dat.extend(first_child(i).to_le_bytes());
        dat.extend(names[i].as_bytes());
        dat.push(0);
        dat.extend(8u16.to_le_bytes());
        dat.extend((bdt.len() as u32).to_le_bytes());
        dat.extend((texts[i].len() as u32).to_le_bytes());
        bdt.extend(texts[i].as_bytes());
    }
    let p = prefix.display().to_string();
    fs::write(format!("{p}.idx"), idx)?;
    fs::write(format!("{p}.dat"), dat)?;
    fs::write(format!("{p}.bdt"), bdt)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("bible-sword-write-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_personal_commentary_reads_back_verse_by_verse() {
        let root = scratch("personal");
        fs::create_dir_all(root.join("mods.d")).unwrap();
        fs::write(
            root.join("mods.d/personal.conf"),
            "[Personal]\nDataPath=./modules/comments/rawfiles/personal/\nModDrv=RawFiles\nSourceType=ThML\nDescription=Personal Commentary\n",
        )
        .unwrap();
        personal(
            &root.join("modules/comments/rawfiles/personal"),
            bible_core::v11n::kjv(),
            &[("Gen", 1, 1, "<b>In the beginning</b>: before time."), ("John", 3, 16, "Love <i>first</i>."), ("John", 3, 17, "Not to condemn.")],
        )
        .unwrap();
        let lib = crate::Library::scan_roots(&[(root.clone(), true)]);
        let m = lib.get("Personal").expect("the personal commentary is found");
        assert_eq!(m.kind, crate::Kind::Commentary);
        assert!(m.is_readable());
        assert_eq!(m.raw_entry("John", 3, 16).as_deref(), Some("Love <i>first</i>."));
        assert_eq!(m.raw_entry("Gen", 1, 1).as_deref(), Some("<b>In the beginning</b>: before time."));
        assert_eq!(m.raw_entry("John", 3, 17).as_deref(), Some("Not to condemn."));
        assert_eq!(m.raw_entry("John", 3, 15), None, "a verse with no note");
        // an entry naming a file outside the folder is never read
        let nt = root.join("modules/comments/rawfiles/personal/nt");
        let mut data = fs::read(&nt).unwrap();
        data[..7].copy_from_slice(b"../conf");
        fs::write(&nt, data).unwrap();
        let lib = crate::Library::scan_roots(&[(root, true)]);
        assert_eq!(lib.get("Personal").unwrap().raw_entry("John", 3, 16), None);
    }

    #[test]
    fn a_general_book_reads_back_its_sections_in_order() {
        let d = scratch("genbook");
        let prefix = d.join("Prayers");
        genbook(&prefix, &[("/Growth", "<b>For Growth</b><br/>Patience."), ("/Health", "Mum's knee."), ("/Outline", ""), ("/Outline/Point 1", "First.")]).unwrap();
        let b = crate::genbook::GenBook::open(&prefix).unwrap();
        let paths: Vec<&str> = b.nodes.iter().map(|n| n.path.as_str()).collect();
        assert_eq!(paths, ["", "/Growth", "/Health", "/Outline", "/Outline/Point 1"]);
        assert_eq!(b.text(1).as_deref(), Some("<b>For Growth</b><br/>Patience."));
        assert_eq!(b.text(4).as_deref(), Some("First."));
        assert_eq!(b.nodes[4].depth, 2);
        assert!(genbook(&prefix, &[("/A/B", "orphan")]).is_err(), "a section's parent comes first");
    }
}
