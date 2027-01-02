//! The church fathers' and the Quran's texts: which volumes there are, where
//! they come from, and downloading, parsing and caching them. No interface;
//! the Reading room, Downloads and the fathers reader all use this.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// (id, series, volume title). The id is CCEL's.
pub const VOLUMES: [(&str, &str, &str); 37] = [
    ("anf01", "Ante-Nicene Fathers", "I. The Apostolic Fathers, Justin Martyr, Irenaeus"),
    ("anf02", "Ante-Nicene Fathers", "II. Hermas, Tatian, Athenagoras, Theophilus, Clement of Alexandria"),
    ("anf03", "Ante-Nicene Fathers", "III. Tertullian"),
    ("anf04", "Ante-Nicene Fathers", "IV. Tertullian, Minucius Felix, Commodian, Origen"),
    ("anf05", "Ante-Nicene Fathers", "V. Hippolytus, Cyprian, Caius, Novatian"),
    ("anf06", "Ante-Nicene Fathers", "VI. Gregory Thaumaturgus, Dionysius, Julius Africanus, Methodius, Arnobius"),
    ("anf07", "Ante-Nicene Fathers", "VII. Lactantius, Victorinus, the Apostolic Constitutions"),
    ("anf08", "Ante-Nicene Fathers", "VIII. The Twelve Patriarchs, the Clementina, Apocrypha, Syriac documents"),
    ("anf09", "Ante-Nicene Fathers", "IX. The Gospel of Peter, the Diatessaron, Origen on John and Matthew"),
    ("npnf101", "Nicene and Post-Nicene Fathers, Series I", "I. Augustine: Confessions, Letters"),
    ("npnf102", "Nicene and Post-Nicene Fathers, Series I", "II. Augustine: City of God, Christian Doctrine"),
    ("npnf103", "Nicene and Post-Nicene Fathers, Series I", "III. Augustine: On the Trinity, doctrinal and moral treatises"),
    ("npnf104", "Nicene and Post-Nicene Fathers, Series I", "IV. Augustine: Against the Manichaeans and Donatists"),
    ("npnf105", "Nicene and Post-Nicene Fathers, Series I", "V. Augustine: Against the Pelagians"),
    ("npnf106", "Nicene and Post-Nicene Fathers, Series I", "VI. Augustine: Sermon on the Mount, Harmony of the Gospels"),
    ("npnf107", "Nicene and Post-Nicene Fathers, Series I", "VII. Augustine: Homilies on John and First John, Soliloquies"),
    ("npnf108", "Nicene and Post-Nicene Fathers, Series I", "VIII. Augustine: Expositions on the Psalms"),
    ("npnf109", "Nicene and Post-Nicene Fathers, Series I", "IX. Chrysostom: On the Priesthood, Homilies on the Statues"),
    ("npnf110", "Nicene and Post-Nicene Fathers, Series I", "X. Chrysostom: Homilies on Matthew"),
    ("npnf111", "Nicene and Post-Nicene Fathers, Series I", "XI. Chrysostom: Homilies on Acts and Romans"),
    ("npnf112", "Nicene and Post-Nicene Fathers, Series I", "XII. Chrysostom: Homilies on Corinthians"),
    ("npnf113", "Nicene and Post-Nicene Fathers, Series I", "XIII. Chrysostom: Homilies on Galatians to Philemon"),
    ("npnf114", "Nicene and Post-Nicene Fathers, Series I", "XIV. Chrysostom: Homilies on John and Hebrews"),
    ("npnf201", "Nicene and Post-Nicene Fathers, Series II", "I. Eusebius: Church History, Life of Constantine"),
    ("npnf202", "Nicene and Post-Nicene Fathers, Series II", "II. Socrates and Sozomen: Church Histories"),
    ("npnf203", "Nicene and Post-Nicene Fathers, Series II", "III. Theodoret, Jerome, Gennadius, Rufinus"),
    ("npnf204", "Nicene and Post-Nicene Fathers, Series II", "IV. Athanasius: Select Works and Letters"),
    ("npnf205", "Nicene and Post-Nicene Fathers, Series II", "V. Gregory of Nyssa"),
    ("npnf206", "Nicene and Post-Nicene Fathers, Series II", "VI. Jerome: Letters and Select Works"),
    ("npnf207", "Nicene and Post-Nicene Fathers, Series II", "VII. Cyril of Jerusalem, Gregory Nazianzen"),
    ("npnf208", "Nicene and Post-Nicene Fathers, Series II", "VIII. Basil: Letters and Select Works"),
    ("npnf209", "Nicene and Post-Nicene Fathers, Series II", "IX. Hilary of Poitiers, John of Damascus"),
    ("npnf210", "Nicene and Post-Nicene Fathers, Series II", "X. Ambrose: Select Works and Letters"),
    ("npnf211", "Nicene and Post-Nicene Fathers, Series II", "XI. Sulpitius Severus, Vincent of Lérins, John Cassian"),
    ("npnf212", "Nicene and Post-Nicene Fathers, Series II", "XII. Leo the Great, Gregory the Great"),
    ("npnf213", "Nicene and Post-Nicene Fathers, Series II", "XIII. Gregory the Great, Ephraim Syrus, Aphrahat"),
    ("npnf214", "Nicene and Post-Nicene Fathers, Series II", "XIV. The Seven Ecumenical Councils"),
];

pub fn title_of(id: &str) -> &'static str {
    if id == QURAN {
        return "The Quran";
    }
    VOLUMES.iter().find(|v| v.0 == id).map(|v| v.2).unwrap_or("")
}

pub fn url(id: &str) -> String {
    format!("https://ccel.org/ccel/s/schaff/{id}.xml")
}

pub fn dir() -> PathBuf {
    crate::folder::fathers()
}

fn xml_path(id: &str) -> PathBuf {
    dir().join(format!("{id}.xml"))
}
/// Bump the number when parsing changes, so volumes are read again.
const PARSE_VERSION: u32 = 4;

fn cache_path(id: &str) -> PathBuf {
    dir().join(format!("{id}.v{PARSE_VERSION}.json"))
}

pub fn is_installed(id: &str) -> bool {
    if id == QURAN {
        return quran_path().exists();
    }
    xml_path(id).exists()
}

pub fn installed() -> Vec<&'static str> {
    VOLUMES.iter().map(|v| v.0).chain([QURAN]).filter(|id| is_installed(id)).collect()
}

