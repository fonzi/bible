//! The small picture of each drawing on the Connections page: what its shape
//! is, drawn by hand and not from data.

use gtk::cairo::Context;
use gtk::prelude::*;
use std::f64::consts::PI;

const W: f64 = 120.0;
const H: f64 = 76.0;

type Rgb = (f64, f64, f64);

/// The app's own colours for passages, people and words, so that they follow
/// the set picked in Preferences.
fn theme(i: usize) -> Rgb {
    let all = crate::colours::themes();
    all[i % all.len()]
}

pub fn picture(id: &'static str) -> gtk::DrawingArea {
    let a = gtk::DrawingArea::builder().content_width(108).content_height(66).halign(gtk::Align::Start).build();
    a.set_draw_func(move |_, cr, w, h| {
        let k = (w as f64 / W).min(h as f64 / H);
        cr.scale(k, k);
        draw(id, cr);
    });
    a
}

fn set(cr: &Context, c: Rgb, a: f64) {
    cr.set_source_rgba(c.0, c.1, c.2, a);
}

fn line(cr: &Context, c: Rgb, a: f64, w: f64) {
    set(cr, c, a);
    cr.set_line_width(w);
    let _ = cr.stroke();
}

fn dot(cr: &Context, x: f64, y: f64, r: f64, c: Rgb) {
    cr.new_path();
    cr.arc(x, y, r, 0.0, 2.0 * PI);
    set(cr, c, 1.0);
    let _ = cr.fill();
}

fn curve(cr: &Context, a: (f64, f64), z: (f64, f64)) {
    let m = (a.0 + z.0) / 2.0;
    cr.move_to(a.0, a.1);
    cr.curve_to(m, a.1, m, z.1, z.0, z.1);
}

/// Half a circle over a line, from x to x.
fn arch(cr: &Context, a: f64, z: f64, y: f64) {
    cr.new_sub_path();
    cr.arc((a + z) / 2.0, y, (z - a).abs() / 2.0, PI, 2.0 * PI);
}

