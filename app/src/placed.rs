//! Where a verse's words name a place, whatever the Bible in hand calls it.

use bible_core::places::Place;

pub fn same(a: &Place, b: &Place) -> bool {
    a.lat == b.lat && a.lon == b.lon && a.name == b.name
}

/// Where a verse names a place, though it may spell it another way
/// ("Zeboim" for Zeboiim) or name it more shortly ("the river of Egypt" for
/// the Brook of Egypt): the word most like it. Past the end when none is.
pub fn place_in(words: &str, name: &str) -> usize {
    let lower = words.to_lowercase();
    // (a letter's small form can take more room: then only as written)
    let text = if lower.len() == words.len() { lower.as_str() } else { words };
    let letter = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let whole = |n: &str| text.match_indices(n).map(|(i, _)| i).find(|i| !letter(text[..*i].chars().next_back()) && !letter(text[i + n.len()..].chars().next()));
    let name = name.to_lowercase();
    if let Some(i) = whole(&name) {
        return i;
    }
    if let Some(i) = ALSO.iter().filter(|(n, _)| *n == name).find_map(|(_, other)| whole(other)) {
        return i;
    }
    let small = |s: &str| s.chars().filter(|c| c.is_alphabetic()).flat_map(char::to_lowercase).collect::<Vec<char>>();
    // its own words, not "of" or "gate"
    let wants: Vec<Vec<char>> = name.split([' ', '-']).filter(|w| w.len() > 3 && !["gate", "valley", "brook", "river", "house", "great", "sea", "city", "land"].contains(w)).map(small).collect();
    let mut best = (usize::MAX, usize::MAX);
    let mut at = 0;
    for w in words.split_inclusive(char::is_whitespace) {
        // names are capitalized: "and" is no one's spelling of Ain
        if w.trim_start_matches(|c: char| !c.is_alphabetic()).starts_with(char::is_uppercase) {
            // "Beer-sheba" for Beersheba, and "Kirjath" of Kirjath-arba
            for word in std::iter::once(small(w)).chain(w.split('-').map(small)) {
                for want in &wants {
                    // "the Canaanites" for Canaan
                    let d = if word.starts_with(want) { 0 } else { apart(want, &word) };
                    if d < best.0 && d * 3 <= want.len() {
                        best = (d, at);
                    }
                }
            }
        }
        at += w.len();
    }
    best.1
}

/// How many letters to change, add or leave out to make one word the other.
fn apart(a: &[char], b: &[char]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut last = std::mem::replace(&mut row[0], i + 1);
        for (j, y) in b.iter().enumerate() {
            let here = (last + usize::from(x != y)).min(row[j] + 1).min(row[j + 1] + 1);
            last = std::mem::replace(&mut row[j + 1], here);
        }
    }
    row[b.len()]
}

/// Places the King James or the World English Bible calls by another name
/// altogether ("the south" for the Negeb), to find them in the verse.
const ALSO: &[(&str, &str)] = &[
    ("lod", "lydda"),
    ("negeb", "south"),
    ("cush", "ethiopia"),
    ("cush", "ethiopian"),
    ("cush", "ethiopians"),
    ("euphrates", "river"),
    ("arabah", "plain"),
    ("arabah", "plains"),
    ("shephelah", "vale"),
    ("shephelah", "valley"),
    ("shephelah", "low plains"),
    ("shephelah", "low country"),
    ("shephelah", "lowland"),
    ("shephelah", "plain"),
    ("nile", "river"),
    ("nile", "rivers"),
    ("media", "medes"),
    ("tyre", "tyrus"),
    ("rome", "roman"),
    ("rome", "romans"),
    ("memphis", "noph"),
    ("memphis", "moph"),
    ("sidon", "zidon"),
    ("sidon", "zidonians"),
    ("greece", "javan"),
    ("greece", "grecia"),
    ("hor mount", "mount hor"),
    ("ai", "hai"),
    ("ai", "aiath"),
    ("assyria", "asshur"),
    ("babylon", "babel"),
    ("babylon", "shinar"),
    ("caphtor", "cretes"),
    ("caphtor", "cretans"),
    ("cyprus", "chittim"),
    ("cyprus", "kittim"),
    ("kanah", "cana"),
    ("thebes", "no"),
    ("gaza", "azzah"),
    ("libya", "lubims"),
    ("libya", "lubim"),
    ("libya", "phut"),
    ("judea", "judah"),
    ("judea", "jews"),
    ("salt valley", "valley of salt"),
    ("sinai", "horeb"),
    ("fountain gate", "gate of the fountain"),
    ("socoh", "shochoh"),
    ("dan", "danites"),
    ("gath", "gittites"),
    ("gath", "gittite"),
    ("chaldea", "chaldeans"),
    ("ammon", "rabbah"),
    ("three taverns", "the three taverns"),
];