pub fn remove(id: &str) {
    forget(id);
    let _ = std::fs::remove_file(xml_path(id));
    let _ = std::fs::remove_dir_all(pictures_dir(id));
    // parsed copies of any version
    if let Ok(rd) = std::fs::read_dir(dir()) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if n.starts_with(&format!("{id}.")) && n.ends_with(".json") {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

/// Download one volume. Fails with a reason a person can act on.
pub fn download(id: &str, progress: &mut dyn FnMut(u64, u64)) -> std::io::Result<()> {
    // one at a time of each: two would write the same file
    let Some(_mine) = Fetching::start(id) else {
        return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "it’s downloading already"));
    };
    if id == QURAN {
        return download_quran();
    }
    std::fs::create_dir_all(dir())?;
    let tmp = dir().join(format!("{id}.part"));
    bible_sword::install::download_file(&url(id), &tmp, progress)?;
    let head = std::fs::read(&tmp).map(|b| b.iter().take(4096).copied().collect::<Vec<u8>>())?;
    let head = String::from_utf8_lossy(&head);
    if !head.contains("<ThML") && !head.contains("<div1") {
        let _ = std::fs::remove_file(&tmp);
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "CCEL sent something other than the book (the site may be busy); try again later",
        ));
    }
    std::fs::rename(&tmp, xml_path(id))?;
    let _ = std::fs::remove_file(cache_path(id));
    let _ = std::fs::remove_file(cites_path(id));
    forget(id);
    // and its pictures; the text is worth having without one that won't come
    let _ = std::fs::remove_dir_all(pictures_dir(id));
    let xml = std::fs::read(xml_path(id)).unwrap_or_default();
    get_pictures(id, &String::from_utf8_lossy(&xml), &|u, to| bible_sword::install::download_file(u, to, &mut |_, _| {}).map(|_| ()));
    Ok(())
}

/// Marks a picture among a part's paragraphs: "\u{FFFC}files/x.png\u{1F}its caption".
const PICTURE: char = '\u{FFFC}';

/// A paragraph that is a picture: where the book says it is, and its caption.
pub fn picture(para: &str) -> Option<(&str, &str)> {
    para.strip_prefix(PICTURE)?.split_once('\u{1F}')
}

fn pictures_dir(id: &str) -> PathBuf {
    dir().join(format!("{id}-pictures"))
}

/// Where a picture of a volume is kept: a plain name in the volume's own
/// folder, whatever its address says. None for what isn't a picture.
pub fn picture_file(id: &str, src: &str) -> Option<PathBuf> {
    let name = src.split(['?', '#']).next()?.rsplit('/').next()?;
    let ok = !name.starts_with('.') && name.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
    let kind = name.rsplit('.').next()?.to_ascii_lowercase();
    (ok && ["png", "jpg", "jpeg", "gif"].contains(&kind.as_str())).then(|| pictures_dir(id).join(name))
}

/// A picture's address: beside the volume, and only at CCEL.
fn picture_url(id: &str, src: &str) -> Option<String> {
    let u = if src.starts_with("https://") || src.starts_with("http://") {
        src.replacen("http://", "https://", 1)
    } else if src.starts_with("//") {
        format!("https:{src}")
    } else if src.starts_with('/') {
        format!("https://ccel.org{src}")
    } else {
        format!("{}/{src}", url(id).rsplit_once('/')?.0)
    };
    (u.starts_with("https://ccel.org/") || u.starts_with("https://www.ccel.org/")).then_some(u)
}

/// The most pictures taken with one volume.
const PICTURES: usize = 200;

fn get_pictures(id: &str, xml: &str, get: &dyn Fn(&str, &std::path::Path) -> std::io::Result<()>) {
    let mut seen = std::collections::BTreeSet::new();
    let parts = parse(xml);
    let all: Vec<&str> = parts.iter().flat_map(|p| p.paras.iter()).filter_map(|p| picture(p).map(|x| x.0)).collect();
    for (i, src) in all.iter().copied().enumerate() {
        crate::jobs::parts(i as u64, all.len().min(PICTURES) as u64);
        let (Some(u), Some(to)) = (picture_url(id, src), picture_file(id, src)) else { continue };
        if seen.len() >= PICTURES || !seen.insert(to.clone()) {
            continue;
        }
        if std::fs::create_dir_all(pictures_dir(id)).is_err() || get(&u, &to).is_err() {
            let _ = std::fs::remove_file(&to);
        }
    }
}

/// Every <img> as the mark the paragraphs keep it by, before the empty tags go.
fn mark_pictures(xml: &str) -> String {
    let mut out = String::with_capacity(xml.len());
    let mut rest = xml;
    while let Some(i) = rest.find("<img") {
        let tail = &rest[i..];
        let Some(j) = tail.find('>').filter(|_| tail[4..].starts_with([' ', '\n', '\r', '\t'])) else {
            out.push_str(&rest[..i + 4]);
            rest = &rest[i + 4..];
            continue;
        };
        out.push_str(&rest[..i]);
        let tag = &tail[..j];
        let attr = |name: &str| {
            let at = tag.find(&format!(" {name}=")).or_else(|| tag.find(&format!("\n{name}=")))? + name.len() + 2;
            let q = tag[at..].chars().next().filter(|c| ['"', '\''].contains(c))?;
            tag[at + 1..].split(q).next()
        };
        if let Some(src) = attr("src").filter(|s| !s.is_empty()) {
            let alt = attr("alt").or_else(|| attr("title")).unwrap_or("").replace(['\n', '\r'], " ");
            out.push_str(&format!("{PICTURE}{src}\u{1F}{}{PICTURE}", alt.trim()));
        }
        rest = &tail[j + 1..];
    }
    out.push_str(rest);
    out
}

/// Text with pictures in it, piece by piece: the words between, and each picture.
fn pieces(t: &str) -> Vec<String> {
    t.split(PICTURE).enumerate().filter_map(|(i, s)| if i % 2 == 1 { Some(format!("{PICTURE}{}", s.trim())) } else { Some(s.trim().to_string()).filter(|s| !s.is_empty()) }).collect()
}

static FETCHING: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(vec![]);

/// A download under way, off the list when it ends however it does.
pub struct Fetching(String);

impl Fetching {
    pub fn start(id: &str) -> Option<Fetching> {
        let mut all = FETCHING.lock().unwrap_or_else(|e| e.into_inner());
        if all.iter().any(|x| x == id) {
            return None;
        }
        all.push(id.to_string());
        Some(Fetching(id.to_string()))
    }
}

impl Drop for Fetching {
    fn drop(&mut self) {
        FETCHING.lock().unwrap_or_else(|e| e.into_inner()).retain(|x| *x != self.0);
    }
}

/// The volumes being downloaded now, here or on the Downloads page.
pub fn downloading() -> Vec<String> {
    FETCHING.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Is this volume being downloaded now, here or on the Downloads page?
pub fn is_downloading(id: &str) -> bool {
    FETCHING.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|x| x == id)
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Part {
    pub title: String,
    /// 1 for a book's main divisions, deeper for chapters inside them
    pub depth: u8,
    pub paras: Vec<String>,
    /// the Bible passages it cites, footnotes included
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cites: Vec<Cite>,
}

/// A Bible reference in a part's text, as CCEL marked it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Cite {
    /// OSIS, "John.3.14-John.3.16"
    pub osis: String,
    pub para: u32,
    /// where in the paragraph, in bytes
    pub at: u32,
}

