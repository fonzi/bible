//! Everyone the Bible names: who they are, their family, and the verses.
//!
//! From STEPBible's TIPNR (CC BY 4.0, STEPBible.org / Tyndale House,
//! Cambridge), converted by tools/mkpeople.py: names, family, time, tribe and
//! verses only, never its descriptions, which were adapted from an AI's
//! output. Someone is TIPNR's own entry, never a name: 29 share "Zechariah".

use crate::refs::{parse_osis, Ref};
use once_cell::sync::Lazy;
use std::collections::HashMap;
use std::io::Read;

pub const CREDIT: &str = "Names, family and verses: STEPBible.org TIPNR (CC BY 4.0).";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Person,
    Angel,
    Demon,
    /// a god of the nations
    OtherGod,
    God,
}

/// Someone's tie to another, by their place in the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tie {
    pub who: usize,
    /// not certain: TIPNR's own doubt, or a reading rather than the text
    pub perhaps: bool,
    /// further back than a parent
    pub ancestor: bool,
}

#[derive(Debug)]
pub struct Person {
    /// "Ruth@Rut.1.4": TIPNR's name for them, and never another's
    pub id: String,
    pub name: String,
    /// their name in English, whatever the app speaks: the encyclopedias'
    /// and the dictionaries'
    pub english: String,
    /// other names the text calls them by
    pub also: Vec<String>,
    pub kind: Kind,
    pub woman: bool,
    /// the text doesn't say whether a man or a woman
    pub unsaid: bool,
    /// a people rather than a person ("Arvadites")
    pub people: bool,
    /// "King", "Prophet": what TIPNR lists them as ("" for most)
    pub role: String,
    /// an index into [`ERAS`]
    pub era: Option<usize>,
    pub tribe: String,
    pub parents: Vec<Tie>,
    pub mates: Vec<Tie>,
    pub siblings: Vec<Tie>,
    pub children: Vec<Tie>,
    /// where they stand on the whole tree: columns run by time
    pub x: f64,
    pub y: f64,
    /// who their line comes from on the tree
    pub up: Option<usize>,
    pub second: Option<usize>,
    /// on the line from Adam to Jesus
    pub spine: bool,
    pub up_perhaps: bool,
    pub second_perhaps: bool,
    /// 0: Adam's line, and the angels and demons; 1: families without a line;
    /// 2: people named alone; 3: other gods
    pub layer: usize,
    /// OSIS references, in the Bible's order
    pub refs: Vec<String>,
}

/// The times TIPNR puts people in, with Eden before the Fall.
pub const ERAS: [&str; 9] = [
    "Eden",
    "Before the Flood",
    "The Patriarchs",
    "Egypt and the wilderness",
    "Before the monarchy",
    "United monarchy",
    "Divided monarchy",
    "Exile and return",
    "New Testament",
];

pub struct People {
    pub list: Vec<Person>,
    /// the first column of each era on the tree, and the end
    pub columns: Vec<f64>,
    by_id: HashMap<String, usize>,
    /// how many go by each name
    named: HashMap<String, usize>,
    by_verse: HashMap<(String, u16, u16), Vec<usize>>,
    /// the verses that name God: too many to list him under each
    of_god: std::collections::HashSet<String>,
}

fn ties(s: &str) -> Vec<Tie> {
    s.split(' ')
        .filter_map(|t| {
            let who = t.trim_end_matches(['?', 'a']).parse().ok()?;
            Some(Tie { who, perhaps: t.contains('?'), ancestor: t.contains('a') })
        })
        .collect()
}

