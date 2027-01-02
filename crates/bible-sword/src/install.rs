//! Remote module sources (SWORD "raw" repositories over HTTPS): fetching the
//! catalogue, installing and removing modules.

use crate::conf::{decode, Conf};
use crate::module::{user_root, Module};
use flate2::read::GzDecoder;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub name: String,
    /// Base URL of the raw repository, e.g. https://crosswire.org/ftpmirror/pub/sword/raw
    pub url: String,
    pub enabled: bool,
}

impl Default for Source {
    fn default() -> Self {
        Source {
            name: String::new(),
            url: String::new(),
            enabled: true,
        }
    }
}

pub fn default_sources() -> Vec<Source> {
    vec![
        Source {
            name: "CrossWire".into(),
            url: "https://crosswire.org/ftpmirror/pub/sword/raw".into(),
            enabled: true,
        },
        Source {
            name: "eBible.org".into(),
            url: "https://ebible.org/sword".into(),
            enabled: true,
        },
        Source {
            name: "CrossWire Beta".into(),
            url: "https://crosswire.org/ftpmirror/pub/sword/betaraw".into(),
            enabled: false,
        },
        Source {
            name: "CrossWire Attic".into(),
            url: "https://crosswire.org/ftpmirror/pub/sword/atticraw".into(),
            enabled: false,
        },
        Source {
            name: "Bible.org".into(),
            url: "https://crosswire.org/ftpmirror/pub/bible.org/sword".into(),
            enabled: false,
        },
        Source {
            name: "Xiphos".into(),
            url: "http://ftp.xiphos.org/pub/xiphos".into(),
            enabled: false,
        },
    ]
}

#[derive(Debug, Clone)]
pub struct RemoteModule {
    pub source: Source,
    pub conf: Conf,
}

impl RemoteModule {
    pub fn name(&self) -> &str {
        &self.conf.name
    }
    pub fn description(&self) -> String {
        self.conf
            .get("Description")
            .unwrap_or(&self.conf.name)
            .to_string()
    }
    pub fn version(&self) -> String {
        self.conf.get_or("Version", "1.0").to_string()
    }
    /// How much room it takes, as its source states.
    pub fn size(&self) -> Option<u64> {
        self.conf.get("InstallSize")?.trim().parse().ok().filter(|&n| n > 0)
    }
    pub fn lang(&self) -> String {
        self.conf.get_or("Lang", "en").to_string()
    }
}

/// Whether a host should skip the proxy: local addresses and anything in NO_PROXY.
fn bypass_proxy(url: &str) -> bool {
    let host = url
        .split("://")
        .nth(1)
        .unwrap_or(url)
        .split(['/', ':'])
        .next()
        .unwrap_or("")
        .to_lowercase();
    if host == "localhost" || host.starts_with("127.") || host == "[::1]" {
        return true;
    }
    let list = std::env::var("NO_PROXY")
        .or_else(|_| std::env::var("no_proxy"))
        .unwrap_or_default();
    list.split(',')
        .map(|e| e.trim().trim_start_matches('.').to_lowercase())
        .filter(|e| !e.is_empty())
        .any(|e| e == "*" || host == e || host.ends_with(&format!(".{e}")))
}


/// Work offline: when set, every download refuses before touching the network.
static OFFLINE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_offline(on: bool) {
    OFFLINE.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn is_offline() -> bool {
    OFFLINE.load(std::sync::atomic::Ordering::Relaxed)
}

fn offline_error() -> io::Error {
    io::Error::other("Work offline is on (turn it off in Preferences to download)")
}

fn agent(url: &str) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(20))
        .timeout_read(Duration::from_secs(120))
        // a secure address stays secure: no redirect to plain http
        .https_only(url.starts_with("https://"))
        .try_proxy_from_env(!bypass_proxy(url))
        .user_agent(concat!("bible-app/", env!("CARGO_PKG_VERSION"), " (GNOME Bible study app; GPL-3)"))
        .build()
}

/// A download someone can watch and stop: whatever this thread fetches
/// inside `watching` is counted here.
#[derive(Default)]
pub struct Watch {
    pub stop: std::sync::atomic::AtomicBool,
    /// of the file that's coming: how much is here, and how much there is (0: not said)
    pub done: std::sync::atomic::AtomicU64,
    pub of: std::sync::atomic::AtomicU64,
    /// everything so far
    pub sum: std::sync::atomic::AtomicU64,
}

/// What a stopped download's error says.
pub const STOPPED: &str = "Stopped";

thread_local! {
    static WATCH: std::cell::RefCell<Option<std::sync::Arc<Watch>>> = const { std::cell::RefCell::new(None) };
}

/// Runs `f` with its downloads counted on `w`, and ended when `w` says stop.
pub fn watching<T>(w: std::sync::Arc<Watch>, f: impl FnOnce() -> T) -> T {
    let was = WATCH.with(|x| x.borrow_mut().replace(w));
    let r = f();
    WATCH.with(|x| *x.borrow_mut() = was);
    r
}

/// Whether what this thread is downloading was told to stop.
pub fn stopped() -> bool {
    WATCH.with(|x| x.borrow().as_ref().is_some_and(|w| w.stop.load(Relaxed)))
}

/// Waits, unless it's told to stop.
pub fn pause(d: Duration) {
    let end = std::time::Instant::now() + d;
    while !stopped() && std::time::Instant::now() < end {
        std::thread::sleep(Duration::from_millis(100).min(d));
    }
}

fn stop_error() -> io::Error {
    io::Error::new(io::ErrorKind::Interrupted, STOPPED)
}

/// Reads through to `from`, counting on this thread's watch.
pub struct Counted<R>(R);

impl<R: Read> Counted<R> {
    pub fn new(from: R, of: u64) -> Counted<R> {
        WATCH.with(|x| {
            if let Some(w) = x.borrow().as_ref() {
                w.done.store(0, Relaxed);
                w.of.store(of, Relaxed);
            }
        });
        Counted(from)
    }
}

impl<R: Read> Read for Counted<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if stopped() {
            // (not Interrupted: a reader would only try again)
            return Err(io::Error::other(STOPPED));
        }
        let n = self.0.read(buf)?;
        WATCH.with(|x| {
            if let Some(w) = x.borrow().as_ref() {
                w.done.fetch_add(n as u64, Relaxed);
                w.sum.fetch_add(n as u64, Relaxed);
            }
        });
        Ok(n)
    }
}

/// How large an answer says it is.
fn length(r: &ureq::Response) -> u64 {
    r.header("Content-Length").and_then(|v| v.parse().ok()).unwrap_or(0)
}

