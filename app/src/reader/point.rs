//! What you point at in the text, told in the bar at the bottom: the Greek or
//! Hebrew behind a word, who someone is or where a place is, a footnote's
//! words, and what you've selected. Pointing only tells; a click on the word
//! has the ways on from it.

use super::find::{paint, places_of};
use super::*;
use bible_core::people::{people, Kind as Who};

/// How long the pointer rests on a word before the bar says anything: moving
/// across the page shouldn't make it flicker.
const REST: std::time::Duration = std::time::Duration::from_millis(300);

/// What a place in the text is.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Spot {
    /// a word: which of that word's times in the verse, from 0, and its letters
    Word { word: String, nth: usize, at: (u32, u32) },
    /// a footnote or cross-reference mark: which of the verse's
    Mark(usize),
}

/// What's at a byte of a verse's label, after its number.
pub(super) fn spot_in(text: &str, at: usize) -> Option<Spot> {
    let at = (0..=at.min(text.len())).rev().find(|i| text.is_char_boundary(*i))?;
    // marks stand between thin spaces
    let before = text[..at].matches('\u{2009}').count();
    if before % 2 == 1 || text[at..].starts_with('\u{2009}') {
        return Some(Spot::Mark(before / 2));
    }
    let (a, b) = word_range(text, at)?;
    let word = text[a..b].to_string();
    let nth = whole_words(text, &word).iter().position(|r| *r == (a as u32, b as u32)).unwrap_or(0);
    Some(Spot::Word { word, nth, at: (a as u32, b as u32) })
}

/// Every time a word stands in a text as a word of its own, in any case.
fn whole_words(text: &str, word: &str) -> Vec<(u32, u32)> {
    places_of(text, &word.to_lowercase())
        .into_iter()
        .filter(|(a, b)| word_range(text, *a as usize) == Some((*a as usize, *b as usize)))
        .collect()
}

/// Words that English needs and Greek and Hebrew often leave inside another.
const LITTLE: &[&str] = &[
    "a", "am", "an", "and", "are", "as", "at", "be", "been", "but", "by", "did", "do", "does", "for", "from", "had", "has", "hast", "hath", "have", "he", "her", "him", "his", "i", "in", "into", "is", "it", "its", "may", "me", "might", "my", "not", "of", "on", "or", "our", "shall", "shalt",
    "she", "should", "so", "that", "the", "thee", "their", "them", "they", "thou", "thy", "to", "unto", "upon", "us", "was", "we", "were", "will", "with", "would", "ye", "you", "your", "after", "against", "also", "any", "because", "before", "both", "down", "even", "how", "if", "let", "more", "no", "nor", "now", "one", "out", "over", "own", "some", "such", "than", "then", "there",
    "these", "this", "those", "through", "under", "up", "what", "when", "where", "which", "while", "who", "whom", "whose",
];

