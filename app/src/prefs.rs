//! Preferences, as a full-window page (no dialogs).

use crate::config::SourceCfg;
use crate::ctx::{Ctx, Section};
use adw::prelude::*;
use bible_core::churchyear::Tradition;
use std::cell::RefCell;
use std::rc::Rc;

pub struct Prefs {
    ctx: Rc<Ctx>,
    /// the dialog, and an empty stand-in for the window's page stack
    dialog: adw::PreferencesDialog,
    root: gtk::Box,
    page: adw::PreferencesPage,
    sources_group: adw::PreferencesGroup,
    source_rows: RefCell<Vec<gtk::Widget>>,
    folder_row: adw::ActionRow,
    /// Preferences made again since, if they had to be
    newer: RefCell<Option<Rc<Prefs>>>,
}

/// Keeps the pages' tabs at the top. libadwaita moves them to the bottom
/// when it thinks there are too many for the width, and seven always were
/// (the owner: "it should stick to the top like before"). Where there's no
/// room for the icons beside the names, they go above them.
fn tabs_on_top(dialog: &adw::PreferencesDialog) {
    fn all(w: &gtk::Widget, out: &mut Vec<gtk::Widget>) {
        let mut c = w.first_child();
        while let Some(x) = c {
            all(&x, out);
            c = x.next_sibling();
            out.push(x);
        }
    }
    let mut inside = vec![];
    // (it's the dialog's child, but not under it until it's shown)
    let Some(child) = dialog.child() else { return };
    all(&child, &mut inside);
    let bar = inside.iter().find_map(|w| w.downcast_ref::<adw::ViewSwitcherBar>()).cloned();
    let top = inside.iter().filter_map(|w| w.downcast_ref::<adw::ViewSwitcher>()).find(|s| s.parent().is_some_and(|p| p.is::<gtk::Stack>())).cloned();
    let (Some(bar), Some(top)) = (bar, top) else { return };
    let head = top.parent().and_downcast::<gtk::Stack>().unwrap();
    bar.set_reveal(false);
    bar.connect_reveal_notify(|b| {
        if b.reveals() {
            b.set_reveal(false);
        }
    });
    head.set_visible_child(&top);
    // (till its width's known: the wide ones would hold the window open)
    top.set_policy(adw::ViewSwitcherPolicy::Narrow);
    let t = top.clone();
    head.connect_visible_child_notify(move |h| {
        if h.visible_child().as_ref() != Some(t.upcast_ref()) {
            h.set_visible_child(&t);
        }
    });
    // beside them: Search and the close button, and as much on the other side
    const SIDES: i32 = 130;
    let fit = move |d: &adw::PreferencesDialog| {
        let Some(win) = d.root().and_downcast::<gtk::Window>() else { return };
        top.set_policy(adw::ViewSwitcherPolicy::Wide);
        let wide = top.measure(gtk::Orientation::Horizontal, -1).1 + SIDES;
        // (a dialog keeps a margin to its window's edges)
        let fits = win.width() - 60 >= wide;
        d.set_content_width(if fits { wide.max(PREFS_WIDTH) } else { PREFS_WIDTH });
        if !fits {
            top.set_policy(adw::ViewSwitcherPolicy::Narrow);
        }
    };
    let fit = Rc::new(fit);
    let watched = Rc::new(std::cell::Cell::new(false));
    dialog.connect_map(move |d| {
        fit(d);
        if let Some(win) = d.root().and_downcast::<gtk::Window>().filter(|_| !watched.replace(true)) {
            let (f, d) = (fit.clone(), d.downgrade());
            win.connect_default_width_notify(move |_| {
                if let Some(d) = d.upgrade() {
                    f(&d);
                }
            });
        }
    });
}

/// The dialog's width, and how wide its rows may grow (libadwaita keeps a
/// page's rows to 600 px, which cuts the choices short).
const PREFS_WIDTH: i32 = 880;
const PREFS_ROWS_WIDTH: i32 = 760;

/// Let every clamp inside `w` grow to `max`.
fn widen_clamps(w: &gtk::Widget, max: i32) {
    if let Some(c) = w.downcast_ref::<adw::Clamp>() {
        c.set_maximum_size(max);
        c.set_tightening_threshold(max * 4 / 5);
    }
    let mut child = w.first_child();
    while let Some(c) = child {
        widen_clamps(&c, max);
        child = c.next_sibling();
    }
}

impl Prefs {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<Prefs> {
        // short pages, one for each kind of thing, instead of one long scroll
        let page = adw::PreferencesPage::new();
        let p_look = adw::PreferencesPage::new();
        let p_read = adw::PreferencesPage::new();
        let p_notes = adw::PreferencesPage::new();
        let p_today = adw::PreferencesPage::new();
        let p_dl = adw::PreferencesPage::new();
        let p_help = adw::PreferencesPage::new();
        let dialog = adw::PreferencesDialog::new();
        dialog.set_search_enabled(true);
        for (pg, name, title, icon) in [
            (&page, "general", "General", "preferences-system-symbolic"),
            (&p_look, "look", "Look", "applications-graphics-symbolic"),
            (&p_read, "reading", "Reading", "accessories-dictionary-symbolic"),
            (&p_notes, "notes", "Notes", "document-edit-symbolic"),
            (&p_today, "today", "Today", "weather-clear-symbolic"),
            (&p_dl, "downloads", "Downloads", "folder-download-symbolic"),
            (&p_help, "help", "Help", "help-about-symbolic"),
        ] {
            pg.set_name(Some(name));
            pg.set_title(&crate::i18n::t(title));
            pg.set_icon_name(Some(icon));
            dialog.add(pg);
        }
        // wide enough that a row's choice shows whole beside its explanation
        // ("Easier to tell apart", not "Clas…"); a narrow window still
        // gets the dialog's own narrow layout
        dialog.set_content_width(PREFS_WIDTH);
        tabs_on_top(&dialog);
        for pg in [&page, &p_look, &p_read, &p_notes, &p_today, &p_dl, &p_help] {
            widen_clamps(pg.upcast_ref(), PREFS_ROWS_WIDTH);
        }
        // for screenshots and tests: BIBLE_APP_PREFS_PAGE=reading|look|…
        if let Ok(p) = std::env::var("BIBLE_APP_PREFS_PAGE") {
            dialog.set_visible_page_name(&p);
        }
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let cfg = ctx.config.borrow().clone();

        // General: the app as a whole. The internet kill switch first, so
        // it's easy to find
        let gg = general_group(ctx, &cfg);
        page.add(&gg);
        page.add(&children_group(ctx, &cfg));
        page.add(&import_group(ctx));
        page.add(&updates_group(ctx, &cfg));

        // Look: colours, then what you see as it opens, and while it works
        let look = adw::PreferencesGroup::builder().title(crate::i18n::t("Colour")).build();
        p_look.add(&look);
        let opens = adw::PreferencesGroup::builder().title(crate::i18n::t("When it opens")).build();
        p_look.add(&opens);
        let works = adw::PreferencesGroup::builder().title(crate::i18n::t("While it works")).build();
        p_look.add(&works);

