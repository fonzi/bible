//! A saved Wikipedia article on the page: its headings, paragraphs and
//! pictures, each picture with its author and licence, and the credit.

use crate::ctx::Ctx;
use adw::prelude::*;
use bible_core::Ref;
use gtk::glib;
use std::path::Path;
use std::rc::Rc;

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
                bx.append(&pic);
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
    credit.set_markup(&format!(
        "Text from <a href=\"{}\">Wikipedia: {}</a>, CC BY-SA 4.0. Pictures from Wikimedia Commons, each under the licence shown. Bible references open here.",
        glib::markup_escape_text(&art.url),
        glib::markup_escape_text(&art.title)
    ));
    credit.set_xalign(0.0);
    credit.set_wrap(true);
    credit.add_css_class("caption");
    credit.add_css_class("dim-label");
    credit.set_margin_top(12);
    add(credit.upcast_ref());
}

/// Whether a link goes to Wikipedia or Wikimedia Commons, over https.
pub fn from_wikimedia(uri: &str) -> bool {
    let host = uri.strip_prefix("https://").and_then(|r| r.split(['/', '?', '#']).next()).unwrap_or("");
    ["wikipedia.org", "wikimedia.org"].iter().any(|h| host == *h || host.ends_with(&format!(".{h}")))
}
