//! A saved Wikipedia article on the page: its headings, paragraphs and
//! pictures, each picture with its author and licence, and the credit.

use crate::ctx::Ctx;
use crate::i18n::t;
use adw::prelude::*;
use bible_core::Ref;
use gtk::glib;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

pub fn show(ctx: &Rc<Ctx>, art: &crate::wiki::Article, dir: &Path, add: &dyn Fn(&gtk::Widget)) {
    for b in &art.blocks {
        match b {
            crate::wiki::Block::Heading { level, text } => {
                let l = gtk::Label::new(Some(text));
                l.add_css_class(if *level <= 2 { "title-4" } else { "heading" });
                l.set_xalign(0.0);
                l.set_wrap(true);
                l.set_margin_top(if *level <= 2 { 20 } else { 10 });
                add(l.upcast_ref());
            }
            crate::wiki::Block::Para { markup } => {
                let l = gtk::Label::new(None);
                l.set_markup(&crate::wiki::verse_links(markup));
                l.set_wrap(true);
                l.set_xalign(0.0);
                l.set_selectable(true);
                l.add_css_class("commentary");
                // a verse opens here; nothing opens the browser
                let c = ctx.clone();
                l.connect_activate_link(move |l, uri| {
                    if let Some(rf) = Ref::from_uri(uri) {
                        crate::peek::at(&c, l, &rf);
                    }
                    glib::Propagation::Stop
                });
                add(l.upcast_ref());
            }
            crate::wiki::Block::Image { file, caption, artist, license, page } => {
                let bx = gtk::Box::new(gtk::Orientation::Vertical, 4);
                bx.set_margin_top(10);
                bx.set_margin_bottom(6);
                let pic = gtk::Picture::for_filename(dir.join(file));
                pic.set_can_shrink(true);
                pic.set_content_fit(gtk::ContentFit::Contain);
                pic.set_size_request(-1, 320);
                pic.set_halign(gtk::Align::Fill);
                let cap = gtk::Label::new(None);
                let mut m = caption.clone();
                let who = [artist.as_str(), license.as_str()]
                    .iter()
                    .filter(|x| !x.is_empty())
                    .map(|x| glib::markup_escape_text(x).to_string())
                    .collect::<Vec<_>>()
                    .join(" · ");
                if !page.is_empty() {
                    m.push_str(&format!(
                        "\n<small><a href=\"{}\">{}</a></small>",
                        glib::markup_escape_text(page),
                        if who.is_empty() { "Wikimedia Commons".to_string() } else { who }
                    ));
                }
                cap.set_markup(m.trim());
                let name = save_name(&art.title, caption, page, &dir.join(file));
                bx.append(&opens_large(ctx, &pic, &dir.join(file), m.trim(), &art.title, name));
                // a picture's own page, and nothing else its credit links to
                cap.connect_activate_link(|_, uri| {
                    if from_wikimedia(uri) { glib::Propagation::Proceed } else { glib::Propagation::Stop }
                });
                cap.set_wrap(true);
                cap.set_xalign(0.5);
                cap.set_justify(gtk::Justification::Center);
                cap.add_css_class("caption");
                cap.add_css_class("dim-label");
                bx.append(&cap);
                add(bx.upcast_ref());
            }
        }
    }
    let credit = gtk::Label::new(None);
    let (url, title) = (glib::markup_escape_text(&art.url), glib::markup_escape_text(&art.title));
    credit.set_markup(&match art.from {
        crate::wiki::From::Wikipedia => format!("Text from <a href=\"{url}\">Wikipedia: {title}</a>, CC BY-SA 4.0. Pictures from Wikimedia Commons, each under the licence shown. Bible references open here."),
        crate::wiki::From::Britannica => format!("<a href=\"{url}\">“{title}”</a>, Encyclopædia Britannica, 11th edition, 1911. Public domain, from Wikisource."),
    });
    credit.set_xalign(0.0);
    credit.set_wrap(true);
    credit.add_css_class("caption");
    credit.add_css_class("dim-label");
    credit.set_margin_top(12);
    add(credit.upcast_ref());
}