        // Reading: the text, the reader, and hearing it
        let g = adw::PreferencesGroup::builder().title(crate::i18n::t("Text")).build();
        let style = adw::ComboRow::builder()
            .title(crate::i18n::t("Style"))
            .subtitle(crate::i18n::t("Light, dark, or as the desktop is"))
            .model(&gtk::StringList::new(&["Follow system", "Light", "Dark"].map(crate::i18n::ts)))
            .build();
        style.set_selected(match cfg.style.as_str() {
            "light" => 1,
            "dark" => 2,
            _ => 0,
        });
        let c = ctx.clone();
        style.connect_selected_notify(move |r| {
            let s = ["system", "light", "dark"][r.selected() as usize];
            c.config.borrow_mut().style = s.into();
            c.save_config();
            crate::theme::apply_style(s);
            c.refresh_all();
        });
        look.add(&style);
        let size = adw::SpinRow::with_range(10.0, 36.0, 1.0);
        size.set_title(&crate::i18n::t("Text size"));
        size.set_subtitle(&crate::i18n::t("Also in the reader’s header, or press Ctrl + and Ctrl −"));
        size.set_value(cfg.text_size);
        let c = ctx.clone();
        size.connect_value_notify(move |r| {
            if (c.config.borrow().text_size - r.value()).abs() > 0.1 {
                c.set_text_size(r.value());
            }
        });
        let sw = size.downgrade();
        ctx.on_zoom(move |v| {
            if let Some(s) = sw.upgrade() {
                if (s.value() - v).abs() > 0.1 {
                    s.set_value(v);
                }
            }
        });
        g.add(&size);
        let apocrypha = switch(
            ctx,
            &crate::i18n::t("Show the Apocrypha / Deuterocanon"),
            &crate::i18n::t("Only for versions that include these books. Changes the books listed everywhere"),
            cfg.show_apocrypha,
            Box::new(|c, v| c.config.borrow_mut().show_apocrypha = v),
        );
        g.add(&switch(
            ctx,
            &crate::i18n::t("Verse numbers"),
            "",
            cfg.verse_numbers,
            Box::new(|c, v| c.config.borrow_mut().verse_numbers = v),
        ));
        g.add(&switch(
            ctx,
            &crate::i18n::t("Words of Christ in red"),
            &crate::i18n::t("When the version marks them"),
            cfg.red_letters,
            Box::new(|c, v| c.config.borrow_mut().red_letters = v),
        ));
        g.add(&apocrypha);
        opens.add(&switch(
            ctx,
            &crate::i18n::t("Opening picture"),
            &crate::i18n::t("A short animation while the Bible opens"),
            cfg.splash,
            Box::new(|c, v| c.config.borrow_mut().splash = v),
        ));
        opens.add(&switch(
            ctx,
            &crate::i18n::t("A greeting at Christmas"),
            &crate::i18n::t("On Christmas Eve and Christmas Day in your church calendar, the star over Bethlehem once as Bible opens, opening picture or not"),
            cfg.feast_greeting,
            Box::new(|c, v| c.config.borrow_mut().feast_greeting = v),
        ));
        // splash and loading animation: pick from live previews, no restart
        opens.add(&crate::gallery::splashes(ctx, || {}));
        works.add(&crate::gallery::loaders(ctx, || {}));
        let names: Vec<&str> = crate::sounds::SOUNDS.iter().map(|s| s.1).collect();
        let snd = adw::ComboRow::builder()
            .title(crate::i18n::t("Startup sound"))
            .subtitle(crate::i18n::t("A two-second hymn opening when the app starts, synthesised from public-domain tunes"))
            .model(&gtk::StringList::new(&names))
            .build();
        snd.set_selected(crate::sounds::SOUNDS.iter().position(|s| s.0 == cfg.startup_sound).unwrap_or(0) as u32);
        let preview = gtk::Button::from_icon_name("media-playback-start-symbolic");
        preview.set_tooltip_text(Some(&crate::i18n::t("Preview")));
        preview.set_valign(gtk::Align::Center);
        preview.add_css_class("flat");
        preview.set_sensitive(snd.selected() != 0);
        let r = snd.clone();
        preview.connect_clicked(move |_| crate::sounds::play(crate::sounds::SOUNDS[r.selected() as usize].0));
        snd.add_suffix(&preview);
        let c = ctx.clone();
        snd.connect_selected_notify(move |r| {
            let id = crate::sounds::SOUNDS[r.selected() as usize].0;
            c.config.borrow_mut().startup_sound = id.to_string();
            c.save_config();
            preview.set_sensitive(r.selected() != 0);
        });
        opens.add(&snd);
        look.add(&crate::accent::row(ctx));
        let easier = switch(
            ctx,
            &crate::i18n::t("Colours easier to tell apart"),
            &crate::i18n::t("For every kind of colour blindness: the drawings, highlights and themes. Off, they’re the whole rainbow"),
            cfg.colour_set == crate::colours::SAFE,
            Box::new(|c, v| c.set_colour_set(if v { crate::colours::SAFE } else { crate::colours::CLASSIC_SET })),
        );
        easier.set_widget_name("colour-set");
        look.add(&easier);
        look.add(&switch(
            ctx,
            &crate::i18n::t("Classic typography"),
            &crate::i18n::t("Old-style type like an early printed Bible, with a large initial letter opening each chapter"),
            cfg.vintage,
            Box::new(|c, v| {
                c.config.borrow_mut().vintage = v;
                crate::theme::load_css(c);
            }),
        ));
        gg.add(&switch(
            ctx,
            &crate::i18n::t("Feature tips"),
            &crate::i18n::t("Small hints about things you can do, and what a page is for the first time you open it"),
            cfg.feature_tips,
            Box::new(|c, v| {
                let mut cfg = c.config.borrow_mut();
                cfg.feature_tips = v;
                if v {
                    cfg.dismissed_tips.clear();
                }
            }),
        ));
        p_read.add(&g);

        // the reader: what the switches over the text don't set themselves
        let reader = adw::PreferencesGroup::builder()
            .title(crate::i18n::t("Reader"))
            .description(crate::i18n::t("The switches over the text are remembered as you leave them; these are the rest."))
            .build();
        let trail = switch(
            ctx,
            &crate::i18n::t("Reading trail"),
            &crate::i18n::t("The passages you’ve opened, as chips under the header"),
            cfg.show_trail,
            Box::new(|c, v| {
                c.config.borrow_mut().show_trail = v;
                c.refresh_trail();
            }),
        );
        trail.set_widget_name("show-trail");
        let right = switch(
            ctx,
            &crate::i18n::t("Right-click opens the side panel"),
            &crate::i18n::t("Right-clicking a verse shows its cross-references beside the text"),
            cfg.right_click_panel,
            Box::new(|c, v| c.config.borrow_mut().right_click_panel = v),
        );
        right.set_widget_name("right-click-panel");
        reader.add(&right);
        reader.add(&trail);
        reader.add(&bar_row(ctx, &cfg));
        p_read.add(&reader);
        p_read.add(&read_aloud_group(ctx, &cfg));

        // Notes
        let g = adw::PreferencesGroup::builder()
            .description(crate::i18n::t("Notes and highlights are plain Markdown files you own."))
            .build();
        let folder_row = adw::ActionRow::builder()
            .title(crate::i18n::t("Notes folder"))
            .subtitle(gtk::glib::markup_escape_text(&crate::folder::said(&cfg.notes_dir)))
            .build();
        folder_row.set_widget_name("notes-folder");
        if crate::folder::whole().is_some_and(|f| f.root == cfg.notes_dir) {
            crate::takeaway::size_in(&folder_row);
        }
        let choose = gtk::Button::with_label(&crate::i18n::t("Change"));
        choose.set_valign(gtk::Align::Center);
        folder_row.add_suffix(&choose);
        g.add(&folder_row);
        g.add(&switch(
            ctx,
            &crate::i18n::t("Links for Obsidian"),
            &crate::i18n::t("Verses in your notes open here from Obsidian and other note apps"),
            cfg.obsidian_links,
            Box::new(|c, v| c.config.borrow_mut().obsidian_links = v),
        ));
        let pal = adw::ExpanderRow::builder()
            .title(crate::i18n::t("Highlight colours"))
            .subtitle(crate::i18n::t("Name each one, change its colour, or add your own"))
            .build();
        palette_rows(ctx, &pal);
        g.add(&pal);
        p_notes.add(&g);
        p_notes.add(&crate::takeaway::group(ctx));
        p_notes.add(&sync_group(ctx, &cfg));

        // Today
        p_today.add(&today_group(ctx, &cfg));

        // Church calendar
        p_today.add(&calendar_group(ctx, &cfg));

        // Download sources
        let sources_group = adw::PreferencesGroup::builder()
            .title(crate::i18n::t("Download sources"))
            .description(crate::i18n::t("SWORD repositories that Downloads gets modules from. Add a third-party server by its address — the folder that contains mods.d.tar.gz."))
            .build();
        p_dl.add(&sources_group);
        p_dl.add(&download_options_group(ctx, &cfg));

        // Help: for when something goes wrong
        p_help.add(&about_group(ctx));
        p_help.add(&testing_group(ctx));

