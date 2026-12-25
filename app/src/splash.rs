//! An optional splash screen while the library loads: a borderless,
//! transparent window in one of four styles. Off unless chosen in Preferences.

use gtk::prelude::*;
use gtk::{cairo, glib, pango};
use std::f64::consts::{PI, TAU};

pub const STYLES: [(&str, &str); 6] = [
    ("minimal", "Minimal GNOME"),
    ("illuminated", "Illuminated page"),
    ("rose", "Rose window"),
    ("verse", "Verse reveal"),
    ("omega", "Alpha and Omega"),
    ("heavens", "Heavens"),
];

/// A steady pseudo-random number in 0..1 for a tile or star, so the picture
/// is the same every time.
fn jitter(i: u32) -> f64 {
    let mut x = i.wrapping_mul(2_654_435_761) ^ 0x9e37_79b9;
    x ^= x >> 15;
    x = x.wrapping_mul(2_246_822_519);
    x ^= x >> 13;
    (x % 10_000) as f64 / 10_000.0
}

fn rgb(hex: u32) -> (f64, f64, f64) {
    (((hex >> 16) & 0xff) as f64 / 255.0, ((hex >> 8) & 0xff) as f64 / 255.0, (hex & 0xff) as f64 / 255.0)
}

fn rounded(cr: &cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -PI / 2.0, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, PI / 2.0);
    cr.arc(x + r, y + h - r, r, PI / 2.0, PI);
    cr.arc(x + r, y + r, r, PI, 1.5 * PI);
    cr.close_path();
}

fn text(cr: &cairo::Context, pl: &pango::Layout, s: &str, font: &str, cx: f64, y: f64, col: (f64, f64, f64, f64)) {
    pl.set_font_description(Some(&pango::FontDescription::from_string(font)));
    pl.set_text(s);
    let (w, _) = pl.pixel_size();
    cr.set_source_rgba(col.0, col.1, col.2, col.3);
    cr.move_to(cx - w as f64 / 2.0, y);
    pangocairo::functions::show_layout(cr, pl);
}

