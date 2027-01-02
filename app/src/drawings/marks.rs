//! What a drawing is made of: discs, lines, bands and words, each laid out as
//! data (so a test can look at it), painted here, and found under the
//! pointer here. Every drawing of this page goes through these three.

#[cfg(test)]
use crate::colours::contrast;
use crate::colours::{on, seen};
use gtk::{cairo, pango};
use std::f64::consts::TAU;

pub type At = (f64, f64);
type Rgb = (f64, f64, f64);

/// A colour by what it's for; which one that is depends on the set picked in
/// Preferences, and on day or night.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ink {
    /// one of the themes' colours
    Theme(usize),
    /// words on a shape of that colour
    On(usize),
    /// one of the timeline's eras, and words on it
    Era(usize),
    OnEra,
    /// the page's own words, and behind them
    Text,
    Page,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side {
    Start,
    Middle,
    End,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Disc(At, f64),
    /// a box with round ends of this radius: x, y, width, height
    Block(f64, f64, f64, f64, f64),
    Line(Vec<At>),
    /// a closed shape, its outline
    Band(Vec<At>),
    /// words on a line whose left, middle or right end is at a spot
    Words { at: At, text: String, size: f64, bold: bool, serif: bool, side: Side, turned: bool, wide: f64 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub shape: Shape,
    pub ink: Ink,
    pub alpha: f64,
    /// a line's width; an edge round a shape, in `ink`, with the page's own
    /// colour inside. 0: filled
    pub width: f64,
    /// what it stands for in the panel's list
    pub item: Option<usize>,
}

impl Mark {
    fn new(shape: Shape, ink: Ink) -> Mark {
        Mark { shape, ink, alpha: 1.0, width: 0.0, item: None }
    }
    pub fn disc(at: At, r: f64, ink: Ink) -> Mark {
        Mark::new(Shape::Disc(at, r), ink)
    }
    pub fn block(x: f64, y: f64, w: f64, h: f64, ink: Ink) -> Mark {
        Mark::new(Shape::Block(x, y, w, h, 0.0), ink)
    }
    pub fn pill(x: f64, y: f64, w: f64, h: f64, ink: Ink) -> Mark {
        Mark::new(Shape::Block(x, y, w, h, h / 2.0), ink)
    }
    pub fn line(pts: Vec<At>, width: f64, ink: Ink) -> Mark {
        Mark { width, ..Mark::new(Shape::Line(pts), ink) }
    }
    pub fn band(pts: Vec<At>, ink: Ink) -> Mark {
        Mark::new(Shape::Band(pts), ink)
    }
    pub fn of(self, item: usize) -> Mark {
        Mark { item: Some(item), ..self }
    }
    pub fn alpha(self, alpha: f64) -> Mark {
        Mark { alpha, ..self }
    }
    pub fn edge(self, width: f64) -> Mark {
        Mark { width, ..self }
    }

    /// The box it takes up: x, y, width, height.
    pub fn bounds(&self) -> (f64, f64, f64, f64) {
        let round = |p: &[At]| {
            let (mut a, mut b, mut c, mut d) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
            for (x, y) in p {
                (a, b, c, d) = (a.min(*x), b.min(*y), c.max(*x), d.max(*y));
            }
            (a, b, c - a, d - b)
        };
        match &self.shape {
            Shape::Disc(c, r) => (c.0 - r, c.1 - r, r * 2.0, r * 2.0),
            Shape::Block(x, y, w, h, _) => (*x, *y, *w, *h),
            Shape::Line(p) | Shape::Band(p) => round(p),
            Shape::Words { at, size, side, wide, turned: false, .. } => {
                let x = match side {
                    Side::Start => at.0,
                    Side::Middle => at.0 - wide / 2.0,
                    Side::End => at.0 - wide,
                };
                (x, at.1 - size * 0.65, *wide, size * 1.3)
            }
            Shape::Words { at, wide, .. } => {
                let d = wide * TURN.sin();
                (at.0 - wide * TURN.cos(), at.1, wide * TURN.cos(), d)
            }
        }
    }
}

/// How far names under a row lean.
const TURN: f64 = 60.0 * std::f64::consts::PI / 180.0;

/// The room there is, and how wide words come out in it.
pub struct Room<'a> {
    pub w: f64,
    pub h: f64,
    /// (words, size, bold, serif) to how wide
    pub wide: &'a dyn Fn(&str, f64, bool, bool) -> f64,
}

