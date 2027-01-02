//! Everything in one file, and out of it again: the whole folder (`folder.rs`)
//! and those of the Bibles and books in `~/.sword` that may be passed on. It's
//! a plain .zip, so it can be looked into without the app.

use crate::folder::Folder;
use crate::gather::{self, Came, Disk, Say, Stage, Why};
use bible_sword::{install, Module};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// What the two parts are called in it.
const NOTES: &str = "Bible Notes";
const BIBLES: &str = "Bibles";

fn no(p: &Path) -> impl Fn(io::Error) -> Why + '_ {
    move |e| match e.kind() {
        io::ErrorKind::StorageFull => Why::Room { need: 0, free: gather::room(p).unwrap_or(0) },
        _ => Why::File(p.to_path_buf(), e.to_string()),
    }
}

/// Saves it all as `to`, and reads it back. Returns the titles of the works
/// that stay behind, since their licence doesn't let them be copied.
pub fn save(f: &Folder, works: &[Arc<Module>], to: &Path, say: Say) -> Result<Vec<String>, Why> {
    let mut part = to.as_os_str().to_os_string();
    part.push(".part");
    let part = PathBuf::from(part);
    let done = write(f, works, to, &part, say).and_then(|left| {
        whole(&part).map_err(no(&part))?;
        std::fs::rename(&part, to).map_err(no(to))?;
        Ok(left)
    });
    if done.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    done
}

fn write(f: &Folder, works: &[Arc<Module>], to: &Path, part: &Path, say: Say) -> Result<Vec<String>, Why> {
    let all: Vec<(PathBuf, PathBuf)> = gather::worth_keeping(&f.root)?.into_iter().filter(|(p, _)| p != to && p != part).collect();
    let size = |p: &Path| std::fs::metadata(p).map_or(0, |m| m.len());
    let total: u64 = all.iter().map(|(p, _)| size(p)).sum();
    let mut z = zip::ZipWriter::new(io::BufWriter::new(std::fs::File::create(part).map_err(no(part))?));
    let mut add = |from: &Path, name: String| -> io::Result<()> {
        let packed = from.extension().is_some_and(|x| ["mp3", "jpg", "png", "gz", "tgz", "zip", "ogg"].iter().any(|e| x.eq_ignore_ascii_case(e)));
        let mut how = zip::write::SimpleFileOptions::default()
            .compression_method(if packed { zip::CompressionMethod::Stored } else { zip::CompressionMethod::Deflated })
            .large_file(size(from) > u32::MAX as u64 / 2);
        if let Some(t) = std::fs::metadata(from).and_then(|m| m.modified()).ok().and_then(when) {
            how = how.last_modified_time(t);
        }
        z.start_file(name, how)?;
        io::copy(&mut std::fs::File::open(from)?, &mut z).map(|_| ())
    };
    let mut done = 0;
    for (p, rel) in &all {
        say(Stage::Notes, done, total);
        let name = rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
        add(p, format!("{NOTES}/{name}")).map_err(|e| if e.kind() == io::ErrorKind::StorageFull { no(part)(e) } else { no(p)(e) })?;
        done += size(p);
    }
    let mut left = vec![];
    let one = f.cache().join("one work.zip");
    for m in works {
        if !crate::carry::may_pass_on(m) {
            left.push(m.description());
            continue;
        }
        std::fs::create_dir_all(f.cache()).map_err(no(&one))?;
        let added = install::export_zip(m, &one).and_then(|_| add(&one, format!("{BIBLES}/{}.zip", m.name)));
        let _ = std::fs::remove_file(&one);
        added.map_err(no(part))?;
    }
    z.finish().map_err(|e| no(part)(io::Error::other(e)))?.into_inner().map_err(|e| no(part)(e.into_error()))?.sync_all().map_err(no(part))?;
    Ok(left)
}

/// A file's date, in the years a zip can say.
fn when(t: std::time::SystemTime) -> Option<zip::DateTime> {
    use chrono::{Datelike, Timelike};
    let d: chrono::DateTime<chrono::Utc> = t.into();
    zip::DateTime::from_date_and_time(u16::try_from(d.year()).ok()?, d.month() as u8, d.day() as u8, d.hour() as u8, d.minute() as u8, d.second() as u8).ok()
}