/// t runs 0..1 through the animation.
fn draw(style: &str, cr: &cairo::Context, w: f64, h: f64, t: f64, verse: &(String, String), pl: &pango::Layout) {
    cr.set_operator(cairo::Operator::Source);
    cr.set_source_rgba(0.0, 0.0, 0.0, 0.0);
    let _ = cr.paint();
    cr.set_operator(cairo::Operator::Over);
    let (cx, cy) = (w / 2.0, h / 2.0);
    match style {
        "illuminated" => {
            let (pw, ph) = (300.0, 210.0);
            let (x, y) = (cx - pw / 2.0, cy - ph / 2.0);
            let paper = rgb(0xf3ead3);
            let ink = rgb(0x2c2116);
            cr.set_source_rgba(paper.0, paper.1, paper.2, 0.97);
            rounded(cr, x, y, pw, ph, 8.0);
            let _ = cr.fill_preserve();
            cr.set_source_rgba(0.55, 0.42, 0.25, 0.7);
            cr.set_line_width(1.2);
            let _ = cr.stroke();
            // running head between rules
            cr.set_source_rgba(ink.0, ink.1, ink.2, 0.6);
            cr.rectangle(x + 24.0, y + 22.0, pw - 48.0, 0.8);
            cr.rectangle(x + 24.0, y + 46.0, pw - 48.0, 0.8);
            let _ = cr.fill();
            text(cr, pl, "The Holy Bible", "EB Garamond, Cardo, serif Italic 13", cx, y + 25.0, (ink.0, ink.1, ink.2, 1.0));
            // the initial, its scrollwork growing in
            cr.save().ok();
            cr.translate(x + 30.0, y + 66.0);
            let s = 86.0;
            cr.set_source_rgb(ink.0, ink.1, ink.2);
            cr.rectangle(0.0, 0.0, s, s);
            let _ = cr.fill();
            cr.set_source_rgb(paper.0, paper.1, paper.2);
            cr.set_line_width(1.2);
            cr.rectangle(4.0, 4.0, s - 8.0, s - 8.0);
            let _ = cr.stroke();
            cr.set_line_width(2.0);
            for k in 0..6 {
                let a = k as f64 / 6.0 * TAU;
                let (px, py) = (s / 2.0 + 24.0 * a.cos(), s / 2.0 + 24.0 * a.sin());
                cr.new_path();
                let turns = t.min(1.0) * 1.5;
                for i in 0..=30 {
                    let u = i as f64 / 30.0;
                    let ang = a + PI + u * turns * TAU;
                    let r = 13.0 * (1.0 - u * 0.8);
                    let (qx, qy) = (px + r * ang.cos(), py + r * ang.sin());
                    if i == 0 {
                        cr.move_to(qx, qy)
                    } else {
                        cr.line_to(qx, qy)
                    }
                }
                let _ = cr.stroke();
            }
            pl.set_font_description(Some(&pango::FontDescription::from_string("EB Garamond, Cardo, serif Bold 54")));
            pl.set_text("B");
            let (lw, lh) = pl.pixel_size();
            cr.move_to((s - lw as f64) / 2.0, (s - lh as f64) / 2.0);
            pangocairo::functions::layout_path(cr, pl);
            cr.set_source_rgb(ink.0, ink.1, ink.2);
            cr.set_line_width(3.0);
            let _ = cr.stroke_preserve();
            cr.set_source_rgb(paper.0, paper.1, paper.2);
            let _ = cr.fill();
            cr.restore().ok();
            pl.set_font_description(Some(&pango::FontDescription::from_string("EB Garamond, Cardo, serif 15")));
            pl.set_width(150 * pango::SCALE);
            pl.set_wrap(pango::WrapMode::Word);
            pl.set_text("ible — offline study, notes and history");
            cr.set_source_rgb(ink.0, ink.1, ink.2);
            cr.move_to(x + 130.0, y + 72.0);
            pangocairo::functions::show_layout(cr, pl);
            pl.set_width(-1);
            text(cr, pl, "❦", "EB Garamond, serif 18", cx, y + ph - 40.0, (ink.0, ink.1, ink.2, 0.7));
        }
        "omega" => {
            // Revelation 22:13: gold mosaic tiles settle into Α and Ω
            let (pw, ph) = (360.0, 250.0);
            let (x, y) = (cx - pw / 2.0, cy - ph / 2.0 - 10.0);
            cr.set_source_rgb(0.06, 0.16, 0.16);
            rounded(cr, x, y, pw, ph, 14.0);
            let _ = cr.fill();
            cr.save().ok();
            pl.set_font_description(Some(&pango::FontDescription::from_string("EB Garamond, Cardo, serif Bold 120")));
            pl.set_text("Α Ω");
            let (lw, lh) = pl.pixel_size();
            cr.move_to(cx - lw as f64 / 2.0, y + 26.0);
            pangocairo::functions::layout_path(cr, pl);
            cr.clip();
            let tile = 7.0;
            let (x0, y0) = (cx - lw as f64 / 2.0, y + 26.0);
            let (nx, ny) = ((lw as f64 / tile) as u32 + 1, (lh as f64 / tile) as u32 + 1);
            for j in 0..ny {
                for i in 0..nx {
                    let k = j * 1000 + i;
                    let lit = ((t * 1.6 - jitter(k) * 0.9) * 5.0).clamp(0.0, 1.0);
                    if lit <= 0.0 {
                        continue;
                    }
                    let g = 0.08 * (jitter(k + 7) - 0.5);
                    cr.set_source_rgba(0.91 + g, 0.77 + g, 0.42 + g, lit);
                    cr.rectangle(x0 + i as f64 * tile + 0.5, y0 + j as f64 * tile + 0.5, tile - 1.0, tile - 1.0);
                    let _ = cr.fill();
                }
            }
            cr.restore().ok();
            let a = ((t - 0.6) * 3.0).clamp(0.0, 1.0);
            text(cr, pl, "the beginning and the end", "EB Garamond, Cardo, serif Italic 15", cx, y + ph - 40.0, (0.74, 0.83, 0.79, a));
        }
        "heavens" => {
            // Psalm 19:1: stars come out and join with faint threads, like the
            // verse map's; no box, only a soft dark glow behind, as the rose window
            cr.save().ok();
            // dark enough, and wide enough to reach under the words, that it
            // reads on a light desktop too
            let (gx, gy, gr) = (cx, cy + 10.0, 205.0);
            let glow = gtk::cairo::RadialGradient::new(gx, gy, 10.0, gx, gy, gr);
            glow.add_color_stop_rgba(0.0, 0.05, 0.06, 0.13, 0.92);
            glow.add_color_stop_rgba(0.62, 0.05, 0.06, 0.13, 0.82);
            glow.add_color_stop_rgba(1.0, 0.05, 0.06, 0.13, 0.0);
            let _ = cr.set_source(&glow);
            cr.arc(gx, gy, gr, 0.0, TAU);
            let _ = cr.fill();
            cr.restore().ok();
            // a constellation, then scattered stars
            let shape = [(-110.0, 5.0), (-70.0, -45.0), (-20.0, -20.0), (30.0, -60.0), (85.0, -15.0), (35.0, 25.0), (-45.0, 15.0)];
            let n = shape.len();
            cr.set_source_rgba(0.54, 0.64, 1.0, 0.6);
            cr.set_line_width(1.2);
            let drawn = (t * 1.3 * n as f64).min(n as f64);
            for i in 0..n {
                let part = (drawn - i as f64).clamp(0.0, 1.0);
                if part <= 0.0 {
                    break;
                }
                let (a, b) = (shape[i], shape[(i + 1) % n]);
                cr.move_to(cx + a.0, cy - 10.0 + a.1);
                cr.line_to(cx + a.0 + (b.0 - a.0) * part, cy - 10.0 + a.1 + (b.1 - a.1) * part);
                let _ = cr.stroke();
            }
            for (i, (px, py)) in shape.iter().enumerate() {
                let a = ((t * 2.0 - i as f64 * 0.08) * 3.0).clamp(0.0, 1.0);
                cr.set_source_rgba(0.91, 0.93, 1.0, a);
                cr.arc(cx + px, cy - 10.0 + py, 2.2 + jitter(i as u32) * 1.6, 0.0, TAU);
                let _ = cr.fill();
            }
            for i in 0..40u32 {
                let (sx, sy) = (cx + (jitter(i * 3) - 0.5) * 300.0, cy - 25.0 + (jitter(i * 3 + 1) - 0.5) * 170.0);
                let a = ((t * 2.0 - jitter(i * 3 + 2)) * 2.0).clamp(0.0, 0.8);
                cr.set_source_rgba(0.91, 0.93, 1.0, a);
                cr.arc(sx, sy, 0.6 + jitter(i * 5) * 0.8, 0.0, TAU);
                let _ = cr.fill();
            }
            let a = ((t - 0.55) * 3.0).clamp(0.0, 1.0);
            text(cr, pl, "the heavens declare the glory of God", "EB Garamond, Cardo, serif Italic 16", cx, cy + 70.0, (0.88, 0.9, 1.0, a));
            text(cr, pl, "PSALM 19:1", "Cantarell, sans 10", cx, cy + 92.0, (0.8, 0.83, 0.98, a * 0.85));
        }
        "nativity" => {
            // Christmas: the star over Bethlehem, and Luke 2:11
            cr.save().ok();
            let (gx, gy, gr) = (cx, cy + 5.0, 215.0);
            let glow = gtk::cairo::RadialGradient::new(gx, gy, 10.0, gx, gy, gr);
            glow.add_color_stop_rgba(0.0, 0.04, 0.06, 0.16, 0.94);
            glow.add_color_stop_rgba(0.65, 0.04, 0.06, 0.16, 0.84);
            glow.add_color_stop_rgba(1.0, 0.04, 0.06, 0.16, 0.0);
            let _ = cr.set_source(&glow);
            cr.arc(gx, gy, gr, 0.0, TAU);
            let _ = cr.fill();
            cr.restore().ok();
            // the sky's small stars come out
            for i in 0..46u32 {
                let (sx, sy) = (cx + (jitter(i * 7) - 0.5) * 320.0, cy - 40.0 + (jitter(i * 7 + 1) - 0.5) * 150.0);
                let a = ((t * 2.2 - jitter(i * 7 + 2)) * 2.0).clamp(0.0, 0.75);
                cr.set_source_rgba(0.9, 0.92, 1.0, a);
                cr.arc(sx, sy, 0.5 + jitter(i * 11) * 0.8, 0.0, TAU);
                let _ = cr.fill();
            }
            // hills, and the little town
            let gold = (0.98, 0.84, 0.47);
            cr.set_source_rgba(0.02, 0.03, 0.09, 0.95);
            cr.move_to(cx - 190.0, cy + 30.0);
            cr.curve_to(cx - 120.0, cy + 2.0, cx - 60.0, cy + 18.0, cx, cy + 12.0);
            cr.curve_to(cx + 60.0, cy + 6.0, cx + 120.0, cy + 22.0, cx + 190.0, cy + 30.0);
            cr.line_to(cx + 190.0, cy + 40.0);
            cr.line_to(cx - 190.0, cy + 40.0);
            cr.close_path();
            let _ = cr.fill();
            for (i, (hx, hw, hh)) in [(-38.0, 14.0, 12.0), (-20.0, 12.0, 16.0), (-4.0, 16.0, 11.0), (16.0, 12.0, 14.0)].iter().enumerate() {
                let (x, y) = (cx + hx, cy + 12.0 - hh);
                cr.set_source_rgba(0.02, 0.03, 0.09, 1.0);
                cr.rectangle(x, y, *hw, *hh);
                let _ = cr.fill();
                // a lamp in each window, one by one
                let lit = ((t * 2.0 - 0.3 - i as f64 * 0.1) * 3.0).clamp(0.0, 1.0);
                cr.set_source_rgba(gold.0, gold.1, gold.2, 0.85 * lit);
                cr.rectangle(x + hw / 2.0 - 1.5, y + hh / 2.0 - 2.0, 3.0, 3.5);
                let _ = cr.fill();
            }
            // the star, its rays growing, over the town
            let (sx, sy) = (cx - 6.0, cy - 78.0);
            let grow = (t * 1.6).clamp(0.0, 1.0);
            let halo = gtk::cairo::RadialGradient::new(sx, sy, 1.0, sx, sy, 34.0);
            halo.add_color_stop_rgba(0.0, 1.0, 0.95, 0.8, 0.9 * grow);
            halo.add_color_stop_rgba(1.0, 1.0, 0.95, 0.8, 0.0);
            let _ = cr.set_source(&halo);
            cr.arc(sx, sy, 34.0, 0.0, TAU);
            let _ = cr.fill();
            // four rays, the one pointing down to the town the longest
            // eight points, so it reads as a star: four short ones between
            for (k, len) in [(0.0, 24.0), (0.5, 62.0), (1.0, 24.0), (1.5, 20.0), (0.25, 9.0), (0.75, 9.0), (1.25, 9.0), (1.75, 9.0)] {
                let ang: f64 = k * PI;
                let l = len * grow;
                let (dx, dy) = (ang.cos(), ang.sin());
                let (px, py) = (-dy * 2.6, dx * 2.6);
                cr.set_source_rgba(1.0, 0.95, 0.82, 0.95);
                cr.move_to(sx + px, sy + py);
                cr.line_to(sx + dx * l, sy + dy * l);
                cr.line_to(sx - px, sy - py);
                cr.close_path();
                let _ = cr.fill();
            }
            let a = ((t - 0.45) * 3.0).clamp(0.0, 1.0);
            text(cr, pl, &verse.0, "Cantarell, sans Bold 12", cx, cy + 50.0, (gold.0, gold.1, gold.2, a));
            text(cr, pl, "For unto you is born this day", "EB Garamond, Cardo, serif Italic 16", cx, cy + 70.0, (0.9, 0.92, 1.0, a));
            text(cr, pl, "a Saviour, which is Christ the Lord", "EB Garamond, Cardo, serif Italic 16", cx, cy + 91.0, (0.9, 0.92, 1.0, a));
            text(cr, pl, "LUKE 2:11", "Cantarell, sans 9", cx, cy + 122.0, (0.8, 0.83, 0.98, a * 0.85));
        }
        "rose" => {
            let r = 120.0;
            cr.set_source_rgba(0.106, 0.141, 0.2, 0.6);
            cr.arc(cx, cy - 10.0, r + 10.0, 0.0, TAU);
            let _ = cr.fill();
            let colours = [0xc64600, 0xe5a50a, 0x26a269, 0x1c71d8, 0x9141ac, 0xa51d2d, 0xe66100, 0x2190a4];
            // panes light one after another
            for (i, c) in colours.iter().enumerate() {
                let lit = ((t * 1.4 - i as f64 / 10.0) * 4.0).clamp(0.15, 1.0);
                let (r0, g0, b0) = rgb(*c);
                cr.set_source_rgba(r0, g0, b0, lit);
                let a0 = -PI / 2.0 + i as f64 / 8.0 * TAU;
                cr.move_to(cx, cy - 10.0);
                cr.arc(cx, cy - 10.0, r, a0, a0 + TAU / 8.0);
                cr.close_path();
                let _ = cr.fill();
            }
            cr.set_source_rgb(0.106, 0.141, 0.2);
            cr.set_line_width(5.0);
            cr.arc(cx, cy - 10.0, r, 0.0, TAU);
            let _ = cr.stroke();
            cr.arc(cx, cy - 10.0, r * 0.58, 0.0, TAU);
            let _ = cr.stroke();
            for i in 0..8 {
                let a = -PI / 2.0 + i as f64 / 8.0 * TAU;
                cr.move_to(cx, cy - 10.0);
                cr.line_to(cx + r * a.cos(), cy - 10.0 + r * a.sin());
                let _ = cr.stroke();
            }
            cr.set_source_rgb(0.965, 0.96, 0.957);
            cr.arc(cx, cy - 10.0, 36.0, 0.0, TAU);
            let _ = cr.fill();
            cr.set_source_rgb(0.106, 0.141, 0.2);
            cr.rectangle(cx - 5.0, cy - 34.0, 10.0, 48.0);
            cr.rectangle(cx - 18.0, cy - 22.0, 36.0, 10.0);
            let _ = cr.fill();
            text(cr, pl, "B I B L E", "Cantarell, sans Bold 14", cx, cy + r + 14.0, (0.965, 0.96, 0.957, 0.95));
        }
        "verse" => {
            let a = (t * 2.0).min(1.0);
            // see-through, with a soft dark glow behind the words (as the
            // heavens have), so cream text reads on a light desktop too
            cr.save().ok();
            cr.translate(cx, cy + 4.0);
            cr.scale(1.0, 0.5);
            let glow = gtk::cairo::RadialGradient::new(0.0, 0.0, 10.0, 0.0, 0.0, 255.0);
            glow.add_color_stop_rgba(0.0, 0.1, 0.08, 0.13, 0.9 * a.max(0.35));
            glow.add_color_stop_rgba(0.6, 0.1, 0.08, 0.13, 0.78 * a.max(0.35));
            glow.add_color_stop_rgba(1.0, 0.1, 0.08, 0.13, 0.0);
            let _ = cr.set_source(&glow);
            cr.arc(0.0, 0.0, 255.0, 0.0, TAU);
            let _ = cr.fill();
            cr.restore().ok();
            pl.set_font_description(Some(&pango::FontDescription::from_string("EB Garamond, Cardo, serif 26")));
            pl.set_width(((w - 60.0) * pango::SCALE as f64) as i32);
            pl.set_wrap(pango::WrapMode::Word);
            pl.set_alignment(pango::Alignment::Center);
            pl.set_text(&verse.0);
            let (_, th) = pl.pixel_size();
            cr.set_source_rgba(0.98, 0.96, 0.91, a);
            cr.move_to(30.0, cy + 4.0 - th as f64);
            pangocairo::functions::show_layout(cr, pl);
            pl.set_width(-1);
            pl.set_alignment(pango::Alignment::Left);
            cr.set_source_rgba(0.98, 0.96, 0.91, a * 0.6);
            let lw = 80.0 * a;
            cr.rectangle(cx - lw / 2.0, cy + 14.0, lw, 1.2);
            let _ = cr.fill();
            text(cr, pl, &verse.1.to_uppercase(), "Cantarell, sans 12", cx, cy + 24.0, (0.98, 0.96, 0.91, a * 0.85));
        }
        _ => {
            // minimal: a frosted pill with the icon, name and three pulsing dots
            let (pw, ph) = (250.0, 92.0);
            let (x, y) = (cx - pw / 2.0, cy - ph / 2.0);
            cr.set_source_rgba(0.98, 0.98, 0.98, 0.9);
            rounded(cr, x, y, pw, ph, 26.0);
            let _ = cr.fill();
            let blue = rgb(0x3584e4);
            cr.set_source_rgb(blue.0, blue.1, blue.2);
            rounded(cr, x + 22.0, y + 20.0, 52.0, 52.0, 14.0);
            let _ = cr.fill();
            // an open book on the icon
            cr.set_source_rgb(1.0, 1.0, 1.0);
            cr.set_line_width(2.6);
            cr.move_to(x + 48.0, y + 34.0);
            cr.curve_to(x + 42.0, y + 30.0, x + 36.0, y + 30.0, x + 32.0, y + 32.0);
            cr.line_to(x + 32.0, y + 58.0);
            cr.curve_to(x + 36.0, y + 56.0, x + 42.0, y + 56.0, x + 48.0, y + 60.0);
            cr.curve_to(x + 54.0, y + 56.0, x + 60.0, y + 56.0, x + 64.0, y + 58.0);
            cr.line_to(x + 64.0, y + 32.0);
            cr.curve_to(x + 60.0, y + 30.0, x + 54.0, y + 30.0, x + 48.0, y + 34.0);
            cr.line_to(x + 48.0, y + 60.0);
            let _ = cr.stroke();
            pl.set_font_description(Some(&pango::FontDescription::from_string("Cantarell, sans Bold 19")));
            pl.set_text("Bible");
            cr.set_source_rgb(0.141, 0.122, 0.192);
            cr.move_to(x + 92.0, y + 22.0);
            pangocairo::functions::show_layout(cr, pl);
            for i in 0..3 {
                let phase = ((t * 3.0 - i as f64 * 0.2).rem_euclid(1.0) * TAU).sin() * 0.5 + 0.5;
                cr.set_source_rgba(blue.0, blue.1, blue.2, 0.3 + 0.7 * phase);
                cr.arc(x + 97.0 + i as f64 * 14.0, y + 62.0, 4.0, 0.0, TAU);
                let _ = cr.fill();
            }
        }
    }
}