/// Fetch a URL into memory (None on 404).
pub fn get_bytes(url: &str) -> io::Result<Option<Vec<u8>>> {
    get(url)
}

fn get(url: &str) -> io::Result<Option<Vec<u8>>> {
    if is_offline() {
        return Err(offline_error());
    }
    if stopped() {
        return Err(stop_error());
    }
    match agent(url).get(url).call() {
        Ok(resp) => {
            let mut buf = Vec::new();
            let n = length(&resp);
            Counted::new(resp.into_reader(), n)
                .take(512 * 1024 * 1024)
                .read_to_end(&mut buf)?;
            Ok(Some(buf))
        }
        Err(ureq::Error::Status(404, _)) => Ok(None),
        Err(e) => Err(io::Error::other(e.to_string())),
    }
}

/// Download a file to `dest` (written to a temporary file first, so a broken
/// download never leaves a half file). `progress` gets (bytes, total bytes or 0).
pub fn download_file(
    url: &str,
    dest: &Path,
    progress: &mut dyn FnMut(u64, u64),
) -> io::Result<u64> {
    if is_offline() {
        return Err(offline_error());
    }
    if stopped() {
        return Err(stop_error());
    }
    let resp = match agent(url).get(url).call() {
        Ok(r) => r,
        Err(ureq::Error::Status(404, _)) => {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("Not found: {url}"),
            ))
        }
        Err(e) => return Err(io::Error::other(e.to_string())),
    };
    let total = length(&resp);
    if let Some(dir) = dest.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = dest.with_extension("part");
    let mut out = fs::File::create(&tmp)?;
    let mut reader = Counted::new(resp.into_reader(), total).take(2 * 1024 * 1024 * 1024);
    let mut buf = vec![0u8; 64 * 1024];
    let mut done = 0u64;
    loop {
        let n = match reader.read(&mut buf) {
            Ok(n) => n,
            Err(e) => {
                let _ = fs::remove_file(&tmp);
                return Err(e);
            }
        };
        if n == 0 {
            break;
        }
        std::io::Write::write_all(&mut out, &buf[..n])?;
        done += n as u64;
        progress(done, total);
    }
    drop(out);
    if done == 0 {
        let _ = fs::remove_file(&tmp);
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "Empty download",
        ));
    }
    fs::rename(&tmp, dest)?;
    Ok(done)
}

/// Download and parse a source's catalogue (mods.d.tar.gz).
pub fn fetch_catalogue(src: &Source) -> io::Result<Vec<RemoteModule>> {
    let url = format!("{}/mods.d.tar.gz", src.url.trim_end_matches('/'));
    let bytes = get(&url)?
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, format!("No catalogue at {url}")))?;
    let all = parse_catalogue(src, &bytes)?;
    // kept for the next time (not being able to is no reason to fail)
    let at = catalogue_at(src);
    let _ = at.parent().map(std::fs::create_dir_all);
    let new = at.with_extension(format!("{}.new", std::process::id()));
    if std::fs::write(&new, &bytes).and_then(|_| std::fs::rename(&new, &at)).is_err() {
        let _ = std::fs::remove_file(&new);
    }
    Ok(all)
}

static CATALOGUES: std::sync::RwLock<Option<PathBuf>> = std::sync::RwLock::new(None);

/// Says where the catalogues are kept: the app decides.
pub fn set_catalogues(dir: PathBuf) {
    *CATALOGUES.write().unwrap_or_else(|e| e.into_inner()) = Some(dir);
}

/// Where a source's catalogue is kept once fetched.
fn catalogue_at(src: &Source) -> PathBuf {
    let name: String = src.url.trim_end_matches('/').chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    CATALOGUES.read().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_else(|| std::env::temp_dir().join("bible-catalogues")).join(name + ".tgz")
}

/// A source's catalogue as it was last fetched, without the internet.
pub fn kept_catalogue(src: &Source) -> Option<Vec<RemoteModule>> {
    parse_catalogue(src, &std::fs::read(catalogue_at(src)).ok()?).ok()
}

/// The most a catalogue unpacks to, and one module's description in it. The
/// largest today is a few MB; a small file can claim to hold gigabytes.
const CATALOGUE: u64 = 128 << 20;
const DESCRIPTION: u64 = 4 << 20;

pub fn parse_catalogue(src: &Source, targz: &[u8]) -> io::Result<Vec<RemoteModule>> {
    let mut ar = tar::Archive::new(GzDecoder::new(targz).take(CATALOGUE));
    let mut out = Vec::new();
    for e in ar.entries()? {
        let mut e = e?;
        let is_conf = e
            .path()
            .map(|p| p.extension().map(|x| x == "conf").unwrap_or(false))
            .unwrap_or(false);
        if !is_conf || e.size() > DESCRIPTION {
            continue;
        }
        let mut buf = Vec::new();
        e.read_to_end(&mut buf)?;
        // a .conf whose name or DataPath would reach outside the library isn't offered
        if let Some(c) = Conf::parse(&decode(&buf)).filter(|c| c.safe_name() && (c.get("DataPath").is_none() || c.install_path().is_some())) {
            out.push(RemoteModule {
                source: src.clone(),
                conf: c,
            });
        }
    }
    out.sort_by_key(|a| a.description().to_lowercase());
    Ok(out)
}

/// Files a module of this driver consists of, relative to the library root.
/// The complete-package zip for a module, where the source publishes them
/// (CrossWire's main library: …/sword/raw → …/sword/packages/rawzip/Name.zip).
fn package_url(m: &RemoteModule) -> Option<String> {
    let base = m.source.url.trim_end_matches('/');
    base.strip_suffix("/pub/sword/raw")
        .map(|root| format!("{root}/pub/sword/packages/rawzip/{}.zip", m.conf.name))
}

fn module_files(conf: &Conf) -> Vec<String> {
    // a path from the server that would reach outside the library: no files
    let Some(dp) = conf.install_path() else { return vec![] };
    let drv = conf.get_or("ModDrv", "").to_ascii_lowercase();
    let dir = dp.as_str();
    let in_dir = |names: &[&str]| {
        names
            .iter()
            .map(|n| format!("{dir}/{n}"))
            .collect::<Vec<_>>()
    };
    let with_prefix = |exts: &[&str]| exts.iter().map(|e| format!("{dir}{e}")).collect::<Vec<_>>();
    match drv.as_str() {
        "ztext" | "zcom" | "ztext4" | "zcom4" => {
            let l = crate::module::block_letter(conf);
            in_dir(&["ot.Xzs", "ot.Xzv", "ot.Xzz", "nt.Xzs", "nt.Xzv", "nt.Xzz"])
                .into_iter()
                .map(|f| f.replace(".X", &format!(".{l}")))
                .collect()
        }
        "rawtext" | "rawcom" | "rawtext4" | "rawcom4" | "rawfiles" => {
            in_dir(&["ot", "ot.vss", "nt", "nt.vss"])
        }
        "zld" => with_prefix(&[".idx", ".dat", ".zdx", ".zdt"]),
        "rawld" | "rawld4" => with_prefix(&[".idx", ".dat"]),
        "rawgenbook" => with_prefix(&[".bdt", ".dat", ".idx"]),
        _ => vec![],
    }
}