/// Remove self-closing tags (<pb n="1"/>, <br/>) that an HTML parser would
/// otherwise leave open around everything after them.
fn strip_empty_tags(xml: &str) -> String {
    let mut out = String::with_capacity(xml.len());
    let mut rest = xml;
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        match tail.find('>') {
            Some(j) if tail[..j].ends_with('/') => {
                rest = &tail[j + 1..];
            }
            Some(j) => {
                out.push_str(&tail[..=j]);
                rest = &tail[j + 1..];
            }
            None => {
                out.push_str(tail);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

fn clean(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Take out footnotes before parsing: they hold paragraphs of their own, and
/// an HTML parser ends the surrounding paragraph at the first one.
fn strip_notes(xml: &str) -> String {
    let mut out = String::with_capacity(xml.len());
    let mut rest = xml;
    while let Some(i) = rest.find("<note") {
        // only the <note> element, not e.g. <notes>
        let after = rest[i + 5..].chars().next();
        if !matches!(after, Some(' ') | Some('>') | Some('\n') | Some('\t')) {
            out.push_str(&rest[..i + 5]);
            rest = &rest[i + 5..];
            continue;
        }
        out.push_str(&rest[..i]);
        match rest[i..].find("</note>") {
            Some(j) => {
                out.push_str(&only_marks(&rest[i..i + j]));
                rest = &rest[i + j + "</note>".len()..];
            }
            None => {
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// Around a reference's OSIS while a volume is read (private-use characters,
/// which no text has).
const CITE: (char, char) = ('\u{E000}', '\u{E001}');

/// Each `<scripRef osisRef="Bible:John.3.16">` as a mark in the text, so the
/// reference keeps its place when the tags go.
fn mark_cites(xml: &str) -> String {
    let mut out = String::with_capacity(xml.len());
    let mut rest = xml;
    // <scripRef> is a verse quoted, <scripCom> the passage a sermon is on
    while let Some(i) = rest.find("<scripRef").into_iter().chain(rest.find("<scripCom")).min() {
        out.push_str(&rest[..i]);
        let Some(j) = rest[i..].find('>') else {
            rest = &rest[i..];
            break;
        };
        let tag = &rest[i..i + j];
        if let Some(refs) = tag.split_once("osisRef=\"").and_then(|(_, r)| r.split_once('"')).map(|r| r.0) {
            for r in refs.split_whitespace() {
                let r = r.trim_start_matches("Bible:");
                if !r.is_empty() {
                    out.push(CITE.0);
                    out.push_str(r);
                    out.push(CITE.1);
                }
            }
        }
        rest = &rest[i + j + 1..];
    }
    out.push_str(rest);
    out
}

/// The marks in a piece of text, for a footnote that's left out: what it
/// cites belongs to the words it hangs from.
fn only_marks(s: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in s.chars() {
        inside |= c == CITE.0;
        if inside {
            out.push(c);
        }
        inside &= c != CITE.1;
    }
    out
}

/// A paragraph without its marks, and what they cite with where.
fn take_cites(t: &str, para: usize) -> (String, Vec<Cite>) {
    let mut out = String::with_capacity(t.len());
    let mut cites = vec![];
    let mut osis: Option<String> = None;
    for c in t.chars() {
        if c == CITE.0 {
            osis = Some(String::new());
        } else if c == CITE.1 {
            if let Some(o) = osis.take() {
                cites.push(Cite { osis: o, para: para as u32, at: out.len() as u32 });
            }
        } else if let Some(o) = &mut osis {
            o.push(c);
        } else {
            out.push(c);
        }
    }
    (out.trim().to_string(), cites)
}

/// Read a ThML volume into its parts, in order. Footnotes are left out.
pub fn parse(xml: &str) -> Vec<Part> {
    let body = match xml.find("<ThML.body") {
        Some(i) => &xml[i..],
        None => xml,
    };
    let doc = scraper::Html::parse_fragment(&strip_empty_tags(&strip_notes(&mark_cites(&mark_pictures(body)))));
    let mut parts: Vec<Part> = Vec::new();
    fn text_of(n: ego_tree::NodeRef<scraper::Node>, out: &mut String) {
        for c in n.children() {
            match c.value() {
                scraper::Node::Text(t) => out.push_str(t),
                scraper::Node::Element(e) if e.name() == "note" => {}
                scraper::Node::Element(_) => text_of(c, out),
                _ => {}
            }
        }
    }
    fn walk(n: ego_tree::NodeRef<scraper::Node>, parts: &mut Vec<Part>) {
        for c in n.children() {
            // a picture standing by itself, between the paragraphs
            if let (scraper::Node::Text(t), Some(last)) = (c.value(), parts.last_mut()) {
                last.paras.extend(pieces(t).into_iter().filter(|p| p.starts_with(PICTURE)));
            }
            let scraper::Node::Element(e) = c.value() else { continue };
            let name = e.name();
            if let Some(d) = name.strip_prefix("div").and_then(|d| d.parse::<u8>().ok()) {
                let mut title = clean(e.attr("title").unwrap_or(""));
                // "Tractate XII", where the title is only the passage it's on
                let numbered = format!("{} {}", e.attr("type").unwrap_or(""), e.attr("n").unwrap_or(""));
                if e.attr("shorttitle").is_some_and(|s| clean(s) == numbered) && !title.to_lowercase().contains(&numbered.to_lowercase()) {
                    title = format!("{numbered}. {title}");
                }
                parts.push(Part {
                    title: if title.is_empty() { "Untitled".into() } else { title },
                    depth: d,
                    paras: vec![],
                    cites: vec![],
                });
                walk(c, parts);
            } else if name == "p" || name.len() == 2 && name.starts_with('h') {
                let mut t = String::new();
                text_of(c, &mut t);
                if t.contains(PICTURE) {
                    let mut all = pieces(&t).into_iter();
                    // the words first, as one paragraph, then its pictures
                    let (pics, words): (Vec<String>, Vec<String>) = all.by_ref().partition(|p| p.starts_with(PICTURE));
                    if parts.is_empty() {
                        parts.push(Part { title: "Front matter".into(), depth: 1, paras: vec![], cites: vec![] });
                    }
                    let last = parts.last_mut().unwrap();
                    let (w, cites) = take_cites(&clean(&words.join(" ")), last.paras.len());
                    if !w.is_empty() {
                        last.cites.extend(cites);
                        last.paras.push(w);
                    }
                    last.paras.extend(pics);
                    continue;
                }
                let (t, cites) = take_cites(&clean(&t), parts.last().map(|p| p.paras.len()).unwrap_or(0));
                if t.is_empty() {
                    // a passage named in a line of its own is the next one's
                    if let Some(last) = parts.last_mut() {
                        last.cites.extend(cites);
                    }
                } else {
                    if parts.is_empty() {
                        parts.push(Part { title: "Front matter".into(), depth: 1, paras: vec![], cites: vec![] });
                    }
                    let last = parts.last_mut().unwrap();
                    last.cites.extend(cites);
                    // a heading that repeats the part's title adds nothing
                    if !(name.starts_with('h') && t.eq_ignore_ascii_case(&last.title)) {
                        last.paras.push(t);
                    }
                }
            } else if name != "note" {
                walk(c, parts);
            }
        }
    }
    walk(doc.tree.root(), &mut parts);
    // empty divisions that only hold others stay, as headings in the contents
    parts
}

/// A volume's parts, parsed once and then kept beside the download.
pub fn load(id: &str) -> Option<Vec<Part>> {
    if id == QURAN {
        return serde_json::from_slice(&std::fs::read(quran_path()).ok()?).ok();
    }
    if let Some(p) = std::fs::read(cache_path(id))
        .ok()
        .and_then(|b| serde_json::from_slice::<Vec<Part>>(&b).ok())
    {
        return Some(p);
    }
    let xml = std::fs::read(xml_path(id)).ok()?;
    let parts = parse(&String::from_utf8_lossy(&xml));
    if let Ok(b) = serde_json::to_vec(&parts) {
        let _ = std::fs::write(cache_path(id), b);
    }
    Some(parts)
}

// ----- which volumes cite a verse -------------------------------------------

/// One citation in a volume: (book, chapter, first verse, last verse, part,
/// paragraph, byte).
type Row = (String, u16, u16, u16, u32, u32, u32);

static CITES: std::sync::Mutex<std::collections::BTreeMap<String, std::sync::Arc<Vec<Row>>>> = std::sync::Mutex::new(std::collections::BTreeMap::new());

fn cites_path(id: &str) -> PathBuf {
    dir().join(format!("{id}.v{PARSE_VERSION}.cites.json"))
}

pub fn forget(id: &str) {
    CITES.lock().unwrap_or_else(|e| e.into_inner()).remove(id);
}

/// "John.3.14-John.3.16" as (John, 3, 14, 16). A range into another chapter
/// ends with its first chapter; a whole chapter cites no verse.
fn verse_range(osis: &str) -> Option<(String, u16, u16, u16)> {
    let one = |s: &str| -> Option<(String, u16, u16)> {
        let mut p = s.split('.');
        Some((p.next()?.to_string(), p.next()?.parse().ok()?, p.next()?.parse().ok()?))
    };
    let (a, b) = osis.split_once('-').map(|(a, b)| (a, Some(b))).unwrap_or((osis, None));
    let (book, ch, v1) = one(a)?;
    if v1 == 0 {
        return None;
    }
    let book = bible_core::refs::canonical_book(&book).unwrap_or(book);
    let v2 = match b.map(one) {
        None => v1,
        Some(Some((_, c, v))) if c == ch => v.max(v1),
        Some(_) => u16::MAX,
    };
    Some((book, ch, v1, v2))
}

/// A volume's citations, made once and kept beside it.
fn cites_of(id: &str) -> Option<std::sync::Arc<Vec<Row>>> {
    if let Some(r) = CITES.lock().unwrap_or_else(|e| e.into_inner()).get(id) {
        return Some(r.clone());
    }
    let kept = std::fs::read(cites_path(id)).ok().and_then(|b| serde_json::from_slice::<Vec<Row>>(&b).ok());
    let rows = match kept {
        Some(r) => r,
        None => {
            let mut rows = vec![];
            for (i, p) in load(id)?.iter().enumerate() {
                for c in &p.cites {
                    if let Some((b, ch, a, z)) = verse_range(&c.osis) {
                        rows.push((b, ch, a, z, i as u32, c.para, c.at));
                    }
                }
            }
            if let Ok(b) = serde_json::to_vec(&rows) {
                let _ = std::fs::write(cites_path(id), b);
            }
            rows
        }
    };
    let rows = std::sync::Arc::new(rows);
    CITES.lock().unwrap_or_else(|e| e.into_inner()).insert(id.to_string(), rows.clone());
    Some(rows)
}

/// A place in a volume that cites a verse.
#[derive(Clone, Debug, PartialEq)]
pub struct Mention {
    pub id: &'static str,
    pub part: usize,
    pub para: usize,
    pub at: usize,
}

/// Where a downloaded volume cites a verse: each part once, at its closest
/// citation, in the volume's order. Slow the first time (off the main loop).
pub fn mentions(id: &'static str, book: &str, chapter: u16, verse: u16) -> Vec<Mention> {
    let Some(rows) = cites_of(id) else { return vec![] };
    let mut best: std::collections::BTreeMap<u32, (u16, u32, u32)> = Default::default();
    for (_, _, a, z, part, para, at) in rows.iter().filter(|r| r.1 == chapter && r.2 <= verse && verse <= r.3 && r.0 == book) {
        let this = (z - a, *para, *at);
        best.entry(*part).and_modify(|b| *b = (*b).min(this)).or_insert(this);
    }
    best.into_iter().map(|(part, (_, para, at))| Mention { id, part: part as usize, para: para as usize, at: at as usize }).collect()
}

/// How often a volume cites each chapter, and where it first does. Slow the
/// first time (off the main loop).
pub fn chapters_cited(id: &'static str) -> std::collections::HashMap<(String, u16), (usize, Mention)> {
    let mut out: std::collections::HashMap<(String, u16), (usize, Mention)> = Default::default();
    for (book, chapter, _, _, part, para, at) in cites_of(id).iter().flat_map(|r| r.iter()) {
        out.entry((book.clone(), *chapter)).or_insert_with(|| (0, Mention { id, part: *part as usize, para: *para as usize, at: *at as usize })).0 += 1;
    }
    out
}

/// A line that heads a part rather than belonging to its words.
const HEADING: usize = 120;

/// The passage a part is on, when its heading gives one that has the verse
/// ("Chapter III. 6–21" over a sermon): "3:6–21".
fn heads(p: &Part, book: &str, chapter: u16, verse: u16) -> Option<String> {
    p.cites
        .iter()
        .take_while(|c| c.para < 3)
        .filter(|c| p.paras.get(c.para as usize).is_some_and(|t| t.chars().count() <= HEADING) && p.paras.len() > c.para as usize + 1)
        .filter_map(|c| verse_range(&c.osis))
        .find(|(b, c, a, z)| b == book && *c == chapter && *a <= verse && verse <= *z)
        .map(|(_, c, a, z)| match z {
            z if z == a => format!("{c}:{a}"),
            u16::MAX => format!("{c}:{a} on"),
            z => format!("{c}:{a}–{z}"),
        })
}

/// What a volume says on a verse, ready to show.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub at: Mention,
    pub passage: Passage,
    /// the part is on a passage that has the verse, not only quoting it
    pub on: Option<String>,
}

/// A volume's words on a verse: the parts on its passage first.
pub fn found(id: &'static str, book: &str, chapter: u16, verse: u16) -> Vec<Found> {
    let ms = mentions(id, book, chapter, verse);
    if ms.is_empty() {
        return vec![];
    }
    let Some(parts) = load(id) else { return vec![] };
    let mut out: Vec<Found> = ms
        .into_iter()
        .filter_map(|mut m| {
            let on = parts.get(m.part).and_then(|p| heads(p, book, chapter, verse));
            let heading = parts.get(m.part)?.paras.get(m.para).is_some_and(|t| t.chars().count() <= HEADING);
            if on.is_some() && heading {
                // cited in the heading alone: its first words
                m.para = parts[m.part].paras.iter().position(|t| t.chars().count() > HEADING)?;
                m.at = 0;
            }
            Some(Found { passage: passage(&parts, &m)?, at: m, on })
        })
        .collect();
    out.sort_by_key(|f| f.on.is_none());
    out
}

/// The volumes whose title says they're on a book of the Bible.
pub fn volumes_on(book: &str) -> Vec<&'static str> {
    const ON: [(&str, &[&str]); 9] = [
        ("npnf107", &["John", "1John"]),
        ("npnf114", &["John", "Heb"]),
        ("anf09", &["John", "Matt"]),
        ("npnf110", &["Matt"]),
        ("npnf106", &["Matt", "Mark", "Luke", "John"]),
        ("npnf108", &["Ps"]),
        ("npnf111", &["Acts", "Rom"]),
        ("npnf112", &["1Cor", "2Cor"]),
        ("npnf113", &["Gal", "Eph", "Phil", "Col", "1Thess", "2Thess", "1Tim", "2Tim", "Titus", "Phlm"]),
    ];
    ON.iter().filter(|(_, b)| b.contains(&book)).map(|(id, _)| *id).collect()
}

/// "Augustine: Homilies on John and First John, Soliloquies", without the
/// volume's number; and "Nicene and Post-Nicene Fathers, Series I, volume VII".
pub fn names_of(id: &str) -> (String, String) {
    let Some((_, series, title)) = VOLUMES.iter().find(|v| v.0 == id) else { return Default::default() };
    let (n, name) = title.split_once(". ").unwrap_or(("", title));
    (name.to_string(), format!("{series}, volume {n}"))
}

/// A mention as it's shown: the work it's in, the part, and its words.
#[derive(Clone, Debug, PartialEq)]
pub struct Passage {
    pub work: String,
    pub part: String,
    pub text: String,
}

/// The words round a citation, from its sentence on; None when the part has
/// no such paragraph (a citation in a heading alone).
pub fn passage(parts: &[Part], m: &Mention) -> Option<Passage> {
    let p = parts.get(m.part)?;
    let para = p.paras.get(m.para)?;
    let mut depth = p.depth;
    let mut work = p.title.clone();
    for up in parts[..m.part].iter().rev() {
        if up.depth < depth {
            depth = up.depth;
            work = up.title.clone();
        }
    }
    let at = (0..=m.at.min(para.len())).rev().find(|i| para.is_char_boundary(*i)).unwrap_or(0);
    // the citation usually ends its sentence: start with that sentence, and
    // the one before when it's short
    let ends: Vec<usize> = para.match_indices(['.', '?', '!']).map(|(i, c)| i + c.len()).filter(|i| para[*i..].starts_with([' ', '”', '’', '"'])).map(|i| i + para[i..].chars().take_while(|c| !c.is_whitespace()).map(char::len_utf8).sum::<usize>()).collect();
    let mut start = 0;
    for e in ends.iter().rev().filter(|e| **e < at) {
        start = *e;
        if at - e >= 80 {
            break;
        }
    }
    let rest = para[start..].trim_start();
    let long = rest.chars().count() > 360;
    let mut text: String = rest.chars().take(360).collect();
    if long {
        if let Some(i) = text.rfind(' ') {
            text.truncate(i);
        }
        text.push('…');
    }
    if start > 0 {
        text.insert(0, '…');
    }
    Some(Passage { work, part: p.title.clone(), text })
}

/// Id of the Quran among the downloadable books.
pub const QURAN: &str = "quran";
/// Tanzil's Uthmani Arabic text and Pickthall's English (1930, public domain
/// in the US), one verse per line as `sura|aya|text`. Tanzil asks that its
/// text be copied unchanged, with credit and a link to tanzil.net.
pub const QURAN_ARABIC: &str = "https://tanzil.net/pub/download/index.php?marks=true&sajdah=true&rub=true&alif=true&quranType=uthmani&outType=txt-2&agree=true";
pub const QURAN_ENGLISH: &str = "https://tanzil.net/trans/?transID=en.pickthall&type=txt-2";
/// How each verse sounds, in Latin letters (Tanzil's transliteration).
pub const QURAN_SOUND: &str = "https://tanzil.net/trans/?transID=en.transliteration&type=txt-2";
pub const QURAN_CREDIT: &str = "Arabic text: Tanzil Quran Text (tanzil.net), copied unchanged. English: Marmaduke Pickthall, The Meaning of the Glorious Koran (1930), public domain.";

pub const SURAHS: [&str; 114] = [
    "Al-Fatihah", "Al-Baqarah", "Al 'Imran", "An-Nisa'", "Al-Ma'idah", "Al-An'am", "Al-A'raf", "Al-Anfal",
    "At-Tawbah", "Yunus", "Hud", "Yusuf", "Ar-Ra'd", "Ibrahim", "Al-Hijr", "An-Nahl", "Al-Isra'", "Al-Kahf",
    "Maryam", "Ta-Ha", "Al-Anbiya'", "Al-Hajj", "Al-Mu'minun", "An-Nur", "Al-Furqan", "Ash-Shu'ara'",
    "An-Naml", "Al-Qasas", "Al-'Ankabut", "Ar-Rum", "Luqman", "As-Sajdah", "Al-Ahzab", "Saba'", "Fatir",
    "Ya-Sin", "As-Saffat", "Sad", "Az-Zumar", "Ghafir", "Fussilat", "Ash-Shura", "Az-Zukhruf", "Ad-Dukhan",
    "Al-Jathiyah", "Al-Ahqaf", "Muhammad", "Al-Fath", "Al-Hujurat", "Qaf", "Adh-Dhariyat", "At-Tur",
    "An-Najm", "Al-Qamar", "Ar-Rahman", "Al-Waqi'ah", "Al-Hadid", "Al-Mujadilah", "Al-Hashr",
    "Al-Mumtahanah", "As-Saff", "Al-Jumu'ah", "Al-Munafiqun", "At-Taghabun", "At-Talaq", "At-Tahrim",
    "Al-Mulk", "Al-Qalam", "Al-Haqqah", "Al-Ma'arij", "Nuh", "Al-Jinn", "Al-Muzzammil", "Al-Muddaththir",
    "Al-Qiyamah", "Al-Insan", "Al-Mursalat", "An-Naba'", "An-Nazi'at", "'Abasa", "At-Takwir", "Al-Infitar",
    "Al-Mutaffifin", "Al-Inshiqaq", "Al-Buruj", "At-Tariq", "Al-A'la", "Al-Ghashiyah", "Al-Fajr", "Al-Balad",
    "Ash-Shams", "Al-Layl", "Ad-Duha", "Ash-Sharh", "At-Tin", "Al-'Alaq", "Al-Qadr", "Al-Bayyinah",
    "Az-Zalzalah", "Al-'Adiyat", "Al-Qari'ah", "At-Takathur", "Al-'Asr", "Al-Humazah", "Al-Fil", "Quraysh",
    "Al-Ma'un", "Al-Kawthar", "Al-Kafirun", "An-Nasr", "Al-Masad", "Al-Ikhlas", "Al-Falaq", "An-Nas",
];

fn quran_path() -> PathBuf {
    dir().join("quran.v2.json")
}

/// `sura|aya|text` lines into (sura, aya) → text; comment lines are skipped.
fn verses(txt: &str) -> std::collections::BTreeMap<(u16, u16), String> {
    txt.lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let mut it = l.splitn(3, '|');
            let s = it.next()?.trim().parse().ok()?;
            let a = it.next()?.trim().parse().ok()?;
            Some(((s, a), it.next()?.trim().to_string()))
        })
        .collect()
}

/// One part per surah: each verse in Arabic, then in English with its number.
pub fn quran_parts(arabic: &str, sound: &str, english: &str) -> Vec<Part> {
    let ar = verses(arabic);
    let tr = verses(sound);
    let en = verses(english);
    let mut parts: Vec<Part> = SURAHS
        .iter()
        .enumerate()
        .map(|(i, n)| Part { title: format!("{}. {n}", i + 1), depth: 1, paras: vec![], cites: vec![] })
        .collect();
    for ((s, a), text) in &ar {
        let Some(p) = parts.get_mut(*s as usize - 1) else { continue };
        p.paras.push(text.clone());
        if let Some(t) = tr.get(&(*s, *a)) {
            // pronunciation, like the Greek and Hebrew transliteration
            p.paras.push(format!("\u{2063}{t}"));
        }
        if let Some(e) = en.get(&(*s, *a)) {
            p.paras.push(format!("{s}:{a}  {e}"));
        }
    }
    parts
}

fn download_quran() -> std::io::Result<()> {
    std::fs::create_dir_all(dir())?;
    let get = |u: &str| -> std::io::Result<String> {
        let b = bible_sword::install::get_bytes(u)?
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "Tanzil didn’t have the file"))?;
        Ok(String::from_utf8_lossy(&b).into_owned())
    };
    let parts = quran_parts(&get(QURAN_ARABIC)?, &get(QURAN_SOUND).unwrap_or_default(), &get(QURAN_ENGLISH)?);
    let verses: usize = parts.iter().map(|p| p.paras.len()).sum();
    // 6,236 verses, each in Arabic and English
    if verses < 6000 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Tanzil sent something other than the Quran text (the site may be busy); try again later",
        ));
    }
    std::fs::write(quran_path(), serde_json::to_vec(&parts).map_err(std::io::Error::other)?)
}


