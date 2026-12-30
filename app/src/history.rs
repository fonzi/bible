//! Church history articles for offline reading. The events on Today are one
//! line each, with no article of their own; when the person asks, each event
//! is looked up with Wikipedia's own search and the closest article's summary
//! is saved. The match is Wikipedia's, and the app says so.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Clone, Serialize, Deserialize)]
pub struct Article {
    pub title: String,
    pub extract: String,
}

fn path() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("bible-app/history.json")
}

/// The key an event is saved under: its date and year.
pub fn key(month: u32, day: u32, year: i32) -> String {
    format!("{month}-{day}-{year}")
}

pub fn load() -> BTreeMap<String, Article> {
    std::fs::read(path())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn is_downloaded() -> bool {
    path().exists()
}

fn get_json(url: &str) -> std::io::Result<serde_json::Value> {
    let b = bible_sword::install::get_bytes(url)?
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "Wikipedia sent nothing"))?;
    serde_json::from_slice(&b).map_err(std::io::Error::other)
}

/// Look up every event and save the closest article's summary. Events
/// Wikipedia finds nothing for are left out.
pub fn download(progress: &mut dyn FnMut(usize, usize)) -> std::io::Result<usize> {
    download_with(&get_json, progress)
}

/// The download, asking `get` for each address (Wikipedia, or a test's).
fn download_with(get: &dyn Fn(&str) -> std::io::Result<serde_json::Value>, progress: &mut dyn FnMut(usize, usize)) -> std::io::Result<usize> {
    let events: Vec<_> = bible_core::onthisday::events().collect();
    let mut out = BTreeMap::new();
    for (i, e) in events.iter().enumerate() {
        progress(i, events.len());
        if bible_sword::install::stopped() {
            return Err(std::io::Error::other(bible_sword::install::STOPPED));
        }
        let q = urlencoding::encode(e.text.trim_end_matches('.'));
        let search = format!(
            "https://en.wikipedia.org/w/api.php?action=query&list=search&srlimit=1&format=json&srsearch={q}"
        );
        let Ok(found) = get(&search) else { continue };
        let Some(title) = found["query"]["search"][0]["title"].as_str() else { continue };
        let summary = format!(
            "https://en.wikipedia.org/api/rest_v1/page/summary/{}",
            urlencoding::encode(&title.replace(' ', "_"))
        );
        let Ok(s) = get(&summary) else { continue };
        if let Some(extract) = s["extract"].as_str().filter(|t| !t.is_empty()) {
            out.insert(
                key(e.month, e.day, e.year),
                Article { title: title.to_string(), extract: extract.to_string() },
            );
        }
    }
    progress(events.len(), events.len());
    if out.is_empty() {
        return Err(std::io::Error::other("Wikipedia couldn’t be reached"));
    }
    if let Some(d) = path().parent() {
        std::fs::create_dir_all(d)?;
    }
    std::fs::write(path(), serde_json::to_vec(&out).map_err(std::io::Error::other)?)?;
    Ok(out.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// both tests use the one saved file
    static FILE: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn an_event_is_saved_under_its_date_and_year() {
        assert_eq!(key(10, 31, 1517), "10-31-1517");
        assert_eq!(key(1, 1, -4), "1-1--4", "a year before Christ keeps its sign");
    }

    #[test]
    fn saved_articles_load_back_and_a_broken_file_loads_as_none() {
        let _one = FILE.lock().unwrap_or_else(|e| e.into_inner());
        crate::testutil::isolate();
        let p = path();
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        let mut m = BTreeMap::new();
        m.insert(key(10, 31, 1517), Article { title: "Ninety-five Theses".into(), extract: "A list of propositions…".into() });
        std::fs::write(&p, serde_json::to_vec(&m).unwrap()).unwrap();
        assert!(is_downloaded());
        let got = load();
        assert_eq!(got.len(), 1);
        assert_eq!(got["10-31-1517"].title, "Ninety-five Theses");
        std::fs::write(&p, b"{ not json").unwrap();
        assert!(load().is_empty(), "a damaged file is no articles, not a crash");
        std::fs::remove_file(&p).unwrap();
        assert!(!is_downloaded());
        assert!(load().is_empty());
    }

    #[test]
    fn each_event_is_looked_up_and_its_summary_saved() {
        let _one = FILE.lock().unwrap_or_else(|e| e.into_inner());
        crate::testutil::isolate();
        let asked = std::cell::RefCell::new(vec![]);
        let wiki = |url: &str| -> std::io::Result<serde_json::Value> {
            asked.borrow_mut().push(url.to_string());
            if url.contains("list=search") {
                // one event Wikipedia finds nothing for
                if asked.borrow().len() == 1 {
                    return Ok(serde_json::json!({"query": {"search": []}}));
                }
                Ok(serde_json::json!({"query": {"search": [{"title": "Council of Nicaea"}]}}))
            } else {
                assert!(url.contains("/page/summary/Council_of_Nicaea"), "{url}");
                Ok(serde_json::json!({"extract": "The first ecumenical council."}))
            }
        };
        let mut steps = vec![];
        let n = download_with(&wiki, &mut |i, of| steps.push((i, of))).unwrap();
        let events = bible_core::onthisday::events().count();
        assert_eq!(n, events - 1, "all but the one with no article");
        assert_eq!(steps.last(), Some(&(events, events)), "progress ends at the end");
        assert!(is_downloaded());
        assert!(load().values().all(|a| a.title == "Council of Nicaea"));
        // nothing reached: an error, and nothing written over what's there
        let offline = |_: &str| -> std::io::Result<serde_json::Value> { Err(std::io::Error::other("offline")) };
        assert!(download_with(&offline, &mut |_, _| {}).is_err());
        assert_eq!(load().len(), events - 1);
        std::fs::remove_file(path()).unwrap();
    }
}

#[cfg(test)]
mod url_checks {
    /// One event looked up the way the download does: Wikipedia's search
    /// finds an article, and its summary has text.
    #[test]
    #[ignore = "needs the internet; run with --ignored download_urls"]
    fn download_urls_history_lookup() {
        let q = urlencoding::encode("The Council of Trent decrees the canon of Scripture");
        let found = super::get_json(&format!(
            "https://en.wikipedia.org/w/api.php?action=query&list=search&srlimit=1&format=json&srsearch={q}"
        ))
        .unwrap();
        let title = found["query"]["search"][0]["title"].as_str().expect("a search result");
        let s = super::get_json(&format!(
            "https://en.wikipedia.org/api/rest_v1/page/summary/{}",
            urlencoding::encode(&title.replace(' ', "_"))
        ))
        .unwrap();
        assert!(s["extract"].as_str().is_some_and(|t| t.len() > 50), "{title} has a summary");
    }
}