impl People {
    fn parse(text: &str) -> People {
        let mut lines = text.lines();
        let columns: Vec<f64> = lines.next().unwrap_or("").split('\t').skip(1).take(10).filter_map(|c| c.parse().ok()).collect();
        let mut list = Vec::new();
        for l in lines {
            let c: Vec<&str> = l.split('\t').collect();
            if c.len() != 18 {
                continue;
            }
            let flags: u8 = c[15].parse().unwrap_or(0);
            let role = c[5].to_string();
            let spanish = crate::refs::in_spanish().then(|| crate::names_es::of(crate::names_es::PEOPLE, c[1])).flatten();
            list.push(Person {
                id: c[0].into(),
                name: spanish.unwrap_or(c[1]).into(),
                english: c[1].into(),
                // (found by the English one too: an English Bible has it)
                also: c[2].split(", ").chain(spanish.map(|_| c[1]))
                    // (Judges 18:30 has "Manasseh" for him in some copies; no one calls him so)
                    .filter(|s| !s.is_empty() && !(c[0].starts_with("Moses@") && *s == "Manasseh")).map(String::from).collect(),
                kind: match c[3] {
                    "a" => Kind::Angel,
                    "d" => Kind::Demon,
                    "o" => Kind::OtherGod,
                    "G" => Kind::God,
                    _ => Kind::Person,
                },
                woman: c[4] == "f",
                unsaid: c[4].is_empty(),
                people: c[4] == "g",
                role: if ["Man", "Woman"].contains(&role.as_str()) { String::new() } else { role },
                era: c[6].parse().ok(),
                tribe: c[7].into(),
                parents: ties(c[8]),
                mates: ties(c[9]),
                siblings: ties(c[10]),
                children: vec![],
                x: c[11].parse().unwrap_or(0.0),
                y: c[12].parse().unwrap_or(0.0),
                up: c[13].parse().ok(),
                second: c[14].parse().ok(),
                spine: flags & 1 > 0,
                up_perhaps: flags & 2 > 0,
                second_perhaps: flags & 4 > 0,
                layer: c[16].parse().unwrap_or(0),
                refs: c[17].split(' ').filter(|s| !s.is_empty()).map(String::from).collect(),
            });
        }
        // a doubt about the line is a doubt about the parent
        for p in &mut list {
            for t in &mut p.parents {
                t.perhaps |= (p.up_perhaps && p.up == Some(t.who)) || (p.second_perhaps && p.second == Some(t.who));
            }
        }
        // the other way round: children, and a marriage told from one side
        let mut kids: Vec<Vec<Tie>> = vec![vec![]; list.len()];
        let mut wed: Vec<Vec<Tie>> = vec![vec![]; list.len()];
        for (i, p) in list.iter().enumerate() {
            for t in p.parents.iter().filter(|t| !t.ancestor) {
                kids[t.who].push(Tie { who: i, ..*t });
            }
            for t in &p.mates {
                wed[t.who].push(Tie { who: i, ..*t });
            }
        }
        for (p, (k, w)) in list.iter_mut().zip(kids.into_iter().zip(wed)) {
            p.children = k;
            for t in w {
                if !p.mates.iter().any(|m| m.who == t.who) {
                    p.mates.push(t);
                }
            }
        }
        let mut named = HashMap::new();
        let mut by_verse: HashMap<_, Vec<usize>> = HashMap::new();
        for (i, p) in list.iter().enumerate() {
            *named.entry(p.name.clone()).or_default() += 1;
            if p.kind == Kind::God {
                continue;
            }
            for r in p.refs.iter().filter_map(|r| parse_osis(r)) {
                by_verse.entry((r.book, r.chapter, r.verse)).or_default().push(i);
            }
        }
        let by_id = list.iter().enumerate().map(|(i, p)| (p.id.clone(), i)).collect();
        let of_god = list.iter().filter(|p| p.kind == Kind::God).flat_map(|p| p.refs.iter().cloned()).collect();
        People { list, columns, by_id, named, by_verse, of_god }
    }

    pub fn find(&self, id: &str) -> Option<usize> {
        self.by_id.get(id).copied()
    }

    /// How many people go by this name.
    pub fn sharing(&self, name: &str) -> usize {
        self.named.get(name).copied().unwrap_or(0)
    }

