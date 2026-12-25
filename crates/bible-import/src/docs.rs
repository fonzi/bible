//! Sermons and studies kept as documents rather than in a Bible program:
//! Word (.docx), LibreOffice (.odt), RTF, plain text and Markdown. Each
//! becomes a topic note named after its file, in Markdown.

use crate::{Error, Result, TopicNote};
use std::io::Read;
use std::path::{Path, PathBuf};

const KINDS: &[&str] = &["docx", "odt", "rtf", "txt", "md"];

/// Is this a document we can bring over?
pub fn is_document(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| KINDS.contains(&e.to_ascii_lowercase().as_str()))
}

/// The documents in a folder and its folders, `depth` deep, sorted by name.
pub fn list(dir: &Path, depth: usize) -> Vec<PathBuf> {
    let mut out = vec![];
    fn walk(d: &Path, depth: usize, out: &mut Vec<PathBuf>) {
        let Ok(rd) = std::fs::read_dir(d) else { return };
        for e in rd.flatten() {
            let p = e.path();
            let Ok(ft) = e.file_type() else { continue };
            let hidden = p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with('.') || n.starts_with("~$"));
            if hidden || ft.is_symlink() {
                continue;
            }
            if ft.is_dir() && depth > 0 {
                walk(&p, depth - 1, out);
            } else if ft.is_file() && is_document(&p) {
                out.push(p);
            }
        }
    }
    walk(dir, depth, &mut out);
    out.sort();
    out
}

/// One document as a topic note, titled by its file name.
pub fn read(path: &Path) -> Result<TopicNote> {
    let ext = path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).ok_or(Error::Unknown)?;
    let text = match ext.as_str() {
        "docx" => docx(&zip_part(path, "word/document.xml")?),
        "odt" => {
            let styles = odt_styles(&zip_part(path, "content.xml")?);
            odt(&zip_part(path, "content.xml")?, &styles)
        }
        "rtf" => crate::rtf::to_markdown(&String::from_utf8_lossy(&std::fs::read(path)?)),
        "txt" | "md" => crate::rtf::tidy(&String::from_utf8_lossy(&std::fs::read(path)?)),
        _ => return Err(Error::Unknown),
    };
    let title = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Untitled").to_string();
    Ok(TopicNote { title, text })
}

fn zip_part(path: &Path, part: &str) -> Result<String> {
    let f = std::fs::File::open(path)?;
    let mut z = zip::ZipArchive::new(f).map_err(|_| Error::Unknown)?;
    let mut e = z.by_name(part).map_err(|_| Error::Unknown)?;
    let mut s = String::new();
    e.read_to_string(&mut s)?;
    Ok(s)
}

/// The tags of an XML document, in order, with the text between them.
fn xml_events(xml: &str) -> Vec<(bool, String)> {
    // (is_tag, content): a tag's inside, or decoded text
    let mut out = vec![];
    let mut rest = xml;
    while let Some(lt) = rest.find('<') {
        if lt > 0 {
            out.push((false, crate::html::decode_entities(&rest[..lt])));
        }
        let Some(gt) = rest[lt..].find('>') else { break };
        out.push((true, rest[lt + 1..lt + gt].to_string()));
        rest = &rest[lt + gt + 1..];
    }
    out
}

fn tag_name(t: &str) -> &str {
    t.trim_start_matches('/').split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or("")
}

/// The value of attribute `name` in a tag ("w:val=\"0\"").
fn attr<'a>(t: &'a str, name: &str) -> Option<&'a str> {
    let i = t.find(&format!("{name}=\""))? + name.len() + 2;
    t[i..].split('"').next()
}

fn off(t: &str) -> bool {
    matches!(attr(t, "w:val"), Some("0") | Some("false") | Some("none"))
}

