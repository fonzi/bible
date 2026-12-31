//! Reading plans: choose one, then tick off each day.

use crate::i18n::{t, with};
use crate::ctx::{page, Ctx, Section};
use adw::prelude::*;
use bible_core::plans::{self, PlanState, PLANS};
use bible_core::Ref;
use gtk::glib;
use std::rc::Rc;

pub struct PlansView {
    ctx: Rc<Ctx>,
    root: adw::ToolbarView,
    body: gtk::Box,
    scroll: gtk::ScrolledWindow,
    me: std::cell::RefCell<std::rc::Weak<PlansView>>,
}

pub fn today() -> chrono::NaiveDate {
    crate::clock::today()
}

/// Start a plan today, replacing any other.
pub fn start(ctx: &Ctx, id: &str) {
    ctx.config.borrow_mut().plan = Some(PlanState {
        id: id.to_string(),
        start: today().format("%Y-%m-%d").to_string(),
        done: vec![],
    });
    ctx.save_config();
    ctx.refresh_all();
}

/// "Day 3 of 30 · 2 done · on track"
fn how_far(st: &plans::PlanState, now: chrono::NaiveDate, n: usize) -> String {
    let (done, behind) = (st.done.len(), st.behind(now, n));
    if done >= n {
        return t("Finished. Well done!");
    }
    let day = st.today(now, n) + 1;
    let (day, n, done, behind_by) = (day.to_string(), n.to_string(), done.to_string(), behind.to_string());
    let put = [("day", day.as_str()), ("n", &n), ("done", &done), ("behind", &behind_by)];
    if behind > 0 {
        let s = if behind == 1 { "Day {day} of {n} · {done} done · 1 day behind, no rush" } else { "Day {day} of {n} · {done} done · {behind} days behind, no rush" };
        with(s, &put)
    } else {
        with("Day {day} of {n} · {done} done · on track", &put)
    }
}

/// Mark a day finished or not.
fn set_done(ctx: &Ctx, day: usize, done: bool) {
    ctx.config.borrow_mut().set_plan_day(day, done);
    ctx.save_config();
}

impl PlansView {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<PlansView> {
        let body = gtk::Box::new(gtk::Orientation::Vertical, 18);
        let clamp = adw::Clamp::builder().maximum_size(760).child(&body).build();
        clamp.set_margin_top(24);
        clamp.set_margin_bottom(32);
        clamp.set_margin_start(18);
        clamp.set_margin_end(18);
        let scroll = gtk::ScrolledWindow::builder()
            .child(&clamp)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build();
        let (root, _) = page(ctx, "Reading plans", "", &scroll);
        let v = Rc::new(PlansView {
            ctx: ctx.clone(),
            root,
            body,
            scroll,
            me: Default::default(),
        });
        *v.me.borrow_mut() = Rc::downgrade(&v);
        v.refresh();
        v
    }