/// Reads every file in it to the end: each has a sum that's checked.
fn whole(p: &Path) -> io::Result<()> {
    let mut ar = zip::ZipArchive::new(std::fs::File::open(p)?).map_err(io::Error::other)?;
    for i in 0..ar.len() {
        io::copy(&mut ar.by_index(i).map_err(io::Error::other)?, &mut io::sink())?;
    }
    Ok(())
}

/// Brings everything in a saved file into the folder, and its Bibles and books
/// into `sword` where they aren't there yet. Returns what came, and the names
/// of the works.
pub fn open(file: &Path, f: &Folder, sword: &Path, have: &dyn Fn(&str) -> bool, disk: &Disk, say: Say) -> Result<(Came, Vec<String>), Why> {
    let out = f.app().join("Import").join("opening");
    let clear = || {
        if out.is_dir() && !out.is_symlink() {
            let _ = std::fs::remove_dir_all(&out);
        }
    };
    clear();
    let done = (|| {
        unpack(file, &out, say)?;
        let came = gather::bring_apart(&out.join(NOTES), &f.root, disk, say)?;
        let mut names = vec![];
        for e in std::fs::read_dir(out.join(BIBLES)).into_iter().flatten().flatten() {
            let name = e.path().file_stem().unwrap_or_default().to_string_lossy().into_owned();
            if !have(&name) {
                names.extend(install::import_zip(&e.path(), sword).map_err(no(&e.path()))?);
            }
        }
        Ok((came, names))
    })();
    clear();
    done
}