        let p = Rc::new(Prefs {
            ctx: ctx.clone(),
            dialog,
            root,
            page,
            sources_group,
            source_rows: RefCell::new(vec![]),
            folder_row,
            newer: RefCell::new(None),
        });
        let w = Rc::downgrade(&p);
        choose.connect_clicked(move |_| {
            let Some(p) = w.upgrade() else { return };
            let dlg = gtk::FileDialog::builder()
                .title(crate::i18n::t("Choose a notes folder"))
                .build();
            let parent = p.ctx.window.get().cloned();
            let w2 = Rc::downgrade(&p);
            dlg.select_folder(
                parent.as_ref(),
                None::<&gtk::gio::Cancellable>,
                move |res| {
                    if let (Ok(f), Some(p)) = (res, w2.upgrade()) {
                        if let Some(path) = f.path() {
                            // everything's in it, so everything goes along
                            if crate::folder::whole().is_some() {
                                let w = Rc::downgrade(&p);
                                crate::takeaway::change(&p.ctx, path, false, move |_| {
                                    if let Some(p) = w.upgrade() {
                                        crate::takeaway::size_in(&p.folder_row);
                                    }
                                });
                                return;
                            }
                            p.ctx.config.borrow_mut().notes_dir = path.clone();
                            p.ctx.save_config();
                            p.folder_row.set_subtitle(&gtk::glib::markup_escape_text(&crate::folder::said(&path)));
                            p.ctx.refresh_all();
                        }
                    }
                },
            );
        });
        p.render_sources();
        p
    }

    fn render_sources(self: &Rc<Self>) {
        for r in self.source_rows.borrow_mut().drain(..) {
            self.sources_group.remove(&r);
        }
        let sources = self.ctx.config.borrow().sources.clone();
        let mut rows: Vec<gtk::Widget> = Vec::new();
        for (i, s) in sources.iter().enumerate() {
            let row = adw::SwitchRow::builder()
                .title(&s.name)
                .subtitle(&s.url)
                .active(s.enabled)
                .build();
            let c = self.ctx.clone();
            row.connect_active_notify(move |r| {
                if let Some(x) = c.config.borrow_mut().sources.get_mut(i) {
                    x.enabled = r.is_active();
                }
                c.save_config();
            });
            if s.custom {
                let rm = gtk::Button::from_icon_name("user-trash-symbolic");
                rm.add_css_class("flat");
                rm.set_valign(gtk::Align::Center);
                rm.set_tooltip_text(Some(&crate::i18n::t("Remove this source")));
                let w = Rc::downgrade(self);
                rm.connect_clicked(move |_| {
                    if let Some(p) = w.upgrade() {
                        p.ctx.config.borrow_mut().sources.remove(i);
                        p.ctx.save_config();
                        p.render_sources();
                    }
                });
                row.add_suffix(&rm);
            }
            self.sources_group.add(&row);
            rows.push(row.upcast());
        }
        let add = adw::EntryRow::builder()
            .title(crate::i18n::t("Add a source: name, then its address (https://…)"))
            .show_apply_button(true)
            .build();
        let w = Rc::downgrade(self);
        add.connect_apply(move |e| {
            let Some(p) = w.upgrade() else { return };
            let t = e.text().to_string();
            // accept "Name https://url" or just a URL
            let (name, url) = match t.rsplit_once(' ') {
                Some((n, u)) if u.starts_with("http") => {
                    (n.trim().to_string(), u.trim().to_string())
                }
                _ => (String::new(), t.trim().to_string()),
            };
            if !url.starts_with("http://") && !url.starts_with("https://") {
                p.ctx.toast(&crate::i18n::t("Enter an address starting with https://"));
                return;
            }
            let name = if name.is_empty() {
                url.split('/').nth(2).unwrap_or("Custom source").to_string()
            } else {
                name
            };
            p.ctx.config.borrow_mut().sources.push(SourceCfg {
                name,
                url: url.trim_end_matches('/').to_string(),
                enabled: true,
                custom: true,
            });
            p.ctx.save_config();
            e.set_text("");
            p.render_sources();
            p.ctx
                .toast(&crate::i18n::t("Source added. Refresh the catalogue in Downloads to see its modules."));
        });
        self.sources_group.add(&add);
        rows.push(add.upcast());
        let reset = adw::ActionRow::builder()
            .title(crate::i18n::t("Restore default sources"))
            .activatable(true)
            .build();
        let w = Rc::downgrade(self);
        reset.connect_activated(move |_| {
            if let Some(p) = w.upgrade() {
                let custom: Vec<SourceCfg> = p
                    .ctx
                    .config
                    .borrow()
                    .sources
                    .iter()
                    .filter(|s| s.custom)
                    .cloned()
                    .collect();
                let mut fresh = crate::config::Config::default().sources;
                fresh.extend(custom);
                p.ctx.config.borrow_mut().sources = fresh;
                p.ctx.save_config();
                p.render_sources();
            }
        });
        self.sources_group.add(&reset);
        rows.push(reset.upcast());
        *self.source_rows.borrow_mut() = rows;
        let _ = &self.page;
    }
}


impl Section for Prefs {
    fn id(&self) -> &'static str {
        "prefs"
    }
    fn title(&self) -> &'static str {
        "Preferences"
    }
    fn icon(&self) -> &'static str {
        "preferences-system-symbolic"
    }
    fn widget(&self) -> gtk::Widget {
        self.root.clone().upcast()
    }
    fn in_sidebar(&self) -> bool {
        false
    }
    fn present(&self, parent: &gtk::Widget) -> bool {
        let open = |p: &Prefs| p.dialog.parent().is_some();
        if open(self) || self.newer.borrow().as_deref().is_some_and(open) {
            return true;
        }
        // something it shows was changed elsewhere (a card hidden on Today,
        // the first setup): made again, so it shows what's so
        if self.ctx.prefs_stale.replace(false) {
            let p = Prefs::new(&self.ctx);
            *self.newer.borrow_mut() = Some(p);
        }
        match self.newer.borrow().as_ref() {
            Some(p) => p.dialog.present(Some(parent)),
            None => self.dialog.present(Some(parent)),
        }
        if let Some(p) = self.ctx.prefs_page.take() {
            self.newer.borrow().as_ref().map(|n| &n.dialog).unwrap_or(&self.dialog).set_visible_page_name(p);
        }
        true
    }
}

/// A row of live previews to choose from: each choice animates in place and
/// the chosen one is marked, so there's nothing to restart or imagine.
/// Work offline and the interface language.
fn general_group(ctx: &Rc<Ctx>, cfg: &crate::config::Config) -> adw::PreferencesGroup {
    let g = adw::PreferencesGroup::new();
    let off = adw::SwitchRow::builder()
        .title(crate::i18n::t("Work offline"))
        .subtitle(crate::i18n::t("Never connect to the internet: no downloads, update checks or Wikipedia. Everything you've downloaded keeps working"))
        .active(cfg.offline)
        .build();
    off.add_prefix(&gtk::Image::from_icon_name("network-offline-symbolic"));
    let c = ctx.clone();
    off.connect_active_notify(move |r| {
        let on = r.is_active();
        bible_sword::install::set_offline(on);
        bible_step::set_offline(on);
        c.config.borrow_mut().offline = on;
        c.save_config();
    });
    g.add(&off);
    // interface language
    let mut names = vec![crate::i18n::t("Follow the system"), "English".to_string()];
    names.extend(crate::i18n::CATALOGS.iter().map(|c| c.1.to_string()));
    let name_refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let lang = adw::ComboRow::builder()
        .title(crate::i18n::t("Language"))
        .subtitle(crate::i18n::t("Takes effect the next time the app opens"))
        .model(&gtk::StringList::new(&name_refs))
        .build();
    lang.add_prefix(&gtk::Image::from_icon_name("preferences-desktop-locale-symbolic"));
    let current = match cfg.language.as_str() {
        "" | "system" => 0,
        "en" => 1,
        code => crate::i18n::CATALOGS.iter().position(|c| c.0 == code).map(|i| i + 2).unwrap_or(0),
    };
    lang.set_selected(current as u32);
    let c = ctx.clone();
    lang.connect_selected_notify(move |r| {
        let code = match r.selected() {
            0 => String::new(),
            1 => "en".to_string(),
            i => crate::i18n::CATALOGS.get(i as usize - 2).map(|c| c.0.to_string()).unwrap_or_default(),
        };
        c.config.borrow_mut().language = code;
        c.save_config();
    });
    g.add(&lang);
    g
}

