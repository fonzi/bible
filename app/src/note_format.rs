//! Formatting notes without knowing Markdown: a bar of Bold, Italic,
//! Underline, a size, a list, a quote and "Link a verse" above a note
//! editor, and the editor showing the formatting as you type, with the
//! Markdown marks faded (or hidden, but for the line you're on). The notes
//! stay plain Markdown, so Obsidian reads them the same.
//!
//! The editing itself (wrapping a selection, setting a line's size) is
//! plain text in, plain text out, so it's tested without GTK.

use gtk::prelude::*;
use std::rc::Rc;

/// A line's size: Markdown heading marks. Never "## ", which marks a verse
/// in the chapter files.
pub const SIZES: [(&str, &str); 3] = [("Normal", ""), ("Large", "#### "), ("Larger", "### ")];

/// The marks for bold, italic and underline.
pub const BOLD: (&str, &str) = ("**", "**");
pub const ITALIC: (&str, &str) = ("*", "*");
pub const UNDERLINE: (&str, &str) = ("<u>", "</u>");

fn chars(s: &str) -> Vec<char> {
    s.chars().collect()
}

fn string(c: &[char]) -> String {
    c.iter().collect()
}

/// Wrap the selection (character offsets start..end) in `open`/`close`, or
/// take them off if it's wrapped already (the marks inside the selection or
/// just outside it). With nothing selected, the marks go in with the cursor
/// between them. Returns the new text and selection.
pub fn toggle_wrap(text: &str, start: usize, end: usize, open: &str, close: &str) -> (String, usize, usize) {
    let t = chars(text);
    let (start, end) = (start.min(end).min(t.len()), end.max(start).min(t.len()));
    let (o, c) = (chars(open), chars(close));
    let sel = &t[start..end];
    // Markdown's marks work within a line, so each line gets its own
    if sel.contains(&'\n') {
        let words = |l: &str| {
            let mark = ["#### ", "### ", "- ", "> "].iter().find(|m| l.starts_with(**m)).map_or(0, |m| m.len());
            l.split_at(mark).0.len()
        };
        let sel = string(sel);
        let lines: Vec<&str> = sel.split('\n').collect();
        let on = |l: &str| whole(&chars(&l[words(l)..]), open, close);
        let all = lines.iter().filter(|l| !l[words(l)..].trim().is_empty()).all(|l| on(l));
        let new: Vec<String> = lines
            .iter()
            .map(|l| {
                let (mark, rest) = l.split_at(words(l));
                if rest.trim().is_empty() || on(l) != all {
                    return l.to_string();
                }
                format!("{mark}{}", toggle_wrap(rest, 0, rest.chars().count(), open, close).0)
            })
            .collect();
        let new = new.join("\n");
        let n = new.chars().count();
        return (format!("{}{new}{}", string(&t[..start]), string(&t[end..])), start, start + n);
    }
    // "**so**" selected whole
    if whole(sel, open, close) {
        let inner = &sel[o.len()..sel.len() - c.len()];
        let mut out = t[..start].to_vec();
        out.extend_from_slice(inner);
        out.extend_from_slice(&t[end..]);
        return (string(&out), start, start + inner.len());
    }
    // "so" selected inside "**so**"
    let before = start >= o.len() && t[start - o.len()..start] == o[..];
    let after = end + c.len() <= t.len() && t[end..end + c.len()] == c[..];
    // a single * next to ** is part of bold, not italic
    let italic_in_bold = open == "*" && before && start >= 2 && t[start - 2] == '*' && !(start >= 3 && t[start - 3] == '*');
    if before && after && !italic_in_bold {
        let mut out = t[..start - o.len()].to_vec();
        out.extend_from_slice(sel);
        out.extend_from_slice(&t[end + c.len()..]);
        let s = start - o.len();
        return (string(&out), s, s + sel.len());
    }
    // parts of it have the marks already ("*a* and *b*"): one pair for it all
    let sel = without_marks(sel, open, close);
    let mut out = t[..start].to_vec();
    out.extend_from_slice(&o);
    out.extend_from_slice(&sel);
    out.extend_from_slice(&c);
    out.extend_from_slice(&t[end..]);
    (string(&out), start + o.len(), start + o.len() + sel.len())
}

/// The style a pair of marks gives.
fn style_of(open: &str) -> Style {
    match open {
        "**" => Style::Bold,
        "*" => Style::Italic,
        _ => Style::Underline,
    }
}

