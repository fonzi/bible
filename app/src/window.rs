//! The main window: sidebar of sections on the left, the active section on the right.

use crate::ctx::{Ctx, Section};
use crate::{
    about, bookmarks, books, children, crossrefs, fathers, fasting, library, notes_view, plans, prefs, reader, search, studies_view,
    timeline, today, versemap, wordstudy, journey, atlas,
};
use adw::prelude::*;
use gtk::gdk;
use std::rc::Rc;


fn sidebar_row(s: &dyn Section) -> gtk::ListBoxRow {
    let b = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    b.append(&gtk::Image::from_icon_name(s.icon()));
    let l = gtk::Label::new(Some(&crate::i18n::t(s.title())));
    l.set_xalign(0.0);
    b.append(&l);
    let row = gtk::ListBoxRow::new();
    row.set_child(Some(&b));
    row.set_widget_name(&format!("side-{}", s.id()));
    row
}

/// Below this width the pages switch to their narrow layout.
pub(crate) const NARROW_SP: i32 = 720;

/// The main menu, in the sidebar's header as GNOME apps have it.
pub(crate) fn main_menu() -> gtk::gio::Menu {
    let menu = gtk::gio::Menu::new();
    let s = gtk::gio::Menu::new();
    s.append(Some(&crate::i18n::t("Preferences")), Some("app.preferences"));
    s.append(Some(&crate::i18n::t("Keyboard Shortcuts")), Some("app.shortcuts"));
    s.append(Some(&crate::i18n::t("Guide Me")), Some("app.guide"));
    s.append(Some(&crate::i18n::t("About Bible")), Some("app.about"));
    menu.append_section(None, &s);
    menu
}

fn main_menu_button() -> gtk::MenuButton {
    let b = gtk::MenuButton::builder()
        .icon_name("open-menu-symbolic")
        .menu_model(&main_menu())
        .primary(true)
        .tooltip_text(crate::i18n::t("Main Menu").as_str())
        .build();
    crate::ctx::name_menu_items(&b);
    b
}

/// Every shortcut, as (section, what it does, accelerator). The shortcuts
/// window lists these; the app's actions and key handlers do them.
pub(crate) const SHORTCUTS: &[(&str, &str, &str)] = &[
    ("General", "Find in the chapter, or Search from another page", "<Control>f"),
    ("General", "Preferences", "<Control>comma"),
    ("General", "Keyboard shortcuts", "<Control>question"),
    ("General", "Show or hide the sidebar", "F9"),
    ("General", "Between the sidebar, the page and the side panel", "F6"),
    ("General", "Go to a page in the sidebar (Today, Bible, …)", "<Alt>1 <Alt>2 <Alt>3"),
    ("General", "Quit", "<Control>q"),
    ("Reading", "Larger text", "<Control>plus"),
    ("Reading", "Smaller text", "<Control>minus"),
    ("Reading", "Text size back to normal", "<Control>0"),
    ("Reading", "Go to a passage", "<Control>l"),
    ("Reading", "Next and previous chapter", "<Alt>Page_Down <Alt>Page_Up"),
    ("Reading", "Verse to verse", "Down Up"),
    ("Reading", "The verse's menu", "Return Menu <Shift>F10"),
    ("Reading", "Back along the reading trail", "<Alt>Left"),
    ("Tabs", "Save this study", "<Control>s"),
    ("Tabs", "Switch study", "<Control><Shift>s"),
    ("Tabs", "New tab", "<Control>t"),
    ("Tabs", "Close tab", "<Control>w"),
    ("Tabs", "Next tab", "<Control>Tab <Control>Page_Down"),
    ("Tabs", "Previous tab", "<Control><Shift>Tab <Control>Page_Up"),
    ("Presentation", "Next verse", "Right"),
    ("Presentation", "Previous verse", "Left"),
    ("Presentation", "First and last verse", "Home End"),
    ("Presentation", "Leave", "Escape"),
];

/// 1 to 9 from a number key (or the keypad's).
fn digit(key: gdk::Key) -> Option<usize> {
    let c = key.to_unicode()?;
    let n = c.to_digit(10)? as usize;
    (1..=9).contains(&n).then_some(n)
}

/// The pages in the sidebar, in order.
pub(crate) fn sidebar_ids(c: &Ctx) -> Vec<&'static str> {
    c.sections.borrow().iter().filter(|s| s.in_sidebar()).map(|s| s.id()).collect()
}

/// The Bible's side panel, if it's open.
fn side_panel(c: &Ctx) -> Option<gtk::Widget> {
    let stack = c.stack.get().filter(|s| s.visible_child_name().as_deref() == Some("bible"))?;
    let split = crate::ctx::find_type::<adw::OverlaySplitView>(&stack.visible_child()?)?;
    split.sidebar().filter(|_| split.shows_sidebar())
}

/// The keyboard is in the side panel, and not in a menu opened there.
pub(crate) fn in_panel(c: &Ctx) -> bool {
    let (Some(panel), Some(f)) = (side_panel(c), c.window.get().and_then(gtk::prelude::GtkWindowExt::focus)) else { return false };
    f.is_ancestor(&panel) && f.ancestor(gtk::Popover::static_type()).is_none()
}

