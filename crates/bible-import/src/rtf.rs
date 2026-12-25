//! RTF, as e-Sword's older files (".notx", ".topx", ".bblx"…) and theWord's
//! commentaries store it, turned into the Markdown our notes use: paragraphs,
//! **bold** and *italic*; fonts, colours and the rest are dropped.
//!
//! Text may be a whole document (`{\rtf1 …}`) or a bare fragment
//! (`In the beginning {\b God}`); both work.

use encoding_rs::*;
use regex::Regex;
use std::collections::HashMap;
use std::sync::LazyLock;

/// Groups whose text is never shown (font and colour tables, pictures,
/// document info and anything marked `\*`).
const HIDDEN: &[&str] = &[
    "fonttbl", "colortbl", "stylesheet", "info", "pict", "header", "footer", "headerl", "headerr",
    "footerl", "footerr", "listtable", "listoverridetable", "generator", "themedata",
    "colorschememapping", "latentstyles", "datastore", "xmlnstbl", "rsidtbl", "mmathPr",
    "pgdsctbl", "filetbl", "revtbl", "object", "fldinst", "bkmkstart", "bkmkend", "footnote",
];

#[derive(Clone, Copy, Default)]
struct State {
    bold: bool,
    italic: bool,
    hidden: bool,
    /// characters to skip after \uN (set by \ucN)
    uc: usize,
    /// the font's number (\fN), whose character set the \'hh bytes are in
    font: Option<u32>,
}

/// Is this text RTF at all (a document or a fragment with control words)?
/// A Windows path ("C:\bible\images") isn't: its words aren't RTF's.
pub fn looks_like_rtf(s: &str) -> bool {
    static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:^|[^:\\])\\(?:(?:pard?|b|i|cf|fs|f|ul|line|plain|u)(?:-?\d+)?(?:[^A-Za-z0-9]|$)|'[0-9A-Fa-f]{2})").unwrap());
    s.trim_start().starts_with("{\\rtf") || WORD.is_match(s)
}

/// The encoding of a Windows code page, by its number.
fn code_page(n: u32) -> &'static Encoding {
    match n {
        874 => WINDOWS_874,
        932 => SHIFT_JIS,
        936 => GBK,
        949 => EUC_KR,
        950 => BIG5,
        1250 => WINDOWS_1250,
        1251 => WINDOWS_1251,
        1253 => WINDOWS_1253,
        1254 => WINDOWS_1254,
        1255 => WINDOWS_1255,
        1256 => WINDOWS_1256,
        1257 => WINDOWS_1257,
        1258 => WINDOWS_1258,
        65001 => UTF_8,
        _ => WINDOWS_1252,
    }
}

/// The code page of a font's \fcharset, or None when it says "the document's".
fn charset(n: u32) -> Option<u32> {
    Some(match n {
        0 => 1252,
        128 => 932,
        129 => 949,
        134 => 936,
        136 => 950,
        161 => 1253,
        162 => 1254,
        163 => 1258,
        177 => 1255,
        178 => 1256,
        186 => 1257,
        204 => 1251,
        222 => 874,
        238 => 1250,
        _ => return None,
    })
}

/// What the \'hh bytes mean: by the font in use, or the document's page.
struct Pages {
    page: u32,
    first: Option<u32>,
    fonts: HashMap<u32, u32>,
}

impl Pages {
    fn of(src: &str) -> Pages {
        static PAGE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\\ansicpg(\d+)").unwrap());
        static FIRST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\\deff(\d+)").unwrap());
        static FONT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\\f(\d+)(?:\\[a-z]+-?\d*)*?\\fcharset(\d+)").unwrap());
        let num = |re: &Regex| re.captures(src).and_then(|c| c[1].parse().ok());
        let fonts = FONT.captures_iter(src).filter_map(|c| Some((c[1].parse().ok()?, charset(c[2].parse().ok()?)?))).collect();
        Pages { page: num(&PAGE).unwrap_or(1252), first: num(&FIRST), fonts }
    }

    fn encoding(&self, font: Option<u32>) -> &'static Encoding {
        code_page(font.or(self.first).and_then(|f| self.fonts.get(&f)).copied().unwrap_or(self.page))
    }
}

/// Whether bytes in a two-byte page end in half a letter.
fn half(bytes: &[u8], e: &'static Encoding) -> bool {
    if e.is_single_byte() || e == UTF_8 {
        return false;
    }
    let mut i = 0;
    while i < bytes.len() {
        let lead = match bytes[i] {
            0xa1..=0xdf if e == SHIFT_JIS => false, // single-byte katakana
            b => b >= 0x81,
        };
        i += if lead { 2 } else { 1 };
    }
    i > bytes.len()
}

