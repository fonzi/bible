//! Word study: one Greek or Hebrew word through the whole Bible: what it
//! means, how it is translated, where it clusters, and every verse.

use crate::ctx::{page, Ctx, Section};
use adw::prelude::*;
use bible_core::refs::parse_osis;
use bible_core::Ref;
use bible_step::{Interlinear, Occurrence, Pack};
use gtk::{gio, glib};
use bible_sword::Module;
use crate::translations::{self, Put};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

/// How a Bible with Strong's numbers puts a word: the Bible, and each way.
type Counted = Option<(Arc<Module>, Vec<Put>)>;

const SHOW: usize = 200;

pub struct WordStudy {
    ctx: Rc<Ctx>,
    root: adw::ToolbarView,
    title: adw::WindowTitle,
    body: gtk::Box,
    scroll: gtk::ScrolledWindow,
    gen: Cell<u64>,
    /// the word pressed in the Bible, and its verse
    asked: RefCell<Option<(String, String)>>,
    me: RefCell<std::rc::Weak<WordStudy>>,
}

/// A definition begins with its Hebrew word, and the whole English line after
/// it was set from the right: each line is told which way it goes.
fn left_to_right(s: &str) -> String {
    s.lines().map(|l| format!("\u{200e}{l}")).collect::<Vec<_>>().join("\n")
}

fn heading(text: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.set_xalign(0.0);
    l.add_css_class("heading");
    l.set_margin_top(8);
    l
}

/// A row with a label, a bar and a count; `main` marks the chief renderings
/// in the accent colour, the rest in grey.
fn bar_row(label: &str, n: usize, max: usize, main: bool) -> gtk::Box {
    let r = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let l = gtk::Label::new(Some(label));
    l.set_xalign(0.0);
    l.set_width_chars(16);
    l.set_max_width_chars(22);
    l.set_ellipsize(gtk::pango::EllipsizeMode::End);
    if main {
        l.add_css_class("heading");
    }
    let bar = gtk::LevelBar::for_interval(0.0, max.max(1) as f64);
    bar.set_value(n as f64);
    bar.set_hexpand(true);
    bar.set_valign(gtk::Align::Center);
    bar.add_css_class("study-bar");
    if !main {
        bar.add_css_class("study-bar-other");
    }
    let c = gtk::Label::new(Some(&n.to_string()));
    c.add_css_class("numeric");
    c.add_css_class("dim-label");
    c.set_width_chars(4);
    c.set_xalign(1.0);
    r.append(&l);
    r.append(&bar);
    r.append(&c);
    r
}

/// Ways of putting the word shown before "Show the rarer ones".
const PUTS: usize = 8;

fn times(n: usize) -> String {
    if n == 1 { crate::i18n::t("once") } else { format!("{n} {}", crate::i18n::t("times")) }
}

/// "12 of" (the book's uses follow).
fn of(n: usize) -> String {
    format!("{n} {}", crate::i18n::t("of"))
}

/// The Hebrew and Aramaic verb stems a definition may group its senses by.
const STEMS: &[&str] = &[
    "Qal", "Niphal", "Piel", "Pual", "Hiphil", "Hophal", "Hithpael", "Polel", "Polal", "Hithpolel", "Poel", "Poal", "Hithpoel",
    "Pilpel", "Pulpal", "Hithpalpel", "Pilel", "Pulal", "Hothpael", "Tiphel", "Peal", "Peil", "Ithpeel", "Pael", "Ithpaal", "Ithpael",
    "Aphel", "Haphel", "Hophal", "Shaphel", "Ishtaphel", "Hishtaphel", "Hithpeel",
];

/// A definition's senses grouped by verb stem, as the lexicon itself groups
/// them ("1a) (Niphal)" then "1a1) …"). Empty when it doesn't.
pub fn stems(definition: &str) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = vec![];
    let mut within: Option<String> = None; // the numbering of the stem being read
    for line in definition.lines().map(str::trim) {
        let plain = gtk::pango::parse_markup(line, '\0').map(|(_, t, _)| t.to_string()).unwrap_or_else(|_| line.to_string());
        let Some((num, rest)) = plain.split_once(") ") else {
            within = None;
            continue;
        };
        if num.is_empty() || !num.chars().all(|c| c.is_ascii_alphanumeric()) {
            within = None;
            continue;
        }
        let rest = rest.trim();
        if let Some(inner) = rest.strip_prefix('(').and_then(|r| r.split_once(')')) {
            let name = inner.0.trim();
            let name = if name == "Hiph" { "Hiphil" } else { name };
            if let Some(stem) = STEMS.iter().find(|s| s.eq_ignore_ascii_case(name)) {
                let mut senses = vec![];
                let after = inner.1.trim();
                if !after.is_empty() {
                    senses.push(after.to_string());
                }
                out.push((stem.to_string(), senses));
                within = Some(num.to_string());
                continue;
            }
        }
        match &within {
            Some(w) if num.len() > w.len() && num.starts_with(w.as_str()) => {
                if let Some(last) = out.last_mut() {
                    last.1.push(rest.to_string());
                }
            }
            _ => within = None,
        }
    }
    out
}

/// "Hebrew verb" from a lexicon's "H:V"; None when the code isn't known.
pub fn part_of_speech(morph: &str) -> Option<String> {
    let (lang, part) = morph.split_once(':')?;
    let lang = match lang.trim() {
        "H" => "Hebrew",
        "A" => "Aramaic",
        "G" => "Greek",
        "N" => return Some("Name".into()),
        _ => return None,
    };
    let part = match part.split(['-', ' ']).next()?.to_ascii_uppercase().as_str() {
        "V" => "verb",
        "N" => "noun",
        "A" => "adjective",
        "ADV" => "adverb",
        "PREP" => "preposition",
        "CONJ" => "conjunction",
        "INTJ" | "INJ" => "interjection",
        "PRT" | "PART" => "particle",
        "NEG" => "negative",
        "COND" => "conditional",
        _ => return Some(lang.into()),
    };
    Some(format!("{lang} {part}"))
}

/// The renderings STEP gives, without its marks and case, most used first.
pub fn renderings(occ: &[Occurrence]) -> Vec<(String, usize)> {
    let mut glosses: BTreeMap<String, usize> = BTreeMap::new();
    for o in occ {
        let g = clean_gloss(&o.gloss);
        if !g.is_empty() {
            *glosses.entry(g).or_default() += 1;
        }
    }
    let mut glosses: Vec<(String, usize)> = glosses.into_iter().collect();
    glosses.sort_by_key(|g| std::cmp::Reverse(g.1));
    glosses
}

/// STEP marks implied words with brackets and questions with ¿.
fn clean_gloss(g: &str) -> String {
    let g: String = g.chars().filter(|c| !matches!(c, '[' | ']' | '<' | '>' | '¿' | '?' | '/' | '{' | '}')).collect();
    // "from above," and "from above." are one rendering
    let g = g.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    g.trim_matches(|c: char| c.is_ascii_punctuation() && c != '\'' || matches!(c, '“' | '”' | '…' | '—')).trim().to_string()
}

/// The chief renderings: those used nearly as often as the most used.
pub fn is_main(n: usize, max: usize) -> bool {
    n * 5 >= max * 4
}

/// Each book the word is used in, in Bible order, with its uses.
pub fn by_book(occ: &[Occurrence]) -> Vec<(String, Vec<Occurrence>)> {
    let mut books: Vec<(String, Vec<Occurrence>)> = vec![];
    for o in occ {
        let b = o.osis.split('.').next().unwrap_or("").to_string();
        match books.last_mut() {
            Some((x, v)) if *x == b => v.push(o.clone()),
            _ => books.push((b, vec![o.clone()])),
        }
    }
    books
}

/// A verse's text as markup, with the word's rendering marked (bold and
/// underlined, so not by colour alone) where the verse uses those words.
pub fn mark(text: &str, gloss: &str) -> String {
    // words STEP puts in brackets were supplied by the translators: not this word
    let mut own = String::new();
    let mut depth = 0;
    for c in gloss.chars() {
        match c {
            '[' => depth += 1,
            ']' => depth = (depth - 1).max(0),
            _ if depth == 0 => own.push(c),
            _ => {}
        }
    }
    let g = clean_gloss(&own);
    let lower = text.to_lowercase();
    let found = (!g.is_empty()).then(|| {
        lower.match_indices(&g).find(|(i, _)| {
            let before = lower[..*i].chars().next_back();
            let after = lower[i + g.len()..].chars().next();
            !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
        })
    });
    match found.flatten() {
        // lowercasing keeps byte offsets for the scripts used here; check anyway
        Some((i, _)) if text.is_char_boundary(i) && text.is_char_boundary(i + g.len()) => format!(
            "{}<b><u>{}</u></b>{}",
            glib::markup_escape_text(&text[..i]),
            glib::markup_escape_text(&text[i..i + g.len()]),
            glib::markup_escape_text(&text[i + g.len()..])
        ),
        _ => glib::markup_escape_text(text).to_string(),
    }
}