/// A window with nothing of its own but what's drawn in it. It brings its
/// own style: the app's comes with the main window, built once the splash is
/// on screen, and till then the splash sat on a grey box.
fn bare_window(child: &impl IsA<gtk::Widget>) -> gtk::Window {
    let css = gtk::CssProvider::new();
    css.load_from_string("window.splash, window.splash > * { background: none; box-shadow: none; }");
    gtk::style_context_add_provider_for_display(&gtk::prelude::WidgetExt::display(child), &css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    let win = gtk::Window::builder().decorated(false).resizable(false).child(child).title("Bible").build();
    win.add_css_class("splash");
    win
}

/// Show the splash; `done` runs when it has faded, at least `ms` later.
pub fn show(app: &adw::Application, style: &str, verse: (String, String), ms: u64, done: impl FnOnce() + 'static) {
    let area = gtk::DrawingArea::new();
    area.set_content_width(520);
    area.set_content_height(360);
    let win = bare_window(&area);
    win.set_application(Some(app));
    let start = std::time::Instant::now();
    let style = style.to_string();
    let a2 = area.clone();
    area.set_draw_func(move |a, cr, w, h| {
        let t = start.elapsed().as_secs_f64() / (ms as f64 / 1000.0);
        let pl = a.create_pango_layout(None);
        draw(&style, cr, w as f64, h as f64, t, &verse, &pl);
    });
    let tick = a2.add_tick_callback(|a, _| {
        a.queue_draw();
        glib::ControlFlow::Continue
    });
    win.present();
    let w = win.clone();
    let done = std::cell::RefCell::new(Some(done));
    glib::timeout_add_local_once(std::time::Duration::from_millis(ms), move || {
        if let Some(f) = done.borrow_mut().take() {
            f();
        }
        // fade out over the main window
        let w2 = w.clone();
        let mut step = 0;
        glib::timeout_add_local(std::time::Duration::from_millis(16), move || {
            step += 1;
            w2.set_opacity(1.0 - step as f64 / 15.0);
            if step >= 15 {
                w2.close();
                return glib::ControlFlow::Break;
            }
            glib::ControlFlow::Continue
        });
        tick.remove();
    });
}

/// Christmas Eve or Day in this church calendar: the name to greet it by
/// ("Christmas Day", "Nativity of Christ", "Christmas Eve"), or None.
pub fn nativity(date: chrono::NaiveDate, trad: bible_core::churchyear::Tradition) -> Option<String> {
    let is_day = |title: &str| matches!(title, "Christmas Day" | "Nativity of Christ");
    let today = bible_core::churchyear::day_info(date, trad).title;
    if is_day(&today) {
        return Some(today);
    }
    let tomorrow = bible_core::churchyear::day_info(date.succ_opt()?, trad).title;
    match tomorrow.as_str() {
        "Christmas Day" => Some("Christmas Eve".into()),
        "Nativity of Christ" => Some("Eve of the Nativity".into()),
        _ => None,
    }
}

/// The feast greeting to show on this launch, if it's the day and it
/// hasn't shown today: (style, heading).
pub fn feast_today(cfg: &crate::config::Config, date: chrono::NaiveDate) -> Option<(&'static str, String)> {
    if !cfg.feast_greeting || cfg.feast_seen == date.format("%Y-%m-%d").to_string() {
        return None;
    }
    let trad = bible_core::churchyear::Tradition::from_name(&cfg.tradition);
    nativity(date, trad).map(|name| ("nativity", name))
}

/// A short verse for the "verse" style: today's passage if it fits, else Genesis 1:3.
pub fn verse_of_the_day() -> (String, String) {
    let fallback = ("Let there be light".to_string(), "Genesis 1:3".to_string());
    let today = chrono::Local::now().date_naive();
    let trad = bible_core::churchyear::Tradition::from_name(&crate::config::Config::load().tradition);
    let (_, osis) = bible_core::daily::passage(today, trad);
    let Some((book, ch, v, _)) = bible_core::daily::verses(osis) else { return fallback };
    let Some(m) = crate::searchprovider::bible() else { return fallback };
    let Some(t) = m.verse_plain(&book, ch, v) else { return fallback };
    let t = t.trim().trim_end_matches([',', ';', ':']).to_string();
    if t.chars().count() > 70 {
        return fallback;
    }
    let name = bible_core::Ref::new(&book, ch, v).to_string();
    (t, name)
}

/// A small, looping, live picture of a splash style, for choosing one.
pub fn thumbnail(style: &str, w: i32, h: i32) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.set_content_width(w);
    area.set_content_height(h);
    let style = style.to_string();
    let start = std::time::Instant::now();
    let verse = verse_of_the_day();
    area.set_draw_func(move |a, cr, w, h| {
        // play the opening, hold it, and start again
        let t = (start.elapsed().as_secs_f64() % 3.0 / 1.8).min(1.0);
        let k = (w as f64 / 520.0).min(h as f64 / 360.0);
        cr.translate((w as f64 - 520.0 * k) / 2.0, (h as f64 - 360.0 * k) / 2.0);
        cr.scale(k, k);
        let pl = a.create_pango_layout(None);
        draw(&style, cr, 520.0, 360.0, t, &verse, &pl);
    });
    area.add_tick_callback(|a, _| {
        a.queue_draw();
        glib::ControlFlow::Continue
    });
    area
}