fn draw(id: &str, cr: &Context) {
    let far = |t: f64| crate::colours::distance(t);
    let (one, two) = (theme(0), theme(3));
    match id {
        "versemap" => {
            for (row, name) in ["Law", "Poetry", "Gospels", "Letters"].iter().enumerate() {
                for i in 0..6 {
                    cr.rectangle(6.0 + i as f64 * 18.0, 7.0 + row as f64 * 16.0, 16.0, 13.0);
                }
                set(cr, crate::colours::group(name), 0.8);
                let _ = cr.fill();
            }
        }
        "rainbow" => {
            for i in 0..8 {
                let r = 8.0 + i as f64 * 6.2;
                arch(cr, 60.0 - r, 60.0 + r, 66.0);
                line(cr, far(i as f64 / 7.0), 1.0, 5.0);
            }
        }
        "circle" => {
            for (i, (a, z)) in [(0.3, 2.4), (1.0, 4.4), (2.0, 5.6), (3.4, 6.0), (0.0, 3.1), (4.0, 1.5)].iter().enumerate() {
                let p = |t: f64| (60.0 + 32.0 * t.cos(), 38.0 + 32.0 * t.sin());
                let (a, z) = (p(*a), p(*z));
                cr.move_to(a.0, a.1);
                cr.curve_to(60.0, 38.0, 60.0, 38.0, z.0, z.1);
                line(cr, far(i as f64 / 5.0), 0.9, 2.2);
            }
            cr.arc(60.0, 38.0, 33.0, 0.0, 2.0 * PI);
            line(cr, (0.5, 0.5, 0.5), 1.0, 2.0);
        }
        "matrix" => {
            for i in 0..13i32 {
                for j in 0..13i32 {
                    let near = (i - j).abs();
                    if near == 0 || (i * 7 + j * 11) % 13 < 3 {
                        cr.rectangle(27.0 + i as f64 * 5.2, 4.0 + j as f64 * 5.2, 4.2, 4.2);
                        set(cr, far(near as f64 / 12.0), 1.0);
                        let _ = cr.fill();
                    }
                }
            }
        }
        "ripples" => {
            for (i, r) in [13.0, 24.0, 34.0].iter().enumerate() {
                cr.new_sub_path();
                cr.arc(60.0, 38.0, *r, 0.0, 2.0 * PI);
                line(cr, theme(i), 0.9, 2.2);
            }
            dot(cr, 60.0, 38.0, 5.0, one);
        }
        "rivers" => {
            for (i, (a, z)) in [(14.0, 30.0), (30.0, 12.0), (46.0, 62.0), (62.0, 46.0)].iter().enumerate() {
                curve(cr, (12.0, *a), (108.0, *z));
                line(cr, theme(i), 0.7, 9.0);
            }
        }
        "hive" => {
            for (i, a) in [-PI / 2.0, 0.0, PI / 2.0, PI].iter().enumerate() {
                let b = a + PI / 2.0;
                for r in [14.0, 23.0, 32.0] {
                    cr.move_to(60.0 + r * a.cos(), 38.0 + r * a.sin());
                    let m = (a + b) / 2.0;
                    cr.curve_to(60.0 + r * m.cos(), 38.0 + r * m.sin(), 60.0 + r * m.cos(), 38.0 + r * m.sin(), 60.0 + (40.0 - r) * b.cos(), 38.0 + (40.0 - r) * b.sin());
                    line(cr, theme(i), 0.7, 1.6);
                }
                cr.move_to(60.0, 38.0);
                cr.line_to(60.0 + 35.0 * a.cos(), 38.0 + 35.0 * a.sin());
                line(cr, (0.5, 0.5, 0.5), 1.0, 2.2);
            }
        }
        "between" => {
            cr.move_to(14.0, 38.0);
            cr.line_to(106.0, 38.0);
            line(cr, one, 1.0, 2.5);
            for (x, r) in [(14.0, 9.0), (45.0, 7.0), (76.0, 7.0), (106.0, 9.0)] {
                dot(cr, x, 38.0, r, one);
            }
        }
        "back" => {
            for (i, (a, z)) in [(26.0, 10.0), (26.0, 24.0), (26.0, 38.0), (54.0, 52.0), (54.0, 66.0)].iter().enumerate() {
                curve(cr, (22.0, *a), (98.0, *z));
                line(cr, far(i as f64 / 4.0), 0.9, 2.5);
                dot(cr, 98.0, *z, 4.0, far(i as f64 / 4.0));
            }
            dot(cr, 22.0, 26.0, 5.0, one);
            dot(cr, 22.0, 54.0, 5.0, one);
        }
        "people" => {
            for k in 0..7 {
                let a = k as f64 * PI / 3.5;
                let (x, y) = (60.0 + 44.0 * a.cos(), 38.0 + 30.0 * a.sin());
                cr.move_to(60.0, 38.0);
                cr.line_to(x, y);
                line(cr, two, 0.8, 1.5 + (k % 3) as f64 * 1.6);
                dot(cr, x, y, 5.5, two);
            }
            dot(cr, 60.0, 38.0, 11.0, two);
        }
        "places" => {
            cr.move_to(0.0, 12.0);
            cr.curve_to(20.0, 18.0, 32.0, 30.0, 34.0, 42.0);
            cr.curve_to(38.0, 56.0, 50.0, 66.0, 62.0, 76.0);
            cr.line_to(0.0, 76.0);
            set(cr, (0.55, 0.74, 0.90), 0.55);
            let _ = cr.fill();
            for (x, y, w) in [(52.0, 50.0, 4.0), (44.0, 24.0, 2.0), (66.0, 14.0, 2.0)] {
                cr.move_to(x, y);
                let (mx, my) = ((x + 94.0) / 2.0, f64::min(y, 30.0) - 14.0);
                cr.curve_to(mx, my, mx, my, 94.0, 34.0);
                line(cr, one, 0.85, w);
                dot(cr, x, y, 4.5, two);
            }
            dot(cr, 94.0, 34.0, 6.0, one);
        }
        "time" => {
            for (i, (a, z)) in [(14.0, 70.0), (34.0, 70.0), (54.0, 70.0), (70.0, 108.0), (70.0, 92.0)].iter().enumerate() {
                arch(cr, *a, *z, 58.0);
                line(cr, far(i as f64 / 4.0), 0.9, 2.2);
            }
            for (i, x) in [8.0, 34.0, 60.0, 86.0].iter().enumerate() {
                cr.rectangle(*x, 61.0, 26.0, 8.0);
                set(cr, theme(i), 0.55);
                let _ = cr.fill();
            }
        }
        "quoted" => {
            for r in 0..3 {
                for k in 0..20 {
                    cr.rectangle(8.0 + k as f64 * 5.3, 8.0 + r as f64 * 22.0, 4.8, 17.0);
                    set(cr, one, 0.12 + ((k * 7 + r * 5) % 11) as f64 / 13.0);
                    let _ = cr.fill();
                }
            }
        }
        "river" => {
            for (c, top, bottom) in [(theme(1), [34.0, 12.0, 26.0], [38.0, 34.0, 38.0]), (theme(4), [39.0, 36.0, 40.0], [43.0, 56.0, 64.0])] {
                cr.move_to(4.0, top[0]);
                cr.curve_to(28.0, top[0], 34.0, top[1], 56.0, top[1]);
                cr.curve_to(80.0, top[1], 92.0, top[2], 116.0, top[2]);
                cr.line_to(116.0, bottom[2]);
                cr.curve_to(92.0, bottom[2], 80.0, bottom[1], 56.0, bottom[1]);
                cr.curve_to(34.0, bottom[1], 28.0, bottom[0], 4.0, bottom[0]);
                cr.close_path();
                set(cr, c, 0.9);
                let _ = cr.fill();
            }
        }
        "near" => {
            for (x, y, w) in [(22.0, 14.0, 3.0), (98.0, 12.0, 2.0), (20.0, 62.0, 2.0), (100.0, 60.0, 4.0)] {
                cr.move_to(60.0, 38.0);
                cr.line_to(x, y);
                line(cr, theme(2), 0.8, w);
                cr.new_path();
                cr.arc(x - 10.0, y, 7.0, PI / 2.0, 1.5 * PI);
                cr.arc(x + 10.0, y, 7.0, 1.5 * PI, 2.5 * PI);
                cr.close_path();
                set(cr, theme(2), 1.0);
                let _ = cr.fill();
            }
            dot(cr, 60.0, 38.0, 13.0, theme(2));
        }
        _ => {}
    }
}

