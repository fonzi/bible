//! What there is to get besides the works in your sources' catalogue: the
//! interlinear, the church fathers, the encyclopedias' articles, the
//! children's stories and the audio. All of it is under Browse; under
//! Installed is only what's here.

use super::*;
use crate::i18n::t;
use crate::jobs::Item;
use crate::shelf::{self, Kind as About, One};
use crate::wiki::From;
use std::collections::HashSet;

pub const WORDS: u8 = 100;
pub const FATHERS: u8 = 101;
pub const WIKIPEDIA: u8 = 102;
pub const BRITANNICA: u8 = 103;
pub const STORIES: u8 = 104;
pub const AUDIO: u8 = 105;
pub const KINDS: [u8; 6] = [WORDS, FATHERS, WIKIPEDIA, BRITANNICA, STORIES, AUDIO];
/// So many of a long list at a time.
const SOME: usize = 20;
/// About how large a story's recording is.
const STORY: u64 = 1_900_000;

pub fn name(k: u8) -> String {
    match k {
        WORDS => t("Interlinear · STEP Bible"),
        FATHERS => t("Church fathers"),
        WIKIPEDIA => crate::article::articles_of(From::Wikipedia),
        BRITANNICA => crate::article::articles_of(From::Britannica),
        STORIES => t("Stories for children"),
        _ => t("Audio Bibles"),
    }
}

pub fn icon(k: u8) -> &'static str {
    match k {
        WORDS => "bibleapp-words-symbolic",
        FATHERS => "bibleapp-books-symbolic",
        WIKIPEDIA | BRITANNICA => "accessories-dictionary-symbolic",
        STORIES => "bibleapp-cap-symbolic",
        _ => "audio-headphones-symbolic",
    }
}

/// How many there are to have.
pub fn count(k: u8) -> usize {
    // (of most people it isn't known till it's asked: those aren't counted)
    let articles = |from| shelf::KINDS.iter().map(|a| shelf::of(from, *a).iter().filter(|o| o.sure).count()).sum();
    match k {
        WORDS => bible_step::Pack::all().len(),
        FATHERS => crate::fathers_data::VOLUMES.len(),
        WIKIPEDIA => articles(From::Wikipedia),
        BRITANNICA => articles(From::Britannica),
        // (and the Bible in easy words)
        STORIES => crate::stories::TITLES.len() + 2, // the pictures and the easy Bible
        _ => bible_core::audio::SOURCES.iter().map(|s| chapters(s).len()).sum(),
    }
}

fn esc(s: &str) -> String {
    glib::markup_escape_text(s).to_string()
}

/// Every chapter a recording has: (book, chapter, where it is).
fn chapters(src: &'static bible_core::audio::AudioSource) -> Vec<(String, u16, String)> {
    bible_core::v11n::kjv().books.iter().flat_map(|b| (1..=b.chapters()).map(|c| (b.osis.clone(), c))).filter_map(|(b, c)| src.url(&b, c).map(|u| (b, c, u))).collect()
}

fn chapter_item(src: &'static bible_core::audio::AudioSource, b: &str, c: u16, url: &str) -> Item {
    let (book, url) = (b.to_string(), url.to_string());
    Item {
        key: format!("audio:{}:{b}:{c}", src.id),
        name: format!("{} {c}", bible_core::Ref::new(b, c, 0).book_name()),
        bytes: None,
        ask: Some(url.clone()),
        wait: 0,
        get: Arc::new(move || bible_sword::install::download_file(&url, &bible_core::audio::path(src, &book, c), &mut |_, _| {}).map(|_| ()).map_err(|e| e.to_string())),
    }
}

fn story_item(n: usize) -> Item {
    Item {
        key: format!("story:{n}"),
        name: format!("{} {n}, {}", t("Story"), t("read aloud")),
        bytes: Some(STORY),
        ask: None,
        wait: 0,
        get: Arc::new(move || crate::stories::fetch_heard(n).map(|_| ())),
    }
}

/// The group, with nothing in it yet.
fn group(title: &str, says: &str) -> adw::PreferencesGroup {
    adw::PreferencesGroup::builder().title(esc(title)).description(esc(says)).build()
}