/// An article to get, and where it's kept.
pub struct Want {
    pub key: String,
    /// what it's called while it's on its way
    pub name: String,
    /// what the app has of it already: its words, and its credit as markup
    pub short: Option<(String, String)>,
    /// whose it is, where nothing else on the page says ("Wikipedia")
    pub title: String,
    /// what it is, beside the button
    pub say: String,
    pub label: String,
    /// what's said when there turns out to be none
    pub none: String,
    /// Gets and keeps it, off the main thread. False: there's no such article.
    pub get: Arc<dyn Fn() -> std::io::Result<bool> + Send + Sync>,
    /// on someone who can be taken for another: where to look for what else
    /// it could be, and who they are
    pub others: Option<Others>,
}

pub type Others = (crate::wiki::From, Arc<dyn Fn() -> crate::wiki::Who + Send + Sync>);

/// The height of a card with an article in it.
pub const TALL: i32 = 640;

pub fn label(text: &str, classes: &[&str]) -> gtk::Label {
    gtk::Label::builder().label(text).wrap(true).xalign(0.0).css_classes(classes.iter().map(|s| s.to_string()).collect::<Vec<_>>()).build()
}

fn empty(b: &gtk::Box) {
    while let Some(c) = b.first_child() {
        b.remove(&c);
    }
}

/// The article if it's kept here, how far it is if it's on its way, else
/// the way to get it.
pub fn kept_or_offered(ctx: &Rc<Ctx>, want: &Rc<Want>, into: &gtk::Box) {
    empty(into);
    if crate::wiki::going(&want.key).is_some() {
        return coming(ctx, want, into);
    }
    let found = crate::wiki::choices(&want.key);
    if want.others.is_some() && !found.is_empty() {
        return choose(ctx, want, into, found);
    }
    if let Some((art, dir)) = crate::wiki::load(&want.key) {
        let i = into.clone();
        show(ctx, &art, &dir, &move |w| i.append(w));
        let (c, w2, i) = (ctx.clone(), want.clone(), into.downgrade());
        into.append(&newer(ctx, &want.key, &art.title, move || {
            if let Some(i) = i.upgrade() {
                kept_or_offered(&c, &w2, &i);
            }
        }));
        if want.others.is_some() {
            into.append(&another(ctx, want, into));
        }
        make_room(into);
        return;
    }
    if let Some((text, credit)) = &want.short {
        for p in text.split('\n').map(str::trim).filter(|p| !p.is_empty()) {
            let l = label(p, &["commentary"]);
            l.set_selectable(true);
            into.append(&l);
        }
        let l = label("", &["caption", "dim-label"]);
        l.set_markup(credit);
        into.append(&l);
    }
    // a row: what it is, and the button beside it. Two blue pills under each
    // other said the same and not whose (the owner: "button should be better")
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 14);
    row.add_css_class("card");
    row.add_css_class("article-offer");
    let words = gtk::Box::new(gtk::Orientation::Vertical, 2);
    words.set_hexpand(true);
    words.set_valign(gtk::Align::Center);
    if !want.title.is_empty() {
        words.append(&label(&want.title, &["heading"]));
    }
    words.append(&label(&want.say, if want.title.is_empty() { &[] } else { &["dim-label"] }));
    row.append(&words);
    let get = gtk::Button::builder().child(&adw::ButtonContent::builder().icon_name("folder-download-symbolic").label(&want.label).build()).valign(gtk::Align::Center).build();
    get.set_widget_name("author-get");
    let named = [want.label.as_str(), want.title.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(": ");
    get.update_property(&[gtk::accessible::Property::Label(&named)]);
    row.append(&get);
    // what went wrong is said here: a toast would be behind the card
    let why = label("", &["dim-label"]);
    why.set_widget_name("author-why");
    why.set_visible(false);
    let (c, i, w, want) = (ctx.clone(), into.downgrade(), why.clone(), want.clone());
    get.connect_clicked(move |_| {
        if c.config.borrow().offline {
            say(&w, &t("Work offline is on. Turn it off in Preferences to download."));
            return;
        }
        let Some(into) = i.upgrade() else { return };
        let (c2, i, w2) = (c.clone(), i.clone(), want.clone());
        glib::spawn_future_local(async move {
            let (get, key, name) = (w2.get.clone(), format!("article:{}", w2.key), w2.name.clone());
            let done = gtk::gio::spawn_blocking(move || crate::jobs::run(&key, &name, ICON, None, || get().map_err(|e| crate::wiki::reason(&e)))).await;
            let Some(i) = i.upgrade() else { return };
            let why = match done {
                Ok(Ok(true)) | Err(_) => return,
                // looked, and there's no article that's surely theirs
                Ok(Ok(false)) => w2.none.clone(),
                // "no internet connection", as a sentence
                Ok(Err(e)) => format!("{}{}.", e[..1].to_uppercase(), &e[1..]),
            };
            // the way to try again, and why
            let none = why == w2.none;
            kept_or_offered(&c2, &w2, &i);
            if none && !crate::wiki::choices(&w2.key).is_empty() {
                return; // it's for you to say
            }
            let row = std::iter::successors(i.first_child(), |w| w.next_sibling()).find(|w| w.has_css_class("article-offer"));
            if let Some(b) = row.and_then(|r| r.last_child()).and_downcast::<gtk::Button>() {
                b.set_label(&t("Try again"));
                b.set_visible(!none);
            }
            if let Some(w) = i.last_child().and_downcast::<gtk::Label>() {
                say(&w, &why);
            }
        });
        empty(&into);
        coming(&c, &want, &into);
    });
    into.append(&row);
    into.append(&why);
}

