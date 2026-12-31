//! Biblical places with coordinates, and the base map geography.
//!
//! Places come from STEPBible's TIPNR (CC BY 4.0, STEPBible.org / Tyndale House,
//! geolocations from OpenBible.info): names and verses only. Its short
//! descriptions were adapted from an AI's output, so they're never used. Geography is Natural Earth (public domain),
//! clipped to the lands of the Bible. Both are converted by tools/ in the source tree.

use crate::refs::parse_osis;
use once_cell::sync::Lazy;
use std::collections::HashMap;
use std::io::Read;

pub const CREDIT: &str = "Places: STEPBible.org TIPNR (CC BY 4.0), locations from OpenBible.info. Map data: Natural Earth (public domain).";

fn gunzip(bytes: &[u8]) -> String {
    let mut s = String::new();
    let _ = flate2::read::GzDecoder::new(bytes).read_to_string(&mut s);
    s
}

#[derive(Debug, Clone)]
pub struct Place {
    pub name: String,
    pub lat: f64,
    pub lon: f64,
    /// OSIS references, "Gen.12.6"
    pub refs: Vec<String>,
}

/// Places of unknown site that the source draws where another is.
const LOST: &[(&str, f64, f64)] = &[
    ("Alush", 28.77, 33.4005), ("Kibroth-hattaavah", 28.9167, 34.5), ("Rithmah", 31.8099, 34.9365), ("Rimmon-perez", 31.8099, 34.9365), ("Libnah", 31.8099, 34.9365),
    ("Rissah", 30.3174, 35.4072), ("Kehelathah", 30.3174, 35.4072), ("Shepher Mount", 30.3174, 35.4072), ("Haradah", 30.3174, 35.4072), ("Makheloth", 30.3174, 35.4072),
    ("Tahath", 30.3174, 35.4072), ("Terah", 30.3174, 35.4072), ("Mithkah", 30.3174, 35.4072), ("Hashmonah", 30.3174, 35.4072), ("Moseroth", 30.3174, 35.4072),
    ("Moserah", 30.3174, 35.4072), ("Bene-jaakan", 30.3174, 35.4072), ("Abronah", 29.758, 35.0306), ("Zalmonah", 31.4968, 35.7828), ("Oboth", 31.4968, 35.7828),
    ("Iye-abarim", 31.4968, 35.7828), ("Diblathaim", 31.4968, 35.7828),
];
/// Lands, and one town, that the source draws in another land: the name,
/// where it has it, and where it was (the middle, roughly).
const MOVED: &[(&str, f64, f64, f64, f64)] = &[
    // with Phoenicia; the coast from Gaza to Ekron
    ("Philistia", 33.5632, 35.3663, 31.6, 34.55),
    // the middle of modern Turkey; the Roman province, round Ephesus
    ("Asia", 39.23, 32.73, 38.3, 28.1),
    // the Taurus; the high plain round Caesarea of Cappadocia
    ("Cappadocia", 36.7319, 35.4863, 38.7, 34.9),
    // by Ephesus
    ("Greece", 37.9533, 27.3678, 38.3, 22.9),
    // with Media's Ecbatana; Persepolis
    ("Persia", 34.7983, 48.515, 29.935, 52.89),
    // with Edom; by then the south of Judea
    ("Idumea", 30.7347, 35.6063, 31.35, 34.95),
    // with Dibon; Feinan
    ("Punon", 31.4968, 35.7828, 30.627, 35.494),
];

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01
}

impl Place {
    /// Its name as the app speaks: "Jerusalén".
    pub fn said(&self) -> &str {
        let spanish = crate::refs::in_spanish();
        // two of one name, and names an older one hides
        match (self.name.as_str(), spanish) {
            ("Antioch", _) if self.lon < 33.0 => return if spanish { "Antioquía de Pisidia" } else { "Antioch of Pisidia" },
            ("Caphtor", _) => return if spanish { "Creta (Caftor)" } else { "Crete (Caphtor)" },
            ("Acco", _) => return if spanish { "Aco (Tolemaida)" } else { "Acco (Ptolemais)" },
            (_, false) => return &self.name,
            _ => {}
        }
        crate::names_es::of(crate::names_es::PLACES, &self.name).unwrap_or(&self.name)
    }