    /// Brother or sister by one parent only: both have two that are given, and
    /// share one. And Abraham and Sarah, by his own word (Genesis 20:12).
    pub fn half(&self, a: &Person, b: &Person) -> bool {
        let sure = |p: &Person| -> Vec<usize> { p.parents.iter().filter(|t| !t.perhaps && !t.ancestor).map(|t| t.who).collect() };
        let (x, y) = (sure(a), sure(b));
        if x.len() == 2 && y.len() == 2 {
            return x.iter().filter(|p| y.contains(p)).count() == 1;
        }
        let two = [a.id.as_str(), b.id.as_str()];
        two.contains(&"Abraham@Gen.11.26") && two.contains(&"Sarah@Gen.11.29")
    }

    /// Who is named in the same verses as someone, with those verses, the most
    /// often first; then those of another time (Moses, with Jesus in John
    /// 1:17), who can't have met. That's what the text gives: who spoke to whom
    /// it has no list of.
    pub fn together(&self, i: usize) -> (Vec<(usize, Vec<String>)>, Vec<(usize, Vec<String>)>) {
        let mut with: HashMap<usize, Vec<String>> = HashMap::new();
        let god = self.list.iter().position(|p| p.kind == Kind::God).filter(|g| *g != i);
        for r in &self.list[i].refs {
            let Some(v) = parse_osis(r) else { continue };
            for o in self.in_verse(&v.book, v.chapter, v.verse).iter().filter(|o| **o != i) {
                with.entry(*o).or_default().push(r.clone());
            }
            if let Some(g) = god.filter(|_| self.of_god.contains(r)) {
                with.entry(g).or_default().push(r.clone());
            }
        }
        for o in SERPENT.0.iter().filter_map(|x| self.find(x)).filter(|o| *o != i) {
            if let Some(r) = self.serpent(i, o) {
                with.insert(o, r);
            }
        }
        let mut all: Vec<_> = with.into_iter().collect();
        all.sort_by_key(|(o, v)| (std::cmp::Reverse(v.len()), self.list[*o].name.clone(), *o));
        let mine = self.list[i].era;
        all.into_iter().partition(|(o, _)| mine.is_none() || self.list[*o].era.is_none() || self.list[*o].era == mine)
    }

    /// Whether the text joins two only by another name of one's: the serpent
    /// who spoke to Eve, whom Revelation calls Satan.
    pub fn by_another_name(&self, a: usize, b: usize) -> bool {
        self.serpent(a, b).is_some()
    }

    fn serpent(&self, a: usize, b: usize) -> Option<Vec<String>> {
        let two = [self.list[a].id.as_str(), self.list[b].id.as_str()];
        SERPENT.0.iter().all(|x| two.contains(x)).then(|| SERPENT.1.iter().map(|r| r.to_string()).collect())
    }

    /// The verses that name both of two.
    pub fn both(&self, a: usize, b: usize) -> Vec<String> {
        if let Some(r) = self.serpent(a, b) {
            return r;
        }
        let of: std::collections::HashSet<&String> = self.list[b].refs.iter().collect();
        self.list[a].refs.iter().filter(|r| of.contains(r)).cloned().collect()
    }

    /// Who a verse names (but for God, whom most do).
    pub fn in_verse(&self, book: &str, chapter: u16, verse: u16) -> &[usize] {
        self.by_verse.get(&(book.to_string(), chapter, verse)).map(Vec::as_slice).unwrap_or_default()
    }

    /// Those whose name, or another name of theirs, has these words: names
    /// that start with it first, then the most mentioned.
    pub fn search(&self, words: &str) -> Vec<usize> {
        let q = crate::refs::plain(&words.trim().to_lowercase());
        if q.is_empty() {
            return vec![];
        }
        let rank = |p: &Person| {
            let n = crate::refs::plain(&p.name.to_lowercase());
            let also = |f: &dyn Fn(&str) -> bool| p.also.iter().any(|a| f(&crate::refs::plain(&a.to_lowercase())));
            if n == q {
                Some(0)
            } else if also(&|a| a == q) {
                Some(1)
            } else if n.starts_with(&q) {
                Some(2)
            } else if n.contains(&q) || also(&|a| a.contains(&q)) {
                Some(3)
            } else {
                None
            }
        };
        let mut hits: Vec<(u8, usize)> = self.list.iter().enumerate().filter_map(|(i, p)| rank(p).map(|r| (r, i))).collect();
        hits.sort_by_key(|(r, i)| (*r, std::cmp::Reverse(self.list[*i].refs.len()), *i));
        hits.into_iter().map(|(_, i)| i).collect()
    }
}