    fn render(&self) {
        while let Some(c) = self.body.first_child() {
            self.body.remove(&c);
        }
        let state = self.ctx.config.borrow().plan.clone();
        let active = state
            .as_ref()
            .and_then(|s| plans::plan(&s.id).map(|p| (s.clone(), p)));
        if let Some((st, plan)) = active {
            let days = plans::days(plan.id);
            let n = days.len();
            let now = today();
            let done = st.done.len();
            let g = adw::PreferencesGroup::new();
            g.set_title(plan.title);
            let status = how_far(&st, now, n);
            g.set_description(Some(&status));
            let stop = gtk::Button::with_label(crate::i18n::t("Stop plan").as_str());
            stop.add_css_class("flat");
            let ctx = self.ctx.clone();
            let asked = std::cell::Cell::new(false);
            stop.connect_clicked(move |b| {
                if !asked.replace(true) {
                    b.set_label(crate::i18n::t("Stop and clear progress").as_str());
                    b.add_css_class("destructive-action");
                    return;
                }
                ctx.config.borrow_mut().plan = None;
                ctx.save_config();
                ctx.refresh_all();
            });
            g.set_header_suffix(Some(&stop));
            let bar = gtk::ProgressBar::new();
            bar.set_fraction(done as f64 / n.max(1) as f64);
            bar.set_margin_bottom(6);
            g.add(&bar);
            let start = st.start_date().unwrap_or(now);
            let next = st.next(n);
            let mut next_row: Option<adw::ActionRow> = None;
            for (i, day) in days.iter().enumerate() {
                let date = start + chrono::Duration::days(i as i64);
                let row = adw::ActionRow::builder()
                    .title(glib::markup_escape_text(&plans::describe(day)).as_str())
                    .subtitle(format!("{} {} · {}", crate::i18n::t("Day"), i + 1, crate::i18n::date(date, crate::i18n::Date::Short)))
                    .build();
                let check = gtk::CheckButton::new();
                check.set_active(st.done.contains(&(i as u16)));
                check.set_valign(gtk::Align::Center);
                check.set_tooltip_text(Some(crate::i18n::t("Done").as_str()));
                let ctx = self.ctx.clone();
                let (group, bar) = (g.downgrade(), bar.downgrade());
                check.connect_toggled(move |c| {
                    set_done(&ctx, i, c.is_active());
                    // the count above says so too (it stayed at 0)
                    if let (Some(g), Some(bar), Some(st)) = (group.upgrade(), bar.upgrade(), ctx.config.borrow().plan.as_ref()) {
                        g.set_description(Some(&how_far(st, now, n)));
                        bar.set_fraction(st.done.len() as f64 / n.max(1) as f64);
                    }
                    // other sections (Today) show progress too
                    let ctx = ctx.clone();
                    glib::idle_add_local_once(move || ctx.refresh_except("plans"));
                });
                row.add_prefix(&check);
                row.set_activatable_widget(None::<&gtk::Widget>);
                let read = gtk::Button::with_label(crate::i18n::t("Read").as_str());
                read.add_css_class("flat");
                read.set_valign(gtk::Align::Center);
                let first = day.first().cloned();
                let ctx = self.ctx.clone();
                read.connect_clicked(move |_| {
                    if let Some((b, c)) = &first {
                        ctx.open_ref(&Ref::new(b, *c, 0));
                    }
                });
                row.add_suffix(&read);
                if Some(i) == next {
                    row.add_css_class("plan-next");
                    next_row = Some(row.clone());
                }
                g.add(&row);
            }
            self.body.append(&g);
            // bring the next day into view
            if let Some(r) = next_row {
                let sc = self.scroll.clone();
                glib::timeout_add_local_once(std::time::Duration::from_millis(150), move || {
                    if let Some(p) =
                        r.compute_point(&sc.child().unwrap(), &gtk::graphene::Point::new(0.0, 0.0))
                    {
                        sc.vadjustment().set_value((p.y() as f64 - 160.0).max(0.0));
                    }
                });
            }
        }
        let g = adw::PreferencesGroup::new();
        g.set_title(if state.is_some() { crate::i18n::ts("Other plans") } else { crate::i18n::ts("Choose a plan") });
        g.set_description(Some(
            &t("Plans start today. Miss a day and simply carry on: your progress is kept, not judged."),
        ));
        let kept = state.as_ref().map(|s| s.done.len()).unwrap_or(0);
        let current = state.map(|s| s.id).unwrap_or_default();
        for p in PLANS.iter().filter(|p| p.id != current) {
            let n = plans::days(p.id).len();
            let row = adw::ActionRow::builder()
                .title(t(p.title))
                .subtitle(format!("{} · {n} {}", t(p.description), t("days")))
                .subtitle_lines(3)
                .build();
            let b = gtk::Button::with_label(if current.is_empty() { crate::i18n::ts("Start") } else { crate::i18n::ts("Switch") });
            b.set_valign(gtk::Align::Center);
            if current.is_empty() {
                b.add_css_class("suggested-action");
            }
            let ctx = self.ctx.clone();
            let id = p.id;
            // days already done go with the plan: asked for once more first
            let asked = std::cell::Cell::new(kept == 0);
            b.connect_clicked(move |b| {
                if !asked.replace(true) {
                    b.set_label(crate::i18n::t("Switch and clear progress").as_str());
                    b.add_css_class("destructive-action");
                    return;
                }
                start(&ctx, id)
            });
            row.add_suffix(&b);
            g.add(&row);
        }
        self.body.append(&g);
    }
}