/// It isn't sure which article is theirs: what was found, to pick from.
fn choose(ctx: &Rc<Ctx>, want: &Rc<Want>, into: &gtk::Box, found: Vec<crate::wiki::Choice>) {
    let Some((from, _)) = want.others.clone() else { return };
    if found.iter().all(|c| c.within) {
        into.append(&label(&format!("{} {}, {}", t("There’s no article on"), want.name, t("but these speak of them")), &["heading"]));
    } else {
        into.append(&label(&format!("{} {}?", t("Which one is on this"), want.name), &["heading"]));
    }
    into.append(&label(&t("Pick one, and it’s kept."), &["dim-label"]));
    let why = label("", &["dim-label"]);
    why.set_widget_name("author-why");
    why.set_visible(false);
    let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["boxed-list"]).build();
    list.set_widget_name("which-article");
    for c in found {
        let title = c.place.title.rsplit_once("Britannica/").map_or(c.place.title.as_str(), |x| x.1).to_string();
        let verses = match c.names {
            0 => t("names none of these verses"),
            1 => t("names one of these verses"),
            n => format!("{} {n} {}", t("names"), t("of these verses")),
        };
        let says = [c.says.as_str(), &verses].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join("\n");
        let row = adw::ActionRow::builder().title(glib::markup_escape_text(&title)).subtitle(glib::markup_escape_text(&says)).title_lines(2).subtitle_lines(4).activatable(true).build();
        row.add_suffix(&gtk::Image::from_icon_name("folder-download-symbolic"));
        let (cx, w, i, y) = (ctx.clone(), want.clone(), into.downgrade(), why.clone());
        row.connect_activated(move |_| {
            let (key, place) = (w.key.clone(), c.place.clone());
            run(&cx, &w, &i, &y, Arc::new(move || crate::wiki::take(&key, from, &place).map(|_| true)));
        });
        list.append(&row);
    }
    into.append(&list);
    let kept = crate::wiki::have(&want.key);
    let none = gtk::Button::builder().label(t(if kept { "Keep the One I Have" } else { "None of These" })).css_classes(["flat"]).halign(gtk::Align::Start).build();
    none.set_widget_name("none-of-these");
    let (c, w, i) = (ctx.clone(), want.clone(), into.downgrade());
    none.connect_clicked(move |_| {
        crate::wiki::set_choices(&w.key, vec![]);
        if let Some(i) = i.upgrade() {
            kept_or_offered(&c, &w, &i);
        }
    });
    into.append(&none);
    into.append(&why);
    make_room(into);
}

/// "Not the right article?", under one you have.
fn another(ctx: &Rc<Ctx>, want: &Rc<Want>, into: &gtk::Box) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 4);
    let ask = gtk::Button::builder().label(t("Not the Right One? Choose Another")).css_classes(["flat"]).halign(gtk::Align::Start).build();
    ask.set_widget_name("article-another");
    let why = label("", &["dim-label", "caption"]);
    why.set_visible(false);
    b.append(&ask);
    b.append(&why);
    let (c, w, i) = (ctx.clone(), want.clone(), into.downgrade());
    ask.connect_clicked(move |_| {
        let Some((from, who)) = w.others.clone() else { return };
        let key = w.key.clone();
        run(&c, &w, &i, &why, Arc::new(move || crate::wiki::look_for_others(&key, from, &who())));
    });
    b
}