/// For children: their page, and a little friend.
fn children_group(ctx: &Rc<Ctx>, cfg: &crate::config::Config) -> adw::PreferencesGroup {
    let t = crate::i18n::t;
    let g = adw::PreferencesGroup::builder().title(t("For children")).build();
    let page = switch(
        ctx,
        &t("Stories and an easy Bible"),
        &t("Adds a page for children to the sidebar"),
        cfg.children,
        Box::new(|c, v| {
            c.config.borrow_mut().children = v;
            c.children_changed();
        }),
    );
    page.set_widget_name("children-on");
    g.add(&page);
    let friend = switch(
        ctx,
        &t("A little friend"),
        &t("An animal from the Bible. Drag it anywhere, and double-click it to meet it"),
        cfg.friend,
        Box::new(|c, v| {
            c.config.borrow_mut().friend = v;
            c.friend_changed();
        }),
    );
    friend.set_widget_name("friend-on");
    g.add(&friend);
    let which = adw::ActionRow::builder().title(t("Which one")).build();
    let row = gtk::Box::builder().spacing(4).valign(gtk::Align::Center).margin_top(6).margin_bottom(6).build();
    let mut first: Option<gtk::ToggleButton> = None;
    for (id, name, ..) in crate::pets::PETS {
        let b = gtk::ToggleButton::builder().child(&crate::pets::still(id, 40)).tooltip_text(t(name)).active(cfg.friend_is == *id).css_classes(["flat", "friend-pick"]).build();
        b.update_property(&[gtk::accessible::Property::Label(&t(name))]);
        b.set_widget_name(&format!("friend-{id}"));
        b.set_group(first.as_ref());
        first.get_or_insert_with(|| b.clone());
        let c = ctx.clone();
        b.connect_toggled(move |b| {
            if b.is_active() {
                c.config.borrow_mut().friend_is = id.to_string();
                c.save_config();
                c.friend_changed();
            }
        });
        row.append(&b);
    }
    which.add_suffix(&row);
    friend.bind_property("active", &which, "sensitive").sync_create().build();
    g.add(&which);
    g
}

/// Your other computers: what's the same on each, and which there are.
fn sync_group(ctx: &Rc<Ctx>, cfg: &crate::config::Config) -> adw::PreferencesGroup {
    let t = crate::i18n::t;
    let g = adw::PreferencesGroup::builder()
        .title(t("Your other computers"))
        .description(t("Share the notes folder with Syncthing, Nextcloud or any program that keeps a folder the same, and choose it here on each computer. Your notes, highlights and studies are in it. Nothing goes through us."))
        .build();
    let on = switch(
        ctx,
        &t("Bookmarks, reading plan and place too"),
        &t("Kept in the notes folder, in Sync. Colours and sizes stay with each computer"),
        cfg.sync,
        Box::new(|c, v| {
            c.config.borrow_mut().sync = v;
            if v {
                crate::sync::run(c);
            }
        }),
    );
    on.set_widget_name("sync-on");
    g.add(&on);
    for o in crate::sync::others(cfg) {
        let day = chrono::DateTime::from_timestamp(o.place.at, 0).filter(|_| o.place.at > 0).map(|d| crate::i18n::date(d.with_timezone(&chrono::Local).date_naive(), crate::i18n::Date::MonthDay));
        let place = bible_core::refs::parse_osis(&o.place.osis).map(|r| r.to_string());
        let says = [place, day].into_iter().flatten().collect::<Vec<_>>().join(" · ");
        let row = adw::ActionRow::builder().title(gtk::glib::markup_escape_text(&o.name)).subtitle(gtk::glib::markup_escape_text(&says)).build();
        row.add_prefix(&gtk::Image::from_icon_name("computer-symbolic"));
        g.add(&row);
    }
    g
}

/// What the bar at the bottom of the reader tells you.
fn bar_row(ctx: &Rc<Ctx>, cfg: &crate::config::Config) -> adw::ExpanderRow {
    let bar = adw::ExpanderRow::builder().title(crate::i18n::t("The bar at the bottom")).subtitle(crate::i18n::t("What it tells as you point at the text")).build();
    bar.set_widget_name("bar-tells-row");
    for (id, name, about) in crate::statusbar::PARTS {
        let r = switch(ctx, &crate::i18n::t(name), &crate::i18n::t(about), cfg.bar_shows(id), Box::new(move |c, v| c.config.borrow_mut().set_bar_shows(id, v)));
        r.set_widget_name(&format!("bar-{id}"));
        bar.add_row(&r);
    }
    bar
}

/// What Today shows.
fn today_group(ctx: &Rc<Ctx>, cfg: &crate::config::Config) -> adw::PreferencesGroup {
    let g = adw::PreferencesGroup::builder().title(crate::i18n::t("What Today shows")).description(crate::i18n::t("Or right-click a card on Today, or press the Menu key in it, to hide it.")).build();
    for card in crate::config::TODAY_CARDS {
        let r = switch(ctx, &crate::i18n::t(card.name), &crate::i18n::t(card.about), cfg.shows(card.id), Box::new(|c, v| c.config.borrow_mut().set_shows(card.id, v)));
        r.set_widget_name(&format!("today-{}", card.id));
        g.add(&r);
    }
    let devs: Vec<_> = ctx.lib().of_kind(bible_sword::Kind::Devotional);
    if devs.len() > 1 {
        let names: Vec<String> = devs.iter().map(|m| m.description()).collect();
        let nr: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
        let which = adw::ComboRow::builder()
            .title(crate::i18n::t("Devotional"))
            .model(&gtk::StringList::new(&nr))
            .build();
        which.set_selected(
            devs.iter()
                .position(|m| m.name == cfg.devotional)
                .unwrap_or(0) as u32,
        );
        let c = ctx.clone();
        let ids: Vec<String> = devs.iter().map(|m| m.name.clone()).collect();
        which.connect_selected_notify(move |r| {
            c.config.borrow_mut().devotional = ids[r.selected() as usize].clone();
            c.save_config();
            c.refresh_all();
        });
        g.add(&which);
    }
    g
}

/// Which church calendar Today follows.
fn calendar_group(ctx: &Rc<Ctx>, cfg: &crate::config::Config) -> adw::PreferencesGroup {
    let g = adw::PreferencesGroup::builder()
        .title(crate::i18n::t("Church calendar"))
        .build();
    let names: Vec<&str> = Tradition::all().iter().map(|(_, n)| *n).collect();
    let trad = adw::ComboRow::builder()
        .title(crate::i18n::t("Tradition"))
        .subtitle(crate::i18n::t("Sets the date of Easter and which feasts appear on Today"))
        .model(&gtk::StringList::new(&names.iter().map(|n| crate::i18n::ts(n)).collect::<Vec<_>>()))
        .build();
    trad.set_selected(
        names
            .iter()
            .position(|n| n.eq_ignore_ascii_case(&cfg.tradition))
            .unwrap_or(0) as u32,
    );
    let c = ctx.clone();
    trad.connect_selected_notify(move |r| {
        c.config.borrow_mut().tradition = Tradition::all()[r.selected() as usize].1.to_string();
        c.save_config();
        c.refresh_all();
    });
    g.add(&trad);
    g
}

/// Download options under the sources.
fn download_options_group(ctx: &Rc<Ctx>, cfg: &crate::config::Config) -> adw::PreferencesGroup {
    let g = adw::PreferencesGroup::new();
    g.add(&switch(
        ctx,
        &crate::i18n::t("Show the legal notice in Downloads"),
        &crate::i18n::t("A reminder that religious texts are restricted in some countries"),
        cfg.legal_notice,
        Box::new(|c, v| {
            let mut cfg = c.config.borrow_mut();
            cfg.legal_notice = v;
            // turning it on again shows it again, even if it was read
            if v {
                cfg.dismissed_tips.retain(|t| t != "legal");
            }
        }),
    ));
    g
}