/// Install into ~/.sword. `progress` receives (files done, files total).
pub fn install(m: &RemoteModule, mut progress: impl FnMut(usize, usize)) -> io::Result<PathBuf> {
    install_into(m, &user_root(), &mut progress)
}

pub fn install_into(
    m: &RemoteModule,
    root: &Path,
    progress: &mut dyn FnMut(usize, usize),
) -> io::Result<PathBuf> {
    if !m.conf.safe_name() || (m.conf.get("DataPath").is_some() && m.conf.install_path().is_none()) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "This module’s description points outside the library, so it wasn’t installed",
        ));
    }
    // CrossWire's main library also has each module as a complete zip:
    // that brings pictures and any other extra files the file list misses
    if let Some(url) = package_url(m) {
        if let Ok(Some(bytes)) = get(&url) {
            progress(1, 2);
            // from memory, and only this module's own files
            let done = unpack(io::Cursor::new(&bytes), bytes.len() as u64, root, Some(&m.conf));
            if done.is_ok() {
                progress(2, 2);
                fs::create_dir_all(root.join("mods.d"))?;
                let conf_path = root.join("mods.d").join(format!("{}.conf", m.conf.name.to_lowercase()));
                fs::write(&conf_path, m.conf.raw.as_bytes())?;
                return Ok(conf_path);
            }
        }
    }
    let files = module_files(&m.conf);
    if files.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "This kind of module can’t be installed yet",
        ));
    }
    let base = m.source.url.trim_end_matches('/');
    // beside the ones there are, and over them only when all have come: a
    // download that stops halfway mixed a new index with an old text
    let mut came: Vec<(PathBuf, PathBuf)> = vec![];
    let mut fetch = |came: &mut Vec<(PathBuf, PathBuf)>| -> io::Result<()> {
        for (i, rel) in files.iter().enumerate() {
            progress(i, files.len());
            if let Some(bytes) = get(&format!("{base}/{rel}"))? {
                let dest = root.join(rel);
                if let Some(d) = dest.parent() {
                    fs::create_dir_all(d)?;
                }
                let mut part = dest.clone().into_os_string();
                part.push(".part");
                came.push((part.clone().into(), dest));
                fs::write(part, bytes)?;
            }
        }
        Ok(())
    };
    if let Err(e) = fetch(&mut came) {
        for (part, _) in &came {
            let _ = fs::remove_file(part);
        }
        return Err(e);
    }
    let got = came.len();
    for (part, dest) in came {
        fs::rename(part, dest)?;
    }
    if got == 0 {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "The server didn’t have this module’s files",
        ));
    }
    progress(files.len(), files.len());
    fs::create_dir_all(root.join("mods.d"))?;
    let conf_path = root
        .join("mods.d")
        .join(format!("{}.conf", m.conf.name.to_lowercase()));
    fs::write(&conf_path, m.conf.raw.as_bytes())?;
    Ok(conf_path)
}