impl Room<'_> {
    /// Words whose middle height is at `at`.
    pub fn words(&self, at: At, text: &str, size: f64, bold: bool, side: Side, ink: Ink) -> Mark {
        Mark::new(Shape::Words { at, text: text.into(), size, bold, serif: false, side, turned: false, wide: (self.wide)(text, size, bold, false) }, ink)
    }

    /// Words leaning up to a spot, to stand close together under a row.
    pub fn leaning(&self, at: At, text: &str, size: f64, ink: Ink) -> Mark {
        Mark::new(Shape::Words { at, text: text.into(), size, bold: false, serif: false, side: Side::End, turned: true, wide: (self.wide)(text, size, false, false) }, ink)
    }

    /// As much of a verse as there's room for, in the Bible's letters.
    pub fn verse(&self, at: At, text: &str, size: f64, most: f64, ink: Ink) -> Mark {
        let mut text = text.to_string();
        if (self.wide)(&text, size, false, true) > most {
            while let Some(i) = text.trim_end_matches('…').trim_end().rfind(' ') {
                text.truncate(i);
                text = format!("{}…", text.trim_end_matches([',', ';', ':', '.', ' ']));
                if (self.wide)(&text, size, false, true) <= most {
                    break;
                }
            }
        }
        let wide = (self.wide)(&text, size, false, true);
        Mark::new(Shape::Words { at, text, size, bold: false, serif: true, side: Side::Start, turned: false, wide }, ink)
    }
}

/// What can lay itself out in the room there is.
pub trait Lay {
    fn lay(&self, r: &Room) -> Vec<Mark>;
}

/// A bend from one spot to another, drawn towards a third.
pub fn bend(a: At, by: At, z: At) -> Vec<At> {
    (0..=24)
        .map(|i| {
            let t = i as f64 / 24.0;
            let u = 1.0 - t;
            (u * u * a.0 + 2.0 * u * t * by.0 + t * t * z.0, u * u * a.1 + 2.0 * u * t * by.1 + t * t * z.1)
        })
        .collect()
}

/// From one side to another, level at both ends.
pub fn flow(a: At, z: At) -> Vec<At> {
    (0..=24)
        .map(|i| {
            let t = i as f64 / 24.0;
            let s = t * t * (3.0 - 2.0 * t);
            (a.0 + (z.0 - a.0) * t, a.1 + (z.1 - a.1) * s)
        })
        .collect()
}

/// An arch over a level line, no higher than `high`.
pub fn arch(x0: f64, x1: f64, y: f64, high: f64) -> Vec<At> {
    let (m, r) = ((x0 + x1) / 2.0, (x1 - x0).abs() / 2.0);
    (0..=48)
        .map(|i| {
            let a = TAU / 2.0 * i as f64 / 48.0;
            (m - r * a.cos(), y - r.min(high) * a.sin())
        })
        .collect()
}

fn to_line(p: At, pts: &[At]) -> f64 {
    pts.windows(2)
        .map(|s| {
            let (a, b) = (s[0], s[1]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy).max(1e-9)).clamp(0.0, 1.0);
            (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
        })
        .fold(f64::MAX, f64::min)
}

fn inside(p: At, pts: &[At]) -> bool {
    let mut odd = false;
    for (i, a) in pts.iter().enumerate() {
        let b = pts[(i + 1) % pts.len()];
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
            odd = !odd;
        }
    }
    odd
}

/// What's under the pointer: the thing itself before a line that leads to it.
pub fn hit(marks: &[Mark], p: At) -> Option<usize> {
    let on = |m: &&Mark| match &m.shape {
        Shape::Disc(c, r) => (p.0 - c.0).hypot(p.1 - c.1) <= r + 4.0,
        Shape::Band(pts) => inside(p, pts),
        Shape::Line(_) => false,
        _ => {
            let (x, y, w, h) = m.bounds();
            (x..=x + w).contains(&p.0) && (y..=y + h).contains(&p.1)
        }
    };
    let mine = || marks.iter().rev().filter(|m| m.item.is_some());
    mine().find(on).or_else(|| {
        let far = |m: &Mark| if let Shape::Line(pts) = &m.shape { to_line(p, pts) - m.width / 2.0 } else { f64::MAX };
        mine().map(|m| (far(m), m)).filter(|(d, _)| *d <= 4.0).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, m)| m)
    })?
    .item
}

