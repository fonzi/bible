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

/// The highlight colours, by id: (id, easier to tell apart, classic).
pub const HIGHLIGHTS: [(&str, &str, &str); 6] = [
    ("promises", "#f0e442", "#f5c211"),
    ("christ", "#0077bb", "#3584e4"),
    ("sin", "#cc3311", "#e01b24"),
    ("commands", "#66ccee", "#2ec27e"),
    ("prayer", "#cc79a7", "#9141ac"),
    ("history", "#ee6677", "#e66100"),
];

/// Move highlight colours still at one set's default to the other set's;
/// colours chosen by hand stay.
pub fn switch_palette(palette: &mut [crate::config::HighlightColour], classic: bool) {
    for c in palette.iter_mut() {
        if let Some((_, safe, old)) = HIGHLIGHTS.iter().find(|(id, safe, old)| *id == c.id && (safe.eq_ignore_ascii_case(&c.hex) || old.eq_ignore_ascii_case(&c.hex))) {
            c.hex = (if classic { *old } else { *safe }).to_string();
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
        switch_palette(&mut p, false);
        assert_eq!(p[0].hex, "#f0e442");
        assert_eq!(p[3].hex, "#66ccee");
        // the defaults come from here
        let ids: Vec<_> = crate::config::default_palette().iter().map(|c| (c.id.clone(), c.hex.clone())).collect();
        assert_eq!(ids, HIGHLIGHTS.map(|(id, safe, _)| (id.to_string(), safe.to_string())));
    }

    #[test]
    fn the_safe_set_stays_apart_and_classic_does_not_need_to() {
        let _l = lock();
        let mut all = SAFE_THEMES.to_vec();
        set_classic(false);
        all.extend([word(), WORD_DOT]);
        assert!(crate::testutil::least_apart(&all) >= 15.0);
    }
}