/// Whether the text is one pair of marks around the rest, not two pairs.
fn whole(sel: &[char], open: &str, close: &str) -> bool {
    let (o, c) = (chars(open), chars(close));
    if sel.len() < o.len() + c.len() || !sel.starts_with(&o) || !sel.ends_with(&c) {
        return false;
    }
    // a single * that is part of ** is bold's
    if open == "*" && sel.starts_with(&['*', '*']) && !sel.starts_with(&['*', '*', '*']) {
        return false;
    }
    let inner = &sel[o.len()..sel.len() - c.len()];
    if open == "*" {
        // the stars left inside are bold's, in twos
        return inner.split(|c| *c != '*').all(|run| run.is_empty() || run.len() == 2);
    }
    let inner = string(inner);
    !inner.contains(open) && !inner.contains(close)
}

/// The text without this pair of marks, where they are marks.
fn without_marks(sel: &[char], open: &str, close: &str) -> Vec<char> {
    let (o, c) = (open.chars().count(), close.chars().count());
    let mut drop = vec![false; sel.len()];
    for (s, a, b) in spans(&string(sel)) {
        if s == style_of(open) {
            drop[a - o..a].fill(true);
            drop[b..b + c].fill(true);
        }
    }
    sel.iter().zip(drop).filter(|(_, d)| !d).map(|(ch, _)| *ch).collect()
}

/// The lines (as char ranges of their starts) that the selection touches.
fn line_starts(t: &[char], start: usize, end: usize) -> Vec<usize> {
    let mut s = start.min(t.len());
    while s > 0 && t[s - 1] != '\n' {
        s -= 1;
    }
    let mut out = vec![s];
    for (i, &ch) in t.iter().enumerate().take(end.min(t.len())).skip(s) {
        if ch == '\n' && i + 1 < end.max(start + 1) {
            out.push(i + 1);
        }
    }
    out
}

/// The size mark a line starts with ("", "#### " or "### ").
fn size_mark(line: &[char]) -> &'static str {
    let s = string(&line[..line.len().min(5)]);
    if s.starts_with("#### ") {
        "#### "
    } else if s.starts_with("### ") {
        "### "
    } else {
        ""
    }
}

/// Give every line the selection touches the size `mark` (from [`SIZES`]).
pub fn set_size(text: &str, start: usize, end: usize, mark: &str) -> (String, usize, usize) {
    set_prefix(text, start, end, |line| {
        let old = size_mark(line);
        (old.chars().count(), mark.to_string())
    })
}

/// Turn every line the selection touches into a list item or a quote
/// (`mark` "- " or "> "), or back if they all are.
pub fn toggle_lines(text: &str, start: usize, end: usize, mark: &str) -> (String, usize, usize) {
    let t = chars(text);
    let m = chars(mark);
    let all = line_starts(&t, start, end).iter().all(|&s| t[s..].starts_with(&m));
    set_prefix(text, start, end, |line| if all { (m.len(), String::new()) } else if line.starts_with(&m) { (m.len(), mark.to_string()) } else { (0, mark.to_string()) })
}

/// Replace each touched line's first `n` characters with `with`, as `f`
/// decides from the line; keep the selection on the same words.
fn set_prefix(text: &str, start: usize, end: usize, f: impl Fn(&[char]) -> (usize, String)) -> (String, usize, usize) {
    let t = chars(text);
    let starts = line_starts(&t, start, end);
    let mut out = vec![];
    let (mut ns, mut ne) = (start as isize, end as isize);
    let mut last = 0;
    for &s in &starts {
        out.extend_from_slice(&t[last..s]);
        let line_end = t[s..].iter().position(|&c| c == '\n').map(|p| s + p).unwrap_or(t.len());
        let (cut, with) = f(&t[s..line_end]);
        let with = chars(&with);
        out.extend_from_slice(&with);
        let delta = with.len() as isize - cut as isize;
        if (s as isize) <= start as isize {
            ns += delta;
        }
        ne += delta;
        last = s + cut;
    }
    out.extend_from_slice(&t[last..]);
    let len = out.len() as isize;
    let first = starts[0] as isize;
    let ns = ns.clamp(first.min(len), len);
    (string(&out), ns as usize, ne.clamp(ns, len) as usize)
}

/// The size of the line the cursor is on, by its name in [`SIZES`].
pub fn size_at(text: &str, at: usize) -> &'static str {
    let t = chars(text);
    let s = line_starts(&t, at, at)[0];
    let mark = size_mark(&t[s..]);
    SIZES.iter().find(|(_, m)| *m == mark).map(|(n, _)| *n).unwrap_or("Normal")
}

/// What to show how: character ranges of the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Bold,
    Italic,
    Underline,
    /// a Markdown mark, faded or hidden
    Mark,
    Larger,
    Large,
    /// a verse's heading in a chapter file ("## 3:16")
    Verse,
    Quote,
}

