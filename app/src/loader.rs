//! The loading animation, used wherever the app waits: a turning cross, a
//! Chi-Rho, an ichthys swimming a circle, a turning Trinity knot,
//! spinning dots, a star, a dove or a tesseract, drawn in the accent colour with cairo.
//! The user picks one in Preferences.

use gtk::prelude::*;
use std::cell::Cell;
use std::f64::consts::{PI, TAU};
use std::rc::Rc;

/// (id, name shown in Preferences)
pub const STYLES: &[(&str, &str)] = &[
    ("cross", "Turning cross"),
    ("chirho", "Chi-Rho"),
    ("ichthys", "Ichthys (fish)"),
    ("triquetra", "Trinity knot"),
    ("dots", "Spinning dots"),
    ("star", "Star"),
    ("dove", "Dove"),
    ("tesseract", "Tesseract"),
];

/// How far a download is, as a line that fills: `look` gives what's done and
/// how much there is. Until that's known, the line moves to and fro, so a
/// slow site never looks like a stuck app.
pub fn line(look: impl Fn() -> Option<(u64, u64)> + 'static) -> gtk::ProgressBar {
    let bar = gtk::ProgressBar::builder().hexpand(true).valign(gtk::Align::Center).pulse_step(0.06).build();
    bar.set_widget_name("download-line");
    bar.set_size_request(90, -1);
    let show = move |bar: &gtk::ProgressBar| match look() {
        Some((done, of)) if done > 0 && of > 0 => bar.set_fraction((done as f64 / of as f64).min(1.0)),
        _ => bar.pulse(),
    };
    show(&bar);
    let b = bar.downgrade();
    gtk::glib::timeout_add_local(std::time::Duration::from_millis(120), move || {
        let Some(b) = b.upgrade() else { return gtk::glib::ControlFlow::Break };
        if b.is_mapped() {
            show(&b);
        }
        gtk::glib::ControlFlow::Continue
    });
    bar
}

thread_local! {
    static STYLE: Cell<usize> = const { Cell::new(0) };
}

/// Set the style used by every loader (called from the config).
pub fn set_style(id: &str) {
    STYLE.with(|s| s.set(STYLES.iter().position(|x| x.0 == id).unwrap_or(0)));
}

thread_local! {
    /// The app's accent colour, set whenever the style is loaded, so the
    /// loading animations match it (gold for the church year's feasts,
    /// violet in Lent, the desktop's blue…).
    static ACCENT: std::cell::Cell<(f64, f64, f64)> = const { std::cell::Cell::new((0.73, 0.46, 0.09)) };
}

/// Set the colour the loading animations are drawn in, from a #rrggbb hex.
pub fn set_accent(hex: &str) {
    let h = hex.trim_start_matches('#');
    if h.len() == 6 {
        let c = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(128) as f64 / 255.0;
        ACCENT.with(|a| a.set((c(0), c(2), c(4))));
    }
}

/// Draw something of ours in another colour than the accent.
pub fn in_colour(hex: &str, draw: impl FnOnce()) {
    let was = ACCENT.with(|a| a.get());
    set_accent(hex);
    draw();
    ACCENT.with(|a| a.set(was));
}

fn gold(k: f64) -> (f64, f64, f64) {
    // from the accent itself to a pale tint of it
    let k = k.clamp(0.0, 1.0);
    let a = ACCENT.with(|a| a.get());
    let b = (a.0 + (1.0 - a.0) * 0.6, a.1 + (1.0 - a.1) * 0.6, a.2 + (1.0 - a.2) * 0.6);
    (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k, a.2 + (b.2 - a.2) * k)
}

/// The accent, darker, for shadows and outlines.
fn deep(alpha: f64) -> (f64, f64, f64, f64) {
    let a = ACCENT.with(|a| a.get());
    (a.0 * 0.7, a.1 * 0.7, a.2 * 0.7, alpha)
}

type P3 = [f64; 3];

fn rot(p: P3, a: f64, b: f64) -> P3 {
    let [x, y, z] = p;
    let (c, s) = (a.cos(), a.sin());
    let (x, z) = (x * c + z * s, -x * s + z * c);
    let (c, s) = (b.cos(), b.sin());
    let (y, z) = (y * c - z * s, y * s + z * c);
    [x, y, z]
}

fn cuboid(x: (f64, f64), y: (f64, f64), z: (f64, f64)) -> Vec<[P3; 4]> {
    let v = [
        [x.0, y.0, z.0], [x.1, y.0, z.0], [x.1, y.1, z.0], [x.0, y.1, z.0],
        [x.0, y.0, z.1], [x.1, y.0, z.1], [x.1, y.1, z.1], [x.0, y.1, z.1],
    ];
    [[0, 1, 2, 3], [5, 4, 7, 6], [4, 0, 3, 7], [1, 5, 6, 2], [4, 5, 1, 0], [3, 2, 6, 7]]
        .iter()
        .map(|f| [v[f[0]], v[f[1]], v[f[2]], v[f[3]]])
        .collect()
}

