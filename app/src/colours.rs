//! The app's two colour sets, chosen in Preferences → Look: "Easier to tell
//! apart" (the default: stays apart for every kind of colour blindness) and
//! "Classic" (the colours before 0.19). Every view asks here, so one switch
//! changes the whole app: link distances, highlights, themes and a searched
//! word.

use std::sync::atomic::{AtomicBool, Ordering};

static CLASSIC: AtomicBool = AtomicBool::new(false);

/// The config's name for each set.
pub const SAFE: &str = "safe";
pub const CLASSIC_SET: &str = "classic";

pub fn set_classic(on: bool) {
    CLASSIC.store(on, Ordering::Relaxed);
}

pub fn classic() -> bool {
    CLASSIC.load(Ordering::Relaxed)
}

/// Tests that switch the set, or check colours that follow it, hold this so
/// they don't change colours under each other.
#[cfg(test)]
pub static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
pub fn lock() -> std::sync::MutexGuard<'static, ()> {
    TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

type Rgb = (f64, f64, f64);

/// How far apart two colours are in lightness, as WCAG counts it: 1 to 21.
pub fn contrast(a: Rgb, b: Rgb) -> f64 {
    let lin = |v: f64| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    let l = |c: Rgb| 0.2126 * lin(c.0) + 0.7152 * lin(c.1) + 0.0722 * lin(c.2) + 0.05;
    let (x, y) = (l(a), l(b));
    x.max(y) / x.min(y)
}

/// Black or white, whichever is easier to read on a colour.
pub fn on(c: Rgb) -> Rgb {
    let (white, black) = ((1.0, 1.0, 1.0), (0.0, 0.0, 0.0));
    if contrast(c, white) > contrast(c, black) { white } else { black }
}

/// A colour deepened, or by night lightened, until a thin line of it can be
/// seen on the page: some of the themes' are pale.
pub fn seen(c: Rgb, page: Rgb) -> Rgb {
    let to = on(page);
    let mix = |k: f64| (c.0 + (to.0 - c.0) * k, c.1 + (to.1 - c.1) * k, c.2 + (to.2 - c.2) * k);
    (0..=20).map(|i| mix(i as f64 / 20.0)).find(|c| contrast(*c, page) >= 3.2).unwrap_or(to)
}

/// The colour for a link's distance (0 nearby, 1 the far ends of the Bible).
/// Easier to tell apart: bright gold through rose to deep violet, steadily
/// darker, so it reads by lightness alone (part of the "plasma" scale).
/// Classic: the rainbow, red near to violet far.
pub fn distance(t: f64) -> Rgb {
    if classic() {
        return classic_distance(t);
    }
    const STOPS: [u32; 11] = [0x0d0887, 0x41049d, 0x6a00a8, 0x8f0da4, 0xb12a90, 0xcc4778, 0xe16462, 0xf2844b, 0xfca636, 0xfcce25, 0xf0f921];
    let x = (0.9 - 0.68 * t.clamp(0.0, 1.0)) * 10.0;
    let i = (x.floor() as usize).min(9);
    let f = x - i as f64;
    let ch = |c: u32, k: u32| ((c >> k) & 0xff) as f64 / 255.0;
    let (a, b) = (STOPS[i], STOPS[i + 1]);
    let mix = |k| ch(a, k) + (ch(b, k) - ch(a, k)) * f;
    (mix(16), mix(8), mix(0))
}

fn classic_distance(t: f64) -> Rgb {
    let h = t.clamp(0.0, 1.0) * 0.78;
    let i = (h * 6.0).floor();
    let f = h * 6.0 - i;
    let (v, s) = (0.92, 0.85);
    let (p, q, u) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    match i as i32 % 6 {
        0 => (v, u, p),
        1 => (q, v, p),
        2 => (p, v, u),
        3 => (p, q, v),
        4 => (u, p, v),
        _ => (v, p, q),
    }
}

/// Each theme switched on takes the next of these, in every view.
pub const SAFE_THEMES: [Rgb; 6] = [
    (0.933, 0.467, 0.200), // #ee7733
    (0.400, 0.800, 0.933), // #66ccee
    (0.000, 0.620, 0.451), // #009e73
    (0.800, 0.475, 0.655), // #cc79a7
    (0.667, 0.200, 0.467), // #aa3377
    (0.800, 0.200, 0.067), // #cc3311
];
pub const CLASSIC_THEMES: [Rgb; 6] =
    [(0.94, 0.44, 0.37), (0.31, 0.72, 0.66), (0.44, 0.66, 1.0), (0.97, 0.66, 0.83), (0.64, 0.9, 0.21), (0.98, 0.57, 0.24)];

