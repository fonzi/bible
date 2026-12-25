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
    dirs::data_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("bible-app/fathers")
}

fn xml_path(id: &str) -> PathBuf {
    dir().join(format!("{id}.xml"))
}
/// Bump the number when parsing changes, so volumes are read again.
const PARSE_VERSION: u32 = 2;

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
    let _ = std::fs::remove_file(xml_path(id));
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
    Ok(())
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Part {
    pub title: String,
    /// 1 for a book's main divisions, deeper for chapters inside them
    pub depth: u8,
    pub paras: Vec<String>,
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
            Some(j) => rest = &rest[i + j + "</note>".len()..],
            None => {
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// Read a ThML volume into its parts, in order. Footnotes are left out.
pub fn parse(xml: &str) -> Vec<Part> {
    let body = match xml.find("<ThML.body") {
        Some(i) => &xml[i..],
        None => xml,
    };
    let doc = scraper::Html::parse_fragment(&strip_empty_tags(&strip_notes(body)));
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
            let scraper::Node::Element(e) = c.value() else { continue };
            let name = e.name();
            if let Some(d) = name.strip_prefix("div").and_then(|d| d.parse::<u8>().ok()) {
                let title = clean(e.attr("title").unwrap_or(""));
                parts.push(Part {
                    title: if title.is_empty() { "Untitled".into() } else { title },
                    depth: d,
                    paras: vec![],
                });
                walk(c, parts);
            } else if name == "p" || name.len() == 2 && name.starts_with('h') {
                let mut t = String::new();
                text_of(c, &mut t);
                let t = clean(&t);
                if !t.is_empty() {
                    if parts.is_empty() {
                        parts.push(Part { title: "Front matter".into(), depth: 1, paras: vec![] });
                    }
                    let last = parts.last_mut().unwrap();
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
        .map(|(i, n)| Part { title: format!("{}. {n}", i + 1), depth: 1, paras: vec![] })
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
    fn a_volume_is_installed_read_once_and_removed() {
        crate::testutil::isolate();
        let id = "anf02";
        std::fs::create_dir_all(dir()).unwrap();
        std::fs::write(xml_path(id), SAMPLE).unwrap();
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