/// The styles in a note, as (style, start, end) in characters.
pub fn spans(text: &str) -> Vec<(Style, usize, usize)> {
    let t = chars(text);
    let mut out = vec![];
    // line by line: sizes, verse headings, quotes, list marks, front matter
    let mut i = 0;
    let mut in_front = false;
    let mut line_no = 0;
    while i <= t.len() {
        let e = t[i..].iter().position(|&c| c == '\n').map(|p| i + p).unwrap_or(t.len());
        let line = &t[i..e];
        let s = string(line);
        // front matter only if it ends: a note can start with a rule
        if line_no == 0 && s == "---" && text.split('\n').skip(1).any(|l| l == "---") {
            in_front = true;
        }
        if in_front {
            out.push((Style::Mark, i, e));
            if line_no > 0 && s == "---" {
                in_front = false;
            }
        } else if s.starts_with("### ") {
            out.push((Style::Mark, i, i + 4));
            out.push((Style::Larger, i + 4, e));
        } else if s.starts_with("#### ") {
            out.push((Style::Mark, i, i + 5));
            out.push((Style::Large, i + 5, e));
        } else if s.starts_with("## ") {
            out.push((Style::Mark, i, i + 3));
            out.push((Style::Verse, i + 3, e));
        } else if s.starts_with("> ") {
            out.push((Style::Mark, i, i + 2));
            out.push((Style::Quote, i + 2, e));
        }
        line_no += 1;
        if e >= t.len() {
            break;
        }
        i = e + 1;
    }
    // inline: **bold**, *italic*, <u>underline</u>, on one line each
    let mut i = 0;
    while i < t.len() {
        let rest = &t[i..];
        let find = |open: &[char], close: &[char], from: usize| -> Option<usize> {
            let mut j = from;
            while j + close.len() <= t.len() {
                if t[j] == '\n' {
                    return None;
                }
                if t[j..j + close.len()] == *close && j > from && !(open == ['*'] && t.get(j + 1) == Some(&'*')) {
                    return Some(j);
                }
                j += 1;
            }
            None
        };
        if rest.starts_with(&['*', '*']) {
            if let Some(j) = find(&['*', '*'], &['*', '*'], i + 2) {
                out.push((Style::Mark, i, i + 2));
                out.push((Style::Bold, i + 2, j));
                out.push((Style::Mark, j, j + 2));
                i = j + 2;
                continue;
            }
        } else if rest.starts_with(&['*']) && rest.get(1).is_some_and(|c| !c.is_whitespace()) {
            if let Some(j) = find(&['*'], &['*'], i + 1) {
                out.push((Style::Mark, i, i + 1));
                out.push((Style::Italic, i + 1, j));
                out.push((Style::Mark, j, j + 1));
                i = j + 1;
                continue;
            }
        } else if rest.starts_with(&['<', 'u', '>']) {
            if let Some(j) = find(&['<', 'u', '>'], &['<', '/', 'u', '>'], i + 3) {
                out.push((Style::Mark, i, i + 3));
                out.push((Style::Underline, i + 3, j));
                out.push((Style::Mark, j, j + 4));
                i = j + 4;
                continue;
            }
        }
        i += 1;
    }
    out
}

/// A note to read: its formatting as Pango markup without the marks, and the
/// verses it names as links, whether or not they were written as links.
pub fn markup(note: &str) -> String {
    #[derive(Clone, Default, PartialEq)]
    struct Look {
        gone: bool,
        bold: bool,
        italic: bool,
        under: bool,
        size: Option<&'static str>,
        link: Option<usize>,
    }
    let t = chars(note);
    let mut look = vec![Look::default(); t.len()];
    for (style, a, b) in spans(note) {
        for l in &mut look[a..b] {
            match style {
                Style::Mark => l.gone = true,
                Style::Bold => l.bold = true,
                Style::Italic | Style::Quote => l.italic = true,
                Style::Underline => l.under = true,
                Style::Larger | Style::Verse => l.size = Some("x-large"),
                Style::Large => l.size = Some("large"),
            }
        }
    }
    // "[John 3](bible://John.3)"
    let mut links: Vec<String> = vec![];
    let mut i = 0;
    while let Some(a) = t[i.min(t.len())..].iter().position(|c| *c == '[').map(|p| p + i) {
        i = a + 1;
        let line = t[a..].iter().position(|c| *c == '\n').map_or(t.len(), |p| p + a);
        let Some(m) = (a + 1..line.saturating_sub(1)).find(|k| t[*k] == ']' && t[*k + 1] == '(') else { continue };
        let Some(z) = (m + 2..line).find(|k| t[*k] == ')') else { continue };
        // "[see [Rom 5:8](bible://…)]": the inside only
        if t[a + 1..m].contains(&'[') || m == a + 1 {
            continue;
        }
        links.push(string(&t[m + 2..z]));
        look[a].gone = true;
        look[a + 1..m].iter_mut().for_each(|l| l.link = Some(links.len() - 1));
        look[m..=z].iter_mut().for_each(|l| (l.gone, l.link) = (true, Some(links.len() - 1)));
        i = z + 1;
    }
    for f in bible_core::refs::find_refs(note) {
        let (a, b) = (note[..f.start].chars().count(), note[..f.end].chars().count());
        if look[a..b].iter().all(|l| l.link.is_none() && !l.gone) {
            links.push(f.r.uri());
            look[a..b].iter_mut().for_each(|l| l.link = Some(links.len() - 1));
        }
    }
    let mut out = String::new();
    let mut i = 0;
    while i < t.len() {
        let j = (i..t.len()).find(|k| look[*k] != look[i]).unwrap_or(t.len());
        let l = &look[i];
        if !l.gone {
            let mut s = gtk::glib::markup_escape_text(&string(&t[i..j])).to_string();
            for (on, tag) in [(l.under, "u"), (l.italic, "i"), (l.bold, "b")] {
                if on {
                    s = format!("<{tag}>{s}</{tag}>");
                }
            }
            if let Some(size) = l.size {
                s = format!("<span size=\"{size}\" weight=\"bold\">{s}</span>");
            }
            if let Some(n) = l.link {
                s = format!("<a href=\"{}\">{s}</a>", gtk::glib::markup_escape_text(&links[n]));
            }
            out.push_str(&s);
        }
        i = j;
    }
    out
}

