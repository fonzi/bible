//! Today: the church day and season, and a way back into reading.

use crate::ctx::{page, Ctx, Section};
use adw::prelude::*;
use crate::i18n::t;
use bible_core::churchyear::{day_info, Tradition};
use bible_core::Ref;
use bible_sword::Kind;
use chrono::Datelike;
use std::rc::Rc;
use gtk::{gio, glib};

pub struct Today {
    ctx: Rc<Ctx>,
    root: adw::ToolbarView,
    body: gtk::Box,
    title: adw::WindowTitle,
    /// narrow window: the two columns of cards become one
    narrow: std::cell::Cell<bool>,
}

/// "Sat, Jun 13"
fn short_date(d: chrono::NaiveDate) -> String {
    crate::i18n::date(d, crate::i18n::Date::Short)
}

fn card() -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 6);
    b.add_css_class("card");
    b.add_css_class("today-card");
    b
}

fn label(text: &str, classes: &[&str]) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.set_xalign(0.0);
    l.set_wrap(true);
    for c in classes {
        l.add_css_class(c);
    }
    l
}

impl Today {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<Today> {
        let body = gtk::Box::new(gtk::Orientation::Vertical, 18);
        let clamp = adw::Clamp::builder().maximum_size(1180).tightening_threshold(900).child(&body).build();
        clamp.set_margin_top(24);
        clamp.set_margin_bottom(32);
        clamp.set_margin_start(18);
        clamp.set_margin_end(18);
        let scroll = gtk::ScrolledWindow::builder()
            .child(&clamp)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build();
        let (root, hb) = page(ctx, "Today", "", &scroll);
        let title = hb
            .title_widget()
            .and_downcast::<adw::WindowTitle>()
            .unwrap();
        let t = Rc::new(Today {
            ctx: ctx.clone(),
            root,
            body,
            title,
            narrow: std::cell::Cell::new(false),
        });
        t.refresh();
        t
    }
}