/// Something asked of the encyclopedia, with how far it is in the card's
/// place, and then what came of it. What went wrong is said where it was.
fn run(ctx: &Rc<Ctx>, want: &Rc<Want>, into: &glib::WeakRef<gtk::Box>, why: &gtk::Label, get: Arc<dyn Fn() -> std::io::Result<bool> + Send + Sync>) {
    if ctx.config.borrow().offline {
        return say(why, &t("Work offline is on. Turn it off in Preferences to download."));
    }
    let Some(b) = into.upgrade() else { return };
    let (c, w, i) = (ctx.clone(), want.clone(), into.clone());
    let (key, name) = (format!("article:{}", want.key), want.name.clone());
    glib::spawn_future_local(async move {
        let done = gtk::gio::spawn_blocking(move || crate::jobs::run(&key, &name, ICON, None, || get().map_err(|e| crate::wiki::reason(&e)))).await;
        let Some(i) = i.upgrade() else { return };
        let said = match done {
            Ok(Ok(true)) | Err(_) => String::new(),
            Ok(Ok(false)) => t("Nothing else was found."),
            Ok(Err(e)) => format!("{}{}.", e[..1].to_uppercase(), &e[1..]),
        };
        kept_or_offered(&c, &w, &i);
        if !said.is_empty() {
            let l = label("", &["dim-label"]);
            l.set_widget_name("author-why");
            i.append(&l);
            say(&l, &said);
        }
    });
    empty(&b);
    coming(ctx, want, &b);
}

/// What the list of an encyclopedia's saved articles is called.
pub fn articles_of(from: crate::wiki::From) -> String {
    t(if from == crate::wiki::From::Wikipedia { "Articles · Wikipedia" } else { "Articles · Britannica 1911" })
}

/// A book's article, as one of many to download.
pub fn book_article(book: &str, from: crate::wiki::From, article: &str, bytes: Option<u64>) -> crate::jobs::Item {
    let (b, a) = (book.to_string(), article.to_string());
    crate::jobs::Item {
        key: format!("article:{}", crate::wiki::book_key(book, from)),
        name: article.to_string(),
        bytes,
        ask: None,
        // be gentle with the site
        wait: 3,
        get: Arc::new(move || {
            // (got by itself since this list was made: that one's whole, and
            // stays so if this is stopped)
            if crate::wiki::load(&crate::wiki::book_key(&b, from)).is_some() {
                return Ok(());
            }
            crate::wiki::fetch_book(&b, from, &a).map(|_| ()).map_err(|e| e.to_string())
        }),
    }
}

/// The icon of an encyclopedia's article.
pub const ICON: &str = "accessories-dictionary-symbolic";

/// Gets a saved article again if its page has changed, off the main thread.
/// Says what came of it: true, there was a newer one and it's here.
pub async fn get_newer(key: String, title: String) -> Result<bool, String> {
    gtk::gio::spawn_blocking(move || crate::jobs::run(&format!("article:{key}"), &title, ICON, None, || crate::wiki::update(&key).map_err(|e| crate::wiki::reason(&e))))
        .await
        .unwrap_or_else(|_| Err(t("The download stopped unexpectedly.")))
}

/// "Check for an update", under an article you have.
fn newer(ctx: &Rc<Ctx>, key: &str, title: &str, again: impl Fn() + 'static) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let get = gtk::Button::builder().label(t("Check for an Update")).css_classes(["flat"]).build();
    get.set_widget_name("article-update");
    let said = label("", &["dim-label", "caption"]);
    b.append(&crate::jobs::strip(&format!("article:{key}"), Some(&get)));
    b.append(&get);
    b.append(&said);
    let (c, k, ti, again) = (ctx.clone(), key.to_string(), title.to_string(), Rc::new(again));
    get.connect_clicked(move |_| {
        if c.config.borrow().offline {
            say(&said, &t("Work offline is on. Turn it off in Preferences to download."));
            return;
        }
        let (k, ti, said, again) = (k.clone(), ti.clone(), said.clone(), again.clone());
        glib::spawn_future_local(async move {
            match get_newer(k, ti).await {
                Ok(true) => again(),
                Ok(false) => say(&said, &t("This is the newest.")),
                Err(e) => say(&said, &e),
            }
        });
    });
    b
}

