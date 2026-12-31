//! About: what the app is, where its texts come from, and its licences, as the standard
//! GNOME about dialog.

use crate::ctx::{Ctx, Section};
use adw::prelude::*;
use gtk::glib;
use std::rc::Rc;

pub const APP_ID: &str = "io.github.fonzi.Bible";

pub struct About {
    /// the one that's open, if it is; a new one is made each time. Kept and
    /// shown again, it opened where it was left, and only 200 px high
    open: glib::WeakRef<adw::AboutDialog>,
    /// an empty stand-in for the window's page stack
    root: gtk::Box,
}

const WHY: [&str; 3] = [
    "Most Bible apps now want an account and a connection. The ones that still work offline tend to look like they belong to another decade. This one is meant to feel at home on a modern GNOME desktop and to keep working with the network switched off.",
    "The background to each book (who wrote it, when, and for whom) shouldn’t sit behind a study Bible’s copyright. For now the introductions come from Wikipedia under an open licence, and more open sources will follow.",
    "Start with the Bible, offline. Add the original languages, maps, history, the church year and the wider Christian tradition when you want them, and take it as far as you like.",
];

/// Where each text and dataset comes from, with its licence: (title, note).
const CREDITS: [(&str, &str); 15] = [
    ("Stories for children", "Open Bible Stories, version 9, by unfoldingWord, www.openbiblestories.org. Pictures © Sweet Publishing. Read aloud by Steve Lossing. CC BY-SA 4.0."),
    ("CrossWire Bible Society · SWORD modules", "Bibles, commentaries and books. Each module keeps its own licence, shown in Downloads."),
    ("STEP Bible · Tyndale House, Cambridge", "Interlinear Greek and Hebrew, glosses, grammar and brief lexicons (TAGNT, TAHOT, TBESG, TBESH). CC BY 4.0 · www.STEPBible.org"),
    ("Who a character was · Easton, 1897", "From the Illustrated Bible Dictionary of M. G. Easton, third edition, in its own words (public domain). Each entry is matched to a person by the verses it cites."),
    ("Places · STEPBible TIPNR and OpenBible.info", "Characters, families and places, and the verses that mention them (TIPNR, CC BY 4.0, www.STEPBible.org), without its AI-written descriptions; locations from OpenBible.info (CC BY 4.0)."),
    ("Church fathers", "The Ante-Nicene and Nicene and Post-Nicene Fathers (Roberts, Donaldson and Schaff, public domain), downloaded on request from the Christian Classics Ethereal Library, ccel.org."),
    ("Book introductions", "Overviews from Wikipedia (CC BY-SA 4.0), each credited on its page. The traditional author and date were added for this app and don’t name a source yet."),
    ("Audio", "Berean Standard Bible narrated by Bob Souer, public domain, from OpenBible.com. Downloaded only when you ask."),
    ("Startup sounds", "Hymn openings (Old Hundredth, New Britain, Nicaea) synthesised for this app from public-domain tunes. “Kyrie” is the opening of Kyrie XI (Orbis Factor) sung by Paterm, from Wikimedia Commons, CC BY-SA 3.0 (creativecommons.org/licenses/by-sa/3.0), shortened to two seconds with a fade."),
    ("Cross-references and Wikipedia articles", "Cross-references from OpenBible.info (CC BY 4.0). Articles on books, characters and events from Wikipedia (CC BY-SA 4.0) with Wikimedia Commons pictures, each credited with its own licence. On characters, also the Encyclopædia Britannica of 1911 (public domain), from Wikisource."),
    ("Church history and fasting", "Today in church history and the fasting calendar were written for this app with help from AI, and don’t name their sources yet. They’re to be replaced from sources you can check."),
    ("Natural Earth", "Coastlines, lakes and rivers for the maps. Public domain · naturalearthdata.com"),
    ("Timeline", "The kings of Israel and Judah follow Thiele. The other dates and the summaries were written for this app with help from AI, and don’t name their sources yet. Uncertain dates are marked c."),
    ("SWORD file formats", "Read by this app’s own GPL-3 implementation; no SWORD library code is used."),
    ("Versification data", "Book, chapter and verse counts for 18 versification systems."),
];

/// Credits: the people and projects whose texts, data and recordings the
/// app is made of (a link after a space opens their site).
const THANKS: [(&str, &[&str]); 4] = [
    (
        "Bibles and books",
        &[
            "CrossWire Bible Society (SWORD) https://crosswire.org",
            "eBible.org https://ebible.org",
            "Christian Classics Ethereal Library https://ccel.org",
            "Tanzil https://tanzil.net",
        ],
    ),
    ("Greek and Hebrew", &["STEP Bible, Tyndale House, Cambridge https://www.stepbible.org"]),
    (
        "Cross-references, places and maps",
        &["OpenBible.info https://www.openbible.info", "Natural Earth https://www.naturalearthdata.com", "Wikipedia and Wikimedia Commons https://www.wikipedia.org", "Encyclopædia Britannica 1911, Wikisource https://en.wikisource.org"],
    ),
    ("Recordings", &["Bob Souer, Berean Standard Bible audio https://openbible.com", "Paterm, Kyrie XI (Orbis Factor) https://commons.wikimedia.org"]),
];