impl Today {
    /// A right click on a card, or the Menu key in it, offers to hide it.
    fn hideable(&self, card: &gtk::Box, id: &str) {
        let Some(info) = crate::config::TODAY_CARDS.iter().find(|c| c.id == id) else { return };
        card.set_widget_name(&format!("today-card-{id}"));
        let g = gtk::GestureClick::builder().button(gtk::gdk::BUTTON_SECONDARY).build();
        let (ctx, c) = (self.ctx.clone(), card.downgrade());
        let offer = Rc::new(move |x: f64, y: f64| {
            let Some(card) = c.upgrade() else { return };
            let hide = gtk::Button::builder().label(crate::i18n::t("Hide This Card")).css_classes(["flat"]).build();
            hide.set_widget_name("today-hide");
            let pop = gtk::Popover::builder().child(&hide).has_arrow(false).halign(gtk::Align::Start).build();
            pop.set_parent(&card);
            pop.set_pointing_to(Some(&gtk::gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
            pop.connect_closed(|p| {
                let p = p.clone();
                gtk::glib::idle_add_local_once(move || p.unparent());
            });
            let (ctx, p) = (ctx.clone(), pop.downgrade());
            hide.connect_clicked(move |_| {
                if let Some(p) = p.upgrade() {
                    p.popdown();
                }
                // once its menu is gone: the card goes with it
                let ctx = ctx.clone();
                gtk::glib::idle_add_local_once(move || hide_card(&ctx, info));
            });
            pop.popup();
        });
        let o = offer.clone();
        g.connect_pressed(move |g, _, x, y| {
            g.set_state(gtk::EventSequenceState::Claimed);
            o(x, y);
        });
        card.add_controller(g);
        let keys = gtk::ShortcutController::new();
        let act = gtk::CallbackAction::new(move |w, _| {
            offer(24.0, w.height() as f64 / 2.0);
            gtk::glib::Propagation::Stop
        });
        keys.add_shortcut(gtk::Shortcut::new(gtk::ShortcutTrigger::parse_string("Menu|<Shift>F10"), Some(act)));
        card.add_controller(keys);
    }

    fn plan_card(&self, cfg: &crate::config::Config) -> gtk::Box {
        use bible_core::plans;
        let c = card();
        let active = cfg
            .plan
            .as_ref()
            .and_then(|s| plans::plan(&s.id).map(|p| (s.clone(), p)));
        let Some((st, plan)) = active else {
            c.append(&label(&crate::i18n::t("Reading plan"), &["caption-heading", "dim-label"]));
            c.append(&label(&crate::i18n::t("Read through the Bible with a plan"), &["title-3"]));
            c.append(&label(&crate::i18n::t("A year through the whole Bible, chronological order, the New Testament in 90 days, and more."), &[]));
            let b = gtk::Button::with_label(&crate::i18n::t("Choose a plan"));
            b.add_css_class("pill");
            b.set_halign(gtk::Align::Start);
            b.set_margin_top(6);
            let ctx = self.ctx.clone();
            b.connect_clicked(move |_| ctx.go("plans"));
            c.append(&b);
            return c;
        };
        let days = plans::days(plan.id);
        let n = days.len();
        let Some(next) = st.next(n) else {
            c.append(&label(plan.title, &["caption-heading", "dim-label"]));
            c.append(&label(&crate::i18n::t("You finished the plan!"), &["title-3"]));
            let b = gtk::Button::with_label(&crate::i18n::t("Choose another"));
            b.add_css_class("pill");
            b.set_halign(gtk::Align::Start);
            let ctx = self.ctx.clone();
            b.connect_clicked(move |_| ctx.go("plans"));
            c.append(&b);
            return c;
        };
        let now = crate::clock::today();
        let behind = st.behind(now, n);
        // today's is read: said so, instead of asking for tomorrow's
        let ahead = next > st.today(now, n);
        if ahead {
            c.append(&label(plan.title, &["caption-heading", "dim-label"]));
            c.append(&label(&crate::i18n::t("Done for today"), &["title-3"]));
        }
        c.append(&label(
            &format!("{} · day {} of {n}", plan.title, next + 1),
            &["caption-heading", "dim-label"],
        ));
        c.append(&label(&plans::describe(&days[next]), &["title-3", "serif"]));
        let bar = gtk::ProgressBar::new();
        bar.set_fraction(st.done.len() as f64 / n as f64);
        bar.set_margin_top(4);
        c.append(&bar);
        if behind > 0 {
            c.append(&label(
                &crate::i18n::with(if behind == 1 { "1 day behind. No rush, just carry on." } else { "{n} days behind. No rush, just carry on." }, &[("n", &behind.to_string())]),
                &["caption", "dim-label"],
            ));
        }
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        row.set_margin_top(6);
        // one primary action per page ("Continue reading"); this one is quieter
        let read = gtk::Button::with_label(&crate::i18n::t(if ahead { "Read Ahead" } else { "Read" }));
        read.add_css_class("pill");
        let first = days[next].first().cloned();
        let ctx = self.ctx.clone();
        read.connect_clicked(move |_| {
            if let Some((b, ch)) = &first {
                ctx.open_ref(&Ref::new(b, *ch, 0));
            }
        });
        let done = gtk::Button::with_label(&crate::i18n::t("Mark as done"));
        done.add_css_class("pill");
        let ctx = self.ctx.clone();
        done.connect_clicked(move |_| {
            ctx.config.borrow_mut().set_plan_day(next, true);
            ctx.save_config();
            ctx.refresh_all();
        });
        let all = gtk::Button::with_label(&crate::i18n::t("Whole plan"));
        all.add_css_class("pill");
        all.add_css_class("flat");
        let ctx = self.ctx.clone();
        all.connect_clicked(move |_| ctx.go("plans"));
        row.append(&read);
        if !ahead {
            row.append(&done);
        }
        row.append(&all);
        c.append(&row);
        c
    }
}

impl Today {
    /// "What's happening": when, headings, timeline events and places of a chapter.
    fn story(&self, book: &str, chapter: u16) -> Option<gtk::Box> {
        let b = gtk::Box::new(gtk::Orientation::Vertical, 4);
        b.append(&label(&crate::i18n::t("What’s happening"),
            &["caption-heading", "dim-label"],
        ));
        let mut lines = 0;
        let tl = bible_core::timeline::timeline();
        if let Some((s, e)) = tl.when(book, chapter) {
            let era = tl
                .era_at(s)
                .map(|x| format!(" · {}", t(&x.title)))
                .unwrap_or_default();
            // the years are the chapters', not the era's: the timeline has its
            // own for the Patriarchs, and the two looked like a mistake
            let of = tl
                .chapters(book, chapter)
                .map(|(a, z)| {
                    let name = bible_core::Ref::new(book, a, 0).to_string();
                    if a == z { name } else { format!("{name}–{z}") }
                })
                .map(|c| format!("{c}: "))
                .unwrap_or_default();
            b.append(&label(
                &format!("{of}{}{era}", crate::i18n::years(&bible_core::timeline::span(s, e, true))),
                &["heading"],
            ));
            lines += 1;
        }
        // section headings from the reading Bible
        if let Some(m) = self.ctx.bible() {
            let plain = crate::render::Style { red_letters: false, highlight: None, dark: false, ranges: &[], module: "" };
            let heads: Vec<String> = m
                .chapter(book, chapter)
                .into_iter()
                // (a heading comes in pieces, a word each: "A · Psalm · of")
                .flat_map(|(_, sp)| crate::render::spans_to_markup(&sp, &plain).1)
                .filter(|t| {
                    !t.is_empty()
                        && !t.to_lowercase().starts_with("chapter")
                        && !t.to_lowercase().starts_with("psalm ")
                })
                .take(4)
                .collect();
            if !heads.is_empty() {
                b.append(&label(&heads.join(" · "), &[]));
                lines += 1;
            } else if let Some(first) = {
                // (the verse beside "Pick up where you left off": the pastor
                // left at the Macedonian's call and was shown verse 1)
                let v = self.ctx.config.borrow().verse.max(1);
                m.verse_plain(book, chapter, v).filter(|t| !t.trim().is_empty()).or_else(|| m.verse_plain(book, chapter, 1))
            } {
                let t: String = first.trim().chars().take(140).collect();
                b.append(&label(
                    &format!(
                        "“{t}{}”",
                        if first.chars().count() > 140 {
                            "…"
                        } else {
                            ""
                        }
                    ),
                    &["serif"],
                ));
                lines += 1;
            }
        }
        // events on the timeline that point into this chapter
        let events: Vec<String> = tl
            .events
            .iter()
            .filter(|e| {
                e.refs.iter().any(|r| {
                    let (a, z) = r.split_once('-').unwrap_or((r, r));
                    match (
                        bible_core::refs::parse_osis(a),
                        bible_core::refs::parse_osis(z),
                    ) {
                        (Some(a), Some(z)) => {
                            a.book == book && a.chapter <= chapter && z.chapter >= chapter
                        }
                        _ => false,
                    }
                })
            })
            .map(|e| t(&e.title))
            .take(3)
            .collect();
        if !events.is_empty() {
            b.append(&label(
                &format!("{} {}", t("On the timeline:"), events.join(" · ")),
                &["dim-label"],
            ));
            lines += 1;
        }
        let places: Vec<String> = bible_core::places::places()
            .in_chapter(book, chapter)
            .iter()
            .map(|(p, _)| p.said().to_string())
            .take(5)
            .collect();
        if !places.is_empty() {
            b.append(&label(
                &format!("{} {}", t("Places:"), places.join(", ")),
                &["dim-label"],
            ));
            lines += 1;
        }
        if let Some(who) = self.who(book, chapter) {
            b.append(&who);
            lines += 1;
        }
        (lines > 0).then_some(b)
    }

    /// Who's named in the chapter, those named most first, each opening their
    /// page: the characters are met from what you read, not hunted for.
    fn who(&self, book: &str, chapter: u16) -> Option<gtk::Box> {
        let all = bible_core::people::people();
        let last = bible_core::v11n::kjv().book(book)?.verse_count(chapter);
        let mut named: std::collections::BTreeMap<usize, usize> = Default::default();
        let m = self.ctx.bible();
        for v in 1..=last {
            let text = m.as_ref().and_then(|m| m.verse_plain(book, chapter, v)).unwrap_or_default();
            for i in all.in_verse(book, chapter, v) {
                let p = &all.list[*i];
                // by name: the data puts Judah wherever the Jews or Judaea are
                if !crate::characters::called_in(p, &text) {
                    continue;
                }
                // (those with a name, and God is in nearly every one)
                if p.kind == bible_core::people::Kind::Person && !p.people && !p.unnamed() {
                    *named.entry(*i).or_default() += 1;
                }
            }
        }
        let mut named: Vec<(usize, usize)> = named.into_iter().collect();
        named.sort_by_key(|(i, n)| (std::cmp::Reverse(*n), *i));
        if named.is_empty() {
            return None;
        }
        let b = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        b.set_widget_name("today-who");
        b.set_margin_top(6);
        b.append(&label(&t("Who’s here:"), &["dim-label"]));
        for (i, _) in named.into_iter().take(3) {
            let p = &all.list[i];
            let g = gtk::Button::builder().label(&p.name).css_classes(["who-chip"]).valign(gtk::Align::Center).tooltip_text(crate::i18n::with("Who {name} is", &[("name", &crate::characters::told_apart(p))])).build();
            let c = self.ctx.clone();
            g.connect_clicked(move |_| c.open_character(i));
            b.append(&g);
        }
        Some(b)
    }

    fn passage_card(&self, now: chrono::NaiveDate, trad: Tradition) -> Option<gtk::Box> {
        let m = self.ctx.bible()?;
        let (occasion, osis) = bible_core::daily::passage(now, trad);
        let (book, chapter, v0, v1) = bible_core::daily::verses(osis)?;
        let mut text = String::new();
        let mut marked = String::new();
        for v in v0..=v1 {
            if let Some(t) = m.verse_plain(&book, chapter, v) {
                if v1 > v0 {
                    marked.push_str(&format!(
                        "<span size=\"small\" alpha=\"55%\" rise=\"3pt\">{v}</span> "
                    ));
                }
                text.push_str(t.trim());
                text.push(' ');
                marked.push_str(&gtk::glib::markup_escape_text(t.trim()));
                marked.push(' ');
            }
        }
        if text.trim().is_empty() {
            return None;
        }
        let c = card();
        c.add_css_class("passage-card");
        let name = Ref::new(&book, chapter, 0).named();
        let r = if v1 > v0 {
            format!("{name} {chapter}:{v0}–{v1}")
        } else {
            format!("{name} {chapter}:{v0}")
        };
        let kicker = match occasion {
            Some(o) => t("Passage for {}").replace("{}", &crate::i18n::church(&o)),
            None => t("Passage of the day"),
        };
        c.append(&label(&kicker, &["caption-heading", "dim-label"]));
        c.append(&label(&r, &["title-3", "serif"]));
        let body = label("", &["serif", "daily-passage"]);
        body.set_markup(marked.trim());
        body.set_selectable(true);
        c.append(&body);
        c.append(&label(&m.abbreviation(), &["caption", "dim-label"]));
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        row.set_margin_top(6);
        let open = gtk::Button::with_label(&crate::i18n::t("Read in context"));
        open.add_css_class("pill");
        let ctx = self.ctx.clone();
        let rf = Ref::new(&book, chapter, v0);
        open.connect_clicked(move |_| ctx.open_ref(&rf));
        let copy = gtk::Button::with_label(&crate::i18n::t("Copy"));
        copy.add_css_class("pill");
        copy.add_css_class("flat");
        let t = format!("{} — {r} ({})", text.trim(), m.abbreviation());
        let ctx = self.ctx.clone();
        copy.connect_clicked(move |b| {
            b.clipboard().set_text(&t);
            ctx.toast(&crate::i18n::t("Passage copied"));
        });
        row.append(&open);
        row.append(&copy);
        c.append(&row);
        Some(c)
    }

    fn fasting_card(&self, now: chrono::NaiveDate, trad: Tradition) -> gtk::Box {
        use bible_core::fasting::{self, Kind as F};
        let c = card();
        c.append(&label(
            &format!("{} · {}", t("Fasting"), t(&format!("{} practice", fasting::family(trad)))),
            &["caption-heading", "dim-label"],
        ));
        match fasting::fast_day(now, trad) {
            Some(f) => {
                let kind = match f.kind {
                    F::Strict => t("Strict fast"),
                    F::Fast => t("Fast day"),
                    F::Abstinence => t("Abstinence"),
                    F::FastFree => t("No fasting"),
                };
                c.append(&label(&format!("{} · {kind}", f.title), &["title-3"]));
                c.append(&label(&f.detail, &[]));
            }
            None => {
                c.append(&label(&crate::i18n::t("No fast today"), &["title-3"]));
            }
        }
        // the next fast day, for planning
        let current = fasting::fast_day(now, trad).map(|f| f.title);
        let next = (1..=60)
            .map(|k| now + chrono::Duration::days(k))
            .find_map(|d| {
                fasting::fast_day(d, trad)
                    .filter(|f| f.kind != F::FastFree && Some(&f.title) != current.as_ref())
                    .map(|f| (d, f))
            });
        if let Some((d, f)) = next {
            c.append(&label(
                &format!("{} {} · {}", t("Next:"), t(&f.title), short_date(d)),
                &["dim-label"],
            ));
        }
        let b = gtk::Button::with_label(&crate::i18n::t("This month"));
        b.add_css_class("pill");
        b.set_halign(gtk::Align::Start);
        b.set_margin_top(6);
        let ctx = self.ctx.clone();
        b.connect_clicked(move |_| ctx.go("fasting"));
        c.append(&b);
        c
    }

    fn history_card(&self, now: chrono::NaiveDate) -> gtk::Box {
        let c = card();
        let (exact, events) = bible_core::onthisday::for_date(now);
        if events.is_empty() {
            c.append(&label(&crate::i18n::t("Today in church history"),
                &["caption-heading", "dim-label"],
            ));
            c.append(&label(&crate::i18n::t("Nothing recorded for this week yet."),
                &["dim-label"],
            ));
            return c;
        }
        let when = if exact {
            t("Today in church history")
        } else {
            let e = &events[0];
            format!(
                "{} · {}",
                t("Coming up in church history"),
                chrono::NaiveDate::from_ymd_opt(now.year_ce().1 as i32, e.month, e.day)
                    .map(short_date)
                    .unwrap_or_default()
            )
        };
        c.append(&label(&when, &["caption-heading", "dim-label"]));
        for e in events {
            let y = if e.year < 1000 {
                format!("AD {}", e.year)
            } else {
                e.year.to_string()
            };
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            let yl = label(&y, &["title-3", "numeric"]);
            yl.set_width_chars(6);
            yl.set_valign(gtk::Align::Start);
            row.append(&yl);
            let t = label(e.text, &[]);
            t.set_hexpand(true);
            row.append(&t);
            // the article about it: saved for offline, or on Wikipedia
            let wiki = gtk::Button::with_label(&crate::i18n::t("Read"));
            wiki.set_widget_name("history-read");
            wiki.add_css_class("flat");
            wiki.set_valign(gtk::Align::Start);
            wiki.set_tooltip_text(Some(&crate::i18n::t("Read about this, from Wikipedia")));
            let q = e.text.trim_end_matches('.').to_string();
            let saved = crate::history::load().remove(&crate::history::key(e.month, e.day, e.year));
            let web = self.ctx.clone();
            wiki.connect_clicked(move |b| {
                let win = b.root().and_downcast::<gtk::Window>();
                let online = |title: Option<&str>| match title {
                    Some(t) => format!("https://en.wikipedia.org/wiki/{}", urlencoding::encode(&t.replace(' ', "_"))),
                    None => format!("https://en.wikipedia.org/w/index.php?search={}", urlencoding::encode(&q)),
                };
                match &saved {
                    Some(a) => {
                        let d = adw::AlertDialog::new(Some(&a.title), Some(&a.extract));
                        d.set_body(&format!(
                            "{}\n\n{}",
                            a.extract,
                            crate::i18n::t("From Wikipedia (CC BY-SA 4.0): the article its search finds closest to this event.")
                        ));
                        d.add_response("close", &crate::i18n::t("Close"));
                        d.add_response("full", &crate::i18n::t("Read the full article"));
                        d.set_default_response(Some("close"));
                        let url = online(Some(&a.title));
                        let web2 = web.clone();
                        d.connect_response(None, move |_, r| {
                            if r == "full" {
                                web2.open_web(&url);
                            }
                        });
                        d.present(win.as_ref());
                    }
                    None => {
                        web.open_web(&online(None));
                    }
                }
            });
            row.append(&wiki);
            c.append(&row);
        }
        let b = gtk::Button::with_label(&crate::i18n::t("Open the timeline"));
        b.add_css_class("pill");
        b.add_css_class("flat");
        b.set_halign(gtk::Align::Start);
        b.set_margin_top(6);
        let ctx = self.ctx.clone();
        b.connect_clicked(move |_| ctx.go("timeline"));
        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        buttons.append(&b);
        if !crate::history::is_downloaded() {
            let save = gtk::Button::with_label(&crate::i18n::t("Save articles for offline"));
            save.add_css_class("pill");
            save.add_css_class("flat");
            save.set_margin_top(6);
            save.set_tooltip_text(Some(&crate::i18n::t("Download a short Wikipedia article for each church history event")));
            let ctx = self.ctx.clone();
            save.connect_clicked(move |b| {
                b.set_sensitive(false);
                b.set_label(&crate::i18n::t("Saving…"));
                let (tx, rx) = std::sync::mpsc::channel::<(usize, usize)>();
                let bp = b.clone();
                let tick = glib::timeout_add_local(std::time::Duration::from_millis(200), move || {
                    while let Ok((d, t)) = rx.try_recv() {
                        bp.set_label(&format!("{} {d}/{t}", crate::i18n::t("Saving…")));
                    }
                    glib::ControlFlow::Continue
                });
                let ctx = ctx.clone();
                let b = b.clone();
                glib::spawn_future_local(async move {
                    let res = gio::spawn_blocking(move || {
                        crate::jobs::run("history", &crate::i18n::t("Church history, for offline"), crate::article::ICON, None, || {
                            crate::history::download(&mut |d, t| {
                                crate::jobs::parts(d as u64, t as u64);
                                let _ = tx.send((d, t));
                            })
                        })
                    })
                    .await;
                    tick.remove();
                    match res {
                        Ok(Ok(n)) => {
                            b.set_visible(false);
                            ctx.toast(&format!("{} {n}", crate::i18n::t("Articles saved:")));
                            ctx.refresh_one("today");
                        }
                        Ok(Err(e)) => {
                            b.set_label(&crate::i18n::t("Try again"));
                            b.set_sensitive(true);
                            ctx.toast_download_failed(&e);
                        }
                        Err(_) => {
                            b.set_label(&crate::i18n::t("Try again"));
                            b.set_sensitive(true);
                        }
                    }
                });
            });
            // long in another language, it's cut short: it never makes the page
            // wider than its window
            if let Some(l) = save.child().and_downcast::<gtk::Label>() {
                l.set_ellipsize(gtk::pango::EllipsizeMode::End);
            }
            buttons.append(&save);
        }
        c.append(&buttons);
        c
    }
}

/// Switch a card off, with the way back.
fn hide_card(ctx: &Rc<Ctx>, info: &'static crate::config::TodayCard) {
    let set = |ctx: &Rc<Ctx>, on: bool| {
        ctx.config.borrow_mut().set_shows(info.id, on);
        ctx.save_config();
        ctx.prefs_stale.set(true);
        ctx.refresh_one("today");
    };
    set(ctx, false);
    let c = ctx.clone();
    ctx.toast_action(&format!("{} {}", crate::i18n::t(info.name), crate::i18n::t("hidden")), &crate::i18n::t("Undo"), move || set(&c, true));
}

impl Section for Today {
    fn id(&self) -> &'static str {
        "today"
    }
    fn set_narrow(&self, on: bool) {
        self.narrow.set(on);
        // the cards' columns, stacked into one when narrow
        let mut c = self.body.first_child();
        while let Some(w) = c {
            if w.has_css_class("today-tiles") {
                if let Ok(b) = w.clone().downcast::<gtk::Box>() {
                    b.set_orientation(if on { gtk::Orientation::Vertical } else { gtk::Orientation::Horizontal });
                }
            }
            c = w.next_sibling();
        }
    }
    fn title(&self) -> &'static str {
        "Today"
    }
    fn icon(&self) -> &'static str {
        "weather-clear-symbolic"
    }
    fn widget(&self) -> gtk::Widget {
        self.root.clone().upcast()
    }
    fn shown(&self) {
        self.refresh();
    }
    fn refresh(&self) {
        while let Some(c) = self.body.first_child() {
            self.body.remove(&c);
        }
        let now = crate::clock::today();
        self.title
            .set_subtitle(&crate::i18n::date(now, crate::i18n::Date::Whole));
        let cfg = self.ctx.config.borrow().clone();
        let trad = Tradition::from_name(&cfg.tradition);
        let d = day_info(now, trad);

        // church day
        let c = card();
        c.add_css_class("season-card");
        // the liturgical colour as a slim edge down the card, named in words too
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 16);
        let sw = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        sw.add_css_class("season-swatch");
        sw.add_css_class(&format!("season-{}", d.colour.name()));
        sw.set_valign(gtk::Align::Fill);
        let txt = gtk::Box::new(gtk::Orientation::Vertical, 2);
        txt.append(&label(
            &format!("{} · {} {}", crate::i18n::church(&d.season), t("colour of the day:"), t(d.colour.name())),
            &["caption-heading", "dim-label"],
        ));
        txt.append(&label(&crate::i18n::church(&d.title), &["title-2", "serif"]));
        if !d.upcoming.is_empty() {
            let up: Vec<String> = d
                .upcoming
                .iter()
                .map(|(n, dt)| format!("{}, {}", crate::i18n::church(n), short_date(*dt)))
                .collect();
            txt.append(&label(
                &format!("{} {}", t("Coming up:"), up.join(" · ")),
                &["dim-label"],
            ));
        }
        txt.append(&label(
            &t("{} calendar · change it in Preferences").replace("{}", &t(trad.name())),
            &["caption", "dim-label"],
        ));
        row.append(&sw);
        row.append(&txt);
        c.append(&row);
        if cfg.shows("year") {
            self.hideable(&c, "year");
            self.body.append(&c);
        }

        // continue reading
        let lib = self.ctx.lib();
        let bibles = lib.of_kind(Kind::Bible);
        let c = card();
        if bibles.is_empty() {
            c.append(&label(&crate::i18n::t("Get started"), &["caption-heading", "dim-label"]));
            c.append(&label(&crate::i18n::t("Download a Bible"), &["title-3"]));
            c.append(&label(&crate::i18n::t("Downloads has hundreds of versions in many languages, plus commentaries and classic books. Download once, read offline."), &[]));
            let b = gtk::Button::with_label(&crate::i18n::t("Open Downloads"));
            b.add_css_class("suggested-action");
            b.add_css_class("pill");
            b.set_halign(gtk::Align::Start);
            b.set_margin_top(6);
            let ctx = self.ctx.clone();
            b.connect_clicked(move |_| ctx.go("library"));
            c.append(&b);
        } else {
            let r = Ref::new(&cfg.book, cfg.chapter.max(1), cfg.verse);
            // a new install hasn't left off anywhere
            let begun = cfg.reading_begun;
            c.append(&label(&crate::i18n::t(if begun { "Pick up where you left off" } else { "Start reading" }),
                &["caption-heading", "dim-label"],
            ));
            c.append(&label(&r.to_string(), &["title-3", "serif"]));
            let notes = self.ctx.notes().load(&cfg.book, cfg.chapter.max(1));
            // (the one on the verse you left at, or the first)
            if let Some((v, n)) = notes.notes.get_key_value(&cfg.verse).or_else(|| notes.notes.iter().next()).map(|(v, n)| (v, crate::note_format::plain_words(n))) {
                let first: String = n.chars().take(90).collect();
                c.append(&label(
                    &crate::i18n::with("Your note on verse {v}: “{note}”", &[("v", &v.to_string()), ("note", &format!("{first}{}", if n.chars().count() > 90 { "…" } else { "" }))]),
                    &["dim-label"],
                ));
            } else if let Some(n) = notes.all().into_iter().find(|n| n.about.covers(cfg.verse.max(1))) {
                // (on the passage or the chapter you left it at)
                let words = crate::note_format::plain_words(&n.text);
                let first: String = words.chars().take(90).collect();
                let place = crate::note_about::name(&cfg.book, cfg.chapter.max(1), n.about);
                c.append(&label(
                    &crate::i18n::with("Your note on {place}: “{note}”", &[("place", &place), ("note", &format!("{first}{}", if words.chars().count() > 90 { "…" } else { "" }))]),
                    &["dim-label"],
                ));
            }
            let b = gtk::Button::with_label(&crate::i18n::t(if begun { "Continue reading" } else { "Open the Bible" }));
            b.add_css_class("suggested-action");
            b.add_css_class("pill");
            b.set_halign(gtk::Align::Start);
            b.set_margin_top(6);
            let ctx = self.ctx.clone();
            b.connect_clicked(move |_| {
                // left a moment ago: the page is still where you were
                let still = ctx.reader_seen.get();
                if still {
                    ctx.go("bible");
                } else {
                    ctx.open_ref(&r);
                }
            });
            c.append(&b);
            if let Some((name, r)) = crate::sync::further(&cfg) {
                let b = gtk::Button::with_label(&crate::i18n::with("{place} · on {computer}", &[("place", &r.to_string()), ("computer", &name)]));
                b.set_tooltip_text(Some(&t("Where you were reading on your other computer")));
                b.set_widget_name("other-place");
                b.add_css_class("flat");
                b.set_halign(gtk::Align::Start);
                let ctx = self.ctx.clone();
                b.connect_clicked(move |_| {
                    ctx.open_ref(&r);
                });
                c.append(&b);
            }
            let story = cfg.shows("happening").then(|| self.story(&cfg.book, cfg.chapter.max(1))).flatten();
            if let Some(s) = &story {
                self.hideable(s, "happening");
            }
            if !cfg.shows("reading") {
                // only what's happening there, if that's wanted
                while let Some(w) = c.first_child() {
                    c.remove(&w);
                }
                if let Some(s) = &story {
                    c.append(s);
                }
            } else if let Some(story) = story {
                let row = gtk::Box::new(gtk::Orientation::Horizontal, 24);
                let left = gtk::Box::new(gtk::Orientation::Vertical, 4);
                while let Some(w) = c.first_child() {
                    c.remove(&w);
                    left.append(&w);
                }
                self.hideable(&left, "reading");
                left.set_hexpand(true);
                story.set_hexpand(true);
                story.set_size_request(240, -1); // a short one was squeezed to a word a line
                row.append(&left);
                row.append(&gtk::Separator::new(gtk::Orientation::Vertical));
                row.append(&story);
                row.set_homogeneous(false);
                c.append(&row);
            } else {
                self.hideable(&c, "reading");
            }
        }
        if c.first_child().is_some() {
            self.body.append(&c);
        }

        // everything else is tiled in two masonry columns, each card going
        // to the shorter column, so the day fits on about one screen
        let cols = gtk::Box::new(if self.narrow.get() { gtk::Orientation::Vertical } else { gtk::Orientation::Horizontal }, 18);
        cols.set_homogeneous(true);
        cols.add_css_class("today-tiles");
        let col = [
            gtk::Box::new(gtk::Orientation::Vertical, 18),
            gtk::Box::new(gtk::Orientation::Vertical, 18),
        ];
        for c in &col {
            c.set_valign(gtk::Align::Start);
            cols.append(c);
        }
        let pending: std::cell::RefCell<Vec<gtk::Box>> = Default::default();
        let tile = |w: &gtk::Box, id: &str| {
            self.hideable(w, id);
            pending.borrow_mut().push(w.clone());
        };

        // the passage of the day, built in
        if cfg.daily_passage && !bibles.is_empty() {
            if let Some(card) = self.passage_card(now, trad) {
                tile(&card, "passage");
            }
        }

        // reading plan
        if !bibles.is_empty() && cfg.shows("plan") {
            tile(&self.plan_card(&cfg), "plan");
        }

        // devotional
        let devs = lib.of_kind(Kind::Devotional);
        if cfg.shows("devotional") {
            let c = card();
            match devs
                .iter()
                .find(|m| m.name == cfg.devotional)
                .or(devs.first())
            {
                Some(m) => {
                    c.append(&label(
                        &format!("{} · {}", t("Devotional"), m.description()),
                        &["caption-heading", "dim-label"],
                    ));
                    c.append(&label(
                        &crate::i18n::date(now, crate::i18n::Date::MonthDay),
                        &["title-3", "serif"],
                    ));
                    let key = now.format("%m.%d").to_string();
                    if let Some((_, raw)) = m.ld().and_then(|ld| ld.get(&key)) {
                        let plain = bible_sword::markup::plain(m.source_type(), &raw);
                        let first: String = plain.chars().take(160).collect();
                        c.append(&label(
                            &format!(
                                "{first}{}",
                                if plain.chars().count() > 160 {
                                    "…"
                                } else {
                                    ""
                                }
                            ),
                            &["dim-label"],
                        ));
                    }
                    let b = gtk::Button::with_label(&crate::i18n::t("Read today’s entry"));
                    b.add_css_class("pill");
                    b.set_halign(gtk::Align::Start);
                    b.set_margin_top(6);
                    let ctx = self.ctx.clone();
                    let name = m.name.clone();
                    b.connect_clicked(move |_| ctx.open_book(&name, Some("today")));
                    c.append(&b);
                }
                None => {
                    // nothing installed: one quiet line, not a full card
                    c.add_css_class("compact-card");
                    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
                    let picked = &cfg.devotional_wanted;
                    let l = if picked.is_empty() {
                        label(&crate::i18n::t("Add a daily devotional: Spurgeon’s Morning and Evening, Daily Light and others are free."), &["dim-label"])
                    } else {
                        label(&format!("{picked}: {}", crate::i18n::t("you picked it for each day, and it hasn’t been downloaded yet.")), &["dim-label"])
                    };
                    l.set_hexpand(true);
                    row.append(&l);
                    let b = gtk::Button::with_label(&crate::i18n::t(if picked.is_empty() { "Browse" } else { "Get It" }));
                    b.set_widget_name("today-devotional-get");
                    b.add_css_class("flat");
                    b.set_valign(gtk::Align::Center);
                    let ctx = self.ctx.clone();
                    b.connect_clicked(move |_| ctx.open_downloads(Kind::Devotional));
                    row.append(&b);
                    c.append(&row);
                }
            }
            tile(&c, "devotional");
        }

        // what you have
        let coms = lib.of_kind(Kind::Commentary).len();
        // fasting (opt in)
        if cfg.fasting {
            tile(&self.fasting_card(now, trad), "fasting");
        }

        // today in church history
        if cfg.shows("history") {
            tile(&self.history_card(now), "history");
        }

        // balance the columns by each card's real height at the column width
        let total = self.body.width();
        let colw = if total > 200 { (total - 18) / 2 } else { 480 };
        let mut height = [0i32; 2];
        for w in pending.take() {
            let (_, nat, _, _) = w.measure(gtk::Orientation::Vertical, colw);
            let i = if height[1] < height[0] { 1 } else { 0 };
            height[i] += nat + 18;
            col[i].append(&w);
        }
        if height != [0, 0] {
            self.body.append(&cols);
        }

        // what you have, as a quiet footer rather than a card
        let il: Vec<&str> = bible_step::Pack::all()
            .iter()
            .filter(|p| bible_step::is_installed(**p))
            .map(|p| match p {
                bible_step::Pack::GreekNt => "Greek",
                bible_step::Pack::HebrewOt => "Hebrew",
            })
            .collect();
        let foot = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        foot.set_halign(gtk::Align::Center);
        foot.set_margin_top(6);
        let summary = format!(
            "{} {} · {} {} · {} {}{}",
            bibles.len(),
            t(if bibles.len() == 1 { "Bible" } else { "Bibles" }),
            coms,
            t(if coms == 1 { "commentary" } else { "commentaries" }),
            lib.modules.len().saturating_sub(bibles.len() + coms),
            t("more"),
            if il.is_empty() { String::new() } else { format!(" · {}: {}", t("interlinear"), il.iter().map(|x| t(x)).collect::<Vec<_>>().join(" + ")) }
        );
        let l = label(&summary, &["caption", "dim-label"]);
        l.set_wrap(false);
        l.set_ellipsize(gtk::pango::EllipsizeMode::End);
        foot.append(&l);
        let b = gtk::Button::with_label(&crate::i18n::t("Downloads"));
        b.add_css_class("flat");
        b.add_css_class("caption");
        let ctx = self.ctx.clone();
        b.connect_clicked(move |_| ctx.go("library"));
        foot.append(&b);
        if cfg.shows("have") {
            self.hideable(&foot, "have");
            self.body.append(&foot);
        }
        if self.body.first_child().is_none() {
            // everything's off: say so, with the way back
            let p = adw::StatusPage::builder().title(crate::i18n::t("Nothing on Today")).description(crate::i18n::t("Every card is switched off.")).vexpand(true).build();
            p.set_widget_name("today-empty");
            let b = gtk::Button::with_label(&crate::i18n::t("Choose What Today Shows"));
            b.add_css_class("pill");
            b.set_halign(gtk::Align::Center);
            let ctx = self.ctx.clone();
            b.connect_clicked(move |_| {
                ctx.prefs_page.set(Some("today"));
                ctx.go("prefs");
            });
            p.set_child(Some(&b));
            self.body.append(&p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{button, gtk_test, has_text};
    use chrono::NaiveDate;

    fn page() -> Rc<Today> {
        Today::new(&crate::testutil::ctx())
    }

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    /// The history teacher saw two dates for the Patriarchs: the chapters'
    /// here, the whole time's on the timeline.
    #[test]
    fn the_years_say_which_chapters_they_are_for() {
        let tl = bible_core::timeline::timeline();
        assert_eq!(tl.chapters("Gen", 20), Some((12, 50)));
        assert_eq!(tl.chapters("Acts", 14), Some((13, 20)));
        gtk_test(|| {
            let t = Today::new(&crate::testutil::ctx());
            let b = t.story("Gen", 12).unwrap();
            let all = crate::testutil::label_texts(b.upcast_ref()).join("|");
            assert!(all.contains("Genesis 12–50: c. 2091–1805 BC"), "{all}");
            // John 3 begins with Nicodemus, and Judah isn't in it
            let who = t.who("John", 3).map(|b| crate::testutil::label_texts(b.upcast_ref()).join("|")).unwrap_or_default();
            assert!(who.contains("Nicodemus") && !who.contains("Judah"), "{who}");
        });
    }

    #[test]
    fn today_fills_with_cards() {
        gtk_test(|| {
            let t = page();
            t.refresh();
            assert!(t.body.first_child().is_some());
            assert!(t.title.subtitle().contains(&chrono::Local::now().format("%Y").to_string()));
        });
    }

    /// The owner: "i should be able to turn off anything from today no?"
    #[test]
    fn every_card_can_be_switched_off_and_the_page_never_is_blank() {
        gtk_test(|| {
            let t = page();
            let there = |t: &Today, id: &str| crate::testutil::find_named(t.body.upcast_ref(), &format!("today-card-{id}")).is_some();
            t.ctx.config.borrow_mut().fasting = true;
            t.refresh();
            for card in &crate::config::TODAY_CARDS {
                if !there(&t, card.id) {
                    continue; // nothing to show of it without books
                }
                hide_card(&t.ctx, card);
                t.refresh();
                assert!(!there(&t, card.id), "{} goes", card.id);
                assert!(!t.ctx.config.borrow().shows(card.id));
                t.ctx.config.borrow_mut().set_shows(card.id, true);
                t.refresh();
                assert!(there(&t, card.id), "{} comes back", card.id);
            }
            for card in &crate::config::TODAY_CARDS {
                t.ctx.config.borrow_mut().set_shows(card.id, false);
            }
            t.refresh();
            let left = crate::testutil::descendants(t.body.upcast_ref()).into_iter().filter(|w| w.widget_name().starts_with("today-card-")).count();
            assert_eq!(left, 0);
            // with no Bible there's still the way to one
            assert!(crate::testutil::find_named(t.body.upcast_ref(), "today-empty").is_some() || has_text(t.body.upcast_ref(), "Download a Bible"));
        });
    }

    /// "Can't see": picked in setup with no internet, it was offered again as
    /// if she'd never said.
    #[test]
    fn a_devotional_picked_but_not_here_is_remembered() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            if !ctx.lib().of_kind(Kind::Devotional).is_empty() {
                return;
            }
            ctx.config.borrow_mut().devotional_wanted = "Morning and Evening".into();
            let t = Today::new(&ctx);
            t.refresh();
            let said = crate::testutil::label_texts(t.root.upcast_ref()).join("|");
            assert!(said.contains("Morning and Evening: you picked it") && !said.contains("Add a daily"), "{said}");
        });
    }

    #[test]
    fn a_psalms_title_is_read_whole() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let t = Today::new(&ctx);
            let Some(story) = t.story("Ps", 23) else { return };
            let said = crate::testutil::label_texts(story.upcast_ref()).join("|");
            assert!(!said.contains("A · Psalm") && !said.contains("Psalm · of"), "{said}");
        });
    }

    #[test]
    fn without_a_plan_today_offers_one() {
        gtk_test(|| {
            let t = page();
            let mut cfg = t.ctx.config.borrow().clone();
            cfg.plan = None;
            let card = t.plan_card(&cfg);
            assert!(button(card.upcast_ref(), "Choose a plan").is_some());
        });
    }

    #[test]
    fn with_a_plan_today_shows_the_next_reading() {
        gtk_test(|| {
            let t = page();
            let mut cfg = t.ctx.config.borrow().clone();
            let id = bible_core::plans::PLANS[0].id.to_string();
            cfg.plan = Some(bible_core::plans::PlanState { id, start: chrono::Local::now().format("%Y-%m-%d").to_string(), done: vec![] });
            *t.ctx.config.borrow_mut() = cfg.clone();
            let card = t.plan_card(&cfg);
            let done = button(card.upcast_ref(), "Mark as done").expect("a Mark as done button");
            done.emit_clicked();
            assert!(!t.ctx.config.borrow().plan.as_ref().unwrap().done.is_empty(), "the day is marked");
        });
    }

    #[test]
    fn the_passage_card_has_a_reference_and_actions() {
        gtk_test(|| {
            let t = page();
            if t.ctx.bible().is_none() {
                return;
            }
            for d in [date(2026, 12, 25), date(2026, 4, 3), date(2026, 7, 14)] {
                let card = t.passage_card(d, Tradition::Western).expect("a passage of the day");
                assert!(button(card.upcast_ref(), "Read in context").is_some(), "{d}");
            }
        });
    }

    #[test]
    fn fasting_and_church_history_cards_build_for_any_day() {
        gtk_test(|| {
            let t = page();
            for trad in [Tradition::Western, Tradition::Orthodox] {
                for d in [date(2026, 2, 18), date(2026, 4, 10), date(2026, 12, 3)] {
                    let _ = t.fasting_card(d, trad);
                    let h = t.history_card(d);
                    assert!(has_text(h.upcast_ref(), "church history") || h.first_child().is_some());
                }
            }
        });
    }

    #[test]
    fn a_chapter_with_a_date_tells_its_story() {
        gtk_test(|| {
            let t = page();
            let s = t.story("John", 1).expect("John has a date on the timeline");
            assert!(has_text(s.upcast_ref(), "AD"), "the date shows");
        });
    }

    #[test]
    fn a_plan_behind_or_finished_says_so_kindly() {
        gtk_test(|| {
            let t = page();
            let mut cfg = t.ctx.config.borrow().clone();
            let id = bible_core::plans::PLANS[0].id;
            let n = bible_core::plans::days(id).len();
            let week_ago = (chrono::Local::now() - chrono::Duration::days(7)).format("%Y-%m-%d").to_string();
            cfg.plan = Some(bible_core::plans::PlanState { id: id.to_string(), start: week_ago.clone(), done: vec![0] });
            let card = t.plan_card(&cfg);
            assert!(crate::testutil::has_text(card.upcast_ref(), "behind"), "behind, with no fuss");
            let opened = std::rc::Rc::new(std::cell::RefCell::new(false));
            let o = opened.clone();
            t.ctx.set_open_ref(move |_| *o.borrow_mut() = true);
            if let Some(b) = button(card.upcast_ref(), "Read") {
                b.emit_clicked();
                assert!(*opened.borrow());
            }
            cfg.plan = Some(bible_core::plans::PlanState { id: id.to_string(), start: week_ago, done: (0..n as u16).collect() });
            let card = t.plan_card(&cfg);
            assert!(crate::testutil::has_text(card.upcast_ref(), "You finished the plan!"));
            assert!(button(card.upcast_ref(), "Choose another").is_some());
        });
    }
}