fn draw_cross(cr: &gtk::cairo::Context, t: f64, r: f64) {
    let mut faces = cuboid((-0.12, 0.12), (-0.75, 0.75), (-0.12, 0.12));
    faces.extend(cuboid((-0.5, 0.5), (-0.42, -0.18), (-0.12, 0.12)));
    let light = [0.5, -0.4, 0.75];
    let mut shown: Vec<(f64, [P3; 4], f64)> = faces
        .iter()
        .filter_map(|f| {
            let q = f.map(|p| rot(p, t * 1.1, 0.25));
            let u = [q[1][0] - q[0][0], q[1][1] - q[0][1], q[1][2] - q[0][2]];
            let w = [q[2][0] - q[0][0], q[2][1] - q[0][1], q[2][2] - q[0][2]];
            let n = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]];
            let m = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-9);
            if n[2] / m < 0.0 {
                return None;
            }
            let d = (n[0] * light[0] + n[1] * light[1] + n[2] * light[2]) / m;
            let z = q.iter().map(|p| p[2]).sum::<f64>() / 4.0;
            Some((z, q, d))
        })
        .collect();
    shown.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, q, d) in shown {
        for (i, p) in q.iter().enumerate() {
            let k = 3.0 / (3.0 - p[2]);
            let (x, y) = (p[0] * r * k, p[1] * r * k);
            if i == 0 { cr.move_to(x, y) } else { cr.line_to(x, y) }
        }
        cr.close_path();
        let (rr, g, b) = gold(0.25 + 0.75 * d);
        cr.set_source_rgb(rr, g, b);
        let _ = cr.fill();
    }
}

fn draw_chirho(cr: &gtk::cairo::Context, t: f64, r: f64) {
    let s = (t * 1.3).cos();
    let sx = if s.abs() < 0.08 { 0.08 * s.signum() } else { s };
    let k = r / 66.0;
    cr.save().ok();
    cr.scale(sx * k, k);
    cr.set_line_cap(gtk::cairo::LineCap::Round);
    cr.set_line_width(9.0);
    let (a, g, b) = gold(0.4 + 0.6 * s.abs());
    cr.set_source_rgb(a, g, b);
    cr.move_to(-34.0, -38.0);
    cr.line_to(34.0, 38.0);
    cr.move_to(34.0, -38.0);
    cr.line_to(-34.0, 38.0);
    let _ = cr.stroke();
    let (a, g, b) = gold(0.2 + 0.8 * s.abs());
    cr.set_source_rgb(a, g, b);
    cr.move_to(0.0, 52.0);
    cr.line_to(0.0, -50.0);
    let _ = cr.stroke();
    cr.move_to(0.0, -50.0);
    cr.curve_to(34.0, -52.0, 34.0, -14.0, 0.0, -16.0);
    let _ = cr.stroke();
    cr.restore().ok();
    let (r0, g0, b0, a0) = deep(0.35);
    cr.set_source_rgba(r0, g0, b0, a0);
    cr.set_line_width(2.0);
    cr.arc(0.0, 0.0, r, 0.0, TAU);
    let _ = cr.stroke();
}

/// Where the fish's middle line is, `u` from nose (0) to tail (1) and past
/// it: along the circle, waving more and more towards the tail, as fish do.
fn fish_line(t: f64, u: f64, orbit: f64) -> (f64, f64, f64) {
    let a = t * 1.2 - (u - 0.35) * 1.15;
    let wave = 0.16 * u * u * (u * 5.5 - t * 9.0).sin();
    let rr = orbit * (1.0 + wave);
    (rr * a.cos(), rr * a.sin(), a)
}