const WARNING: &str = "Owning or reading religious texts is restricted or illegal in some countries. Please take precautions when downloading.";

impl About {
    pub fn new(_ctx: &Rc<Ctx>) -> Rc<About> {
        Rc::new(About { open: glib::WeakRef::new(), root: gtk::Box::new(gtk::Orientation::Vertical, 0) })
    }

    fn dialog() -> adw::AboutDialog {
        let dialog = adw::AboutDialog::builder()
            .application_name("Bible")
            .application_icon(APP_ID)
            .version(env!("CARGO_PKG_VERSION"))
            .website("https://fonzi.github.io/bible/")
            .issue_url("https://github.com/fonzi/bible/issues")
            .license_type(gtk::License::Gpl30)
            .comments(format!("An offline Bible study app for GNOME.\n\n{}", WHY.join("\n\n")))
            .build();
        dialog.add_link("Source code", "https://github.com/fonzi/bible");
        for (title, note) in CREDITS {
            dialog.add_legal_section(title, None, gtk::License::Custom, Some(&glib::markup_escape_text(note)));
        }
        dialog.add_legal_section("Before you download", None, gtk::License::Custom, Some(WARNING));
        // credits go to where the texts and data come from; their licences
        // are under Legal
        for (title, names) in THANKS {
            dialog.add_credit_section(Some(title), names);
        }
        dialog
    }
}

impl Section for About {
    fn id(&self) -> &'static str {
        "about"
    }
    fn title(&self) -> &'static str {
        "About"
    }
    fn icon(&self) -> &'static str {
        "help-about-symbolic"
    }
    fn widget(&self) -> gtk::Widget {
        self.root.clone().upcast()
    }
    fn in_sidebar(&self) -> bool {
        false
    }
    fn present(&self, parent: &gtk::Widget) -> bool {
        if self.open.upgrade().is_none_or(|d| d.parent().is_none()) {
            let d = About::dialog();
            d.present(Some(parent));
            self.open.set(Some(&d));
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_about_dialog_names_the_app_its_version_and_every_source() {
        crate::testutil::gtk_test(|| {
            let a = About::new(&crate::testutil::ctx());
            let dialog = About::dialog();
            assert_eq!(dialog.application_name(), "Bible");
            assert_eq!(dialog.version(), env!("CARGO_PKG_VERSION"));
            assert_eq!(dialog.license_type(), gtk::License::Gpl30);
            assert!(dialog.comments().contains("offline"));
            assert!(!a.in_sidebar());
            assert_eq!(a.id(), "about");
            for (title, note) in CREDITS {
                assert!(!title.is_empty() && !note.is_empty());
            }
            // no person's name as the developer, and credits for the sources
            // of the texts, not for code libraries
            assert!(dialog.developer_name().is_empty());
            let thanked: Vec<&str> = THANKS.iter().flat_map(|(_, n)| n.iter().copied()).collect();
            assert!(thanked.iter().any(|n| n.starts_with("CrossWire")) && thanked.iter().any(|n| n.starts_with("STEP Bible")));
            assert!(!thanked.iter().any(|n| ["regex", "serde", "Rust", "GTK 4"].iter().any(|lib| n.starts_with(lib))));
        });
    }

    /// The owner: "about sometimes opens like this", on Details, a few lines
    /// high. It was the same window each time, as it was left.
    #[test]
    fn about_opens_on_its_first_page_and_tall_each_time() {
        crate::testutil::gtk_test(|| {
            let v = About::new(&crate::testutil::ctx());
            let win = adw::ApplicationWindow::builder().default_width(1000).default_height(800).content(&gtk::Box::new(gtk::Orientation::Vertical, 0)).build();
            win.present();
            let wait = || {
                for _ in 0..80 {
                    crate::testutil::pump();
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
            };
            wait();
            for time in 1..=3 {
                v.present(win.upcast_ref());
                wait();
                let d = win.visible_dialog().expect("open");
                let nav = crate::testutil::descendants(d.upcast_ref()).into_iter().find_map(|w| w.downcast::<adw::NavigationView>().ok()).unwrap();
                let on = nav.visible_page().unwrap();
                assert!(nav.previous_page(&on).is_none(), "time {time}: opens on {:?}", on.title());
                assert!(nav.height() >= 500, "time {time}: only {} px high", nav.height());
                // into Details, and closed there
                let row = crate::testutil::descendants(on.upcast_ref()).into_iter().find(|w| w.is::<adw::ActionRow>() && crate::testutil::has_text(w, "Details")).unwrap();
                row.downcast::<adw::ActionRow>().unwrap().emit_activate();
                wait();
                assert!(nav.height() >= 500, "Details, {} px high", nav.height());
                d.close();
                wait();
            }
            win.destroy();
        });
    }

    #[test]
    fn about_opens_once_over_the_window() {
        crate::testutil::gtk_test(|| {
            let v = About::new(&crate::testutil::ctx());
            assert_eq!((v.title(), v.icon()), ("About", "help-about-symbolic"));
            let w = crate::testutil::in_window(&gtk::Box::new(gtk::Orientation::Vertical, 0));
            assert!(v.present(w.upcast_ref()));
            assert!(v.present(w.upcast_ref()), "a second time, it's already open");
            w.close();
        });
    }
}