impl LibraryView {
    /// One thing to download, with its button; or that it's here.
    fn get_row(&self, title: &str, says: &str, item: Item, icon: &'static str, here: bool) -> adw::ActionRow {
        let row = adw::ActionRow::builder().title(esc(title)).subtitle(esc(says)).subtitle_lines(2).build();
        let btn = gtk::Button::builder().valign(gtk::Align::Center).build();
        let done = |b: &gtk::Button| {
            b.set_label(&t("Downloaded"));
            b.add_css_class("flat");
            b.set_sensitive(false);
        };
        if here {
            done(&btn);
        } else {
            btn.set_label(&t("Download"));
            btn.update_property(&[gtk::accessible::Property::Label(&format!("{}: {title}", t("Download")))]);
        }
        row.add_suffix(&crate::jobs::strip(&item.key, Some(&btn)));
        row.add_suffix(&btn);
        let c = self.ctx.clone();
        btn.connect_clicked(move |b| {
            if c.config.borrow().offline {
                return c.toast(&t("Work offline is on. Turn it off in Preferences to download."));
            }
            b.set_sensitive(false);
            let (c, b, i) = (c.clone(), b.clone(), item.clone());
            glib::spawn_future_local(async move {
                let j = i.clone();
                let r = gio::spawn_blocking(move || crate::jobs::run(&j.key, &j.name, icon, j.bytes, || (j.get)())).await.unwrap_or_else(|_| Err(t("The download stopped unexpectedly.")));
                match r {
                    Ok(()) => {
                        done(&b);
                        if i.key.starts_with("module:") {
                            c.rescan();
                        }
                    }
                    Err(e) => {
                        b.set_sensitive(true);
                        if !crate::jobs::is_stopped(&e) {
                            b.set_label(&t("Try again"));
                            // (there being no article is said as it is)
                            c.toast(&if e.contains(&i.name) { e } else { crate::ctx::download_error(&e) });
                        }
                    }
                }
            });
        });
        row
    }

    /// A list that opens, and is made when it does: long ones a part at a
    /// time, with a way to find one.
    fn long(&self, id: &str, title: &str, says: &str, n: usize, names: Rc<dyn Fn(usize) -> String>, row: Rc<dyn Fn(&LibraryView, usize) -> gtk::Widget>) -> adw::ExpanderRow {
        let exp = adw::ExpanderRow::builder().title(esc(title)).subtitle(esc(says)).build();
        exp.set_widget_name(id);
        let (w, id2) = (self.me.borrow().clone(), id.to_string());
        let made = std::cell::Cell::new(false);
        let fill = move |exp: &adw::ExpanderRow| {
            let Some(v) = w.upgrade() else { return };
            if !exp.is_expanded() {
                v.opened.borrow_mut().remove(&id2);
                return;
            }
            let (limit, asked) = v.opened.borrow_mut().entry(id2.clone()).or_insert((SOME, String::new())).clone();
            if made.replace(true) {
                return;
            }
            let look = gtk::SearchEntry::builder().placeholder_text(t("Find one")).text(asked).margin_top(8).margin_bottom(8).margin_start(12).margin_end(12).build();
            look.set_widget_name("find-one");
            if n > SOME {
                exp.add_row(&adw::PreferencesRow::builder().child(&look).activatable(false).build());
            }
            let limit = Rc::new(std::cell::Cell::new(limit));
            let rows: Rc<RefCell<Vec<gtk::Widget>>> = Rc::default();
            let draw: Rc<RefCell<Option<Rc<dyn Fn()>>>> = Rc::default();
            let (e, l, li, me, id3, names, row, d) = (exp.downgrade(), look.clone(), limit.clone(), w.clone(), id2.clone(), names.clone(), row.clone(), Rc::downgrade(&draw));
            let f: Rc<dyn Fn()> = Rc::new(move || {
                let (Some(e), Some(v)) = (e.upgrade(), me.upgrade()) else { return };
                for r in rows.take() {
                    e.remove(&r);
                }
                let q = bible_sword::fold(l.text().trim());
                if let Some(o) = v.opened.borrow_mut().get_mut(&id3) {
                    *o = (li.get(), l.text().to_string());
                }
                let fit: Vec<usize> = (0..n).filter(|i| q.is_empty() || bible_sword::fold(&names(*i)).contains(&q)).collect();
                let mut new = vec![];
                for i in fit.iter().take(li.get()) {
                    new.push(row(&v, *i));
                }
                if fit.len() > li.get() || fit.is_empty() {
                    let b = gtk::Button::builder().css_classes(["flat"]).build();
                    if fit.is_empty() {
                        b.set_label(&t("Nothing matches your search."));
                        b.set_sensitive(false);
                    } else {
                        b.set_label(&format!("{} · {} {}", t("Show more"), fit.len() - li.get(), t("left")));
                    }
                    b.set_widget_name("show-more");
                    let (li, d) = (li.clone(), d.clone());
                    b.connect_clicked(move |_| {
                        li.set(li.get() + 5 * SOME);
                        // (not from inside the row that goes)
                        let d = d.clone();
                        glib::idle_add_local_once(move || {
                            if let Some(f) = d.upgrade().and_then(|d| d.borrow().clone()) {
                                f();
                            }
                        });
                    });
                    new.push(adw::PreferencesRow::builder().child(&b).activatable(false).build().upcast());
                }
                for r in &new {
                    e.add_row(r);
                }
                rows.replace(new);
            });
            f();
            draw.replace(Some(f));
            let li = limit.clone();
            // (the entry keeps it all as long as it's there itself)
            look.connect_search_changed(move |_| {
                li.set(SOME);
                if let Some(f) = draw.borrow().clone() {
                    f();
                }
            });
        };
        let open = self.opened.borrow().contains_key(id);
        exp.connect_expanded_notify(fill);
        exp.set_expanded(open);
        exp
    }