fn say(l: &gtk::Label, text: &str) {
    l.set_text(text);
    l.set_visible(!text.is_empty());
    l.announce(text, gtk::AccessibleAnnouncementPriority::Medium);
}

fn make_room(from: &gtk::Box) {
    if let Some(d) = from.ancestor(adw::Dialog::static_type()).and_downcast::<adw::Dialog>() {
        d.set_content_height(TALL);
    }
}

/// What a download is doing, in words.
fn doing(p: crate::wiki::Progress) -> String {
    match p {
        p if !p.text => t("Getting the article…"),
        p if p.pictures == 0 => t("Finishing…"),
        p => format!("{}: {} {} {}", t("Getting its pictures"), p.done, t("of"), p.pictures),
    }
}

/// On its way: something moving and what it's doing, then its words as soon
/// as they're here, then the pictures.
fn coming(ctx: &Rc<Ctx>, want: &Rc<Want>, into: &gtk::Box) {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    row.set_widget_name("author-coming");
    row.append(&crate::loader::new(28));
    let l = label(&doing(crate::wiki::going(&want.key).unwrap_or_default()), &[]);
    row.append(&l);
    row.append(&crate::jobs::strip(&format!("article:{}", want.key), None));
    into.append(&row);
    l.announce(&l.text(), gtk::AccessibleAnnouncementPriority::Medium);
    let (c, i, r, want) = (ctx.clone(), into.downgrade(), row.downgrade(), want.clone());
    let (begun, words) = (std::time::Instant::now(), std::cell::Cell::new(false));
    glib::timeout_add_local(std::time::Duration::from_millis(200), move || {
        let (Some(i), Some(r)) = (i.upgrade(), r.upgrade()) else { return glib::ControlFlow::Break };
        if r.parent().is_none() {
            return glib::ControlFlow::Break; // the card moved on
        }
        match crate::wiki::going(&want.key) {
            Some(p) => {
                if l.text() != doing(p) {
                    l.set_text(&doing(p));
                }
                if p.text && !words.get() {
                    if let Some((art, dir)) = crate::wiki::load_text(&want.key) {
                        words.set(true);
                        let i2 = i.clone();
                        show(&c, &art, &dir, &move |w| i2.append(w));
                        make_room(&i);
                    }
                }
                glib::ControlFlow::Continue
            }
            // (not begun yet: its thread is only starting)
            None if crate::wiki::load(&want.key).is_none() && begun.elapsed().as_secs() < 5 => glib::ControlFlow::Continue,
            None => {
                let reading = i.ancestor(gtk::ScrolledWindow::static_type()).and_downcast::<gtk::ScrolledWindow>().is_some_and(|s| s.vadjustment().value() > 40.0);
                if words.get() && reading {
                    // you're reading it: the pictures wait to be asked for,
                    // or they'd push your line away
                    empty(&r);
                    let b = gtk::Button::builder().label(t("Show Its Pictures")).css_classes(["pill"]).halign(gtk::Align::Start).build();
                    let (c, i, want) = (c.clone(), i.downgrade(), want.clone());
                    b.connect_clicked(move |_| {
                        if let Some(i) = i.upgrade() {
                            kept_or_offered(&c, &want, &i);
                        }
                    });
                    r.append(&b);
                } else {
                    kept_or_offered(&c, &want, &i);
                }
                glib::ControlFlow::Break
            }
        }
    });
}

/// A picture you can press to see it large. `caption` is markup, `of` what
/// it was in, and `name` the file name it's saved under.
pub fn opens_large(ctx: &Rc<Ctx>, pic: &gtk::Picture, file: &Path, caption: &str, of: &str, name: String) -> gtk::Button {
    let b = gtk::Button::builder().child(pic).tooltip_text(t("See it large")).css_classes(["flat", "opens-large"]).build();
    b.set_widget_name("opens-large");
    b.set_cursor_from_name(Some("zoom-in"));
    let (c, f, m, of) = (ctx.clone(), file.to_path_buf(), caption.to_string(), of.to_string());
    b.connect_clicked(move |_| large(&c, &f, &m, &of, &name));
    b
}