/// The two-line fish swims nose first round a circle, its body waving, and
/// leaves a wake.
fn draw_fish(cr: &gtk::cairo::Context, t: f64, r: f64) {
    let k = r / 66.0;
    let orbit = 47.0 * k;
    cr.set_line_cap(gtk::cairo::LineCap::Round);
    cr.set_line_join(gtk::cairo::LineJoin::Round);
    // the wake: rings that widen and fade where it has been
    for i in 0..9 {
        let behind = 1.35 + (i as f64 + (t * 2.2).fract()) * 0.34;
        let fade = (1.0 - (behind - 1.35) / 3.1).clamp(0.0, 1.0);
        let (x, y, _) = fish_line(t, behind, orbit);
        // still water: it doesn't wave with the tail any more
        let l = (x * x + y * y).sqrt().max(1e-9);
        let (r0, g0, b0, a0) = deep(0.9 * fade);
        cr.set_source_rgba(r0, g0, b0, a0);
        cr.arc(x / l * orbit, y / l * orbit, (1.9 + 1.4 * (1.0 - fade)) * k, 0.0, TAU);
        let _ = cr.fill();
    }
    // the two lines, crossing before the tail
    let half = |u: f64| -> f64 {
        if u < 0.8 {
            // round in front, thinning towards the tail
            13.0 * (u / 0.8 * PI).sin().powf(0.75) * (1.12 - 0.45 * u)
        } else {
            -(u - 0.8) / 0.2 * 11.0
        }
    };
    for side in [-1.0, 1.0] {
        let mut was: Option<(f64, f64)> = None;
        for i in 0..=36 {
            let u = i as f64 / 36.0;
            let (x, y, a) = fish_line(t, u, orbit);
            let d = half(u) * side * k;
            let (x, y) = (x + d * a.cos(), y + d * a.sin());
            if let Some((px, py)) = was {
                // lit from the nose back
                let (rr, g, b) = gold(1.0 - 0.45 * u);
                cr.set_source_rgb(rr, g, b);
                cr.set_line_width((5.6 - 1.4 * u) * k);
                cr.move_to(px, py);
                cr.line_to(x, y);
                let _ = cr.stroke();
            }
            was = Some((x, y));
        }
    }
}

fn draw_knot(cr: &gtk::cairo::Context, t: f64, r: f64) {
    let pts: Vec<P3> = (0..=240)
        .map(|i| {
            let u = i as f64 / 240.0 * TAU;
            let p = [
                (u.sin() + 2.0 * (2.0 * u).sin()) / 3.1,
                (u.cos() - 2.0 * (2.0 * u).cos()) / 3.1,
                -(3.0 * u).sin() / 3.0,
            ];
            rot(p, t * 0.9, 0.35 * (t * 0.5).sin())
        })
        .collect();
    let mut segs: Vec<(P3, P3)> = pts.windows(2).map(|w| (w[0], w[1])).collect();
    segs.sort_by(|a, b| (a.0[2] + a.1[2]).total_cmp(&(b.0[2] + b.1[2])));
    cr.set_line_cap(gtk::cairo::LineCap::Round);
    let k = r / 66.0;
    for (p, q) in segs {
        let z = (p[2] + q[2]) / 2.0;
        let (rr, g, b) = gold(0.35 + 0.6 * (z + 1.0) / 2.0);
        cr.set_source_rgb(rr, g, b);
        cr.set_line_width((7.0 + 3.0 * z) * k);
        cr.move_to(p[0] * r * 0.94, p[1] * r * 0.94);
        cr.line_to(q[0] * r * 0.94, q[1] * r * 0.94);
        let _ = cr.stroke();
    }
}

/// A flat piece of a solid: its corners, and which way is out.
struct Face {
    q: [P3; 4],
    out: P3,
    /// how bright its stuff is, beside how the light falls on it
    tone: f64,
    /// seen from behind too (a wing, a sheet)
    thin: bool,
}

fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(u: P3, w: P3) -> P3 {
    [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]]
}

fn unit(a: P3) -> P3 {
    let m = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-9);
    [a[0] / m, a[1] / m, a[2] / m]
}

fn sheet(q: [P3; 4], tone: f64) -> Face {
    Face { q, out: unit(cross(sub(q[1], q[0]), sub(q[2], q[0]))), tone, thin: true }
}