    /// "Download All" at the end of a list's heading.
    fn all_of(&self, exp: &adw::ExpanderRow, what: &str, icon: &'static str, label: &str, items: Vec<Item>) {
        if items.is_empty() {
            return;
        }
        let b = gtk::Button::builder().label(t(label)).valign(gtk::Align::Center).css_classes(["flat"]).build();
        b.set_widget_name("get-these");
        b.update_property(&[gtk::accessible::Property::Label(&format!("{}: {what}", t(label)))]);
        exp.add_suffix(&crate::jobs::strip(&format!("all:{what}"), Some(&b)));
        exp.add_suffix(&b);
        let (c, what) = (self.ctx.clone(), what.to_string());
        b.connect_clicked(move |_| crate::jobs::begin(&c, &what, icon, &t("all downloaded"), items.clone()));
    }

    /// Everything of a kind there is to have, for Browse.
    pub(super) fn to_get(&self, k: u8) -> Vec<adw::PreferencesGroup> {
        match k {
            WORDS => vec![self.words()],
            FATHERS => vec![self.fathers()],
            WIKIPEDIA => vec![self.articles(From::Wikipedia)],
            BRITANNICA => vec![self.articles(From::Britannica)],
            STORIES => vec![self.stories()],
            _ => bible_core::audio::SOURCES.iter().map(|s| self.audio(s)).collect(),
        }
    }

    /// The same, for what's typed in Browse's search.
    pub(super) fn found(&self, q: &str) -> Vec<adw::PreferencesGroup> {
        let q = bible_sword::fold(q);
        let fits = |s: &str| bible_sword::fold(s).contains(&q);
        let mut out = vec![];
        let volumes: Vec<_> = crate::fathers_data::VOLUMES.iter().filter(|v| fits(v.2)).collect();
        if !volumes.is_empty() {
            let g = group(&name(FATHERS), "");
            for v in volumes {
                g.add(&self.volume_row(v.0, v.2));
            }
            out.push(g);
        }
        let here: HashSet<String> = crate::wiki::keys().into_iter().collect();
        for (from, k) in [(From::Wikipedia, WIKIPEDIA), (From::Britannica, BRITANNICA)] {
            let ones: Vec<One> = shelf::KINDS.iter().flat_map(|a| shelf::of(from, *a).iter().filter(|o| fits(&o.title)).cloned().collect::<Vec<_>>()).collect();
            if ones.is_empty() {
                continue;
            }
            let more = if ones.len() > SOME { format!("{} {} {}", SOME, t("of"), ones.len()) } else { String::new() };
            let g = group(&name(k), &more);
            for o in ones.iter().take(SOME) {
                g.add(&self.article_row(o, here.contains(&o.key)));
            }
            out.push(g);
        }
        let told: Vec<usize> = (1..=crate::stories::TITLES.len()).filter(|n| fits(crate::stories::TITLES[n - 1])).collect();
        if !told.is_empty() {
            let g = group(&name(STORIES), "");
            for n in told {
                g.add(&self.story_row(n));
            }
            out.push(g);
        }
        out
    }

    fn article_row(&self, o: &One, here: bool) -> adw::ActionRow {
        self.get_row(&o.title, &o.says, o.item(None), crate::article::ICON, here)
    }