#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<?xml version="1.0"?>
<ThML><ThML.head><generalInfo><description>x</description></generalInfo></ThML.head>
<ThML.body>
<div1 title="The Epistle of Ignatius to the Ephesians" id="v.ii">
<pb n="49"/>
<h2>The Epistle of Ignatius to the Ephesians</h2>
<div2 title="Chapter I.—Praise of the Ephesians." id="v.ii.i">
<p class="normal">I have become acquainted with your name, much-beloved in God,<note n="1">Or, beloved name.</note> which ye have acquired by the habit of righteousness.</p>
<pb n="50"/>
<p>Being the followers of God, and stirring up yourselves by the <scripRef passage="Heb 10:24">blood of God</scripRef>, ye have perfectly accomplished the work.</p>
</div2>
<div2 title="Chapter II.—Congratulations and entreaties." id="v.ii.ii"><p>As to my fellow-servant Burrhus.</p></div2>
</div1>
</ThML.body></ThML>"#;

    #[test]
    fn a_book_s_pictures_are_read_fetched_and_kept_in_its_own_folder() {
        let xml = r#"<ThML.body><div1 title="One"><p>Words before <img src="files/plan.png" alt="A plan of
the city"/> and after.</p><img class="x" src='/ccel/schaff/anf01/files/map.gif'/><p>More.</p><p><img src="https://elsewhere.example/spy.png"/></p><p><img src="../../../etc/passwd"/></p></div1></ThML.body>"#;
        let parts = parse(xml);
        let paras: Vec<&str> = parts[0].paras.iter().map(String::as_str).collect();
        assert_eq!(paras[0], "Words before and after.");
        assert_eq!(picture(paras[1]), Some(("files/plan.png", "A plan of the city")));
        assert_eq!(picture(paras[2]), Some(("/ccel/schaff/anf01/files/map.gif", "")));
        assert_eq!(paras[3], "More.");
        crate::testutil::isolate();
        let asked = std::cell::RefCell::new(vec![]);
        get_pictures("npnf214", xml, &|u, to| {
            asked.borrow_mut().push(u.to_string());
            std::fs::write(to, b"png")
        });
        // beside the volume, only at CCEL, and only pictures
        assert_eq!(*asked.borrow(), ["https://ccel.org/ccel/s/schaff/files/plan.png", "https://ccel.org/ccel/schaff/anf01/files/map.gif"]);
        let kept = picture_file("npnf214", "files/plan.png").unwrap();
        assert!(kept.exists() && kept.starts_with(dir()));
        assert!(picture_file("npnf214", "../../../etc/passwd").is_none() && picture_file("anf01", "x/..png").is_none());
        remove("npnf214");
        assert!(!kept.exists());
    }

    #[test]
    fn one_download_of_a_volume_at_a_time() {
        let mine = Fetching::start("test-volume").expect("the first");
        assert!(is_downloading("test-volume") && Fetching::start("test-volume").is_none());
        drop(mine);
        assert!(!is_downloading("test-volume") && Fetching::start("test-volume").is_some());
    }

    #[test]
    fn a_verse_finds_where_the_volumes_cite_it_footnotes_included() {
        crate::testutil::isolate();
        let id = "npnf114";
        std::fs::create_dir_all(dir()).unwrap();
        std::fs::write(
            xml_path(id),
            r#"<ThML><ThML.body><div1 title="Homilies on John"><div2 title="Homily XXVII."><h2>John iii. 12, 13</h2>
<p>The first words, about something else entirely and quite long enough to stand alone here. And whence did God “so love the world”?<note n="1"><p><scripRef passage="John iii. 16" parsed="|John|3|16|0|0" osisRef="Bible:John.3.16">John iii. 16</scripRef>.</p></note> From no other source but only from his goodness.</p>
<p>Again he saith <scripRef passage="John iii. 14-16" osisRef="Bible:John.3.14-John.3.16">John iii. 14-16</scripRef>.</p></div2>
<div2 title="Homily XXVIII."><p>See <scripRef osisRef="Bible:Rom.5.8 Bible:Rom.9">the Apostle</scripRef>.</p></div2></div1></ThML.body></ThML>"#,
        )
        .unwrap();
        let parts = load(id).unwrap();
        assert!(parts.iter().all(|p| p.paras.iter().all(|t| !t.contains(CITE.0) && !t.contains(CITE.1))), "no marks left in the text");
        assert!(!parts[1].paras[1].contains("iii. 16"), "the footnote is still left out");
        let m = mentions(id, "John", 3, 16);
        assert_eq!(m.len(), 1, "one per part: {m:?}");
        assert_eq!(m[0].para, 1, "the verse itself, before a range that has it");
        let p = passage(&parts, &m[0]).unwrap();
        assert_eq!((p.work.as_str(), p.part.as_str()), ("Homilies on John", "Homily XXVII."));
        assert!(p.text.contains("From no other source"), "{}", p.text);
        assert_eq!(mentions(id, "John", 3, 15).len(), 1, "inside a range");
        assert_eq!(mentions(id, "Rom", 5, 8).len(), 1, "one of several in a tag");
        assert_eq!(mentions(id, "Rom", 9, 1).len(), 0, "a whole chapter cites no verse");
        forget(id);
        assert_eq!(mentions(id, "John", 3, 16).len(), 1, "read back from beside the volume");
        remove(id);
        assert!(!cites_path(id).exists());
        assert!(mentions(id, "John", 3, 16).is_empty());
        assert_eq!(verse_range("John.3.35-John.4.2"), Some(("John".into(), 3, 35, u16::MAX)));
    }

    /// The library names a sermon's own passage with a tag of its own, empty.
    #[test]
    fn a_sermon_is_found_by_the_passage_it_is_on() {
        crate::testutil::isolate();
        let id = "npnf110";
        std::fs::create_dir_all(dir()).unwrap();
        let words = "The words of this sermon run on for a while, longer than any heading would, so that they are not taken for one when it's looked up.";
        std::fs::write(
            xml_path(id),
            format!(
                r#"<ThML><ThML.body><div1 title="Homilies"><div2 type="Tractate" title="Chapter III. 6–21." n="XII" shorttitle="Tractate XII"><p>Tractate XII.</p>
<p><scripCom passage="John 3.6-21" osisRef="Bible:John.3.6-John.3.21"/><span>Chapter III. 6–21</span></p><p>{words}</p></div2>
<div2 title="Homily II"><p><scripCom type="Sermon" osisRef="Bible:John.4.1"/></p><p>Homily II.</p><p>{words}</p></div2></div1></ThML.body></ThML>"#
            ),
        )
        .unwrap();
        let f = found(id, "John", 3, 16);
        assert_eq!(f.iter().map(|x| x.on.as_deref()).collect::<Vec<_>>(), [Some("3:6–21")]);
        assert!(f[0].passage.text.starts_with("The words of this sermon"));
        assert_eq!(f[0].passage.part, "Tractate XII. Chapter III. 6–21.");
        assert_eq!(found(id, "John", 4, 1)[0].on.as_deref(), Some("4:1"));
        remove(id);
    }

    #[test]
    fn a_sermon_on_the_passage_comes_before_one_that_quotes_it() {
        crate::testutil::isolate();
        let id = "npnf107";
        std::fs::create_dir_all(dir()).unwrap();
        let words = "We observe, beloved, that the intimation with which we yesterday excited your attention has brought you together with more alacrity than usual.";
        std::fs::write(
            xml_path(id),
            format!(
                r#"<ThML><ThML.body><div1 title="Homilies on John"><div2 title="Tractate II."><p>{words} So <scripRef osisRef="Bible:John.3.16">John iii. 16</scripRef> says.</p></div2>
<div2 title="Tractate XII."><h3>Chapter <scripRef osisRef="Bible:John.3.6-John.3.21">III. 6-21</scripRef>.</h3><p>{words}</p></div2></div1></ThML.body></ThML>"#
            ),
        )
        .unwrap();
        let f = found(id, "John", 3, 16);
        assert_eq!(f.iter().map(|x| (x.passage.part.as_str(), x.on.as_deref())).collect::<Vec<_>>(), [("Tractate XII.", Some("3:6–21")), ("Tractate II.", None)]);
        assert!(f[0].passage.text.starts_with("We observe, beloved"), "its first words, not its heading: {}", f[0].passage.text);
        assert_eq!(found(id, "John", 3, 7).len(), 1);
        assert!(found(id, "Gen", 1, 1).is_empty());
        remove(id);
        // which volumes to suggest, as their titles say
        assert_eq!(volumes_on("John")[..2], ["npnf107", "npnf114"]);
        assert!(volumes_on("Jude").is_empty());
        assert_eq!(names_of("npnf114"), ("Chrysostom: Homilies on John and Hebrews".into(), "Nicene and Post-Nicene Fathers, Series I, volume XIV".into()));
        for id in ["Matt", "Ps", "Rom", "2Cor", "Phlm"].iter().flat_map(|b| volumes_on(b)) {
            assert!(VOLUMES.iter().any(|v| v.0 == id));
        }
    }

    #[test]
    fn a_volume_is_installed_read_once_and_removed() {
        crate::testutil::isolate();
        let id = "anf02";
        std::fs::create_dir_all(dir()).unwrap();
        // put in place whole, as a download is: another test looks through
        // the installed volumes at the same time
        let half = dir().join("anf02.part");
        std::fs::write(&half, SAMPLE).unwrap();
        std::fs::rename(&half, xml_path(id)).unwrap();
        assert!(is_installed(id));
        assert!(installed().contains(&id));
        let parts = load(id).unwrap();
        assert!(!parts.is_empty());
        assert!(cache_path(id).exists(), "parsed once, kept beside it");
        assert_eq!(load(id).unwrap(), parts, "and read back from there");
        remove(id);
        assert!(!is_installed(id) && !cache_path(id).exists());
        assert!(load(id).is_none());
        assert!(url(id).ends_with("/anf02.xml"));
    }

    #[test]
    fn the_quran_is_one_part_per_surah_with_its_three_texts() {
        let ar = "# Tanzil\n1|1|بِسْمِ اللَّهِ\n1|2|الْحَمْدُ لِلَّهِ\n";
        let tr = "1|1|Bismi Allahi\n";
        let en = "1|1|In the name of Allah\n1|2|Praise be to Allah\nbad line\n";
        let parts = quran_parts(ar, tr, en);
        assert_eq!(parts.len(), 114);
        assert_eq!(parts[0].title, "1. Al-Fatihah");
        assert_eq!(parts[0].paras, ["بِسْمِ اللَّهِ", "\u{2063}Bismi Allahi", "1:1  In the name of Allah", "الْحَمْدُ لِلَّهِ", "1:2  Praise be to Allah"]);
        assert!(parts[1].paras.is_empty());
        assert!(!is_installed(QURAN) || quran_path().exists());
    }

    #[test]
    fn reads_parts_in_order_without_footnotes() {
        let p = parse(SAMPLE);
        let titles: Vec<&str> = p.iter().map(|x| x.title.as_str()).collect();
        assert_eq!(
            titles,
            [
                "The Epistle of Ignatius to the Ephesians",
                "Chapter I.—Praise of the Ephesians.",
                "Chapter II.—Congratulations and entreaties."
            ]
        );
        assert_eq!(p[0].depth, 1);
        assert_eq!(p[1].depth, 2);
        // the repeated heading is dropped, the footnote left out
        assert!(p[0].paras.is_empty());
        assert_eq!(p[1].paras.len(), 2);
        assert!(p[1].paras[0].starts_with("I have become acquainted"));
        assert!(!p[1].paras[0].contains("Or, beloved name"));
        assert!(p[1].paras[1].contains("blood of God"));
        assert_eq!(p[2].paras, vec!["As to my fellow-servant Burrhus."]);
    }

    #[test]
    fn footnotes_with_paragraphs_do_not_split_text() {
        let xml = r#"<ThML.body><div2 title="Ch"><p>Through envy, those women, the Danaids<note n="18"><p>Some suppose these to have been the names of two martyrs.</p></note> and Dircae, suffered.</p></div2></ThML.body>"#;
        let p = parse(xml);
        assert_eq!(p[0].paras, vec!["Through envy, those women, the Danaids and Dircae, suffered."]);
    }

    #[test]
    fn page_breaks_do_not_swallow_text() {
        let s = strip_empty_tags(r#"<p>a</p><pb n="2"/><p>b<br/>c</p>"#);
        assert_eq!(s, "<p>a</p><p>bc</p>");
    }

    #[test]
    fn catalogue_is_complete_and_unique() {
        let mut ids: Vec<&str> = VOLUMES.iter().map(|v| v.0).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 37);
        assert!(url("anf01").ends_with("/schaff/anf01.xml"));
    }
}