/// A round solid along a line that lies in the picture's plane: each point
/// of it with the thickness there.
fn tube(line: &[(f64, f64, f64, f64)], n: usize, tone: f64) -> Vec<Face> {
    let ring = |i: usize| -> Vec<(P3, P3)> {
        let (x, y, z, rad) = line[i];
        let (a, b) = (line[i.saturating_sub(1)], line[(i + 1).min(line.len() - 1)]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = (dx * dx + dy * dy).sqrt().max(1e-9);
        let (nx, ny) = (-dy / l, dx / l);
        (0..=n)
            .map(|j| {
                let (s, c) = (j as f64 / n as f64 * TAU).sin_cos();
                ([x + nx * c * rad, y + ny * c * rad, z + s * rad], [nx * c, ny * c, s])
            })
            .collect()
    };
    let rings: Vec<_> = (0..line.len()).map(ring).collect();
    let mut faces = vec![];
    for (i, w) in rings.windows(2).enumerate() {
        // where it narrows or widens the light falls differently
        let (a, b) = (line[i], line[i + 1]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = (dx * dx + dy * dy).sqrt().max(1e-9);
        let slope = (a.3 - b.3) / l;
        for j in 0..n {
            let o = [w[0][j].1, w[0][j + 1].1];
            let out = unit([o[0][0] + o[1][0] + 2.0 * slope * dx / l, o[0][1] + o[1][1] + 2.0 * slope * dy / l, o[0][2] + o[1][2]]);
            faces.push(Face { q: [w[0][j].0, w[0][j + 1].0, w[1][j + 1].0, w[1][j].0], out, tone, thin: false });
        }
    }
    faces
}

fn project(p: P3, r: f64) -> (f64, f64) {
    let k = 3.4 / (3.4 - p[2]);
    (p[0] * r * k, p[1] * r * k)
}

/// The solid turned by `a` and tilted by `b`, far faces first, each as
/// bright as the light on it.
fn solid(cr: &gtk::cairo::Context, faces: &[Face], a: f64, b: f64, r: f64) {
    let light = unit([-0.45, -0.75, 0.7]);
    let mut shown: Vec<(f64, [P3; 4], f64)> = faces
        .iter()
        .filter_map(|f| {
            let mut n = rot(f.out, a, b);
            if n[2] < 0.0 {
                if !f.thin {
                    return None;
                }
                n = [-n[0], -n[1], -n[2]];
            }
            let q = f.q.map(|p| rot(p, a, b));
            let d = (n[0] * light[0] + n[1] * light[1] + n[2] * light[2]).max(0.0);
            Some((q.iter().map(|p| p[2]).sum::<f64>() / 4.0, q, f.tone * (0.12 + 0.95 * d)))
        })
        .collect();
    shown.sort_by(|a, b| a.0.total_cmp(&b.0));
    cr.set_line_join(gtk::cairo::LineJoin::Round);
    for (_, q, d) in shown {
        for (i, p) in q.iter().enumerate() {
            let (x, y) = project(*p, r);
            if i == 0 { cr.move_to(x, y) } else { cr.line_to(x, y) }
        }
        cr.close_path();
        // from the accent's shadow to its light
        if d < 0.3 {
            let (s, g) = (deep(1.0), gold(0.0));
            let k = d / 0.3;
            cr.set_source_rgb(s.0 + (g.0 - s.0) * k, s.1 + (g.1 - s.1) * k, s.2 + (g.2 - s.2) * k);
        } else {
            let (rr, g, b) = gold((d - 0.3) / 0.7);
            cr.set_source_rgb(rr, g, b);
        }
        let _ = cr.fill_preserve();
        // no hairlines of the background between neighbours
        cr.set_line_width(0.6);
        let _ = cr.stroke();
    }
}

/// A flame standing at a point, `h` high, leaning and licking.
fn flame(cr: &gtk::cairo::Context, x: f64, y: f64, h: f64, t: f64) {
    let lick = 1.0 + 0.10 * (t * 9.0).sin() + 0.06 * (t * 15.7 + 1.0).sin();
    let lean = h * (0.10 * (t * 3.1).sin() + 0.05 * (t * 7.3).sin());
    for (size, k, alpha) in [(1.0, 0.45, 0.95), (0.58, 1.0, 1.0)] {
        let (hh, w) = (h * lick * size, h * 0.30 * size);
        let (tx, l) = (x + lean * size, lean * size * 0.35);
        cr.move_to(x, y);
        cr.curve_to(x - w * 1.35, y - hh * 0.10, x - w + l, y - hh * 0.52, tx, y - hh);
        cr.curve_to(x + w * 0.75 + l, y - hh * 0.60, x + w * 1.35, y - hh * 0.10, x, y);
        let (rr, g, b) = gold(k);
        cr.set_source_rgba(rr, g, b, alpha);
        let _ = cr.fill();
    }
}

/// A clay oil lamp, turning a little to and fro, its flame alive.
pub fn draw_lamp(cr: &gtk::cairo::Context, t: f64, r: f64) {
    cr.save().ok();
    // room for the light at its spout
    cr.translate(-0.09 * r, 0.02 * r);
    let r = r * 0.86;
    let bowl: Vec<_> = [(0.62, 0.0), (0.62, 0.28), (0.56, 0.26), (0.48, 0.40), (0.36, 0.53), (0.24, 0.56), (0.13, 0.47), (0.07, 0.30), (0.04, 0.14), (0.07, 0.12), (0.07, 0.0)]
        .iter()
        .map(|(y, rad)| (-0.08, *y, 0.0, *rad))
        .collect();
    let mut faces = tube(&bowl, 20, 1.0);
    let spout: Vec<_> = [(0.28, 0.38, 0.22), (0.48, 0.32, 0.17), (0.64, 0.22, 0.12), (0.76, 0.10, 0.10), (0.80, 0.04, 0.085)].iter().map(|(x, y, rad)| (*x, *y, 0.0, *rad)).collect();
    faces.extend(tube(&spout, 12, 1.0));
    let handle: Vec<_> = (0..=12)
        .map(|i| {
            let a = -0.9 - i as f64 / 12.0 * 4.0;
            (-0.72 + 0.17 * a.cos(), 0.26 + 0.17 * a.sin(), 0.0, 0.05)
        })
        .collect();
    faces.extend(tube(&handle, 8, 1.0));
    let (a, b) = (0.65 * (t * 0.8).sin(), 0.22);
    let (x, y) = project(rot([0.81, 0.04, 0.0], a, b), r);
    // the light it gives
    let glow = 0.44 + 0.05 * (t * 9.0).sin();
    let g = gtk::cairo::RadialGradient::new(x, y - 0.25 * r, 0.0, x, y - 0.25 * r, glow * r);
    let c = gold(0.6);
    g.add_color_stop_rgba(0.0, c.0, c.1, c.2, 0.38);
    g.add_color_stop_rgba(1.0, c.0, c.1, c.2, 0.0);
    let _ = cr.set_source(&g);
    cr.arc(x, y - 0.25 * r, glow * r, 0.0, TAU);
    let _ = cr.fill();
    solid(cr, &faces, a, b, r);
    flame(cr, x, y + 0.03 * r, 0.62 * r, t);
    cr.restore().ok();
}

/// Spinning dots: small spheres round a ring that turns over on both axes as
/// they go, as a gyroscope's does, each lit from above, larger and brighter
/// as it comes to the front.
fn draw_dots(cr: &gtk::cairo::Context, t: f64, r: f64) {
    let n = 9;
    let mut dots: Vec<(P3, f64)> = (0..n)
        .map(|i| {
            let k = i as f64 / n as f64;
            let a = t * 2.1 + k * TAU;
            let p = rot([0.74 * a.cos(), 0.74 * a.sin(), 0.0], t * 1.15, 0.6 + t * 0.8);
            (p, p[2] / 0.74)
        })
        .collect();
    dots.sort_by(|a, b| a.0[2].total_cmp(&b.0[2]));
    for (p, near) in dots {
        let near = (near + 1.0) / 2.0;
        let (x, y) = project(p, r);
        let size = r * (0.075 + 0.085 * near);
        let g = gtk::cairo::RadialGradient::new(x - size * 0.35, y - size * 0.45, size * 0.05, x, y, size);
        let (hi, mid, lo) = (gold(0.45 + 0.55 * near), gold(0.05 + 0.5 * near), deep(1.0));
        let alpha = 0.45 + 0.55 * near;
        g.add_color_stop_rgba(0.0, hi.0, hi.1, hi.2, alpha);
        g.add_color_stop_rgba(0.55, mid.0, mid.1, mid.2, alpha);
        g.add_color_stop_rgba(1.0, lo.0, lo.1, lo.2, alpha);
        let _ = cr.set_source(&g);
        cr.arc(x, y, size, 0.0, TAU);
        let _ = cr.fill();
    }
}

/// The star: eight points, the lowest longest, cut like a stone, turning.
fn draw_star(cr: &gtk::cairo::Context, t: f64, r: f64) {
    let at = |i: usize| -> P3 {
        let a = i as f64 / 16.0 * TAU - PI / 2.0;
        let l = match i % 16 {
            0 => 0.84,
            8 => 0.98,
            4 | 12 => 0.70,
            i if i % 2 == 0 => 0.46,
            _ => 0.17,
        };
        [l * a.cos(), l * a.sin(), 0.0]
    };
    let mut faces = vec![];
    for i in 0..16 {
        for z in [-0.20, 0.20] {
            let (p, q, c) = (at(i), at(i + 1), [0.0, 0.0, z]);
            let mut out = unit(cross(sub(q, p), sub(c, p)));
            if out[2] * z < 0.0 {
                out = [-out[0], -out[1], -out[2]];
            }
            faces.push(Face { q: [p, q, c, c], out, tone: 1.0, thin: false });
        }
    }
    // its shine comes and goes
    let shine = 0.5 + 0.5 * (t * 2.0).sin();
    let g = gtk::cairo::RadialGradient::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.62 * r);
    let c = gold(0.8);
    g.add_color_stop_rgba(0.0, c.0, c.1, c.2, 0.18 + 0.25 * shine);
    g.add_color_stop_rgba(1.0, c.0, c.1, c.2, 0.0);
    let _ = cr.set_source(&g);
    cr.arc(0.0, 0.0, 0.62 * r, 0.0, TAU);
    let _ = cr.fill();
    solid(cr, &faces, t * 1.0, 0.12, r);
}

/// The dove in flight, seen from the side and a little above, its wings
/// beating: down hard, up folded.
fn draw_dove(cr: &gtk::cairo::Context, t: f64, r: f64) {
    let beat = t * 6.0;
    // quicker down than up
    let phase = beat + 0.45 * beat.sin();
    let up = phase.cos();
    let body: Vec<_> = [(-0.52, 0.10, 0.0), (-0.44, 0.10, 0.07), (-0.26, 0.09, 0.14), (-0.02, 0.07, 0.19), (0.20, 0.02, 0.18), (0.36, -0.07, 0.12), (0.47, -0.14, 0.115), (0.56, -0.15, 0.10), (0.62, -0.14, 0.04), (0.72, -0.11, 0.0)]
        .iter()
        .map(|(x, y, rad)| (*x, *y, 0.0, *rad))
        .collect();
    let mut faces = tube(&body, 14, 1.0);
    // the tail, a fan
    let fan = |i: f64| -> P3 { [-0.86 + 0.05 * (i / 2.0).abs(), 0.13 + 0.03 * up, i * 0.13] };
    for i in -2..2 {
        let i = i as f64;
        faces.push(sheet([[-0.42, 0.10, i * 0.03], fan(i), fan(i + 1.0), [-0.42, 0.10, (i + 1.0) * 0.03]], 0.95));
    }
    // each wing: an arm, then a hand that follows it late
    let (arm, hand) = (0.75 * up + 0.12, 0.75 * up + 0.12 + 0.85 * (phase + 0.95).cos());
    for side in [-1.0, 1.0] {
        let along = |x: f64, l1: f64, l2: f64| -> P3 {
            [x, -0.02 - arm.sin() * l1 - hand.sin() * l2, side * (0.10 + arm.cos() * l1 + hand.cos() * l2)]
        };
        let front = [along(0.26, 0.0, 0.0), along(0.34, 0.40, 0.0), along(0.22, 0.40, 0.30), along(-0.08, 0.40, 0.60)];
        let back = [along(-0.20, 0.0, 0.0), along(-0.22, 0.40, 0.0), along(-0.26, 0.40, 0.28), along(-0.16, 0.40, 0.60)];
        for i in 0..3 {
            let mid = |a: P3, b: P3| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, (a[2] + b[2]) / 2.0];
            let (m0, m1) = (mid(front[i], back[i]), mid(front[i + 1], back[i + 1]));
            faces.push(sheet([front[i], front[i + 1], m1, m0], 1.0));
            faces.push(sheet([m0, m1, back[i + 1], back[i]], 0.8));
        }
    }
    cr.save().ok();
    // each beat lifts it
    cr.translate(0.0, (0.05 + 0.06 * (phase + 0.9).cos()) * r);
    solid(cr, &faces, -0.55 + 0.12 * (t * 0.9).sin(), 0.42, r * 0.98);
    cr.restore().ok();
}