/// RTF to Markdown.
pub fn to_markdown(src: &str) -> String {
    let chars: Vec<char> = src.chars().collect();
    let mut out = Out::default();
    let mut stack: Vec<State> = vec![];
    let mut st = State { uc: 1, ..State::default() };
    // \uN fallback characters still to skip
    let mut skip = 0usize;
    let pages = Pages::of(src);
    // \'hh bytes so far: a letter can take two, or four in UTF-8
    let mut bytes: Vec<u8> = vec![];
    // the first half of a \u pair (emoji are two)
    let mut high: Option<u32> = None;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if !bytes.is_empty() && !(c == '\\' && chars.get(i + 1) == Some(&'\'')) {
            let e = pages.encoding(st.font);
            if c.is_ascii_graphic() && !matches!(c, '\\' | '{' | '}') && half(&bytes, e) {
                // the second half can be written as a plain letter
                bytes.push(c as u8);
                i += 1;
                continue;
            }
            out.text(&e.decode_without_bom_handling(&bytes).0, &st);
            bytes.clear();
        }
        match c {
            '{' => {
                stack.push(st);
                i += 1;
                // "{\*\dest …}": an optional destination nobody shows
                if chars.get(i) == Some(&'\\') && chars.get(i + 1) == Some(&'*') {
                    st.hidden = true;
                }
            }
            '}' => {
                let inner = st;
                st = stack.pop().unwrap_or_default();
                if !inner.hidden {
                    out.style(st.bold, st.italic, inner.bold, inner.italic);
                }
                i += 1;
            }
            '\\' => {
                i += 1;
                let Some(&n) = chars.get(i) else { break };
                if n.is_ascii_alphabetic() {
                    let start = i;
                    while i < chars.len() && chars[i].is_ascii_alphabetic() {
                        i += 1;
                    }
                    let word: String = chars[start..i].iter().collect();
                    let nstart = i;
                    if i < chars.len() && (chars[i] == '-' || chars[i].is_ascii_digit()) {
                        i += 1;
                        while i < chars.len() && chars[i].is_ascii_digit() {
                            i += 1;
                        }
                    }
                    let num: Option<i32> = if i > nstart { chars[nstart..i].iter().collect::<String>().parse().ok() } else { None };
                    if chars.get(i) == Some(&' ') {
                        i += 1;
                    }
                    if HIDDEN.contains(&word.as_str()) {
                        st.hidden = true;
                        continue;
                    }
                    if st.hidden {
                        continue;
                    }
                    match word.as_str() {
                        "par" | "line" | "sect" | "page" => out.newline(word != "line"),
                        "tab" => out.text("\t", &st),
                        "b" => {
                            let on = num != Some(0);
                            out.style(on, st.italic, st.bold, st.italic);
                            st.bold = on;
                        }
                        "i" => {
                            let on = num != Some(0);
                            out.style(st.bold, on, st.bold, st.italic);
                            st.italic = on;
                        }
                        "plain" => {
                            out.style(false, false, st.bold, st.italic);
                            st.bold = false;
                            st.italic = false;
                        }
                        "f" => st.font = num.and_then(|n| u32::try_from(n).ok()),
                        "uc" => st.uc = num.unwrap_or(1).max(0) as usize,
                        "u" => {
                            if let Some(n) = num {
                                let code = if n < 0 { (n + 65536) as u32 } else { n as u32 };
                                match (high.take(), code) {
                                    (_, 0xd800..=0xdbff) => high = Some(code),
                                    (Some(h), 0xdc00..=0xdfff) => {
                                        let c = 0x10000 + ((h - 0xd800) << 10) + (code - 0xdc00);
                                        out.text(&char::from_u32(c).unwrap_or('\u{fffd}').to_string(), &st)
                                    }
                                    _ => out.text(&char::from_u32(code).unwrap_or('\u{fffd}').to_string(), &st),
                                }
                                skip = st.uc;
                            }
                        }
                        "emdash" => out.text("—", &st),
                        "endash" => out.text("–", &st),
                        "lquote" => out.text("‘", &st),
                        "rquote" => out.text("’", &st),
                        "ldblquote" => out.text("“", &st),
                        "rdblquote" => out.text("”", &st),
                        "bullet" => out.text("•", &st),
                        _ => {}
                    }
                } else {
                    i += 1;
                    match n {
                        '\'' => {
                            let hex: String = chars.get(i..i + 2).map(|h| h.iter().collect()).unwrap_or_default();
                            i += 2;
                            if skip > 0 {
                                skip -= 1;
                            } else if !st.hidden {
                                if let Ok(b) = u8::from_str_radix(&hex, 16) {
                                    bytes.push(b);
                                }
                            }
                        }
                        '\\' | '{' | '}' => {
                            if !st.hidden {
                                out.text(&n.to_string(), &st)
                            }
                        }
                        '~' => out.text("\u{a0}", &st),
                        '\n' | '\r' if !st.hidden => out.newline(true),
                        _ => {}
                    }
                }
            }
            '\r' | '\n' => i += 1,
            _ => {
                if skip > 0 {
                    skip -= 1;
                } else if !st.hidden {
                    out.text(&c.to_string(), &st);
                }
                i += 1;
            }
        }
    }
    if !bytes.is_empty() {
        out.text(&pages.encoding(st.font).decode_without_bom_handling(&bytes).0, &st);
    }
    out.style(false, false, st.bold, st.italic);
    out.finish()
}

