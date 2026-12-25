//! RTF, as e-Sword's older files (".notx", ".topx", ".bblx"…) and theWord's
//! commentaries store it, turned into the Markdown our notes use: paragraphs,
//! **bold** and *italic*; fonts, colours and the rest are dropped.
//!
//! Text may be a whole document (`{\rtf1 …}`) or a bare fragment
//! (`In the beginning {\b God}`); both work.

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
}

/// Is this text RTF at all (a document or a fragment with control words)?
pub fn looks_like_rtf(s: &str) -> bool {
    let t = s.trim_start();
    t.starts_with("{\\rtf") || (t.contains('\\') && (t.contains("\\par") || t.contains("\\b") || t.contains("\\i") || t.contains("\\cf") || t.contains("\\'")))
}

/// Windows-1252 for `\'hh` (the code page RTF from e-Sword and theWord uses).
fn cp1252(b: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}',
        '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
    ];
    if (0x80..0xa0).contains(&b) {
        HIGH[(b - 0x80) as usize]
    } else {
        b as char
    }
}

/// RTF to Markdown.
pub fn to_markdown(src: &str) -> String {
    let chars: Vec<char> = src.chars().collect();
    let mut out = Out::default();
    let mut stack: Vec<State> = vec![];
    let mut st = State { uc: 1, ..State::default() };
    // \uN fallback characters still to skip
    let mut skip = 0usize;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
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
                        "uc" => st.uc = num.unwrap_or(1).max(0) as usize,
                        "u" => {
                            if let Some(n) = num {
                                let code = if n < 0 { (n + 65536) as u32 } else { n as u32 };
                                out.text(&char::from_u32(code).unwrap_or('\u{fffd}').to_string(), &st);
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
                                    out.text(&cp1252(b).to_string(), &st);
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