/// After going to a page by its number: into the text of the Bible, or else
/// on the page's entry in the sidebar, which says where you are.
pub(crate) fn arrive(c: &Rc<Ctx>) {
    let c = c.clone();
    gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(60), move || {
        let (Some(list), Some(stack)) = (c.sidebar.get(), c.stack.get()) else { return };
        if stack.visible_child_name().as_deref() == Some("bible") && c.focus_text() {
            return;
        }
        match list.selected_row().filter(|r| r.is_mapped()) {
            Some(r) => {
                r.grab_focus();
            }
            None => {
                if let Some(page) = stack.visible_child() {
                    page.child_focus(gtk::DirectionType::TabForward);
                }
            }
        }
    });
}

/// F6: the focus goes from the sidebar to the page, on to the Bible's side
/// panel if it's open, and round again; Shift+F6 goes the other way.
pub(crate) fn next_region(c: &Ctx, back: bool) {
    let (Some(list), Some(stack), Some(win)) = (c.sidebar.get(), c.stack.get(), c.window.get()) else { return };
    c.sent.set(c.sent.get() + 1);
    let focus = gtk::prelude::GtkWindowExt::focus(win);
    let within = |w: &gtk::Widget| focus.as_ref().is_some_and(|f| f == w || f.is_ancestor(w));
    let on_bible = stack.visible_child_name().as_deref() == Some("bible");
    let panel = side_panel(c);
    let count = if panel.is_some() { 3 } else { 2 };
    let at = if within(list.upcast_ref()) {
        0
    } else if panel.as_ref().is_some_and(&within) {
        2
    } else {
        1
    };
    match (at + if back { count - 1 } else { 1 }) % count {
        0 => {
            c.set_sidebar(true);
            match list.selected_row() {
                Some(r) => {
                    r.grab_focus();
                }
                None => {
                    list.child_focus(gtk::DirectionType::TabForward);
                }
            }
        }
        1 => {
            if !(on_bible && c.focus_text()) {
                if let Some(page) = stack.visible_child() {
                    page.child_focus(gtk::DirectionType::TabForward);
                }
            }
        }
        _ => {
            if let Some(p) = panel {
                p.child_focus(gtk::DirectionType::TabForward);
            }
        }
    }
}

/// A press on a button puts its tooltip away: it stayed over the menu the
/// press had just opened.
fn tooltips_give_way(window: &adw::ApplicationWindow) {
    let g = gtk::GestureClick::builder().button(0).propagation_phase(gtk::PropagationPhase::Capture).build();
    let win = window.downgrade();
    g.connect_pressed(move |_, _, x, y| {
        let mut at = win.upgrade().and_then(|w| w.pick(x, y, gtk::PickFlags::DEFAULT));
        while let Some(w) = at {
            if w.has_tooltip() && (w.is::<gtk::Button>() || w.is::<gtk::MenuButton>()) {
                w.set_has_tooltip(false);
                let back = w.downgrade();
                gtk::glib::timeout_add_local(std::time::Duration::from_millis(1500), move || {
                    let Some(w) = back.upgrade().filter(|w| w.tooltip_text().is_some()) else { return gtk::glib::ControlFlow::Break };
                    // not while its menu is open under the pointer
                    if w.downcast_ref::<gtk::MenuButton>().is_some_and(|b| b.is_active()) {
                        return gtk::glib::ControlFlow::Continue;
                    }
                    w.set_has_tooltip(true);
                    gtk::glib::ControlFlow::Break
                });
            }
            at = w.parent();
        }
    });
    window.add_controller(g);
}

/// Keeps what has the keyboard, and what had it, a moment longer. When a menu
/// goes with the keyboard in it, GTK looks for somewhere else to put it; on a
/// verse with a link it then looks at what had it before, which it has just
/// let go of itself (gtk_label_grab_focus, GTK 4.14 to 4.18 at least): a crash.
pub(crate) fn what_had_the_keyboard_outlives_it(window: &impl IsA<gtk::Window>) {
    let held: Rc<std::cell::RefCell<Option<gtk::Widget>>> = Rc::default();
    window.as_ref().connect_focus_widget_notify(move |win| {
        let had = held.replace(gtk::prelude::GtkWindowExt::focus(win));
        // let go once GTK is done with it
        gtk::glib::idle_add_local_once(move || drop(had));
    });
}

/// The keyboard is never left on something that isn't there. Closing a dialog
/// gives the focus back to what had it, and that can be an entry of a menu
/// that has closed: from then on no key did anything, not even Tab.
pub(crate) fn focus_stays_in_sight(window: &impl IsA<gtk::Window>) {
    // where the keyboard was before a menu took it
    let before: Rc<gtk::glib::WeakRef<gtk::Widget>> = Rc::default();
    // the button of the menu the keyboard is in
    let from: gtk::glib::WeakRef<gtk::Widget> = Default::default();
    window.as_ref().connect_focus_widget_notify(move |win| {
        // (a dialog looks after its own, and is gone once closed)
        if let Some(f) = gtk::prelude::GtkWindowExt::focus(win).filter(|f| f.is_visible() && f.ancestor(adw::Dialog::static_type()).is_none()) {
            if let Some(menu) = f.ancestor(gtk::Popover::static_type()) {
                from.set(menu.parent().as_ref());
            } else if let (Some(b), Some(to)) = (from.upgrade().filter(|b| b.is::<gtk::MenuButton>() && f.is_ancestor(b)), before.upgrade().filter(|w| w.is_mapped())) {
                // a menu closed: back to the text it was opened over, not to
                // its button, where the next space opened it again
                from.set(None);
                if !to.is_ancestor(&b) {
                    gtk::glib::idle_add_local_once(move || {
                        if f.has_focus() {
                            to.grab_focus();
                        }
                    });
                }
                return;
            } else {
                from.set(None);
                before.set(Some(&f));
            }
        }
        let (win, before) = (win.downgrade(), before.clone());
        // a menu closing sorts itself out first
        gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(30), move || {
            let Some(win) = win.upgrade().filter(|w| w.is_mapped()) else { return };
            // (hidden, not only unmapped: what's just opening isn't mapped yet)
            let Some(lost) = gtk::prelude::GtkWindowExt::focus(&win).filter(|f| !f.is_visible()) else { return };
            if before.upgrade().is_some_and(|b| b.is_visible() && b.is_mapped() && b.grab_focus()) {
                return;
            }
            let mut at = Some(lost);
            // the button its menu hangs on, or the nearest thing in sight
            while let Some(w) = at {
                if w.is_mapped() && (w.grab_focus() || w.child_focus(gtk::DirectionType::TabForward)) {
                    return;
                }
                at = w.parent();
            }
            gtk::prelude::GtkWindowExt::set_focus(&win, None::<&gtk::Widget>);
        });
    });
}

