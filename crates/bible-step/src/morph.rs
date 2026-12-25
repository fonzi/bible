//! Plain-English descriptions of grammar codes: Robinson codes for Greek
//! (V-AAI-3S) and the OpenScriptures/STEP codes for Hebrew (HVqp3ms).

fn greek_case(c: char) -> Option<&'static str> {
    Some(match c {
        'N' => "nominative",
        'G' => "genitive",
        'D' => "dative",
        'A' => "accusative",
        'V' => "vocative",
        _ => return None,
    })
}
fn number(c: char) -> Option<&'static str> {
    Some(match c {
        'S' | 's' => "singular",
        'P' | 'p' => "plural",
        'd' => "dual",
        _ => return None,
    })
}
fn gender(c: char) -> Option<&'static str> {
    Some(match c {
        'M' | 'm' => "masculine",
        'F' | 'f' => "feminine",
        'N' => "neuter",
        'c' => "common",
        _ => return None,
    })
}
fn person(c: char) -> Option<&'static str> {
    Some(match c {
        '1' => "1st person",
        '2' => "2nd person",
        '3' => "3rd person",
        _ => return None,
    })
}

fn cng(s: &str) -> Vec<&'static str> {
    let mut out = Vec::new();
    let ch: Vec<char> = s.chars().collect();
    if let Some(&c) = ch.first() {
        if let Some(x) = greek_case(c) {
            out.push(x);
        }
    }
    if let Some(&c) = ch.get(1) {
        if let Some(x) = number(c) {
            out.push(x);
        }
    }
    if let Some(&c) = ch.get(2) {
        if let Some(x) = gender(c) {
            out.push(x);
        }
    }
    out
}

/// Greek parts of speech, by the head of the code.
const GREEK_PARTS: &[(&str, &str)] = &[
    ("N", "noun"), ("A", "adjective"), ("T", "article"), ("V", "verb"),
    ("P", "personal pronoun"), ("R", "relative pronoun"), ("C", "reciprocal pronoun"),
    ("D", "demonstrative pronoun"), ("K", "correlative pronoun"), ("I", "interrogative pronoun"),
    ("X", "indefinite pronoun"), ("Q", "correlative or interrogative pronoun"),
    ("F", "reflexive pronoun"), ("S", "possessive pronoun"), ("ADV", "adverb"),
    ("CONJ", "conjunction"), ("COND", "conditional particle"), ("PRT", "particle"),
    ("PREP", "preposition"), ("INJ", "interjection"), ("ARAM", "Aramaic word"),
    ("HEB", "Hebrew word"),
];

const GREEK_TENSES: &[(char, &str)] = &[
    ('P', "present"), ('I', "imperfect"), ('F', "future"), ('A', "aorist"),
    ('R', "perfect"), ('L', "pluperfect"), ('2', "second aorist"),
];

const GREEK_VOICES: &[(char, &str)] = &[
    ('A', "active"), ('M', "middle"), ('P', "passive"), ('E', "middle or passive"),
    ('D', "middle or passive"), ('O', "passive deponent"), ('N', "middle deponent"),
];

const GREEK_MOODS: &[(char, &str)] = &[
    ('I', "indicative"), ('S', "subjunctive"), ('O', "optative"), ('M', "imperative"),
    ('N', "infinitive"), ('P', "participle"),
];