#[cfg(test)]
mod feast_tests {
    use super::*;
    use bible_core::churchyear::Tradition;
    use chrono::NaiveDate;

    #[test]
    fn christmas_eve_and_day_are_greeted_by_the_calendar_s_own_names() {
        let d = |m, day| NaiveDate::from_ymd_opt(2026, m, day).unwrap();
        assert_eq!(nativity(d(12, 24), Tradition::Western).as_deref(), Some("Christmas Eve"));
        assert_eq!(nativity(d(12, 25), Tradition::Western).as_deref(), Some("Christmas Day"));
        assert_eq!(nativity(d(12, 26), Tradition::Western), None);
        assert_eq!(nativity(d(7, 4), Tradition::Western), None);
        assert_eq!(nativity(d(12, 25), Tradition::Orthodox).as_deref(), Some("Nativity of Christ"));
        assert_eq!(nativity(d(12, 24), Tradition::Orthodox).as_deref(), Some("Eve of the Nativity"));
    }

    #[test]
    fn the_greeting_shows_once_a_day_and_can_be_switched_off() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 25).unwrap();
        let mut c = crate::config::Config::default();
        assert_eq!(feast_today(&c, day).map(|f| f.0), Some("nativity"));
        c.feast_seen = "2026-12-25".into();
        assert!(feast_today(&c, day).is_none(), "seen today");
        c.feast_seen = "2026-12-24".into();
        assert!(feast_today(&c, day).is_some(), "Eve, then Day: once each");
        c.feast_greeting = false;
        assert!(feast_today(&c, day).is_none(), "switched off");
    }

    #[test]
    fn the_nativity_picture_draws() {
        let mut surf = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, 520, 360).unwrap();
        let cr = gtk::cairo::Context::new(&surf).unwrap();
        let fm = pangocairo::FontMap::default();
        let pctx = pango::prelude::FontMapExt::create_context(&fm);
        let pl = pango::Layout::new(&pctx);
        for t in [0.0, 0.5, 1.0] {
            draw("nativity", &cr, 520.0, 360.0, t, &("Christmas Day".into(), String::new()), &pl);
        }
        drop(cr);
        let data = surf.data().unwrap();
        assert!(data.chunks(4).any(|p| p[3] > 0), "something was drawn");
    }
}