/// What `sign` draws.
pub const SIGNS: &[&str] = &["arc", "bars", "chord", "edge", "dot", "diagonal", "cluster", "ring", "rings", "band", "tall", "arms", "row", "curve", "page", "marked", "thread", "spoke", "number", "faint", "step", "split", "widths", "tie", "sizes", "span", "years", "bow", "block", "shades"];

/// A line of a drawing's key: the mark itself, small, before its meaning.
pub fn sign(id: &'static str) -> gtk::DrawingArea {
    let a = gtk::DrawingArea::builder().content_width(44).content_height(24).valign(gtk::Align::Center).build();
    a.set_draw_func(move |_, cr, _, _| mark(id, cr));
    a
}

/// A theme's colour as the newer drawings have it on the page.
fn own(i: usize) -> Rgb {
    let page = if gtk::is_initialized_main_thread() && adw::StyleManager::default().is_dark() { 0.14 } else { 0.98 };
    crate::colours::seen(theme(i), (page, page, page))
}

/// A small square of one of the themes' colours, before its name.
pub fn swatch(i: usize) -> gtk::DrawingArea {
    let a = gtk::DrawingArea::builder().content_width(14).content_height(14).valign(gtk::Align::Center).build();
    a.set_draw_func(move |_, cr, w, h| {
        cr.rectangle(0.0, 0.0, w as f64, h as f64);
        set(cr, own(i), 1.0);
        let _ = cr.fill();
    });
    a
}

/// The colours from near to far, in a bar.
pub fn ramp() -> gtk::DrawingArea {
    let a = gtk::DrawingArea::builder().content_height(10).hexpand(true).build();
    a.set_draw_func(|_, cr, w, h| {
        for x in 0..w {
            cr.rectangle(x as f64, 0.0, 1.0, h as f64);
            set(cr, crate::colours::distance(x as f64 / w.max(1) as f64), 1.0);
            let _ = cr.fill();
        }
    });
    a
}