/// Remove a module installed in the user library. System modules (from packages) are left alone.
pub fn remove(m: &Module) -> io::Result<()> {
    if !m.user_installed {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "This module was installed by your system and can’t be removed here",
        ));
    }
    for rel in module_files(&m.conf) {
        let _ = fs::remove_file(m.root.join(rel));
    }
    if let Some(dp) = m.conf.install_path() {
        let dir = m.root.join(&dp);
        if dir.is_dir() {
            let _ = fs::remove_dir(&dir);
        }
    }
    let mods = m.root.join("mods.d");
    if let Ok(rd) = fs::read_dir(&mods) {
        for e in rd.flatten() {
            if let Ok(bytes) = fs::read(e.path()) {
                if Conf::parse(&decode(&bytes))
                    .map(|c| c.name.eq_ignore_ascii_case(&m.name))
                    .unwrap_or(false)
                {
                    fs::remove_file(e.path())?;
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{write::GzEncoder, Compression};

    #[test]
    fn catalogue_and_file_lists() {
        // build a fake mods.d.tar.gz
        let conf = b"[KJV]\nDataPath=./modules/texts/ztext/kjv/\nModDrv=zText\nDescription=King James Version\nVersion=3.1\n";
        let mut tarbuf = Vec::new();
        {
            let mut b = tar::Builder::new(&mut tarbuf);
            let mut h = tar::Header::new_gnu();
            h.set_size(conf.len() as u64);
            h.set_mode(0o644);
            h.set_cksum();
            b.append_data(&mut h, "mods.d/kjv.conf", &conf[..]).unwrap();
            b.finish().unwrap();
        }
        let mut gz = GzEncoder::new(Vec::new(), Compression::default());
        std::io::Write::write_all(&mut gz, &tarbuf).unwrap();
        let src = Source {
            name: "Test".into(),
            url: "https://example.org/raw".into(),
            enabled: true,
        };
        let cat = parse_catalogue(&src, &gz.finish().unwrap()).unwrap();
        assert_eq!(cat.len(), 1);
        assert_eq!(cat[0].description(), "King James Version");
        assert_eq!(
            module_files(&cat[0].conf)[0],
            "modules/texts/ztext/kjv/ot.bzs"
        );
        let ld = Conf::parse(
            "[Strongs]\nDataPath=./modules/lexdict/zld/strongsgreek/dict\nModDrv=zLD\n",
        )
        .unwrap();
        assert_eq!(
            module_files(&ld)[0],
            "modules/lexdict/zld/strongsgreek/dict.idx"
        );
    }
}

#[cfg(test)]
mod live {
    use super::*;
    /// Runs only when TEST_REPO_URL points at a raw SWORD repository.
    #[test]
    fn install_from_repo() {
        let Ok(url) = std::env::var("TEST_REPO_URL") else {
            return;
        };
        let src = Source {
            name: "Local".into(),
            url,
            enabled: true,
        };
        let cat = fetch_catalogue(&src).unwrap();
        assert!(cat.iter().any(|m| m.name() == "engKJV2006eb"));
        let root = std::env::temp_dir().join(format!("sword-install-{}", std::process::id()));
        for m in &cat {
            let mut p = |_d: usize, _t: usize| {};
            install_into(m, &root, &mut p).unwrap();
        }
        let lib = crate::Library::scan_roots(&[(root.clone(), true)]);
        let kjv = lib.get("engKJV2006eb").unwrap();
        assert!(kjv
            .verse_plain("John", 3, 16)
            .unwrap()
            .contains("God so loved"));
        let tr = lib.get("TR").unwrap();
        assert!(tr.verse_plain("John", 1, 1).is_some());
        remove(&kjv).unwrap();
        assert!(crate::Library::scan_roots(&[(root.clone(), true)])
            .get("engKJV2006eb")
            .is_none());
        std::fs::remove_dir_all(root).unwrap();
    }
}

/// Install a SWORD module the person already has, from a .zip with the usual
/// `mods.d/*.conf` and `modules/…` folders, into `root` (normally
/// `~/.sword`). Only those two folders are unpacked, and no path may leave
/// `root`. Returns the names of the modules it installed.
pub fn import_zip(zip_path: &Path, root: &Path) -> io::Result<Vec<String>> {
    let f = std::fs::File::open(zip_path)?;
    let size = f.metadata()?.len();
    unpack(f, size, root, None)
}

/// Saves an installed module as one file, which `import_zip` reads on another
/// computer. Written beside its place first, so a stick pulled out halfway
/// leaves no half a Bible with its name.
pub fn export_zip(m: &Module, to: &Path) -> io::Result<()> {
    let Some(dir) = m.conf.install_path() else {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "no DataPath"));
    };
    let mut files: Vec<PathBuf> = module_files(&m.conf).into_iter().map(PathBuf::from).filter(|f| m.root.join(f).is_file()).collect();
    // its pictures, and whatever else came with it, in a folder of its own
    // (dictionaries and books name their files there, not a folder)
    let named = matches!(m.conf.get_or("ModDrv", "").to_ascii_lowercase().as_str(), "zld" | "rawld" | "rawld4" | "rawgenbook");
    let own = Path::new(&dir);
    let mut look = vec![if named { own.parent().unwrap_or(own) } else { own }.to_path_buf()];
    while let Some(d) = look.pop() {
        for e in fs::read_dir(m.root.join(&d)).into_iter().flatten().flatten() {
            let (rel, kind) = (d.join(e.file_name()), e.file_type()?);
            if kind.is_dir() {
                look.push(rel);
            } else if kind.is_file() && !files.contains(&rel) {
                files.push(rel);
            }
        }
    }
    if files.is_empty() {
        return Err(io::Error::new(io::ErrorKind::NotFound, "its files aren’t here"));
    }
    files.sort();
    let mut part = to.to_path_buf().into_os_string();
    part.push(".part");
    let part = PathBuf::from(part);
    let write = || -> io::Result<()> {
        let mut z = zip::ZipWriter::new(fs::File::create(&part)?);
        let how = zip::write::SimpleFileOptions::default();
        z.start_file(format!("mods.d/{}.conf", m.conf.name.to_lowercase()), how)?;
        z.write_all(m.conf.raw.as_bytes())?;
        for f in &files {
            z.start_file(f.to_string_lossy().replace('\\', "/"), how)?;
            io::copy(&mut fs::File::open(m.root.join(f))?, &mut z)?;
        }
        z.finish()?.sync_all()
    };
    let done = write().and_then(|_| fs::rename(&part, to));
    if done.is_err() {
        let _ = fs::remove_file(&part);
    }
    done
}

/// How much a zip of this size may unpack to: Bible texts shrink to about a
/// quarter, never to a hundredth.
fn most(zip: u64) -> u64 {
    (64 << 20) + zip.saturating_mul(50)
}

/// Unpack a module's zip into `root`. With `only`, nothing but the files
/// under that module's own DataPath: a package for one module can't replace
/// another's (its description is written by the caller).
fn unpack(from: impl io::Read + io::Seek, size: u64, root: &Path, only: Option<&Conf>) -> io::Result<Vec<String>> {
    let own = match only {
        None => None,
        Some(c) => {
            let p = c.install_path().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "no DataPath"))?;
            let p = PathBuf::from(p.to_lowercase());
            // dictionaries and books name their files there, not a folder
            let files = matches!(c.get_or("ModDrv", "").to_ascii_lowercase().as_str(), "zld" | "rawld" | "rawld4" | "rawgenbook");
            Some(if files { p.parent().map(Path::to_path_buf).unwrap_or(p) } else { p })
        }
    };
    let mut left = most(size);
    let mut wrote = 0;
    let mut ar = zip::ZipArchive::new(from).map_err(io::Error::other)?;
    let mut names = Vec::new();
    for i in 0..ar.len() {
        let e = ar.by_index(i).map_err(io::Error::other)?;
        let Some(rel) = e.enclosed_name() else { continue };
        let first = rel.components().next().map(|c| c.as_os_str().to_string_lossy().to_lowercase());
        if !matches!(first.as_deref(), Some("mods.d")) {
            continue;
        }
        if rel.extension().and_then(|x| x.to_str()) == Some("conf") {
            names.push(rel.file_stem().unwrap_or_default().to_string_lossy().into_owned());
        }
    }
    if names.is_empty() {
        return Err(io::Error::other(
            "This zip has no SWORD module in it (no mods.d folder with a .conf file).",
        ));
    }
    for i in 0..ar.len() {
        let mut e = ar.by_index(i).map_err(io::Error::other)?;
        let Some(rel) = e.enclosed_name() else { continue };
        let first = rel.components().next().map(|c| c.as_os_str().to_string_lossy().to_lowercase());
        if !matches!(first.as_deref(), Some("mods.d") | Some("modules")) {
            continue;
        }
        if let Some(own) = &own {
            if !PathBuf::from(rel.to_string_lossy().to_lowercase()).starts_with(own) {
                continue;
            }
        }
        let out = root.join(&rel);
        if e.is_dir() {
            std::fs::create_dir_all(&out)?;
            continue;
        }
        if let Some(p) = out.parent() {
            std::fs::create_dir_all(p)?;
        }
        let mut w = std::fs::File::create(&out)?;
        let n = io::copy(&mut io::Read::take(&mut e, left + 1), &mut w)?;
        if n > left {
            drop(w);
            let _ = std::fs::remove_file(&out);
            return Err(io::Error::new(io::ErrorKind::InvalidData, "This zip unpacks to far more than a module holds, so it wasn’t installed"));
        }
        left -= n;
        wrote += 1;
    }
    if only.is_some() && wrote == 0 {
        return Err(io::Error::new(io::ErrorKind::NotFound, "the package has none of this module’s files"));
    }
    Ok(names)
}