/// Word's document.xml: paragraphs, bold and italic runs, headings as bold lines.
fn docx(xml: &str) -> String {
    let mut out = String::new();
    let (mut b, mut i, mut heading) = (false, false, false);
    let mut in_text = false;
    for (is_tag, s) in xml_events(xml) {
        if !is_tag {
            if in_text && !s.is_empty() {
                let (ob, oi) = (b || heading, i);
                out.push_str(&format!("{}{}{}{}{}", if ob { "**" } else { "" }, if oi { "*" } else { "" }, s, if oi { "*" } else { "" }, if ob { "**" } else { "" }));
            }
            continue;
        }
        let closing = s.starts_with('/');
        match tag_name(&s) {
            "w:p" if closing => {
                out.push_str("\n\n");
                heading = false;
            }
            "w:p" => heading = false,
            "w:pStyle" => heading = attr(&s, "w:val").is_some_and(|v| v.to_ascii_lowercase().starts_with("heading") || v.eq_ignore_ascii_case("title")),
            "w:r" if !closing => {
                b = false;
                i = false;
            }
            "w:b" if !closing => b = !off(&s),
            "w:i" if !closing => i = !off(&s),
            "w:t" => in_text = !closing && !s.ends_with('/'),
            "w:tab" => out.push('\t'),
            "w:br" | "w:cr" => out.push('\n'),
            _ => {}
        }
    }
    crate::rtf::tidy(&out.replace("****", ""))
}