    /// An encyclopedia's articles, by what they're about.
    fn articles(&self, from: From) -> adw::PreferencesGroup {
        let title = crate::article::articles_of(from);
        let g = group(&title, &t("On the books, people, writers and events of the Bible. Each downloads once, with its pictures, and reads offline where the app speaks of it."));
        let here: HashSet<String> = crate::wiki::keys().into_iter().collect();
        for a in shelf::KINDS {
            let all = shelf::of(from, a);
            if all.is_empty() {
                continue;
            }
            let n = all.iter().filter(|o| here.contains(&o.key)).count();
            let mut says = format!("{} · {n} {}", crate::crossrefs_data::grouped(all.len()), t("downloaded"));
            if matches!(a, About::People | About::Others) {
                says.push_str(&format!("\n{}", t("Each is looked for as you ask: the lesser known may have no article")));
            }
            let (names, rows) = (all.clone(), all.clone());
            let exp = self.long(&format!("{from:?}-{a:?}"), &a.name(), &says, all.len(), Rc::new(move |i| names[i].title.clone()), Rc::new(move |v, i| v.article_row(&rows[i], crate::wiki::have(&rows[i].key)).upcast()));
            if !matches!(a, About::People | About::Others) {
                let items = all.iter().filter(|o| o.sure && !here.contains(&o.key)).map(|o| o.item(None)).collect();
                self.all_of(&exp, &format!("{title}, {}", a.name()), crate::article::ICON, "Download All", items);
            }
            g.add(&exp);
        }
        g
    }

    fn story_row(&self, n: usize) -> adw::ActionRow {
        let says = format!("{} {} · {} {}", t("Read by"), crate::stories::READER, t("about"), bible_core::audio::size(STORY));
        self.get_row(&format!("{n}. {}", crate::stories::TITLES[n - 1]), &says, story_item(n), icon(STORIES), crate::stories::heard(n).exists())
    }

    /// The children's stories: the words and pictures, then a recording of each.
    fn stories(&self) -> adw::PreferencesGroup {
        use crate::stories;
        let title = name(STORIES);
        let g = group(&title, stories::CREDIT);
        let all = Item { key: "stories".into(), name: title.clone(), bytes: Some(stories::BYTES), ask: None, wait: 0, get: Arc::new(stories::fetch) };
        let whole = stories::whole();
        let easy = Item { key: format!("module:{}", stories::EASY), name: t("Bible in Basic English"), bytes: Some(stories::EASY_BYTES), ask: None, wait: 0, get: Arc::new(stories::get_easy) };
        let has_easy = self.ctx.lib().get(stories::EASY).is_some();
        let mut items = if whole { vec![] } else { vec![all.clone()] };
        if !has_easy {
            items.push(easy.clone());
        }
        items.extend((1..=stories::TITLES.len()).filter(|n| !stories::heard(*n).exists()).map(story_item));
        crate::jobs::offer(&self.ctx, &g, &title, icon(STORIES), items);
        let row = self.get_row(&t("All fifty stories, with their pictures"), &format!("{} {}", t("about"), bible_core::audio::size(stories::BYTES)), all, icon(STORIES), whole);
        row.set_widget_name("stories-all");
        g.add(&row);
        let row = self.get_row(&easy.name.clone(), &format!("{} · {} {}", t("The whole Bible in about a thousand easy words"), t("about"), bible_core::audio::size(stories::EASY_BYTES)), easy, "bibleapp-book-symbolic", has_easy);
        row.set_widget_name("stories-easy");
        g.add(&row);
        for n in 1..=stories::TITLES.len() {
            g.add(&self.story_row(n));
        }
        g
    }