/// The keyboard shortcuts window, built from SHORTCUTS.
pub(crate) fn shortcuts_window(parent: &impl IsA<gtk::Window>) -> gtk::ShortcutsWindow {
    let section = gtk::ShortcutsSection::builder().section_name("main").build();
    let mut groups: Vec<(&str, gtk::ShortcutsGroup)> = vec![];
    for (group, title, accel) in SHORTCUTS {
        if groups.last().map(|(g, _)| g) != Some(group) {
            groups.push((group, gtk::ShortcutsGroup::builder().title(crate::i18n::t(group)).build()));
        }
        let sc = gtk::ShortcutsShortcut::builder().title(crate::i18n::t(title)).accelerator(*accel).build();
        groups.last().unwrap().1.add_shortcut(&sc);
    }
    for (_, g) in &groups {
        section.add_group(g);
    }
    let w = gtk::ShortcutsWindow::builder().transient_for(parent).modal(true).build();
    w.add_section(&section);
    w
}

/// The app's actions and their shortcuts: Preferences, Keyboard Shortcuts,
/// About, Search and Quit.
fn add_actions(app: &adw::Application, window: &adw::ApplicationWindow, ctx: &Rc<Ctx>) {
    let act = |name: &str, accel: &str, f: Box<dyn Fn()>| {
        let a = gtk::gio::SimpleAction::new(name, None);
        a.connect_activate(move |_, _| f());
        app.add_action(&a);
        app.set_accels_for_action(&format!("app.{name}"), &[accel]);
    };
    let c = ctx.clone();
    act("preferences", "<Control>comma", Box::new(move || c.go("prefs")));
    let c = ctx.clone();
    act("about", "", Box::new(move || c.go("about")));
    let c = ctx.clone();
    act("search", "<Control>f", Box::new(move || {
        let here = c.stack.get().and_then(|s| s.visible_child_name()).is_some_and(|n| n == "bible");
        if !(here && c.find_here.borrow().as_ref().is_some_and(|f| f())) {
            c.go("search");
        }
    }));
    let c = ctx.clone();
    act("passage", "<Control>l", Box::new(move || c.ask_passage()));
    let w = window.clone();
    act("shortcuts", "<Control>question", Box::new(move || shortcuts_window(&w).present()));
    let c = ctx.clone();
    act("guide", "", Box::new(move || crate::tour::guide_me(&c)));
    let a = app.clone();
    act("quit", "<Control>q", Box::new(move || a.quit()));
}