/// A scroll, from closed (0) to open (1); its rods turn as the sheet leaves
/// them. For an opening screen, which writes on it.
pub fn draw_scroll(cr: &gtk::cairo::Context, open: f64, r: f64) {
    let half = 0.17 + 0.45 * open;
    let roll = 0.10 + 0.055 * (1.0 - open);
    let (a, b) = (0.30 * (1.0 - open), 0.10);
    let mut faces = vec![];
    // the sheet, bowed a little back between the rods
    let n = 10;
    let bow = |i: usize| -> (f64, f64) {
        let u = i as f64 / n as f64 * 2.0 - 1.0;
        (u * half, -0.12 * (1.0 - u * u) * open + roll * 0.2)
    };
    for i in 0..n {
        let ((x0, z0), (x1, z1)) = (bow(i), bow(i + 1));
        faces.push(sheet([[x0, -0.50, z0], [x1, -0.50, z1], [x1, 0.50, z1], [x0, 0.50, z0]], 0.98));
    }
    for side in [-1.0, 1.0] {
        let x = side * (half + roll * 0.4);
        let turn = open * 7.0 * side;
        let rod = |y0: f64, y1: f64, rad: f64, tone: f64, stripes: bool| -> Vec<Face> {
            let m = 14;
            (0..m)
                .flat_map(|j| {
                    let (p, q) = (turn + j as f64 / m as f64 * TAU, turn + (j + 1) as f64 / m as f64 * TAU);
                    let (p, q) = (p.sin_cos(), q.sin_cos());
                    let out = unit([(p.1 + q.1) / 2.0, 0.0, (p.0 + q.0) / 2.0]);
                    // the sheet's edge shows as it goes round
                    let tone = if stripes && j == 0 { tone * 0.35 } else { tone };
                    let side = Face { q: [[x + p.1 * rad, y0, p.0 * rad], [x + q.1 * rad, y0, q.0 * rad], [x + q.1 * rad, y1, q.0 * rad], [x + p.1 * rad, y1, p.0 * rad]], out, tone, thin: false };
                    let cap = |y: f64, o: f64| Face { q: [[x, y, 0.0], [x + p.1 * rad, y, p.0 * rad], [x + q.1 * rad, y, q.0 * rad], [x, y, 0.0]], out: [0.0, o, 0.0], tone, thin: false };
                    [side, cap(y0, -1.0), cap(y1, 1.0)]
                })
                .collect()
        };
        faces.extend(rod(-0.52, 0.52, roll, 1.0, true));
        faces.extend(rod(-0.68, 0.68, 0.045, 0.62, false));
        for y in [-0.72, 0.72] {
            faces.extend(rod(y - 0.045, y + 0.045, 0.085, 0.62, false));
        }
    }
    solid(cr, &faces, a, b, r);
}