fn mark(id: &str, cr: &Context) {
    let far = crate::colours::distance;
    let part = crate::colours::group;
    const GREY: Rgb = (0.55, 0.55, 0.55);
    let ring = |r: f64, w: f64, c: Rgb| {
        cr.new_sub_path();
        cr.arc(22.0, 12.0, r, 0.0, 2.0 * PI);
        line(cr, c, 1.0, w);
    };
    match id {
        "arc" => {
            arch(cr, 5.0, 39.0, 21.0);
            line(cr, far(0.95), 1.0, 3.0);
        }
        "bars" => {
            for (i, h) in [9.0, 16.0, 6.0, 12.0, 19.0, 8.0].iter().enumerate() {
                cr.rectangle(5.0 + i as f64 * 6.0, 3.0, 4.0, *h);
                set(cr, GREY, 1.0);
                let _ = cr.fill();
            }
        }
        "chord" => {
            ring(10.5, 2.0, GREY);
            cr.move_to(14.0, 5.0);
            cr.line_to(30.0, 18.0);
            line(cr, far(0.5), 1.0, 2.6);
        }
        "edge" => {
            for (x, a) in [(4.0, 1.0), (22.0, 0.45)] {
                cr.rectangle(x, 9.0, 17.0, 6.0);
                set(cr, GREY, a);
                let _ = cr.fill();
            }
        }
        "dot" => {
            cr.rectangle(18.0, 8.0, 8.0, 8.0);
            set(cr, far(0.7), 1.0);
            let _ = cr.fill();
        }
        "diagonal" => {
            cr.move_to(8.0, 2.0);
            cr.line_to(36.0, 22.0);
            line(cr, far(0.0), 1.0, 4.0);
        }
        "cluster" => {
            for (x, y) in [(12.0, 3.0), (19.0, 3.0), (26.0, 3.0), (12.0, 10.0), (26.0, 10.0), (19.0, 17.0)] {
                cr.rectangle(x, y, 5.0, 5.0);
            }
            set(cr, far(0.4), 1.0);
            let _ = cr.fill();
        }
        "ring" => {
            ring(10.5, 2.0, GREY);
            dot(cr, 22.0, 12.0, 4.0, part("Gospels"));
        }
        "rings" => {
            ring(6.0, 1.0, GREY);
            ring(10.5, 2.0, GREY);
            dot(cr, 22.0, 12.0, 2.5, part("Gospels"));
        }
        "band" => {
            cr.move_to(2.0, 3.0);
            cr.curve_to(20.0, 3.0, 22.0, 9.0, 42.0, 9.0);
            cr.line_to(42.0, 21.0);
            cr.curve_to(22.0, 21.0, 20.0, 15.0, 2.0, 15.0);
            cr.close_path();
            set(cr, part("Poetry"), 0.75);
            let _ = cr.fill();
        }
        "tall" => {
            for (x, y) in [(13.0, 13.0), (24.0, 1.0)] {
                cr.rectangle(x, y, 7.0, 23.0 - y);
            }
            set(cr, part("Law"), 1.0);
            let _ = cr.fill();
        }
        "arms" => {
            cr.move_to(22.0, 1.0);
            cr.line_to(22.0, 23.0);
            cr.move_to(10.0, 12.0);
            cr.line_to(34.0, 12.0);
            line(cr, GREY, 1.0, 2.0);
        }
        "row" => {
            cr.move_to(4.0, 12.0);
            cr.line_to(40.0, 12.0);
            line(cr, GREY, 1.0, 2.0);
            for x in [10.0, 22.0, 34.0] {
                dot(cr, x, 12.0, 3.6, part("Prophets"));
            }
        }
        "curve" => {
            cr.move_to(4.0, 20.0);
            cr.curve_to(10.0, 2.0, 30.0, 2.0, 40.0, 14.0);
            line(cr, part("History"), 1.0, 3.0);
        }
        "page" | "marked" => {
            for i in 0..4 {
                let y = 4.0 + i as f64 * 5.0;
                cr.rectangle(11.0, y, 22.0, 2.0);
                set(cr, GREY, 0.7);
                let _ = cr.fill();
            }
            if id == "marked" {
                cr.rectangle(11.0, 7.5, 22.0, 5.0);
                set(cr, theme(0), 0.9);
            } else {
                cr.rectangle(8.0, 1.0, 28.0, 21.0);
                set(cr, part("Law"), 0.3);
            }
            let _ = cr.fill();
        }
        "block" | "shades" => {
            let shades = if id == "block" { [0.4, 1.0, 0.2, 0.7, 0.4] } else { [0.15, 0.3, 0.5, 0.75, 1.0] };
            for (i, a) in shades.iter().enumerate() {
                cr.rectangle(2.0 + i as f64 * 8.0, 5.0, if id == "block" { 7.0 } else { 8.0 }, 14.0);
                set(cr, own(0), *a);
                let _ = cr.fill();
            }
        }
        "bow" => {
            cr.move_to(6.0, 18.0);
            cr.curve_to(14.0, 4.0, 28.0, 4.0, 38.0, 14.0);
            line(cr, own(0), 0.8, 3.5);
            dot(cr, 6.0, 18.0, 4.0, own(0));
            dot(cr, 38.0, 14.0, 4.0, GREY);
        }
        "span" => {
            arch(cr, 6.0, 38.0, 20.0);
            line(cr, own(0), 0.8, 3.0);
            dot(cr, 6.0, 20.0, 4.0, own(0));
            dot(cr, 38.0, 20.0, 3.0, own(0));
        }
        "years" => {
            for (i, x) in [2.0, 16.0, 30.0].iter().enumerate() {
                cr.rectangle(*x, 7.0, 14.0, 10.0);
                set(cr, crate::colours::eras()[i], 1.0);
                let _ = cr.fill();
            }
        }
        "step" => {
            for x in [4.0, 30.0] {
                cr.rectangle(x, 5.0, 10.0, 14.0);
            }
            line(cr, GREY, 1.0, 2.0);
            cr.move_to(17.0, 12.0);
            cr.line_to(26.0, 12.0);
            cr.move_to(22.5, 8.5);
            cr.line_to(26.0, 12.0);
            cr.line_to(22.5, 15.5);
            line(cr, GREY, 1.0, 2.0);
        }
        "split" => {
            for z in [4.0, 12.0, 20.0] {
                curve(cr, (8.0, 12.0), (38.0, z));
                line(cr, own(0), 0.8, 2.0);
            }
            dot(cr, 7.0, 12.0, 4.0, own(0));
        }
        "widths" => {
            for (y, w) in [(7.0, 1.5), (16.0, 5.0)] {
                cr.move_to(4.0, y);
                cr.line_to(40.0, y);
                line(cr, own(0), 0.8, w);
            }
        }
        "tie" | "sizes" => {
            let far = if id == "tie" { [(22.0, 3.5, 1.8), (41.0, 3.5, 1.8)] } else { [(24.0, 5.5, 4.0), (39.0, 2.5, 1.2)] };
            cr.move_to(8.0, 12.0);
            cr.line_to(far[1].0, 12.0);
            line(cr, own(2), 0.7, far[1].2);
            cr.move_to(8.0, 12.0);
            cr.line_to(far[0].0, 12.0);
            line(cr, own(2), 0.7, far[0].2);
            dot(cr, 7.0, 12.0, 6.5, own(2));
            for (x, r, _) in far {
                dot(cr, x, 12.0, r, own(2));
            }
        }
        "spoke" => {
            cr.move_to(10.0, 12.0);
            cr.line_to(36.0, 12.0);
            line(cr, own(3), 0.8, 4.0);
            dot(cr, 10.0, 12.0, 7.5, own(3));
            dot(cr, 37.0, 12.0, 4.0, own(3));
        }
        "number" => {
            ring(9.5, 2.5, own(3));
            for y in [9.0, 15.0] {
                cr.move_to(18.5, y);
                cr.line_to(25.5, y);
            }
            line(cr, GREY, 1.0, 2.0);
        }
        "faint" => {
            for (z, w) in [(6.0, 1.2), (18.0, 3.0)] {
                curve(cr, (4.0, 12.0), (40.0, z));
                line(cr, GREY, 0.7, w);
            }
        }
        "thread" => {
            curve(cr, (8.0, 5.0), (36.0, 19.0));
            line(cr, theme(0), 1.0, 1.6);
            for (x, y) in [(8.0, 5.0), (36.0, 19.0)] {
                dot(cr, x, y, 3.2, theme(0));
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A card with nothing on it would be worse than a list.
    #[test]
    fn every_drawing_has_a_picture() {
        for d in crate::connections::ALL {
            let mut s = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, 120, 76).unwrap();
            let cr = Context::new(&s).unwrap();
            draw(d.id, &cr);
            drop(cr);
            let inked = s.data().unwrap().chunks(4).filter(|p| p[3] > 0).count();
            assert!(inked > 300, "{}: {inked} dots", d.id);
        }
        for id in SIGNS {
            let mut s = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, 44, 24).unwrap();
            let cr = Context::new(&s).unwrap();
            mark(id, &cr);
            drop(cr);
            assert!(s.data().unwrap().chunks(4).filter(|p| p[3] > 0).count() > 30, "{id}");
        }
    }
}