/// A name to save a picture under that says what it is: what it was in, then
/// its caption's first words, or what Wikimedia Commons calls it.
pub fn save_name(of: &str, caption: &str, page: &str, file: &Path) -> String {
    let short = |text: &str| {
        let clean: String = text.chars().map(|c| if c.is_alphanumeric() || " -".contains(c) { c } else { ' ' }).collect();
        let mut name = String::new();
        for w in clean.split_whitespace() {
            if name.chars().count() + w.chars().count() > 60 {
                break;
            }
            if !name.is_empty() {
                name.push(' ');
            }
            name.push_str(w);
        }
        name
    };
    let mut what = short(&crate::wiki::strip_tags(caption));
    if what.is_empty() {
        // "…/wiki/File:The_Gerasene_demoniac.jpg"
        let called = page.rsplit_once("File:").map(|(_, f)| glib::Uri::unescape_string(f, None).map(|f| f.to_string()).unwrap_or_default()).unwrap_or_default();
        what = short(&Path::new(&called).file_stem().map(|s| s.to_string_lossy().replace('_', " ")).unwrap_or_default());
    }
    let of = short(of);
    let name = match (of.is_empty(), what.is_empty()) {
        (true, true) => t("Picture"),
        (false, true) => of,
        (true, false) => what,
        _ if what.to_lowercase().contains(&of.to_lowercase()) => what,
        _ => format!("{of} - {what}"),
    };
    format!("{name}.{}", file.extension().and_then(|e| e.to_str()).unwrap_or("jpg"))
}

/// The picture as large as the window holds, with its caption and credit, and
/// a way to save it. A press on it, or Esc, goes back.
pub fn large(ctx: &Rc<Ctx>, file: &Path, caption: &str, of: &str, name: &str) {
    let pic = gtk::Picture::for_filename(file);
    pic.set_can_shrink(true);
    pic.set_content_fit(gtk::ContentFit::Contain);
    pic.set_vexpand(true);
    pic.set_cursor_from_name(Some("zoom-out"));
    let cap = gtk::Label::builder().wrap(true).justify(gtk::Justification::Center).css_classes(["caption"]).build();
    cap.set_markup(caption);
    cap.connect_activate_link(|_, uri| if from_wikimedia(uri) { glib::Propagation::Proceed } else { glib::Propagation::Stop });
    let said = gtk::Label::builder().wrap(true).visible(false).css_classes(["caption", "dim-label"]).build();
    said.set_widget_name("large-said");
    let bx = gtk::Box::new(gtk::Orientation::Vertical, 8);
    for m in [gtk::Box::set_margin_start, gtk::Box::set_margin_end, gtk::Box::set_margin_bottom] {
        m(&bx, 12);
    }
    bx.append(&pic);
    bx.append(&cap);
    bx.append(&said);
    let save = gtk::Button::builder().icon_name("document-save-as-symbolic").tooltip_text(t("Save this picture")).build();
    save.set_widget_name("large-save");
    let head = adw::HeaderBar::new();
    head.pack_start(&save);
    let tv = adw::ToolbarView::new();
    tv.add_top_bar(&head);
    tv.set_content(Some(&bx));
    // (no larger than the window, whatever is asked)
    let d = adw::Dialog::builder().title(if of.is_empty() { t("Picture") } else { of.to_string() }).content_width(1600).content_height(1200).child(&tv).build();
    d.set_widget_name("large-picture");
    let click = gtk::GestureClick::new();
    let w = d.downgrade();
    click.connect_released(move |_, _, _, _| {
        if let Some(d) = w.upgrade() {
            d.close();
        }
    });
    pic.add_controller(click);
    let (f, name, s) = (file.to_path_buf(), name.to_string(), said.clone());
    save.connect_clicked(move |b| {
        let dlg = gtk::FileDialog::builder().title(t("Save this picture")).initial_name(name.as_str()).build();
        let (f, s) = (f.clone(), s.clone());
        dlg.save(b.root().and_downcast::<gtk::Window>().as_ref(), gtk::gio::Cancellable::NONE, move |r| {
            let Some(to) = r.ok().and_then(|x| x.path()) else { return };
            // (over itself, a copy would empty it)
            let done = if to == f { Ok(0) } else { std::fs::copy(&f, &to) };
            s.set_text(&match done {
                Ok(_) => format!("{} {}", t("Saved to"), to.display()),
                Err(e) => format!("{}: {e}", t("It couldn’t be saved")),
            });
            s.set_visible(true);
            s.announce(&s.text(), gtk::AccessibleAnnouncementPriority::Medium);
        });
    });
    if let Some(win) = ctx.window.get() {
        d.present(Some(win));
        pic.grab_focus();
    }
}