/// A tesseract, the cube of four dimensions, turning through the fourth: the
/// inner cube comes out as the outer goes in. Unfolded into three, it's a
/// cross of eight cubes.
fn draw_tesseract(cr: &gtk::cairo::Context, t: f64, r: f64) {
    let ((s1, c1), (s2, c2)) = ((t * 0.75).sin_cos(), (t * 0.42).sin_cos());
    let at: Vec<(P3, f64)> = (0..16)
        .map(|i| {
            let c = |b: i32| if i >> b & 1 == 1 { 1.0 } else { -1.0 };
            let (x, y, z, w) = (c(0), c(1), c(2), c(3));
            // two turns at once, each in a plane that has the fourth in it
            let (z, w) = (z * c1 - w * s1, z * s1 + w * c1);
            let (x, w) = (x * c2 - w * s2, x * s2 + w * c2);
            // nearer in the fourth is larger, as nearer in the third is
            let k = 0.92 / (3.1 - w);
            (rot([x * k, y * k, z * k], 0.55 + t * 0.22, 0.38), w)
        })
        .collect();
    let mut edges: Vec<(f64, usize, usize)> = (0..16usize)
        .flat_map(|i| (0..4).map(move |b| (i, i | 1 << b)))
        .filter(|(i, j)| i != j)
        .map(|(i, j)| (at[i].0[2] + at[j].0[2], i, j))
        .collect();
    edges.sort_by(|a, b| a.0.total_cmp(&b.0));
    cr.set_line_cap(gtk::cairo::LineCap::Round);
    let r = r * 1.18;
    for (_, i, j) in edges {
        // in short pieces, so each is lit and as thick as where it is
        for n in 0..5 {
            let mix = |u: f64| -> (P3, f64) {
                let (a, b) = (at[i], at[j]);
                let m = |p: f64, q: f64| p + (q - p) * u;
                ([m(a.0[0], b.0[0]), m(a.0[1], b.0[1]), m(a.0[2], b.0[2])], m(a.1, b.1))
            };
            let ((p, w), (q, _)) = (mix(n as f64 / 5.0), mix((n + 1) as f64 / 5.0));
            let near = ((p[2] / 0.75 + 1.0) / 2.0 * 0.6 + (w / 1.8 + 1.0) / 2.0 * 0.4).clamp(0.0, 1.0);
            // solid: see-through, the pieces' ends showed as dashes
            let (s, c) = (deep(1.0), gold(0.95 * near));
            let k = (0.25 + 1.3 * near).min(1.0);
            cr.set_source_rgb(s.0 + (c.0 - s.0) * k, s.1 + (c.1 - s.1) * k, s.2 + (c.2 - s.2) * k);
            cr.set_line_width(r * (0.028 + 0.050 * near));
            let ((x0, y0), (x1, y1)) = (project(p, r), project(q, r));
            cr.move_to(x0, y0);
            cr.line_to(x1, y1);
            let _ = cr.stroke();
        }
    }
    // its sixteen corners
    for (p, w) in &at {
        let near = ((p[2] / 0.75 + 1.0) / 2.0 * 0.5 + (w / 1.8 + 1.0) / 2.0 * 0.5).clamp(0.0, 1.0);
        let (rr, g, b) = gold(0.3 + 0.7 * near);
        cr.set_source_rgb(rr, g, b);
        let (x, y) = project(*p, r);
        cr.arc(x, y, r * (0.030 + 0.035 * near), 0.0, TAU);
        let _ = cr.fill();
    }
}