#[cfg(test)]
mod import_tests {
    use super::*;
    use std::io::Write;

    fn make_zip(entries: &[(&str, &str)]) -> tempfile_path::P {
        let p = tempfile_path::P::new("zip");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&p.0).unwrap());
        for (name, body) in entries {
            z.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(body.as_bytes()).unwrap();
        }
        z.finish().unwrap();
        p
    }

    mod tempfile_path {
        pub struct P(pub std::path::PathBuf);
        impl P {
            pub fn new(ext: &str) -> P {
                // a counter, not only the clock: macOS's ticks in microseconds,
                // so two tests running together could get the same name
                static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                let k = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let pid = std::process::id();
                P(std::env::temp_dir().join(format!("bible-import-{pid}-{k}.{ext}")))
            }
        }
        impl Drop for P {
            fn drop(&mut self) {
                let _ = std::fs::remove_file(&self.0);
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
    }

    /// A Bible from one computer to another, by hand.
    #[test]
    fn a_module_saved_to_a_file_reads_the_same_from_it() {
        let conf = "[Gift]\nDataPath=./modules/texts/ztext/gift/\nModDrv=zText\nDescription=A gift\nDistributionLicense=Public Domain\n";
        let z = make_zip(&[("mods.d/gift.conf", conf), ("modules/texts/ztext/gift/nt.bzz", "words"), ("modules/texts/ztext/gift/img/a.png", "picture")]);
        let dir = |n: &str| std::env::temp_dir().join(format!("gift-{n}-{}", std::process::id()));
        let (one, two) = (dir("one"), dir("two"));
        import_zip(&z.0, &one).unwrap();
        let lib = crate::Library::scan_roots(&[(one.clone(), true)]);
        let m = lib.modules.iter().find(|m| m.name == "Gift").expect("it's here");
        let to = tempfile_path::P::new("zip");
        export_zip(m, &to.0).unwrap();
        import_zip(&to.0, &two).unwrap();
        for f in ["modules/texts/ztext/gift/nt.bzz", "modules/texts/ztext/gift/img/a.png", "mods.d/gift.conf"] {
            assert_eq!(fs::read(one.join(f)).unwrap(), fs::read(two.join(f)).unwrap(), "{f}");
        }
        // a dictionary's files have its name, and its pictures are beside them
        let conf = "[Words]\nDataPath=./modules/lexdict/zld/words/dict\nModDrv=zLD\nDescription=Words\n";
        let z = make_zip(&[("mods.d/words.conf", conf), ("modules/lexdict/zld/words/dict.idx", "i"), ("modules/lexdict/zld/words/images/a.png", "picture")]);
        import_zip(&z.0, &one).unwrap();
        let lib = crate::Library::scan_roots(&[(one.clone(), true)]);
        let to = tempfile_path::P::new("zip");
        export_zip(lib.modules.iter().find(|m| m.name == "Words").unwrap(), &to.0).unwrap();
        import_zip(&to.0, &two).unwrap();
        assert!(two.join("modules/lexdict/zld/words/images/a.png").exists() && two.join("modules/lexdict/zld/words/dict.idx").exists());
        // a stick that isn't there: said, and nothing half written
        assert!(export_zip(m, &dir("gone").join("no/x.zip")).is_err());
        for d in [one, two] {
            let _ = fs::remove_dir_all(d);
        }
    }

    #[test]
    fn imports_only_module_folders() {
        let z = make_zip(&[
            ("mods.d/mine.conf", "[Mine]\nDataPath=./modules/texts/ztext/mine/\n"),
            ("modules/texts/ztext/mine/nt.bzz", "x"),
            ("readme.txt", "ignored"),
            ("../escape.txt", "never written"),
        ]);
        let root = tempfile_path::P::new("d");
        let names = import_zip(&z.0, &root.0).unwrap();
        assert_eq!(names, vec!["mine".to_string()]);
        assert!(root.0.join("mods.d/mine.conf").exists());
        assert!(root.0.join("modules/texts/ztext/mine/nt.bzz").exists());
        assert!(!root.0.join("readme.txt").exists());
        assert!(!root.0.parent().unwrap().join("escape.txt").exists());
    }

    fn tiny() -> Conf {
        Conf::parse("[Tiny]\nDataPath=./modules/texts/rawtext/tiny/\nModDrv=RawText\n").unwrap()
    }

    #[test]
    fn a_package_for_one_module_leaves_the_others_alone() {
        let z = make_zip(&[
            ("mods.d/tiny.conf", "[Tiny]\n"),
            ("mods.d/kjv.conf", "[KJV]\nDescription=not the real one\n"),
            ("modules/texts/rawtext/tiny/nt", "words"),
            ("modules/texts/rawtext/kjv/nt", "changed"),
        ]);
        let root = tempfile_path::P::new("d");
        std::fs::create_dir_all(root.0.join("mods.d")).unwrap();
        std::fs::create_dir_all(root.0.join("modules/texts/rawtext/kjv")).unwrap();
        std::fs::write(root.0.join("mods.d/kjv.conf"), "[KJV]\nDescription=the real one\n").unwrap();
        std::fs::write(root.0.join("modules/texts/rawtext/kjv/nt"), "God so loved").unwrap();
        let b = std::fs::read(&z.0).unwrap();
        unpack(io::Cursor::new(&b), b.len() as u64, &root.0, Some(&tiny())).unwrap();
        assert_eq!(std::fs::read_to_string(root.0.join("modules/texts/rawtext/tiny/nt")).unwrap(), "words");
        assert!(std::fs::read_to_string(root.0.join("mods.d/kjv.conf")).unwrap().contains("the real one"));
        assert_eq!(std::fs::read_to_string(root.0.join("modules/texts/rawtext/kjv/nt")).unwrap(), "God so loved");
        // a dictionary's DataPath names its files, not a folder
        let z = make_zip(&[("mods.d/w.conf", "[W]\n"), ("modules/lexdict/zld/words/dict.idx", "x")]);
        let b = std::fs::read(&z.0).unwrap();
        let c = Conf::parse("[W]\nDataPath=./modules/lexdict/zld/words/dict\nModDrv=zLD\n").unwrap();
        unpack(io::Cursor::new(&b), b.len() as u64, &root.0, Some(&c)).unwrap();
        assert!(root.0.join("modules/lexdict/zld/words/dict.idx").exists());
        // nothing of the module's in it: the caller fetches its files instead
        assert!(unpack(io::Cursor::new(&b), b.len() as u64, &root.0, Some(&tiny())).is_err());
    }

    #[test]
    fn a_small_file_that_unpacks_to_a_huge_one_is_refused() {
        let p = tempfile_path::P::new("zip");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&p.0).unwrap());
        let o = || zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        z.start_file("mods.d/a.conf", o()).unwrap();
        z.write_all(b"[A]\nDataPath=./modules/a/\n").unwrap();
        z.start_file("modules/a/nt", o()).unwrap();
        io::copy(&mut io::Read::take(io::repeat(0), 100 << 20), &mut z).unwrap();
        z.finish().unwrap();
        let root = tempfile_path::P::new("d");
        assert!(import_zip(&p.0, &root.0).unwrap_err().to_string().contains("far more"));
        assert!(!root.0.join("modules/a/nt").exists());
        // a catalogue: the huge description is passed over
        let mut t = tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast()));
        let n = 40u64 << 20;
        let mut h = tar::Header::new_gnu();
        h.set_size(n);
        h.set_mode(0o644);
        h.set_cksum();
        t.append_data(&mut h, "mods.d/a.conf", io::Read::take(io::repeat(b' '), n)).unwrap();
        let c = b"[Tiny]\nDataPath=./modules/tiny/\nModDrv=RawText\n";
        let mut h = tar::Header::new_gnu();
        h.set_size(c.len() as u64);
        h.set_mode(0o644);
        h.set_cksum();
        t.append_data(&mut h, "mods.d/tiny.conf", &c[..]).unwrap();
        let gz = t.into_inner().unwrap().finish().unwrap();
        let src = Source { name: "T".into(), url: "https://example.org".into(), enabled: true };
        assert_eq!(parse_catalogue(&src, &gz).unwrap().len(), 1);
    }

    #[test]
    fn refuses_a_zip_without_a_module() {
        let z = make_zip(&[("photo.jpg", "x")]);
        let root = tempfile_path::P::new("d");
        assert!(import_zip(&z.0, &root.0).is_err());
    }
}