/// Genesis says "the serpent"; that he is "called the Devil, and Satan" is
/// Revelation's word.
const SERPENT: ([&str; 2], [&str; 7]) = (["Satan@Deu.13.13", "Eve@Gen.3.20"], ["Gen.3.1", "Gen.3.2", "Gen.3.4", "Gen.3.13", "2Cor.11.3", "Rev.12.9", "Rev.20.2"]);

/// What Easton's Bible Dictionary (1897, public domain) says about each, in
/// its own words, matched by the verses it cites: see tools/mkeaston.py.
static EASTON: Lazy<HashMap<String, Vec<String>>> = Lazy::new(|| {
    let mut text = String::new();
    let mut d = flate2::read::GzDecoder::new(&include_bytes!("../data/easton.tsv.gz")[..]);
    std::io::Read::read_to_string(&mut d, &mut text).expect("easton.tsv.gz");
    text.lines().filter_map(|l| l.split_once('\t')).map(|(id, rest)| (id.to_string(), rest.split('\t').map(String::from).collect())).collect()
});

/// A person's or a people's name as the app speaks: "Efraín".
pub fn said(name: &str) -> &str {
    if !crate::refs::in_spanish() {
        return name;
    }
    crate::names_es::of(crate::names_es::PEOPLE, name).unwrap_or(name)
}

impl Person {
    /// The dictionary's paragraphs about them.
    pub fn easton(&self) -> Option<&'static [String]> {
        EASTON.get(&self.id).map(Vec::as_slice)
    }

    /// In the text, but never by name: "Father of Lazarus".
    pub fn unnamed(&self) -> bool {
        // (Mary_Magdalene is a name; wife_of_Potiphar isn't)
        self.id.split('@').next().is_some_and(|n| n.contains('_') && n.split('_').any(|w| w.starts_with(char::is_lowercase)))
    }

    /// The first verse that names them.
    pub fn first(&self) -> Option<Ref> {
        self.refs.first().and_then(|r| parse_osis(r))
    }

    /// How many verses name them in each book: ("Ruth", 12).
    pub fn books(&self) -> Vec<(String, usize)> {
        let mut out: Vec<(String, usize)> = vec![];
        for r in self.refs.iter().filter_map(|r| parse_osis(r)) {
            let b = r.book_name();
            match out.last_mut() {
                Some((n, c)) if *n == b => *c += 1,
                _ => out.push((b, 1)),
            }
        }
        out
    }
}

pub fn people() -> &'static People {
    static P: Lazy<People> = Lazy::new(|| {
        let mut s = String::new();
        let _ = flate2::read::GzDecoder::new(&include_bytes!("../data/people.tsv.gz")[..]).read_to_string(&mut s);
        People::parse(&s)
    });
    &P
}

#[cfg(test)]
mod tests {
    use super::*;