/// Draw one frame of a style centred at the origin, `r` its radius.
pub fn draw(cr: &gtk::cairo::Context, style: usize, t: f64, r: f64) {
    match style {
        1 => draw_chirho(cr, t, r),
        2 => draw_fish(cr, t, r),
        3 => draw_knot(cr, t, r),
        4 => draw_dots(cr, t, r),
        5 => draw_star(cr, t, r),
        6 => draw_dove(cr, t, r),
        7 => draw_tesseract(cr, t, r),
        _ => draw_cross(cr, t, r),
    }
}

/// A loader of the given size. It animates only while visible; `fixed`
/// pins a style (for previews), otherwise the user's choice is used.
pub fn new_with(size: i32, fixed: Option<usize>) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.set_content_width(size);
    area.set_content_height(size);
    area.set_halign(gtk::Align::Center);
    area.set_valign(gtk::Align::Center);
    area.set_accessible_role(gtk::AccessibleRole::ProgressBar);
    area.update_property(&[gtk::accessible::Property::Label("Loading")]);
    let start = Rc::new(Cell::new(None::<i64>));
    let st = start.clone();
    area.set_draw_func(move |a, cr, w, h| {
        let now = a.frame_clock().map(|c| c.frame_time()).unwrap_or(0);
        let t0 = st.get().unwrap_or_else(|| {
            st.set(Some(now));
            now
        });
        let t = (now - t0) as f64 / 1e6;
        cr.translate(w as f64 / 2.0, h as f64 / 2.0);
        let style = fixed.unwrap_or_else(|| STYLE.with(|s| s.get()));
        draw(cr, style, t, w.min(h) as f64 / 2.0 - 2.0);
    });
    area.add_tick_callback(|a, _| {
        if a.is_mapped() {
            a.queue_draw();
        }
        glib::ControlFlow::Continue
    });
    area
}