/// The tags an editor's buffer needs, made once.
fn ensure_tags(buf: &gtk::TextBuffer) {
    let table = buf.tag_table();
    if table.lookup("nf-bold").is_some() {
        return;
    }
    let tag = |name: &str| gtk::TextTag::new(Some(name));
    let b = tag("nf-bold");
    b.set_weight(700);
    let i = tag("nf-italic");
    i.set_style(gtk::pango::Style::Italic);
    let u = tag("nf-underline");
    u.set_underline(gtk::pango::Underline::Single);
    let m = tag("nf-mark");
    m.set_foreground_rgba(Some(&gtk::gdk::RGBA::new(0.46, 0.46, 0.46, 1.0)));
    let h = tag("nf-hidden");
    h.set_invisible(true);
    let l1 = tag("nf-larger");
    l1.set_scale(1.3);
    l1.set_weight(700);
    let l2 = tag("nf-large");
    l2.set_scale(1.15);
    l2.set_weight(700);
    let v = tag("nf-verse");
    v.set_scale(1.2);
    v.set_weight(700);
    v.set_foreground_rgba(Some(&gtk::gdk::RGBA::new(0.37, 0.37, 0.37, 1.0)));
    let q = tag("nf-quote");
    q.set_left_margin(14);
    q.set_style(gtk::pango::Style::Italic);
    for t in [b, i, u, m, h, l1, l2, v, q] {
        table.add(&t);
    }
}

/// Everything in an editor, the hidden marks too: what to save or measure.
/// (`text()` without hidden characters leaves the hidden marks out.)
pub fn all_text(buf: &gtk::TextBuffer) -> String {
    let (s, e) = buf.bounds();
    buf.text(&s, &e, true).to_string()
}

/// Style the editor's text from its Markdown. With `marks` false, the marks
/// are hidden except on the line the cursor is on, so they can still be edited.
pub fn restyle(view: &gtk::TextView, marks: bool) {
    let buf = view.buffer();
    ensure_tags(&buf);
    let (s, e) = buf.bounds();
    for n in ["nf-bold", "nf-italic", "nf-underline", "nf-mark", "nf-hidden", "nf-larger", "nf-large", "nf-verse", "nf-quote"] {
        buf.remove_tag_by_name(n, &s, &e);
    }
    let text = all_text(&buf);
    let cursor = buf.iter_at_mark(&buf.get_insert());
    let (cl0, cl1) = {
        let mut a = cursor;
        a.set_line_offset(0);
        let mut b = cursor;
        if !b.ends_line() {
            b.forward_to_line_end();
        }
        (a.offset() as usize, b.offset() as usize)
    };
    for (style, a, b) in spans(&text) {
        let name = match style {
            Style::Bold => "nf-bold",
            Style::Italic => "nf-italic",
            Style::Underline => "nf-underline",
            Style::Mark => {
                if marks || (a >= cl0 && b <= cl1) {
                    "nf-mark"
                } else {
                    "nf-hidden"
                }
            }
            Style::Larger => "nf-larger",
            Style::Large => "nf-large",
            Style::Verse => "nf-verse",
            Style::Quote => "nf-quote",
        };
        buf.apply_tag_by_name(name, &buf.iter_at_offset(a as i32), &buf.iter_at_offset(b as i32));
    }
}