#[cfg(test)]
mod new_style_tests {
    use super::*;

    #[test]
    fn six_styles_fill_two_rows_and_every_one_draws() {
        assert_eq!(STYLES.len(), 6, "two rows of three in Preferences");
        let surf = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, 520, 360).unwrap();
        let cr = gtk::cairo::Context::new(&surf).unwrap();
        let pl = pangocairo::functions::create_layout(&cr);
        for (id, _) in STYLES {
            for t in [0.0, 0.5, 1.0] {
                draw(id, &cr, 520.0, 360.0, t, &("In the beginning".to_string(), "Gen 1:1".to_string()), &pl);
            }
        }
    }

    #[test]
    fn the_splash_is_see_through_from_its_first_frame() {
        crate::testutil::gtk_test(|| {
            let area = gtk::DrawingArea::builder().content_width(520).content_height(360).build();
            let win = bare_window(&area);
            win.present();
            for _ in 0..20 {
                crate::testutil::pump();
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            // what the window paints by itself, before the app's stylesheet
            let snap = gtk::Snapshot::new();
            gtk::WidgetPaintable::new(Some(&win)).snapshot(&snap, 520.0, 360.0);
            let node = snap.to_node();
            let clear = node.is_none_or(|n| {
                let shot = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, 520, 360).unwrap();
                n.draw(&gtk::cairo::Context::new(&shot).unwrap());
                let mut shot = shot;
                shot.flush();
                let all = shot.data().unwrap().iter().all(|b| *b == 0);
                all
            });
            win.destroy();
            assert!(clear, "something is painted behind the splash");
        });
    }

    #[test]
    fn the_see_through_splashes_leave_the_corners_clear() {
        // nothing painted in the corners: the desktop shows through
        for style in ["heavens", "verse", "rose"] {
            let mut surf = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, 520, 360).unwrap();
            {
                let cr = gtk::cairo::Context::new(&surf).unwrap();
                let pl = pangocairo::functions::create_layout(&cr);
                draw(style, &cr, 520.0, 360.0, 1.0, &("Let there be light".into(), "Genesis 1:3".into()), &pl);
            }
            let stride = surf.stride() as usize;
            let data = surf.data().unwrap();
            for (x, y) in [(2usize, 2usize), (517, 2), (2, 357), (517, 357)] {
                assert_eq!(data[y * stride + x * 4 + 3], 0, "{style}: corner {x},{y} is see-through");
            }
        }
    }

    #[test]
    fn tiles_and_stars_fall_the_same_way_every_time() {
        assert_eq!(jitter(42), jitter(42));
        assert!((0..500).map(jitter).all(|j| (0.0..1.0).contains(&j)));
    }

    #[test]
    fn the_heavens_words_sit_on_the_dark_glow() {
        // drawn on white, the caption's spot stays dark enough to read
        let mut surf = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, 520, 360).unwrap();
        {
            let cr = gtk::cairo::Context::new(&surf).unwrap();
            cr.set_source_rgb(1.0, 1.0, 1.0);
            let _ = cr.paint();
            let pl = pangocairo::functions::create_layout(&cr);
            draw("heavens", &cr, 520.0, 360.0, 0.0, &(String::new(), String::new()), &pl);
        }
        let stride = surf.stride() as usize;
        let data = surf.data().unwrap();
        // the ends of the caption line, before any text is drawn (t = 0)
        for x in [140usize, 380] {
            let y = 180 + 70;
            let px = &data[y * stride + x * 4..y * stride + x * 4 + 3];
            let lum = (px[0] as u32 + px[1] as u32 + px[2] as u32) / 3;
            assert!(lum < 110, "under the caption at x {x}: brightness {lum} of 255");
        }
    }

}
