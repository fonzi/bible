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
                l.connect_activate_link(move |_, uri| {
                    if let Some(rf) = Ref::from_uri(uri) {
                        c.open_ref(&rf);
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
                bx.append(&opens_large(ctx, &pic, &dir.join(file), m.trim()));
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
    /// what it is, over the button
    pub say: String,
    pub label: String,
    /// what's said when there turns out to be none
    pub none: String,
    /// Gets and keeps it, off the main thread. False: there's no such article.
    pub get: Arc<dyn Fn() -> std::io::Result<bool> + Send + Sync>,
}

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
    if let Some((art, dir)) = crate::wiki::load(&want.key) {
        let i = into.clone();
        show(ctx, &art, &dir, &move |w| i.append(w));
        make_room(into);
        return;
    }
    into.append(&label(&want.say, &[]));
    let get = gtk::Button::builder().label(&want.label).css_classes(["pill", "suggested-action"]).halign(gtk::Align::Start).build();
    get.set_widget_name("author-get");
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
            let get = w2.get.clone();
            let done = gtk::gio::spawn_blocking(move || get().map_err(|e| crate::wiki::reason(&e))).await;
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
            if let Some(b) = i.first_child().and_then(|f| f.next_sibling()).and_downcast::<gtk::Button>() {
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
    into.append(&get);
    into.append(&why);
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

/// A picture you can press to see it large. `caption` is markup.
pub fn opens_large(ctx: &Rc<Ctx>, pic: &gtk::Picture, file: &Path, caption: &str) -> gtk::Button {
    let b = gtk::Button::builder().child(pic).tooltip_text(t("See it large")).css_classes(["flat", "opens-large"]).build();
    b.set_widget_name("opens-large");
    b.set_cursor_from_name(Some("zoom-in"));
    let (c, f, m) = (ctx.clone(), file.to_path_buf(), caption.to_string());
    b.connect_clicked(move |_| large(&c, &f, &m));
    b
}

/// A name to save a picture under: its caption's first words.
fn save_name(caption: &str, file: &Path) -> String {
    let words = gtk::pango::parse_markup(caption, '\0').map(|(_, t, _)| t.to_string()).unwrap_or_default();
    let clean: String = words.lines().next().unwrap_or("").chars().map(|c| if c.is_alphanumeric() || " -".contains(c) { c } else { ' ' }).collect();
    let mut name = String::new();
    for w in clean.split_whitespace() {
        if name.chars().count() + w.chars().count() > 50 {
            break;
        }
        if !name.is_empty() {
            name.push(' ');
        }
        name.push_str(w);
    }
    let name = if name.is_empty() { t("Picture") } else { name };
    format!("{name}.{}", file.extension().and_then(|e| e.to_str()).unwrap_or("jpg"))
}

/// The picture as large as the window holds, with its caption and credit, and
/// a way to save it. A press on it, or Esc, goes back.
fn large(ctx: &Rc<Ctx>, file: &Path, caption: &str) {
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
    let d = adw::Dialog::builder().title(t("Picture")).content_width(1600).content_height(1200).child(&tv).build();
    d.set_widget_name("large-picture");
    let click = gtk::GestureClick::new();
    let w = d.downgrade();
    click.connect_released(move |_, _, _, _| {
        if let Some(d) = w.upgrade() {
            d.close();
        }
    });
    pic.add_controller(click);
    let (f, name, s) = (file.to_path_buf(), save_name(caption, file), said.clone());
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

/// Whether a link goes to Wikipedia or Wikimedia Commons, over https.
pub fn from_wikimedia(uri: &str) -> bool {
    let host = uri.strip_prefix("https://").and_then(|r| r.split(['/', '?', '#']).next()).unwrap_or("");
    ["wikipedia.org", "wikimedia.org", "wikisource.org"].iter().any(|h| host == *h || host.ends_with(&format!(".{h}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{descendants, find_named, gtk_test};

    #[test]
    fn a_picture_is_saved_under_its_caption() {
        let f = Path::new("/x/12-3.png");
        assert_eq!(save_name("<i>Saint Jerome in His Study</i>, 1451, by Antonio da Fabriano II, shows writing implements\n<small>credit</small>", f), "Saint Jerome in His Study 1451 by Antonio da.png");
        assert_eq!(save_name("", f), "Picture.png");
        assert_eq!(save_name("../../etc", f), "etc.png");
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
            let b = opens_large(&ctx, &pic, &file, "Jerome\n<small>credit</small>");
            win.set_content(Some(&b));
            win.present();
            crate::testutil::pump();
            b.emit_clicked();
            crate::testutil::pump();
            let d = win.visible_dialog().expect("large");
            let on: &gtk::Widget = d.upcast_ref();
            assert_eq!(d.widget_name(), "large-picture");
            assert!(descendants(on).iter().any(|x| x.is::<gtk::Picture>()));
            assert!(crate::testutil::has_text(on, "Jerome\ncredit") && find_named(on, "large-save").is_some());
            d.force_close();
            let _ = std::fs::remove_file(&file);
        });
    }
}
