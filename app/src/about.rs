//! About: what the app is, who made it, and its licences, as the standard
//! GNOME about dialog.

use crate::ctx::{Ctx, Section};
use adw::prelude::*;
use gtk::glib;
use std::rc::Rc;

pub const APP_ID: &str = "io.github.fonzi.Bible";

pub struct About {
    dialog: adw::AboutDialog,
    /// an empty stand-in for the window's page stack
    root: gtk::Box,
}

const WHY: [&str; 3] = [
    "Most Bible apps now want an account and a connection. The ones that still work offline tend to look like they belong to another decade. This one is meant to feel at home on a modern GNOME desktop and to keep working with the network switched off.",
    "The background to each book (who wrote it, when, and for whom) shouldn’t sit behind a study Bible’s copyright. For now the introductions come from Wikipedia under an open licence, and more open sources will follow.",
    "Start with the Bible, offline. Add the original languages, maps, history, the church year and the wider Christian tradition when you want them, and take it as far as you like.",
];

/// Where each text and dataset comes from, with its licence: (title, note).
const CREDITS: [(&str, &str); 13] = [
    ("CrossWire Bible Society · SWORD modules", "Bibles, commentaries and books. Each module keeps its own licence, shown in Downloads."),
    ("STEP Bible · Tyndale House, Cambridge", "Interlinear Greek and Hebrew, glosses, grammar and brief lexicons (TAGNT, TAHOT, TBESG, TBESH). CC BY 4.0 · www.STEPBible.org"),
    ("Places · STEPBible TIPNR and OpenBible.info", "Biblical places with every reference (TIPNR, CC BY 4.0, www.STEPBible.org); locations from OpenBible.info (CC BY 4.0)."),
    ("Church fathers", "The Ante-Nicene and Nicene and Post-Nicene Fathers (Roberts, Donaldson and Schaff, public domain), downloaded on request from the Christian Classics Ethereal Library, ccel.org."),
    ("Book introductions", "Overviews from Wikipedia (CC BY-SA 4.0), each credited on its page, with traditional author and date added for this app."),
    ("Audio", "Berean Standard Bible narrated by Bob Souer, public domain, from OpenBible.com. Downloaded only when you ask."),
    ("Startup sounds", "Hymn openings (Old Hundredth, New Britain, Nicaea) synthesised for this app from public-domain tunes. “Kyrie” is the opening of Kyrie XI (Orbis Factor) sung by Paterm, from Wikimedia Commons, CC BY-SA 3.0 (creativecommons.org/licenses/by-sa/3.0), shortened to two seconds with a fade."),
    ("Cross-references and Wikipedia articles", "Cross-references from OpenBible.info (CC BY 4.0). Full book articles from Wikipedia (CC BY-SA 4.0) with Wikimedia Commons pictures, each credited with its own licence."),
    ("Church history and fasting", "Today in church history and the fasting calendar were compiled for this app from standard church histories and each tradition's published norms."),
    ("Natural Earth", "Coastlines, lakes and rivers for the maps. Public domain · naturalearthdata.com"),
    ("Timeline", "Compiled for this app from the biblical text and standard chronologies: Thiele for the kings of Israel and Judah, the usual ancient Near Eastern dates for empires and rulers, and common church-history dates. Uncertain dates are marked c."),
    ("SWORD file formats", "Read by this app’s own GPL-3 implementation; no SWORD library code is used."),
    ("Versification data", "Book, chapter and verse counts for 18 versification systems."),
];

const WARNING: &str = "Owning or reading religious texts is restricted or illegal in some countries. Please take precautions when downloading.";

impl About {
    pub fn new(_ctx: &Rc<Ctx>) -> Rc<About> {
        let dialog = adw::AboutDialog::builder()
            .application_name("Bible")
            .application_icon(APP_ID)
            .version(env!("CARGO_PKG_VERSION"))
            .developer_name("Alfonso Vazquez")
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
        dialog.add_credit_section(Some("Built with"), &["Rust", "GTK 4", "libadwaita", "gtk-rs", "flate2", "tar", "ureq", "serde", "chrono", "regex"]);
        Rc::new(About { dialog, root: gtk::Box::new(gtk::Orientation::Vertical, 0) })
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
        if self.dialog.parent().is_none() {
            self.dialog.present(Some(parent));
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
            assert_eq!(a.dialog.application_name(), "Bible");
            assert_eq!(a.dialog.version(), env!("CARGO_PKG_VERSION"));
            assert_eq!(a.dialog.license_type(), gtk::License::Gpl30);
            assert!(a.dialog.comments().contains("offline"));
            assert!(!a.in_sidebar());
            assert_eq!(a.id(), "about");
            for (title, note) in CREDITS {
                assert!(!title.is_empty() && !note.is_empty());
            }
        });
    }
}