    /// The first verse that names it.
    pub fn first(&self) -> Option<crate::Ref> {
        let at = |r: &crate::Ref| crate::v11n::kjv().books.iter().position(|b| b.osis == r.book);
        self.refs.iter().filter_map(|r| parse_osis(r)).min_by_key(|r| (at(r), r.chapter, r.verse))
    }
}

pub struct Places {
    pub list: Vec<Place>,
    /// (book, chapter) -> [(place index, verses)]
    by_chapter: HashMap<(String, u16), Vec<(usize, Vec<u16>)>>,
}

impl Places {
    fn parse(text: &str) -> Places {
        let mut list = Vec::new();
        let mut by_chapter: HashMap<(String, u16), Vec<(usize, Vec<u16>)>> = HashMap::new();
        for line in text.lines() {
            let c: Vec<&str> = line.split('\t').collect();
            if c.len() < 4 {
                continue;
            }
            let (Ok(lat), Ok(lon)) = (c[1].parse(), c[2].parse()) else {
                continue;
            };
            // a camp no one can find borrows a neighbour's spot: Moses came
            // out of the desert into Canaan by it
            if LOST.iter().any(|(n, la, lo)| c[0] == *n && near(lat, *la) && near(lon, *lo)) {
                continue;
            }
            let (lat, lon) = MOVED.iter().find(|m| c[0] == m.0 && near(lat, m.1) && near(lon, m.2)).map_or((lat, lon), |m| (m.3, m.4));
            // where the source doesn't know, it says 0, 14: that's a spot in
            // the Congo, and Gerasa was drawn there
            if (lat, lon) == (0.0, 14.0) {
                continue;
            }
            let refs: Vec<String> = c[3]
                .split(' ')
                .filter(|s| !s.is_empty())
                .map(String::from)
                .collect();
            let idx = list.len();
            for r in &refs {
                let Some(rf) = parse_osis(r) else { continue };
                let e = by_chapter.entry((rf.book.clone(), rf.chapter)).or_default();
                match e.iter_mut().find(|(i, _)| *i == idx) {
                    Some((_, vs)) => vs.push(rf.verse),
                    None => e.push((idx, vec![rf.verse])),
                }
            }
            list.push(Place {
                name: c[0].to_string(),
                lat,
                lon,
                refs,
            });
        }
        Places { list, by_chapter }
    }