pub fn new(size: i32) -> gtk::DrawingArea {
    new_with(size, None)
}

use gtk::glib;

#[cfg(test)]
mod tests {
    use gtk::prelude::*;
    use std::{cell::Cell, rc::Rc};

    #[test]
    fn styles_have_unique_ids() {
        let mut ids: Vec<&str> = super::STYLES.iter().map(|s| s.0).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), super::STYLES.len());
    }

    /// The owner: "can you make the fish swim forward".
    #[test]
    fn the_fish_goes_where_its_nose_points() {
        for i in 0..40 {
            let t = i as f64 * 0.13;
            let nose = |t: f64| super::fish_line(t, 0.0, 1.0);
            let tail = super::fish_line(t, 1.0, 1.0);
            let (n, m) = (nose(t), nose(t + 0.02));
            let going = (m.0 - n.0, m.1 - n.1);
            let facing = (n.0 - tail.0, n.1 - tail.1);
            assert!(going.0 * facing.0 + going.1 * facing.1 > 0.0, "t={t}");
        }
    }

    /// Frames to look at: BIBLE_FRAMES=<folder>, one strip a style.
    #[test]
    fn frames_to_look_at() {
        let Ok(dir) = std::env::var("BIBLE_FRAMES") else { return };
        super::set_accent("#3584e4");
        for style in 0..super::STYLES.len() {
            for f in 0..125 {
                let surf = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, 150, 150).unwrap();
                let cr = gtk::cairo::Context::new(&surf).unwrap();
                cr.set_source_rgb(0.235, 0.235, 0.235);
                let _ = cr.paint();
                cr.translate(75.0, 75.0);
                super::draw(&cr, style, f as f64 / 25.0, 62.0);
                drop(cr);
                let mut out = std::fs::File::create(format!("{dir}/{style}-{f:03}.png")).unwrap();
                surf.write_to_png(&mut out).unwrap();
            }
        }
    }

    #[test]
    fn every_style_draws() {
        let surf = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, 64, 64).unwrap();
        for style in 0..super::STYLES.len() {
            let cr = gtk::cairo::Context::new(&surf).unwrap();
            cr.translate(32.0, 32.0);
            for t in [0.0, 0.7, 1.9, 5.3] {
                super::draw(&cr, style, t, 30.0);
            }
        }
        // something was painted
        surf.flush();
        drop(surf);
    }

    /// The owner: "a line would be good too, right now it's the logo spinner
    /// but that can seem stuck".
    #[test]
    fn a_download_has_a_line_that_moves_and_then_fills() {
        crate::testutil::gtk_test(|| {
            let far = Rc::new(Cell::new((0u64, 0u64)));
            let f = far.clone();
            let bar = super::line(move || Some(f.get()));
            let win = gtk::Window::builder().child(&bar).build();
            win.present();
            let wait = || {
                for _ in 0..20 {
                    crate::testutil::pump();
                    std::thread::sleep(std::time::Duration::from_millis(15));
                }
            };
            wait();
            assert_eq!(bar.fraction(), 0.0, "to and fro until the size is known");
            far.set((3, 4));
            wait();
            assert_eq!(bar.fraction(), 0.75);
            // more than was promised isn't more than full
            far.set((9, 4));
            wait();
            assert_eq!(bar.fraction(), 1.0);
        });
    }
}