/// Apply an edit to the selection: run `f` on the text and selection, and
/// put the result back as one undoable step.
fn edit(view: &gtk::TextView, f: impl Fn(&str, usize, usize) -> (String, usize, usize)) {
    let buf = view.buffer();
    let (a, b) = buf.selection_bounds().unwrap_or_else(|| {
        let i = buf.iter_at_mark(&buf.get_insert());
        (i, i)
    });
    let text = all_text(&buf);
    let (new, ns, ne) = f(&text, a.offset() as usize, b.offset() as usize);
    if new == text {
        return;
    }
    // replace only what changed, so it's one step to undo
    let (o, n): (Vec<char>, Vec<char>) = (text.chars().collect(), new.chars().collect());
    let pre = o.iter().zip(&n).take_while(|(a, b)| a == b).count();
    let suf = o[pre..].iter().rev().zip(n[pre..].iter().rev()).take_while(|(a, b)| a == b).count();
    buf.begin_user_action();
    let (mut d0, mut d1) = (buf.iter_at_offset(pre as i32), buf.iter_at_offset((o.len() - suf) as i32));
    buf.delete(&mut d0, &mut d1);
    let mut at = buf.iter_at_offset(pre as i32);
    buf.insert(&mut at, &string(&n[pre..n.len() - suf]));
    buf.end_user_action();
    buf.select_range(&buf.iter_at_offset(ns as i32), &buf.iter_at_offset(ne as i32));
    view.grab_focus();
}

/// Bold, italic or underline the selection (or take it off).
pub fn wrap(view: &gtk::TextView, marks: (&'static str, &'static str)) {
    edit(view, |t, s, e| toggle_wrap(t, s, e, marks.0, marks.1));
}

/// The bar and the editor's styling, for one note editor.
pub struct Bar {
    /// what to put in a page: the bar, which scrolls sideways when the
    /// page is too narrow for it, rather than widening the page
    pub outer: gtk::ScrolledWindow,
    pub size: gtk::MenuButton,
    view: gtk::TextView,
    marks: Rc<std::cell::Cell<bool>>,
}

fn button(icon: Option<&str>, label: &str, tip: &str) -> gtk::Button {
    let b = match icon {
        Some(i) => gtk::Button::from_icon_name(i),
        None => gtk::Button::with_label(label),
    };
    b.add_css_class("flat");
    b.set_tooltip_text(Some(&crate::i18n::t(tip)));
    b.update_property(&[gtk::accessible::Property::Label(&crate::i18n::t(tip))]);
    b
}