pub fn build(app: &adw::Application, present: bool) -> Rc<Ctx> {
    let ctx = Ctx::new();
    crate::theme::load_css(&ctx);
    {
        // the seasonal accent has light and dark shades
        let c = ctx.clone();
        let dress = move || {
            crate::theme::load_css(&c);
            c.accent_changed();
        };
        let d = dress.clone();
        adw::StyleManager::default().connect_dark_notify(move |_| d());
        // the desktop's own accent, where it has one (libadwaita 1.6)
        if adw::StyleManager::default().find_property("accent-color").is_some() {
            adw::StyleManager::default().connect_notify_local(Some("accent-color"), move |_, _| dress());
        }
    }
    crate::theme::apply_style(&ctx.config.borrow().style.clone());

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title(crate::i18n::t("Bible").as_str())
        .default_width(1280)
        .default_height(820)
        .width_request(360)
        .height_request(400)
        .build();
    what_had_the_keyboard_outlives_it(&window);
    let _ = ctx.window.set(window.clone());

    let stack = gtk::Stack::new();
    // size to the page on show, so one wide page can't widen the window
    stack.set_hhomogeneous(false);
    // nor a tall one push the bar at the bottom off a small window
    stack.set_vhomogeneous(false);
    stack.set_transition_type(gtk::StackTransitionType::Crossfade);
    stack.set_transition_duration(180);
    let _ = ctx.stack.set(stack.clone());

    let sections: Vec<Rc<dyn Section>> = vec![
        today::Today::new(&ctx),
        reader::Reader::new(&ctx),
        books::Books::new(&ctx),
        plans::PlansView::new(&ctx),
        children::Children::new(&ctx),
        timeline::TimelineView::new(&ctx),
        atlas::Atlas::new(&ctx),
        crate::connections::Connections::new(&ctx),
        search::Search::new(&ctx),
        studies_view::StudiesView::new(&ctx),
        notes_view::NotesView::new(&ctx),
        bookmarks::BookmarksView::new(&ctx),
        library::LibraryView::new(&ctx),
        prefs::Prefs::new(&ctx),
        about::About::new(&ctx),
        wordstudy::WordStudy::new(&ctx),
        journey::Journey::new(&ctx),
        fasting::FastingView::new(&ctx),
        crossrefs::CrossRefs::new(&ctx),
        versemap::VerseMap::new(&ctx),
        crate::drawings::Drawings::new(&ctx),
        fathers::FathersView::new(&ctx),
    ];
    for s in &sections {
        stack.add_named(&s.widget(), Some(s.id()));
    }
    *ctx.sections.borrow_mut() = sections.clone();

    // sidebar
    let list = gtk::ListBox::new();
    list.add_css_class("navigation-sidebar");
    list.set_widget_name("sidebar");
    crate::ctx::arrows_only_move(&list);
    let listed: Vec<Rc<dyn Section>> = sections
        .iter()
        // (the children's is there, hidden, until it's switched on)
        .filter(|s| s.in_sidebar() || s.id() == "children")
        .cloned()
        .collect();
    for s in &listed {
        let row = sidebar_row(s.as_ref());
        row.set_visible(s.in_sidebar());
        list.append(&row);
    }
    let _ = ctx.sidebar.set(list.clone());
    let c = ctx.clone();
    let ids: Vec<&'static str> = listed.iter().map(|s| s.id()).collect();
    // small headings group the places: reading, exploring, your own things
    {
        let ids = ids.clone();
        list.set_header_func(move |row, _| {
            let heading = match ids.get(row.index() as usize).copied() {
                Some("timeline") => Some("Explore"),
                Some("studies") => Some("Yours"),
                Some("library") => Some(""),
                _ => None,
            };
            row.set_header(heading.map(|h| {
                if h.is_empty() {
                    let s = gtk::Separator::new(gtk::Orientation::Horizontal);
                    s.set_margin_top(6);
                    s.set_margin_bottom(6);
                    s.set_margin_start(12);
                    s.set_margin_end(12);
                    s.upcast::<gtk::Widget>()
                } else {
                    let l = gtk::Label::new(Some(&crate::i18n::t(h)));
                    l.set_xalign(0.0);
                    l.add_css_class("sidebar-heading");
                    l.upcast::<gtk::Widget>()
                }
            }).as_ref());
        });
    }
    list.connect_row_activated(move |_, row| {
        if let Some(id) = ids.get(row.index() as usize) {
            c.go(id);
        }
    });
    let side_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let scroll = gtk::ScrolledWindow::builder()
        .child(&list)
        .vexpand(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .build();
    side_box.append(&scroll);
    let side_header = adw::HeaderBar::new();
    side_header.set_show_end_title_buttons(false);
    side_header.set_title_widget(Some(&adw::WindowTitle::new("Bible", "")));
    let sb = gtk::Button::from_icon_name("system-search-symbolic");
    sb.set_tooltip_text(Some(crate::i18n::t("Search").as_str()));
    let c = ctx.clone();
    sb.connect_clicked(move |_| c.go("search"));
    side_header.pack_end(&main_menu_button());
    side_header.pack_end(&sb);
    let side = adw::ToolbarView::new();
    side.add_top_bar(&side_header);
    side.set_content(Some(&side_box));

    // "a new version is available" across the top of every page
    let update_banner = adw::Banner::new("");
    let _ = ctx.update_banner.set(update_banner.clone());
    let main = gtk::Box::new(gtk::Orientation::Vertical, 0);
    main.append(&update_banner);
    if crate::fresh::active() {
        main.append(&test_mode_banner());
    }
    stack.set_vexpand(true);
    // the first time on a page: what it's for, in its corner
    let over = gtk::Overlay::new();
    over.set_child(Some(&stack));
    crate::tour::greets(&ctx, &stack, &over);
    main.append(&over);
    let toasts = adw::ToastOverlay::new();
    toasts.set_child(Some(&main));
    let _ = ctx.toasts.set(toasts.clone());

    let split = adw::OverlaySplitView::builder()
        .sidebar(&side)
        .content(&toasts)
        .min_sidebar_width(220.0)
        .max_sidebar_width(260.0)
        .build();
    let _ = ctx.split.set(split.clone());
    split.set_vexpand(true);
    let whole = gtk::Box::new(gtk::Orientation::Vertical, 0);
    whole.append(&split);
    ctx.bar().add(&crate::jobs::bar(&ctx));
    ctx.bar().watch(&ctx);
    whole.append(&ctx.bar().root);
    let friend = crate::pets::Friend::over(&ctx, &whole);
    window.set_content(Some(&friend.over));
    // kept by the window it's over
    unsafe { window.set_data("friend", friend) };
    // look for an update a few seconds after start, at most once a day
    {
        let (c, b) = (ctx.clone(), update_banner.clone());
        gtk::glib::timeout_add_seconds_local_once(5, move || crate::update::check(&c, &b, false, None));
    }

    // Today and the cross-references' pages want more beside the sidebar than
    // a window under 1190 has: their edge, with the window's buttons, was cut
    let less = adw::Breakpoint::new(adw::BreakpointCondition::parse("max-width: 1190sp").unwrap());
    let bp = adw::Breakpoint::new(adw::BreakpointCondition::parse("max-width: 860sp").unwrap());
    for b in [&less, &bp] {
        let secs = sections.clone();
        let wide = move |on: bool| secs.iter().filter(|s| ["today", "connections", "crossrefs", "versemap", "drawing"].contains(&s.id())).for_each(|s| s.set_narrow(on));
        let w = wide.clone();
        b.connect_apply(move |_| w(true));
        b.connect_unapply(move |_| wide(false));
    }
    window.add_breakpoint(less);
    bp.add_setter(&split, "collapsed", Some(&true.to_value()));
    window.add_breakpoint(bp);
    // half a laptop screen: each page lays itself out to fit
    let narrow = adw::Breakpoint::new(adw::BreakpointCondition::parse(&format!("max-width: {NARROW_SP}sp")).unwrap());
    // a window applies only one breakpoint, the narrowest that matches: this
    // one must tuck the sidebar away too, as the wider one does
    narrow.add_setter(&split, "collapsed", Some(&true.to_value()));
    let secs = sections.clone();
    narrow.connect_apply(move |_| secs.iter().for_each(|s| s.set_narrow(true)));
    let secs = sections.clone();
    narrow.connect_unapply(move |_| secs.iter().for_each(|s| s.set_narrow(false)));
    window.add_breakpoint(narrow);
    tooltips_give_way(&window);
    focus_stays_in_sight(&window);

    crate::report::set_on(ctx.config.borrow().record_actions);
    {
        let c = ctx.clone();
        crate::report::set_own_words(move || {
            let cfg = c.config.borrow();
            let usual = crate::config::default_palette();
            let mut own: Vec<String> = cfg.palette.iter().map(|p| p.name.clone()).filter(|n| !usual.iter().any(|u| u.name == *n)).collect();
            own.extend(cfg.bookmarks.iter().flat_map(|b| b.tags.clone()));
            for s in crate::studies::list(&cfg.notes_dir) {
                own.push(s.name);
            }
            own.push(cfg.current_study.clone());
            own.extend(crate::versemap_data::load_themes().into_iter().flat_map(|t| [t.name, t.source]));
            own
        });
    }
    crate::report::watch(window.upcast_ref());
    add_actions(app, &window, &ctx);

    // a note typed just now is saved however the app closes: its window
    // closed, Ctrl+Q, or the restart after an update
    let secs = sections.clone();
    let c = ctx.clone();
    window.connect_close_request(move |_| {
        secs.iter().for_each(|s| s.keep());
        // (the voice went on to the end of its verse with the app gone)
        c.bar().silence();
        gtk::glib::Propagation::Proceed
    });
    let secs = sections.clone();
    app.connect_shutdown(move |_| secs.iter().for_each(|s| s.keep()));

    // back from another program (Obsidian, say): what it changed in the
    // notes shows
    let (secs, st) = (sections.clone(), stack.clone());
    let c = ctx.clone();
    window.connect_is_active_notify(move |w| {
        if !w.is_active() {
            // (what's on the page first)
            secs.iter().filter(|s| s.id() == "bible").for_each(|s| s.keep());
        }
        crate::sync::run(&c);
        let at = st.visible_child_name();
        if let Some(s) = secs.iter().find(|s| matches!(s.id(), "bible" | "notes") && Some(s.id()) == at.as_deref()) {
            if w.is_active() {
                s.shown();
            } else {
                s.keep();
            }
        }
    });

    // keyboard shortcuts (the app's actions carry the rest)
    let c = ctx.clone();
    let keys = gtk::EventControllerKey::new();
    keys.connect_key_pressed(move |_, key, _, state| {
        if state.contains(gdk::ModifierType::CONTROL_MASK) {
            match key {
                gdk::Key::plus | gdk::Key::equal | gdk::Key::KP_Add => {
                    c.zoom(1);
                    return gtk::glib::Propagation::Stop;
                }
                gdk::Key::minus | gdk::Key::underscore | gdk::Key::KP_Subtract => {
                    c.zoom(-1);
                    return gtk::glib::Propagation::Stop;
                }
                gdk::Key::_0 | gdk::Key::KP_0 => {
                    c.zoom(0);
                    return gtk::glib::Propagation::Stop;
                }
                _ => {}
            }
        }
        // back along the reading trail, in the Bible
        if state.contains(gdk::ModifierType::ALT_MASK) && key == gdk::Key::Left && c.stack.get().and_then(|s| s.visible_child_name()).as_deref() == Some("bible") && c.trail_back().is_some() {
            return gtk::glib::Propagation::Stop;
        }
        // and from a page that came from the Bible, back to it
        if state.contains(gdk::ModifierType::ALT_MASK) && key == gdk::Key::Left && matches!(c.stack.get().and_then(|s| s.visible_child_name()).as_deref(), Some("wordstudy" | "journey")) {
            c.go("bible");
            return gtk::glib::Propagation::Stop;
        }
        // Alt+1 to Alt+9: the pages in the sidebar, in order
        if state.contains(gdk::ModifierType::ALT_MASK) && !state.intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK) {
            if let Some(n) = digit(key) {
                if let Some(id) = sidebar_ids(&c).get(n - 1) {
                    c.go(id);
                    arrive(&c);
                    return gtk::glib::Propagation::Stop;
                }
            }
        }
        // Escape out of the side panel: back to the verse (a menu of its own
        // closes first)
        if key == gdk::Key::Escape && in_panel(&c) && c.focus_text() {
            return gtk::glib::Propagation::Stop;
        }
        // F6: between the sidebar and the page (Shift+F6 back)
        if key == gdk::Key::F6 {
            next_region(&c, state.contains(gdk::ModifierType::SHIFT_MASK));
            return gtk::glib::Propagation::Stop;
        }
        if key == gdk::Key::F9 {
            c.toggle_sidebar();
            return gtk::glib::Propagation::Stop;
        }
        gtk::glib::Propagation::Proceed
    });
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    window.add_controller(keys);

    let start = std::env::var("BIBLE_APP_SECTION").unwrap_or_else(|_| "today".into());
    if start == "crossrefs" {
        ctx.show_xref_view(None); // the drawing itself (the sidebar entry opens the verse map)
    } else {
        ctx.go(&start);
    }
    // for testing: BIBLE_APP_OPEN=John.3.16 (bible:// links arrive through GApplication's open)
    if let Some(r) = std::env::var("BIBLE_APP_OPEN")
        .ok()
        .and_then(|a| bible_core::Ref::from_uri(&a).or_else(|| bible_core::refs::parse_osis(&a)))
    {
        ctx.open_ref(&r);
    }
    // for screenshots and tests: BIBLE_APP_FATHERS=anf01
    if let Ok(id) = std::env::var("BIBLE_APP_FATHERS") {
        ctx.open_volume(&id);
    }
    // name every icon-only button for screen readers (pages do it again when shown)
    crate::ctx::label_icon_buttons(window.upcast_ref());
    if present {
        window.present();
    }
    ctx
}