/// The name for `c` in `table`, or "" when there is none.
fn pick(table: &[(char, &'static str)], c: Option<&char>) -> &'static str {
    c.and_then(|c| table.iter().find(|(k, _)| k == c)).map(|(_, v)| *v).unwrap_or("")
}

/// A verb's tense, voice and mood ("AAI" -> "aorist active indicative").
fn greek_tvm(tvm: &str) -> String {
    let t: Vec<char> = tvm.chars().collect();
    let skip = if t.first() == Some(&'2') { 2 } else { 1 };
    [pick(GREEK_TENSES, t.first()), pick(GREEK_VOICES, t.get(skip)), pick(GREEK_MOODS, t.get(skip + 1))]
        .into_iter()
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// A verb's person and number ("3S"), or a participle's case, number and gender.
fn greek_verb_rest(rest: &str) -> String {
    let r: Vec<char> = rest.chars().collect();
    if !r.first().is_some_and(|c| c.is_ascii_digit()) {
        return cng(rest).join(" ");
    }
    let mut x = Vec::new();
    if let Some(p) = r.first().and_then(|c| person(*c)) {
        x.push(p);
    }
    if let Some(n) = r.get(1).and_then(|c| number(*c)) {
        x.push(n);
    }
    x.join(" ")
}

/// Everything after the head for words that aren't verbs.
fn greek_other(head: &str, rest: &str) -> Vec<String> {
    if !matches!(head, "P" | "S" | "F") {
        return vec![cng(rest).join(" ")];
    }
    match rest.chars().next().and_then(person) {
        Some(p) => vec![p.to_string(), cng(&rest[1..]).join(" ")],
        None => vec![cng(rest).join(" ")],
    }
}

pub fn greek(code: &str) -> String {
    let parts: Vec<&str> = code.split('-').collect();
    let head = parts.first().copied().unwrap_or("");
    let Some((_, name)) = GREEK_PARTS.iter().find(|(h, _)| *h == head) else {
        return code.to_string();
    };
    let mut out = vec![name.to_string()];
    if head == "V" {
        if let Some(tvm) = parts.get(1) {
            out.push(greek_tvm(tvm));
        }
        if let Some(rest) = parts.get(2) {
            out.push(greek_verb_rest(rest));
        }
    } else if let Some(rest) = parts.get(1) {
        out.extend(greek_other(head, rest));
    }
    out.retain(|s| !s.is_empty());
    out.join(", ")
}

const HEBREW_STEMS: &[(char, &str)] = &[
    ('q', "Qal"), ('N', "Niphal"), ('p', "Piel"), ('P', "Pual"), ('h', "Hiphil"),
    ('H', "Hophal"), ('t', "Hithpael"), ('o', "Polel"), ('O', "Polal"), ('r', "Hithpolel"),
    ('Q', "Qal passive"),
];

const HEBREW_FORMS: &[(char, &str)] = &[
    ('p', "perfect"), ('q', "sequential perfect"), ('i', "imperfect"),
    ('w', "sequential imperfect"), ('h', "cohortative"), ('j', "jussive"), ('v', "imperative"),
    ('r', "participle (active)"), ('s', "participle (passive)"), ('a', "infinitive absolute"),
    ('c', "infinitive construct"),
];

const HEBREW_PARTICLES: &[(char, &str)] = &[
    ('d', "definite article"), ('o', "direct object marker"), ('n', "negative particle"),
    ('i', "interrogative particle"), ('r', "relative particle"),
];

/// The words joined by ", ", leaving out empty ones.
fn listed(words: Vec<String>) -> String {
    words.into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(", ")
}

/// A Hebrew verb: stem and form, then person, gender and number.
fn hebrew_verb(rest: &[char]) -> String {
    let sf: Vec<&str> = [pick(HEBREW_STEMS, rest.first()), pick(HEBREW_FORMS, rest.get(1))]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect();
    let png: Vec<&str> = rest
        .iter()
        .skip(2)
        .filter_map(|ch| person(*ch).or_else(|| gender(*ch)).or_else(|| number(*ch)))
        .collect();
    listed(vec!["verb".into(), sf.join(" "), png.join(" ")])
}

/// A Hebrew noun or adjective: its kind, gender and number, and its state.
fn hebrew_nominal(head: char, rest: &[char]) -> String {
    let kind = match (head, rest.first()) {
        ('N', Some('p')) => "proper noun",
        ('N', Some('g')) => "gentilic noun",
        ('N', _) => "noun",
        ('A', Some('o')) => "ordinal number",
        ('A', Some('c')) => "cardinal number",
        _ => "adjective",
    };
    // type, gender, number, state: "cmpc" is common noun, masculine plural, construct
    let gn: Vec<&str> = rest.iter().skip(1).take(2).filter_map(|ch| gender(*ch).or_else(|| number(*ch))).collect();
    let state = pick(&[('c', "construct"), ('a', "absolute"), ('d', "determined")], rest.get(3));
    listed(vec![kind.into(), gn.join(" "), state.into()])
}

/// The plain part-of-speech letters.
const HEBREW_SIMPLE: &[(char, &str)] = &[
    ('R', "preposition"), ('C', "conjunction"), ('D', "adverb"), ('P', "pronoun"), ('S', "suffix"),
];

fn hebrew_one(seg: &str) -> String {
    let c: Vec<char> = seg.chars().collect();
    let Some(&head) = c.first() else {
        return String::new();
    };
    let rest = &c[1..];
    match head {
        'V' => hebrew_verb(rest),
        'N' | 'A' => hebrew_nominal(head, rest),
        'T' => match pick(HEBREW_PARTICLES, rest.first()) {
            "" => "particle".into(),
            p => p.into(),
        },
        _ => match pick(HEBREW_SIMPLE, Some(&head)) {
            "" => seg.to_string(),
            p => p.into(),
        },
    }
}

pub fn hebrew(code: &str) -> String {
    // "HR/Ncfsa": language letter, then morphemes separated by '/'
    let lang = if code.starts_with('A') {
        "Aramaic"
    } else {
        "Hebrew"
    };
    let body = code.get(1..).unwrap_or("");
    let parts: Vec<String> = body
        .split('/')
        .map(hebrew_one)
        .filter(|s| !s.is_empty())
        .collect();
    if lang == "Aramaic" {
        format!("{} (Aramaic)", parts.join(" + "))
    } else {
        parts.join(" + ")
    }
}

/// Describe any grammar code.
pub fn describe(code: &str) -> String {
    // Hebrew ("HVqp3ms") and Aramaic ("AVqp3ms") codes share one scheme
    let second_upper = code.chars().nth(1).is_some_and(|c| c.is_ascii_uppercase());
    let semitic =
        (code.starts_with('H') && code.len() > 1)
            // "AVqp3ms", not Greek's "ADV"
            || (code.starts_with('A') && code.chars().nth(2).is_some_and(|c| c.is_ascii_lowercase()));
    if semitic && second_upper && !code.contains('-') {
        hebrew(code)
    } else {
        greek(code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greek_codes() {
        assert_eq!(
            greek("V-AAI-3S"),
            "verb, aorist active indicative, 3rd person singular"
        );
        assert_eq!(greek("N-NSM-T"), "noun, nominative singular masculine");
        assert_eq!(
            greek("V-PAP-NSM"),
            "verb, present active participle, nominative singular masculine"
        );
        assert_eq!(greek("ADV"), "adverb");
        assert_eq!(
            greek("P-1NS"),
            "personal pronoun, 1st person, nominative singular"
        );
    }

    #[test]
    fn hebrew_codes() {
        assert_eq!(
            describe("HVqp3ms"),
            "verb, Qal perfect, 3rd person masculine singular"
        );
        assert_eq!(
            describe("HR/Ncfsa"),
            "preposition + noun, feminine singular, absolute"
        );
        assert_eq!(describe("HTo"), "direct object marker");
    }

    #[test]
    fn pick_finds_or_gives_empty() {
        assert_eq!(pick(GREEK_MOODS, Some(&'S')), "subjunctive");
        assert_eq!(pick(GREEK_MOODS, Some(&'Z')), "");
        assert_eq!(pick(GREEK_MOODS, None), "");
    }

    #[test]
    fn second_aorist_shifts_voice_and_mood() {
        assert_eq!(greek_tvm("2AAI"), "second aorist active indicative");
        assert_eq!(greek_tvm("AAI"), "aorist active indicative");
    }

    #[test]
    fn a_partial_tense_code_keeps_what_it_has() {
        assert_eq!(greek_tvm("P"), "present");
        assert_eq!(greek_tvm(""), "");
        assert_eq!(greek_tvm("PZ"), "present");
    }

    #[test]
    fn deponents_and_middle_passive_are_named() {
        assert_eq!(greek_tvm("PEI"), "present middle or passive indicative");
        assert_eq!(greek_tvm("PDI"), "present middle or passive indicative");
        assert_eq!(greek_tvm("PNI"), "present middle deponent indicative");
        assert_eq!(greek_tvm("POI"), "present passive deponent indicative");
    }

    #[test]
    fn finite_verbs_get_person_and_number() {
        assert_eq!(greek_verb_rest("3S"), "3rd person singular");
        assert_eq!(greek_verb_rest("1P"), "1st person plural");
    }

    #[test]
    fn participles_get_case_number_gender() {
        assert_eq!(greek_verb_rest("NSM"), "nominative singular masculine");
    }

    #[test]
    fn pronouns_with_a_person_lead_with_it() {
        assert_eq!(greek_other("P", "2GS"), ["2nd person", "genitive singular"]);
        assert_eq!(greek_other("S", "1ASM"), ["1st person", "accusative singular masculine"]);
    }

    #[test]
    fn other_words_just_get_case_number_gender() {
        assert_eq!(greek_other("N", "DPF"), ["dative plural feminine"]);
        assert_eq!(greek_other("R", "NSM"), ["nominative singular masculine"]);
    }

    #[test]
    fn unknown_greek_codes_come_back_unchanged() {
        assert_eq!(greek("ZZZ-1"), "ZZZ-1");
        assert_eq!(greek(""), "");
    }

    #[test]
    fn every_greek_part_has_a_unique_code() {
        let mut heads: Vec<&str> = GREEK_PARTS.iter().map(|p| p.0).collect();
        heads.sort();
        heads.dedup();
        assert_eq!(heads.len(), GREEK_PARTS.len());
    }

    #[test]
    fn listed_drops_empty_words() {
        assert_eq!(listed(vec!["a".into(), "".into(), "b".into()]), "a, b");
        assert_eq!(listed(vec![]), "");
    }

    #[test]
    fn hebrew_verbs_name_stem_form_and_person() {
        let v: Vec<char> = "hi3fp".chars().collect();
        assert_eq!(hebrew_verb(&v), "verb, Hiphil imperfect, 3rd person feminine plural");
        assert_eq!(hebrew_verb(&[]), "verb");
    }

    #[test]
    fn hebrew_nouns_and_numbers() {
        assert_eq!(hebrew_nominal('N', &['p']), "proper noun");
        assert_eq!(hebrew_nominal('N', &['c', 'm', 'p', 'c']), "noun, masculine plural, construct");
        assert_eq!(hebrew_nominal('A', &['o', 'm', 's', 'a']), "ordinal number, masculine singular, absolute");
        assert_eq!(hebrew_nominal('A', &['a', 'f', 's', 'd']), "adjective, feminine singular, determined");
    }

    #[test]
    fn the_state_letter_is_not_read_as_a_gender() {
        assert_eq!(hebrew_nominal('N', &['c', 'm', 'p', 'c']), "noun, masculine plural, construct");
    }

    #[test]
    fn a_short_hebrew_code_has_no_state() {
        assert_eq!(hebrew_nominal('N', &['c', 'm', 's']), "noun, masculine singular");
    }

    #[test]
    fn hebrew_particles_and_simple_words() {
        assert_eq!(hebrew_one("Tn"), "negative particle");
        assert_eq!(hebrew_one("Tx"), "particle");
        assert_eq!(hebrew_one("C"), "conjunction");
        assert_eq!(hebrew_one("S"), "suffix");
        assert_eq!(hebrew_one("Zq"), "Zq");
        assert_eq!(hebrew_one(""), "");
    }

    #[test]
    fn aramaic_is_marked() {
        assert!(describe("AVqp3ms").ends_with("(Aramaic)"));
        assert_eq!(describe("ADV"), "adverb", "Greek's");
    }
}