    fn who(id: &str) -> &'static Person {
        &people().list[people().find(id).unwrap_or_else(|| panic!("no {id}"))]
    }

    fn names(t: &[Tie]) -> Vec<&'static str> {
        t.iter().map(|t| people().list[t.who].name.as_str()).collect()
    }

    #[test]
    fn ruth_and_her_family() {
        let r = who("Ruth@Rut.1.4");
        assert_eq!((r.woman, r.tribe.as_str(), r.era.map(|e| ERAS[e])), (true, "Moab", Some("Before the monarchy")));
        assert_eq!(names(&r.mates), ["Mahlon", "Boaz"]);
        assert_eq!(names(&r.children), ["Obed"]);
        assert_eq!(r.books(), [("Ruth".to_string(), 12), ("Matthew".to_string(), 1)]);
        assert_eq!(r.first().unwrap().to_string(), "Ruth 1:4");
    }

    /// The owner: "very careful with same names". Everyone who shares a name
    /// is told apart by where they're named first, or by who their family is,
    /// and no one is their own parent, husband or child.
    #[test]
    fn people_who_share_a_name_are_never_mixed_up() {
        let p = people();
        assert_eq!(p.sharing("Zechariah"), 29);
        let mut seen = HashMap::new();
        for (i, a) in p.list.iter().enumerate() {
            assert!(a.first().is_some(), "{} has a first verse", a.id);
            if let Some(b) = seen.insert(a.id.as_str(), i) {
                panic!("{} and {}", a.id, p.list[b].id);
            }
            for t in a.parents.iter().chain(&a.mates).chain(&a.siblings).chain(&a.children) {
                assert_ne!(t.who, i, "{} is not their own family", a.id);
            }
            assert!(!a.parents.iter().any(|t| a.children.iter().any(|c| c.who == t.who)), "{}: a parent isn't a child", a.id);
        }
        // no one is husband and brother, but Abraham (Genesis 20:12), and no
        // marriage is of two of a kind: TIPNR had Eve as Adam's sister
        for a in &p.list {
            for m in &a.mates {
                let b = &p.list[m.who];
                assert!(a.unsaid || b.unsaid || a.woman != b.woman, "{} and {}", a.id, b.id);
                assert!(!a.siblings.iter().any(|s| s.who == m.who) || ["Abraham", "Sarah"].contains(&a.name.as_str()), "{} and {}", a.id, b.id);
            }
        }
        assert!(p.find("Tekoa@2Sa.14.2").is_none(), "a town");
        // John the Baptist's father isn't the prophet, nor the king
        let baptist = who("Zechariah@Luk.1.5");
        assert_eq!(names(&baptist.children), ["John"]);
        assert!(baptist.refs.iter().all(|r| r.starts_with("Luke.")));
    }

    /// A pastor found David's line standing in the united monarchy, Jesse as
    /// someone's wife, and Ruth nowhere near Boaz.
    #[test]
    fn everyone_stands_in_their_own_time() {
        let p = people();
        let column = |q: &Person| (0..ERAS.len()).rfind(|e| q.x >= p.columns[*e]).unwrap();
        for a in &p.list {
            if let Some(e) = a.era {
                for t in a.parents.iter().filter(|t| !t.perhaps && !t.ancestor) {
                    let b = &p.list[t.who];
                    // (a mother's date is TIPNR's own; the line goes by the first parent)
                    if a.up == Some(t.who) {
                        assert!(b.era.is_none_or(|x| x <= e), "{} lives after {}, their child", b.id, a.id);
                    }
                }
            }
        }
        for a in p.list.iter().filter(|a| a.spine) {
            if let Some(e) = a.era {
                assert_eq!(column(a), e, "{} stands under {}", a.id, ERAS[column(a)]);
            }
        }
        let (ruth, boaz) = (who("Ruth@Rut.1.4"), who("Boaz@Rut.2.1"));
        assert!(ruth.x == boaz.x && (ruth.y - boaz.y).abs() < 3.0, "beside each other");
        assert_eq!(ERAS[who("Nahshon@Exo.6.23").era.unwrap()], "Egypt and the wilderness");
        // 1 Chronicles 11 and 12: David's own men
        assert!(p.list.iter().filter(|a| a.id.contains("@1Ch.12.")).all(|a| a.era.is_none_or(|e| ERAS[e] == "United monarchy")));
        // 2 Samuel 17:25 names a daughter of Nahash, no more
        let nahash = who("Nahash@2Sa.17.25");
        assert!(nahash.mates.is_empty());
        assert_eq!(names(&nahash.children), ["Abigail"]);
        assert_eq!(names(&who("David@Rut.4.17").parents), ["Jesse"]);
        assert!(who("Salmon@Rut.4.20").mates[0].perhaps);
        assert!(!who("Mary_Magdalene@Mat.27.56").unnamed());
    }

    /// QA, against the text: Lot's daughters were his wives, Goliath a son of
    /// the giant, Luke first named in the note under a letter, and "Noe" no one.
    #[test]
    fn what_the_text_doesn_t_say_isn_t_said() {
        let lot = who("Lot@Gen.11.27");
        assert!(lot.mates.iter().all(|m| !people().list[m.who].id.starts_with("daughter")) && !lot.mates.is_empty());
        let goliath = who("Goliath@1Sa.17.4");
        assert!(goliath.parents.is_empty());
        assert_eq!(names(&goliath.siblings), ["Lahmi"], "1 Chronicles 20:5");
        assert_eq!(who("Luke@2Co.13.13").first().unwrap().to_string(), "Colossians 4:14");
        assert_eq!(ERAS[who("Er@Gen.38.3").era.unwrap()], "The Patriarchs");
        for (typed, is) in [("Noe", "Noah"), ("Esaias", "Isaiah"), ("Elisabeth", "Elizabeth"), ("Zacharias", "Zechariah"), ("Jonas", "Jonah"), ("Booz", "Boaz"), ("Eliseus", "Elisha"), ("Timotheus", "Timothy")] {
            let found = people().search(typed);
            assert!(found.first().is_some_and(|i| people().list[*i].name == is), "{typed}: {:?}", found.iter().take(3).map(|i| &people().list[*i].name).collect::<Vec<_>>());
        }
        assert!(who("Nahash@2Sa.17.25").easton().is_none());
        for (id, e) in EASTON.iter() {
            assert!(!e.join(" ").contains("(2.)"), "{id}: two people in one");
        }
    }

    /// A teacher: Sarah was his half-sister, and the page said "sister".
    #[test]
    fn half_brothers_and_sisters_are_called_that() {
        let half = |a: &str, b: &str| people().half(who(a), who(b));
        assert!(half("Sarah@Gen.11.29", "Abraham@Gen.11.26") && half("Joseph@Gen.30.24", "Reuben@Gen.29.32") && half("Isaac@Gen.17.19", "Ishmael@Gen.16.11"));
        assert!(half("Tamar@2Sa.13.1", "Amnon@2Sa.3.2") && !half("Tamar@2Sa.13.1", "Absalom@2Sa.3.3"));
        assert!(!half("Joseph@Gen.30.24", "Benjamin@Gen.35.18") && !half("Moses@Exo.2.10", "Aaron@Exo.4.14"));
    }

    /// Never the wrong Mary: each entry cites a verse of the one it's given to.
    #[test]
    fn a_dictionary_entry_is_about_the_right_one() {
        let says = |id: &str| who(id).easton().map(|p| p[0].clone()).unwrap_or_default();
        assert!(says("Mary@Mat.1.16").contains("the mother of Jesus"));
        assert!(says("Mary_Magdalene@Mat.27.56").contains("Magdala"));
        assert!(says("Mary@Luk.10.39").contains("sister of Lazarus"));
        assert!(says("Nicodemus@Jhn.3.1").contains("member of the Sanhedrin"));
        assert!(says("Jehu@1Ki.19.16").contains("King of Israel"));
        assert!(EASTON.len() > 1400 && EASTON.keys().all(|id| people().find(id).is_some()));
        assert!(who("Jesus@Isa.7.14").easton().is_none() && who("Satan@Deu.13.13").easton().is_none(), "no one man's reading of these");
    }

    #[test]
    fn satan_is_not_the_sons_of_belial() {
        let s = who("Satan@Deu.13.13");
        assert_eq!(s.kind, Kind::Demon);
        assert!(s.refs.contains(&"Job.1.6".into()) && !s.refs.iter().any(|r| r.starts_with("Judg.") || r.starts_with("1Sam.")));
    }

    #[test]
    fn the_line_runs_from_adam_to_jesus_under_god() {
        let p = people();
        let mut at = p.find("Jesus@Isa.7.14").unwrap();
        let mut line = vec![];
        while let Some(up) = p.list[at].up {
            assert!(line.len() < 200, "a loop");
            line.push(p.list[at].name.as_str());
            at = up;
        }
        assert_eq!(p.list[at].kind, Kind::God);
        assert_eq!(line.last(), Some(&"Adam"));
        assert!(line.contains(&"David") && line.contains(&"Jacob"));
        // every line ends: none goes round
        for i in 0..p.list.len() {
            let (mut at, mut n) = (i, 0);
            while let Some(up) = p.list[at].up {
                (at, n) = (up, n + 1);
                assert!(n < 200, "{} goes round", p.list[i].id);
            }
        }
    }

    #[test]
    fn what_isnt_certain_says_so() {
        // a pastor's list: what TIPNR reads into the text is said as a reading
        let jesse = who("Jesse@Rut.4.17");
        assert!(jesse.mates.iter().all(|t| t.perhaps), "2 Samuel 17:25 doesn't call Nahash his wife");
        assert!(who("Nahash@2Sa.17.25").unsaid);
        let sure = |id: &str| who(id).parents.iter().filter(|t| !t.perhaps).map(|t| people().list[t.who].name.as_str()).collect::<Vec<_>>();
        assert_eq!(sure("David@Rut.4.17"), ["Jesse"]);
        assert_eq!(names(&who("Boaz@Rut.2.1").parents), ["Salmon", "Rahab"]);
        assert!(who("James@Mat.13.55").parents.iter().all(|t| t.perhaps), "churches differ on Jesus' brethren");
        assert!(who("Jesus@Isa.7.14").parents.iter().any(|t| !t.perhaps && people().list[t.who].name == "Mary"));
        let mary = who("Mary@Mat.1.16");
        assert_eq!(mary.tribe, "", "her tribe isn't given");
        assert!(mary.parents.iter().all(|t| t.perhaps), "Heli as her father is a reading of Luke, not the text");
    }

    #[test]
    fn a_verse_knows_who_it_names_and_a_search_finds_them() {
        let p = people();
        let ruth_1_4: Vec<&str> = p.in_verse("Ruth", 1, 4).iter().map(|i| p.list[*i].name.as_str()).collect();
        assert!(ruth_1_4.contains(&"Ruth") && ruth_1_4.contains(&"Orpah"), "{ruth_1_4:?}");
        assert_eq!(p.list[p.search("ruth")[0]].id, "Ruth@Rut.1.4");
        assert_eq!(p.list[p.search("abram")[0]].name, "Abraham", "by another name");
        assert!(p.search("").is_empty());
    }

    /// No sentence an AI wrote: the file has names, numbers and verses.
    #[test]
    fn the_data_has_no_descriptions() {
        assert!(people().list.iter().all(|p| p.role.split(' ').count() < 9 && !p.role.contains('.')), "roles are a few words");
        assert!(people().list.len() > 3100);
    }

    /// The owner: families without a line to Adam, and people without a
    /// family, stood before Adam, beside God. With no time given they stand
    /// where the text first names them.
    #[test]
    fn no_one_stands_before_adam_but_god_and_the_spirits() {
        let p = people();
        for a in &p.list {
            assert_eq!(a.x < 0.0, [Kind::God, Kind::Angel, Kind::Demon].contains(&a.kind), "{} at {}", a.id, a.x);
        }
        // nor in Eden, but Adam and Eve
        let eden: Vec<&str> = p.list.iter().filter(|a| (0.0..1.0).contains(&a.x)).map(|a| a.name.as_str()).collect();
        assert_eq!(eden, ["Adam", "Eve"]);
    }

    #[test]
    fn who_has_no_date_stands_where_the_text_first_names_them() {
        let p = people();
        // the time a column is under
        let under = |a: &Person| ERAS[(0..9).rev().find(|e| p.columns[*e] <= a.x).unwrap()];
        // each alone, and without a date
        let alone: Vec<&Person> = p.list.iter().filter(|a| a.layer == 2 && a.era.is_none()).collect();
        assert!(alone.len() > 50);
        for a in &alone {
            let r = a.first().unwrap();
            match r.book.as_str() {
                "Exod" | "Lev" | "Num" | "Deut" => assert_eq!(under(a), "Egypt and the wilderness", "{}", a.id),
                "Matt" | "Mark" | "Luke" | "John" | "Acts" | "Rom" => assert_eq!(under(a), "New Testament", "{}", a.id),
                "Ezra" | "Neh" | "Esth" => assert_eq!(under(a), "Exile and return", "{}", a.id),
                _ => {}
            }
        }
        // and in the order they appear, left to right, within a time
        let books = &crate::v11n::kjv().books;
        let at = |a: &Person| a.first().map(|r| (books.iter().position(|b| b.osis == r.book), r.chapter, r.verse)).unwrap();
        for x in alone.iter().filter(|a| under(a) == "Egypt and the wilderness") {
            for y in alone.iter().filter(|a| under(a) == "Egypt and the wilderness" && at(a) > at(x)) {
                assert!(y.x >= x.x, "{} before {}", y.id, x.id);
            }
        }
        // no two in one place, and no one before who they come from
        let mut seen = std::collections::HashSet::new();
        for a in &p.list {
            assert!(seen.insert((a.x.to_bits(), a.y.to_bits())), "{} on someone else", a.id);
            assert!(a.up.is_none_or(|u| p.list[u].x < a.x), "{} not after {:?}", a.id, a.up);
        }
    }

    /// The owner: "right now it only shows talked to Jesus and Legion lol".
    #[test]
    fn god_is_named_in_thousands_of_verses_and_with_whom_he_spoke() {
        let p = people();
        let god = p.find("LORD@Gen.1.1").unwrap();
        let refs = &p.list[god].refs;
        assert!((6000..9000).contains(&refs.len()), "{}", refs.len());
        let has = |r: &str| refs.iter().any(|x| x == r);
        assert!(has("Gen.1.1") && has("Exod.3.4") && has("John.3.16") && has("Rev.22.19"));
        // "gods", in the same Greek word
        assert!(!has("John.10.34"));
        let with = p.together(god).0;
        let most: Vec<&str> = with.iter().take(8).map(|(i, _)| p.list[*i].name.as_str()).collect();
        assert!(most.contains(&"Moses") && most.contains(&"David") && most.contains(&"Jesus"), "{most:?}");
        // and he's on their pages
        let moses = p.find("Moses@Exo.2.10").unwrap();
        assert_eq!(p.together(moses).0[0].0, god);
        assert_eq!(p.both(moses, god).len(), p.together(moses).0[0].1.len());
    }

    #[test]
    fn who_is_named_together_is_told_from_who_lived_at_another_time() {
        let p = people();
        let (with, others) = p.together(p.find("Jesus@Isa.7.14").unwrap());
        let find = |l: &[(usize, Vec<String>)], id: &str| l.iter().find(|(i, _)| p.list[*i].id == id).map(|(_, v)| v.clone());
        let peter = with.iter().find(|(i, _)| p.list[*i].name == "Peter").expect("Peter");
        assert!(peter.1.len() > 10 && peter.1.iter().all(|r| p.list[peter.0].refs.contains(r)));
        assert!(find(&with, "Nicodemus@Jhn.3.1").is_some_and(|v| v.iter().all(|r| r.starts_with("John."))));
        // "For the law was given by Moses, but grace and truth came by Jesus Christ"
        assert!(find(&others, "Moses@Exo.2.10").is_some_and(|v| v.contains(&"John.1.17".to_string())));
        assert!(find(&with, "Moses@Exo.2.10").is_none());
        assert!(with.windows(2).all(|w| w[0].1.len() >= w[1].1.len()), "most often first");
    }
}