#[cfg(test)]
mod url_checks {
    /// The Quran downloads and parses into all 114 surahs and 6,236 verses.
    #[test]
    #[ignore = "needs the internet; run with --ignored download_urls"]
    fn download_urls_quran_parses() {
        let get = |u: &str| {
            String::from_utf8_lossy(&bible_sword::install::get_bytes(u).unwrap().expect("Tanzil sent nothing")).into_owned()
        };
        let parts = super::quran_parts(&get(super::QURAN_ARABIC), &get(super::QURAN_SOUND), &get(super::QURAN_ENGLISH));
        assert_eq!(parts.len(), 114);
        let arabic = parts.iter().flat_map(|p| &p.paras).filter(|t| t.chars().next().is_some_and(|c| ('\u{0600}'..='\u{08FF}').contains(&c) || ('\u{FB50}'..='\u{FEFF}').contains(&c))).count();
        let english = parts.iter().flat_map(|p| &p.paras).filter(|t| t.contains(':') && t.chars().next().is_some_and(|c| c.is_ascii_digit())).count();
        assert_eq!(arabic, 6236, "Arabic verses");
        assert_eq!(english, 6236, "English verses");
        assert_eq!(parts[0].paras.len(), 7 * 3, "Al-Fatihah: Arabic, sound and English for 7 verses");
    }