    /// A recording of the Bible, book by book.
    fn audio(&self, src: &'static bible_core::audio::AudioSource) -> adw::PreferencesGroup {
        use bible_core::audio;
        let title = format!("Audio · {}", src.title);
        let g = group(&title, &format!("{} {}. {}", t("Read by"), src.narrator, src.licence));
        let mut books: Vec<(String, Vec<(u16, String)>)> = vec![];
        for (b, c, url) in chapters(src) {
            match books.last_mut() {
                Some((k, v)) if *k == b => v.push((c, url)),
                _ => books.push((b, vec![(c, url)])),
            }
        }
        let all = books.iter().flat_map(|(b, v)| v.iter().filter(|(c, _)| !audio::is_downloaded(src, b, *c)).map(|(c, u)| chapter_item(src, b, *c, u))).collect();
        crate::jobs::offer(&self.ctx, &g, &title, icon(AUDIO), all);
        for (b, chs) in books {
            let book = bible_core::Ref::new(&b, 1, 0).book_name().to_string();
            let left: Vec<Item> = chs.iter().filter(|(c, _)| !audio::is_downloaded(src, &b, *c)).map(|(c, u)| chapter_item(src, &b, *c, u)).collect();
            let says = format!("{} {} · {} {}", chs.len(), t(if chs.len() == 1 { "chapter" } else { "chapters" }), chs.len() - left.len(), t("downloaded"));
            let (n, name2, chs) = (chs.len(), book.clone(), Rc::new(chs));
            let (names, c2, b2) = (chs.clone(), chs.clone(), b.clone());
            let exp = self.long(
                &format!("audio-{}-{b}", src.id),
                &book,
                &says,
                n,
                Rc::new(move |i| names[i].0.to_string()),
                Rc::new(move |v, i| {
                    let (c, url) = &c2[i];
                    v.get_row(&format!("{name2} {c}"), "", chapter_item(src, &b2, *c, url), icon(AUDIO), audio::is_downloaded(src, &b2, *c)).upcast()
                }),
            );
            self.all_of(&exp, &format!("{book} · {}", t("read aloud")), icon(AUDIO), "Whole Book", left);
            g.add(&exp);
        }
        g
    }

    /// Greek and Hebrew word by word.
    fn words(&self) -> adw::PreferencesGroup {
        let g = group(&name(WORDS), &t("Greek and Hebrew word by word, with glosses, grammar and a brief lexicon. Data from STEP Bible (Tyndale House, Cambridge), CC BY 4.0."));
        for pack in bible_step::Pack::all() {
            g.add(&self.pack_row(pack));
        }
        let items = bible_step::Pack::all()
            .into_iter()
            .filter(|p| !bible_step::is_installed(*p))
            .map(|p| Item {
                key: format!("pack:{}", p.id()),
                name: p.title().to_string(),
                bytes: Some(p.bytes()),
                ask: None,
                wait: 0,
                get: Arc::new(move || bible_step::download(p, &mut |_, _| {}).map_err(|e| e.to_string())),
            })
            .collect();
        crate::jobs::offer(&self.ctx, &g, &name(WORDS), icon(WORDS), items);
        g
    }

    fn pack_row(&self, pack: bible_step::Pack) -> adw::ActionRow {
        let installed = bible_step::is_installed(pack);
        let row = adw::ActionRow::builder()
            .title(pack.title())
            .subtitle(if installed { crate::i18n::ts("Installed · works offline") } else {
                pack.description()
            })
            .build();
        row.set_subtitle_lines(3);
        let btn = gtk::Button::with_label(if installed { crate::i18n::ts("Remove") } else { crate::i18n::ts("Download") });
        btn.set_valign(gtk::Align::Center);
        row.add_suffix(&crate::jobs::strip(&format!("pack:{}", pack.id()), Some(&btn)));
        if installed {
            btn.add_css_class("flat");
        }
        let ctx = self.ctx.clone();
        btn.connect_clicked(move |b| {
            if bible_step::is_installed(pack) {
                if !b.has_css_class("destructive-action") {
                    b.set_label(crate::i18n::t("Confirm remove").as_str());
                    b.add_css_class("destructive-action");
                    b.remove_css_class("flat");
                    return;
                }
                let _ = bible_step::remove(pack);
                ctx.toast(&format!("Removed: {}", pack.title()));
                ctx.refresh_all();
                return;
            }
            b.set_sensitive(false);
            b.set_label(crate::i18n::t("Downloading").as_str());
            let ctx = ctx.clone();
            let b = b.clone();
            glib::spawn_future_local(async move {
                let res = gio::spawn_blocking(move || {
                    crate::jobs::run(&format!("pack:{}", pack.id()), pack.title(), "bibleapp-words-symbolic", Some(pack.bytes()), || bible_step::download(pack, &mut |_, _| {}))
                })
                .await;
                match res {
                    Ok(Ok(())) => {
                        ctx.toast(&format!("Downloaded: {}", pack.title()));
                        ctx.refresh_all();
                    }
                    Ok(Err(e)) => {
                        b.set_sensitive(true);
                        b.set_label(crate::i18n::t("Try again").as_str());
                        ctx.toast_download_failed(&e.to_string());
                    }
                    Err(_) => {
                        b.set_sensitive(true);
                        b.set_label(crate::i18n::t("Try again").as_str());
                    }
                }
            });
        });
        row.add_suffix(&btn);
        row
    }