/// Update checks.
fn updates_group(ctx: &Rc<Ctx>, cfg: &crate::config::Config) -> adw::PreferencesGroup {
    let g = adw::PreferencesGroup::builder().title(crate::i18n::t("Updates")).build();
    g.add(&switch(
        ctx,
        &crate::i18n::t("Check for updates"),
        &crate::i18n::t("Once a day, ask GitHub whether a new version is out. Nothing else is sent"),
        cfg.check_updates,
        Box::new(|c, v| c.config.borrow_mut().check_updates = v),
    ));
    let now = adw::ActionRow::builder()
        .title(crate::i18n::t("Check now"))
        .subtitle(crate::i18n::t("You have version {}").replace("{}", crate::update::CURRENT))
        .activatable(true)
        .build();
    let busy = crate::loader::new(28);
    busy.set_visible(false);
    now.add_suffix(&busy);
    now.add_suffix(&gtk::Image::from_icon_name("view-refresh-symbolic"));
    let c = ctx.clone();
    now.connect_activated(move |row| {
        let Some(banner) = c.update_banner.get() else { return };
        busy.set_visible(true);
        row.set_subtitle(&crate::i18n::t("Checking…"));
        let (row, busy) = (row.clone(), busy.clone());
        crate::update::check(
            &c,
            banner,
            true,
            Some(Box::new(move |msg| {
                busy.set_visible(false);
                row.set_subtitle(&msg);
            })),
        );
    });
    g.add(&now);
    g
}

/// Read aloud: the desktop's voice for any translation, and recordings.
fn read_aloud_group(ctx: &Rc<Ctx>, cfg: &crate::config::Config) -> adw::PreferencesGroup {
    let g = adw::PreferencesGroup::builder().title(crate::i18n::t("Read aloud")).build();
    let have = crate::speech::available();
    let on = adw::SwitchRow::builder()
        .title(crate::i18n::t("Read the Bible aloud"))
        .subtitle(if have {
            crate::i18n::t("A button in the player reads any translation, verse by verse, and follows along")
        } else {
            crate::i18n::t("Needs the desktop's speech (speech-dispatcher), which isn't running here")
        })
        .active(cfg.read_aloud && have)
        .sensitive(have)
        .build();
    on.set_widget_name("read-aloud");
    let c = ctx.clone();
    on.connect_active_notify(move |r| {
        c.config.borrow_mut().read_aloud = r.is_active();
        c.save_config();
    });
    g.add(&on);
    // voices: the language's own first, then each one there is
    let mut reads = vec![cfg.language.clone()];
    reads.extend(ctx.lib().of_kind(bible_sword::Kind::Bible).iter().map(|m| m.lang()));
    reads.retain(|l| !l.is_empty());
    let voices = if have { crate::speech::to_choose(crate::speech::voices(), &cfg.voice, &reads) } else { vec![] };
    let mut names = vec![crate::i18n::t("Chosen for each Bible's language")];
    names.extend(voices.iter().map(|v| v.label()));
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let voice = adw::ComboRow::builder().title(crate::i18n::t("Voice")).model(&gtk::StringList::new(&refs)).build();
    voice.set_widget_name("voice");
    // (there can be a hundred languages: typing finds one)
    voice.set_enable_search(true);
    voice.set_expression(Some(gtk::PropertyExpression::new(gtk::StringObject::static_type(), None::<gtk::Expression>, "string")));
    voice.set_selected(voices.iter().position(|v| v.name == cfg.voice).map_or(0, |i| i as u32 + 1));
    voice.set_sensitive(have && !voices.is_empty());
    let c = ctx.clone();
    voice.connect_selected_notify(move |r| {
        let i = r.selected() as usize;
        let picked = i.checked_sub(1).and_then(|i| voices.get(i)).map(|v| (v.name.clone(), v.language.clone())).unwrap_or_default();
        {
            let mut c = c.config.borrow_mut();
            (c.voice, c.voice_lang) = picked;
        }
        c.save_config();
    });
    g.add(&voice);
    let speed = adw::ActionRow::builder().title(crate::i18n::t("Speed")).build();
    let scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, -60.0, 60.0, 10.0);
    scale.set_value(f64::from(cfg.speech_rate));
    scale.set_draw_value(false);
    scale.set_width_request(220);
    scale.set_valign(gtk::Align::Center);
    scale.add_mark(0.0, gtk::PositionType::Bottom, None);
    scale.update_property(&[gtk::accessible::Property::Label(&crate::i18n::t("Speed"))]);
    let slower = gtk::Label::new(Some(&crate::i18n::t("Slower")));
    slower.add_css_class("caption");
    let faster = gtk::Label::new(Some(&crate::i18n::t("Faster")));
    faster.add_css_class("caption");
    speed.add_suffix(&slower);
    speed.add_suffix(&scale);
    speed.add_suffix(&faster);
    speed.set_sensitive(have);
    let c = ctx.clone();
    scale.connect_value_changed(move |s| {
        c.config.borrow_mut().speech_rate = s.value().round() as i32;
        c.save_config();
    });
    g.add(&speed);
    g.add(&switch(
        ctx,
        &crate::i18n::t("Use recordings when there are some"),
        &crate::i18n::t("A real reader's voice for the Berean Standard Bible, downloaded a chapter at a time"),
        cfg.use_recordings,
        Box::new(|c, v| c.config.borrow_mut().use_recordings = v),
    ));
    g
}

/// Import: the move from e-Sword, theWord, MySword, Xiphos or BibleTime.
fn import_group(ctx: &Rc<Ctx>) -> adw::PreferencesGroup {
    let g = adw::PreferencesGroup::new();
    let row = adw::ActionRow::builder()
        .title(crate::i18n::t("Bring your Bible study over"))
        .subtitle(crate::i18n::t("Notes, topic notes and verse lists from e-Sword, theWord, MySword, Xiphos or BibleTime, from your Windows drive, your home folder or a USB stick. Works on a copy; the originals aren't changed"))
        .activatable(true)
        .build();
    row.set_widget_name("import");
    row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
    let c = ctx.clone();
    row.connect_activated(move |r| {
        if let Some(d) = r.ancestor(adw::Dialog::static_type()).and_downcast::<adw::Dialog>() {
            d.close();
        }
        c.open_import();
    });
    g.add(&row);
    g
}

/// Test mode: each start like a new install. The switch lives in the real
/// settings folder (see `fresh`), so it isn't a setting of the profile.
fn testing_group(ctx: &Rc<Ctx>) -> adw::PreferencesGroup {
    let g = adw::PreferencesGroup::builder().title(crate::i18n::t("For testing")).build();
    let row = adw::SwitchRow::builder()
        .title(crate::i18n::t("Start like a new install each time"))
        .subtitle(crate::i18n::t(
            "Each start uses an empty profile, with a made-up e-Sword, Xiphos and BibleTime to bring over, so the welcome and the move from Windows can be tried again. Your own Bibles, notes and settings stay as they are",
        ))
        .active(crate::fresh::is_on())
        .build();
    row.set_widget_name("start-fresh");
    let c = ctx.clone();
    row.connect_active_notify(move |r| {
        let on = r.is_active();
        match crate::fresh::set(on) {
            Ok(()) if on => c.toast(&crate::i18n::t("Next time Bible opens, it starts like a new install")),
            Ok(()) => c.toast(&crate::i18n::t("Next time Bible opens, it opens with your own Bibles and notes")),
            Err(e) => c.toast(&format!("Couldn't change it: {e}")),
        }
    });
    g.add(&row);
    g
}