    /// Every church-fathers volume, the audio Bible and Wikipedia still answer.
    #[test]
    #[ignore = "needs the internet; run with --ignored download_urls"]
    fn download_urls_fathers_audio_wikipedia() {
        let mut urls: Vec<String> = super::VOLUMES.iter().map(|v| super::url(v.0)).collect();
        for src in bible_core::audio::SOURCES {
            urls.extend(src.url("Gen", 1));
            urls.extend(src.url("Rev", 22));
        }
        urls.push("https://en.wikipedia.org/w/api.php?action=query&format=json&titles=Bible".into());
        urls.push(super::QURAN_ARABIC.into());
        urls.push(super::QURAN_ENGLISH.into());
        urls.push(super::QURAN_SOUND.into());
        let mut bad = vec![];
        for u in urls {
            match bible_sword::install::url_status(&u) {
                Ok(200) => println!("ok   {u}"),
                other => bad.push(format!("{u}: {other:?}")),
            }
        }
        assert!(bad.is_empty(), "unreachable downloads:\n{}", bad.join("\n"));
    }
}

// ----- the Quran, read in the same reader as the church fathers -----

#[cfg(test)]
mod quran_tests {
    use super::*;
    #[test]
    fn every_surah_has_a_name() {
        assert_eq!(SURAHS.len(), 114);
        assert_eq!(SURAHS[11], "Yusuf");
        assert_eq!(SURAHS[113], "An-Nas");
    }
    #[test]
    fn verses_pair_up() {
        let ar = "1|1|بِسْمِ ٱللَّهِ\n1|2|ٱلْحَمْدُ لِلَّهِ\n# Tanzil\n";
        let en = "1|1|In the name of Allah\n1|2|Praise be to Allah\n";
        let p = quran_parts(ar, "", en);
        assert_eq!(p.len(), 114);
        assert_eq!(p[0].title, "1. Al-Fatihah");
        assert_eq!(p[0].paras, vec!["بِسْمِ ٱللَّهِ", "1:1  In the name of Allah", "ٱلْحَمْدُ لِلَّهِ", "1:2  Praise be to Allah"]);
    }
}
