//! Turn module markup (OSIS, GBF, ThML) into a flat list of styled spans
//! that the interface can render however it likes.

use bible_core::refs::{find_refs, parse, parse_osis, Ref};

/// A footnote or cross-reference attached to the text.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Note {
    pub xref: bool,
    pub text: String,
    pub refs: Vec<Ref>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Span {
    /// set on marker spans that stand for a footnote or cross-reference
    pub note: Option<Note>,
    pub text: String,
    pub red: bool,
    pub italic: bool,
    pub bold: bool,
    pub title: bool,
    pub small_caps: bool,
    pub strong: Option<String>,
    /// it's tagged with more than one original word: `strong` is the first
    pub several: bool,
    pub link: Option<Ref>,
    /// paragraph / line break before this span
    pub br: bool,
    /// a picture in the module (`<img src>`, `<figure src>`), path as written
    pub image: Option<String>,
}

#[derive(Default, Clone)]
struct State {
    /// inside <reference type="annotateRef"> (the "3:16" label of a footnote)
    annotate: bool,
    red: bool,
    italic: u32,
    bold: u32,
    title: u32,
    small_caps: u32,
    skip: u32,
    strong: Option<String>,
    several: bool,
    link: Option<Ref>,
    br: bool,
}

fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.find(';').filter(|e| *e < 10);
        match end {
            Some(e) => {
                let ent = &rest[1..e];
                let ch = match ent {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    "nbsp" => Some('\u{a0}'),
                    _ if ent.starts_with("#x") => u32::from_str_radix(&ent[2..], 16)
                        .ok()
                        .and_then(char::from_u32),
                    _ if ent.starts_with('#') => ent[1..].parse().ok().and_then(char::from_u32),
                    _ => None,
                };
                match ch {
                    Some(c) => {
                        out.push(c);
                        rest = &rest[e + 1..];
                    }
                    None => {
                        out.push('&');
                        rest = &rest[1..];
                    }
                }
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!("{name}=");
    let mut search = tag;
    loop {
        let i = search.find(&key)?;
        let before_ok = i == 0 || search.as_bytes()[i - 1].is_ascii_whitespace();
        let after = &search[i + key.len()..];
        if before_ok {
            let q = after.chars().next()?;
            if q == '"' || q == '\'' {
                let end = after[1..].find(q)?;
                return Some(&after[1..1 + end]);
            }
            let end = after
                .find(|c: char| c.is_whitespace() || c == '/' || c == '>')
                .unwrap_or(after.len());
            return Some(&after[..end]);
        }
        search = after;
    }
}

/// The original word behind an English one, and whether there are several.
/// "The word" is often tagged with the article's number first: the article
/// is there only when it's all there is.
fn strong_from_lemma(lemma: &str) -> (Option<String>, bool) {
    let all: Vec<String> = lemma
        .split_whitespace()
        .filter_map(|l| {
            let v = l.strip_prefix("strong:").unwrap_or(l).trim_start_matches("x-Strongs:");
            let mut c = v.chars();
            (matches!(c.next(), Some('G' | 'H')) && c.next().is_some_and(|d| d.is_ascii_digit())).then(|| v.trim_end_matches(|c: char| !c.is_alphanumeric()).to_string())
        })
        .collect();
    // the article, and Hebrew's sign of the object, which has no English
    let small = |s: &&String| matches!(s.trim_start_matches(['G', 'H']).trim_start_matches('0'), "3588" | "853");
    let own: Vec<&String> = all.iter().filter(|s| !small(s)).collect();
    (own.first().copied().or(all.first()).cloned(), own.len() > 1)
}

struct Builder {
    spans: Vec<Span>,
    st: State,
    stack: Vec<(String, State)>,
    /// note being collected: (is cross-reference, text, refs)
    note: Option<(bool, String, Vec<Ref>)>,
    note_depth: u32,
    /// for each open <scripRef>: whether it started a cross-reference note
    scripref_note: Vec<bool>,
}

impl Builder {
    fn new() -> Builder {
        Builder {
            spans: Vec::new(),
            st: State::default(),
            stack: Vec::new(),
            note: None,
            note_depth: 0,
            scripref_note: Vec::new(),
        }
    }
    fn begin_note(&mut self, xref: bool) {
        self.note_depth += 1;
        if self.note_depth == 1 {
            self.note = Some((xref, String::new(), Vec::new()));
        }
    }
    fn note_ref(&mut self, r: Option<Ref>) {
        if let (Some(n), Some(r)) = (self.note.as_mut(), r) {
            n.2.push(r);
        }
    }
    fn end_note(&mut self) {
        self.note_depth = self.note_depth.saturating_sub(1);
        if self.note_depth > 0 {
            return;
        }
        if let Some((xref, text, mut refs)) = self.note.take() {
            let text = collapse_ws(text.trim());
            for f in find_refs(&text) {
                if !refs.contains(&f.r) {
                    refs.push(f.r);
                }
            }
            // "1Chr 22:10; 28:6; Ps 2:7; 89:26-27": entries with no book name
            // belong to the book named before them
            let mut last: Option<String> = None;
            for seg in text.split(';') {
                let seg = seg.trim().trim_matches(|c: char| c == '[' || c == ']' || c == '.');
                if let Some(f) = find_refs(seg).into_iter().next() {
                    last = Some(f.r.book.clone());
                    continue;
                }
                let (Some(book), Some((c, v))) = (&last, seg.split_once(':')) else { continue };
                let v = v.split(|ch: char| !ch.is_ascii_digit()).next().unwrap_or("");
                if let (Ok(c), Ok(v)) = (c.trim().parse::<u16>(), v.parse::<u16>()) {
                    let r = Ref::new(book, c, v);
                    if !refs.contains(&r) {
                        refs.push(r);
                    }
                }
            }
            if text.is_empty() && refs.is_empty() {
                return;
            }
            let xref = xref
                || (!refs.is_empty()
                    && text.chars().filter(|c| c.is_alphabetic()).count() < 40
                    && text.split_whitespace().count() <= refs.len() * 3);
            self.spans.push(Span {
                text: if xref { "†".into() } else { "*".into() },
                note: Some(Note { xref, text, refs }),
                ..Default::default()
            });
        }
    }
    fn text(&mut self, raw: &str) {
        if let Some(n) = self.note.as_mut() {
            // inside a note: the text belongs to the note, not the verse
            if !self.st.annotate {
                n.1.push_str(&decode_entities(raw));
            }
            return;
        }
        if self.st.skip > 0 || raw.is_empty() {
            return;
        }
        let t = decode_entities(raw).replace('¶', "");
        let span = Span {
            note: None,
            text: t,
            red: self.st.red,
            italic: self.st.italic > 0,
            bold: self.st.bold > 0,
            title: self.st.title > 0,
            small_caps: self.st.small_caps > 0,
            strong: self.st.strong.clone(),
            several: self.st.several,
            link: self.st.link.clone(),
            br: std::mem::take(&mut self.st.br),
            image: None,
        };
        // merge with previous span when the styling is identical
        if let Some(last) = self.spans.last_mut() {
            if !span.br
                && last.note.is_none()
                && last.red == span.red
                && last.italic == span.italic
                && last.bold == span.bold
                && last.title == span.title
                && last.small_caps == span.small_caps
                && last.strong == span.strong
                && last.link == span.link
            {
                last.text.push_str(&span.text);
                return;
            }
        }
        self.spans.push(span);
    }
    fn push(&mut self, name: &str) {
        self.stack.push((name.to_string(), self.st.clone()));
    }
    fn pop(&mut self, name: &str) {
        if let Some(pos) = self.stack.iter().rposition(|(n, _)| n == name) {
            let (_, saved) = self.stack.remove(pos);
            let br = self.st.br;
            let red = self.st.red;
            self.st = saved;
            self.st.br = br;
            // milestone-style red-letter quotes are not restored by element nesting
            if name != "q" {
                self.st.red = red && self.st.red;
            }
        }
    }
    fn finish(mut self) -> Vec<Span> {
        for s in &mut self.spans {
            s.text = collapse_ws(&s.text);
        }
        // drop leading whitespace-only spans, then trim the first real one
        while self
            .spans
            .first()
            .map(|f| f.text.trim().is_empty())
            .unwrap_or(false)
        {
            self.spans.remove(0);
        }
        if let Some(f) = self.spans.first_mut() {
            f.text = f.text.trim_start().to_string();
            f.br = false;
        }
        self.spans.retain(|s| !s.text.is_empty());
        self.spans
    }
}

fn collapse_ws(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut sp = false;
    for c in s.chars() {
        if c.is_whitespace() && c != '\u{a0}' {
            if !sp {
                out.push(' ');
            }
            sp = true;
        } else {
            out.push(c);
            sp = false;
        }
    }
    out
}

/// Split raw markup into text and tags: Some(tag body) for tags, None-wrapped text otherwise.
fn tokens(src: &str) -> Vec<(bool, &str)> {
    let mut out = Vec::new();
    let mut rest = src;
    while !rest.is_empty() {
        match rest.find('<') {
            Some(0) => match rest.find('>') {
                Some(e) => {
                    out.push((true, &rest[1..e]));
                    rest = &rest[e + 1..];
                }
                None => {
                    out.push((false, rest));
                    break;
                }
            },
            Some(i) => {
                out.push((false, &rest[..i]));
                rest = &rest[i..];
            }
            None => {
                out.push((false, rest));
                break;
            }
        }
    }
    out
}

fn tag_name(t: &str) -> (String, bool, bool) {
    let closing = t.starts_with('/');
    let body = t.trim_start_matches('/');
    let name: String = body
        .chars()
        .take_while(|c| !c.is_whitespace() && *c != '/')
        .collect();
    let self_closing = t.ends_with('/');
    (name, closing, self_closing)
}

pub fn osis(src: &str) -> Vec<Span> {
    let mut b = Builder::new();
    for (is_tag, tok) in tokens(src) {
        if !is_tag {
            b.text(tok);
            continue;
        }
        let (name, closing, selfc) = tag_name(tok);
        match (name.as_str(), closing) {
            ("img", _) | ("figure", _) if attr(tok, "src").is_some() => {
                b.spans.push(Span {
                    image: attr(tok, "src").map(|x| x.to_string()),
                    br: true,
                    ..Default::default()
                });
            }
            ("note", false) if !selfc => {
                let t = attr(tok, "type").unwrap_or("");
                b.begin_note(t == "crossReference" || t == "x-cross-ref");
            }
            ("note", true) => b.end_note(),
            ("title", false) if !selfc => {
                b.push("title");
                b.st.title += 1;
                b.st.br = true;
            }
            ("title", true) => {
                b.pop("title");
                b.st.br = true;
            }
            ("w", false) if !selfc => {
                b.push("w");
                (b.st.strong, b.st.several) = attr(tok, "lemma").map_or((None, false), strong_from_lemma);
            }
            ("w", true) => b.pop("w"),
            ("q", false) => {
                let jesus = attr(tok, "who")
                    .map(|w| w.eq_ignore_ascii_case("jesus"))
                    .unwrap_or(false);
                if attr(tok, "eID").is_some() {
                    b.st.red = false;
                } else if jesus {
                    if !selfc {
                        b.push("q");
                    }
                    b.st.red = true;
                } else if !selfc {
                    b.push("q");
                }
            }
            ("q", true) => b.pop("q"),
            ("transChange", false) if !selfc => {
                b.push("transChange");
                if attr(tok, "type").map(|t| t == "added").unwrap_or(true) {
                    b.st.italic += 1;
                }
            }
            ("transChange", true) => b.pop("transChange"),
            ("divineName", false) if !selfc => {
                b.push("divineName");
                b.st.small_caps += 1;
            }
            ("divineName", true) => b.pop("divineName"),
            ("hi", false) if !selfc => {
                b.push("hi");
                match attr(tok, "type") {
                    Some("bold") => b.st.bold += 1,
                    Some("small-caps") => b.st.small_caps += 1,
                    _ => b.st.italic += 1,
                }
            }
            ("hi", true) => b.pop("hi"),
            ("reference", false) if !selfc => {
                b.push("reference");
                let r = attr(tok, "osisRef")
                    .and_then(|r| parse_osis(r.split(':').next_back().unwrap_or(r)));
                if b.note.is_some() {
                    if attr(tok, "type") == Some("annotateRef") {
                        b.st.annotate = true;
                    } else {
                        b.note_ref(r);
                    }
                } else {
                    b.st.link = r;
                }
            }
            ("reference", true) => b.pop("reference"),
            ("reference", false) => {
                let r = attr(tok, "osisRef")
                    .and_then(|r| parse_osis(r.split(':').next_back().unwrap_or(r)));
                b.note_ref(r);
            }
            ("lb", _) | ("p", _) | ("l", true) | ("lg", _) | ("div", _) | ("br", _) => {
                b.st.br = true
            }
            ("milestone", _) => {
                if attr(tok, "type")
                    .map(|t| t == "x-p" || t == "line")
                    .unwrap_or(false)
                {
                    b.st.br = true;
                }
            }
            ("catchWord", _) | ("rdg", _) => {}
            _ => {}
        }
    }
    b.finish()
}

pub fn gbf(src: &str) -> Vec<Span> {
    let mut b = Builder::new();
    for (is_tag, tok) in tokens(src) {
        if !is_tag {
            b.text(tok);
            continue;
        }
        let t = tok.trim();
        match t {
            "FR" => b.st.red = true,
            "Fr" => b.st.red = false,
            "FI" => b.st.italic += 1,
            "Fi" => b.st.italic = b.st.italic.saturating_sub(1),
            "FB" => b.st.bold += 1,
            "Fb" => b.st.bold = b.st.bold.saturating_sub(1),
            "FS" | "FU" => {}
            "TS" => {
                b.st.title += 1;
                b.st.br = true;
            }
            "Ts" => {
                b.st.title = b.st.title.saturating_sub(1);
                b.st.br = true;
            }
            "RF" => b.begin_note(false),
            "RX" => b.begin_note(true),
            "Rf" | "Rx" => b.end_note(),
            "CM" | "CL" | "CG" => b.st.br = true,
            _ if t.starts_with("WG") || t.starts_with("WH") => {
                // Strong's number follows the word it belongs to
                let num = format!("{}{}", &t[1..2], &t[2..]);
                if let Some(last) = b.spans.last_mut() {
                    if last.strong.is_none() {
                        last.strong = Some(num);
                    }
                }
            }
            _ => {}
        }
    }
    b.finish()
}

pub fn thml(src: &str) -> Vec<Span> {
    let mut b = Builder::new();
    for (is_tag, tok) in tokens(src) {
        if !is_tag {
            b.text(tok);
            continue;
        }
        let (name, closing, selfc) = tag_name(tok);
        match (name.to_ascii_lowercase().as_str(), closing) {
            ("img", _) | ("figure", _) if attr(tok, "src").is_some() => {
                b.spans.push(Span {
                    image: attr(tok, "src").map(|x| x.to_string()),
                    br: true,
                    ..Default::default()
                });
            }
            ("note", false) if !selfc => {
                let t = attr(tok, "type").unwrap_or("");
                b.begin_note(t == "crossReference" || t == "x-cross-ref");
            }
            ("note", true) => b.end_note(),
            ("scripref", false) if !selfc => {
                let r = attr(tok, "passage").and_then(|p| parse(p.split(';').next().unwrap_or(p)));
                if b.note.is_some() {
                    b.push("scripRef");
                    b.note_ref(r);
                    b.scripref_note.push(false);
                } else {
                    // a list of references in the text (ThML Bibles such as the
                    // ISV): a cross-reference note, as OSIS Bibles mark them
                    b.begin_note(true);
                    b.note_ref(r);
                    b.scripref_note.push(true);
                }
            }
            ("scripref", true) => {
                if b.scripref_note.pop() == Some(true) {
                    b.end_note();
                } else {
                    b.pop("scripRef");
                }
            }
            ("font", false) if !selfc => {
                b.push("font");
                if attr(tok, "color")
                    .map(|c| c.eq_ignore_ascii_case("red"))
                    .unwrap_or(false)
                {
                    b.st.red = true;
                }
            }
            ("font", true) => b.pop("font"),
            ("i", false) | ("em", false) => {
                b.push("i");
                b.st.italic += 1;
            }
            ("i", true) | ("em", true) => b.pop("i"),
            ("b", false) | ("strong", false) => {
                b.push("b");
                b.st.bold += 1;
            }
            ("b", true) | ("strong", true) => b.pop("b"),
            ("sync", _) => {
                if attr(tok, "type") == Some("Strongs") {
                    if let (Some(v), Some(last)) = (attr(tok, "value"), b.spans.last_mut()) {
                        if last.strong.is_none() {
                            last.strong = Some(v.to_string());
                        }
                    }
                }
            }
            ("br", _) | ("p", _) | ("div", _) | ("h1", _) | ("h2", _) | ("h3", _) | ("h4", _) => {
                b.st.br = true
            }
            _ => {}
        }
    }
    b.finish()
}

/// Render according to the module's SourceType.
/// An entry without the marks of the format it was made from, where the
/// making left some in ("for the \\nd LORD your God", in the King James).
pub fn without_usfm(src: &str) -> String {
    const MARKS: &[&str] = &["nd", "add", "wj", "qs", "tl", "bk", "sc", "it", "bd", "k", "w"];
    if !src.contains('\\') {
        return src.to_string();
    }
    let mut out = String::with_capacity(src.len());
    let mut rest = src;
    while let Some(i) = rest.find('\\') {
        out.push_str(&rest[..i]);
        let after = rest[i + 1..].trim_start_matches('+');
        let word = after.len() - after.trim_start_matches(|c: char| c.is_ascii_lowercase()).len();
        let tail = &after[word..];
        if MARKS.contains(&&after[..word]) && tail.starts_with([' ', '*']) {
            // the space after an opening mark belongs to it; "\\nd*" has none
            rest = &tail[1..];
        } else {
            out.push('\\');
            rest = &rest[i + 1..];
        }
    }
    out.push_str(rest);
    out
}

pub fn render(source_type: &str, src: &str) -> Vec<Span> {
    let spans = match source_type.to_ascii_uppercase().as_str() {
        "OSIS" => osis(src),
        "GBF" => gbf(src),
        "THML" => thml(src),
        _ if src.contains("<w ") || src.contains("osisRef") => osis(src),
        _ => thml(src),
    };
    add_text_links(spans)
}

/// Find plain-text references ("compare Rom 5:8") and turn them into links.
pub fn add_text_links(spans: Vec<Span>) -> Vec<Span> {
    // (a link of the module's own is often followed by more of its book)
    let after: Vec<Option<String>> = std::iter::once(None).chain(spans.iter().map(|s| s.link.as_ref().map(|r| r.book.clone()))).collect();
    let mut i = 0;
    link_text(spans, move |t| {
        let mut f = after[i].as_deref().map(|b| bible_core::refs::going_on(t, 0, b)).unwrap_or_default();
        i += 1;
        let from = f.last().map_or(0, |x| x.end);
        f.extend(find_refs(t).into_iter().filter(|x| x.start >= from));
        f
    })
}

/// A commentary's "ch. 12" and "ver. 4", which are in the book and chapter
/// it's on.
pub fn add_links_here(spans: Vec<Span>, book: &str, chapter: u16) -> Vec<Span> {
    link_text(spans, |t| bible_core::refs::find_here(t, book, chapter))
}

/// Links what `find` finds in each span, one call for each in order.
fn link_text(spans: Vec<Span>, mut find: impl FnMut(&str) -> Vec<bible_core::refs::Found>) -> Vec<Span> {
    let mut out = Vec::with_capacity(spans.len());
    for s in spans {
        let found = find(&s.text);
        if s.link.is_some() || s.title || s.note.is_some() {
            out.push(s);
            continue;
        }
        if found.is_empty() {
            out.push(s);
            continue;
        }
        let mut last = 0;
        let mut first = true;
        for f in found {
            if f.start > last {
                out.push(Span {
                    text: s.text[last..f.start].to_string(),
                    br: s.br && first,
                    link: None,
                    ..s.clone()
                });
                first = false;
            }
            out.push(Span {
                text: s.text[f.start..f.end].to_string(),
                link: Some(f.r),
                br: s.br && first,
                ..s.clone()
            });
            first = false;
            last = f.end;
        }
        if last < s.text.len() {
            out.push(Span {
                text: s.text[last..].to_string(),
                br: false,
                link: None,
                ..s.clone()
            });
        }
    }
    out
}

/// Plain text without markup, for search and copying.
pub fn plain(source_type: &str, src: &str) -> String {
    let spans = match source_type.to_ascii_uppercase().as_str() {
        "GBF" => gbf(src),
        "THML" => thml(src),
        _ => osis(src),
    };
    let mut out = String::new();
    let mut after_note = false;
    for s in spans.iter().filter(|s| !s.title) {
        if s.note.is_some() {
            after_note = true;
            continue;
        }
        // a footnote between two words stood in for the space
        if after_note
            && !out.ends_with(char::is_whitespace)
            && !s
                .text
                .starts_with(|c: char| c.is_whitespace() || c.is_ascii_punctuation())
            && !out.is_empty()
        {
            out.push(' ');
        }
        after_note = false;
        // a new line, or a paragraph: a space, where it's read as one line
        if s.br && !out.is_empty() && !out.ends_with(char::is_whitespace) && !s.text.starts_with(char::is_whitespace) {
            out.push(' ');
        }
        out.push_str(&s.text);
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_left_from_the_making_of_a_bible_are_taken_out() {
        assert_eq!(without_usfm(r"for the \nd LORD your God"), "for the LORD your God");
        assert_eq!(without_usfm(r"the \nd LORD\nd*’s \+wj oath\+wj*."), "the LORD’s oath.");
        // a backslash of the text's own stays
        assert_eq!(without_usfm(r"C:\new and \nowhere"), r"C:\new and \nowhere");
    }

    #[test]
    fn osis_words_of_christ_and_strongs() {
        let s = osis(
            r#"<w lemma="strong:G3004">Jesus said</w>, <q who="Jesus" marker=""><w lemma="strong:G1473">I</w> am</q><note type="x-study">skip me</note> the <transChange type="added">way</transChange>."#,
        );
        let text: String = s
            .iter()
            .filter(|x| x.note.is_none())
            .map(|x| x.text.as_str())
            .collect();
        assert_eq!(text, "Jesus said, I am the way.");
        assert_eq!(s.iter().filter(|x| x.note.is_some()).count(), 1);
        assert!(s.iter().any(|x| x.red && x.text == "I"));
        assert_eq!(s[0].strong.as_deref(), Some("G3004"));
        assert!(s.iter().any(|x| x.italic && x.text == "way"));
    }

    #[test]
    fn footnotes_and_cross_references() {
        let s = osis(
            r#"only born<note placement="foot"><reference type="annotateRef">3:16 </reference>The phrase “only born” is from the Greek.</note> Son<note type="crossReference"><reference osisRef="Rom.5.8">Rom 5:8</reference>; <reference osisRef="1John.4.9">1 Jn 4:9</reference></note>."#,
        );
        let notes: Vec<&Note> = s.iter().filter_map(|x| x.note.as_ref()).collect();
        assert_eq!(notes.len(), 2);
        assert!(!notes[0].xref);
        assert!(
            notes[0].text.starts_with("The phrase"),
            "{:?}",
            notes[0].text
        );
        assert!(notes[1].xref);
        assert_eq!(notes[1].refs.len(), 2);
        assert_eq!(
            plain("OSIS", r#"only born<note placement="foot">x</note> Son"#),
            "only born Son"
        );
    }

    #[test]
    fn gbf_red_and_italic() {
        let s = gbf("Jesus said <FR>Follow me<Fr> <FI>now<Fi><RF>note<Rf>.");
        assert!(s.iter().any(|x| x.red && x.text.contains("Follow me")));
        assert!(s.iter().any(|x| x.italic && x.text == "now"));
        assert!(!s
            .iter()
            .any(|x| x.note.is_none() && x.text.contains("note")));
    }

    #[test]
    fn plain_refs_become_links() {
        let s = render(
            "OSIS",
            "See Rom 5:8 and <reference osisRef=\"John.1.14\">the Word</reference>.",
        );
        let links: Vec<String> = s
            .iter()
            .filter_map(|x| x.link.as_ref().map(|r| r.to_string()))
            .collect();
        assert_eq!(links, vec!["Romans 5:8", "John 1:14"]);
    }
}

#[cfg(test)]
mod thml_scripref_tests {
    use super::*;
    #[test]
    fn a_scripref_list_in_the_text_is_a_cross_reference_note() {
        let spans = thml("Or again?<scripRef>2Sam 7:14; 1Chr 22:10; 28:6; Ps 2:7; 89:26-27</scripRef>");
        let n = spans.iter().find_map(|s| s.note.as_ref()).expect("a note");
        assert!(n.xref);
        let got: Vec<String> = n.refs.iter().map(|r| format!("{} {}:{}", r.book, r.chapter, r.verse)).collect();
        for want in ["2Sam 7:14", "1Chr 22:10", "1Chr 28:6", "Ps 2:7", "Ps 89:26"] {
            assert!(got.contains(&want.to_string()), "{want} missing from {got:?}");
        }
    }
}

#[cfg(test)]
mod image_tests {
    use super::*;
    #[test]
    fn pictures_become_image_spans() {
        let t = thml(r#"A map<img src="/images/paul.jpg"/> of Paul's journeys"#);
        assert!(t.iter().any(|s| s.image.as_deref() == Some("/images/paul.jpg")));
        let o = osis(r#"<figure src="maps/jerusalem.png"/>Jerusalem"#);
        assert!(o.iter().any(|s| s.image.as_deref() == Some("maps/jerusalem.png")));
    }

    /// Today's preview of a devotional read "(Hebrews 4:16)If".
    #[test]
    fn a_new_line_read_as_one_keeps_its_words_apart() {
        assert_eq!(plain("ThML", "<i>Let us come boldly.</i> (Hebrews 4:16)<br />If we pray"), "Let us come boldly. (Hebrews 4:16) If we pray");
        assert_eq!(plain("OSIS", "<l>one</l><l>two</l>"), "one two");
        assert_eq!(plain("OSIS", "In the <w>begin</w>ning"), "In the beginning");
    }
}