pub fn themes() -> [Rgb; 6] {
    if classic() {
        CLASSIC_THEMES
    } else {
        SAFE_THEMES
    }
}

/// A searched word's colour, and the gold mark on its verses.
pub fn word() -> Rgb {
    if classic() {
        (0.21, 0.52, 0.89)
    } else {
        (0.0, 0.447, 0.698) // #0072b2
    }
}
pub const WORD_DOT: Rgb = (0.96, 0.78, 0.25);

/// A colour as CSS and Pango write it, `#rrggbb`.
pub fn css(c: Rgb) -> String {
    let b = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", b(c.0), b(c.1), b(c.2))
}

/// A colour from `0xrrggbb`.
fn hex(v: u32) -> Rgb {
    (((v >> 16) & 0xff) as f64 / 255.0, ((v >> 8) & 0xff) as f64 / 255.0, (v & 0xff) as f64 / 255.0)
}

/// The parts of the Bible, in order, as the verse map and the
/// cross-reference views colour their books.
pub const GROUP_NAMES: [&str; 8] = ["Law", "History", "Poetry", "Prophets", "Gospels", "Acts", "Letters", "Revelation"];
/// Easier to tell apart: neighbours in the Bible's order differ most
/// (orange, sand, purple, vermilion; pale blue, pink, blue, rose).
const SAFE_GROUPS: [u32; 8] = [0xe69f00, 0xddcc77, 0xaa3377, 0xcc3311, 0x88ccee, 0xcc79a7, 0x0072b2, 0xee6677];
/// Classic: soft tints, Old Testament warm and New cool.
const CLASSIC_GROUPS: [Rgb; 8] = [
    (0.85, 0.55, 0.35),
    (0.80, 0.70, 0.40),
    (0.70, 0.55, 0.85),
    (0.85, 0.45, 0.55),
    (0.35, 0.70, 0.90),
    (0.40, 0.80, 0.70),
    (0.45, 0.60, 0.95),
    (0.55, 0.85, 0.55),
];