/// The colours of the page it's drawn on.
pub struct Page {
    pub text: Rgb,
    pub page: Rgb,
}

impl Page {
    fn rgb(&self, i: Ink) -> Rgb {
        let theme = |i: usize| seen(crate::colours::themes()[i % 6], self.page);
        match i {
            Ink::Theme(i) => theme(i),
            Ink::On(i) => on(theme(i)),
            Ink::Era(i) => crate::colours::eras()[i % 6],
            // (they're pale, by day and by night)
            Ink::OnEra => on(crate::colours::eras()[0]),
            Ink::Text => self.text,
            Ink::Page => self.page,
        }
    }
}

pub fn font(pl: &pango::Layout, size: f64, bold: bool, serif: bool) {
    let mut f = if serif { pango::FontDescription::from_string("Literata, serif") } else { pl.context().font_description().unwrap_or_default() };
    f.set_absolute_size(size * pango::SCALE as f64);
    f.set_weight(if bold { pango::Weight::Bold } else { pango::Weight::Normal });
    pl.set_font_description(Some(&f));
}

/// How wide words are on this layout.
pub fn measured(pl: &pango::Layout, text: &str, size: f64, bold: bool, serif: bool) -> f64 {
    font(pl, size, bold, serif);
    pl.set_text(text);
    pl.pixel_size().0 as f64
}

/// Draws them in order; with one picked, the lines that aren't its are faint.
pub fn paint(cr: &cairo::Context, pl: &pango::Layout, marks: &[Mark], page: &Page, picked: Option<usize>) {
    cr.set_line_join(cairo::LineJoin::Round);
    for m in marks {
        let other = picked.is_some() && m.item != picked;
        let quiet = match &m.shape {
            Shape::Line(_) if other => 0.35,
            Shape::Band(_) if other && m.item.is_some() => 0.45,
            _ => 1.0,
        };
        let c = page.rgb(m.ink);
        let ink = || cr.set_source_rgba(c.0, c.1, c.2, m.alpha * quiet);
        let shape = |m: &Mark| {
            // (an edge, with the page inside it)
            if m.width > 0.0 {
                cr.set_source_rgb(page.page.0, page.page.1, page.page.2);
                let _ = cr.fill_preserve();
                ink();
                cr.set_line_width(m.width);
                let _ = cr.stroke();
            } else {
                ink();
                let _ = cr.fill();
            }
        };
        cr.new_path();
        match &m.shape {
            Shape::Disc(at, r) => {
                cr.arc(at.0, at.1, *r, 0.0, TAU);
                shape(m);
            }
            Shape::Block(x, y, w, h, r) => {
                if *r > 0.0 {
                    cr.arc(x + r, y + r, *r, TAU / 4.0, TAU * 0.75);
                    cr.arc(x + w - r, y + h - r, *r, TAU * 0.75, TAU * 1.25);
                    cr.close_path();
                } else {
                    cr.rectangle(*x, *y, *w, *h);
                }
                shape(m);
            }
            Shape::Line(pts) | Shape::Band(pts) => {
                for p in pts {
                    cr.line_to(p.0, p.1);
                }
                if matches!(m.shape, Shape::Band(_)) {
                    cr.close_path();
                    ink();
                    let _ = cr.fill();
                } else {
                    ink();
                    cr.set_line_width(m.width);
                    let _ = cr.stroke();
                }
            }
            Shape::Words { at, text, size, bold, serif, side, turned, .. } => {
                font(pl, *size, *bold, *serif);
                pl.set_text(text);
                let (w, h) = pl.pixel_size();
                let (w, h) = (w as f64, h as f64);
                let _ = cr.save();
                cr.translate(at.0, at.1);
                if *turned {
                    cr.rotate(-TURN);
                }
                cr.translate(
                    match side {
                        Side::Start => 0.0,
                        Side::Middle => -w / 2.0,
                        Side::End => -w,
                    },
                    -h / 2.0,
                );
                // words on the page read over the lines that pass behind them
                if m.ink == Ink::Text && !turned {
                    cr.move_to(0.0, 0.0);
                    pangocairo::functions::layout_path(cr, pl);
                    cr.set_source_rgba(page.page.0, page.page.1, page.page.2, 0.9);
                    cr.set_line_width(4.0);
                    let _ = cr.stroke();
                }
                cr.move_to(0.0, 0.0);
                ink();
                pangocairo::functions::show_layout(cr, pl);
                let _ = cr.restore();
            }
        }
    }
}