    /// Places mentioned in a chapter, with the verses that mention them.
    pub fn in_chapter(&self, book: &str, chapter: u16) -> Vec<(&Place, &[u16])> {
        self.by_chapter
            .get(&(book.to_string(), chapter))
            .map(|v| {
                v.iter()
                    .map(|(i, vs)| (&self.list[*i], vs.as_slice()))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Places named anywhere in a book, most-mentioned first, with how many verses.
    pub fn in_book(&self, book: &str) -> Vec<(&Place, usize)> {
        let mut counts: HashMap<usize, usize> = HashMap::new();
        for ((b, _), list) in &self.by_chapter {
            if b == book {
                for (i, vs) in list {
                    *counts.entry(*i).or_default() += vs.len();
                }
            }
        }
        let mut v: Vec<(&Place, usize)> = counts
            .into_iter()
            .map(|(i, n)| (&self.list[i], n))
            .collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.name.cmp(&b.0.name)));
        v
    }

    pub fn find(&self, name: &str) -> Vec<&Place> {
        let n = name.to_lowercase();
        self.list
            .iter()
            .filter(|p| p.name.to_lowercase() == n)
            .collect()
    }
}

pub fn places() -> &'static Places {
    static P: Lazy<Places> =
        Lazy::new(|| Places::parse(&gunzip(include_bytes!("../data/places.tsv.gz"))));
    &P
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeKind {
    Land,
    /// A hole in the land polygon before it (inland sea)
    Hole,
    /// A lake
    Water,
    River,
}

pub struct Shape {
    pub kind: ShapeKind,
    /// (lon, lat)
    pub pts: Vec<(f64, f64)>,
}

pub fn geography() -> &'static [Shape] {
    static G: Lazy<Vec<Shape>> = Lazy::new(|| {
        gunzip(include_bytes!("../data/geo.txt.gz"))
            .lines()
            .filter_map(|l| {
                let mut it = l.split(' ');
                let kind = match it.next()? {
                    "L" => ShapeKind::Land,
                    "H" => ShapeKind::Hole,
                    "W" => ShapeKind::Water,
                    "R" => ShapeKind::River,
                    _ => return None,
                };
                let pts = it
                    .filter_map(|p| {
                        let (x, y) = p.split_once(',')?;
                        Some((x.parse().ok()?, y.parse().ok()?))
                    })
                    .collect();
                Some(Shape { kind, pts })
            })
            .collect()
    });
    &G
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A simulated pastor and a history teacher: Asia was east of Phrygia,
    /// the Philistines in Lebanon, and Moses's camps in Canaan.
    #[test]
    fn the_lands_are_where_they_were() {
        let at = |n: &str| places().list.iter().filter(|p| p.name == n).map(|p| (p.lat, p.lon)).collect::<Vec<_>>();
        let one = |n: &str| at(n)[0];
        assert!((one("Asia").1 - one("Ephesus").1).abs() < 1.5 && one("Asia").1 < one("Phrygia").1);
        assert!(one("Philistia").0 < one("Jerusalem").0 && one("Philistia").1 < one("Jerusalem").1);
        assert!(one("Greece").1 < 25.0 && one("Persia").1 > one("Media").1);
        assert_eq!(at("Libnah").len(), 1, "the city; the camp of Numbers 33 isn't there");
        for n in ["Rissah", "Terah", "Moseroth", "Zalmonah"] {
            assert!(at(n).is_empty(), "{n}");
        }
        let said: Vec<&str> = places().find("Antioch").iter().map(|p| p.said()).collect();
        assert_eq!(said.len(), 2);
        assert!(said.contains(&"Antioch of Pisidia") && said.contains(&"Antioch"));
    }

    /// Following Paul on the map showed Trogyllium in the middle of Africa.
    #[test]
    fn a_place_no_one_can_find_isnt_drawn_somewhere() {
        assert!(places().find("Trogyllium").is_empty() && places().find("Miletus").len() == 1);
        let far: Vec<_> = places().list.iter().filter(|p| !(5.0..50.0).contains(&p.lat) || !(-12.0..80.0).contains(&p.lon)).map(|p| &p.name).collect();
        assert!(far.is_empty(), "{far:?}");
    }

    #[test]
    fn a_place_says_where_its_named_first_and_nothing_an_ai_wrote() {
        let first = |n: &str| places().find(n).iter().filter_map(|p| p.first()).map(|r| r.to_string()).collect::<Vec<_>>();
        assert!(first("Nineveh").contains(&"Genesis 10:11".to_string()), "{:?}", first("Nineveh"));
        // names, numbers and verses: no sentence to have been made up
        let raw = gunzip(include_bytes!("../data/places.tsv.gz"));
        assert!(raw.lines().all(|l| l.split('\t').count() == 4) && !raw.contains("known for"));
    }

    #[test]
    fn loads_places() {
        let p = places();
        assert!(p.list.len() > 900);
        let names: Vec<_> = p
            .in_chapter("John", 3)
            .iter()
            .map(|(p, _)| p.name.clone())
            .collect();
        assert!(names.iter().any(|n| n == "Aenon"), "{names:?}");
        assert!(!p.find("Jerusalem").is_empty());
        assert!(
            geography()
                .iter()
                .filter(|s| s.kind == ShapeKind::Land)
                .count()
                > 5
        );
    }
}