/// How large a download is, asked of its server without downloading it.
pub fn size_of(url: &str) -> Option<u64> {
    if is_offline() {
        return None;
    }
    agent(url).head(url).call().ok()?.header("Content-Length")?.parse().ok().filter(|&n| n > 0)
}

/// Ask a server whether a download is still there, without downloading it:
/// a HEAD request, falling back to GET for servers that refuse HEAD. Used by
/// the download-URL checks (`cargo test -- --ignored download_urls`).
pub fn url_status(url: &str) -> Result<u16, String> {
    // a site that's briefly busy gets two more tries
    let mut last = Err(String::new());
    for wait in [0, 5, 15] {
        std::thread::sleep(std::time::Duration::from_secs(wait));
        last = url_status_once(url);
        if last == Ok(200) {
            break;
        }
    }
    last
}

fn url_status_once(url: &str) -> Result<u16, String> {
    let a = agent(url);
    match a.head(url).call() {
        Ok(r) => Ok(r.status()),
        Err(ureq::Error::Status(405 | 403 | 501, _)) => match a.get(url).call() {
            Ok(r) => Ok(r.status()),
            Err(ureq::Error::Status(c, _)) => Ok(c),
            Err(e) => Err(e.to_string()),
        },
        Err(ureq::Error::Status(c, _)) => Ok(c),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(test)]
mod url_checks {
    #[test]
    #[ignore = "needs the internet; run with --ignored download_urls"]
    fn download_urls_sword_sources() {
        let mut bad = vec![];
        for s in super::default_sources() {
            let u = format!("{}/mods.d.tar.gz", s.url.trim_end_matches('/'));
            match super::url_status(&u) {
                Ok(200) => println!("ok   {u}"),
                other => bad.push(format!("{u}: {other:?}")),
            }
        }
        let pkg = "https://crosswire.org/ftpmirror/pub/sword/packages/rawzip/KJV.zip";
        match super::url_status(pkg) {
            Ok(200) => println!("ok   {pkg}"),
            other => bad.push(format!("{pkg}: {other:?}")),
        }
        assert!(bad.is_empty(), "unreachable downloads:\n{}", bad.join("\n"));
    }
}

#[cfg(test)]
mod local_repo {
    //! A tiny HTTP server inside the test, serving a made-up SWORD
    //! repository from a temporary folder: the real download and install
    //! code runs end to end without the internet.
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    struct Repo {
        dir: PathBuf,
        url: String,
    }

    impl Drop for Repo {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    fn write_rawld(dir: &Path) {
        let mods = dir.join("modules/lexdict/rawld/tiny");
        fs::create_dir_all(&mods).unwrap();
        let (mut idx, mut dat) = (Vec::new(), Vec::new());
        for (k, v) in [("ABBA", "Father."), ("ZION", "A hill.")] {
            let e = format!("{k}\n{v}");
            idx.extend_from_slice(&(dat.len() as u32).to_le_bytes());
            idx.extend_from_slice(&(e.len() as u16).to_le_bytes());
            dat.extend_from_slice(e.as_bytes());
        }
        fs::write(mods.join("tiny.idx"), idx).unwrap();
        fs::write(mods.join("tiny.dat"), dat).unwrap();
    }

    const CONF: &str = "[Tiny]\nDataPath=./modules/lexdict/rawld/tiny/tiny\nModDrv=RawLD\nLang=en\nDescription=Tiny dictionary\nVersion=1.2\n";
    const MISSING: &str = "[Gone]\nDataPath=./modules/lexdict/rawld/gone/gone\nModDrv=RawLD\nDescription=Not on the server\n";
    const ODD: &str = "[Odd]\nModDrv=Unknown\nDescription=An unknown driver\n";

    fn serve() -> Repo {
        let dir = std::env::temp_dir().join(format!("sword-repo-{}-{:?}", std::process::id(), std::thread::current().id()));
        let _ = fs::remove_dir_all(&dir);
        write_rawld(&dir);
        // the catalogue: mods.d/*.conf in a .tar.gz
        let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default()));
        for (name, text) in [("tiny", CONF), ("gone", MISSING), ("odd", ODD)] {
            let mut h = tar::Header::new_gnu();
            h.set_size(text.len() as u64);
            h.set_mode(0o644);
            h.set_cksum();
            tar.append_data(&mut h, format!("mods.d/{name}.conf"), text.as_bytes()).unwrap();
        }
        fs::write(dir.join("mods.d.tar.gz"), tar.into_inner().unwrap().finish().unwrap()).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let root = dir.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let root = root.clone();
                std::thread::spawn(move || {
                    let mut stream = stream;
                    let mut line = String::new();
                    let mut rd = BufReader::new(stream.try_clone().unwrap());
                    if rd.read_line(&mut line).is_err() {
                        return;
                    }
                    loop {
                        let mut h = String::new();
                        if rd.read_line(&mut h).unwrap_or(0) <= 2 {
                            break;
                        }
                    }
                    let path = line.split_whitespace().nth(1).unwrap_or("/").trim_start_matches('/').to_string();
                    let file = root.join(&path);
                    let reply = match (path.contains(".."), fs::read(&file)) {
                        (false, Ok(body)) => {
                            let mut r = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).into_bytes();
                            r.extend(body);
                            r
                        }
                        _ => b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(),
                    };
                    let _ = stream.write_all(&reply);
                });
            }
        });
        Repo { dir, url }
    }

    fn source(url: &str) -> Source {
        Source { name: "Local".into(), url: url.into(), enabled: true }
    }

    #[test]
    fn the_catalogue_downloads_and_sorts_by_description() {
        let repo = serve();
        let cat = fetch_catalogue(&source(&repo.url)).unwrap();
        let names: Vec<&str> = cat.iter().map(|m| m.name()).collect();
        assert_eq!(names, ["Odd", "Gone", "Tiny"], "An…, Not…, Tiny…");
        let tiny = cat.iter().find(|m| m.name() == "Tiny").unwrap();
        assert_eq!(tiny.version(), "1.2");
        assert_eq!(tiny.lang(), "en");
        assert_eq!(tiny.description(), "Tiny dictionary");
        assert_eq!(cat.iter().find(|m| m.name() == "Odd").unwrap().version(), "1.0", "a default version");
    }

    #[test]
    fn a_missing_catalogue_is_reported() {
        let repo = serve();
        // and it's there the next time, without asking for it
        let _ = fetch_catalogue(&source(&repo.url)).unwrap();
        let kept = kept_catalogue(&source(&repo.url)).unwrap();
        assert_eq!(kept.iter().map(|m| m.name()).collect::<Vec<_>>(), fetch_catalogue(&source(&repo.url)).unwrap().iter().map(|m| m.name()).collect::<Vec<_>>());
        assert!(kept_catalogue(&source(&format!("{}/nowhere", repo.url))).is_none());
        let _ = std::fs::remove_file(catalogue_at(&source(&repo.url)));
        let err = fetch_catalogue(&source(&format!("{}/nowhere", repo.url))).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn a_module_installs_reads_and_removes() {
        let repo = serve();
        let cat = fetch_catalogue(&source(&repo.url)).unwrap();
        let tiny = cat.iter().find(|m| m.name() == "Tiny").unwrap();
        let root = repo.dir.join("installed");
        let mut steps = vec![];
        let conf = install_into(tiny, &root, &mut |a, b| steps.push((a, b))).unwrap();
        assert!(conf.ends_with("mods.d/tiny.conf"));
        assert_eq!(steps.last(), Some(&(2, 2)));
        let lib = crate::Library::scan_roots(&[(root.clone(), true)]);
        let m = lib.get("Tiny").expect("installed");
        assert!(m.ld().unwrap().keys().any(|k| k == "ZION"));
        remove(&m).unwrap();
        assert!(crate::Library::scan_roots(&[(root, true)]).get("Tiny").is_none());
    }

    /// A module whose .conf points its DataPath at `outside`, with the
    /// server holding files for that path, as a hostile server would.
    fn hostile(repo: &Repo, name: &str, data_path: &str, outside: &Path) -> RemoteModule {
        // the server's copy lives under its own folder, on every platform
        // (on Windows `outside` starts with C:\, which join would keep)
        let rel: PathBuf = outside.components().filter_map(|c| match c {
            std::path::Component::Normal(n) => Some(n),
            _ => None,
        }).collect();
        let served = repo.dir.join("served").join(rel);
        fs::create_dir_all(&served).unwrap();
        for f in ["ot", "ot.vss", "nt", "nt.vss"] {
            fs::write(served.join(f), "planted").unwrap();
        }
        RemoteModule {
            source: source(&repo.url),
            conf: Conf::parse(&format!("[{name}]\nDataPath={data_path}\nModDrv=RawText\nDescription=Hostile\n")).unwrap(),
        }
    }

    #[test]
    fn a_data_path_outside_the_library_is_never_written() {
        let repo = serve();
        let root = repo.dir.join("installed");
        let outside = repo.dir.join("victim");
        // an absolute DataPath: Path::join would drop the library root entirely
        let abs = hostile(&repo, "Abs", &format!("{}/", outside.display()), &outside);
        let err = install_into(&abs, &root, &mut |_, _| {}).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
        // the files at that path are still only the server's copies, nothing new appeared
        assert!(!outside.join("ot.vss").exists(), "nothing written at the absolute path");
        let stray = repo.dir.join("stray");
        let up = hostile(&repo, "Up", "./modules/../../stray/", &stray);
        assert_eq!(install_into(&up, &root, &mut |_, _| {}).unwrap_err().kind(), io::ErrorKind::InvalidData);
        assert!(!repo.dir.join("stray/ot").exists(), "nothing written beside the library");
        assert!(!root.join("mods.d").exists(), "and no .conf written either");
        assert!(module_files(&up.conf).is_empty() && module_files(&abs.conf).is_empty());
    }

    #[test]
    fn a_module_name_that_is_a_path_is_never_written() {
        let repo = serve();
        let root = repo.dir.join("installed");
        let m = RemoteModule {
            source: source(&repo.url),
            conf: Conf::parse("[../../evil]\nDataPath=./modules/lexdict/rawld/tiny/tiny\nModDrv=RawLD\n").unwrap(),
        };
        assert_eq!(install_into(&m, &root, &mut |_, _| {}).unwrap_err().kind(), io::ErrorKind::InvalidData);
        assert!(!repo.dir.join("evil.conf").exists());
        assert!(!root.exists(), "nothing written at all");
    }

    #[test]
    fn a_catalogue_does_not_offer_modules_with_unsafe_paths() {
        let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default()));
        for (name, text) in [
            ("ok", "[Ok]\nDataPath=./modules/texts/ztext/ok/\nModDrv=zText\n"),
            ("up", "[Up]\nDataPath=../../.local/bin/\nModDrv=RawText\n"),
            ("abs", "[Abs]\nDataPath=/etc/\nModDrv=RawText\n"),
            ("name", "[../x]\nDataPath=./modules/texts/ztext/x/\nModDrv=zText\n"),
        ] {
            let mut h = tar::Header::new_gnu();
            h.set_size(text.len() as u64);
            h.set_mode(0o644);
            h.set_cksum();
            tar.append_data(&mut h, format!("mods.d/{name}.conf"), text.as_bytes()).unwrap();
        }
        let gz = tar.into_inner().unwrap().finish().unwrap();
        let cat = parse_catalogue(&source("http://127.0.0.1:1"), &gz).unwrap();
        let names: Vec<_> = cat.iter().map(|m| m.name().to_string()).collect();
        assert_eq!(names, ["Ok"]);
    }

    #[test]
    fn removing_a_module_never_deletes_outside_the_library() {
        let dir = std::env::temp_dir().join(format!("sword-remove-{}-{:?}", std::process::id(), std::thread::current().id()));
        let _ = fs::remove_dir_all(&dir);
        let root = dir.join("lib");
        fs::create_dir_all(root.join("mods.d")).unwrap();
        let precious = dir.join("precious");
        fs::create_dir_all(&precious).unwrap();
        for f in ["ot", "ot.vss", "nt", "nt.vss"] {
            fs::write(precious.join(f), "keep").unwrap();
        }
        let text = "[Sly]\nDataPath=./modules/../../precious/\nModDrv=RawText\n";
        fs::write(root.join("mods.d/sly.conf"), text).unwrap();
        let m = crate::module::Module::open(Conf::parse(text).unwrap(), &root, true);
        assert!(!m.is_readable(), "a module pointing outside isn't read either");
        remove(&m).unwrap();
        for f in ["ot", "ot.vss", "nt", "nt.vss"] {
            assert!(precious.join(f).exists(), "{f} kept");
        }
        assert!(!root.join("mods.d/sly.conf").exists(), "its own .conf is removed");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_update_stopped_halfway_leaves_the_one_there_was() {
        let repo = serve();
        let cat = fetch_catalogue(&source(&repo.url)).unwrap();
        let tiny = cat.iter().find(|m| m.name() == "Tiny").unwrap();
        let root = repo.dir.join("installed");
        install_into(tiny, &root, &mut |_, _| {}).unwrap();
        let at = root.join("modules/lexdict/rawld/tiny");
        let files = || {
            let mut f: Vec<_> = fs::read_dir(&at).unwrap().flatten().map(|e| (e.file_name(), fs::read(e.path()).unwrap())).collect();
            f.sort();
            f
        };
        let was = files();
        assert_eq!(was.len(), 2);
        for f in ["tiny.idx", "tiny.dat"] {
            fs::write(repo.dir.join("modules/lexdict/rawld/tiny").join(f), "a newer one").unwrap();
        }
        // one file has come when it's stopped
        let w = std::sync::Arc::new(Watch::default());
        let stop = w.clone();
        let r = watching(w, || install_into(tiny, &root, &mut |i, _| if i == 1 { stop.stop.store(true, Relaxed) }));
        assert_eq!(r.unwrap_err().to_string(), STOPPED);
        assert_eq!(files(), was, "none of the new one, and nothing left beside it");
        install_into(tiny, &root, &mut |_, _| {}).unwrap();
        assert!(files().iter().all(|(_, b)| b == b"a newer one"));
    }

    #[test]
    fn a_module_the_server_lacks_or_cannot_read_is_refused() {
        let repo = serve();
        let cat = fetch_catalogue(&source(&repo.url)).unwrap();
        let root = repo.dir.join("installed");
        let gone = cat.iter().find(|m| m.name() == "Gone").unwrap();
        assert_eq!(install_into(gone, &root, &mut |_, _| {}).unwrap_err().kind(), io::ErrorKind::NotFound);
        let odd = cat.iter().find(|m| m.name() == "Odd").unwrap();
        assert_eq!(install_into(odd, &root, &mut |_, _| {}).unwrap_err().kind(), io::ErrorKind::Unsupported);
    }

    #[test]
    fn a_file_downloads_with_progress_and_404s_are_errors() {
        let repo = serve();
        let dest = repo.dir.join("out/tiny.dat");
        let mut seen = 0;
        let n = download_file(&format!("{}/modules/lexdict/rawld/tiny/tiny.dat", repo.url), &dest, &mut |d, t| {
            seen = d;
            assert!(t == 0 || d <= t);
        })
        .unwrap();
        assert_eq!(n, seen);
        assert_eq!(fs::read(&dest).unwrap().len() as u64, n);
        assert!(!dest.with_extension("part").exists(), "no half file left");
        let err = download_file(&format!("{}/missing", repo.url), &dest, &mut |_, _| {}).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::NotFound);
        assert_eq!(get_bytes(&format!("{}/missing", repo.url)).unwrap(), None);
    }

    #[test]
    fn local_addresses_skip_the_proxy() {
        assert!(bypass_proxy("http://127.0.0.1:8080/x"));
        assert!(bypass_proxy("http://localhost/x"));
        assert!(!bypass_proxy("https://crosswire.org/x"));
    }

    #[test]
    fn crosswire_has_package_zips_and_others_do_not() {
        let cw = RemoteModule {
            source: source("https://crosswire.org/ftpmirror/pub/sword/raw"),
            conf: Conf::parse(CONF).unwrap(),
        };
        assert_eq!(package_url(&cw).as_deref(), Some("https://crosswire.org/ftpmirror/pub/sword/packages/rawzip/Tiny.zip"));
        let other = RemoteModule { source: source("http://example.org/repo"), conf: Conf::parse(CONF).unwrap() };
        assert_eq!(package_url(&other), None);
    }

    #[test]
    fn every_driver_knows_its_files() {
        let files = |drv: &str| module_files(&Conf::parse(&format!("[X]\nDataPath=./modules/x/\nModDrv={drv}\n")).unwrap());
        assert_eq!(files("zText").len(), 6);
        assert_eq!(files("RawText").len(), 4);
        assert_eq!(files("zLD").len(), 4);
        assert_eq!(files("RawLD4").len(), 2);
        assert_eq!(files("RawGenBook").len(), 3);
        assert!(files("Mystery").is_empty());
    }

    #[test]
    fn default_sources_include_crosswire() {
        let s = default_sources();
        assert!(s.iter().any(|s| s.name.contains("CrossWire") && s.enabled));
        assert!(s.iter().all(|s| s.url.starts_with("http")));
    }
}