/// The original word behind one of a verse's English words. By the Bible's
/// own numbers where it has them, else by the word-for-word English; nothing
/// where that could be two different words.
pub(super) fn behind(words: &[Word], spans: &[bible_sword::markup::Span], word: &str, nth: usize) -> Option<Word> {
    let word = word.to_lowercase();
    let number = |w: &Word| bible_step::plain_strong(&w.strong);
    // one of these, all the same word: the one as far along, where they're as
    // many as the English; else as a dictionary has it, not in a form that
    // may be another verse-half's
    let form = |could: &[&Word], at: usize, of: usize| {
        let first = could.first()?;
        if could.iter().all(|w| w.text == first.text) {
            return Some((*first).clone());
        }
        if could.len() == of {
            return could.get(at).map(|w| (*w).clone());
        }
        Some(Word { text: if first.lemma.is_empty() { first.text.clone() } else { first.lemma.clone() }, translit: String::new(), ..(*first).clone() })
    };
    let has = |text: &str| whole_words(text, &word).len();
    // a little word often has none of its own: "he can" is one Greek word, "to
    // be able", and that isn't what "he" means
    let little = |text: &str| LITTLE.contains(&word.as_str()) && text.to_lowercase().split(|c: char| !c.is_alphabetic()).any(|w| !w.is_empty() && !LITTLE.contains(&w));
    let text: Vec<_> = spans.iter().filter(|s| s.note.is_none() && !s.title).collect();
    if text.iter().any(|s| s.strong.is_some()) {
        let mut left = nth;
        for (i, s) in text.iter().enumerate() {
            let n = has(&s.text);
            if left >= n {
                left -= n;
                continue;
            }
            // (a word the translators added has no number: nothing behind it;
            // and of several words, which one isn't said)
            if s.several || little(&s.text) {
                return None;
            }
            let strong = bible_step::plain_strong(s.strong.as_deref()?);
            let could: Vec<&Word> = words.iter().filter(|w| !w.variant && number(w) == strong).collect();
            // the ASV's "the waters were" has "were" tagged as "water" by
            // itself: a little word is told only where it's what that word says
            if LITTLE.contains(&word.as_str()) && !could.iter().any(|w| has(&w.gloss) > 0 && !little(&w.gloss)) {
                return None;
            }
            let tagged = |s: &&&bible_sword::markup::Span| s.strong.as_deref().is_some_and(|x| bible_step::plain_strong(x) == strong);
            return form(&could, text[..i].iter().filter(tagged).count(), text.iter().filter(tagged).count());
        }
        return None;
    }
    let of: usize = text.iter().map(|s| has(&s.text)).sum();
    let could: Vec<&Word> = words.iter().filter(|w| !w.variant && has(&w.gloss) > 0 && !little(&w.gloss)).collect();
    let same = could.first().is_some_and(|f| could.iter().all(|w| number(w) == number(f)));
    if same { form(&could, nth, of) } else { (could.len() == of).then(|| could.get(nth).map(|w| (*w).clone())).flatten() }
}

fn esc(s: &str) -> String {
    glib::markup_escape_text(s).to_string()
}

/// Who or where a word of a verse is, for the bar.
pub(super) fn who_or_where(book: &str, chapter: u16, v: u16, word: &str) -> Option<String> {
    let t = crate::i18n::t;
    let name = word.trim_end_matches("’s").trim_end_matches("'s").trim_end_matches(['’', '\'']);
    if !name.starts_with(char::is_uppercase) {
        return None;
    }
    let all = people();
    let is = |p: &bible_core::people::Person| p.name == name || p.also.iter().any(|a| a == name);
    let them: Vec<usize> = all.in_verse(book, chapter, v).iter().copied().filter(|i| all.list[*i].kind != Who::God && is(&all.list[*i])).collect();
    // two of the name in one verse: which of them this is can't be told
    if let [one] = them[..] {
        let p = &all.list[one];
        let who = crate::characters::who(p);
        let n = p.refs.len();
        return Some(format!("<b>{}</b>  {}{}{}", esc(&crate::characters::told_apart(p)), esc(&who), if who.is_empty() { "" } else { " · " }, esc(&crate::characters::count(n))));
    }
    let place = bible_core::places::places().in_chapter(book, chapter).into_iter().find(|(p, vs)| vs.contains(&v) && p.name == name)?.0;
    let first = place.first().map(|r| format!(" · {} {r}", t("first named in"))).unwrap_or_default();
    Some(format!("<b>{}</b>  {}{}", esc(place.said()), esc(&t("A place")), esc(&first)))
}

/// The original word, for the bar: as it's written, how it sounds, its number
/// and what it means.
pub(super) fn word_line(english: &str, w: &Word) -> String {
    let means = if w.lemma_gloss.is_empty() { &w.gloss } else { &w.lemma_gloss };
    let sounds = if w.translit.is_empty() { String::new() } else { format!("  <i>{}</i>", esc(&w.translit)) };
    format!("<b>{}</b>  {}{sounds}  {}  “{}”", esc(english), esc(&w.text), esc(&bible_step::plain_strong(&w.strong)), esc(means))
}

/// The byte under a point of a label, if there's text there.
fn byte_at(label: &gtk::Label, x: f64, y: f64) -> Option<usize> {
    let layout = label.layout();
    let (ox, oy) = label.layout_offsets();
    let s = gtk::pango::SCALE as f64;
    let (inside, index, _) = layout.xy_to_index(((x - ox as f64) * s) as i32, ((y - oy as f64) * s) as i32);
    inside.then_some(index as usize)
}

