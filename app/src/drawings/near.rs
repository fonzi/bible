//! Word Neighbours: the words found in the same verses as a word more often
//! than chance would have them there.

use super::marks::{Ink, Lay, Mark, Room, Side};
use super::{Ask, Go, Item, Made, Opens, Picture, Scene, Sorry};
use crate::crossrefs_data::chapters;
use crate::i18n::{t, with};
use crate::versemap_data::{cached_words, make_words, words_key, WordIndex};
use bible_core::Ref;
use std::collections::HashSet;

/// The most round the middle.
const ROUND: usize = 10;
const COLOUR: usize = 2;
/// Together in fewer verses than this is an accident.
const LEAST: usize = 4;
/// How sure: a tie this strong comes by chance less than once in a hundred.
const SURE: f64 = 6.63;

/// Words with no matter of their own, which are everywhere in English.
const SMALL: &str = "the and of to in that he shall unto for i his a they be is him not them it with all thou thy was which my me said but ye their have will thee from as are when this out were upon by you up there hath then had into her she your on am our we what or one these do so if at an no did us who go come came every before let also thereof because even down against now any may more how yet men man make made after where whose nor than o like neither through over hast thine own other saying say nay yea day forth saith been themselves thus off mine himself herself itself yourselves ourselves thyself myself therein therefore wherefore should would could shalt wilt hadst wast wert art can cannot must might doth dost about among between both each such same some until till while whom whither thither hither here there very much many most away within without under again another else only whatsoever whosoever ones shouldest wouldest didst came went put set take took taken";

/// A tie's strength, by log-likelihood: `a` of a word's `n` verses have the
/// other too, which is in `b` of all `all`. None where chance would have more.
pub fn strength(a: usize, n: usize, b: usize, all: usize) -> Option<f64> {
    let (a, n) = (a as f64, n as f64);
    let e = n * b as f64 / all as f64;
    if a <= e {
        return None;
    }
    let rest = n - a;
    Some(2.0 * (a * (a / e).ln() + if rest > 0.0 { rest * (rest / (n - e)).ln() } else { 0.0 }))
}

/// A word with its plural, as the Bible has them: "shepherd", "shepherds".
pub fn family(ix: &WordIndex, word: &str) -> Vec<String> {
    let mut forms = vec![word.to_string(), format!("{word}s"), format!("{word}es")];
    if let Some(y) = word.strip_suffix('y') {
        forms.push(format!("{y}ies"));
    }
    forms.retain(|w| ix.contains_key(w));
    forms
}

/// (the word, how strong the tie is, the verses they share), strongest first.
pub type Near = (String, f64, Vec<(u16, u16)>);

/// The words round a word, leaving out those that are common everywhere: in
/// more than one verse in 25.
pub fn neighbours(ix: &WordIndex, mine: &HashSet<(u16, u16)>, own: &[String], all: usize) -> Vec<Near> {
    let small: HashSet<&str> = SMALL.split(' ').collect();
    let mut out: Vec<Near> = ix
        .iter()
        .filter(|(w, v)| v.len() >= LEAST && v.len() * 25 <= all && w.chars().count() > 2 && !small.contains(w.as_str()) && !own.contains(w))
        .filter_map(|(w, v)| {
            let both: Vec<(u16, u16)> = v.iter().filter(|x| mine.contains(x)).copied().collect();
            let s = strength(both.len(), mine.len(), v.len(), all).filter(|s| both.len() >= LEAST && *s >= SURE)?;
            Some((w.clone(), s, both))
        })
        .collect();
    out.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    out
}

pub struct Round {
    middle: String,
    /// each word, how strong its tie is, and how many verses they share
    words: Vec<(String, f64, usize)>,
}

