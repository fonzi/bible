//! The tags theWord and MySword put in Bible text (`<FI>…<Fi>` for added
//! words, `<RF>…<Rf>` for notes, `<WG1234>` for Strong's numbers…), and the
//! ones in e-Sword's Bibles (`<num>G1234</num>`, `<red>…</red>`). We keep the
//! words, show added words in italics, and drop the rest.

/// A verse's words from theWord or MySword text.
pub fn gbf_to_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    // inside a note, a title, or Strong's/morphology we don't show
    let mut hide: Option<&'static str> = None;
    while let Some(lt) = rest.find('<') {
        if hide.is_none() {
            out.push_str(&rest[..lt]);
        }
        let Some(gt) = rest[lt..].find('>') else {
            if hide.is_none() {
                out.push_str(&rest[lt..]);
            }
            rest = "";
            break;
        };
        let tag = &rest[lt + 1..lt + gt];
        rest = &rest[lt + gt + 1..];
        match hide {
            Some(end) => {
                if tag == end {
                    hide = None;
                }
            }
            None => match tag {
                "FI" | "fi" => out.push('*'),
                "Fi" => out.push('*'),
                "CM" | "CL" => out.push(' '),
                "RF" => hide = Some("Rf"),
                "TS" => hide = Some("Ts"),
                "RX" => {}
                _ => {}
            },
        }
    }
    if hide.is_none() {
        out.push_str(rest);
    }
    tidy_words(&crate::html::decode_entities(&out))
}

/// A verse's words from an e-Sword Bible (RTF in ".bblx", HTML in ".bbli",
/// either with e-Sword's own tags).
pub fn esword_to_text(s: &str) -> String {
    let mut t = s.to_string();
    for (open, close) in [("<num>", "</num>"), ("<tvm>", "</tvm>"), ("<not>", "</not>")] {
        while let Some(a) = t.find(open) {
            match t[a..].find(close) {
                Some(b) => t.replace_range(a..a + b + close.len(), ""),
                None => break,
            }
        }
    }
    let md = if crate::rtf::looks_like_rtf(&t) {
        crate::rtf::to_markdown(&t)
    } else {
        crate::html::to_markdown(&t)
    };
    tidy_words(&md.replace('\n', " "))
}

fn tidy_words(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut space = false;
    for c in s.chars() {
        if c.is_whitespace() {
            space = true;
        } else {
            if space && !out.is_empty() && !matches!(c, ',' | '.' | ';' | ':' | '?' | '!') {
                out.push(' ');
            }
            space = false;
            out.push(c);
        }
    }
    out.replace("**", "")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theword_and_mysword_tags() {
        let v = "In the beginning<WH7225> God<WH430> created<WH1254><WT8804> the heaven<WH8064> and the earth<WH776>.<RF>Or, <i>the heavens</i><Rf>";
        assert_eq!(gbf_to_text(v), "In the beginning God created the heaven and the earth.");
        assert_eq!(gbf_to_text("<TS>The Creation<Ts>And God said, Let there be light: and there was light."), "And God said, Let there be light: and there was light.");
        assert_eq!(gbf_to_text("that he gave his only begotten Son,<CM> that <FI>whosoever<Fi> believeth"), "that he gave his only begotten Son, that *whosoever* believeth");
    }

    #[test]
    fn esword_bible_text() {
        assert_eq!(esword_to_text(r"In the beginning <num>H7225</num>{\cf2 God}<num>H430</num> created"), "In the beginning God created");
        assert_eq!(esword_to_text("<p>For God so loved <red>the world</red><not>a note</not></p>"), "For God so loved the world");
    }
}
