//! The app's stylesheet and accent colours: text size, typography, and the
//! liturgical colour of the day.

use crate::ctx::Ctx;
use gtk::gdk;
use std::cell::RefCell;

thread_local! {
    static CSS: RefCell<Option<gtk::CssProvider>> = const { RefCell::new(None) };
}

/// Accent choices in Preferences: id, name. "white" is shown as gold.
pub const ACCENTS: [(&str, &str); 7] = [
    ("system", "Desktop setting"),
    ("season", "Follow the church year"),
    ("purple", "Violet"),
    ("white", "Gold"),
    ("green", "Green"),
    ("red", "Red"),
    ("blue", "Blue"),
];

/// The accent for a liturgical colour: (background with white text, text on
/// the page), tuned for contrast in light and dark. White feasts use gold,
/// since white can't work as an accent.
pub fn season_accent(colour: &str, dark: bool) -> (&'static str, &'static str) {
    match (colour, dark) {
        ("purple", false) => ("#7340a8", "#6a3a9e"),
        ("purple", true) => ("#7d4bb5", "#c4a3ee"),
        ("white", false) => ("#946600", "#835a00"),
        ("white", true) => ("#946600", "#e6c06a"),
        ("red", false) => ("#b02a25", "#a3241f"),
        ("red", true) => ("#b8322c", "#f5958f"),
        ("blue", false) => ("#1c62c4", "#1a5fb4"),
        ("blue", true) => ("#2a6fd1", "#8cb8f2"),
        ("black", false) => ("#3d3846", "#3d3846"),
        ("black", true) => ("#5e5c64", "#c0bfbc"),
        (_, false) => ("#237a4b", "#1f6d43"),
        (_, true) => ("#26804f", "#7fd1a1"),
    }
}