/// Says plainly that this is test mode, with a way to turn it off.
fn test_mode_banner() -> adw::Banner {
    let b = adw::Banner::builder()
        .title(crate::i18n::t("Test mode: a new install, with a made-up e-Sword, Xiphos and BibleTime to bring over. Nothing here is kept"))
        .button_label("Turn Off")
        .revealed(true)
        .build();
    b.set_widget_name("test-mode-banner");
    b.connect_button_clicked(|b| {
        let _ = crate::fresh::set(false);
        b.set_title(&crate::i18n::t("Test mode is off. Next time Bible opens, it opens with your own Bibles and notes"));
        b.set_button_label(None);
    });
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_test_mode_banner_says_so_and_turns_it_off() {
        crate::testutil::gtk_test(|| {
            let _turn = crate::fresh::SWITCH.lock().unwrap_or_else(|e| e.into_inner());
            crate::fresh::set(true).unwrap();
            let b = test_mode_banner();
            assert!(b.is_revealed());
            assert!(b.title().contains("Nothing here is kept"));
            b.emit_by_name::<()>("button-clicked", &[]);
            assert!(!crate::fresh::is_on(), "Turn Off turns it off for next time");
            assert!(b.title().contains("your own Bibles and notes"));
        });
    }

    /// "Can't see" heard "selected" on every page the arrows passed: the
    /// highlight went with them, off the page that's open.
    #[test]
    fn arrows_in_the_sidebar_leave_the_open_page_selected() {
        crate::testutil::gtk_test(|| {
            let app = crate::testutil::app("org.test.arrows");
            let ctx = build(&app, false);
            ctx.go("bible");
            let list = ctx.sidebar.get().unwrap().clone();
            let win = ctx.window.get().unwrap().clone();
            win.present();
            gtk::glib::MainContext::default().block_on(gtk::glib::timeout_future(std::time::Duration::from_millis(300)));
            let open = list.selected_row().unwrap();
            open.grab_focus();
            list.emit_move_cursor(gtk::MovementStep::DisplayLines, 1, false, false);
            let on = gtk::prelude::GtkWindowExt::focus(&win).and_downcast::<gtk::ListBoxRow>().unwrap();
            assert_eq!(on.index(), open.index() + 1, "the keyboard moved");
            assert_eq!(list.selected_row(), Some(open), "the open page is still the selected one");
            win.close();
        });
    }

    #[test]
    fn number_keys_pick_the_pages_in_the_sidebar() {
        assert_eq!(digit(gdk::Key::_1), Some(1));
        assert_eq!(digit(gdk::Key::KP_9), Some(9));
        assert_eq!(digit(gdk::Key::_0), None);
        assert_eq!(digit(gdk::Key::a), None);
        crate::testutil::gtk_test(|| {
            let app = crate::testutil::app("org.test.keys");
            let ctx = build(&app, false);
            let ids = sidebar_ids(&ctx);
            assert_eq!(&ids[..2], ["today", "bible"], "Alt+1 Today, Alt+2 the Bible");
            assert!(ids.contains(&"studies") && ids.contains(&"notes"));
            assert!(!ids.contains(&"prefs"), "only what the sidebar lists");
            // F6 from nowhere goes to the sidebar, and from there to the page
            next_region(&ctx, false);
            next_region(&ctx, false);
            ctx.window.get().unwrap().close();
        });
    }

    #[test]
    fn the_main_menu_offers_preferences_shortcuts_the_guide_and_about() {
        let m = main_menu();
        let s = m.item_link(0, "section").and_downcast::<gtk::gio::MenuModel>().expect("one section");
        let actions: Vec<String> = (0..s.n_items())
            .filter_map(|i| s.item_attribute_value(i, "action", None).and_then(|v| v.get::<String>()))
            .collect();
        assert_eq!(actions, ["app.preferences", "app.shortcuts", "app.guide", "app.about"]);
    }

    #[test]
    fn every_shortcut_is_a_real_accelerator_and_listed_once() {
        crate::testutil::gtk_test(|| {
            let mut seen = std::collections::HashSet::new();
            for (_, title, accel) in SHORTCUTS {
                for a in accel.split(' ') {
                    assert!(gtk::accelerator_parse(a).is_some(), "{a} parses");
                }
                assert!(seen.insert(*title), "{title} listed once");
            }
        });
    }

    #[test]
    fn the_shortcuts_window_builds_with_every_group() {
        crate::testutil::gtk_test(|| {
            let parent = gtk::Window::new();
            let w = shortcuts_window(&parent);
            let texts = crate::testutil::label_texts(w.upcast_ref()).join("|");
            for (_, title, _) in SHORTCUTS {
                assert!(texts.contains(title), "{title} in {texts}");
            }
        });
    }

    /// Every page, as the window builds them.
    fn all_pages(ctx: &Rc<Ctx>) -> Vec<Rc<dyn Section>> {
        vec![
            today::Today::new(ctx),
            reader::Reader::new(ctx),
            books::Books::new(ctx),
            plans::PlansView::new(ctx),
            timeline::TimelineView::new(ctx),
            atlas::Atlas::new(ctx),
            crossrefs::CrossRefs::new(ctx),
            search::Search::new(ctx),
            studies_view::StudiesView::new(ctx),
            notes_view::NotesView::new(ctx),
            bookmarks::BookmarksView::new(ctx),
            library::LibraryView::new(ctx),
            wordstudy::WordStudy::new(ctx),
            journey::Journey::new(ctx),
            fasting::FastingView::new(ctx),
            versemap::VerseMap::new(ctx),
            fathers::FathersView::new(ctx),
        ]
    }

    /// The widest pieces under a widget, for a failure message.
    fn widest(w: &gtk::Widget, limit: i32) -> String {
        let mut out = String::new();
        let mut c = w.first_child();
        while let Some(x) = c {
            let m = x.measure(gtk::Orientation::Horizontal, -1).0;
            if x.is_visible() && m > limit / 2 {
                out.push_str(&format!(" {}({m})", x.type_().name()));
                if m > limit {
                    out.push_str(&format!(" [{} ]", widest(&x, limit)));
                }
            }
            c = x.next_sibling();
        }
        // none too wide alone: list them all, since together they are
        if out.is_empty() {
            let mut c = w.first_child();
            while let Some(x) = c {
                if x.is_visible() {
                    let m = x.measure(gtk::Orientation::Horizontal, -1).0;
                    let name = x.widget_name();
                    let tip = x.tooltip_text().map(|t| format!(" \"{}\"", t.chars().take(24).collect::<String>())).unwrap_or_default();
                    out.push_str(&format!(" {}#{name}({m}){tip}", x.type_().name()));
                }
                c = x.next_sibling();
            }
        }
        out
    }

    #[test]
    fn every_page_fits_half_a_laptop_screen() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx_with_books();
            for p in all_pages(&ctx) {
                p.shown();
                // the study panel open, as in the widest case
                p.set_narrow(true);
                let w = p.widget();
                let (min, _, _, _) = w.measure(gtk::Orientation::Horizontal, -1);
                assert!(min <= 640, "{}: needs {min} px, has 640:{}", p.id(), widest(&w, 640));
                // and back: nothing lost when it widens again
                p.set_narrow(false);
            }
        });
    }

    /// Every page with the sidebar beside it, as on a small laptop, a reading
    /// plan started. BIBLE_TEST_LANG=es checks another language's words.
    #[test]
    fn every_page_fits_1270_beside_the_sidebar() {
        crate::testutil::gtk_test(|| {
            crate::testutil::ctx_with_books();
            if let Ok(l) = std::env::var("BIBLE_TEST_LANG") {
                crate::i18n::init(&l);
            }
            let app = crate::testutil::app("org.test.wide");
            let ctx = build(&app, false);
            crate::plans::start(&ctx, bible_core::plans::PLANS[0].id);
            let win = ctx.window.get().unwrap().clone();
            win.set_default_size(1270, 810);
            win.present();
            let split = crate::testutil::descendants(win.upcast_ref()).into_iter().find_map(|w| w.downcast::<adw::OverlaySplitView>().ok()).unwrap();
            let mut bad = vec![];
            for id in ["today", "bible", "crossrefs", "versemap", "library", "books", "studies", "notes", "timeline", "fasting", "search", "bookmarks", "plans", "fathers", "wordstudy", "journey", "atlas"] {
                if id == "crossrefs" {
                    ctx.show_xref_view(None);
                } else {
                    ctx.go(id);
                }
                for _ in 0..30 {
                    crate::testutil::pump();
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                let (min, _, _, _) = split.measure(gtk::Orientation::Horizontal, -1);
                eprintln!("{id}: {min}");
                if min > 1270 {
                    bad.push(format!("{id} needs {min}:{}", widest(split.upcast_ref(), 1000)));
                }
            }
            ctx.config.borrow_mut().plan = None;
            win.close();
            assert!(bad.is_empty(), "{bad:#?}");
        });
    }

    #[test]
    fn the_narrow_layout_switches_at_the_breakpoint() {
        const { assert!(NARROW_SP > 640 && NARROW_SP < 860, "between half a screen and the sidebar's own breakpoint") };
    }


    #[test]
    fn the_real_window_at_640_tucks_the_sidebar_away_and_narrows_the_pages() {
        crate::testutil::gtk_test(|| {
            let app = crate::testutil::app("org.test.bp");
            let ctx = build(&app, false);
            let win = ctx.window.get().unwrap().clone();
            win.set_default_size(640, 820);
            win.present();
            for _ in 0..60 {
                crate::testutil::pump();
            }
            let split = crate::testutil::descendants(win.upcast_ref()).into_iter().find_map(|w| w.downcast::<adw::OverlaySplitView>().ok()).unwrap();
            assert!(win.width() <= 640, "the window is narrow: {}", win.width());
            assert!(split.is_collapsed(), "the sidebar is tucked away");
            // the content fits the window: nothing pushed past its edge
            let (min, _, _, _) = split.measure(gtk::Orientation::Horizontal, -1);
            assert!(min <= win.width(), "the window's content needs {min} px, has {}", win.width());
            // each page, shown in turn, fits too
            for id in ["today", "bible", "crossrefs", "versemap", "library", "books", "studies", "notes", "timeline", "fasting", "search", "bookmarks", "plans", "fathers", "atlas"] {
                if id == "crossrefs" {
                    ctx.show_xref_view(None); // the drawing; the entry itself opens the verse map
                } else {
                    ctx.go(id);
                }
                for _ in 0..10 {
                    crate::testutil::pump();
                }
                let (min, _, _, _) = split.measure(gtk::Orientation::Horizontal, -1);
                let stack = ctx.stack.get().unwrap();
                assert_eq!(stack.visible_child_name().as_deref(), Some(id), "{id} is the page shown");
                assert!(min <= win.width(), "{id}: needs {min} px, has {}:{}", win.width(), widest(split.upcast_ref(), win.width()));
            }
            // wide again: the sidebar comes back beside the pages
            win.set_default_size(1280, 820);
            for _ in 0..60 {
                crate::testutil::pump();
            }
            if win.width() > 900 {
                assert!(!split.is_collapsed(), "wide: the sidebar sits beside the pages");
            }
            win.close();
        });
    }

    #[test]
    fn the_real_window_at_1280_fits_the_reader_with_the_original_and_the_panel_open() {
        crate::testutil::gtk_test(|| {
            let app = crate::testutil::app("org.test.wide");
            let ctx = build(&app, false);
            let win = ctx.window.get().unwrap().clone();
            win.set_default_size(1280, 820);
            win.present();
            ctx.go("bible");
            for _ in 0..30 {
                crate::testutil::pump();
            }
            let all = crate::testutil::descendants(win.upcast_ref());
            let tip = format!("{}: {}", crate::i18n::t("Original"), crate::i18n::t("The Greek or Hebrew under the text, word by word"));
            let il = all.iter().find_map(|w| w.clone().downcast::<gtk::ToggleButton>().ok().filter(|b| b.tooltip_text().as_deref() == Some(tip.as_str()))).expect("the Original button");
            il.set_active(true);
            let split = all.iter().find_map(|w| w.clone().downcast::<adw::OverlaySplitView>().ok()).unwrap();
            // what doesn't fit steps aside, one thing after another: once
            // that's done, and without the window growing for it meanwhile
            let had = win.width();
            for _ in 0..300 {
                crate::testutil::pump();
                assert!(win.width() <= had, "the window grew from {had} to {}", win.width());
                if split.measure(gtk::Orientation::Horizontal, -1).0 <= win.width() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            let (min, _, _, _) = split.measure(gtk::Orientation::Horizontal, -1);
            assert!(min <= win.width(), "needs {min} px, has {}:{}", win.width(), widest(split.upcast_ref(), win.width()));
            win.close();
        });
    }

    #[test]
    fn the_real_window_at_1280_fits_a_book_introduction() {
        crate::testutil::gtk_test(|| {
            let app = crate::testutil::app("org.test.intro");
            let ctx = build(&app, false);
            let win = ctx.window.get().unwrap().clone();
            win.set_default_size(1280, 820);
            win.present();
            ctx.go("bible");
            for _ in 0..30 {
                crate::testutil::pump();
            }
            ctx.open_ref(&bible_core::Ref { book: "Rom".into(), chapter: 0, verse: 0, verse_end: 0 });
            for _ in 0..80 {
                crate::testutil::pump();
            }
            let all = crate::testutil::descendants(win.upcast_ref());
            let split = all.iter().find_map(|w| w.clone().downcast::<adw::OverlaySplitView>().ok()).unwrap();
            let (min, _, _, _) = split.measure(gtk::Orientation::Horizontal, -1);
            assert!(min <= win.width() - 10, "needs {min} px, has {}:{}", win.width(), widest(split.upcast_ref(), win.width() - 10));
            win.close();
        });
    }


    /// The owner's crash, 29 December 2026: a verse menu closed, and GTK read
    /// the button in it that had the keyboard after letting go of it.
    #[test]
    fn what_had_the_keyboard_is_there_until_gtk_is_done_with_it() {
        crate::testutil::gtk_test(|| {
            let verse = gtk::Label::new(None);
            verse.set_markup("And the servant took <a href=\"x\">ten camels</a>");
            let row = gtk::Box::new(gtk::Orientation::Vertical, 0);
            row.append(&verse);
            let win = gtk::Window::builder().child(&row).build();
            super::what_had_the_keyboard_outlives_it(&win);
            win.present();
            crate::testutil::pump();
            // a menu's button has the keyboard, and the menu is taken away: only
            // the window still holds the button
            let button = gtk::Button::with_label("Note");
            row.append(&button);
            assert!(button.grab_focus());
            row.remove(&button);
            let gone = button.downgrade();
            drop(button);
            assert!(gone.upgrade().is_some(), "the window has it");
            // what GTK does next
            assert!(verse.grab_focus());
            assert!(gone.upgrade().is_some(), "still there when GTK looks back at it");
            crate::testutil::pump();
            assert!(gone.upgrade().is_none(), "and not kept for good");
            win.destroy();
        });
    }
}
