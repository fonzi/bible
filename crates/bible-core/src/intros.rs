//! Introductions to each book of the Bible, built in so they work offline.
//! Text from Wikipedia (CC BY-SA 4.0), plus a short line giving the traditional
//! author and date. Built by tools/mkintros.py.

use once_cell::sync::Lazy;
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Deserialize)]
pub struct Intro {
    /// Wikipedia article title
    pub article: String,
    /// the article in the Encyclopædia Britannica of 1911, or "": a few of
    /// the Apocrypha have none
    #[serde(default)]
    pub britannica: String,
    pub text: String,
    /// traditional author and date
    pub traditional: String,
}

impl Intro {
    pub fn url(&self) -> String {
        format!(
            "https://en.wikipedia.org/wiki/{}",
            self.article.replace(' ', "_")
        )
    }

    pub fn credit(&self) -> String {
        format!(
            "From the Wikipedia article “{}”, CC BY-SA 4.0.",
            self.article
        )
    }
}

static ALL: Lazy<HashMap<String, Intro>> = Lazy::new(|| serde_json::from_str(include_str!("../data/intros.json")).expect("intros.json"));

pub fn intro(book: &str) -> Option<&'static Intro> {
    ALL.get(book)
}

/// Every book that has one, the 66 in their order and then the others.
pub fn books() -> impl Iterator<Item = &'static str> {
    let first = &crate::v11n::kjv().books;
    let mut rest: Vec<&str> = ALL.keys().map(String::as_str).filter(|k| !first.iter().any(|b| b.osis == *k)).collect();
    rest.sort_unstable();
    first.iter().map(|b| b.osis.as_str()).filter(|b| ALL.contains_key(*b)).chain(rest)
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_book_of_the_66_has_its_britannica_article() {
        for b in crate::v11n::kjv().books.iter().take(66) {
            assert!(!super::intro(&b.osis).unwrap().britannica.is_empty(), "{}", b.osis);
        }
        assert_eq!(super::intro("Num").unwrap().britannica, "Numbers, Book of");
        assert!(super::intro("Sus").unwrap().britannica.is_empty(), "Susanna has none");
    }

    #[test]
    fn every_book() {
        for b in crate::v11n::kjv().books.iter().take(66) {
            let i = super::intro(&b.osis).unwrap_or_else(|| panic!("{}", b.osis));
            assert!(i.text.len() > 100 && !i.traditional.is_empty());
        }
    }
}