impl Lay for Round {
    fn lay(&self, r: &Room) -> Vec<Mark> {
        let (cx, cy) = (r.w / 2.0, r.h / 2.0);
        let n = self.words.len();
        let most = self.words.first().map_or(1.0, |w| w.1);
        let middle = (r.wide)(&self.middle, 17.0, true, false);
        let big = (middle / 2.0 + 12.0).clamp(46.0, 70.0);
        let mut pills: Vec<(f64, f64, f64, f64, f64)> = vec![];
        for (i, (w, s, k)) in self.words.iter().enumerate() {
            let size = (13.0 + *k as f64 * 0.7).min(26.0);
            let (pw, ph) = ((r.wide)(w, size, true, false) + 28.0, size * 1.9);
            // round the middle by turns, so that the strong ones, which are
            // near it, don't crowd one side
            let turn = [0usize, 5, 2, 7, 4, 9, 1, 6, 3, 8].into_iter().filter(|t| *t < n).nth(i).unwrap_or(i);
            let a = -std::f64::consts::FRAC_PI_2 + turn as f64 * std::f64::consts::TAU / n as f64;
            let least = big + ph / 2.0 + 14.0;
            // out from where its strength puts it, to the first free spot
            let free = |x: f64, y: f64| pills.iter().all(|p| (x - p.0).abs() > (pw + p.2) / 2.0 + 8.0 || (y - p.1).abs() > (ph + p.3) / 2.0 + 8.0);
            let fit = |far: f64, a: f64| {
                let x = (cx + far * a.cos() * (1.0 + 0.5 * a.cos().abs())).clamp(pw / 2.0 + 8.0, r.w - pw / 2.0 - 8.0);
                let y = (cy + far * a.sin()).clamp(ph / 2.0 + 8.0, r.h - ph / 2.0 - 8.0);
                let clear = (x - cx).abs() > pw / 2.0 + big + 6.0 || (y - cy).abs() > ph / 2.0 + big + 6.0;
                (clear && free(x, y)).then_some((x, y))
            };
            let far = least + (r.h / 2.0 - least - 20.0).max(60.0) * (1.0 - (s / most).sqrt());
            let spot = (0..40).flat_map(|k| [0.0, 0.12, -0.12, 0.24, -0.24, 0.36, -0.36].map(|d| (far + k as f64 * 8.0, a + d))).find_map(|(f, a)| fit(f, a));
            let (x, y) = spot.unwrap_or((cx + far * a.cos(), cy + far * a.sin()));
            pills.push((x, y, pw, ph, size));
        }
        let mut out = vec![];
        for (i, p) in pills.iter().enumerate() {
            out.push(Mark::line(vec![(cx, cy), (p.0, p.1)], (1.0 + self.words[i].2 as f64 * 0.35).min(14.0), Ink::Theme(COLOUR)).alpha(0.6).of(i));
        }
        for (i, p) in pills.iter().enumerate() {
            out.push(Mark::pill(p.0 - p.2 / 2.0, p.1 - p.3 / 2.0, p.2, p.3, Ink::Theme(COLOUR)).edge(2.0).of(i));
            out.push(r.words((p.0, p.1), &self.words[i].0, p.4, true, Side::Middle, Ink::Text).of(i));
        }
        out.push(Mark::disc((cx, cy), big, Ink::Theme(COLOUR)));
        out.push(r.words((cx, cy), &self.middle, 17.0 * ((big * 2.0 - 14.0) / middle).min(1.0), true, Side::Middle, Ink::On(COLOUR)));
        out
    }
}