/// A saved article by itself, over the window.
pub fn open(ctx: &Rc<Ctx>, key: &str) {
    let (Some((art, dir)), Some(win)) = (crate::wiki::load(key), ctx.window.get()) else { return };
    let b = gtk::Box::new(gtk::Orientation::Vertical, 8);
    for m in [gtk::Box::set_margin_start, gtk::Box::set_margin_end, gtk::Box::set_margin_bottom] {
        m(&b, 24);
    }
    b.append(&label(&art.title, &["title-1", "serif"]));
    let i = b.clone();
    show(ctx, &art, &dir, &move |w| i.append(w));
    let d = adw::Dialog::builder().title(&art.title).content_width(620).content_height(TALL).build();
    let (c, k, w) = (ctx.clone(), key.to_string(), d.downgrade());
    b.append(&newer(ctx, key, &art.title, move || {
        if let Some(d) = w.upgrade() {
            d.force_close();
        }
        open(&c, &k);
    }));
    let tv = adw::ToolbarView::new();
    tv.add_top_bar(&adw::HeaderBar::new());
    let page = gtk::ScrolledWindow::builder().child(&b).hscrollbar_policy(gtk::PolicyType::Never).focusable(true).build();
    page.set_widget_name("saved-article-page");
    tv.set_content(Some(&page));
    d.set_child(Some(&tv));
    d.set_widget_name("saved-article");
    // the page, not its first words: a label that's given the keyboard
    // selects itself, and the article opened with a paragraph in blue
    d.set_focus(Some(&page));
    d.present(Some(win));
}