/// LibreOffice's automatic styles: which are bold, which italic.
fn odt_styles(xml: &str) -> Vec<(String, bool, bool)> {
    let mut out = vec![];
    let mut cur: Option<String> = None;
    for (is_tag, s) in xml_events(xml) {
        if !is_tag {
            continue;
        }
        match tag_name(&s) {
            "style:style" if !s.starts_with('/') => cur = attr(&s, "style:name").map(str::to_string),
            "style:text-properties" => {
                if let Some(n) = &cur {
                    let b = attr(&s, "fo:font-weight").is_some_and(|w| w == "bold" || w.parse::<u32>().is_ok_and(|n| n >= 600));
                    let i = attr(&s, "fo:font-style") == Some("italic");
                    if b || i {
                        out.push((n.clone(), b, i));
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// LibreOffice's content.xml: paragraphs, headings, bold and italic spans.
fn odt(xml: &str, styles: &[(String, bool, bool)]) -> String {
    let mut out = String::new();
    let mut stack: Vec<(bool, bool)> = vec![(false, false)];
    let mut in_body = false;
    for (is_tag, s) in xml_events(xml) {
        if !is_tag {
            if in_body && !s.trim().is_empty() || (in_body && !s.is_empty() && !out.ends_with('\n')) {
                let (b, i) = *stack.last().unwrap();
                out.push_str(&format!("{}{}{}{}{}", if b { "**" } else { "" }, if i { "*" } else { "" }, s, if i { "*" } else { "" }, if b { "**" } else { "" }));
            }
            continue;
        }
        let closing = s.starts_with('/');
        let selfclosing = s.ends_with('/');
        let style = |s: &str| {
            let n = attr(s, "text:style-name").unwrap_or("");
            styles.iter().find(|(x, _, _)| x == n).map(|(_, b, i)| (*b, *i)).unwrap_or((false, false))
        };
        match tag_name(&s) {
            "office:text" => in_body = !closing,
            "text:p" | "text:h" if closing => {
                stack.pop();
                out.push_str("\n\n");
            }
            "text:p" if !selfclosing => {
                let (pb, pi) = *stack.last().unwrap();
                let (b, i) = style(&s);
                stack.push((pb || b, pi || i));
            }
            "text:h" if !selfclosing => stack.push((true, false)),
            "text:span" if closing => {
                stack.pop();
            }
            "text:span" if !selfclosing => {
                let (pb, pi) = *stack.last().unwrap();
                let (b, i) = style(&s);
                stack.push((pb || b, pi || i));
            }
            "text:s" => out.push(' '),
            "text:tab" => out.push('\t'),
            "text:line-break" => out.push('\n'),
            _ => {}
        }
        if stack.is_empty() {
            stack.push((false, false));
        }
    }
    crate::rtf::tidy(&out.replace("****", ""))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn zipped(path: &Path, part: &str, xml: &str) {
        let f = std::fs::File::create(path).unwrap();
        let mut z = zip::ZipWriter::new(f);
        z.start_file(part, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(xml.as_bytes()).unwrap();
        z.finish().unwrap();
    }

    #[test]
    fn a_word_sermon() {
        let d = crate::tests_scratch("docx");
        let p = d.join("2024-03-03 John 3.docx");
        zipped(&p, "word/document.xml", r#"<?xml version="1.0"?><w:document><w:body>
            <w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>So loved</w:t></w:r></w:p>
            <w:p><w:r><w:t xml:space="preserve">God </w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>so</w:t></w:r><w:r><w:t xml:space="preserve"> loved: </w:t></w:r><w:r><w:rPr><w:i/><w:b w:val="0"/></w:rPr><w:t>how</w:t></w:r><w:r><w:t>, John 3:16 &amp; 1 John 4:9.</w:t></w:r></w:p>
            </w:body></w:document>"#);
        let n = read(&p).unwrap();
        assert_eq!(n.title, "2024-03-03 John 3");
        assert_eq!(n.text, "**So loved**\n\nGod **so** loved: *how*, John 3:16 & 1 John 4:9.");
    }

    #[test]
    fn a_libreoffice_sermon() {
        let d = crate::tests_scratch("odt");
        let p = d.join("Advent.odt");
        zipped(&p, "content.xml", r#"<?xml version="1.0"?><office:document-content><office:automatic-styles>
            <style:style style:name="T1" style:family="text"><style:text-properties fo:font-weight="bold"/></style:style>
            <style:style style:name="T2" style:family="text"><style:text-properties fo:font-style="italic"/></style:style>
            </office:automatic-styles><office:body><office:text>
            <text:h text:outline-level="1">Waiting well</text:h>
            <text:p>They that <text:span text:style-name="T1">wait</text:span> upon the LORD,<text:s/><text:span text:style-name="T2">Isaiah 40:31</text:span>.</text:p>
            </office:text></office:body></office:document-content>"#);
        let n = read(&p).unwrap();
        assert_eq!(n.title, "Advent");
        assert_eq!(n.text, "**Waiting well**\n\nThey that **wait** upon the LORD, *Isaiah 40:31*.");
    }

    #[test]
    fn rtf_text_and_markdown_sermons_and_finding_them() {
        let d = crate::tests_scratch("docs");
        std::fs::write(d.join("Easter.rtf"), r"{\rtf1\ansi He is {\b risen}.\par}").unwrap();
        std::fs::write(d.join("Notes.txt"), "Plain words.\n").unwrap();
        std::fs::create_dir_all(d.join("2023")).unwrap();
        std::fs::write(d.join("2023/Pentecost.md"), "# Pentecost\n\nActs 2.\n").unwrap();
        std::fs::write(d.join("~$Easter.docx"), "Word's lock file").unwrap();
        std::fs::write(d.join("photo.jpg"), "not a sermon").unwrap();
        let found = list(&d, 2);
        let names: Vec<_> = found.iter().map(|p| p.file_name().unwrap().to_str().unwrap()).collect();
        assert_eq!(names, ["Pentecost.md", "Easter.rtf", "Notes.txt"]);
        assert_eq!(read(&d.join("Easter.rtf")).unwrap().text, "He is **risen**.");
        assert_eq!(read(&d.join("Notes.txt")).unwrap().text, "Plain words.");
        assert!(matches!(read(&d.join("photo.jpg")), Err(Error::Unknown)));
        assert!(matches!(read(&d.join("~$Easter.docx")), Err(Error::Unknown)), "not a real Word file");
    }
}
