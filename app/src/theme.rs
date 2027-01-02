//! The app's stylesheet and accent colours: text size, typography, and the
//! liturgical colour of the day.

use crate::ctx::Ctx;
use gtk::gdk;
use gtk::prelude::*;
use std::cell::RefCell;

thread_local! {
    static CSS: RefCell<Option<gtk::CssProvider>> = const { RefCell::new(None) };
}

/// Accent choices in Preferences: id, name. ("white" is Gold here, as it was
/// kept before white days had a white of their own.)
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
/// the page), tuned for contrast in light and dark. White days are white
/// where the page is dark, with dark words on it, and nearly black where it's
/// light: a middle grey looked switched off. (Never gold: the owner.)
pub fn season_accent(colour: &str, dark: bool) -> (&'static str, &'static str) {
    match (colour, dark) {
        ("purple", false) => ("#7340a8", "#6a3a9e"),
        ("purple", true) => ("#7d4bb5", "#c4a3ee"),
        ("gold", false) => ("#946600", "#835a00"),
        ("gold", true) => ("#946600", "#e6c06a"),
        ("white", false) => ("#3a3a3a", "#3a3a3a"),
        ("white", true) => ("#dedede", "#f2f2f2"),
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

/// A colour's lightness as the eye takes it, 0 to 1 (WCAG's).
fn lum(h: &str) -> f64 {
    let h = h.trim_start_matches('#');
    let c = |i: usize| {
        let v = h.get(i..i + 2).and_then(|x| u8::from_str_radix(x, 16).ok()).unwrap_or(0) as f64 / 255.0;
        if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * c(0) + 0.7152 * c(2) + 0.0722 * c(4)
}

/// How far apart two colours are in lightness, 1 to 21; words need 4.5.
pub fn contrast(a: &str, b: &str) -> f64 {
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// A colour code as people type it (#0F8B8D, 0f8b8d, #abc), as "#rrggbb".
pub fn parse_hex(text: &str) -> Option<String> {
    let h = text.trim().trim_start_matches('#').to_ascii_lowercase();
    if !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    match h.len() {
        6 => Some(format!("#{h}")),
        3 => Some(h.chars().fold("#".to_string(), |s, c| s + &format!("{c}{c}"))),
        _ => None,
    }
}

/// The words that read best on a colour, black or white.
pub fn words_on(hex: &str) -> &'static str {
    if contrast("#ffffff", hex) >= 4.5 || contrast("#ffffff", hex) >= contrast("#000000", hex) { "#ffffff" } else { "#000000" }
}

/// `hex` moved towards white or black until it can be read on the page.
fn readable(hex: &str, dark: bool) -> String {
    let (page, to) = if dark { ("#3a3a3a", 255.0) } else { ("#fafafa", 0.0) };
    let mut c: Vec<f64> = (0..3).map(|i| u8::from_str_radix(&hex[1 + i * 2..3 + i * 2], 16).unwrap_or(128) as f64).collect();
    loop {
        let now = format!("#{:02x}{:02x}{:02x}", c[0].round() as u8, c[1].round() as u8, c[2].round() as u8);
        if contrast(&now, page) >= 4.6 || c.iter().all(|v| (v - to).abs() < 1.0) {
            return now;
        }
        for v in &mut c {
            *v += (to - *v) * 0.08;
        }
    }
}

/// The accent for a liturgical colour, a preset or your own hex code: as a
/// background, and as words on the page.
pub fn accent(colour: &str, dark: bool) -> (String, String) {
    if colour.starts_with('#') {
        return match parse_hex(colour) {
            Some(h) => (h.clone(), readable(&h, dark)),
            None => accent("blue", dark),
        };
    }
    let (bg, text) = season_accent(colour, dark);
    (bg.into(), text.into())
}

/// The liturgical colour of today.
pub fn colour_today(tradition: &str) -> &'static str {
    let trad = bible_core::churchyear::Tradition::from_name(tradition);
    bible_core::churchyear::day_info(crate::clock::today(), trad).colour.name()
}

/// The desktop's accent, where it tells (libadwaita 1.6); else GNOME's blue.
pub fn desktop_accent() -> String {
    let m = adw::StyleManager::default();
    if m.find_property("accent-color-rgba").is_some() {
        let c = m.property::<gdk::RGBA>("accent-color-rgba");
        let two = |x: f32| (x * 255.0).round() as u8;
        return format!("#{:02x}{:02x}{:02x}", two(c.red()), two(c.green()), two(c.blue()));
    }
    "#3584e4".into()
}

/// What's written on an accent: white, but for the white of white days and
/// what's too light for it.
pub fn on_accent(colour: &str, dark: bool) -> &'static str {
    match colour {
        "white" if dark => "#1e1e1e",
        c if c.starts_with('#') => words_on(&accent(c, dark).0),
        _ => "#ffffff",
    }
}

/// The accent's colour for a choice in Preferences on a day of this
/// liturgical colour. None: the desktop's.
pub fn accent_for(choice: &str, day: &str) -> Option<String> {
    match choice {
        "system" => None,
        "season" | "" => Some(day.to_string()),
        "white" => Some("gold".into()),
        other => Some(other.to_string()),
    }
}

/// The accent as the app's own styles name it, and as GNOME's do since GTK
/// 4.16: without the second, buttons and switches kept the desktop's colour
/// beside ours.
pub fn accent_css(colour: &str, dark: bool, variables: bool) -> String {
    let (bg, text) = accent(colour, dark);
    let fg = on_accent(colour, dark);
    let mut css = format!("@define-color accent_bg_color {bg};\n@define-color accent_fg_color {fg};\n@define-color accent_color {text};\n");
    if variables {
        css.push_str(&format!(":root {{ --accent-bg-color: {bg}; --accent-fg-color: {fg}; --accent-color: {text}; }}\n"));
    }
    if fg != "#ffffff" {
        // a white knob can't be seen on white
        css.push_str("switch:checked > slider { background-color: #3a3a3a; }\n");
    }
    css
}

/// The passage of the day: a touch of its colour. On white days none, only a
/// little lighter where the cards are dark.
pub fn passage_css(colour: &str, dark: bool) -> String {
    let (tint, much) = match (colour, dark) {
        ("white", true) => ("#ffffff".to_string(), 0.05),
        ("white", false) => ("#ffffff".to_string(), 0.0),
        (c, dark) => (accent(c, dark).0, if dark { 0.10 } else { 0.06 }),
    };
    format!(".passage-card {{ background-color: mix(@card_bg_color, {tint}, {much}); }}\n")
}

/// (Re)load the app stylesheet; text size and highlight colours come from settings.
pub fn load_css(ctx: &Ctx) {
    dress(&ctx.config.borrow());
}

/// The same by the settings alone, for a window before the app's own.
pub fn dress(cfg: &crate::config::Config) {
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
    // your own words, as easy to read as the verse they're under
    css.push_str(&format!("label.note-read {{ font-size: {}pt; }}\n", (cfg.text_size - 2.0).max(11.0)));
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
    let day = colour_today(&cfg.tradition);
    let chosen = accent_for(&cfg.accent, day);
    // the loading animations follow the accent
    crate::loader::set_accent(&match &chosen {
        Some(c) => accent(c, dark).0,
        None => desktop_accent(),
    });
    if let Some(colour) = &chosen {
        css.push_str(&accent_css(colour, dark, gtk::minor_version() >= 16));
    }
    css.push_str(&passage_css(chosen.as_deref().unwrap_or(day), dark));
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

/// Light, dark, or as the desktop is.
pub fn apply_style(style: &str) {
    adw::StyleManager::default().set_color_scheme(match style {
        "light" => adw::ColorScheme::ForceLight,
        "dark" => adw::ColorScheme::ForceDark,
        _ => adw::ColorScheme::Default,
    });
}

#[cfg(test)]
mod tests {
    use super::contrast;
    use super::{season_accent, ACCENTS};

    #[test]
    fn seasonal_accents_are_readable() {
        for c in ["purple", "white", "gold", "green", "red", "black", "blue"] {
            for dark in [false, true] {
                let (bg, text) = season_accent(c, dark);
                assert!(contrast(super::on_accent(c, dark), bg) >= 4.5, "{c} dark={dark}: words on {bg}");
                let page = if dark { "#242424" } else { "#fafafa" };
                assert!(contrast(text, page) >= 4.5, "{c} dark={dark}: {text} on {page}");
            }
        }
    }

    /// Any colour someone types can be read, as a button and as words.
    #[test]
    fn a_colour_of_your_own_is_always_readable() {
        use super::*;
        for (typed, hex) in [("#0F8B8D", "#0f8b8d"), (" 0f8b8d ", "#0f8b8d"), ("#abc", "#aabbcc")] {
            assert_eq!(parse_hex(typed).as_deref(), Some(hex));
        }
        for wrong in ["", "#", "teal", "#12345", "#1234567", "#12 456", "é0f8b8"] {
            assert_eq!(parse_hex(wrong), None, "{wrong}");
        }
        for hex in ["#000000", "#ffffff", "#ffff00", "#0f8b8d", "#777777", "#ff00ff", "#0000ff", "#8a8a8a", "#e01b24"] {
            for dark in [false, true] {
                let (bg, text) = accent(hex, dark);
                assert_eq!(bg, hex, "what was typed is what's shown");
                assert!(contrast(on_accent(hex, dark), &bg) >= 4.5, "on {hex}");
                assert!(contrast(&text, if dark { "#303030" } else { "#fafafa" }) >= 4.5, "{text} for {hex}, dark: {dark}");
            }
        }
        assert_eq!(accent_for("#0f8b8d", "white").as_deref(), Some("#0f8b8d"));
    }

    /// The owner, on Christmas Day: "white but yellow tone?"
    #[test]
    fn a_white_day_is_white_everywhere() {
        use super::*;
        assert_eq!(accent_for("season", "white").as_deref(), Some("white"));
        assert_eq!(accent_for("white", "purple").as_deref(), Some("gold"), "Gold, for whoever chose it");
        assert_eq!(accent_for("system", "white"), None);
        for dark in [false, true] {
            let all = accent_css("white", dark, true) + &passage_css("white", dark) + season_accent("white", dark).0;
            for hex in all.split('#').skip(1).filter_map(|h| h.get(..6)).filter(|h| h.chars().all(|c| c.is_ascii_hexdigit())) {
                assert!(hex[..2] == hex[2..4] && hex[2..4] == hex[4..], "#{hex} has a tone of its own (dark: {dark})");
            }
            // GNOME's own buttons too, not only ours
            assert!(accent_css("purple", dark, true).contains("--accent-bg-color: #7"));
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