/// The English words Strong's ends an entry with (after ":--"), without its
/// signs: "desire, be disposed, intend, list, love".
fn in_english(entry: &str) -> Option<String> {
    let mut out = String::new();
    let mut deep = 0;
    for c in entry.split_once(":--")?.1.chars() {
        match c {
            '(' | '[' => deep += 1,
            ')' | ']' => deep -= 1,
            '+' | '×' => {}
            '.' if deep == 0 => break,
            _ if deep == 0 => out.push(c),
            _ => {}
        }
    }
    let mut words: Vec<String> = vec![];
    for w in out.split([',', ';']) {
        let w = w.split_whitespace().filter(|w| *w != "X" && !w.starts_with('-')).collect::<Vec<_>>().join(" ");
        if w.chars().any(char::is_alphabetic) && !words.contains(&w) {
            words.push(w);
        }
    }
    (!words.is_empty()).then(|| words.join(", "))
}

/// A dictionary's text without the Greek it repeats in letters and marks for
/// old computers ("A)GAPA/W"), beside the word itself.
fn without_beta(t: &str) -> String {
    let beta = |w: &str| {
        let w = w.trim_end_matches([',', ';', '.']);
        w.len() > 1 && w.chars().any(|c| c.is_ascii_uppercase()) && w.contains([')', '(', '/', '\\', '=']) && !w.starts_with(['(', '[']) && w.chars().all(|c| c.is_ascii_uppercase() || ")(/\\=|+*'".contains(c))
    };
    t.split('\n').map(|l| l.split(' ').filter(|w| !beta(w) && !w.is_empty()).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n")
}

/// Book chips shown before "More books".
const CHIPS: usize = 12;

impl WordStudy {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<WordStudy> {
        let body = gtk::Box::new(gtk::Orientation::Vertical, 10);
        let clamp = adw::Clamp::builder().maximum_size(820).child(&body).build();
        clamp.set_margin_top(24);
        clamp.set_margin_bottom(32);
        clamp.set_margin_start(18);
        clamp.set_margin_end(18);
        let scroll = gtk::ScrolledWindow::builder()
            .child(&clamp)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build();
        let (root, hb) = page(ctx, "Word study", "", &scroll);
        let title = adw::WindowTitle::new("Word study", "");
        hb.set_title_widget(Some(&title));
        let back = gtk::Button::from_icon_name("go-previous-symbolic");
        back.set_tooltip_text(Some(&crate::i18n::t("Back to the Bible")));
        let c = ctx.clone();
        back.connect_clicked(move |_| c.go("bible"));
        hb.pack_start(&back);
        let w = Rc::new(WordStudy {
            ctx: ctx.clone(),
            root,
            title,
            body,
            scroll,
            gen: Cell::new(0),
            asked: RefCell::default(),
            me: Default::default(),
        });
        *w.me.borrow_mut() = Rc::downgrade(&w);
        let ww = Rc::downgrade(&w);
        ctx.set_open_word_study(move |strong| {
            if let Some(w) = ww.upgrade() {
                w.load(strong);
            }
        });
        if let Ok(s) = std::env::var("BIBLE_APP_WORD") {
            w.load(&s);
        }
        w
    }

    fn clear(&self) {
        while let Some(c) = self.body.first_child() {
            self.body.remove(&c);
        }
        self.scroll.vadjustment().set_value(0.0);
    }

    pub fn load(&self, strong: &str) {
        let strong = bible_step::plain_strong(strong);
        let pack = if strong.starts_with('H') {
            Pack::HebrewOt
        } else {
            Pack::GreekNt
        };
        self.clear();
        *self.asked.borrow_mut() = self.ctx.word_asked.take();
        self.title.set_title(&crate::i18n::t("Word study"));
        self.title.set_subtitle(&strong);
        if !bible_step::is_installed(pack) {
            // a Bible with Strong's numbers has enough for most of it
            if let Some(m) = self.numbered_bible() {
                self.load_from_bible(&strong, m);
                return;
            }
            let s = adw::StatusPage::builder()
                .icon_name("bibleapp-words-symbolic")
                .title(crate::i18n::t("Interlinear data needed"))
                .description(format!(
                    "Word study uses the {}. Get it from Downloads (about 10 MB).",
                    pack.title().to_lowercase()
                ))
                .build();
            let b = gtk::Button::with_label(&crate::i18n::t("Open Downloads"));
            b.add_css_class("pill");
            b.add_css_class("suggested-action");
            b.set_halign(gtk::Align::Center);
            let c = self.ctx.clone();
            b.connect_clicked(move |_| c.go("library"));
            s.set_child(Some(&b));
            self.body.append(&s);
            return;
        }
        let spinner = crate::loader::new(72);
        spinner.set_margin_top(48);
        self.body.append(&spinner);
        let gen = self.gen.get() + 1;
        self.gen.set(gen);
        let w = self.me.borrow().clone();
        let s2 = strong.clone();
        let tagged = translations::bible_for(self.ctx.bible(), &self.ctx.lib());
        glib::spawn_future_local(async move {
            let res = gio::spawn_blocking(move || {
                let il = Interlinear::get(pack)?;
                // the lexicon keys are zero-padded ("G0025")
                let padded = format!("{}{:04}", &s2[..1], s2[1..].parse::<u32>().unwrap_or(0));
                let lex = il.lookup(&s2).or_else(|| il.lookup(&padded)).cloned();
                let counted: Counted = tagged.map(|m| (m.clone(), translations::puts(&m, &s2))).filter(|(_, p)| !p.is_empty());
                Some((lex, il.occurrences(&s2), counted))
            })
            .await;
            let Some(w) = w.upgrade() else { return };
            if w.gen.get() != gen {
                return;
            }
            w.clear();
            match res {
                Ok(Some((lex, occ, counted))) => {
                    w.say_asked();
                    w.show_counted(&strong, lex, occ, counted)
                }
                _ => w
                    .body
                    .append(&heading(&crate::i18n::t("Couldn’t read the interlinear data."))),
            }
        });
    }

    /// The Bible being read if its words carry Strong's numbers, else
    /// another installed one that does.
    fn numbered_bible(&self) -> Option<std::sync::Arc<bible_sword::Module>> {
        let numbered = |m: &std::sync::Arc<bible_sword::Module>| m.is_readable() && m.conf.all("Feature").contains(&"StrongsNumbers");
        self.ctx.bible().filter(numbered).or_else(|| self.ctx.lib().of_kind(bible_sword::Kind::Bible).into_iter().find(numbered))
    }

    /// Without the Greek or Hebrew download: the word's verses and how this
    /// Bible translates it, by the numbers in its own text, and what an
    /// installed dictionary says.
    fn load_from_bible(&self, strong: &str, m: std::sync::Arc<bible_sword::Module>) {
        let spinner = crate::loader::new(72);
        spinner.set_margin_top(48);
        self.body.append(&spinner);
        let gen = self.gen.get() + 1;
        self.gen.set(gen);
        let (w, strong, name) = (self.me.borrow().clone(), strong.to_string(), self.ctx.short_name(&m.name));
        let entry = {
            let lang = strong.chars().next();
            let dicts: Vec<_> = self.ctx.lib().of_kind(bible_sword::Kind::Lexicon).into_iter().filter(|d| d.strongs_lang() == lang).collect();
            dicts.iter().find_map(|d| d.ld().and_then(|l| l.get(&strong)).map(|(_, raw)| bible_sword::markup::plain(d.source_type(), &raw)))
        };
        glib::spawn_future_local(async move {
            let s2 = strong.clone();
            let counted: Counted = gio::spawn_blocking(move || {
                let puts = translations::puts(&m, &s2);
                Some((m, puts)).filter(|(_, p)| !p.is_empty())
            })
            .await
            .unwrap_or_default();
            let Some(w) = w.upgrade() else { return };
            if w.gen.get() != gen {
                return;
            }
            w.clear();
            w.say_asked();
            // the way to the rest
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            row.set_widget_name("word-from-bible");
            let l = gtk::Label::new(Some(&crate::i18n::with(if strong.starts_with('H') { "From the {name}. The free Hebrew download adds the original word itself, its meaning and its grammar." } else { "From the {name}. The free Greek download adds the original word itself, its meaning and its grammar." }, &[("name", &name)])));
            l.set_wrap(true);
            l.set_xalign(0.0);
            l.set_hexpand(true);
            l.add_css_class("dim-label");
            let b = gtk::Button::with_label(&crate::i18n::t("Get It"));
            b.set_valign(gtk::Align::Center);
            let c = w.ctx.clone();
            b.connect_clicked(move |_| c.go("library"));
            row.append(&l);
            row.append(&b);
            w.body.append(&row);
            if let Some(e) = entry.filter(|e| !e.trim().is_empty()) {
                let d = gtk::Label::new(Some(&left_to_right(&without_beta(e.trim()))));
                d.set_wrap(true);
                d.set_xalign(0.0);
                d.set_selectable(true);
                w.body.append(&heading(&crate::i18n::t("What it means")));
                if let Some(e) = in_english(e.trim()) {
                    let l = gtk::Label::builder().label(e).xalign(0.0).wrap(true).selectable(true).css_classes(["word-english"]).build();
                    l.set_widget_name("word-english");
                    w.body.append(&l);
                    d.add_css_class("dim-label");
                }
                w.body.append(&d);
            }
            w.show_counted(&strong, None, vec![], counted);
        });
    }

    #[cfg(test)]
    fn show(&self, strong: &str, lex: Option<bible_step::LexEntry>, occ: Vec<Occurrence>) {
        self.show_counted(strong, lex, occ, None);
    }

    fn show_counted(&self, strong: &str, lex: Option<bible_step::LexEntry>, occ: Vec<Occurrence>, counted: Counted) {
        // (without the download, nothing here is STEP's)
        let step = lex.is_some() || occ.iter().any(|o| !o.text.is_empty());
        let verses: std::collections::BTreeSet<&str> = occ.iter().map(|o| o.osis.as_str()).collect();
        // the word: large, with its gloss beside it
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 24);
        top.add_css_class("word-head");
        let facts = gtk::Box::new(gtk::Orientation::Vertical, 2);
        facts.set_valign(gtk::Align::Center);
        if let Some(l) = &lex {
            self.title.set_title(&l.lemma);
            let lemma = gtk::Label::new(Some(&l.lemma));
            lemma.add_css_class("orig-lemma");
            lemma.add_css_class("word-lemma");
            top.append(&lemma);
            let gloss = gtk::Label::new(Some(&l.gloss));
            gloss.add_css_class("title-2");
            gloss.set_xalign(0.0);
            facts.append(&gloss);
            let mut sub = vec![l.translit.clone()];
            sub.extend(part_of_speech(&l.morph));
            sub.push(strong.to_string());
            let sub = gtk::Label::new(Some(&sub.join(" · ")));
            sub.set_xalign(0.0);
            sub.add_css_class("dim-label");
            facts.append(&sub);
        }
        let stat = gtk::Label::new(None);
        // without the download, by this Bible's own count
        let (times, places) = match &counted {
            Some((_, puts)) if occ.is_empty() => (puts.iter().map(|p| p.uses.len()).sum(), puts.iter().flat_map(|p| p.uses.iter()).collect::<std::collections::BTreeSet<_>>().len()),
            _ => (occ.len(), verses.len()),
        };
        // (which text was counted: a translation's own count, below, can differ)
        let text = match (occ.is_empty(), strong.starts_with('H')) {
            (true, _) => "",
            (_, true) => " of the Hebrew text",
            _ => " of the Greek text",
        };
        stat.set_markup(&format!("{} <b>{times} {}</b> {} {places} {}{}", crate::i18n::t("Used"), crate::i18n::t(if times == 1 { "time" } else { "times" }), crate::i18n::t("in"), crate::i18n::t(if places == 1 { "verse" } else { "verses" }), crate::i18n::t(text)));
        stat.set_xalign(0.0);
        stat.set_margin_top(4);
        facts.append(&stat);
        top.append(&facts);
        self.body.append(&top);

        // what it means: by stem where the lexicon groups it so, else as written
        if let Some(l) = &lex {
            self.body.append(&heading(&crate::i18n::t("What it means")));
            let groups = stems(&l.definition);
            if groups.is_empty() {
                let def = gtk::Label::new(None);
                // the pack stores definitions already as Pango markup
                if crate::render::markup_ok(&l.definition) {
                    def.set_markup(&left_to_right(&l.definition));
                } else {
                    def.set_text(&left_to_right(&l.definition));
                }
                def.set_wrap(true);
                def.set_xalign(0.0);
                let c = self.ctx.clone();
                def.connect_activate_link(move |l, uri| {
                    if let Some(r) = Ref::from_uri(uri) {
                        crate::peek::at(&c, l, &r);
                    }
                    glib::Propagation::Stop
                });
                self.body.append(&def);
            } else {
                let note = gtk::Label::new(Some(&crate::i18n::t("Grouped by the verb’s stem, which changes its sense")));
                note.set_xalign(0.0);
                note.add_css_class("dim-label");
                self.body.append(&note);
                // three to a row, as wide as each other
                let row = gtk::Grid::builder().column_homogeneous(true).column_spacing(12).row_spacing(12).build();
                row.set_widget_name("word-stems");
                for (k, (stem, senses)) in groups.iter().enumerate() {
                    let card = gtk::Box::new(gtk::Orientation::Vertical, 6);
                    card.add_css_class("card");
                    card.add_css_class("stem-card");
                    let name = gtk::Label::new(Some(stem));
                    name.add_css_class("heading");
                    name.set_xalign(0.0);
                    card.append(&name);
                    for sense in senses {
                        let l = gtk::Label::new(Some(&format!("• {sense}")));
                        l.set_wrap(true);
                        l.set_xalign(0.0);
                        card.append(&l);
                    }
                    row.attach(&card, (k % 3) as i32, (k / 3) as i32, 1, 1);
                }
                // fewer than three: they still take a third each
                for k in groups.len()..3 {
                    row.attach(&gtk::Box::new(gtk::Orientation::Vertical, 0), k as i32, 0, 1, 1);
                }
                self.body.append(&row);
            }
        }
        // how the Bible you read puts it, with where; without a Bible that
        // has Strong's numbers, the interlinear's own words for it
        if let Some((m, puts)) = counted {
            self.how_translated(strong, m, puts, occ.len());
            self.foot(strong, step);
            return;
        }
        if occ.is_empty() {
            return;
        }

        // how it's translated: the chief renderings in the accent colour
        self.body.append(&heading(&crate::i18n::t("How it’s translated")));
        let glosses = renderings(&occ);
        let max = glosses.first().map(|g| g.1).unwrap_or(1);
        let rows = gtk::Box::new(gtk::Orientation::Vertical, 6);
        rows.set_widget_name("word-renderings");
        // bold or not, every label the same width, so the bars line up
        let labels = gtk::SizeGroup::new(gtk::SizeGroupMode::Horizontal);
        let row_of = |g: &str, n: usize| {
            let r = bar_row(g, n, max, is_main(n, max));
            if let Some(l) = r.first_child() {
                labels.add_widget(&l);
            }
            r
        };
        for (g, n) in glosses.iter().take(10) {
            rows.append(&row_of(g, *n));
        }
        self.body.append(&rows);
        if glosses.len() > 10 {
            let rest = gtk::Box::new(gtk::Orientation::Vertical, 6);
            for (g, n) in glosses.iter().skip(10) {
                rest.append(&row_of(g, *n));
            }
            let reveal = gtk::Revealer::builder().child(&rest).reveal_child(false).build();
            reveal.set_widget_name("word-renderings-rest");
            let more = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            let count = gtk::Label::new(Some(&format!("and {} other renderings", glosses.len() - 10)));
            count.add_css_class("dim-label");
            let all = gtk::Button::with_label(&crate::i18n::t("Show all"));
            all.add_css_class("flat");
            all.set_widget_name("word-show-all");
            let (r, c) = (reveal.clone(), count.clone());
            all.connect_clicked(move |b| {
                r.set_reveal_child(true);
                c.set_visible(false);
                b.set_visible(false);
            });
            more.append(&count);
            more.append(&all);
            self.body.append(&more);
            self.body.append(&reveal);
        }

        // where it's used: a chip per book; the chosen book's verses below
        self.body.append(&heading(&crate::i18n::t("Where it’s used")));
        let books = Rc::new(by_book(&occ));
        let chips = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).column_spacing(8).row_spacing(8).max_children_per_line(8).build();
        chips.set_widget_name("word-books");
        let list = gtk::Box::new(gtk::Orientation::Vertical, 6);
        list.set_widget_name("word-verses");
        let mut group: Option<gtk::ToggleButton> = None;
        let mut extra = vec![];
        for (i, (b, uses)) in books.iter().enumerate() {
            let chip = gtk::ToggleButton::new();
            chip.add_css_class("book-chip");
            let inner = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            let name = gtk::Label::new(Some(&Ref::new(b, 1, 0).book_name()));
            name.add_css_class("heading");
            let count = uses.iter().map(|o| o.osis.as_str()).collect::<std::collections::BTreeSet<_>>().len();
            let n = gtk::Label::new(Some(&count.to_string()));
            n.add_css_class("numeric");
            n.add_css_class("dim-label");
            inner.append(&name);
            inner.append(&n);
            chip.set_child(Some(&inner));
            chip.set_tooltip_text(Some(&format!("Show the {} in {}", if count == 1 { "verse".to_string() } else { format!("{count} verses") }, Ref::new(b, 1, 0).book_name())));
            match &group {
                Some(g) => chip.set_group(Some(g)),
                None => group = Some(chip.clone()),
            }
            let (me, list, books) = (self.me.borrow().clone(), list.clone(), books.clone());
            chip.connect_toggled(move |t| {
                if let (true, Some(me)) = (t.is_active(), me.upgrade()) {
                    me.list_verses(&list, &books[i].1);
                }
            });
            chips.append(&chip);
            // a chip as wide as its book, not its column
            if let Some(child) = chips.last_child() {
                child.set_halign(gtk::Align::Start);
            }
            if i >= CHIPS {
                if let Some(child) = chips.last_child() {
                    child.set_visible(false);
                    extra.push(child);
                }
            }
        }
        self.body.append(&chips);
        if !extra.is_empty() {
            let more = gtk::Button::with_label(&crate::i18n::t("{} more books").replace("{}", &extra.len().to_string()));
            more.add_css_class("flat");
            more.set_halign(gtk::Align::Start);
            more.set_widget_name("word-more-books");
            more.connect_clicked(move |b| {
                for c in &extra {
                    c.set_visible(true);
                }
                b.set_visible(false);
            });
            self.body.append(&more);
        }
        self.body.append(&list);
        if let Some(first) = group {
            first.set_active(true);
        }

        self.foot(strong, step);
    }

    /// The page's end: a search for the word, and where the data is from.
    fn foot(&self, strong: &str, step: bool) {
        let search = gtk::Button::with_label(&crate::i18n::t("Search your Bible for this word"));
        search.add_css_class("pill");
        search.set_halign(gtk::Align::Start);
        search.set_margin_top(8);
        let c = self.ctx.clone();
        let q = strong.to_string();
        search.connect_clicked(move |_| c.open_search(&q));
        self.body.append(&search);
        if !step {
            return; // nothing here is STEP's
        }
        let credit = gtk::Label::new(Some(bible_step::CREDIT));
        credit.set_wrap(true);
        credit.set_xalign(0.0);
        credit.add_css_class("caption");
        credit.add_css_class("dim-label");
        self.body.append(&credit);
    }

    /// "How it's translated": each way the Bible puts the word, how often;
    /// pick one to see which books use it, and its verses.
    fn how_translated(&self, strong: &str, m: Arc<Module>, puts: Vec<Put>, original: usize) {
        let t = crate::i18n::t;
        let total: usize = puts.iter().map(|p| p.uses.len()).sum();
        let head = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        head.append(&heading(&t("How it’s translated")));
        let said = gtk::Label::new(Some(&format!("{} {} {}", times(total), t("in the"), m.description())));
        said.add_css_class("dim-label");
        said.set_valign(gtk::Align::End);
        said.set_wrap(true);
        said.set_xalign(0.0);
        head.append(&said);
        self.body.append(&head);
        if original > 0 && original != total {
            // 114 and 116, one over the other: which to trust, and why both
            let why = gtk::Label::new(Some(&t("Counted in this Bible itself. The number above is from the Greek or Hebrew text, and the two differ in a few verses.")));
            why.set_widget_name("word-counts-why");
            why.add_css_class("dim-label");
            why.add_css_class("caption");
            why.set_wrap(true);
            why.set_xalign(0.0);
            self.body.append(&why);
        }

        let greek = strong.starts_with('G');
        let max = puts[0].uses.len();
        let puts = Rc::new(puts);
        let rows = gtk::Box::new(gtk::Orientation::Vertical, 2);
        rows.set_widget_name("word-puts");
        let rest = gtk::Box::new(gtk::Orientation::Vertical, 2);
        let labels = gtk::SizeGroup::new(gtk::SizeGroupMode::Horizontal);
        let mut group: Option<gtk::ToggleButton> = None;
        let mut buttons = vec![];
        for (i, p) in puts.iter().enumerate() {
            let row = bar_row(&p.word, p.uses.len(), max, i == 0);
            if let Some(l) = row.first_child() {
                labels.add_widget(&l);
            }
            let b = gtk::ToggleButton::builder().child(&row).css_classes(["flat", "word-put"]).build();
            b.update_property(&[gtk::accessible::Property::Label(&format!("{}, {}", p.word, times(p.uses.len())))]);
            match &group {
                Some(g) => b.set_group(Some(g)),
                None => group = Some(b.clone()),
            }
            if i < PUTS { &rows } else { &rest }.append(&b);
            buttons.push((b, row));
        }
        self.body.append(&rows);
        if puts.len() > PUTS {
            let reveal = gtk::Revealer::builder().child(&rest).build();
            let open = gtk::Button::with_label(&format!("{} ({})", t("Show the rarer ones"), puts.len() - PUTS));
            open.add_css_class("flat");
            open.set_halign(gtk::Align::Start);
            open.set_widget_name("word-puts-more");
            let r = reveal.clone();
            open.connect_clicked(move |b| {
                r.set_reveal_child(true);
                b.set_visible(false);
            });
            self.body.append(&open);
            self.body.append(&reveal);
        }

        // which books: a bar each, grey for the word and the accent for the
        // way picked
        let caption = gtk::Label::new(None);
        caption.set_xalign(0.0);
        caption.set_wrap(true);
        caption.set_margin_top(6);
        caption.set_widget_name("word-caption");
        let chart = gtk::Box::builder().homogeneous(true).spacing(1).build();
        chart.set_widget_name("word-chart");
        let ends = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        self.body.append(&caption);
        self.body.append(&chart);
        self.body.append(&ends);
        let pick_book = gtk::DropDown::from_strings(&[]);
        pick_book.set_halign(gtk::Align::Start);
        pick_book.set_widget_name("word-book");
        pick_book.set_tooltip_text(Some(&t("Verses from every book, or from one")));
        let list = gtk::Box::new(gtk::Orientation::Vertical, 6);
        list.set_widget_name("word-verses");
        let bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        bar.append(&heading(&t("Verses")));
        pick_book.set_valign(gtk::Align::End);
        bar.append(&pick_book);
        self.body.append(&bar);
        self.body.append(&list);
        let from = gtk::Label::new(Some(&format!("{} {}. {}", t("Counted from the Strong’s numbers in your"), m.description(), t("Another Bible with Strong’s numbers gives its own words."))));
        from.set_wrap(true);
        from.set_xalign(0.0);
        from.add_css_class("caption");
        from.add_css_class("dim-label");
        self.body.append(&from);

        // the books of the way picked, as the menu lists them
        let books: Rc<RefCell<Vec<(String, usize, usize)>>> = Rc::default();
        let picked = Rc::new(Cell::new(0usize));
        let verses: Rc<dyn Fn(bool)> = {
            let (me, list, books, picked, puts, m, pick_book) = (self.me.borrow().clone(), list.clone(), books.clone(), picked.clone(), puts.clone(), m.clone(), pick_book.clone());
            let strong = strong.to_string();
            Rc::new(move |all| {
                let Some(me) = me.upgrade() else { return };
                let book = (pick_book.selected() as usize).checked_sub(1).and_then(|i| books.borrow().get(i).map(|b| b.0.clone()));
                me.put_verses(&list, &m, &puts[picked.get()], book.as_deref(), &strong, all);
            })
        };
        let draw: Rc<dyn Fn(usize)> = {
            let (chart, caption, ends, books, picked, puts, m, pick_book, verses) = (chart.clone(), caption.clone(), ends.clone(), books.clone(), picked.clone(), puts.clone(), m.clone(), pick_book.clone(), verses.clone());
            Rc::new(move |i| {
                picked.set(i);
                let per = translations::per_book(&m, &puts, &puts[i], greek);
                while let Some(c) = chart.first_child() {
                    chart.remove(&c);
                }
                while let Some(c) = ends.first_child() {
                    ends.remove(&c);
                }
                let tall = per.iter().map(|b| b.1).max().unwrap_or(1).max(1);
                let word = puts[i].word.clone();
                let say = {
                    let (caption, word) = (caption.clone(), word.clone());
                    move |b: &(String, usize, usize)| {
                        let name = Ref::new(&b.0, 1, 0).book_name();
                        caption.set_markup(&match b.1 {
                            0 => format!("<b>{name}</b>: {}", glib::markup_escape_text(&crate::i18n::t("the word isn’t used"))),
                            n => format!("<b>{name}</b>: “{}” {} {n}", glib::markup_escape_text(&word), of(b.2)),
                        });
                    }
                };
                // named to begin with: the book that uses this way most
                if let Some(b) = per.iter().rev().max_by_key(|b| b.2) {
                    say(b);
                }
                let used: Vec<(String, usize, usize)> = per.iter().filter(|b| b.2 > 0).cloned().collect();
                for b in &per {
                    let a = gtk::DrawingArea::builder().content_height(84).vexpand(true).build();
                    let (all, own) = (b.1 as f64 / tall as f64, b.2 as f64 / tall as f64);
                    a.set_draw_func(move |w, cr, width, height| {
                        let (width, height) = (width as f64, height as f64);
                        let c = w.color();
                        let fill = |r: f32, g: f32, b: f32, al: f64, part: f64| {
                            // never thinner than a line, when there is one
                            let h = if part > 0.0 { (part * height).max(2.0) } else { 0.0 };
                            cr.set_source_rgba(r.into(), g.into(), b.into(), al);
                            cr.rectangle(0.0, height - h, width, h);
                            let _ = cr.fill();
                        };
                        fill(c.red(), c.green(), c.blue(), 0.22, all);
                        #[allow(deprecated)] // no other way before libadwaita 1.6
                        let a = w.style_context().lookup_color("accent_bg_color").unwrap_or(c);
                        fill(a.red(), a.green(), a.blue(), 1.0, own);
                    });
                    let btn = gtk::Button::builder().child(&a).css_classes(["flat", "word-bar"]).build();
                    let name = Ref::new(&b.0, 1, 0).book_name();
                    btn.set_tooltip_text(Some(&format!("{name}: {} {} {}", b.2, crate::i18n::t("of"), b.1)));
                    btn.update_property(&[gtk::accessible::Property::Label(&format!("{name}, {} {} {}", b.2, crate::i18n::t("of"), b.1))]);
                    let (say, b2, dd, at) = (say.clone(), b.clone(), pick_book.clone(), used.iter().position(|u| u.0 == b.0));
                    btn.connect_clicked(move |_| {
                        // its verses too, when it has any
                        if let Some(i) = at {
                            dd.set_selected(i as u32 + 1);
                        }
                        say(&b2);
                    });
                    chart.append(&btn);
                }
                for (b, end) in [(per.first(), false), (per.last(), true)] {
                    let l = gtk::Label::new(b.map(|b| Ref::new(&b.0, 1, 0).book_name()).as_deref());
                    l.add_css_class("caption");
                    l.add_css_class("dim-label");
                    l.set_hexpand(end);
                    l.set_xalign(if end { 1.0 } else { 0.0 });
                    ends.append(&l);
                }
                let mut names = vec![crate::i18n::t("Every book")];
                names.extend(used.iter().map(|b| format!("{} ({})", Ref::new(&b.0, 1, 0).book_name(), b.2)));
                books.borrow_mut().clear(); // while the menu changes under it
                pick_book.set_model(Some(&gtk::StringList::new(&names.iter().map(String::as_str).collect::<Vec<_>>())));
                *books.borrow_mut() = used;
                pick_book.set_selected(0);
                verses(false);
            })
        };
        let v = verses.clone();
        pick_book.connect_selected_notify(move |_| v(false));
        for (i, (b, row)) in buttons.iter().enumerate() {
            let (d, all) = (draw.clone(), buttons.iter().map(|x| x.1.clone()).collect::<Vec<_>>());
            let row = row.clone();
            b.connect_toggled(move |b| {
                if !b.is_active() {
                    return;
                }
                // the way picked in the accent, the rest grey
                for r in &all {
                    let on = *r == row;
                    let bar = r.first_child().and_then(|l| l.next_sibling());
                    if let Some(bar) = bar {
                        if on { bar.remove_css_class("study-bar-other") } else { bar.add_css_class("study-bar-other") }
                    }
                }
                d(i);
            });
        }
        // the word you pressed, or the most used
        let asked = self.asked.borrow().as_ref().map(|a| a.0.to_lowercase());
        let at = asked.and_then(|a| puts.iter().position(|p| p.word.to_lowercase() == a).or_else(|| puts.iter().position(|p| p.word.to_lowercase().split_whitespace().any(|w| w == a)))).unwrap_or(0);
        if let Some((b, _)) = buttons.get(at) {
            // at the top, not down among the rare ones
            if let Some(was) = b.parent().and_downcast::<gtk::Box>().filter(|_| at > 0) {
                was.remove(b);
                rows.prepend(b);
            }
            b.set_active(true);
        }
    }

    /// The word you pressed heads the page: "listeth", and where it was.
    fn say_asked(&self) {
        if let Some((word, at)) = &*self.asked.borrow() {
            let l = gtk::Label::builder().label(format!("“{word}”")).xalign(0.0).css_classes(["title-1"]).build();
            l.set_widget_name("word-asked");
            self.body.append(&l);
            self.body.append(&gtk::Label::builder().label(format!("{} {at}", crate::i18n::t("in"))).xalign(0.0).css_classes(["dim-label"]).build());
        }
    }

    /// The verses of one way of putting the word: the first from each book,
    /// then all of them; or one book's.
    fn put_verses(&self, list: &gtk::Box, m: &Arc<Module>, put: &Put, book: Option<&str>, strong: &str, all: bool) {
        while let Some(c) = list.first_child() {
            list.remove(&c);
        }
        let of_book: Vec<translations::At> = translations::verses(put).into_iter().filter(|v| book.is_none_or(|b| v.0 == b)).collect();
        let mut last = String::new();
        let firsts: Vec<translations::At> = of_book.iter().filter(|v| std::mem::replace(&mut last, v.0.clone()) != v.0).cloned().collect();
        let shown = if all || book.is_some() { of_book.clone() } else { firsts };
        let fewer = shown.len() < of_book.len();
        if fewer {
            let l = gtk::Label::new(Some(&crate::i18n::t("The first verse from each book")));
            l.set_widget_name("word-firsts");
            l.add_css_class("dim-label");
            l.set_xalign(0.0);
            list.append(&l);
        }
        self.more_verses(list, m, strong, Rc::new(shown), 0);
        if fewer {
            let b = gtk::Button::with_label(&format!("{} {} {}", crate::i18n::t("Show All"), of_book.len(), crate::i18n::t("Verses")));
            b.set_halign(gtk::Align::Start);
            b.set_widget_name("word-all-verses");
            let (me, l, m, put, strong) = (self.me.borrow().clone(), list.clone(), m.clone(), put.clone(), strong.to_string());
            b.connect_clicked(move |_| {
                if let Some(me) = me.upgrade() {
                    me.put_verses(&l, &m, &put, None, &strong, true);
                }
            });
            list.append(&b);
        }
    }

    /// The next of these verses, and under them the way to the ones after.
    fn more_verses(&self, list: &gtk::Box, m: &Arc<Module>, strong: &str, all: Rc<Vec<translations::At>>, from: usize) {
        for v in all.iter().skip(from).take(SHOW) {
            let r = Ref::new(&v.0, v.1, v.2);
            list.append(&self.verse_row(&r, &translations::marked(m, v, strong), None));
        }
        let to = from + SHOW;
        if all.len() <= to {
            return;
        }
        let foot = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let l = gtk::Label::new(Some(&format!("{to} {} {} {}", crate::i18n::t("of"), all.len(), crate::i18n::t("verses"))));
        l.add_css_class("dim-label");
        let b = gtk::Button::with_label(&format!("{} {} {}", crate::i18n::t("Show"), (all.len() - to).min(SHOW), crate::i18n::t("More")));
        b.set_widget_name("word-more-verses");
        foot.append(&l);
        foot.append(&b);
        list.append(&foot);
        let (me, l, m, strong) = (self.me.borrow().clone(), list.downgrade(), m.clone(), strong.to_string());
        b.connect_clicked(move |b| {
            if let (Some(me), Some(l), Some(foot)) = (me.upgrade(), l.upgrade(), b.parent()) {
                l.remove(&foot);
                me.more_verses(&l, &m, &strong, all.clone(), to);
            }
        });
    }

    /// A verse: where, its words (as markup), a line under them, and Read.
    fn verse_row(&self, r: &Ref, markup: &str, under: Option<&str>) -> gtk::Box {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 14);
        row.add_css_class("card");
        row.add_css_class("word-verse");
        let at = gtk::Label::new(Some(&r.to_string()));
        at.add_css_class("heading");
        at.set_xalign(0.0);
        at.set_valign(gtk::Align::Start);
        at.set_width_chars(14);
        let words = gtk::Box::new(gtk::Orientation::Vertical, 2);
        words.set_hexpand(true);
        let verse = gtk::Label::new(None);
        verse.set_markup(markup);
        verse.set_wrap(true);
        verse.set_xalign(0.0);
        verse.add_css_class("word-verse-text");
        words.append(&verse);
        if let Some(u) = under {
            let orig = gtk::Label::new(Some(u));
            orig.set_xalign(0.0);
            orig.add_css_class("caption");
            orig.add_css_class("dim-label");
            words.append(&orig);
        }
        let read = gtk::Button::with_label(&crate::i18n::t("Read"));
        read.add_css_class("flat");
        read.set_valign(gtk::Align::Start);
        read.set_tooltip_text(Some(&format!("Open {r}")));
        let (c, r) = (self.ctx.clone(), r.clone());
        read.connect_clicked(move |_| c.open_ref(&r));
        row.append(&at);
        row.append(&words);
        row.append(&read);
        row
    }

    /// One book's verses, each once, with the word marked and a Read button.
    fn list_verses(&self, list: &gtk::Box, uses: &[Occurrence]) {
        while let Some(c) = list.first_child() {
            list.remove(&c);
        }
        let bible = self.ctx.bible();
        let mut seen = std::collections::HashSet::new();
        let unique: Vec<&Occurrence> = uses.iter().filter(|o| seen.insert(o.osis.clone())).collect();
        for o in unique.iter().take(SHOW) {
            let Some(r) = parse_osis(&o.osis) else { continue };
            let text = bible.as_ref().and_then(|m| m.verse_plain(&r.book, r.chapter, r.verse)).unwrap_or_default();
            // each part isolated, so Hebrew beside English keeps its order
            let orig = format!("\u{2068}“{}”\u{2069} · \u{2068}{}\u{2069}", clean_gloss(&o.gloss), o.text);
            let row = self.verse_row(&r, &mark(&text, &o.gloss), Some(&orig));
            // (without the download there's no original beside it)
            if o.text.is_empty() {
                if let Some(l) = row.first_child().and_then(|x| x.next_sibling()).and_then(|x| x.last_child()) {
                    l.set_visible(false);
                }
            }
            list.append(&row);
        }
        if unique.len() > SHOW {
            let more = gtk::Label::new(Some(&format!("The first {SHOW} of {} verses", unique.len())));
            more.add_css_class("dim-label");
            more.set_xalign(0.0);
            list.append(&more);
        }
    }
}