fn unpack(file: &Path, out: &Path, say: Say) -> Result<(), Why> {
    let bad = |e: zip::result::ZipError| Why::File(file.to_path_buf(), e.to_string());
    let mut ar = zip::ZipArchive::new(std::fs::File::open(file).map_err(no(file))?).map_err(bad)?;
    let mut total = 0u64;
    let mut ours = false;
    for i in 0..ar.len() {
        let e = ar.by_index_raw(i).map_err(bad)?;
        total = total.saturating_add(e.size());
        ours |= e.enclosed_name().is_some_and(|n| n.starts_with(NOTES));
    }
    if !ours {
        return Err(Why::File(file.to_path_buf(), crate::i18n::t("it isn’t a file Bible saved")));
    }
    // (there for a moment twice)
    if let Some(free) = gather::room(out).filter(|f| total.saturating_mul(2) > *f) {
        return Err(Why::Room { need: total.saturating_mul(2), free });
    }
    let mut done = 0;
    for i in 0..ar.len() {
        let mut e = ar.by_index(i).map_err(bad)?;
        // (no name may lead out of here)
        let Some(rel) = e.enclosed_name().filter(|n| n.starts_with(NOTES) || n.starts_with(BIBLES)) else { continue };
        if e.is_dir() {
            continue;
        }
        say(Stage::Safety, done, total);
        let to = out.join(rel);
        let size = e.size();
        let date = e.last_modified().and_then(|d| chrono::NaiveDate::from_ymd_opt(d.year() as i32, d.month() as u32, d.day() as u32)?.and_hms_opt(d.hour() as u32, d.minute() as u32, d.second() as u32));
        let mut one = || -> io::Result<()> {
            std::fs::create_dir_all(to.parent().unwrap_or(out))?;
            let mut w = std::fs::File::create(&to)?;
            let n = io::copy(&mut (&mut e).take(size.saturating_add(1)), &mut w)?;
            if n != size {
                return Err(io::Error::other("it isn’t as long as it says"));
            }
            if let Some(d) = date {
                let _ = w.set_modified(d.and_utc().into());
            }
            Ok(())
        };
        one().map_err(no(file))?;
        done += size;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nobody(_: Stage, _: u64, _: u64) {}

    fn work(root: &Path, name: &str, licence: &str) {
        let low = name.to_lowercase();
        std::fs::create_dir_all(root.join("mods.d")).unwrap();
        std::fs::create_dir_all(root.join("modules/lexdict/rawld").join(&low)).unwrap();
        std::fs::write(root.join(format!("mods.d/{low}.conf")), format!("[{name}]\nDataPath=./modules/lexdict/rawld/{low}/{low}\nModDrv=RawLD\nDescription={name}\nDistributionLicense={licence}\n")).unwrap();
        for e in ["idx", "dat"] {
            std::fs::write(root.join(format!("modules/lexdict/rawld/{low}/{low}.{e}")), name).unwrap();
        }
    }

    #[test]
    fn everything_goes_in_one_file_and_comes_out_on_another_computer() {
        crate::testutil::isolate();
        let d = std::env::temp_dir().join(format!("bible-onefile-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let of = |n: &str| Folder { root: d.join(n).join(NOTES), computer: format!("{n}-1") };
        let (a, b) = (of("desk"), of("laptop"));
        let put = |p: PathBuf, t: &str| {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, t).unwrap();
        };
        put(a.root.join("Bible/43 John/John 03.md"), "## 3:16\nthe gift\n");
        put(a.root.join("Ἀγάπη, why?.md"), "love\n");
        put(a.downloads().join("audio/x/John/003.mp3"), "mp3");
        put(a.mine().join("config.json"), "{}");
        put(a.cache().join("crossrefs/x.tsv"), "worked out");
        put(b.root.join("Bible/43 John/John 03.md"), "## 3:5\nwater\n");
        let old = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
        std::fs::File::options().write(true).open(a.root.join("Ἀγάπη, why?.md")).unwrap().set_modified(old).unwrap();
        let (from, to) = (d.join("desk/.sword"), d.join("laptop/.sword"));
        work(&from, "Free", "Public Domain");
        work(&from, "Bought", "Copyrighted");
        let lib = bible_sword::Library::scan_roots(&[(from, true)]);
        let file = d.join("All of it.zip");
        assert_eq!(save(&a, &lib.modules, &file, &nobody).unwrap(), ["Bought"], "said, not taken along");
        assert!(!a.cache().join("one work.zip").exists());
        let (came, works) = open(&file, &b, &to, &|_| false, &Disk::default(), &nobody).unwrap();
        assert_eq!(works, ["free"]);
        assert!(to.join("modules/lexdict/rawld/free/free.dat").exists() && !to.join("mods.d/bought.conf").exists());
        assert!(came.new >= 3, "{came:?}");
        let t = |p: PathBuf| std::fs::read_to_string(p).unwrap();
        assert_eq!(t(b.root.join("Ἀγάπη, why?.md")), "love\n");
        assert_eq!(std::fs::metadata(b.root.join("Ἀγάπη, why?.md")).unwrap().modified().unwrap(), old, "and its date");
        assert_eq!(t(b.downloads().join("audio/x/John/003.mp3")), "mp3");
        assert!(t(b.root.join("Bible/43 John/John 03.md")).contains("water"));
        let all: String = std::fs::read_dir(b.root.join("Bible/43 John")).unwrap().flatten().map(|e| t(e.path())).collect();
        assert!(all.contains("gift"), "the notes of both");
        assert!(!b.app().join("Import/opening").exists() && !b.cache().exists());
        // again: nothing more
        assert_eq!(open(&file, &b, &to, &|_| true, &Disk::default(), &nobody).unwrap(), (Came::default(), vec![]));
        // one cut short, or that's something else, brings nothing
        let bytes = std::fs::read(&file).unwrap();
        std::fs::write(d.join("half.zip"), &bytes[..bytes.len() / 2]).unwrap();
        for f in ["half.zip", "none.zip"] {
            assert!(matches!(open(&d.join(f), &b, &to, &|_| true, &Disk::default(), &nobody), Err(Why::File(..))), "{f}");
        }
        assert!(matches!(save(&a, &[], &d.join("no/such/place.zip"), &nobody), Err(Why::File(..))));
        let _ = std::fs::remove_dir_all(d);
    }
}