    /// A group of what's here, for Installed.
    fn here(&self, k: u8, title: &str, says: &str) -> adw::PreferencesGroup {
        let g = group(title, says);
        g.set_widget_name("libgroup");
        self.mark(&g, format!("k{k}"), None);
        g
    }

    pub(super) fn have_words(&self) {
        let mine: Vec<_> = bible_step::Pack::all().into_iter().filter(|p| bible_step::is_installed(*p)).collect();
        if mine.is_empty() {
            return;
        }
        let g = self.here(WORDS, &name(WORDS), "");
        for p in mine {
            g.add(&self.pack_row(p));
        }
        self.installed.add(&g);
    }

    pub(super) fn have_fathers(&self) {
        let mine: Vec<_> = crate::fathers_data::VOLUMES.iter().filter(|v| crate::fathers_data::is_installed(v.0)).collect();
        if mine.is_empty() {
            return;
        }
        let g = self.here(FATHERS, &name(FATHERS), "");
        for v in mine {
            g.add(&self.volume_row(v.0, v.2));
        }
        self.installed.add(&g);
    }

    /// The articles you've downloaded, wherever in the app that was.
    pub(super) fn have_articles(&self) {
        *self.articles.borrow_mut() = crate::wiki::keys();
        let all = crate::wiki::all();
        for (from, k) in [(From::Wikipedia, WIKIPEDIA), (From::Britannica, BRITANNICA)] {
            let mut mine: Vec<&crate::wiki::Saved> = all.iter().filter(|a| a.from == from).collect();
            if mine.is_empty() {
                continue;
            }
            // by what they're about, and by title within that
            mine.sort_by_key(|a| shelf::KINDS.iter().position(|x| *x == shelf::kind_of(&a.key)));
            let title = name(k);
            let took: u64 = mine.iter().map(|a| a.bytes).sum();
            let g = self.here(k, &title, &format!("{} {} · {}", t("Press one to read it."), mine.len(), bible_core::audio::size(took)));
            for a in &mine {
                let row = adw::ActionRow::builder()
                    .title(glib::markup_escape_text(&a.title).as_str())
                    .subtitle(glib::markup_escape_text(&format!("{} · {} · {}{}", article_on(&a.key), bible_core::audio::size(a.bytes), a.fetched, if a.checked.is_empty() { String::new() } else { format!(" · {} {}", t("still the newest on"), a.checked) })).as_str())
                    .activatable(true)
                    .build();
                let (c, k) = (self.ctx.clone(), a.key.clone());
                row.connect_activated(move |_| crate::article::open(&c, &k));
                let rm = gtk::Button::builder().icon_name("user-trash-symbolic").valign(gtk::Align::Center).css_classes(["flat"]).tooltip_text(t("Remove this article")).build();
                let (c, k) = (self.ctx.clone(), a.key.clone());
                rm.connect_clicked(move |_| {
                    crate::wiki::remove(&k);
                    c.refresh_all();
                });
                let up = gtk::Button::builder().icon_name("view-refresh-symbolic").valign(gtk::Align::Center).css_classes(["flat"]).tooltip_text(t("Get it again, if there’s a newer one")).build();
                up.set_widget_name("article-newer");
                let (c, k, ti) = (self.ctx.clone(), a.key.clone(), a.title.clone());
                up.connect_clicked(move |_| {
                    if c.config.borrow().offline {
                        return c.toast(&t("Work offline is on. Turn it off in Preferences to download."));
                    }
                    let (c, k, ti) = (c.clone(), k.clone(), ti.clone());
                    glib::spawn_future_local(async move {
                        match crate::article::get_newer(k, ti.clone()).await {
                            Ok(new) => c.toast(&format!("{ti}: {}", if new { t("updated") } else { t("already the newest") })),
                            Err(e) if crate::jobs::is_stopped(&e) || e == t("Stopped") => {}
                            Err(e) => c.toast(&format!("{ti}: {e}")),
                        }
                        c.refresh_one("library");
                    });
                });
                row.add_suffix(&crate::jobs::strip(&format!("article:{}", a.key), Some(&up)));
                row.add_suffix(&up);
                row.add_suffix(&rm);
                g.add(&row);
            }
            {
                let head = gtk::Box::builder().spacing(8).valign(gtk::Align::Start).build();
                g.set_header_suffix(Some(&head));
                let what = format!("{title}, {}", t("updates"));
                let up = gtk::Button::with_label(&t("Check for Updates"));
                up.set_widget_name("articles-newer");
                let items: Vec<crate::jobs::Item> = mine
                    .iter()
                    .map(|a| {
                        let k = a.key.clone();
                        crate::jobs::Item {
                            key: format!("article:{k}"),
                            name: a.title.clone(),
                            // (most haven't changed: how much it takes isn't known)
                            bytes: None,
                            ask: None,
                            wait: 1,
                            get: Arc::new(move || crate::wiki::update(&k).map(|_| ()).map_err(|e| e.to_string())),
                        }
                    })
                    .collect();
                head.prepend(&up);
                head.prepend(&crate::jobs::strip(&format!("all:{what}"), Some(&up)));
                let c = self.ctx.clone();
                up.connect_clicked(move |_| crate::jobs::begin(&c, &what, crate::article::ICON, &t("all up to date"), items.clone()));
            }
            self.installed.add(&g);
        }
    }