/// "Flock", as a button has it.
fn titled(w: &str) -> String {
    let mut c = w.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

pub fn make(a: &Ask) -> Made {
    let Some(m) = a.bible.clone() else { return Err(Sorry::no_bible(&t("Download a Bible from Downloads first."))) };
    let chs = chapters(&m);
    let ix = cached_words(&words_key(&m.name, chs.len())).unwrap_or_else(|| make_words(&m, &chs));
    let bible = m.description().split(" with ").next().unwrap_or_default().trim().to_string();
    let wanted = a.subject.trim().to_lowercase();
    // to begin with, a shepherd, as this Bible's language has it
    let first = || ["shepherd", "pastor", "hirte", "berger"].into_iter().find(|w| ix.contains_key(*w)).map(String::from);
    let word = match wanted.as_str() {
        "" => first(),
        w => Some(w.to_string()),
    };
    let Some(word) = word else { return Err(Sorry { title: t("Which word?"), says: t("Type one in the search box at the top, in this Bible’s language."), get: None }) };
    let own = family(&ix, &word);
    if own.is_empty() {
        return Err(Sorry { title: with("“{word}” isn’t in the {bible}", &[("word", &word), ("bible", &bible)]), says: t("Try another word in the search box at the top."), get: None });
    }
    let mine: HashSet<(u16, u16)> = own.iter().flat_map(|w| ix[w].iter().copied()).collect();
    let all: usize = chs.iter().map(|c| c.2 as usize).sum();
    let found = neighbours(&ix, &mine, &own, all);
    let at = |p: &(u16, u16)| Ref::new(&chs[p.0 as usize].0, chs[p.0 as usize].1, p.1);
    let round = Round { middle: word.clone(), words: found.iter().take(ROUND).map(|(w, s, v)| (w.clone(), *s, v.len())).collect() };
    let in_verses = with("“{word}” is in {n} verses of the {bible}.", &[("word", &titled(&word)), ("n", &mine.len().to_string()), ("bible", &bible)]);
    let forms = if own.len() > 1 { format!(" {}", with("Counted with “{others}”.", &[("others", &own[1..].join("”, “"))])) } else { String::new() };
    let items = found
        .iter()
        .map(|(w, _, v)| Item {
            name: w.clone(),
            detail: crate::characters::count(v.len()),
            title: with("{one} and {other}", &[("one", &word), ("other", w)]),
            says: with("In the same verse {n} times. Nearer the middle is a stronger tie.", &[("n", &v.len().to_string())]),
            opens: v.iter().map(|p| Opens::Verse(at(p))).collect(),
            go: Some((with("Put {name} in the Middle", &[("name", &titled(w))]), Go::Middle(w.clone()))),
        })
        .collect::<Vec<_>>();
    Ok(Scene {
        subject: word.clone(),
        title: word,
        says: format!("{in_verses}{forms}"),
        list: if items.is_empty() { t("No word is with it more often than chance would have it.") } else { t("The words with it most, the strongest tie first") },
        items,
        bar: format!("{in_verses} {}", t("Words common everywhere are left out.")),
        credit: String::new(),
        picture: Picture::Marks(Box::new(round)),
    })
}

fn index(a: &Ask) -> Option<std::sync::Arc<WordIndex>> {
    let m = a.bible.as_ref()?;
    cached_words(&words_key(&m.name, chapters(m).len()))
}

pub fn suggest(a: &Ask, typed: &str) -> Vec<crate::suggest::Item> {
    index(a).map_or(vec![], |ix| crate::suggest::words(&ix, typed, crate::suggest::MAX))
}

/// The word typed, if this Bible has it (or isn't read yet).
pub fn meant(a: &Ask, typed: &str) -> Option<String> {
    let w = typed.trim().to_lowercase();
    (!w.is_empty() && w.chars().all(char::is_alphabetic) && index(a).is_none_or(|ix| !family(&ix, &w).is_empty())).then_some(w)
}

#[cfg(test)]
mod tests {
    use super::super::marks::{letters, untidy};
    use super::*;

    /// As worked out apart from the app, in Python: shepherd is in 74 verses,
    /// flock in 19 of them.
    #[test]
    fn a_tie_is_stronger_than_chance_or_isn_t_one() {
        assert_eq!(strength(1, 100, 5000, 10_000), None, "fewer than chance");
        assert!(strength(20, 20, 20, 10_000).unwrap() > strength(10, 20, 20, 10_000).unwrap());
        let lib = bible_sword::Library::scan();
        let Some(m) = lib.get("engKJV2006eb") else { return };
        let chs = chapters(&m);
        let ix = make_words(&m, &chs);
        let own = family(&ix, "shepherd");
        assert_eq!(own, ["shepherd", "shepherds"]);
        let mine: HashSet<(u16, u16)> = own.iter().flat_map(|w| ix[w].iter().copied()).collect();
        assert_eq!(mine.len(), 74);
        let near = neighbours(&ix, &mine, &own, 31_102);
        assert_eq!((near[0].0.as_str(), near[0].2.len(), near[1].0.as_str(), near[1].2.len()), ("flock", 19, "sheep", 18));
        assert!((near[0].1 - 134.5).abs() < 1.5, "{}", near[0].1);
        assert!(!near.iter().any(|n| ["lord", "saith", "been", "shepherds"].contains(&n.0.as_str())), "{:?}", near.iter().map(|n| &n.0).collect::<Vec<_>>());
    }

    #[test]
    fn no_word_lies_on_another() {
        for (words, counts) in [
            (vec!["flock", "sheep", "scattered", "feed", "principal", "flocks", "lion", "peace", "voice", "hosts"], vec![19, 18, 10, 9, 4, 5, 4, 5, 5, 4]),
            (vec!["endureth", "lovingkindness", "seat", "truth", "tender", "thanks", "gracious", "testimony", "cherubims", "obtained"], vec![43, 51, 22, 25, 13, 11, 7, 9, 8, 6]),
            (vec!["one"], vec![4]),
            (vec![], vec![]),
        ] {
            let round = Round { middle: "righteousness".into(), words: words.iter().zip(&counts).enumerate().map(|(i, (w, c))| (w.to_string(), 130.0 / (i + 1) as f64, *c)).collect() };
            for (w, h) in [(660.0, 700.0), (1040.0, 700.0), (560.0, 560.0)] {
                let marks = round.lay(&Room { w, h, wide: &letters });
                assert!(untidy(&marks, w, h).is_empty(), "{w}×{h}: {:#?}", untidy(&marks, w, h));
            }
        }
    }
}