/// The About group: version and links.
fn about_group(ctx: &Rc<Ctx>) -> adw::PreferencesGroup {
    let g = adw::PreferencesGroup::new();
    let logs = adw::ActionRow::builder()
        .title(crate::i18n::t("Open log folder"))
        .subtitle(crate::i18n::t("Crash reports and errors, for reporting problems"))
        .activatable(true)
        .build();
    logs.add_suffix(&gtk::Image::from_icon_name("folder-open-symbolic"));
    let c = ctx.clone();
    logs.connect_activated(move |_| c.launch(&crate::log::dir()));
    let report = adw::ActionRow::builder()
        .title(crate::i18n::t("Problem report…"))
        .subtitle(crate::i18n::t("What happened before a problem, to read, then save or copy and send yourself"))
        .activatable(true)
        .build();
    report.set_widget_name("problem-report-row");
    report.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
    let c = ctx.clone();
    report.connect_activated(move |_| {
        crate::report::open(&c);
    });
    let keep = adw::SwitchRow::builder()
        .title(crate::i18n::t("Keep a record for problem reports"))
        .subtitle(crate::i18n::t("The buttons you press and the pages and passages you open, in the log on this computer. Never what you type, and never sent"))
        .active(ctx.config.borrow().record_actions)
        .build();
    keep.set_widget_name("record-actions");
    let c = ctx.clone();
    keep.connect_active_notify(move |r| {
        c.config.borrow_mut().record_actions = r.is_active();
        c.save_config();
        crate::report::set_on(r.is_active());
    });
    let about = adw::ActionRow::builder()
        .title(crate::i18n::t("About Bible"))
        .subtitle(concat!(
            "Version ",
            env!("CARGO_PKG_VERSION"),
            " · GPL-3.0-or-later"
        ))
        .activatable(true)
        .build();
    about.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
    let c = ctx.clone();
    about.connect_activated(move |_| c.go("about"));
    g.add(&about);
    g.add(&report);
    g.add(&keep);
    g.add(&logs);
    g
}

/// A switch row that saves its setting and refreshes the app when flipped.
fn switch(ctx: &Rc<Ctx>, title: &str, sub: &str, val: bool, f: Box<dyn Fn(&Ctx, bool)>) -> adw::SwitchRow {
    let r = adw::SwitchRow::builder().title(title).subtitle(sub).active(val).build();
    let c = ctx.clone();
    r.connect_active_notify(move |r| {
        f(&c, r.is_active());
        c.save_config();
        c.refresh_all();
    });
    r
}