impl Reader {
    /// The bar follows the pointer over this verse.
    pub(super) fn point_at(&self, l: &gtk::Label, v: u16) {
        let m = gtk::EventControllerMotion::new();
        let on: Rc<RefCell<Option<Spot>>> = Rc::default();
        let (w, o) = (self.me.borrow().clone(), on.clone());
        m.connect_motion(move |c, x, y| {
            let (Some(me), Some(l)) = (w.upgrade(), c.widget().and_downcast::<gtk::Label>()) else { return };
            if me.tell_selected(&l, v) {
                o.replace(None);
                return;
            }
            let now = byte_at(&l, x, y).and_then(|at| spot_in(&l.text(), at));
            if *o.borrow() == now {
                return;
            }
            o.replace(now.clone());
            let turn = me.ctx.bar().turn();
            me.tint(&l, v, None);
            let Some(spot) = now else {
                me.ctx.bar().tell(turn, "");
                return;
            };
            let (w, l) = (w.clone(), l.downgrade());
            glib::timeout_add_local_once(REST, move || {
                if let (Some(me), Some(l)) = (w.upgrade(), l.upgrade()) {
                    me.tell_spot(&l, v, spot, turn);
                }
            });
        });
        let (w, o) = (self.me.borrow().clone(), on);
        m.connect_leave(move |c| {
            o.replace(None);
            let (Some(me), Some(l)) = (w.upgrade(), c.widget().and_downcast::<gtk::Label>()) else { return };
            let turn = me.ctx.bar().turn();
            me.tint(&l, v, None);
            if !me.tell_selected(&l, v) {
                me.ctx.bar().tell(turn, "");
            }
        });
        l.add_controller(m);
    }

    /// The word the bar is about, tinted, over what Find marked.
    fn tint(&self, l: &gtk::Label, v: u16, at: Option<(u32, u32)>) {
        paint(l, &places_of(&l.text(), &self.find_words_now()), self.state.borrow().sel == v, at);
    }

    /// The bar says what's selected in a verse, if anything is.
    pub(super) fn tell_selected(&self, l: &gtk::Label, v: u16) -> bool {
        let t = crate::i18n::t;
        let Some((a, b)) = l.selection_bounds().filter(|(a, b)| a != b) else { return false };
        if !self.ctx.config.borrow().bar_shows("selected") {
            return true;
        }
        let chosen: String = l.text().chars().skip(a.min(b) as usize).take((b - a).unsigned_abs() as usize).collect();
        let n = chosen.split(|c: char| !(c.is_alphabetic() || c == '\'' || c == '’')).filter(|w| w.chars().any(char::is_alphabetic)).count();
        let (book, chapter) = {
            let st = self.state.borrow();
            (st.book.clone(), st.chapter)
        };
        let bar = self.ctx.bar();
        bar.tell(bar.turn(), &format!("<b>{}</b>  {n} {}", esc(&Ref::new(&book, chapter, v).to_string()), t(if n == 1 { "word" } else { "words" })));
        true
    }

    /// Says what a place in the text is, and tints its word. What isn't
    /// known, or is switched off, says nothing.
    pub(super) fn tell_spot(self: &Rc<Self>, l: &gtk::Label, v: u16, spot: Spot, turn: u64) {
        let (book, chapter) = {
            let st = self.state.borrow();
            (st.book.clone(), st.chapter)
        };
        let shows = |p: &str| self.ctx.config.borrow().bar_shows(p);
        let (word, nth, at) = match spot {
            Spot::Mark(i) => {
                if shows("notes") {
                    if let Some((_, words)) = self.footnotes(&book, chapter, v).into_iter().find(|(n, _)| *n == i) {
                        self.ctx.bar().tell(turn, &format!("<b>{}</b>  {}", esc(&crate::i18n::t("Footnote")), esc(&words.split_whitespace().collect::<Vec<_>>().join(" "))));
                    }
                }
                return;
            }
            Spot::Word { word, nth, at } => (word, nth, at),
        };
        if !self.ctx.bar().is_turn(turn) {
            return;
        }
        if let Some(who) = shows("names").then(|| who_or_where(&book, chapter, v, &word)).flatten() {
            self.tint(l, v, Some(at));
            self.ctx.bar().tell(turn, &who);
            return;
        }
        let Some(pack) = bible_step::Pack::for_book(&book).filter(|p| shows("words") && bible_step::is_installed(*p)) else {
            self.ctx.bar().tell(turn, "");
            return;
        };
        let spans = self.primary().and_then(|m| m.verse_spans(&book, chapter, v)).unwrap_or_default();
        let (me, l) = (self.clone(), l.downgrade());
        glib::spawn_future_local(async move {
            let il = gtk::gio::spawn_blocking(move || Interlinear::get(pack)).await.ok().flatten();
            let (Some(il), Some(l)) = (il, l.upgrade()) else { return };
            if !me.ctx.bar().is_turn(turn) {
                return;
            }
            let found = behind(il.verse(&book, chapter, v), &spans, &word, nth);
            if found.is_some() {
                me.tint(&l, v, Some(at));
            }
            me.ctx.bar().tell(turn, &found.map(|w| word_line(&word, &w)).unwrap_or_default());
        });
    }