#[derive(Default)]
struct Out {
    s: String,
    /// where the text inside an open ** or * starts, to drop an empty pair
    bold_at: Option<usize>,
    italic_at: Option<usize>,
}

impl Out {
    /// Open or close ** and * as the style changes from (was_b, was_i) to (b, i).
    fn style(&mut self, b: bool, i: bool, was_b: bool, was_i: bool) {
        // close inner first, then outer, so markers nest
        if was_i && !i {
            self.close("*", false);
        }
        if was_b && !b {
            self.close("**", true);
        }
        if b && !was_b {
            self.s.push_str("**");
            self.bold_at = Some(self.s.len());
        }
        if i && !was_i {
            self.s.push('*');
            self.italic_at = Some(self.s.len());
        }
    }

    fn close(&mut self, m: &str, bold: bool) {
        let at = if bold { self.bold_at.take() } else { self.italic_at.take() };
        match at {
            // nothing since it opened: take the opener back
            Some(p) if p == self.s.len() => self.s.truncate(p - m.len()),
            _ => self.s.push_str(m),
        }
    }

    fn text(&mut self, t: &str, _st: &State) {
        self.s.push_str(t);
    }

    fn newline(&mut self, paragraph: bool) {
        let t = self.s.trim_end_matches([' ', '\t']).len();
        self.s.truncate(t);
        self.s.push('\n');
        if paragraph {
            self.s.push('\n');
        }
    }

    fn finish(self) -> String {
        tidy(&self.s)
    }
}

/// Drop empty emphasis pairs, trailing spaces and runs of blank lines.
pub(crate) fn tidy(s: &str) -> String {
    let mut s = s.replace("****", "");
    while s.contains("\n\n\n") {
        s = s.replace("\n\n\n", "\n\n");
    }
    s.lines().map(|l| l.trim_end()).collect::<Vec<_>>().join("\n").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_whole_document_keeps_its_words_paragraphs_and_emphasis() {
        let doc = r"{\rtf1\ansi\ansicpg1252\deff0{\fonttbl{\f0\fnil Tahoma;}}{\colortbl ;\red0\green0\blue255;}\viewkind4\uc1\pard\f0\fs20 Preached 3 March: {\b so loved} is \i how\i0 , not how much.\par See Numbers 21:8\'969.\par}";
        assert_eq!(to_markdown(doc), "Preached 3 March: **so loved** is *how*, not how much.\n\nSee Numbers 21:8–9.");
    }

    #[test]
    fn fragments_unicode_and_hidden_groups() {
        assert_eq!(to_markdown(r"In the beginning {\b God}"), "In the beginning **God**");
        // \u with its fallback character skipped
        assert_eq!(to_markdown(r"\uc1\u955?\u972?\u947?\u959?\u962? logos"), "λόγος logos");
        assert_eq!(to_markdown(r"{\*\generator Riched20;}Grace"), "Grace");
        assert_eq!(to_markdown(r"a \{ b \} c \\ d"), "a { b } c \\ d");
        assert_eq!(to_markdown(r"\ldblquote Yes\rdblquote\emdash no"), "“Yes”—no");
        assert_eq!(to_markdown(r"x{\b }y{\i }z"), "xyz", "empty bold and italic say nothing");
    }

    #[test]
    fn telling_rtf_from_plain_text() {
        assert!(looks_like_rtf(r"{\rtf1 hello}"));
        assert!(looks_like_rtf(r"a \b b\b0"));
        assert!(!looks_like_rtf("plain words, C:\\ path"));
    }
}
