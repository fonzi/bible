//! Export a chapter, with your highlights and notes, as Markdown.

use crate::ctx::Ctx;
use bible_sword::Module;

/// "# John 3 (WEB)" then each verse; highlighted verses as ==text== (Obsidian's
/// highlight syntax) with the colour's name, notes as quotes under their verse.
pub fn chapter_markdown(ctx: &Ctx, m: &Module, book: &str, chapter: u16) -> String {
    let notes = ctx.notes().load(book, chapter);
    let cfg = ctx.config.borrow();
    let name = bible_core::Ref::new(book, chapter, 0).book_name();
    let mut out = format!(
        "# {name} {chapter}\n\n*{}* · exported {}\n\n",
        m.description(),
        crate::i18n::date(crate::clock::today(), crate::i18n::Date::Day)
    );
    for (v, _) in m.chapter(book, chapter) {
        let text = m.verse_plain(book, chapter, v).unwrap_or_default();
        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        let mut line = text.to_string();
        let mut colour = None;
        if let Some(id) = notes.highlights.get(&v) {
            colour = cfg.colour(id).map(|c| c.name.clone());
            line = format!("=={line}==");
        } else {
            // part-verse highlights: mark each phrase
            for r in notes.ranges_for(v) {
                if !r.text.is_empty() && line.contains(&r.text) {
                    line = line.replacen(&r.text, &format!("=={}==", r.text), 1);
                    colour = colour.or_else(|| cfg.colour(&r.color).map(|c| c.name.clone()));
                }
            }
        }
        out.push_str(&format!("**{v}** {line}"));
        if let Some(c) = colour {
            out.push_str(&format!(" *({c})*"));
        }
        out.push_str("\n\n");
        if let Some(n) = notes.notes.get(&v) {
            for l in n.lines() {
                out.push_str(&format!("> {l}\n"));
            }
            out.push('\n');
        }
    }
    out
}

/// Save to "<notes>/Exports/John 3 (WEB).md" and offer to open it.
pub fn export_chapter(ctx: &std::rc::Rc<Ctx>, m: &Module, book: &str, chapter: u16) {
    let md = chapter_markdown(ctx, m, book, chapter);
    let name = bible_core::Ref::new(book, chapter, 0).book_name();
    let dir = ctx.config.borrow().notes_dir.join("Exports");
    let path = dir.join(format!("{name} {chapter} ({}).md", m.abbreviation()));
    match std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, md)) {
        Ok(_) => {
            let c = ctx.clone();
            ctx.toast_action(
                &format!("Saved {}", path.file_name().unwrap().to_string_lossy()),
                "Open",
                move || c.launch(&path),
            );
        }
        Err(e) => ctx.toast(&format!("Couldn’t export: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bible_core::notes::{ChapterNotes, RangeHighlight};

    #[test]
    fn a_chapter_exports_with_its_highlights_and_notes() {
        let ctx = crate::testutil::ctx_with_books();
        let Some(m) = ctx.bible() else { return };
        let (yellow, blue) = {
            let c = ctx.config.borrow();
            (c.palette[0].clone(), c.palette[1].clone())
        };
        let first = m.verse_plain("John", 3, 1).unwrap();
        let word = first.split_whitespace().nth(3).unwrap().to_string();
        let mut n = ChapterNotes::default();
        n.highlights.insert(16, yellow.id.clone());
        let at = first.find(&word).unwrap();
        n.ranges.push(RangeHighlight { verse: 1, from: at, to: at + word.len(), color: blue.id.clone(), text: word.clone() });
        n.notes.insert(16, "Love first.\nThen the gift.".into());
        ctx.notes().save("John", 3, &n).unwrap();

        let md = chapter_markdown(&ctx, &m, "John", 3);
        assert!(md.starts_with("# John 3\n\n*"), "{md}");
        assert!(md.contains(&format!("=={word}==")), "a part-verse highlight marks its words");
        assert!(md.contains(&format!("*({})*", blue.name)));
        let v16 = md.lines().find(|l| l.starts_with("**16**")).unwrap();
        assert!(v16.contains("==") && v16.ends_with(&format!("*({})*", yellow.name)), "{v16}");
        assert!(md.contains("> Love first.\n> Then the gift.\n"), "notes as quotes under their verse");

        // and saved under Exports, named for the chapter and the version
        export_chapter(&ctx, &m, "John", 3);
        let dir = ctx.config.borrow().notes_dir.join("Exports");
        let saved = std::fs::read_to_string(dir.join(format!("John 3 ({}).md", m.abbreviation()))).unwrap();
        assert!(saved.contains("> Love first."));
        ctx.notes().save("John", 3, &ChapterNotes::default()).unwrap();
    }
}
