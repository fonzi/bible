//! Every article there is to get from the two encyclopedias, by what it's
//! about: the books' introductions, the people, the writers, the events. Each
//! is kept under the same name as where the app offers it by itself.

use crate::i18n::t;
use crate::wiki::From;
use bible_core::people::{people, Kind as Who};
use bible_core::timeline::{timeline, Event};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Books,
    People,
    /// angels, demons and the gods of the nations
    Others,
    Writers,
    Events,
}

pub const KINDS: [Kind; 5] = [Kind::Books, Kind::People, Kind::Others, Kind::Writers, Kind::Events];

impl Kind {
    pub fn name(self) -> String {
        t(match self {
            Kind::Books => "Books of the Bible",
            Kind::People => "People of the Bible",
            Kind::Others => "Angels, demons and other gods",
            Kind::Writers => "Christian writers",
            Kind::Events => "Events on the timeline",
        })
    }
}

/// An article that can be had.
#[derive(Clone)]
pub struct One {
    pub key: String,
    pub title: String,
    /// what it's about, in a line
    pub says: String,
    /// it's known to be there. Of most people that's only known by looking.
    pub sure: bool,
    get: Arc<dyn Fn() -> std::io::Result<bool> + Send + Sync>,
}

impl One {
    /// To download it, as one of the others do: by its own name.
    pub fn item(&self, bytes: Option<u64>) -> crate::jobs::Item {
        let (key, get, title) = (self.key.clone(), self.get.clone(), self.title.clone());
        crate::jobs::Item {
            key: format!("article:{}", self.key),
            name: self.title.clone(),
            bytes,
            ask: None,
            // be gentle with the site
            wait: 3,
            get: Arc::new(move || {
                // (got by itself since the list was made)
                if crate::wiki::load(&key).is_some() {
                    return Ok(());
                }
                match get() {
                    Ok(true) => Ok(()),
                    Ok(false) if crate::wiki::choices(&key).is_empty() => Err(format!("{}: {title}", t("There’s no article that’s surely about this"))),
                    Ok(false) => Err(format!("{}: {title}", t("It isn’t sure which article is theirs. Pick it on their page in Characters"))),
                    Err(e) => Err(e.to_string()),
                }
            }),
        }
    }
}

/// Where an event's article is kept.
pub fn event_key(e: &Event, from: From) -> String {
    let clean = |x: &str| x.to_lowercase().replace(|c: char| !c.is_ascii_alphanumeric(), "-");
    format!("{}time-{}-{}{}", crate::wiki::PERSON, clean(&e.lane), clean(&e.title), of_the_old(from))
}

/// (Wikipedia's were first, and are kept without a name)
pub fn of_the_old(from: From) -> &'static str {
    if from == From::Britannica { "-britannica" } else { "" }
}

/// Which of the kinds a saved article is, by where it's kept.
pub fn kind_of(key: &str) -> Kind {
    match key.strip_prefix(crate::wiki::PERSON) {
        None => Kind::Books,
        Some(k) if k.starts_with("time-") => Kind::Events,
        Some(k) if k.starts_with("bible-") => {
            if [From::Wikipedia, From::Britannica].iter().any(|f| of(*f, Kind::Others).iter().any(|o| o.key == key)) { Kind::Others } else { Kind::People }
        }
        Some(_) => Kind::Writers,
    }
}

/// `all`, made once.
pub fn of(from: From, kind: Kind) -> std::rc::Rc<Vec<One>> {
    thread_local! {
        static MADE: std::cell::RefCell<Vec<((From, Kind), std::rc::Rc<Vec<One>>)>> = const { std::cell::RefCell::new(vec![]) };
    }
    if let Some(v) = MADE.with(|m| m.borrow().iter().find(|m| m.0 == (from, kind)).map(|m| m.1.clone())) {
        return v;
    }
    let v = std::rc::Rc::new(all(from, kind));
    MADE.with(|m| m.borrow_mut().push(((from, kind), v.clone())));
    v
}