impl Section for PlansView {
    fn id(&self) -> &'static str {
        "plans"
    }
    fn title(&self) -> &'static str { crate::i18n::ts("Reading plans") }
    fn icon(&self) -> &'static str {
        "x-office-calendar-symbolic"
    }
    fn widget(&self) -> gtk::Widget {
        self.root.clone().upcast()
    }
    fn refresh(&self) {
        self.render();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{button, descendants, gtk_test, has_text, pump};

    #[test]
    fn a_plan_is_started_ticked_off_and_stopped_in_two_steps() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            ctx.config.borrow_mut().plan = None;
            let v = PlansView::new(&ctx);
            assert_eq!(v.id(), "plans");
            assert!(!v.title().is_empty() && !v.icon().is_empty());
            assert!(has_text(v.root.upcast_ref(), "Choose a plan"));
            button(v.root.upcast_ref(), "Start").expect("a Start button").emit_clicked();
            v.refresh();
            let st = ctx.config.borrow().plan.clone().expect("a plan started today");
            assert_eq!(st.start, today().format("%Y-%m-%d").to_string());
            assert!(descendants(v.root.upcast_ref()).iter().any(|w| w.downcast_ref::<adw::PreferencesGroup>().and_then(|g| g.description()).is_some_and(|d| d.contains("on track"))));
            // the first day ticked
            let check = descendants(v.root.upcast_ref()).into_iter().find_map(|w| w.downcast::<gtk::CheckButton>().ok()).unwrap();
            check.set_active(true);
            pump();
            assert_eq!(ctx.config.borrow().plan.as_ref().unwrap().done, [0]);
            // Read opens the day's first passage
            let opened = std::rc::Rc::new(std::cell::RefCell::new(None));
            let o = opened.clone();
            ctx.set_open_ref(move |r| *o.borrow_mut() = Some(r.book.clone()));
            button(v.root.upcast_ref(), "Read").unwrap().emit_clicked();
            assert!(opened.borrow().is_some());
            // started a week ago with one day done: behind, without fuss
            ctx.config.borrow_mut().plan.as_mut().unwrap().start = (today() - chrono::Duration::days(7)).format("%Y-%m-%d").to_string();
            v.refresh();
            assert!(descendants(v.root.upcast_ref()).iter().any(|w| w.downcast_ref::<adw::PreferencesGroup>().and_then(|g| g.description()).is_some_and(|d| d.contains("days behind, no rush"))));
            // every day done
            let n = plans::days(&st.id).len();
            ctx.config.borrow_mut().plan.as_mut().unwrap().done = (0..n as u16).collect();
            v.refresh();
            assert!(descendants(v.root.upcast_ref()).iter().any(|w| w.downcast_ref::<adw::PreferencesGroup>().and_then(|g| g.description()).is_some_and(|d| d == "Finished. Well done!")));
            assert!(button(v.root.upcast_ref(), "Switch").is_some(), "other plans can be switched to");
            // stopping asks once more
            let stop = button(v.root.upcast_ref(), "Stop plan").unwrap();
            stop.emit_clicked();
            assert_eq!(stop.label().as_deref(), Some("Stop and clear progress"));
            assert!(ctx.config.borrow().plan.is_some());
            stop.emit_clicked();
            assert!(ctx.config.borrow().plan.is_none());
            ctx.save_config();
        });
    }

    /// A newcomer ticked two days, and it still said "0 done".
    #[test]
    fn a_day_ticked_is_counted_at_once() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx();
            start(&ctx, PLANS[0].id);
            let v = PlansView::new(&ctx);
            let tick = crate::testutil::descendants(v.root.upcast_ref()).into_iter().find_map(|w| w.downcast::<gtk::CheckButton>().ok()).unwrap();
            tick.set_active(true);
            let said = crate::testutil::label_texts(v.root.upcast_ref());
            assert!(said.iter().any(|t| t.contains("1 done")), "{said:?}");
        });
    }

    #[test]
    fn stopping_or_switching_asks_first_in_any_language() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx();
            start(&ctx, PLANS[0].id);
            for d in 0..40 {
                set_done(&ctx, d, true);
            }
            let v = PlansView::new(&ctx);
            let done = || ctx.config.borrow().plan.as_ref().map(|p| (p.id.clone(), p.done.len()));
            let had = done();
            let stop = crate::testutil::button(v.root.upcast_ref(), "Stop plan").unwrap();
            stop.set_label("Detener el plan");
            stop.emit_clicked();
            assert_eq!(done(), had, "asked");
            let switch = crate::testutil::button(v.root.upcast_ref(), "Switch").unwrap();
            switch.emit_clicked();
            assert_eq!(done(), had, "asked");
            assert_eq!(switch.label().as_deref(), Some("Switch and clear progress"));
            switch.emit_clicked();
            assert_eq!(done().map(|d| d.1), Some(0), "asked for twice");
            ctx.config.borrow_mut().plan = None;
        });
    }
}