impl Bar {
    /// A formatting bar for `view`. `marks` is whether the Markdown marks show.
    pub fn new(view: &gtk::TextView, marks: bool) -> Rc<Bar> {
        let root = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        root.add_css_class("note-format-bar");
        root.set_widget_name("note-format-bar");
        root.update_property(&[gtk::accessible::Property::Label(&crate::i18n::t("Formatting"))]);
        let bold = button(Some("format-text-bold-symbolic"), "B", "Bold (Ctrl+B)");
        bold.set_widget_name("note-bold");
        let italic = button(Some("format-text-italic-symbolic"), "I", "Italic (Ctrl+I)");
        italic.set_widget_name("note-italic");
        let under = button(Some("format-text-underline-symbolic"), "U", "Underline (Ctrl+U)");
        under.set_widget_name("note-underline");
        let size = gtk::MenuButton::builder().label(crate::i18n::t("Normal").as_str()).tooltip_text(crate::i18n::t("Size").as_str()).build();
        size.add_css_class("flat");
        size.set_widget_name("note-size");
        let sizes = gtk::Box::new(gtk::Orientation::Vertical, 2);
        let pop = gtk::Popover::new();
        pop.set_child(Some(&sizes));
        size.set_popover(Some(&pop));
        let list = button(Some("view-list-bullet-symbolic"), "•", "List");
        list.set_widget_name("note-list");
        let quote = button(Some("format-indent-more-symbolic"), "❝", "Quote");
        quote.set_widget_name("note-quote");
        let link = gtk::MenuButton::builder().icon_name("insert-link-symbolic").tooltip_text(crate::i18n::t("Link a verse").as_str()).build();
        link.add_css_class("flat");
        link.set_widget_name("note-link");
        let sep = || gtk::Separator::new(gtk::Orientation::Vertical);
        root.append(&bold);
        root.append(&italic);
        root.append(&under);
        root.append(&sep());
        root.append(&size);
        root.append(&sep());
        root.append(&list);
        root.append(&quote);
        root.append(&link);
        let outer = gtk::ScrolledWindow::builder().child(&root).hscrollbar_policy(gtk::PolicyType::External).vscrollbar_policy(gtk::PolicyType::Never).propagate_natural_width(true).propagate_natural_height(true).build();
        let bar = Rc::new(Bar { outer, size: size.clone(), view: view.clone(), marks: Rc::new(std::cell::Cell::new(marks)) });

        let v = view.clone();
        bold.connect_clicked(move |_| wrap(&v, BOLD));
        let v = view.clone();
        italic.connect_clicked(move |_| wrap(&v, ITALIC));
        let v = view.clone();
        under.connect_clicked(move |_| wrap(&v, UNDERLINE));
        let v = view.clone();
        list.connect_clicked(move |_| edit(&v, |t, s, e| toggle_lines(t, s, e, "- ")));
        let v = view.clone();
        quote.connect_clicked(move |_| edit(&v, |t, s, e| toggle_lines(t, s, e, "> ")));
        for (name, mark) in SIZES {
            let b = gtk::Button::with_label(&crate::i18n::t(name));
            b.add_css_class("flat");
            b.set_widget_name(&format!("note-size-{}", name.to_lowercase()));
            let v = view.clone();
            let p = pop.clone();
            b.connect_clicked(move |_| {
                p.popdown();
                edit(&v, |t, s, e| set_size(t, s, e, mark));
            });
            sizes.append(&b);
        }
        // Link a verse: type it, and it goes in as a reference the notes link
        let entry = gtk::Entry::builder().placeholder_text(crate::i18n::t("A verse, like John 3:16").as_str()).width_chars(22).build();
        entry.set_widget_name("note-link-entry");
        let lp = gtk::Popover::new();
        lp.set_child(Some(&entry));
        link.set_popover(Some(&lp));
        let v = view.clone();
        let p = lp.clone();
        entry.connect_activate(move |e| {
            if let Some(r) = link_text(&e.text()) {
                let buf = v.buffer();
                buf.insert_at_cursor(&r);
                e.set_text("");
                p.popdown();
                v.grab_focus();
            } else {
                e.add_css_class("error");
            }
        });
        // keys
        let keys = gtk::EventControllerKey::new();
        let v = view.clone();
        keys.connect_key_pressed(move |_, key, _, mods| {
            if !mods.contains(gtk::gdk::ModifierType::CONTROL_MASK) {
                return gtk::glib::Propagation::Proceed;
            }
            let m = match key.to_lower() {
                gtk::gdk::Key::b => BOLD,
                gtk::gdk::Key::i => ITALIC,
                gtk::gdk::Key::u => UNDERLINE,
                _ => return gtk::glib::Propagation::Proceed,
            };
            wrap(&v, m);
            gtk::glib::Propagation::Stop
        });
        view.add_controller(keys);
        // restyle as the text and the cursor move
        let w = Rc::downgrade(&bar);
        view.buffer().connect_changed(move |_| {
            if let Some(b) = w.upgrade() {
                b.refresh();
            }
        });
        let w = Rc::downgrade(&bar);
        view.buffer().connect_cursor_position_notify(move |_| {
            if let Some(b) = w.upgrade() {
                b.refresh();
            }
        });
        bar.refresh();
        bar
    }

    /// Show or hide the Markdown marks.
    pub fn set_marks(&self, on: bool) {
        self.marks.set(on);
        self.refresh();
    }

    fn refresh(&self) {
        restyle(&self.view, self.marks.get());
        let buf = self.view.buffer();
        let at = buf.iter_at_mark(&buf.get_insert()).offset() as usize;
        self.size.set_label(&crate::i18n::t(size_at(&all_text(&buf), at)));
    }
}

/// A verse typed by the person, as the reference to put in a note
/// ("jn 3 16" → "John 3:16"); None if it isn't one.
pub fn link_text(typed: &str) -> Option<String> {
    let typed = typed.trim();
    bible_core::refs::parse(typed).map(|r| r.to_string()).or_else(|| bible_core::refs::find_refs(typed).into_iter().next().map(|f| f.r.to_string()))
}

/// A note's words on one line, without its links and marks, to quote.
pub fn plain_words(note: &str) -> String {
    let t = bible_core::notes::unlink(note).replace("<u>", "").replace("</u>", "");
    let line = |l: &str| l.trim().trim_start_matches(['#', '>']).trim_start_matches("- ").trim().replace("**", "").replace("==", "");
    let t = t.lines().map(line).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
    // a single * is italics only in pairs
    if t.matches('*').count() % 2 == 0 { t.replace('*', "") } else { t }
}

/// "Show in Files": the file manager opens with this file selected.
pub fn show_in_files(path: &std::path::Path, parent: Option<&gtk::Window>) {
    let f = gtk::gio::File::for_path(path);
    let launcher = gtk::FileLauncher::new(Some(&f));
    let (w, folder) = (parent.cloned(), path.parent().map(|p| p.display().to_string()).unwrap_or_default());
    launcher.open_containing_folder(parent, gtk::gio::Cancellable::NONE, move |r| {
        // no file manager answered: at least say where it is
        if r.is_err() {
            use adw::prelude::*;
            let d = adw::AlertDialog::new(Some(&crate::i18n::t("Files didn’t open")), Some(&format!("{} {folder}", crate::i18n::t("The file is in"))));
            d.add_response("ok", &crate::i18n::t("OK"));
            d.present(w.as_ref());
        }
    });
}