/// For the layouts' tests: a room whose letters are all as wide as one
/// another, a little wider than most are.
#[cfg(test)]
pub fn letters(t: &str, size: f64, bold: bool, _: bool) -> f64 {
    t.chars().count() as f64 * size * if bold { 0.6 } else { 0.55 }
}

/// Everything in sight, and no words over others: what every layout owes.
#[cfg(test)]
pub fn untidy(marks: &[Mark], w: f64, h: f64) -> Vec<String> {
    let mut bad = vec![];
    for m in marks {
        let (x, y, mw, mh) = m.bounds();
        if x < -0.5 || y < -0.5 || x + mw > w + 0.5 || y + mh > h + 0.5 {
            bad.push(format!("past the edge of {w}×{h}: {m:?}"));
        }
    }
    let words: Vec<&Mark> = marks.iter().filter(|m| matches!(m.shape, Shape::Words { turned: false, .. })).collect();
    for (i, a) in words.iter().enumerate() {
        for b in &words[i + 1..] {
            let (p, q) = (a.bounds(), b.bounds());
            // (a line's own height leaves a little between two)
            if p.0 < q.0 + q.2 && q.0 < p.0 + p.2 && p.1 + 3.0 < q.1 + q.3 && q.1 + 3.0 < p.1 + p.3 {
                bad.push(format!("one over the other: {:?} {:?}", a.shape, b.shape));
            }
        }
    }
    bad
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_s_under_the_pointer_is_the_thing_before_the_line_to_it() {
        let marks = vec![
            Mark::line(vec![(0.0, 0.0), (100.0, 0.0)], 2.0, Ink::Text).of(0),
            Mark::line(vec![(0.0, 6.0), (100.0, 6.0)], 2.0, Ink::Text).of(1),
            Mark::disc((100.0, 0.0), 10.0, Ink::Text).of(2),
            Mark::band(vec![(0.0, 50.0), (50.0, 50.0), (50.0, 80.0), (0.0, 80.0)], Ink::Text).of(3),
            Mark::disc((200.0, 0.0), 10.0, Ink::Text),
        ];
        assert_eq!(hit(&marks, (40.0, 1.0)), Some(0));
        assert_eq!(hit(&marks, (40.0, 5.0)), Some(1), "the nearer line");
        assert_eq!(hit(&marks, (95.0, 1.0)), Some(2), "the disc, not the line under it");
        assert_eq!(hit(&marks, (20.0, 70.0)), Some(3));
        assert_eq!(hit(&marks, (200.0, 0.0)), None, "nothing of its own");
        assert_eq!(hit(&marks, (40.0, 30.0)), None);
    }

    #[test]
    fn words_on_a_colour_are_black_or_white_by_which_reads_better() {
        assert_eq!(on((1.0, 1.0, 0.6)), (0.0, 0.0, 0.0));
        assert_eq!(on((0.1, 0.1, 0.5)), (1.0, 1.0, 1.0));
        // and every theme's colour shows on the page, by day and by night
        let _l = crate::colours::lock();
        for classic in [true, false] {
            crate::colours::set_classic(classic);
            for page in [(0.98, 0.98, 0.98), (0.14, 0.14, 0.14)] {
                let p = Page { text: on(page), page };
                assert!((0..6).all(|i| contrast(p.rgb(Ink::Theme(i)), page) >= 3.0 && contrast(p.rgb(Ink::On(i)), p.rgb(Ink::Theme(i))) >= 4.5), "{classic} {page:?}");
            }
        }
    }

    #[test]
    fn a_long_verse_ends_where_the_room_does() {
        let r = Room { w: 300.0, h: 100.0, wide: &letters };
        let m = r.verse((0.0, 0.0), "In the beginning God created the heaven and the earth.", 10.0, 150.0, Ink::Text);
        let Shape::Words { text, wide, .. } = &m.shape else { panic!() };
        assert!(text.ends_with('…') && *wide <= 150.0 && text.starts_with("In the beginning"), "{text}");
        let whole = r.verse((0.0, 0.0), "Jesus wept.", 10.0, 150.0, Ink::Text);
        assert!(matches!(&whole.shape, Shape::Words { text, .. } if text == "Jesus wept."));
    }
}