/// Whether a link goes to Wikipedia or Wikimedia Commons, over https.
pub fn from_wikimedia(uri: &str) -> bool {
    let host = uri.strip_prefix("https://").and_then(|r| r.split(['/', '?', '#']).next()).unwrap_or("");
    ["wikipedia.org", "wikimedia.org", "wikisource.org"].iter().any(|h| host == *h || host.ends_with(&format!(".{h}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{descendants, find_named, gtk_test};

    /// The pictures of every screen showed it: the first paragraph in blue.
    #[test]
    fn an_article_opens_with_nothing_selected() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let win = adw::ApplicationWindow::builder().default_width(1000).default_height(700).content(&gtk::Box::new(gtk::Orientation::Vertical, 0)).build();
            let _ = ctx.window.set(win.clone());
            win.present();
            let dir = dirs::data_dir().unwrap().join("bible-app/wikipedia/plain-open");
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("article.json"), r#"{"title":"T","url":"https://example.org/","fetched":"2026-06-01","blocks":[{"Para":{"markup":"The first words."}}]}"#).unwrap();
            open(&ctx, "plain-open");
            for _ in 0..50 {
                glib::MainContext::default().iteration(false);
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            let d = win.visible_dialog().expect("the article is open");
            let blue: Vec<_> = descendants(d.upcast_ref()).into_iter().filter_map(|w| w.downcast::<gtk::Label>().ok()).filter_map(|l| l.selection_bounds().map(|_| l.text().to_string())).collect();
            assert!(blue.is_empty(), "opened with these selected: {blue:?}");
            d.force_close();
            win.destroy();
            std::fs::remove_dir_all(&dir).unwrap();
        });
    }

    #[test]
    fn a_picture_is_saved_under_its_caption() {
        let f = Path::new("/x/12-3.png");
        assert_eq!(save_name("Jerome", "<i>Saint Jerome in His Study</i>, 1451, by Antonio da Fabriano II, shows writing implements", "", f), "Saint Jerome in His Study 1451 by Antonio da Fabriano II.png");
        assert_eq!(save_name("", "", "", f), "Picture.png");
        assert_eq!(save_name("", "../../etc", "", f), "etc.png");
    }

    /// The owner: "when i save images, it should keep context on what the
    /// image is". A caption with a link in it was saved as "Picture".
    #[test]
    fn a_saved_picture_says_what_it_is_and_what_it_was_in() {
        let f = Path::new("/x/3.jpg");
        assert_eq!(save_name("Legion (demons)", "Jesus heals <a href=\"https://en.wikipedia.org/wiki/X\">the man</a> &amp; the swine", "", f), "Legion demons - Jesus heals the man the swine.jpg");
        assert_eq!(save_name("Moloch", "", "https://commons.wikimedia.org/wiki/File:Offering_to_Moloch%2C_1897.jpg", f), "Offering to Moloch 1897.jpg");
        assert_eq!(save_name("Asmodeus", "", "https://commons.wikimedia.org/wiki/File:Dictionnaire_infernal.jpg", f), "Asmodeus - Dictionnaire infernal.jpg");
        assert_eq!(save_name("Moloch", "", "", f), "Moloch.jpg");
    }

    /// The owner: "search multiple possibilities, add an algorithm that if
    /// unsure the user picks".
    #[test]
    fn when_it_isn_t_sure_whose_an_article_is_you_pick() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let key = "person-t-which";
            let place = |t: &str| crate::wiki::Place { title: t.into(), section: None };
            crate::wiki::set_choices(key, vec![
                crate::wiki::Choice { place: place("Saint Joseph"), says: "Husband of Mary".into(), names: 7, within: false },
                crate::wiki::Choice { place: place("Joseph (Genesis)"), says: String::new(), names: 0, within: false },
            ]);
            let want = Rc::new(Want { key: key.into(), name: "Joseph".into(), short: None, title: String::new(), say: "say".into(), label: "Get It".into(), none: "none".into(), get: Arc::new(|| Ok(false)), others: Some((crate::wiki::From::Wikipedia, Arc::new(crate::wiki::Who::default))) });
            let b = gtk::Box::new(gtk::Orientation::Vertical, 0);
            kept_or_offered(&ctx, &want, &b);
            let on: &gtk::Widget = b.upcast_ref();
            let rows = || descendants(on).into_iter().filter_map(|w| w.downcast::<adw::ActionRow>().ok()).collect::<Vec<_>>();
            assert_eq!(rows().iter().map(|r| (r.title().to_string(), r.subtitle().unwrap().to_string())).collect::<Vec<_>>(), [("Saint Joseph".to_string(), "Husband of Mary\nnames 7 of these verses".to_string()), ("Joseph (Genesis)".into(), "names none of these verses".into())]);
            // offline: said there, and they're still there to pick
            ctx.config.borrow_mut().offline = true;
            rows()[0].emit_by_name::<()>("activated", &[]);
            assert!(crate::testutil::has_text(on, "Work offline is on") && rows().len() == 2);
            ctx.config.borrow_mut().offline = false;
            // none of them: back to the way to get one
            find_named(on, "none-of-these").and_downcast::<gtk::Button>().unwrap().emit_clicked();
            assert!(rows().is_empty() && find_named(on, "author-get").is_some());
            assert!(crate::wiki::choices(key).is_empty());
        });
    }

    /// The owner: "if i can click these and they go large … or save".
    #[test]
    fn a_picture_pressed_goes_large_with_its_caption_and_a_way_to_save_it() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let win = adw::ApplicationWindow::builder().default_width(1000).default_height(700).build();
            let _ = ctx.window.set(win.clone());
            let file = std::env::temp_dir().join(format!("large-{}.png", std::process::id()));
            gtk::gdk::MemoryTexture::new(2, 2, gtk::gdk::MemoryFormat::R8g8b8a8, &glib::Bytes::from(&[90u8; 16][..]), 8).save_to_png(&file).unwrap();
            let pic = gtk::Picture::for_filename(&file);
            let b = opens_large(&ctx, &pic, &file, "Jerome\n<small>credit</small>", "Vulgate", "Vulgate - Jerome.png".into());
            win.set_content(Some(&b));
            win.present();
            crate::testutil::pump();
            b.emit_clicked();
            crate::testutil::pump();
            let d = win.visible_dialog().expect("large");
            let on: &gtk::Widget = d.upcast_ref();
            assert_eq!((d.widget_name().as_str(), d.title().as_str()), ("large-picture", "Vulgate"));
            assert!(descendants(on).iter().any(|x| x.is::<gtk::Picture>()));
            assert!(crate::testutil::has_text(on, "Jerome\ncredit") && find_named(on, "large-save").is_some());
            d.force_close();
            let _ = std::fs::remove_file(&file);
        });
    }
}