    /// At the head of a click's menu, the ways on from the word clicked: who
    /// it is, its word study, and a search for it.
    pub(super) fn word_ways(self: &Rc<Self>, pop: &gtk::Popover, v: u16, word: &str) -> gtk::Box {
        let t = crate::i18n::t;
        let (book, chapter) = {
            let st = self.state.borrow();
            (st.book.clone(), st.chapter)
        };
        // a card: the word and what it is, which opens it; beside it, its
        // other ways on
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        row.set_widget_name("word-ways");
        row.add_css_class("word-top");
        let card = |icon: &str, title: &str, says: &str, id: &str, tip: String| {
            let words = gtk::Box::new(gtk::Orientation::Vertical, 0);
            words.set_hexpand(true);
            words.append(&gtk::Label::builder().label(title).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["word-title", "serif"]).build());
            if !says.is_empty() {
                words.append(&gtk::Label::builder().label(says).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).max_width_chars(34).css_classes(["caption", "dim-label"]).build());
            }
            let inside = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            inside.append(&gtk::Image::from_icon_name(icon));
            inside.append(&words);
            let b = gtk::Button::builder().child(&inside).hexpand(true).tooltip_text(&tip).css_classes(["flat"]).build();
            b.update_property(&[gtk::accessible::Property::Label(&format!("{tip}. {says}"))]);
            b.set_widget_name(id);
            b
        };
        let small = |icon: &str, tip: String, id: &str| {
            let b = gtk::Button::builder().icon_name(icon).tooltip_text(&tip).valign(gtk::Align::Center).css_classes(["flat"]).build();
            b.update_property(&[gtk::accessible::Property::Label(&tip)]);
            b.set_widget_name(id);
            b
        };
        let name = word.trim_end_matches("’s").trim_end_matches("'s");
        let all = people();
        let who = named_in(&book, chapter, v, Some(name)).into_iter().filter(|(i, _)| all.list[*i].name == name || all.list[*i].also.iter().any(|a| a == name)).collect::<Vec<_>>();
        for (i, called) in &who {
            let (c, p, i) = (self.ctx.clone(), pop.clone(), *i);
            // (one of two of the name is told apart by who they are)
            let b = card("avatar-default-symbolic", called, &crate::characters::who(&all.list[i]), "way-who", format!("{} {called}", t("Who is")));
            b.connect_clicked(move |_| {
                p.popdown();
                let c = c.clone();
                glib::idle_add_local_once(move || c.open_character(i));
            });
            row.append(&b);
        }
        let study_tip = format!("{} “{word}”", t("Word study:"));
        let study = if who.is_empty() {
            // what the bar has just said of it, where it knew
            let told = self.ctx.bar().told();
            let says = told.strip_prefix(word).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| t("Word study"));
            card(crate::article::ICON, word, &says, "way-study", study_tip)
        } else {
            small(crate::article::ICON, study_tip, "way-study")
        };
        row.append(&study);
        let (me, p, w) = (self.clone(), pop.clone(), word.to_string());
        study.connect_clicked(move |_| {
            p.popdown();
            me.word_study_for(v, &w);
        });
        let (me, p, w) = (self.clone(), pop.clone(), word.to_string());
        let find = small("system-search-symbolic", format!("{} “{word}”", t("Search the Bible for")), "way-search");
        row.append(&find);
        find.connect_clicked(move |_| {
            p.popdown();
            me.ctx.open_search(&w);
        });
        row
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{ctx, descendants, find_named, gtk_test, pump};

    fn word(strong: &str, gloss: &str) -> Word {
        Word { strong: strong.into(), gloss: gloss.into(), ..Default::default() }
    }

    #[test]
    fn a_word_a_mark_and_the_space_between_are_told_apart() {
        let text = "16  For God so loved\u{2009}a\u{2009} the world, God\u{2009}b\u{2009}";
        let at = |w: &str| text.find(w).unwrap();
        assert!(matches!(spot_in(text, at("loved") + 2), Some(Spot::Word { word, nth: 0, .. }) if word == "loved"));
        assert_eq!(spot_in(text, at("\u{2009}a") + 3), Some(Spot::Mark(0)));
        assert_eq!(spot_in(text, at("\u{2009}b")), Some(Spot::Mark(1)));
        assert!(matches!(spot_in(text, text.rfind("God").unwrap()), Some(Spot::Word { nth: 1, .. })), "the second God");
        assert_eq!(spot_in(text, 1), None, "the verse's number isn't a word");
    }

    #[test]
    fn a_word_that_could_be_two_isnt_guessed() {
        // John 21:15: "lovest" is one Greek word there, "love" another
        let words = [word("G0025", "do you love"), word("G5368", "I love"), word("G0025G", "love")];
        assert!(behind(&words[..2], &[], "love", 0).is_none(), "two words, one time in English: which isn't known");
        let one = [word("G0025", "loved"), word("G0025G", "loved")];
        assert_eq!(behind(&one, &[], "Loved", 1).unwrap().strong, "G0025", "the same word twice is that word");
        let span = |t: &str, s: Option<&str>| bible_sword::markup::Span { text: t.into(), strong: s.map(Into::into), ..Default::default() };
        let spans = [span("I love", Some("G5368")), span(" and love", Some("G25")), span(" love", None)];
        assert_eq!(behind(&words, &spans, "love", 0).unwrap().strong, "G5368");
        assert_eq!(behind(&words, &spans, "love", 1).unwrap().strong, "G0025");
        assert!(behind(&words, &spans, "love", 2).is_none(), "a word the translators added");
    }

    #[test]
    fn a_word_is_told_in_its_own_form_or_the_dictionary_s() {
        let w = |strong: &str, text: &str| Word { strong: strong.into(), text: text.into(), lemma: "λόγος".into(), translit: "x".into(), ..Default::default() };
        let words = [w("G3588", "ὁ"), w("G3056", "λόγος"), w("G3056", "λόγον")];
        let span = |t: &str, s: &str, several| bible_sword::markup::Span { text: t.into(), strong: Some(s.into()), several, ..Default::default() };
        let two = [span("the Word", "G3056", false), span(" and the Word", "G3056", false)];
        assert_eq!(behind(&words, &two, "word", 0).unwrap().text, "λόγος");
        assert_eq!(behind(&words, &two, "word", 1).unwrap().text, "λόγον", "the second one's own form");
        let one = behind(&words, &two[..1], "word", 0).unwrap();
        assert_eq!((one.text.as_str(), one.translit.as_str()), ("λόγος", ""), "which form isn't known: the dictionary's");
        assert!(behind(&words, &[span("the Word was", "G3056", true)], "word", 0).is_none(), "tagged with two words");
    }

    #[test]
    fn a_little_word_inside_another_isnt_given_its_meaning() {
        // John 3:5, "he can not": pointing at "he" said "be able"
        let words = [word("G1410", "he is able"), word("G3588", "the"), word("G2532", "and"), word("G1080", "that which has been born")];
        assert!(behind(&words, &[], "which", 0).is_none(), "John 3:6");
        assert_eq!(behind(&words, &[], "born", 0).unwrap().strong, "G1080");
        assert!(behind(&words, &[], "he", 0).is_none());
        assert_eq!(behind(&words, &[], "able", 0).unwrap().strong, "G1410");
        assert_eq!(behind(&words, &[], "and", 0).unwrap().strong, "G2532", "one that has its own word");
        let spans = [bible_sword::markup::Span { text: "he can".into(), strong: Some("G1410".into()), ..Default::default() }];
        assert!(behind(&words, &spans, "he", 0).is_none());
        assert_eq!(behind(&words, &spans, "can", 0).unwrap().strong, "G1410");
    }

    /// The owner's picture of Genesis 8:7 in the ASV: "were … “water”".
    #[test]
    fn a_little_word_tagged_with_the_word_beside_it_isnt_that_word() {
        let words = [word("H4325", "the waters"), word("H1961", "were")];
        let span = |t: &str, s: &str| bible_sword::markup::Span { text: t.into(), strong: Some(s.into()), ..Default::default() };
        let spans = [span("waters", "H4325"), span(" were", "H4325"), span(" were", "H1961")];
        assert!(behind(&words, &spans, "were", 0).is_none());
        assert_eq!(behind(&words, &spans, "were", 1).unwrap().strong, "H1961");
        assert_eq!(behind(&words, &spans, "waters", 0).unwrap().strong, "H4325");
    }

    #[test]
    fn names_are_told_from_who_the_verse_names() {
        let nico = who_or_where("John", 3, 1, "Nicodemus").expect("Nicodemus is in John 3:1");
        assert!(nico.contains("<b>Nicodemus</b>"), "{nico}");
        assert!(who_or_where("Matt", 2, 1, "Bethlehem").is_some_and(|w| w.contains("A place")), "a place");
        assert!(who_or_where("John", 3, 16, "world").is_none(), "no name");
        assert!(who_or_where("John", 3, 16, "Nicodemus").is_none(), "not named in that verse");
    }

    #[test]
    fn resting_on_a_name_tells_in_the_bar_and_a_switch_stops_it() {
        gtk_test(|| {
            let c = ctx();
            c.config.borrow_mut().bible = "engKJV2006eb".into();
            let r = Reader::new(&c);
            r.open(&Ref::new("John", 3, 1));
            pump();
            let row = r.row_for(1).unwrap();
            let l = super::find::scripture_labels(row.upcast_ref()).remove(0);
            let spot = spot_in(&l.text(), l.text().find("Nicodemus").unwrap()).unwrap();
            let turn = c.bar().turn();
            r.tell_spot(&l, 1, spot.clone(), turn);
            assert!(c.bar().told().starts_with("Nicodemus"), "{}", c.bar().told());
            assert!(l.attributes().is_some(), "the word is tinted");
            // gone from it: a late answer isn't told
            c.bar().tell(turn, "");
            c.bar().turn();
            r.tell_spot(&l, 1, spot.clone(), turn);
            assert_eq!(c.bar().told(), "");
            c.config.borrow_mut().set_bar_shows("names", false);
            let turn = c.bar().turn();
            r.tell_spot(&l, 1, spot, turn);
            assert_eq!(c.bar().told(), "", "switched off");
        });
    }

    #[test]
    fn a_click_on_a_word_has_the_ways_on_from_it() {
        gtk_test(|| {
            let c = ctx();
            c.config.borrow_mut().bible = "engKJV2006eb".into();
            let r = Reader::new(&c);
            let _w = crate::testutil::in_window(&r.widget());
            r.open(&Ref::new("John", 3, 1));
            pump();
            r.pressed.replace(Some(("Nicodemus".into(), 60)));
            r.verse_clicked_v(1);
            let row = r.row_for(1).unwrap();
            let ways = find_named(row.upcast_ref(), "word-ways").expect("the word's ways on");
            let ids: Vec<String> = descendants(&ways).iter().filter(|w| w.is::<gtk::Button>()).map(|w| w.widget_name().to_string()).collect();
            assert_eq!(ids, ["way-who", "way-study", "way-search"]);
            // nothing is there twice: he isn't among the others it names
            let others = find_named(row.upcast_ref(), "verse-named");
            assert!(others.is_none_or(|o| !crate::testutil::has_text(&o, "Nicodemus")));
            // another verse, by the keyboard: no word was clicked
            r.verse_clicked_v(2);
            assert!(find_named(r.row_for(2).unwrap().upcast_ref(), "word-ways").is_none());
        });
    }
}