/// (Re)load the app stylesheet; text size and highlight colours come from settings.
pub fn load_css(ctx: &Ctx) {
    let cfg = ctx.config.borrow();
    crate::colours::set_classic(cfg.colour_set == crate::colours::CLASSIC_SET);
    let mut css = String::from(include_str!("style.css"));
    css.push_str(&distance_key_css());
    css.push_str(&fasting_css());
    css.push_str(&format!(
        ".scripture {{ font-size: {}pt; }}\n",
        cfg.text_size
    ));
    css.push_str(&format!(
        ".commentary {{ font-size: {}pt; }}\n",
        (cfg.text_size - 3.0).max(10.0)
    ));
    css.push_str(&format!(
        ".chapter-heading {{ font-size: {}pt; }}\n",
        (cfg.text_size * 1.7).round()
    ));
    css.push_str(&format!(
        ".word-card .orig {{ font-size: {}pt; }}\n",
        (cfg.text_size + 2.0).round()
    ));
    if cfg.vintage {
        // classic typography: the type of an early printed Bible, on the
        // normal page (the background and colours stay as they are)
        let rule = "alpha(currentColor, 0.35)";
        let font =
            "\"EB Garamond\", \"Cardo\", \"Linux Libertine O\", \"Goudy Bookletter 1911\", \"Georgia\", serif";
        css.push_str(&format!(
            ".reader-page .scripture {{ font-family: {font}; font-size: {size}pt; }}\n\
             .reader-page .running-head {{ font-family: {font}; font-style: italic; font-size: {head}pt; border-top: 1px solid {rule}; border-bottom: 1px solid {rule}; padding: 4px 0; margin-bottom: 14px; }}\n\
             .reader-page .vintage-chapter {{ font-family: {font}; font-variant: small-caps; letter-spacing: 3px; font-weight: 600; font-size: {chap}pt; }}\n\
             .reader-page .fleuron {{ font-family: {font}; font-size: {orn}pt; opacity: 0.7; margin-bottom: 8px; }}\n",
            size = cfg.text_size + 1.0,
            head = (cfg.text_size + 2.0).round(),
            chap = (cfg.text_size * 1.5).round(),
            orn = (cfg.text_size * 1.2).round(),
        ));
    }
    if cfg!(any(windows, target_os = "macos")) {
        // no Adwaita Mono outside GNOME: the system's own monospace fonts
        let mono = "\"Cascadia Mono\", \"Consolas\", \"Menlo\", monospace";
        css.push_str(&format!(
            ":root {{ --monospace-font-family: {mono}; }}\n.monospace {{ font-family: {mono}; }}\n"
        ));
    }
    css.push_str(&format!(
        ".note-editor, .md-editor {{ font-size: {}pt; }}\n",
        (cfg.text_size - 4.0).max(10.0)
    ));
    for c in &cfg.palette {
        css.push_str(&format!(
            ".swatch-{id} {{ background-color: {hex}; }}\n",
            id = c.id,
            hex = c.hex
        ));
    }
    // the season stripe on Today, in the same shades as the accent (white stays white)
    let dark = adw::StyleManager::default().is_dark();
    for name in ["purple", "white", "green", "red", "black"] {
        let hex = if name == "white" { "#deddda" } else { season_accent(name, dark).0 };
        css.push_str(&format!(".season-{name} {{ background-color: {hex}; }}\n"));
    }
    // the app is dressed for the day: its accent follows the liturgical colour
    let chosen = match cfg.accent.as_str() {
        "system" => None,
        "season" | "" => {
            let today = chrono::Local::now().date_naive();
            let trad = bible_core::churchyear::Tradition::from_name(&cfg.tradition);
            Some(bible_core::churchyear::day_info(today, trad).colour.name().to_string())
        }
        other => Some(other.to_string()),
    };
    // the loading animations follow the accent; the desktop's is
    // libadwaita's blue
    crate::loader::set_accent(match &chosen {
        Some(c) => season_accent(c, adw::StyleManager::default().is_dark()).0,
        None => "#3584e4",
    });
    if let Some(colour) = chosen {
        let dark = adw::StyleManager::default().is_dark();
        let (bg, text) = season_accent(&colour, dark);
        css.push_str(&format!(
            "@define-color accent_bg_color {bg};\n\
             @define-color accent_fg_color #ffffff;\n\
             @define-color accent_color {text};\n\
             .passage-card {{ background-color: mix(@card_bg_color, {bg}, {tint}); }}\n",
            tint = if dark { 0.10 } else { 0.06 },
        ));
    }
    let Some(display) = gdk::Display::default() else {
        return;
    };
    CSS.with(|cell| {
        let mut slot = cell.borrow_mut();
        if let Some(old) = slot.take() {
            gtk::style_context_remove_provider_for_display(&display, &old);
        }
        let p = gtk::CssProvider::new();
        p.load_from_string(&css);
        gtk::style_context_add_provider_for_display(
            &display,
            &p,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        *slot = Some(p);
    });
}

/// The reader's distance key: the same colours, from near to far, as the
/// cross-reference page's legend, in whichever set Preferences chose.
pub fn distance_key_css() -> String {
    let stops: Vec<String> = (0..=8)
        .map(|i| {
            let (r, g, b) = crate::colours::distance(i as f64 / 8.0);
            format!("rgb({},{},{})", (r * 255.0).round(), (g * 255.0).round(), (b * 255.0).round())
        })
        .collect();
    format!(".xref-key {{ border-radius: 3px; background: linear-gradient(to right, {}); }}\n", stops.join(", "))
}

/// The fasting calendar's kinds: a tint on each day, and a brighter swatch
/// with a solid edge in the legend, in whichever set Preferences chose.
pub fn fasting_css() -> String {
    use crate::colours::{css, fasts};
    const TINT: [f64; 4] = [0.30, 0.22, 0.25, 0.22];
    const SWATCH: [f64; 4] = [0.55, 0.5, 0.55, 0.5];
    fasts()
        .iter()
        .enumerate()
        .map(|(i, (class, day, swatch, edge))| {
            format!(
                ".{class} {{ background: alpha({}, {}); }}\n.fast-swatch.{class} {{ background: alpha({}, {}); box-shadow: inset 0 0 0 1px {}; }}\n",
                css(*day),
                TINT[i],
                css(*swatch),
                SWATCH[i],
                css(*edge)
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{season_accent, ACCENTS};

    fn lum(h: &str) -> f64 {
        let h = h.trim_start_matches('#');
        let c = |i: usize| {
            let v = u8::from_str_radix(&h[i..i + 2], 16).unwrap() as f64 / 255.0;
            if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * c(0) + 0.7152 * c(2) + 0.0722 * c(4)
    }
    fn contrast(a: &str, b: &str) -> f64 {
        let (x, y) = (lum(a), lum(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn seasonal_accents_are_readable() {
        for c in ["purple", "white", "green", "red", "black", "blue"] {
            for dark in [false, true] {
                let (bg, text) = season_accent(c, dark);
                assert!(contrast("#ffffff", bg) >= 4.5, "{c} dark={dark}: white on {bg}");
                let page = if dark { "#242424" } else { "#fafafa" };
                assert!(contrast(text, page) >= 4.5, "{c} dark={dark}: {text} on {page}");
            }
        }
    }

    #[test]
    fn accent_ids_are_unique_and_named() {
        let mut ids: Vec<&str> = ACCENTS.iter().map(|a| a.0).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), ACCENTS.len());
        assert!(ACCENTS.iter().all(|a| !a.1.is_empty()));
    }

    #[test]
    fn each_colour_accent_has_its_own_shade() {
        let colours: Vec<&str> = ACCENTS.iter().map(|a| a.0).filter(|id| *id != "season" && *id != "system").collect();
        for dark in [false, true] {
            let mut seen: Vec<&str> = colours.iter().map(|c| season_accent(c, dark).0).collect();
            seen.sort();
            seen.dedup();
            assert_eq!(seen.len(), colours.len(), "dark={dark}");
        }
    }

    #[test]
    fn unknown_colours_fall_back_to_green() {
        assert_eq!(season_accent("rose", false), season_accent("green", false));
        assert_eq!(season_accent("", true), season_accent("green", true));
    }

    #[test]
    fn the_stylesheet_loads_for_every_look() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx();
            for (vintage, accent) in [(false, "system"), (true, "season"), (false, "purple"), (true, "")] {
                {
                    let mut c = ctx.config.borrow_mut();
                    c.vintage = vintage;
                    c.accent = accent.into();
                }
                super::load_css(&ctx);
            }
            for dark in [false, true] {
                adw::StyleManager::default().set_color_scheme(if dark { adw::ColorScheme::ForceDark } else { adw::ColorScheme::ForceLight });
                super::load_css(&ctx);
            }
        });
    }

    #[test]
    fn the_desktop_accent_is_the_default_and_first_choice() {
        assert_eq!(crate::config::Config::default().accent, "system");
        assert_eq!(ACCENTS[0].0, "system");
        assert!(ACCENTS.iter().any(|a| a.0 == "season"), "the church year stays a choice");
    }

}

