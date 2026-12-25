//! HTML, as e-Sword 11 and later (".noti", ".topi", ".bbli"…) and MySword
//! store text, turned into our Markdown: paragraphs, **bold**, *italic*.

/// Is this text HTML (rather than RTF or plain words)?
pub fn looks_like_html(s: &str) -> bool {
    let t = s.to_ascii_lowercase();
    ["<p", "<br", "<b>", "<i>", "<em", "<strong", "<div", "<span", "<font", "<html", "<h1", "<h2", "<h3", "<li"].iter().any(|tag| t.contains(tag))
}

fn entity(name: &str) -> Option<String> {
    if let Some(num) = name.strip_prefix('#') {
        let code = match num.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok()?,
            None => num.parse().ok()?,
        };
        return char::from_u32(code).map(|c| c.to_string());
    }
    Some(
        match name {
            "amp" => "&",
            "lt" => "<",
            "gt" => ">",
            "quot" => "\"",
            "apos" => "'",
            "nbsp" => "\u{a0}",
            "mdash" => "—",
            "ndash" => "–",
            "lsquo" => "‘",
            "rsquo" => "’",
            "ldquo" => "“",
            "rdquo" => "”",
            "hellip" => "…",
            _ => return None,
        }
        .to_string(),
    )
}

/// Replace &…; entities.
pub fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        match after.find(';').filter(|&j| j <= 10).and_then(|j| entity(&after[..j]).map(|e| (j, e))) {
            Some((j, e)) => {
                out.push_str(&e);
                rest = &after[j + 1..];
            }
            None => {
                out.push('&');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// HTML to Markdown. Scripts and styles are dropped; links keep their words.
pub fn to_markdown(src: &str) -> String {
    let mut out = String::new();
    let mut rest = src;
    let mut hidden = 0usize;
    // where an open ** or * starts, to take back an empty pair
    let (mut bold, mut italic) = (None, None);
    while let Some(lt) = rest.find('<') {
        if hidden == 0 {
            out.push_str(&decode_entities(&collapse(&rest[..lt])));
        }
        let Some(gt) = rest[lt..].find('>') else {
            out.push_str(&rest[lt..]);
            rest = "";
            break;
        };
        let tag = rest[lt + 1..lt + gt].trim().to_ascii_lowercase();
        rest = &rest[lt + gt + 1..];
        let closing = tag.starts_with('/');
        let name: String = tag.trim_start_matches('/').chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
        match name.as_str() {
            "script" | "style" | "head" | "title" => {
                if closing {
                    hidden = hidden.saturating_sub(1)
                } else if !tag.ends_with('/') {
                    hidden += 1
                }
            }
            _ if hidden > 0 => {}
            "b" | "strong" => mark(&mut out, "**", closing, &mut bold),
            "i" | "em" => mark(&mut out, "*", closing, &mut italic),
            // a table's cells, apart
            "td" | "th" if !closing && !out.is_empty() && !out.ends_with('\n') => out.push_str(" | "),
            "br" => out.push('\n'),
            // headings become a bold line, never "## " (our notes use those for verses)
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" if closing => out.push_str("**\n\n"),
            "p" | "div" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "tr" | "blockquote" => {
                if !out.ends_with("\n\n") && !out.is_empty() {
                    out.push_str(if out.ends_with('\n') { "\n" } else { "\n\n" });
                }
                if name.starts_with('h') && !closing {
                    out.push_str("**");
                }
            }
            "li" if !closing => {
                if !out.ends_with('\n') && !out.is_empty() {
                    out.push('\n');
                }
                out.push_str("- ");
            }
            _ => {}
        }
    }
    if hidden == 0 {
        out.push_str(&decode_entities(&collapse(rest)));
    }
    crate::rtf::tidy(&out.replace("****", "").replace("**\u{a0}**", " "))
}

fn mark(out: &mut String, m: &str, closing: bool, at: &mut Option<usize>) {
    match (closing, at.take()) {
        (true, Some(p)) if p == out.len() => out.truncate(p - m.len()),
        (true, None) => {} // closed, but never opened
        (true, _) => out.push_str(m),
        (false, was) => {
            // open already: once is enough
            if was.is_none() {
                out.push_str(m);
            }
            *at = Some(was.unwrap_or(out.len()));
        }
    }
}

/// Runs of white space become one space, as a browser shows them.
fn collapse(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut space = false;
    for c in s.chars() {
        if c.is_whitespace() && c != '\u{a0}' {
            if !space {
                out.push(' ');
            }
            space = true;
        } else {
            out.push(c);
            space = false;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paragraphs_emphasis_and_entities() {
        let html = "<p>Preached 3 March: <b>so loved</b> is <i>how</i>,\n not how much.</p><p>See Numbers 21:8&ndash;9 &amp; John&nbsp;3:14.</p>";
        assert_eq!(to_markdown(html), "Preached 3 March: **so loved** is *how*, not how much.\n\nSee Numbers 21:8–9 & John\u{a0}3:14.");
    }

    #[test]
    fn headings_lists_and_hidden_parts() {
        let html = "<html><head><style>p{}</style></head><body><h2>Grace</h2><ul><li>given</li><li>not earned</li></ul><script>x()</script></body></html>";
        let md = to_markdown(html);
        assert!(md.starts_with("**Grace**"), "{md}");
        assert!(md.contains("- given\n- not earned"), "{md}");
        assert!(!md.contains("x()") && !md.contains("p{}"), "{md}");
        assert!(!md.contains("## "), "never a heading our notes would read as a verse");
    }

    #[test]
    fn entities_and_telling_html_apart() {
        assert_eq!(decode_entities("&#955;&#x3BF; &unknown; a&b"), "λο &unknown; a&b");
        assert!(looks_like_html("<p>x</p>"));
        assert!(!looks_like_html("1 < 2 and 3 > 2"));
    }
}