/// The highlight colours: each one's name and colour, and one more to add.
fn palette_rows(ctx: &Rc<Ctx>, pal: &adw::ExpanderRow) {
    use crate::i18n::t;
    let rows: Rc<RefCell<Vec<gtk::Widget>>> = Rc::default();
    let fill: Rc<RefCell<Option<Box<dyn Fn()>>>> = Rc::default();
    let again = {
        // (weak: the rows' own buttons call this)
        let f = Rc::downgrade(&fill);
        move || {
            let f = f.clone();
            gtk::glib::idle_add_local_once(move || {
                if let Some(f) = f.upgrade() {
                    if let Some(f) = f.borrow().as_ref() {
                        f();
                    }
                }
            });
        }
    };
    let changed = |c: &Rc<Ctx>| {
        c.palette_changed();
        // this window shows it already
        c.prefs_stale.set(false);
        c.refresh_one("bible");
        c.refresh_one("notes");
    };
    let menu = |hex: &str, label: &str, inside: &gtk::Box| {
        for m in [gtk::Box::set_margin_start, gtk::Box::set_margin_end, gtk::Box::set_margin_top, gtk::Box::set_margin_bottom] {
            m(inside, 8);
        }
        let b = gtk::MenuButton::builder()
            .child(&crate::hexbox::dot(20, hex.to_string(), false))
            .valign(gtk::Align::Center)
            .css_classes(["flat"])
            .popover(&gtk::Popover::builder().child(inside).build())
            .build();
        b.set_tooltip_text(Some(label));
        b.update_property(&[gtk::accessible::Property::Label(label)]);
        b
    };
    let (c, pal_w) = (ctx.clone(), pal.downgrade());
    let draw = move || {
        let Some(pal) = pal_w.upgrade() else { return };
        for r in rows.borrow_mut().drain(..) {
            pal.remove(&r);
        }
        let palette = c.config.borrow().palette.clone();
        let usual = crate::config::default_palette();
        let classic = c.config.borrow().colour_set == crate::colours::CLASSIC_SET;
        for col in palette {
            let id = col.id.clone();
            let e = adw::EntryRow::builder().title(col.hex.to_uppercase()).text(&col.name).show_apply_button(true).build();
            e.set_widget_name(&format!("palette-{id}"));
            let inside = gtk::Box::new(gtk::Orientation::Vertical, 8);
            let b = menu(&col.hex, &t("Change the colour"), &inside);
            let (cc, i2, face, row) = (c.clone(), id.clone(), b.downgrade(), e.downgrade());
            let (own_root, own) = crate::hexbox::HexBox::new("palette", move |hex| {
                if let Some(p) = cc.config.borrow_mut().palette.iter_mut().find(|p| p.id == i2) {
                    p.hex = hex.to_string();
                }
                if let Some(b) = face.upgrade() {
                    b.set_child(Some(&crate::hexbox::dot(20, hex.to_string(), false)));
                }
                if let Some(r) = row.upgrade() {
                    r.set_title(&hex.to_uppercase());
                }
                changed(&cc);
            });
            own.show(Some(&col.hex), &col.hex);
            inside.append(&own_root);
            // one of the usual ones goes back; one of your own can go
            let first = crate::colours::HIGHLIGHTS.iter().find(|h| h.0 == id).map(|h| if classic { h.2 } else { h.1 });
            let last = gtk::Button::builder().label(t(if first.is_some() { "Put the Usual Colour Back" } else { "Remove This Colour" })).css_classes(["flat"]).build();
            last.set_widget_name("palette-last");
            if first.is_none() {
                last.set_tooltip_text(Some(&t("Verses highlighted in it keep the colour")));
            }
            let (cc, i2, again) = (c.clone(), id.clone(), again.clone());
            last.connect_clicked(move |b| {
                if let Some(p) = b.ancestor(gtk::Popover::static_type()).and_downcast::<gtk::Popover>() {
                    p.popdown();
                }
                {
                    let mut cfg = cc.config.borrow_mut();
                    match first {
                        Some(h) => cfg.palette.iter_mut().filter(|p| p.id == i2).for_each(|p| p.hex = h.to_string()),
                        None => cfg.palette.retain(|p| p.id != i2),
                    }
                }
                changed(&cc);
                again();
            });
            if first.is_some() || !usual.iter().any(|u| u.id == id) {
                inside.append(&last);
            }
            e.add_prefix(&b);
            let (cc, i2) = (c.clone(), id.clone());
            e.connect_apply(move |e| {
                let name = e.text().trim().to_string();
                if !name.is_empty() {
                    if let Some(p) = cc.config.borrow_mut().palette.iter_mut().find(|p| p.id == i2) {
                        p.name = name;
                    }
                    cc.save_config();
                }
            });
            pal.add_row(&e);
            rows.borrow_mut().push(e.upcast());
        }
        let add = adw::ActionRow::builder().title(t("Add a colour of your own")).build();
        let inside = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let plus = menu("#0f8b8d", &t("Add a colour of your own"), &inside);
        plus.set_child(None::<&gtk::Widget>);
        plus.set_icon_name("list-add-symbolic");
        let (cc, again) = (c.clone(), again.clone());
        let (own_root, _) = crate::hexbox::HexBox::new("palette-new", move |hex| {
            cc.config.borrow_mut().own_colour(hex);
            changed(&cc);
            again();
        });
        inside.append(&own_root);
        add.add_suffix(&plus);
        add.set_activatable_widget(Some(&plus));
        pal.add_row(&add);
        rows.borrow_mut().push(add.upcast());
    };
    draw();
    *fill.borrow_mut() = Some(Box::new(draw));
    // kept by the row it fills
    unsafe { pal.set_data("fill", fill) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{descendants, gtk_test, has_text};

    fn switch_titled(root: &gtk::Widget, title: &str) -> adw::SwitchRow {
        descendants(root)
            .into_iter()
            .filter_map(|w| w.downcast::<adw::SwitchRow>().ok())
            .find(|r| r.title() == title)
            .unwrap_or_else(|| panic!("no switch {title}"))
    }

    #[test]
    fn preferences_open_as_a_dialog_over_the_window() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let p = Prefs::new(&ctx);
            let win = gtk::Window::new();
            win.present();
            assert!(p.present(win.upcast_ref()), "shown as a dialog, not a page");
            crate::testutil::pump();
            assert!(p.dialog.parent().is_some());
            assert!(p.present(win.upcast_ref()), "a second call doesn't open it twice");
            p.dialog.close();
            // it goes away in its own time: the window closed under it crashed
            // GTK now and then (twice in CI, 27 December 2026)
            for _ in 0..100 {
                if p.dialog.parent().is_none() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
                crate::testutil::pump();
            }
            assert!(p.dialog.parent().is_none(), "it closes");
            win.close();
        });
    }

    /// Each preferences group under `w`, in order: its title, and whether
    /// each of `rows` is in it.
    fn groups_of(w: &gtk::Widget) -> Vec<adw::PreferencesGroup> {
        let mut out = vec![];
        if let Some(g) = w.downcast_ref::<adw::PreferencesGroup>() {
            out.push(g.clone());
            return out;
        }
        let mut c = w.first_child();
        while let Some(ch) = c {
            out.extend(groups_of(&ch));
            c = ch.next_sibling();
        }
        out
    }

    #[test]
    fn each_setting_is_where_you_would_look_for_it() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let p = Prefs::new(&ctx);
            let page = |n: &str| {
                p.dialog.set_visible_page_name(n);
                groups_of(p.dialog.visible_page().unwrap().upcast_ref())
            };
            let titles = |gs: &[adw::PreferencesGroup]| gs.iter().map(|g| g.title().to_string()).collect::<Vec<_>>();
            let general = page("general");
            assert_eq!(titles(&general), ["", "For children", "", "Updates"]);
            let look = page("look");
            assert_eq!(titles(&look), ["Colour", "When it opens", "While it works"]);
            let reading = page("reading");
            assert_eq!(titles(&reading), ["Text", "Reader", "Read aloud"]);
            // the owner: "too many options in general"
            for n in ["general", "look", "reading", "notes", "today", "downloads", "help"] {
                let rows = page(n).iter().flat_map(|g| descendants(g.upcast_ref())).filter(|w| w.is::<adw::ActionRow>() && w.ancestor(adw::ExpanderRow::static_type()).is_none()).count();
                assert!((1..=14).contains(&rows), "{n} has {rows}");
            }
            let in_group = |gs: &[adw::PreferencesGroup], t: &str, row: &str| {
                gs.iter().find(|g| g.title() == t).is_some_and(|g| has_text(g.upcast_ref(), row))
            };
            // the app as a whole, on General
            assert!(in_group(&general, "", "Work offline"));
            assert!(in_group(&general, "", "Feature tips"), "tips aren't about reading");
            for r in ["Style", "Accent colour", "Colours", "Classic typography"] {
                assert!(in_group(&look, "Colour", r), "{r}");
            }
            assert!(in_group(&look, "When it opens", "Opening picture"));
            assert!(in_group(&look, "When it opens", "Startup sound"));
            assert!(in_group(&look, "While it works", "Loading animation"));
            assert!(in_group(&page("notes"), "", "Notes folder") && in_group(&page("notes"), "", "Highlight colours"));
            assert!(in_group(&page("help"), "", "Problem report…"));
            // the articles are with the rest of what you have, on Downloads
            assert!(!page("downloads").iter().any(|g| has_text(g.upcast_ref(), "Book introductions")));
            // the text and the reader, on Reading
            for r in ["Text size", "Verse numbers", "Words of Christ in red", "Show the Apocrypha / Deuterocanon"] {
                assert!(in_group(&reading, "Text", r), "{r}");
            }
            assert!(in_group(&reading, "Reader", "Reading trail"));
            assert!(in_group(&reading, "Reader", "The bar at the bottom"));
            assert!(!reading.iter().any(|g| has_text(g.upcast_ref(), "Feature tips") || has_text(g.upcast_ref(), "Accent colour")));
        });
    }

    /// The group leader: − and + did nothing. The size went by way of 15,
    /// which put the row back to 15 before its own number was read.
    #[test]
    fn the_text_size_row_changes_the_size() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let p = Prefs::new(&ctx);
            p.dialog.set_visible_page_name("reading");
            let page: gtk::Widget = p.dialog.visible_page().unwrap().upcast();
            let row = descendants(&page).into_iter().find_map(|w| w.downcast::<adw::SpinRow>().ok()).unwrap();
            row.set_value(18.0);
            assert_eq!((ctx.config.borrow().text_size, row.value()), (18.0, 18.0));
            ctx.zoom(1);
            assert_eq!(row.value(), 19.0, "and follows Ctrl +");
        });
    }

    #[test]
    fn the_reading_trail_switch_is_saved_and_hides_the_trail() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let p = Prefs::new(&ctx);
            let bar = crate::trail::bar(&ctx);
            ctx.push_trail(&bible_core::refs::Ref::new("John", 1, 1));
            ctx.push_trail(&bible_core::refs::Ref::new("Rev", 5, 6));
            assert!(bar.is_visible());
            p.dialog.set_visible_page_name("reading");
            let page: gtk::Widget = p.dialog.visible_page().unwrap().upcast();
            let row = crate::ctx::find_named(&page, "show-trail").and_downcast::<adw::SwitchRow>().expect("the Reading trail switch");
            assert!(row.is_active(), "on by default");
            row.set_active(false);
            assert!(!ctx.config.borrow().show_trail);
            assert!(!bar.is_visible(), "the trail goes at once");
            row.set_active(true);
            assert!(bar.is_visible());
        });
    }

    #[test]
    fn one_colours_setting_switches_the_whole_app_and_is_saved() {
        gtk_test(|| {
            let _l = crate::colours::lock();
            let ctx = crate::testutil::ctx();
            crate::theme::load_css(&ctx);
            let p = Prefs::new(&ctx);
            p.dialog.set_visible_page_name("look");
            let page: gtk::Widget = p.dialog.visible_page().unwrap().upcast();
            let row = crate::ctx::find_named(&page, "colour-set").and_downcast::<adw::SwitchRow>().expect("the Colours setting, under Look");
            assert!(!row.is_active(), "the rainbow by default");
            row.set_active(true);
            let safe = (crate::colours::distance(0.5), crate::colours::themes(), crate::colours::word());
            let notes = Rc::new(std::cell::Cell::new(0));
            let n = notes.clone();
            ctx.on_colours(move || n.set(n.get() + 1));
            row.set_active(false);
            assert_eq!(ctx.config.borrow().colour_set, "classic", "saved");
            assert!(crate::colours::classic());
            assert_ne!(crate::colours::distance(0.5), safe.0, "the drawings");
            assert_ne!(crate::colours::themes(), safe.1, "the themes");
            assert_ne!(crate::colours::word(), safe.2, "a searched word");
            assert_eq!(ctx.config.borrow().palette[0].hex, "#f5c211", "the highlights");
            assert!(crate::theme::distance_key_css().contains(&format!("rgb({},", (crate::colours::distance(0.0).0 * 255.0).round())), "the reader's key");
            assert!(crate::theme::fasting_css().contains(".fast-strict { background: alpha(#c01c28"), "the fasting calendar");
            assert_eq!(crate::colours::group("Law"), (0.85, 0.55, 0.35), "the parts of the Bible");
            assert_eq!(notes.get(), 1, "every drawing is told to draw again");
            row.set_active(true);
            assert!(!crate::colours::classic());
            assert_eq!(ctx.config.borrow().palette[0].hex, "#f0e442");
            assert!(crate::theme::fasting_css().contains(".fast-strict { background: alpha(#cc3311"));
            assert_eq!((crate::colours::distance(0.5), crate::colours::themes(), crate::colours::word()), safe, "and back");
        });
    }

    #[test]
    fn preferences_is_wide_enough_for_its_choices() {
        gtk_test(|| {
            let p = Prefs::new(&crate::testutil::ctx());
            // fixed floors, so the dialog never goes back to libadwaita's
            // 640 px and 600 px rows, where choices were cut to "Clas…"
            assert!(p.dialog.content_width() >= 860, "the dialog is at least 860 px wide");
            assert_eq!(p.dialog.content_width(), PREFS_WIDTH);
            for name in ["general", "look", "reading", "notes", "today", "downloads", "help"] {
                p.dialog.set_visible_page_name(name);
                let page: gtk::Widget = p.dialog.visible_page().unwrap().upcast();
                let clamps: Vec<adw::Clamp> = crate::testutil::descendants(&page).into_iter().filter_map(|w| w.downcast::<adw::Clamp>().ok()).collect();
                assert!(!clamps.is_empty(), "{name}: the rows sit in a clamp");
                assert!(clamps.iter().all(|c| c.maximum_size() == PREFS_ROWS_WIDTH && c.maximum_size() >= 740), "{name}: rows may grow to at least 740 px, past libadwaita's 600");
            }
        });
    }

    #[test]
    fn preferences_has_seven_pages() {
        gtk_test(|| {
            let p = Prefs::new(&crate::testutil::ctx());
            for n in ["look", "reading", "notes", "today", "downloads", "help", "general"] {
                p.dialog.set_visible_page_name(n);
                assert_eq!(p.dialog.visible_page_name().as_deref(), Some(n));
                assert!(p.dialog.visible_page().is_some_and(|pg| !pg.title().is_empty()), "{n} has a title");
            }
        });
    }

    #[test]
    fn a_friend_is_switched_on_and_chosen() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let g = children_group(&ctx, &ctx.config.borrow().clone());
            let told = Rc::new(std::cell::Cell::new(0));
            let n = told.clone();
            *ctx.friend.borrow_mut() = Some(Box::new(move || n.set(n.get() + 1)));
            let on = crate::ctx::find_named(g.upcast_ref(), "friend-on").and_downcast::<adw::SwitchRow>().unwrap();
            assert!(!on.is_active() && !ctx.config.borrow().children, "both off to start with");
            let lion = crate::ctx::find_named(g.upcast_ref(), "friend-lion").and_downcast::<gtk::ToggleButton>().unwrap();
            on.set_active(true);
            lion.set_active(true);
            let c = crate::config::Config::load();
            assert!(c.friend && c.friend_is == "lion" && told.get() >= 2, "saved, and shown at once");
            on.set_active(false);
            let mut c = ctx.config.borrow_mut();
            c.friend_is = "raven".into();
            drop(c);
            ctx.save_config();
        });
    }

    #[test]
    fn what_the_bar_tells_can_be_switched_off() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let row = bar_row(&ctx, &ctx.config.borrow().clone());
            let words = crate::ctx::find_named(row.upcast_ref(), "bar-words").and_downcast::<adw::SwitchRow>().unwrap();
            assert!(words.is_active() && ctx.config.borrow().bar_shows("words"), "on by default");
            words.set_active(false);
            assert!(!crate::config::Config::load().bar_shows("words"), "saved");
            assert!(ctx.config.borrow().bar_shows("names"), "the rest stay");
            words.set_active(true);
            assert!(ctx.config.borrow().bar_shows("words"));
        });
    }

    #[test]
    fn working_offline_is_saved() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let g = general_group(&ctx, &ctx.config.borrow().clone());
            let off = switch_titled(g.upcast_ref(), "Work offline");
            let was = ctx.config.borrow().offline;
            off.set_active(!was);
            assert_eq!(ctx.config.borrow().offline, !was);
            assert_eq!(crate::config::Config::load().offline, !was, "written to disk");
            off.set_active(was);
        });
    }

    #[test]
    fn the_language_choice_is_saved() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let g = general_group(&ctx, &ctx.config.borrow().clone());
            let lang = descendants(g.upcast_ref()).into_iter().find_map(|w| w.downcast::<adw::ComboRow>().ok()).unwrap();
            lang.set_selected(1);
            assert_eq!(ctx.config.borrow().language, "en");
            lang.set_selected(0);
            assert_eq!(ctx.config.borrow().language, "");
        });
    }

    #[test]
    fn a_switch_saves_and_reports_its_value() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let r = switch(&ctx, "Verse numbers", "", true, Box::new(|c, v| c.config.borrow_mut().verse_numbers = v));
            r.set_active(false);
            assert!(!ctx.config.borrow().verse_numbers);
            r.set_active(true);
            assert!(ctx.config.borrow().verse_numbers);
        });
    }

    #[test]
    fn every_group_has_its_controls() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let cfg = ctx.config.borrow().clone();
            assert!(has_text(today_group(&ctx, &cfg).upcast_ref(), "Daily devotional"));
            assert!(!calendar_group(&ctx, &cfg).title().is_empty());
            assert!(updates_group(&ctx, &cfg).title().contains("Updates"));
            let _ = download_options_group(&ctx, &cfg);
            let _ = about_group(&ctx);
            assert!(has_text(import_group(&ctx).upcast_ref(), "Bring your Bible study over"));
        });
    }

    #[test]
    fn test_mode_can_be_switched_on_and_off_in_preferences() {
        gtk_test(|| {
            let _turn = crate::fresh::SWITCH.lock().unwrap_or_else(|e| e.into_inner());
            let _ = crate::fresh::set(false);
            let ctx = crate::testutil::ctx();
            let g = testing_group(&ctx);
            assert!(has_text(g.upcast_ref(), "Start like a new install each time"));
            let row = crate::testutil::descendants(g.upcast_ref())
                .into_iter()
                .find_map(|w| w.downcast::<adw::SwitchRow>().ok().filter(|r| r.widget_name() == "start-fresh"))
                .expect("the switch");
            assert!(!row.is_active(), "off unless turned on");
            row.set_active(true);
            assert!(crate::fresh::is_on(), "on for the next start");
            row.set_active(false);
            assert!(!crate::fresh::is_on());
        });
    }

    #[test]
    fn sources_are_listed_and_can_be_switched_off() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let p = Prefs::new(&ctx);
            let n = ctx.config.borrow().sources.len();
            assert!(n > 0, "CrossWire and others by default");
            assert!(p.source_rows.borrow().len() >= n);
            let first = ctx.config.borrow().sources[0].name.clone();
            let row = switch_titled(p.sources_group.upcast_ref(), &first);
            row.set_active(false);
            assert!(!ctx.config.borrow().sources[0].enabled);
            row.set_active(true);
        });
    }

    #[test]
    fn the_style_applies_without_error() {
        gtk_test(|| {
            for s in ["light", "dark", "system", ""] {
                crate::theme::apply_style(s);
            }
        });
    }

    #[test]
    fn the_preview_galleries_fit_a_narrow_dialog() {
        gtk_test(|| {
            let g = crate::gallery::gallery("The opening picture", "Click one", crate::splash::STYLES.iter().map(|s| (s.0, s.1)).collect(), "", |id| crate::splash::thumbnail(id, 132, 92).upcast(), |_| {});
            let (min, _, _, _) = g.measure(gtk::Orientation::Horizontal, -1);
            // the dialog's content is about 600 px at most and can be narrower;
            // the tiles wrap rather than push the page wider
            assert!(min <= 420, "narrowest {min} px");
        });
    }


    #[test]
    fn a_highlight_colour_is_changed_by_its_code_added_and_taken_away() {
        use crate::testutil::{find_named, gtk_test, pump};
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let pal = adw::ExpanderRow::builder().title("Colours").expanded(true).build();
            palette_rows(&ctx, &pal);
            let win = crate::testutil::in_window(&pal);
            let on: &gtk::Widget = pal.upcast_ref();
            // in the menu of one row
            let part = |row: &str, name: &str| {
                let r = find_named(on, row).unwrap_or_else(|| panic!("{row}"));
                find_named(&r, name).unwrap_or_else(|| panic!("{row}: {name}"))
            };
            let settle = || (0..6).for_each(|_| pump());
            let hex = |id: &str| ctx.config.borrow().palette.iter().find(|c| c.id == id).map(|c| c.hex.clone());
            part("palette-promises", "palette-code").downcast::<gtk::Entry>().unwrap().set_text("#0F8B8D");
            settle();
            assert_eq!(hex("promises").as_deref(), Some("#0f8b8d"));
            part("palette-promises", "palette-last").downcast::<gtk::Button>().unwrap().emit_clicked();
            settle();
            assert_eq!(hex("promises").as_deref(), Some("#f5c211"), "the usual one back");
            find_named(on, "palette-new-code").and_downcast::<gtk::Entry>().unwrap().set_text("123456");
            settle();
            assert_eq!(hex("own-123456").as_deref(), Some("#123456"));
            part("palette-own-123456", "palette-last").downcast::<gtk::Button>().unwrap().emit_clicked();
            settle();
            assert!(hex("own-123456").is_none() && find_named(on, "palette-own-123456").is_none());
            win.close();
        });
    }
}