/// All there is of a kind, in the order you'd look for it: books as the Bible
/// has them, people by how often they're named, events by when.
pub fn all(from: From, kind: Kind) -> Vec<One> {
    let wikipedia = from == From::Wikipedia;
    match kind {
        Kind::Books => bible_core::intros::books()
            .filter_map(|b| {
                let i = bible_core::intros::intro(b)?;
                let art = if wikipedia { i.article.clone() } else { i.britannica.clone() };
                let (key, book) = (crate::wiki::book_key(b, from), b.to_string());
                (!art.is_empty()).then(|| One {
                    key,
                    title: bible_core::Ref::new(b, 1, 0).book_name().to_string(),
                    says: format!("“{art}”"),
                    sure: true,
                    get: Arc::new(move || crate::wiki::fetch_book(&book, from, &art).map(|_| true)),
                })
            })
            .collect(),
        Kind::People | Kind::Others => {
            let list = &people().list;
            let mut who: Vec<usize> = (0..list.len()).filter(|i| !list[*i].unnamed() && !list[*i].people && matches!(list[*i].kind, Who::Person | Who::God) == (kind == Kind::People)).collect();
            // (those with an article that's known of come first)
            who.sort_by_key(|i| (crate::characters::titled(&list[*i], from).is_none(), std::cmp::Reverse(list[*i].refs.len())));
            who.into_iter()
                .map(|i| {
                    let (key, get) = crate::characters::article_on(i, from);
                    let sure = crate::characters::titled(&list[i], from).is_some();
                    One { key, title: crate::characters::told_apart(&list[i]), says: crate::characters::who(&list[i]), sure, get }
                })
                .collect()
        }
        Kind::Writers => {
            let mut v: Vec<One> = crate::authors::AUTHORS
                .iter()
                .filter_map(|x| {
                    let title = if wikipedia { x.article } else { crate::authors::britannica(x)? };
                    let key = format!("{}{}", crate::authors::key(x), of_the_old(from));
                    let k = key.clone();
                    Some(One { key, title: x.name.to_string(), says: crate::authors::line(x), sure: true, get: Arc::new(move || crate::wiki::fetch_titled(&k, from, title).map(|_| true)) })
                })
                .collect();
            v.sort_by_key(|o| o.title.to_lowercase());
            v
        }
        Kind::Events => {
            let tl = timeline();
            let art = move |e: &'static Event| if wikipedia { &e.wiki } else { &e.britannica };
            let mut v: Vec<&'static Event> = tl.events.iter().filter(|e| !art(e).is_empty()).collect();
            v.sort_by_key(|e| e.start);
            v.into_iter()
                .map(|e| {
                    let key = event_key(e, from);
                    let k = key.clone();
                    One { key, title: e.title.clone(), says: format!("{} · “{}”", crate::i18n::years(&bible_core::timeline::span(e.start, e.end(), e.approx)), art(e)), sure: true, get: Arc::new(move || crate::wiki::fetch_titled(&k, from, art(e)).map(|_| true)) }
                })
                .collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every title that's written down is the name of an article there.
    #[test]
    #[ignore = "asks Wikisource"]
    fn download_urls_every_britannica_title_is_there() {
        let tl = timeline();
        let mut all: Vec<&str> = tl.events.iter().map(|e| e.britannica.as_str()).chain(crate::authors::AUTHORS.iter().filter_map(crate::authors::britannica)).chain(people().list.iter().filter_map(|p| crate::characters::titled(p, From::Britannica))).filter(|t| !t.is_empty()).collect();
        all.sort();
        all.dedup();
        let missing = crate::wiki::finding_tests::missing(From::Britannica, &all);
        assert!(missing.is_empty(), "{missing:?}");
    }

    #[test]
    fn every_article_is_listed_once_by_its_kind() {
        // QA: the Amorites are no person, and their page offers no article
        assert!(all(From::Wikipedia, Kind::People).iter().chain(&all(From::Wikipedia, Kind::Others)).all(|o| o.title != "Amorites" && o.title != "Amorite"));
        let n = |from, k| all(from, k).len();
        assert!(n(From::Wikipedia, Kind::Books) >= 66 && n(From::Britannica, Kind::Books) >= 66, "and the deuterocanon's");
        assert!(n(From::Wikipedia, Kind::People) > 2_000 && n(From::Wikipedia, Kind::Others) > 20);
        assert_eq!(n(From::Wikipedia, Kind::Writers), crate::authors::AUTHORS.len());
        assert!(n(From::Wikipedia, Kind::Events) > 200 && n(From::Britannica, Kind::Events) > 180 && n(From::Britannica, Kind::Writers) > 30);
        // (and told by where it's kept)
        for from in [From::Wikipedia, From::Britannica] {
            for k in KINDS {
                assert_eq!(kind_of(&all(from, k)[0].key), k);
            }
        }
        for from in [From::Wikipedia, From::Britannica] {
            let mut keys: Vec<String> = KINDS.iter().flat_map(|k| all(from, *k)).map(|o| o.key).collect();
            let whole = keys.len();
            keys.sort();
            keys.dedup();
            assert_eq!(keys.len(), whole, "each has a place of its own");
        }
        // the owner: "are we sure about britannica not having anything about jesus"
        assert!(all(From::Britannica, Kind::People).iter().any(|o| o.title.starts_with("Jesus") && o.sure));
        // the best known first, and told apart
        let people = all(From::Wikipedia, Kind::People);
        assert!(people[..12].iter().any(|o| o.title.starts_with("David")), "{:?}", people[..12].iter().map(|o| &o.title).collect::<Vec<_>>());
        assert!(people.iter().any(|o| o.title == "Mary (mother of Jesus)"));
        // and kept where their own page keeps it
        assert!(all(From::Wikipedia, Kind::Others).iter().any(|o| o.title == "Gabriel" && o.key.starts_with("person-bible-gabriel") && o.key.ends_with("-wikipedia")));
    }
}