    pub(super) fn have_stories(&self) {
        use crate::stories;
        let heard: Vec<usize> = (1..=stories::TITLES.len()).filter(|n| stories::heard(*n).exists()).collect();
        // (a Bible in easy words is anyone's: here it's the children's)
        let easy = self.ctx.lib().get(stories::EASY).filter(|m| m.user_installed && (self.ctx.config.borrow().children || stories::have()));
        if !stories::have() && heard.is_empty() && easy.is_none() {
            return;
        }
        let g = self.here(STORIES, &name(STORIES), stories::CREDIT);
        let bin = |tip: &str, go: Box<dyn Fn() -> std::io::Result<()>>| {
            let b = gtk::Button::builder().icon_name("user-trash-symbolic").valign(gtk::Align::Center).css_classes(["flat"]).tooltip_text(t(tip)).build();
            let c = self.ctx.clone();
            b.connect_clicked(move |_| {
                if let Err(e) = go() {
                    c.toast(&e.to_string());
                }
                c.refresh_all();
            });
            b
        };
        let of = |n: usize| std::fs::metadata(stories::heard(n)).map_or(0, |m| m.len());
        if stories::have() {
            let row = adw::ActionRow::builder()
                .title(esc(&t("All fifty stories, with their pictures")))
                .subtitle(bible_core::audio::size(stories::on_disk().saturating_sub(heard.iter().map(|n| of(*n)).sum())))
                .build();
            row.set_widget_name("stories-row");
            row.add_suffix(&bin("Remove the stories and their recordings", Box::new(stories::remove)));
            g.add(&row);
        }
        if let Some(m) = easy {
            let row = adw::ActionRow::builder().title(esc(&t("Bible in Basic English"))).subtitle(esc(&t("The whole Bible in about a thousand easy words"))).build();
            row.set_widget_name("easy-row");
            let rm = gtk::Button::builder().icon_name("user-trash-symbolic").valign(gtk::Align::Center).css_classes(["flat"]).tooltip_text(t("Remove this Bible")).build();
            let c = self.ctx.clone();
            rm.connect_clicked(move |_| match install::remove(&m) {
                Ok(_) => c.rescan(),
                Err(e) => c.toast(&e.to_string()),
            });
            row.add_suffix(&rm);
            g.add(&row);
        }
        for n in heard {
            let row = adw::ActionRow::builder().title(esc(&format!("{n}. {}", stories::TITLES[n - 1]))).subtitle(format!("{} · {}", t("read aloud"), bible_core::audio::size(of(n)))).build();
            row.add_suffix(&bin("Remove this recording", Box::new(move || stories::remove_heard(n))));
            g.add(&row);
        }
        self.installed.add(&g);
    }