/// Each part of the Bible with its colour, in order.
pub fn groups() -> [(&'static str, Rgb); 8] {
    std::array::from_fn(|i| (GROUP_NAMES[i], if classic() { CLASSIC_GROUPS[i] } else { hex(SAFE_GROUPS[i]) }))
}

/// One part's colour, by name; grey for a name that isn't one.
pub fn group(name: &str) -> Rgb {
    groups().iter().find(|(n, _)| *n == name).map(|(_, c)| *c).unwrap_or((0.6, 0.6, 0.6))
}

/// The timeline's eras, in turn, behind their names: pale, so the names
/// read on them; each differs most from the one beside it.
pub fn eras() -> [Rgb; 6] {
    let set = if classic() {
        [0x99c1f1, 0x8ff0a4, 0xf9f06b, 0xffbe6f, 0xdc8add, 0xcdab8f]
    } else {
        [0x77aadd, 0xeedd88, 0xffaabb, 0x99ddff, 0xaaaa00, 0xee8866]
    };
    set.map(hex)
}

/// The timeline's lanes. One set for both: nine colours dark enough for
/// white names on them can't all stay apart, and each lane is named and
/// has its own row, so the colour only adds to that.
pub fn lane(id: &str) -> Rgb {
    hex(match id {
        "bible" => 0x3584e4,
        "united" => 0x9141ac,
        "israel" => 0x26a269,
        "judah" => 0xe66100,
        "prophets" => 0xc061cb,
        "powers" => 0x865e3c,
        "rulers" => 0xa51d2d,
        "world" => 0x2190a4,
        "church" => 0xc64600,
        _ => 0x77767b,
    })
}

/// The fasting calendar's kinds, by their style class (strict, a fast day,
/// abstinence, no fasting), each with its days' tint, its legend swatch and
/// the swatch's edge. Each day also carries its kind's mark and name, so the
/// colour only adds to them.
pub fn fasts() -> [(&'static str, Rgb, Rgb, Rgb); 4] {
    const NAMES: [&str; 4] = ["fast-strict", "fast-day", "fast-abstinence", "fast-free"];
    if classic() {
        let set = [(0xc01c28, 0xe01b24, 0xe01b24), (0x9141ac, 0xc061cb, 0xc061cb), (0xe5a50a, 0xf5c211, 0xe5a50a), (0x2ec27e, 0x33d17a, 0x2ec27e)];
        std::array::from_fn(|i| (NAMES[i], hex(set[i].0), hex(set[i].1), hex(set[i].2)))
    } else {
        let set = [0xcc3311, 0xaa3377, 0xf0e442, 0x33bbee];
        std::array::from_fn(|i| (NAMES[i], hex(set[i]), hex(set[i]), hex(set[i])))
    }
}

/// The links of the chapter or verse picked on the cross-reference pages,
/// over the others (which are faded then). Blue stays apart from every
/// distance colour in both sets.
pub const PICKED: Rgb = (0.21, 0.52, 0.89);

/// The one link you clicked, over everything. Classic: gold. Easier to tell
/// apart: the text colour (`fg`), since gold is also the nearest links'
/// colour; it's drawn with a halo of the background so it stands out.
pub fn current_link(fg: Rgb) -> Rgb {
    if classic() {
        (0.96, 0.76, 0.07)
    } else {
        fg
    }
}

/// Draw the path set on `cr` as the one link you clicked, filled or
/// stroked; `fg` is the text colour. In the easier set it gets a halo of
/// the background, so it shows over links of any colour. The source stays
/// the link's colour, for any marks drawn after it.
pub fn draw_current(cr: &gtk::cairo::Context, fg: Rgb, fill: bool) {
    if !classic() {
        cr.set_source_rgba(1.0 - fg.0, 1.0 - fg.1, 1.0 - fg.2, 0.9);
        cr.set_line_width(if fill { 3.0 } else { 6.0 });
        let _ = cr.stroke_preserve();
    }
    let (r, g, b) = current_link(fg);
    cr.set_source_rgba(r, g, b, 0.95);
    cr.set_line_width(3.0);
    let _ = if fill { cr.fill() } else { cr.stroke() };
}

/// The searched words in the search page's results.
pub const FOUND: &str = "#f6d32d";

/// A printed page, by day or by night.
pub const PAPER: Rgb = (1.0, 1.0, 1.0);
pub const INK: Rgb = (0.12, 0.12, 0.12);
/// The colours a study can have: the colour-blind-safe set (Okabe-Ito),
/// named for people who can't tell them apart by sight.
pub const STUDY_COLOURS: &[(&str, &str)] = &[
    ("Orange", "#E69F00"),
    ("Sky", "#56B4E9"),
    ("Green", "#009E73"),
    ("Yellow", "#F0E442"),
    ("Blue", "#0072B2"),
    ("Vermilion", "#D55E00"),
    ("Purple", "#CC79A7"),
];

/// The highlight colours, by id: (id, easier to tell apart, classic).
pub const HIGHLIGHTS: [(&str, &str, &str); 6] = [
    ("promises", "#f0e442", "#f5c211"),
    ("christ", "#0077bb", "#3584e4"),
    ("sin", "#cc3311", "#e01b24"),
    ("commands", "#66ccee", "#2ec27e"),
    ("prayer", "#cc79a7", "#9141ac"),
    ("history", "#ee6677", "#e66100"),
];

/// What each looks like, in the usual set and in the classic one.
pub const NAMES: [(&str, &str); 6] = [("Yellow", "Yellow"), ("Blue", "Blue"), ("Red", "Red"), ("Light blue", "Green"), ("Pink", "Purple"), ("Coral", "Orange")];

/// Move highlight colours still at one set's default to the other set's;
/// colours chosen by hand stay.
pub fn switch_palette(palette: &mut [crate::config::HighlightColour], classic: bool) {
    for c in palette.iter_mut() {
        if let Some((_, safe, old)) = HIGHLIGHTS.iter().find(|(id, safe, old)| *id == c.id && (safe.eq_ignore_ascii_case(&c.hex) || old.eq_ignore_ascii_case(&c.hex))) {
            c.hex = (if classic { *old } else { *safe }).to_string();
            // its name goes with it, unless you gave it one
            if let Some((usual, was)) = HIGHLIGHTS.iter().position(|h| h.0 == c.id).map(|i| NAMES[i]).filter(|n| n.0 == c.name || n.1 == c.name) {
                c.name = (if classic { was } else { usual }).to_string();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_switch_changes_every_colour_and_back() {
        let _l = lock();
        set_classic(false);
        let (d, t, w) = (distance(0.3), themes(), word());
        set_classic(true);
        assert_ne!(distance(0.3), d);
        let (r, g, b) = distance(0.0);
        assert!(r > 0.9 && g < 0.15 && b < 0.15, "classic: red nearby");
        assert_eq!(themes(), CLASSIC_THEMES);
        assert_ne!(word(), w);
        set_classic(false);
        assert_eq!((distance(0.3), themes(), word()), (d, t, w));
    }

    #[test]
    fn highlights_switch_sets_and_hand_chosen_ones_stay() {
        let mut p = crate::config::default_palette();
        p[2].hex = "#123456".into();
        switch_palette(&mut p, true);
        assert_eq!(p[0].hex, "#f5c211");
        assert_eq!(p[2].hex, "#123456", "chosen by hand");
        assert_eq!((p[3].name.as_str(), p[5].name.as_str()), ("Green", "Orange"), "called what they look like");
        switch_palette(&mut p, false);
        assert_eq!(p[0].hex, "#f0e442");
        assert_eq!(p[3].hex, "#66ccee");
        // the defaults come from here
        let ids: Vec<_> = crate::config::default_palette().iter().map(|c| (c.id.clone(), c.hex.clone())).collect();
        assert_eq!(ids, HIGHLIGHTS.map(|(id, _, classic)| (id.to_string(), classic.to_string())), "the rainbow's own, as it comes");
    }

    #[test]
    fn the_safe_set_stays_apart_and_classic_does_not_need_to() {
        let _l = lock();
        let mut all = SAFE_THEMES.to_vec();
        set_classic(false);
        all.extend([word(), WORD_DOT]);
        assert!(crate::testutil::least_apart(&all) >= 15.0);
    }

    #[test]
    fn the_safe_groups_eras_and_fasts_stay_apart_and_beat_classic() {
        use crate::testutil::least_apart;
        let _l = lock();
        let sets = || {
            let g: Vec<Rgb> = groups().iter().map(|(_, c)| *c).collect();
            let f: Vec<Rgb> = fasts().iter().map(|(_, _, c, _)| *c).collect();
            (least_apart(&g), least_apart(&eras()), least_apart(&f))
        };
        set_classic(true);
        let old = sets();
        set_classic(false);
        let new = sets();
        assert!(new.0 >= 15.0 && new.0 > old.0 * 2.0, "the parts of the Bible: {new:?} against {old:?}");
        assert!(new.1 >= 15.0 && new.1 > old.1, "eras: {new:?} against {old:?}");
        assert!(new.2 >= 30.0, "fasting kinds: {new:?}");
        // neighbours in the Bible's order, and eras side by side, most of all
        let g = groups();
        for w in g.windows(2) {
            assert!(least_apart(&[w[0].1, w[1].1]) >= 15.0, "{} and {}", w[0].0, w[1].0);
        }
    }

    #[test]
    fn groups_eras_and_fasts_follow_the_switch() {
        let _l = lock();
        set_classic(false);
        let safe = (groups(), eras(), fasts());
        assert_eq!(group("Law"), hex(0xe69f00));
        set_classic(true);
        assert_ne!(groups(), safe.0);
        assert_ne!(eras(), safe.1);
        assert_ne!(fasts(), safe.2);
        assert_eq!(group("Law"), (0.85, 0.55, 0.35), "classic is as before");
        assert_eq!(group("nothing"), (0.6, 0.6, 0.6));
        set_classic(false);
        assert_eq!((groups(), eras(), fasts()), safe);
    }

    #[test]
    fn the_clicked_link_shows_over_the_nearest_links_in_the_safe_set() {
        let _l = lock();
        set_classic(false);
        let fg = (1.0, 1.0, 1.0);
        assert_eq!(current_link(fg), fg, "the text colour, not gold");
        // gold is what the nearest links are drawn in; the text colour isn't
        assert!(crate::testutil::least_apart(&[current_link((0.0, 0.0, 0.0)), distance(0.0)]) >= 20.0);
        set_classic(true);
        assert_eq!(current_link(fg), (0.96, 0.76, 0.07));
        set_classic(false);
        // the picked links' blue stays apart from every distance in both sets
        for c in [false, true] {
            set_classic(c);
            for i in 0..=10 {
                assert!(crate::testutil::least_apart(&[PICKED, distance(i as f64 / 10.0)]) >= 10.0, "classic {c}, {i}");
            }
        }
        set_classic(false);
    }

    #[test]
    fn colours_are_written_as_css() {
        assert_eq!(css(hex(0x0072b2)), "#0072b2");
        assert_eq!(css((1.2, -0.1, 0.5)), "#ff0080");
    }
}