impl Section for WordStudy {
    fn id(&self) -> &'static str {
        "wordstudy"
    }
    fn title(&self) -> &'static str {
        "Word study"
    }
    fn icon(&self) -> &'static str {
        "bibleapp-words-symbolic"
    }
    fn widget(&self) -> gtk::Widget {
        self.root.clone().upcast()
    }
    fn in_sidebar(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A simulated student: "departed" in Numbers 33 read from the right,
    /// its full stop first.
    #[test]
    fn a_definition_that_begins_in_hebrew_reads_from_the_left() {
        let base = |t: &str| gtk::pango::find_base_dir(t);
        let d = "נָסַע a primitive root; to pull up.";
        assert_eq!(base(d), gtk::pango::Direction::Rtl);
        assert!(left_to_right(&format!("{d}\n{d}")).lines().all(|l| base(l) == gtk::pango::Direction::Ltr));
    }

    #[test]
    fn without_the_interlinear_data_word_study_offers_it() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let w = WordStudy::new(&ctx);
            for s in ["G25", "H430"] {
                if bible_step::is_installed(if s.starts_with('H') { Pack::HebrewOt } else { Pack::GreekNt }) {
                    continue;
                }
                w.load(s);
                assert_eq!(w.title.subtitle(), s);
                // (a Bible with Strong's numbers is studied from its own text)
                assert!(w.numbered_bible().is_some() || crate::testutil::has_text(w.root.upcast_ref(), "Interlinear data needed"));
            }
            assert!(!w.in_sidebar());
            assert_eq!(w.id(), "wordstudy");
        });
    }

    fn occ(osis: &str, gloss: &str) -> Occurrence {
        Occurrence { osis: osis.into(), text: "ἀγαπάω".into(), gloss: gloss.into() }
    }

    fn lex() -> bible_step::LexEntry {
        bible_step::LexEntry {
            strong: "G25".into(),
            lemma: "ἀγαπάω".into(),
            translit: "agapaō".into(),
            morph: "V".into(),
            gloss: "to love".into(),
            definition: "<b>to love</b>, see <a href=\"bible://John.3.16\">John 3:16</a>".into(),
        }
    }

    /// The bar rows under a named box: (label, count, main) in order.
    fn bars(w: &WordStudy, name: &str) -> Vec<(String, String, bool)> {
        let Some(b) = crate::testutil::find_named(w.body.upcast_ref(), name) else { return vec![] };
        let mut out = vec![];
        let mut c = b.first_child();
        while let Some(x) = c {
            let t = crate::testutil::label_texts(&x);
            let bar = crate::testutil::descendants(&x).into_iter().find(|d| d.is::<gtk::LevelBar>()).unwrap();
            out.push((t[0].clone(), t[t.len() - 1].clone(), !bar.has_css_class("study-bar-other")));
            c = x.next_sibling();
        }
        out
    }

    fn chips(w: &WordStudy) -> Vec<gtk::ToggleButton> {
        let b = crate::testutil::find_named(w.body.upcast_ref(), "word-books").unwrap();
        crate::testutil::descendants(&b).into_iter().filter_map(|x| x.downcast().ok()).collect()
    }

    fn verse_refs(w: &WordStudy) -> Vec<String> {
        let list = crate::testutil::find_named(w.body.upcast_ref(), "word-verses").unwrap();
        let mut out = vec![];
        let mut c = list.first_child();
        while let Some(x) = c {
            if let Some(t) = crate::testutil::label_texts(&x).first() {
                out.push(t.clone());
            }
            c = x.next_sibling();
        }
        out
    }

    /// STEP's brief lexicon entry for H5324, as the pack stores it.
    const NATSAV: &str = "1) to stand, take one's stand, stand upright, be set (over), establish\n1a) (Niphal)\n1a1) to station oneself, take one's stand\n1a2) to stand, be stationed\n1a3) to stand, take an upright position\n1a4) to be stationed, be appointed\n1a5) deputy, prefect, appointed, deputed (subst)\n1a6) to stand firm\n1b) (Hiphil)\n1b1) to station, set\n1b2) to set up, erect\n1b3) to cause to stand erect\n1b4) to fix, establish\n1c) (Hophal) to be fixed, be determined, be stationary";

    #[test]
    fn senses_are_grouped_by_stem_as_the_lexicon_groups_them() {
        let g = stems(NATSAV);
        let names: Vec<_> = g.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["Niphal", "Hiphil", "Hophal"]);
        assert_eq!(g[0].1.len(), 6);
        assert_eq!(g[0].1[0], "to station oneself, take one's stand");
        assert_eq!(g[1].1, ["to station, set", "to set up, erect", "to cause to stand erect", "to fix, establish"]);
        assert_eq!(g[2].1, ["to be fixed, be determined, be stationary"], "a sense on the stem's own line");
        // a Greek definition, or a note in brackets that isn't a stem, groups nothing
        assert!(stems("1) to love\n1a) (metaph) to cherish").is_empty());
        assert!(stems("<b>to love</b>, see John 3:16").is_empty());
        // a sense after the stem's senses, back at the top level, isn't the stem's
        let g = stems("1) x\n1a) (Qal) to go\n1b) (Piel)\n1b1) to send\n2) a going");
        assert_eq!(g, [("Qal".to_string(), vec!["to go".to_string()]), ("Piel".to_string(), vec!["to send".to_string()])]);
    }

    #[test]
    fn the_part_of_speech_is_named_only_when_known() {
        assert_eq!(part_of_speech("H:V").as_deref(), Some("Hebrew verb"));
        assert_eq!(part_of_speech("G:N-M").as_deref(), Some("Greek noun"));
        assert_eq!(part_of_speech("A:Adv").as_deref(), Some("Aramaic adverb"));
        assert_eq!(part_of_speech("N:N-M-P").as_deref(), Some("Name"));
        assert_eq!(part_of_speech("H:Xyz").as_deref(), Some("Hebrew"));
        assert_eq!(part_of_speech("V"), None);
    }

    #[test]
    fn the_word_heads_the_page_with_its_meaning_by_stem() {
        crate::testutil::gtk_test(|| {
            let w = WordStudy::new(&crate::testutil::ctx());
            let l = bible_step::LexEntry { strong: "H5324".into(), lemma: "נָצַב".into(), translit: "na.tsav".into(), morph: "H:V".into(), gloss: "to stand".into(), definition: NATSAV.into() };
            w.show("H5324", Some(l), vec![occ("Ruth.2.5", "set over"), occ("Ruth.2.6", "set over")]);
            assert_eq!(w.title.title(), "נָצַב");
            let texts = crate::testutil::label_texts(w.body.upcast_ref());
            for t in ["to stand", "na.tsav · Hebrew verb · H5324", "Used 2 times in 2 verses of the Hebrew text", "What it means", "Niphal", "Hiphil", "Hophal", "• to cause to stand erect"] {
                assert!(texts.iter().any(|x| x == t), "{t:?} in {texts:?}");
            }
            assert!(crate::testutil::find_named(w.body.upcast_ref(), "word-stems").is_some());
        });
    }

    #[test]
    fn without_stems_the_definition_shows_as_written_links_and_all() {
        crate::testutil::gtk_test(|| {
            let w = WordStudy::new(&crate::testutil::ctx());
            let occ = vec![occ("John.3.16", "loved"), occ("John.3.16", "loved"), occ("John.13.34", "love")];
            w.show("G25", Some(lex()), occ);
            assert_eq!(w.title.title(), "ἀγαπάω", "the lemma is the title");
            assert!(crate::testutil::has_text(w.body.upcast_ref(), "Used 3 times in 2 verses of the Greek text"), "twice in one verse counts once as a verse");
            assert!(crate::testutil::find_named(w.body.upcast_ref(), "word-stems").is_none());
            let def = crate::testutil::descendants(w.body.upcast_ref())
                .into_iter()
                .filter_map(|x| x.downcast::<gtk::Label>().ok())
                .find(|l| l.text().trim_start_matches('\u{200e}').starts_with("to love, see"))
                .expect("the definition");
            assert!(def.uses_markup());
        });
    }

    #[test]
    fn glosses_are_tallied_without_steps_marks_and_case_the_chief_ones_in_the_accent() {
        crate::testutil::gtk_test(|| {
            let w = WordStudy::new(&crate::testutil::ctx());
            // "[the] Love", "love", "<love>" and "LOVE?" are one rendering
            let occ = vec![
                occ("John.3.16", "loved"),
                occ("John.3.35", "[the] Love"),
                occ("John.13.34", "love"),
                occ("1John.4.7", "<love>"),
                occ("1John.4.8", "LOVE?"),
                occ("Rom.8.28", "¿"),
            ];
            w.show("G25", Some(lex()), occ);
            assert_eq!(
                bars(&w, "word-renderings"),
                [("love".into(), "3".into(), true), ("loved".into(), "1".into(), false), ("the love".into(), "1".into(), false)],
                "most used first, the chief one in the accent; a mark alone isn't a rendering"
            );
            assert!(is_main(5, 5) && is_main(4, 5) && !is_main(3, 5));
        });
    }

    #[test]
    fn ten_renderings_show_then_show_all_reveals_the_rest() {
        crate::testutil::gtk_test(|| {
            let w = WordStudy::new(&crate::testutil::ctx());
            let occ: Vec<_> = (0..13).map(|i| occ(&format!("Matt.1.{}", i + 1), &format!("word{i}"))).collect();
            w.show("G25", Some(lex()), occ);
            assert_eq!(bars(&w, "word-renderings").len(), 10);
            assert!(crate::testutil::has_text(w.body.upcast_ref(), "and 3 other renderings"));
            let rest = crate::testutil::find_named(w.body.upcast_ref(), "word-renderings-rest").and_downcast::<gtk::Revealer>().unwrap();
            assert!(!rest.reveals_child());
            crate::testutil::find_named(w.body.upcast_ref(), "word-show-all").and_downcast::<gtk::Button>().unwrap().emit_clicked();
            assert!(rest.reveals_child(), "every rendering");
        });
    }

    #[test]
    fn each_book_is_a_chip_and_choosing_one_lists_its_verses() {
        crate::testutil::gtk_test(|| {
            let w = WordStudy::new(&crate::testutil::ctx());
            let occ = vec![occ("Matt.5.44", "love"), occ("Matt.22.37", "love"), occ("Matt.22.37", "love"), occ("John.3.16", "loved"), occ("Rom.13.8", "love")];
            w.show("G25", Some(lex()), occ);
            let c = chips(&w);
            let labels: Vec<_> = c.iter().map(|b| crate::testutil::label_texts(b.upcast_ref()).join(" ")).collect();
            assert_eq!(labels, ["Matthew 2", "John 1", "Romans 1"].map(String::from), "the order of the Bible, each book's verses");
            assert!(c[0].is_active(), "the first book is chosen");
            assert_eq!(verse_refs(&w), ["Matthew 5:44", "Matthew 22:37"], "each verse once");
            c[1].set_active(true);
            assert!(!c[0].is_active(), "one book at a time");
            assert_eq!(verse_refs(&w), ["John 3:16"]);
            let read = crate::testutil::button(&crate::testutil::find_named(w.body.upcast_ref(), "word-verses").unwrap(), "Read").expect("a Read button");
            assert_eq!(read.tooltip_text().as_deref(), Some("Open John 3:16"));
        });
    }

    #[test]
    fn many_books_fold_behind_more_books() {
        crate::testutil::gtk_test(|| {
            let w = WordStudy::new(&crate::testutil::ctx());
            let books = ["Gen", "Exod", "Lev", "Num", "Deut", "Josh", "Judg", "Ruth", "1Sam", "2Sam", "1Kgs", "2Kgs", "1Chr", "2Chr", "Ezra"];
            let occ: Vec<_> = books.iter().map(|b| occ(&format!("{b}.1.1"), "god")).collect();
            w.show("H430", None, occ);
            let shown = chips(&w).iter().filter(|c| c.parent().is_some_and(|p| p.is_visible())).count();
            assert_eq!(shown, CHIPS);
            let more = crate::testutil::find_named(w.body.upcast_ref(), "word-more-books").and_downcast::<gtk::Button>().unwrap();
            assert_eq!(more.label().as_deref(), Some("3 more books"));
            more.emit_clicked();
            assert_eq!(chips(&w).iter().filter(|c| c.parent().is_some_and(|p| p.is_visible())).count(), books.len());
            // no lexicon entry: the title stays, the count still shows
            assert_eq!(w.title.title(), "Word study");
            assert!(crate::testutil::has_text(w.body.upcast_ref(), "Used 15 times in 15 verses of the Hebrew text"));
        });
    }

    #[test]
    fn a_book_with_more_verses_than_shown_says_so() {
        crate::testutil::gtk_test(|| {
            let w = WordStudy::new(&crate::testutil::ctx());
            let occ: Vec<_> = (0..SHOW + 20).map(|i| occ(&format!("Gen.{}.{}", i / 30 + 1, i % 30 + 1), "god")).collect();
            w.show("H430", None, occ);
            let refs = verse_refs(&w);
            assert_eq!(refs.len(), SHOW + 1);
            assert_eq!(refs.last().map(String::as_str), Some(format!("The first {SHOW} of {} verses", SHOW + 20).as_str()));
        });
    }

    #[test]
    fn the_rendering_is_marked_in_the_verse_where_it_appears() {
        assert_eq!(mark("Whose damsel is this? said he that was set over the reapers", "[was] set over"), "Whose damsel is this? said he that was <b><u>set over</u></b> the reapers");
        assert_eq!(mark("God so Loved the world", "loved"), "God so <b><u>Loved</u></b> the world", "any case");
        assert_eq!(mark("the beloved & the lover", "love"), "the beloved &amp; the lover", "whole words only, escaped");
        assert_eq!(mark("", "love"), "");
    }

    #[test]
    fn a_word_never_used_shows_only_its_card() {
        crate::testutil::gtk_test(|| {
            let w = WordStudy::new(&crate::testutil::ctx());
            w.show("G25", Some(lex()), vec![]);
            assert!(crate::testutil::has_text(w.body.upcast_ref(), "Used 0 times in 0 verses"));
            assert!(!crate::testutil::has_text(w.body.upcast_ref(), "How it’s translated"));
            assert!(crate::testutil::find_named(w.body.upcast_ref(), "word-books").is_none());
        });
    }

    #[test]
    fn a_bible_with_strong_s_numbers_is_enough_to_study_a_word() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx_with_books();
            let Some(m) = ctx.lib().get("engKJV2006eb") else { return };
            let w = WordStudy::new(&ctx);
            w.load_from_bible("G26", m);
            for _ in 0..6000 {
                crate::testutil::pump();
                if crate::testutil::find_named(w.body.upcast_ref(), "word-verses").is_some() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            assert!(crate::testutil::find_named(w.body.upcast_ref(), "word-from-bible").is_some(), "says where it's from, and how to get the rest");
            assert!(crate::testutil::find_named(w.body.upcast_ref(), "word-puts").is_some());
            let said = crate::testutil::label_texts(w.body.upcast_ref());
            assert!(said.iter().any(|t| t.starts_with("Used 116 times in 1")), "the Bible's own count, not 0: {said:?}");
            assert!(!crate::testutil::has_text(w.body.upcast_ref(), bible_step::CREDIT), "nothing here is STEP's");
        });
    }

    /// A nurse pressed "listeth" and got small print beginning in Greek.
    #[test]
    fn the_word_pressed_heads_the_page_in_plain_english() {
        let e = "θέλω thélō thel'-o; apparently strengthened (as an active option), to be about to:--desire, be disposed (forward), intend, list, X love, + have rather, (be) will (have, -ling, - ling(-ly)). Compare G1014.";
        assert_eq!(in_english(e).unwrap(), "desire, be disposed, intend, list, love, have rather, will");
        assert_eq!(in_english("no list in this one"), None);
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx_with_books();
            let Some(m) = ctx.lib().get("engKJV2006eb") else { return };
            let w = WordStudy::new(&ctx);
            *w.asked.borrow_mut() = Some(("listeth".into(), "John 3:8".into()));
            let puts = translations::puts(&m, "G2309");
            w.say_asked();
            w.show_counted("G2309", None, vec![], Some((m, puts)));
            let body: &gtk::Widget = w.body.upcast_ref();
            assert!(crate::testutil::has_text(body, "“listeth”"));
            let caption = crate::testutil::find_named(body, "word-caption").and_downcast::<gtk::Label>().unwrap();
            assert!(caption.text().contains("“listeth”"), "her word, not “would”: {}", caption.text());
        });
    }

    #[test]
    fn show_all_shows_them_all_200_at_a_time() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx_with_books();
            let Some(m) = ctx.lib().get("engKJV2006eb") else { return };
            let w = WordStudy::new(&ctx);
            let puts = translations::puts(&m, "G2316");
            let list = gtk::Box::new(gtk::Orientation::Vertical, 0);
            w.put_verses(&list, &m, &puts[0], None, "G2316", true);
            let n = translations::verses(&puts[0]).len();
            assert!(n > 2 * SHOW, "{n}");
            let rows = || crate::testutil::descendants(list.upcast_ref()).iter().filter(|x| x.has_css_class("word-verse")).count();
            assert_eq!(rows(), SHOW);
            while let Some(b) = crate::testutil::find_named(list.upcast_ref(), "word-more-verses").and_downcast::<gtk::Button>() {
                b.emit_clicked();
            }
            assert_eq!(rows(), n, "every one, with no end before it");
        });
    }

    #[test]
    fn a_dictionary_s_greek_for_old_computers_is_left_out() {
        assert_eq!(without_beta("ἀγαπάω A)GAPA/W agapáō ag-ap-ah'-o  perhaps from ἄγαν A)/GAN ágan (much) [or compare H5689]"), "ἀγαπάω agapáō ag-ap-ah'-o perhaps from ἄγαν ágan (much) [or compare H5689]");
        assert_eq!(without_beta("the LORD (YHWH) and/or GOD"), "the LORD (YHWH) and/or GOD");
    }

    #[test]
    fn the_kjv_s_own_words_for_agape_by_book_and_verse() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx_with_books();
            let Some(m) = ctx.lib().get("engKJV2006eb") else { return };
            crate::theme::load_css(&ctx); // the bars' own width
            let w = WordStudy::new(&ctx);
            let puts = translations::puts(&m, "G26");
            w.show_counted("G26", Some(lex()), vec![], Some((m, puts)));
            let body: &gtk::Widget = w.body.upcast_ref();
            assert!(crate::testutil::has_text(body, "116 times in the"), "{:?}", crate::testutil::label_texts(body));
            let rows = crate::testutil::find_named(body, "word-puts").unwrap();
            let puts: Vec<gtk::ToggleButton> = crate::testutil::descendants(&rows).into_iter().filter_map(|x| x.downcast().ok()).collect();
            assert_eq!(crate::testutil::label_texts(puts[0].upcast_ref()), ["love", "86"]);
            assert!(puts[0].is_active(), "the most used to begin with");
            let caption = || crate::testutil::find_named(body, "word-caption").and_downcast::<gtk::Label>().unwrap().text().to_string();
            // charity: a bar for each of 27 books, the tallest named
            puts[1].set_active(true);
            assert_eq!(caption(), "1 Corinthians: “charity” 12 of 14");
            let chart = crate::testutil::find_named(body, "word-chart").unwrap();
            let bars: Vec<gtk::Button> = crate::testutil::descendants(&chart).into_iter().filter_map(|x| x.downcast().ok()).collect();
            assert_eq!(bars.len(), 27);
            // the first verse from each book, then all
            let one_each = verse_refs(&w);
            assert_eq!(one_each[..2], ["The first verse from each book", "1 Corinthians 8:1"]);
            let more = crate::testutil::find_named(body, "word-all-verses").and_downcast::<gtk::Button>().unwrap();
            assert!(more.label().unwrap().starts_with("Show All 2"), "{:?}", more.label());
            more.emit_clicked();
            assert!(verse_refs(&w).len() > one_each.len());
            // a bar: that book's verses, each use marked
            bars[6].emit_clicked();
            let refs = verse_refs(&w);
            assert!(refs.iter().all(|r| r.starts_with("1 Corinthians")) && refs.contains(&"1 Corinthians 13:4".to_string()), "{refs:?}");
            // one with none in it says so, and leaves the verses
            bars[0].emit_clicked();
            assert!(caption().starts_with("Matthew: “charity” 0 of"), "{}", caption());
            assert_eq!(verse_refs(&w), refs);
            // 640 px holds it
            assert!(w.root.measure(gtk::Orientation::Horizontal, -1).0 <= 640);
        });
    }
}