/// "Show in Files" as an icon, for a header bar.
pub fn show_in_files_icon() -> gtk::Button {
    let b = gtk::Button::from_icon_name("folder-open-symbolic");
    b.set_tooltip_text(Some(&crate::i18n::t("Show in Files")));
    b.update_property(&[gtk::accessible::Property::Label(&crate::i18n::t("Show in Files"))]);
    b.set_widget_name("note-show-in-files");
    b
}

/// The "Show in Files" button.
pub fn show_in_files_button() -> gtk::Button {
    let b = gtk::Button::new();
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    row.append(&gtk::Image::from_icon_name("folder-open-symbolic"));
    row.append(&gtk::Label::new(Some(&crate::i18n::t("Show in Files"))));
    b.set_child(Some(&row));
    b.set_tooltip_text(Some(&crate::i18n::t("Show the file in Files")));
    b.set_widget_name("note-show-in-files");
    b.set_valign(gtk::Align::Center);
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_is_quoted_without_its_marks() {
        assert_eq!(plain_words("**Lifted up**: *look* ([Num 21:8](bible://Num.21.8))\n\n- and <u>live</u>"), "Lifted up: look (Num 21:8) and live");
        assert_eq!(plain_words("2 * 3"), "2 * 3");
    }

    #[test]
    fn bold_italic_and_underline_go_on_and_come_off() {
        // "so loved" selected in "God so loved"
        let (t, s, e) = toggle_wrap("God so loved", 4, 12, "**", "**");
        assert_eq!((t.as_str(), s, e), ("God **so loved**", 6, 14));
        // the same selection again takes it off
        assert_eq!(toggle_wrap(&t, s, e, "**", "**"), ("God so loved".into(), 4, 12));
        // or with the marks selected too
        assert_eq!(toggle_wrap(&t, 4, 16, "**", "**"), ("God so loved".into(), 4, 12));
        // nothing selected: the marks, with the cursor between
        assert_eq!(toggle_wrap("a ", 2, 2, "*", "*"), ("a **".into(), 3, 3));
        assert_eq!(toggle_wrap("how", 0, 3, "<u>", "</u>"), ("<u>how</u>".into(), 3, 6));
        // italic inside bold isn't mistaken for the bold's marks
        assert_eq!(toggle_wrap("**so**", 2, 4, "*", "*").0, "***so***");
        // and non-ASCII words count as characters
        assert_eq!(toggle_wrap("λόγος", 0, 5, "*", "*").0, "*λόγος*");
    }

    #[test]
    fn sizes_lists_and_quotes_work_on_whole_lines() {
        assert_eq!(set_size("Title\nbody", 2, 2, "### "), ("### Title\nbody".into(), 6, 6));
        assert_eq!(set_size("### Title", 6, 6, "#### ").0, "#### Title");
        assert_eq!(set_size("#### Title", 6, 6, "").0, "Title");
        assert_eq!(size_at("x\n### Big\ny", 4), "Larger");
        assert_eq!(size_at("x\n#### Big", 5), "Large");
        assert_eq!(size_at("plain", 2), "Normal");
        assert!(!SIZES.iter().any(|(_, m)| *m == "## "), "never a verse heading");
        // two lines selected become a list, then back
        let (t, _, _) = toggle_lines("the giving\nthe cost", 0, 15, "- ");
        assert_eq!(t, "- the giving\n- the cost");
        assert_eq!(toggle_lines(&t, 0, 20, "- ").0, "the giving\nthe cost");
        assert_eq!(toggle_lines("light", 1, 1, "> ").0, "> light");
    }

    #[test]
    fn the_editor_knows_what_to_show_how() {
        let sp = spans("Preached: **so loved** is *how*, <u>not</u>\n### What it shows\n> a quote");
        let has = |st: Style, a: usize, b: usize| sp.contains(&(st, a, b));
        assert!(has(Style::Bold, 12, 20) && has(Style::Mark, 10, 12) && has(Style::Mark, 20, 22));
        assert!(has(Style::Italic, 27, 30));
        assert!(has(Style::Underline, 36, 39));
        assert!(sp.iter().any(|s| s.0 == Style::Larger));
        assert!(sp.iter().any(|s| s.0 == Style::Quote));
        // a chapter file: front matter faded, verse headings as headings
        let f = spans("---\nbook: John\n---\n\n## 3:16\nGrace");
        assert!(f.contains(&(Style::Mark, 0, 3)) && f.contains(&(Style::Mark, 4, 14)) && f.contains(&(Style::Mark, 15, 18)));
        assert!(f.iter().any(|s| s.0 == Style::Verse));
        // a lone star isn't italic
        assert!(spans("5 * 3 = 15").is_empty());
    }

    #[test]
    fn linking_a_verse() {
        assert_eq!(link_text("John 3:16").as_deref(), Some("John 3:16"));
        assert!(link_text("jn 3:16").is_some_and(|r| r.contains("3:16")));
        assert_eq!(link_text("not a verse"), None);
    }

    #[test]
    fn the_bar_formats_the_editor_and_shows_it() {
        crate::testutil::gtk_test(|| {
            let view = gtk::TextView::new();
            let bar = Bar::new(&view, true);
            // it never makes a page wider than it is
            let (min, nat, _, _) = bar.outer.measure(gtk::Orientation::Horizontal, -1);
            assert!(min < 120 && nat > 250, "shrinks when it must ({min}), shows whole when it can ({nat})");
            let buf = view.buffer();
            buf.set_text("God so loved");
            buf.select_range(&buf.iter_at_offset(4), &buf.iter_at_offset(12));
            let b: gtk::Button = crate::ctx::find_named(bar.outer.upcast_ref(), "note-bold").and_downcast().unwrap();
            b.emit_clicked();
            let (s, e) = buf.bounds();
            assert_eq!(buf.text(&s, &e, false), "God **so loved**");
            // shown bold, the marks faded
            let it = buf.iter_at_offset(8);
            assert!(it.has_tag(&buf.tag_table().lookup("nf-bold").unwrap()));
            assert!(buf.iter_at_offset(4).has_tag(&buf.tag_table().lookup("nf-mark").unwrap()));
            // marks hidden, but for the line being edited
            buf.set_text("**a**\nb");
            buf.place_cursor(&buf.iter_at_offset(7));
            bar.set_marks(false);
            assert!(buf.iter_at_offset(0).has_tag(&buf.tag_table().lookup("nf-hidden").unwrap()));
            buf.place_cursor(&buf.iter_at_offset(1));
            assert!(buf.iter_at_offset(0).has_tag(&buf.tag_table().lookup("nf-mark").unwrap()), "shown on the cursor's line");
            // a size from the menu, and the menu says it
            buf.set_text("Heading");
            buf.place_cursor(&buf.iter_at_offset(2));
            let large: gtk::Button = crate::ctx::find_named(bar.size.popover().unwrap().upcast_ref(), "note-size-larger").and_downcast().unwrap();
            large.emit_clicked();
            let (s, e) = buf.bounds();
            assert_eq!(buf.text(&s, &e, false), "### Heading");
            assert_eq!(bar.size.label().as_deref(), Some("Larger"));
        });
    }

    #[test]
    fn marks_over_several_parts_and_lines() {
        let all = |t: &str, m: (&str, &str)| toggle_wrap(t, 0, t.chars().count(), m.0, m.1);
        assert_eq!(all("*a* and *b*", ITALIC).0, "*a and b*");
        assert_eq!(all("**a** and **b**", BOLD).0, "**a and b**");
        assert_eq!(all("<u>a</u> <u>b</u>", UNDERLINE).0, "<u>a b</u>");
        // two lines: each its own marks, and off again
        let (t, s, e) = all("one\n\n- two", BOLD);
        assert_eq!((t.as_str(), s, e), ("**one**\n\n- **two**", 0, 18));
        assert_eq!(toggle_wrap(&t, s, e, "**", "**").0, "one\n\n- two");
        assert_eq!(all("**one**\ntwo", BOLD).0, "**one**\n**two**", "the rest joins in");
        assert_eq!(spans(&t).iter().filter(|s| s.0 == Style::Bold).count(), 2);
    }

    #[test]
    fn a_quote_taken_off_leaves_the_cursor_on_its_line() {
        assert_eq!(toggle_lines("é\n> λ", 2, 2, "> "), ("é\nλ".into(), 2, 2));
    }

    #[test]
    fn a_note_that_starts_with_a_rule_isn_t_front_matter() {
        assert!(!spans("---\nmy prayer").iter().any(|s| s.0 == Style::Mark && s.2 > 3));
    }

    #[test]
    fn hidden_marks_are_still_in_the_text() {
        crate::testutil::gtk_test(|| {
            let view = gtk::TextView::new();
            let _bar = Bar::new(&view, false);
            let buf = view.buffer();
            buf.set_text("**first** line\nGod so loved");
            buf.select_range(&buf.iter_at_offset(19), &buf.iter_at_offset(27));
            wrap(&view, BOLD);
            assert_eq!(all_text(&buf), "**first** line\nGod **so loved**");
        });
    }
}