    /// Downloaded chapter audio, by book, each chapter playable and removable.
    pub(super) fn have_audio(&self) {
        use bible_core::audio;
        for src in audio::SOURCES {
            let items = audio::downloaded(src);
            if items.is_empty() {
                continue;
            }
            let total: u64 = items.iter().map(|d| d.bytes).sum();
            let g = self.here(AUDIO, &format!("Audio · {}", src.title), &format!("Read by {} · {} chapter{} · {} · {}", src.narrator, items.len(), if items.len() == 1 { "" } else { "s" }, audio::size(total), src.licence));
            let mut books: Vec<(String, Vec<audio::Downloaded>)> = vec![];
            for d in items {
                match books.last_mut() {
                    Some((b, v)) if *b == d.book => v.push(d),
                    _ => books.push((d.book.clone(), vec![d])),
                }
            }
            for (book, chapters) in books {
                let name = bible_core::Ref::new(&book, 1, 0).book_name();
                let bytes: u64 = chapters.iter().map(|d| d.bytes).sum();
                let exp = adw::ExpanderRow::builder()
                    .title(glib::markup_escape_text(&name).as_str())
                    .subtitle(format!(
                        "{} chapter{} · {}",
                        chapters.len(),
                        if chapters.len() == 1 { "" } else { "s" },
                        audio::size(bytes)
                    ))
                    .build();
                let rm_book = gtk::Button::with_label(crate::i18n::t("Remove").as_str());
                rm_book.add_css_class("flat");
                rm_book.set_valign(gtk::Align::Center);
                let ctx = self.ctx.clone();
                let b2 = book.clone();
                rm_book.connect_clicked(move |b| {
                    if !b.has_css_class("destructive-action") {
                        b.set_label(crate::i18n::t("Remove all").as_str());
                        b.add_css_class("destructive-action");
                        return;
                    }
                    let _ = audio::remove(src, &b2, None);
                    ctx.refresh_all();
                });
                exp.add_suffix(&rm_book);
                for d in chapters {
                    let row = adw::ActionRow::builder()
                        .title(format!("{name} {}", d.chapter))
                        .subtitle(audio::size(d.bytes))
                        .build();
                    let play = gtk::Button::from_icon_name("media-playback-start-symbolic");
                    play.add_css_class("flat");
                    play.add_css_class("circular");
                    play.set_valign(gtk::Align::Center);
                    play.set_tooltip_text(Some(crate::i18n::t("Play in the reader").as_str()));
                    let ctx = self.ctx.clone();
                    let (b, c) = (d.book.clone(), d.chapter);
                    play.connect_clicked(move |_| ctx.play_audio(&b, c));
                    row.add_prefix(&play);
                    let rm = gtk::Button::from_icon_name("user-trash-symbolic");
                    rm.add_css_class("flat");
                    rm.set_valign(gtk::Align::Center);
                    rm.set_tooltip_text(Some(crate::i18n::t("Remove this chapter's audio").as_str()));
                    let ctx = self.ctx.clone();
                    let (b, c) = (d.book.clone(), d.chapter);
                    rm.connect_clicked(move |_| {
                        let _ = audio::remove(src, &b, Some(c));
                        ctx.refresh_all();
                    });
                    row.add_suffix(&rm);
                    exp.add_row(&row);
                }
                g.add(&exp);
            }
            self.installed.add(&g);
        }
    }

    /// The church fathers, one volume at a time from CCEL.
    fn fathers(&self) -> adw::PreferencesGroup {
        let g = adw::PreferencesGroup::builder()
            .title(crate::i18n::t("Church fathers").as_str())
            .description(crate::i18n::t("The Ante-Nicene and Nicene and Post-Nicene Fathers (Roberts, Donaldson and Schaff, public domain), from the Christian Classics Ethereal Library. Each volume is about 3–10 MB and reads offline in the Reading room."))
            .build();
        let mut series: Vec<(&str, adw::ExpanderRow)> = Vec::new();
        for (id, ser, title) in crate::fathers_data::VOLUMES {
            let exp = match series.iter().find(|s| s.0 == ser) {
                Some(s) => s.1.clone(),
                None => {
                    let e = adw::ExpanderRow::builder().title(ser).build();
                    g.add(&e);
                    series.push((ser, e.clone()));
                    e
                }
            };
            let row = self.volume_row(id, title);
            exp.add_row(&row);
        }
        for (ser, e) in &series {
            let n = crate::fathers_data::VOLUMES
                .iter()
                .filter(|v| v.1 == *ser && crate::fathers_data::is_installed(v.0))
                .count();
            let total = crate::fathers_data::VOLUMES.iter().filter(|v| v.1 == *ser).count();
            e.set_subtitle(&crate::i18n::with("{n} of {total} volumes downloaded", &[("n", &n.to_string()), ("total", &total.to_string())]));
        }
        let left: Vec<_> = crate::fathers_data::VOLUMES.iter().filter(|v| !crate::fathers_data::is_installed(v.0)).collect();
        let items = left
            .into_iter()
            .map(|v| crate::jobs::Item {
                key: format!("volume:{}", v.0),
                name: v.2.to_string(),
                bytes: None,
                ask: Some(crate::fathers_data::url(v.0)),
                wait: 2,
                get: Arc::new(|| crate::fathers_data::download(v.0, &mut |_, _| {}).map_err(|e| e.to_string())),
            })
            .collect();
        crate::jobs::offer(&self.ctx, &g, &crate::i18n::t("Church fathers"), "bibleapp-books-symbolic", items);
        g
    }
}
