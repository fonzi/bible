//! For children: Open Bible Stories, a picture and a few words at a time, and
//! a Bible of their own in easy words and large letters. In the sidebar once
//! it's switched on in Preferences.

use crate::ctx::{sidebar_button, Ctx, Section};
use crate::i18n::t;
use crate::stories::{self, Story};
use adw::prelude::*;
use bible_core::Ref;
use gtk::{gdk, gio, glib};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

/// The Bible in Basic English: the whole Bible in about a thousand words.
const EASY: &str = "BBE";
const ICON: &str = "starred-symbolic";

pub struct Children {
    ctx: Rc<Ctx>,
    me: RefCell<Weak<Children>>,
    root: adw::ToolbarView,
    stack: gtk::Stack,
    stories_t: gtk::ToggleButton,
    bible_t: gtk::ToggleButton,
    back: gtk::Button,
    listen: gtk::Button,
    title: adw::WindowTitle,
    list: gtk::Box,
    // one story
    story: RefCell<Option<Story>>,
    page: Cell<usize>,
    picture: gtk::Picture,
    words: gtk::Label,
    prev: gtk::Button,
    next: gtk::Button,
    count: gtk::Label,
    after: gtk::Box,
    // their Bible
    verses: gtk::Box,
    scroll: gtk::ScrolledWindow,
    under: gtk::Box,
    // reading aloud
    speaker: crate::speech::Speaker,
    playing: RefCell<Option<Rc<crate::audio::Playback>>>,
    /// the page follows the reading till you turn it yourself
    follows: Cell<bool>,
    asked: Cell<u64>,
    /// a recording is on its way, to be read when it's here
    coming: Cell<bool>,
    /// the first pictures were all here when the list was made
    whole: Cell<bool>,
    /// what the page shows: made again only when that changes
    shows: RefCell<String>,
}

fn big(icon: &str, label: &str, id: &str) -> gtk::Button {
    let b = gtk::Button::builder().icon_name(icon).tooltip_text(t(label)).valign(gtk::Align::Center).css_classes(["circular", "kid-turn"]).build();
    b.update_property(&[gtk::accessible::Property::Label(&t(label))]);
    b.set_widget_name(id);
    b
}

fn clear(b: &gtk::Box) {
    while let Some(c) = b.first_child() {
        b.remove(&c);
    }
}

impl Children {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<Children> {
        let header = adw::HeaderBar::new();
        header.pack_start(&sidebar_button(ctx));
        let back = gtk::Button::builder().icon_name("go-previous-symbolic").tooltip_text(t("Back to the stories")).visible(false).build();
        back.set_widget_name("kid-back");
        header.pack_start(&back);
        let title = adw::WindowTitle::new(&t("Stories"), "");
        let switch = gtk::Box::builder().css_classes(["linked"]).build();
        let stories_t = gtk::ToggleButton::with_label(&t("Stories"));
        let bible_t = gtk::ToggleButton::with_label(&t("Bible"));
        bible_t.set_group(Some(&stories_t));
        stories_t.set_active(true);
        stories_t.set_widget_name("kid-stories");
        bible_t.set_widget_name("kid-bible");
        switch.append(&stories_t);
        switch.append(&bible_t);
        header.set_title_widget(Some(&title));
        header.pack_end(&switch);
        let listen = gtk::Button::builder().child(&adw::ButtonContent::builder().icon_name("audio-headphones-symbolic").label(t("Read it to me")).build()).visible(false).build();
        listen.set_widget_name("kid-listen");
        header.pack_end(&listen);
        let stack = gtk::Stack::builder().transition_type(gtk::StackTransitionType::Crossfade).vhomogeneous(false).hhomogeneous(false).build();

        // the stories, by their first picture
        let list = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let sc = gtk::ScrolledWindow::builder().child(&list).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build();
        stack.add_named(&sc, Some("list"));

        // one of them
        let picture = gtk::Picture::builder().content_fit(gtk::ContentFit::Contain).can_shrink(true).vexpand(true).css_classes(["kid-picture"]).build();
        picture.set_widget_name("kid-picture");
        let words = gtk::Label::builder().wrap(true).justify(gtk::Justification::Left).xalign(0.0).selectable(false).css_classes(["kid-words", "scripture"]).build();
        words.set_widget_name("kid-words");
        let (prev, next) = (big("go-previous-symbolic", "The page before", "kid-prev"), big("go-next-symbolic", "The next page", "kid-next"));
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 18);
        row.append(&prev);
        picture.set_overflow(gtk::Overflow::Hidden);
        let frame = gtk::AspectFrame::builder().ratio(16.0 / 9.0).obey_child(false).hexpand(true).vexpand(true).child(&picture).build();
        row.append(&frame);
        row.append(&next);
        let count = gtk::Label::builder().css_classes(["dim-label", "numeric"]).build();
        let after = gtk::Box::builder().spacing(12).halign(gtk::Align::Center).build();
        let col = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(18).margin_top(12).margin_bottom(24).margin_start(24).margin_end(24).build();
        col.append(&row);
        // the words never push the picture about: a long page scrolls
        let say = gtk::ScrolledWindow::builder().child(&adw::Clamp::builder().maximum_size(820).child(&words).build()).hscrollbar_policy(gtk::PolicyType::Never).height_request(170).build();
        col.append(&say);
        col.append(&count);
        col.append(&after);
        stack.add_named(&col, Some("story"));

        // their Bible
        let verses = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(16).build();
        let under = gtk::Box::builder().spacing(12).margin_top(24).build();
        let text = gtk::Box::builder().orientation(gtk::Orientation::Vertical).margin_top(24).margin_bottom(48).margin_start(24).margin_end(24).build();
        text.append(&verses);
        text.append(&under);
        let scroll = gtk::ScrolledWindow::builder().child(&adw::Clamp::builder().maximum_size(860).child(&text).build()).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build();
        stack.add_named(&scroll, Some("bible"));
        let get = gtk::Box::builder().orientation(gtk::Orientation::Vertical).vexpand(true).build();
        stack.add_named(&get, Some("get"));

        let root = adw::ToolbarView::new();
        root.add_top_bar(&header);
        root.set_content(Some(&stack));
        let v = Rc::new(Children {
            ctx: ctx.clone(),
            me: RefCell::default(),
            root,
            stack,
            stories_t,
            bible_t,
            back,
            listen,
            title,
            list,
            story: RefCell::new(None),
            page: Cell::new(0),
            picture,
            words,
            prev,
            next,
            count,
            after,
            verses,
            scroll,
            under,
            speaker: crate::speech::Speaker::new(),
            playing: RefCell::new(None),
            follows: Cell::new(true),
            asked: Cell::new(0),
            coming: Cell::new(false),
            whole: Cell::new(false),
            shows: RefCell::default(),
        });
        *v.me.borrow_mut() = Rc::downgrade(&v);
        let on = |f: fn(&Rc<Children>)| {
            let w = Rc::downgrade(&v);
            move || {
                if let Some(v) = w.upgrade() {
                    f(&v);
                }
            }
        };
        for b in [&v.stories_t, &v.bible_t] {
            // (the one let go is told first, before the other is down)
            let f = on(|v| v.show());
            b.connect_toggled(move |b| {
                if b.is_active() {
                    f();
                }
            });
        }
        let f = on(|v| {
            v.quiet();
            v.story.replace(None);
            v.show();
        });
        v.back.connect_clicked(move |_| f());
        let f = on(|v| v.turn(-1));
        v.prev.connect_clicked(move |_| f());
        let f = on(|v| v.turn(1));
        v.next.connect_clicked(move |_| f());
        let f = on(|v| if v.is_reading() { v.quiet() } else { v.read_to_me() });
        v.listen.connect_clicked(move |_| f());
        // elsewhere, it's quiet
        let f = on(|v| v.quiet());
        v.root.connect_unmap(move |_| f());
        // the arrows turn the page, from wherever the keyboard is on it
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let w = Rc::downgrade(&v);
        keys.connect_key_pressed(move |_, k, _, m| {
            let Some(v) = w.upgrade().filter(|v| m.is_empty() && v.stack.visible_child_name().as_deref() == Some("story")) else { return glib::Propagation::Proceed };
            match k {
                gdk::Key::Left | gdk::Key::Page_Up => v.turn(-1),
                gdk::Key::Right | gdk::Key::Page_Down => v.turn(1),
                _ => return glib::Propagation::Proceed,
            }
            glib::Propagation::Stop
        });
        v.stack.add_controller(keys);
        v
    }

    fn easy(&self) -> Option<std::sync::Arc<bible_sword::Module>> {
        self.ctx.lib().get(EASY).filter(|m| m.is_readable())
    }

    /// What there is to show, in a word.
    fn state(&self) -> String {
        format!("{} {} {}", self.bible_t.is_active(), self.easy().is_some(), if stories::whole() { 2 } else { stories::have() as u8 })
    }

    /// Some pictures haven't come: stopped, or the connection went.
    fn the_rest(self: &Rc<Self>) -> gtk::Box {
        let b = gtk::Box::builder().spacing(12).halign(gtk::Align::Center).margin_top(18).build();
        b.append(&gtk::Label::builder().label(t("Some of the pictures aren’t here yet.")).css_classes(["dim-label"]).build());
        let get = gtk::Button::builder().label(t("Get the Rest")).valign(gtk::Align::Center).css_classes(["pill"]).build();
        get.set_widget_name("kid-rest");
        b.append(&get);
        b.append(&crate::jobs::strip("stories", Some(&get)));
        let w = self.me.borrow().clone();
        get.connect_clicked(move |_| {
            let w = w.clone();
            glib::spawn_future_local(async move {
                let r = gio::spawn_blocking(|| crate::jobs::run("stories", &t("Stories for children"), ICON, Some(stories::BYTES), stories::fetch)).await.unwrap_or_else(|_| Err("it stopped by itself".into()));
                let Some(v) = w.upgrade() else { return };
                if let Err(e) = r {
                    v.ctx.toast(&crate::ctx::download_error(&e));
                }
                if !v.bible_t.is_active() && v.story.borrow().is_none() {
                    v.show();
                }
            });
        });
        b
    }

    /// The page as it is now: stories or Bible, here or still to get.
    fn show(self: &Rc<Self>) {
        self.shows.replace(self.state());
        self.quiet();
        let bible = self.bible_t.is_active();
        self.back.set_visible(false);
        self.listen.set_visible(false);
        if bible {
            if self.easy().is_none() {
                return self.to_get(true);
            }
            self.fill_bible();
            self.stack.set_visible_child_name("bible");
            self.listen.set_visible(crate::speech::available());
            return;
        }
        if !stories::have() {
            return self.to_get(false);
        }
        if self.story.borrow().is_some() {
            return self.fill_story();
        }
        self.title.set_title(&t("Stories"));
        self.title.set_subtitle(&t("Fifty stories from the Bible, with pictures"));
        self.fill_list();
        self.stack.set_visible_child_name("list");
    }

    /// Nothing here yet: what it is, how large, and one button.
    fn to_get(self: &Rc<Self>, bible: bool) {
        self.title.set_title(&t(if bible { "Bible" } else { "Stories" }));
        self.title.set_subtitle("");
        let Some(b) = self.stack.child_by_name("get").and_downcast::<gtk::Box>() else { return };
        clear(&b);
        let (name, says, bytes, key) = if bible {
            ("An easy Bible", "The Bible in Basic English: the whole Bible in about a thousand easy words, in large letters. Public domain in the United States", 1_550_000, format!("module:{EASY}"))
        } else {
            ("Stories from the Bible", "Fifty stories with pictures, from the Creation to Jesus’ return, by unfoldingWord. Each can be read to you, in English", stories::BYTES, "stories".to_string())
        };
        let page = adw::StatusPage::builder().icon_name(if bible { "bibleapp-book-symbolic" } else { ICON }).title(t(name)).description(t(says)).vexpand(true).build();
        let col = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).halign(gtk::Align::Center).build();
        let get = gtk::Button::builder().label(format!("{} · {}", t("Get It"), bible_core::audio::size(bytes))).halign(gtk::Align::Center).css_classes(["pill", "suggested-action"]).build();
        get.set_widget_name("kid-get");
        let why = gtk::Label::builder().wrap(true).visible(false).css_classes(["error"]).build();
        why.set_widget_name("kid-why");
        col.append(&get);
        col.append(&crate::jobs::strip(&key, Some(&get)));
        col.append(&why);
        page.set_child(Some(&col));
        b.append(&page);
        let w = self.me.borrow().clone();
        get.connect_clicked(move |get| {
            get.set_sensitive(false);
            why.set_visible(false);
            let (w, get, why, key) = (w.clone(), get.clone(), why.clone(), key.clone());
            glib::spawn_future_local(async move {
                let r = gio::spawn_blocking(move || {
                    if bible {
                        crate::jobs::run(&key, "Bible in Basic English", "bibleapp-book-symbolic", Some(bytes), get_easy)
                    } else {
                        crate::jobs::run(&key, &t("Stories for children"), ICON, Some(bytes), stories::fetch)
                    }
                })
                .await
                .unwrap_or_else(|_| Err("it stopped by itself".into()));
                get.set_sensitive(true);
                let Some(v) = w.upgrade() else { return };
                match r {
                    Ok(()) if bible => {
                        v.ctx.rescan();
                        v.ctx.refresh_all();
                    }
                    // (only where they're what's shown: their Bible may be being read)
                    Ok(()) if v.bible_t.is_active() => {}
                    Ok(()) => v.show(),
                    Err(e) => {
                        why.set_text(&crate::ctx::download_error(&e));
                        why.set_visible(true);
                        // (the words came, and only a picture didn't: read on)
                        if !bible && stories::have() && !v.bible_t.is_active() {
                            v.show();
                        }
                    }
                }
            });
        });
        self.stack.set_visible_child_name("get");
    }

    fn fill_list(self: &Rc<Self>) {
        // (made before the pictures had come: again, now they may have)
        if self.list.first_child().is_some() && self.whole.get() {
            return;
        }
        clear(&self.list);
        let whole = stories::whole();
        self.whole.set(whole);
        if !whole {
            self.list.append(&self.the_rest());
        }
        let flow = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).homogeneous(true).min_children_per_line(2).max_children_per_line(5).row_spacing(16).column_spacing(16).margin_top(18).margin_bottom(18).margin_start(24).margin_end(24).build();
        flow.set_widget_name("kid-list");
        for n in 1..=stories::TITLES.len() {
            let Some(s) = stories::load(n) else { continue };
            let col = gtk::Box::new(gtk::Orientation::Vertical, 6);
            let pic = gtk::Picture::builder().content_fit(gtk::ContentFit::Cover).can_shrink(true).height_request(115).overflow(gtk::Overflow::Hidden).css_classes(["kid-picture"]).build();
            pic.set_filename(s.pages.first().map(|p| stories::picture(&p.picture)).filter(|p| p.is_file()));
            col.append(&pic);
            col.append(&gtk::Label::builder().label(format!("{n}. {}", s.title)).xalign(0.0).wrap(true).lines(2).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["heading"]).build());
            col.append(&gtk::Label::builder().label(&s.from).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["caption", "dim-label"]).build());
            let b = gtk::Button::builder().child(&adw::Clamp::builder().maximum_size(204).tightening_threshold(204).child(&col).build()).css_classes(["card", "kid-card"]).build();
            b.set_widget_name(&format!("kid-story-{n}"));
            b.update_property(&[gtk::accessible::Property::Label(&format!("{n}. {}", s.title))]);
            let w = self.me.borrow().clone();
            b.connect_clicked(move |_| {
                if let Some(v) = w.upgrade() {
                    v.open(n);
                }
            });
            flow.append(&b);
            // the button has the keyboard, not the cell round it
            if let Some(c) = b.parent() {
                c.set_focusable(false);
            }
        }
        self.list.append(&flow);
        let by = gtk::LinkButton::with_label(stories::SITE, stories::CREDIT);
        by.set_margin_bottom(18);
        by.add_css_class("caption");
        self.list.append(&by);
    }

    fn open(self: &Rc<Self>, n: usize) {
        self.quiet();
        self.story.replace(stories::load(n));
        self.page.set(0);
        self.show();
        self.next.grab_focus();
    }

    fn turn(self: &Rc<Self>, by: i64) {
        self.follows.set(false);
        self.to_page(self.page.get() as i64 + by);
    }

    fn to_page(self: &Rc<Self>, p: i64) {
        let n = self.story.borrow().as_ref().map_or(0, |s| s.pages.len()) as i64;
        if (0..n).contains(&p) && p != self.page.get() as i64 {
            self.page.set(p as usize);
            self.fill_story();
        }
    }

    fn fill_story(self: &Rc<Self>) {
        let story = self.story.borrow();
        let Some(s) = story.as_ref() else { return };
        let i = self.page.get().min(s.pages.len() - 1);
        let p = &s.pages[i];
        self.title.set_title(&format!("{}. {}", s.number, s.title));
        self.title.set_subtitle(&s.from);
        self.back.set_visible(true);
        self.listen.set_visible(true);
        self.picture.set_filename(Some(stories::picture(&p.picture)).filter(|p| p.is_file()));
        self.picture.update_property(&[gtk::accessible::Property::Label(&format!("{} {}", t("The picture for page"), i + 1))]);
        self.words.set_text(&p.words);
        self.count.set_text(&format!("{} {} {}", i + 1, t("of"), s.pages.len()));
        self.prev.set_sensitive(i > 0);
        self.next.set_sensitive(i + 1 < s.pages.len());
        clear(&self.after);
        if i + 1 == s.pages.len() {
            // the end: where it's from, and the next one
            if let Some(at) = s.starts() {
                let b = gtk::Button::builder().label(format!("{} {}", t("Read it in the Bible:"), at)).css_classes(["pill"]).build();
                b.set_widget_name("kid-from");
                let w = self.me.borrow().clone();
                b.connect_clicked(move |_| {
                    if let Some(v) = w.upgrade() {
                        v.go_to(&at.book, at.chapter.max(1));
                        v.bible_t.set_active(true);
                    }
                });
                self.after.append(&b);
            }
            if s.number < stories::TITLES.len() {
                let n = s.number + 1;
                let b = gtk::Button::builder().label(format!("{} {}", t("Next story:"), stories::TITLES[n - 1])).css_classes(["pill", "suggested-action"]).build();
                b.set_widget_name("kid-next-story");
                let w = self.me.borrow().clone();
                b.connect_clicked(move |_| {
                    if let Some(v) = w.upgrade() {
                        v.open(n);
                    }
                });
                self.after.append(&b);
            }
        }
        self.stack.set_visible_child_name("story");
        self.words.announce(&p.words, gtk::AccessibleAnnouncementPriority::Low);
    }

    fn go_to(&self, book: &str, chapter: u16) {
        self.ctx.config.borrow_mut().children_at = (book.to_string(), chapter);
        self.ctx.save_config();
    }

    fn place(&self) -> (String, u16) {
        let at = self.ctx.config.borrow().children_at.clone();
        let there = self.easy().and_then(|m| m.versification().book(&at.0).map(|b| b.chapters())).unwrap_or(0);
        if (1..=there).contains(&at.1) { at } else { ("Gen".into(), 1) }
    }

    fn chapter(&self) -> Vec<(u16, String)> {
        let (Some(m), (book, ch)) = (self.easy(), self.place()) else { return vec![] };
        let n = m.versification().book(&book).map_or(0, |b| b.verse_count(ch));
        (1..=n).filter_map(|v| Some((v, m.verse_plain(&book, ch, v).filter(|w| !w.trim().is_empty())?))).collect()
    }

    fn fill_bible(self: &Rc<Self>) {
        let (book, ch) = self.place();
        let name = |b: &str, c: u16| format!("{} {c}", Ref::new(b, 1, 0).book_name());
        self.title.set_title(&name(&book, ch));
        self.title.set_subtitle(&t("The Bible in Basic English"));
        clear(&self.verses);
        for (v, text) in self.chapter() {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 14);
            row.set_widget_name(&format!("kid-v-{v}"));
            row.append(&gtk::Label::builder().label(v.to_string()).width_chars(3).xalign(1.0).valign(gtk::Align::Start).css_classes(["kid-number", "dim-label", "numeric"]).build());
            row.append(&gtk::Label::builder().label(text.trim()).wrap(true).xalign(0.0).hexpand(true).css_classes(["kid-words", "scripture"]).build());
            self.verses.append(&row);
        }
        self.scroll.vadjustment().set_value(0.0);
        clear(&self.under);
        self.under.append(&self.pick_a_book());
        let books = bible_core::plans::books();
        let i = books.iter().position(|b| *b == book).unwrap_or(0);
        let last = self.easy().and_then(|m| m.versification().book(&book).map(|b| b.chapters())).unwrap_or(1);
        let to = if ch < last { Some((book.clone(), ch + 1)) } else { books.get(i + 1).map(|b| (b.to_string(), 1)) };
        if let Some((b, c)) = to {
            let next = gtk::Button::builder().label(format!("{} {}", t("Next:"), name(&b, c))).css_classes(["pill", "suggested-action"]).build();
            next.set_widget_name("kid-chapter-on");
            let w = self.me.borrow().clone();
            next.connect_clicked(move |_| {
                if let Some(v) = w.upgrade() {
                    v.go_to(&b, c);
                    v.show();
                }
            });
            self.under.append(&next);
        }
    }

    /// A book, then its chapter.
    fn pick_a_book(&self) -> gtk::MenuButton {
        let pop = gtk::Popover::new();
        let stack = gtk::Stack::builder().vhomogeneous(false).hhomogeneous(false).build();
        let flow = |per: u32| gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).min_children_per_line(per).max_children_per_line(per).homogeneous(true).build();
        let books = flow(3);
        let chapters = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let easy = self.easy();
        for b in bible_core::plans::books() {
            let Some(n) = easy.as_ref().and_then(|m| m.versification().book(b).map(|b| b.chapters())) else { continue };
            let name = Ref::new(b, 1, 0).book_name();
            let one = gtk::Button::builder().label(&name).css_classes(["flat"]).build();
            let (st, chapters, pop, w) = (stack.clone(), chapters.clone(), pop.downgrade(), self.me.borrow().clone());
            one.connect_clicked(move |_| {
                clear(&chapters);
                chapters.append(&gtk::Label::builder().label(&name).css_classes(["title-4"]).build());
                let f = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).min_children_per_line(6).max_children_per_line(6).homogeneous(true).build();
                for c in 1..=n {
                    let x = gtk::Button::builder().label(c.to_string()).css_classes(["flat"]).build();
                    let (pop, w) = (pop.clone(), w.clone());
                    x.connect_clicked(move |_| {
                        if let Some(p) = pop.upgrade() {
                            p.popdown();
                        }
                        let w = w.clone();
                        // once the menu has gone: it hangs on what's made again
                        glib::idle_add_local_once(move || {
                            if let Some(v) = w.upgrade() {
                                v.go_to(b, c);
                                v.show();
                            }
                        });
                    });
                    f.append(&x);
                }
                chapters.append(&f);
                st.set_visible_child_name("chapters");
            });
            books.append(&one);
        }
        stack.add_named(&books, Some("books"));
        stack.add_named(&chapters, Some("chapters"));
        let sc = gtk::ScrolledWindow::builder().child(&stack).hscrollbar_policy(gtk::PolicyType::Never).propagate_natural_width(true).propagate_natural_height(true).max_content_height(420).build();
        pop.set_child(Some(&sc));
        let st = stack.clone();
        pop.connect_closed(move |_| st.set_visible_child_name("books"));
        let b = gtk::MenuButton::builder().label(t("Pick a book")).popover(&pop).css_classes(["pill"]).direction(gtk::ArrowType::Up).build();
        b.set_widget_name("kid-pick");
        b
    }

    fn is_reading(&self) -> bool {
        self.coming.get() || self.speaker.is_speaking() || self.playing.borrow().is_some()
    }

    fn quiet(&self) {
        self.asked.set(self.asked.get() + 1);
        self.coming.set(false);
        self.speaker.stop();
        if let Some(p) = self.playing.take() {
            p.pause();
        }
        self.mark(0);
        self.say_button(false, "");
    }

    fn say_button(&self, reading: bool, who: &str) {
        if let Some(c) = self.listen.child().and_downcast::<adw::ButtonContent>() {
            c.set_icon_name(if reading { "media-playback-stop-symbolic" } else { "audio-headphones-symbolic" });
            c.set_label(&t(if reading { "Stop reading" } else { "Read it to me" }));
        }
        self.listen.set_tooltip_text(Some(who).filter(|w| !w.is_empty()));
    }

    /// The verse being read, marked and kept in sight.
    fn mark(&self, v: u16) {
        let mut c = self.verses.first_child();
        while let Some(w) = c {
            c = w.next_sibling();
            if w.widget_name() == format!("kid-v-{v}") {
                w.add_css_class("kid-now");
                let (adj, y) = (self.scroll.vadjustment(), w.compute_point(&self.scroll, &gtk::graphene::Point::new(0.0, 0.0)).map_or(0.0, |p| p.y() as f64));
                if y < 0.0 || y > adj.page_size() * 0.7 {
                    adj.set_value(adj.value() + y - adj.page_size() * 0.25);
                }
            } else {
                w.remove_css_class("kid-now");
            }
        }
    }

    /// A story in its own reader's voice, got the first time; their Bible,
    /// and a story whose recording can't be had, in the computer's.
    fn read_to_me(self: &Rc<Self>) {
        self.ctx.bar().hush();
        self.follows.set(true);
        self.asked.set(self.asked.get() + 1);
        let asked = self.asked.get();
        if self.bible_t.is_active() {
            return self.by_voice(self.chapter());
        }
        let Some((n, page)) = self.story.borrow().as_ref().map(|s| (s.number, self.page.get())) else { return };
        if !self.ctx.config.borrow().use_recordings || (!stories::heard(n).exists() && bible_sword::install::is_offline()) {
            return self.story_by_voice();
        }
        self.coming.set(true);
        self.say_button(true, &format!("{} {}", t("Read by"), stories::READER));
        let me = self.clone();
        glib::spawn_future_local(async move {
            let r = gio::spawn_blocking(move || {
                if stories::heard(n).exists() {
                    return Ok(stories::heard(n));
                }
                let key = format!("story:{n}");
                // (asked for a moment ago, and still coming: that one will do)
                while crate::jobs::stands(&key).is_some() {
                    std::thread::sleep(std::time::Duration::from_millis(120));
                }
                if stories::heard(n).exists() {
                    return Ok(stories::heard(n));
                }
                crate::jobs::run(&key, &format!("{} {n}", t("Story")), "audio-headphones-symbolic", Some(2_000_000), || stories::fetch_heard(n))
            })
            .await
            .unwrap_or_else(|_| Err("it stopped by itself".into()));
            if me.asked.get() != asked {
                return;
            }
            me.coming.set(false);
            match r {
                Ok(file) if me.play(&file, page) => {}
                Err(e) if crate::jobs::is_stopped(&e) => me.quiet(),
                r => {
                    if let Err(e) = r {
                        crate::log::error(&format!("story {n}: {e}"));
                    }
                    me.story_by_voice();
                }
            }
        });
    }

    fn play(self: &Rc<Self>, file: &std::path::Path, from: usize) -> bool {
        let w = || self.me.borrow().clone();
        let (w1, w2, w3) = (w(), w(), w());
        let p = crate::audio::Playback::open(
            file,
            move || {
                let Some(v) = w1.upgrade() else { return };
                let part = v.playing.borrow().as_ref().filter(|p| p.duration() > 0).map(|p| p.timestamp() as f64 / p.duration() as f64);
                let page = part.and_then(|part| v.story.borrow().as_ref().map(|s| s.page_at(part)));
                if let Some(page) = page.filter(|_| v.follows.get()) {
                    v.to_page(page as i64);
                }
            },
            move || {
                if let Some(v) = w2.upgrade() {
                    v.quiet();
                }
            },
            move |e| {
                crate::log::error(&format!("story: {e}"));
                if let Some(v) = w3.upgrade() {
                    v.quiet();
                    v.ctx.toast(&t("Couldn’t play this audio file"));
                }
            },
        );
        let Some(p) = p else { return false };
        // begun part of the way through, the page is yours to turn
        self.follows.set(from == 0);
        p.play();
        self.playing.replace(Some(p));
        self.say_button(true, &format!("{} {}", t("Read by"), stories::READER));
        true
    }

    fn story_by_voice(self: &Rc<Self>) {
        let pages = self.story.borrow().as_ref().map(|s| s.pages.iter().enumerate().skip(self.page.get()).map(|(i, p)| (i as u16 + 1, p.words.clone())).collect()).unwrap_or_default();
        self.by_voice(pages);
    }

    fn by_voice(self: &Rc<Self>, what: Vec<(u16, String)>) {
        if !crate::speech::available() {
            self.quiet();
            return self.ctx.toast(&t("Reading aloud needs your desktop’s voice, which isn’t running here"));
        }
        let way = {
            let c = self.ctx.config.borrow();
            crate::speech::Way { rate: c.speech_rate, voice: c.voice.clone(), language: "en".into() }
        };
        let w = self.me.borrow().clone();
        self.speaker.speak(what, way, move |n| {
            let Some(v) = w.upgrade() else { return };
            if n == 0 || n == crate::speech::FAILED {
                if n != 0 {
                    v.ctx.toast(&t("Your computer’s voice couldn’t read this."));
                }
                return v.quiet();
            }
            if v.bible_t.is_active() {
                v.mark(n);
            } else if v.follows.get() {
                v.to_page(n as i64 - 1);
            }
        });
        self.say_button(true, &t("Read by your computer’s voice"));
    }
}

fn get_easy() -> Result<(), String> {
    let src = bible_sword::install::default_sources().into_iter().next().ok_or("no source")?;
    let all = bible_sword::install::fetch_catalogue(&src).map_err(|e| e.to_string())?;
    let m = all.iter().find(|m| m.name() == EASY).ok_or_else(|| format!("{EASY} isn't in the catalogue"))?;
    bible_sword::install::install(m, |_, _| {}).map(|_| ()).map_err(|e| e.to_string())
}

impl Section for Children {
    fn id(&self) -> &'static str {
        "children"
    }
    fn title(&self) -> &'static str {
        crate::i18n::ts("For children")
    }
    fn icon(&self) -> &'static str {
        ICON
    }
    fn widget(&self) -> gtk::Widget {
        self.root.clone().upcast()
    }
    fn in_sidebar(&self) -> bool {
        self.ctx.config.borrow().children
    }
    fn shown(&self) {
        if let Some(v) = self.me.borrow().upgrade() {
            v.show();
        }
    }
    fn refresh(&self) {
        // stories got or removed on Downloads
        if !stories::have() {
            clear(&self.list);
            self.story.replace(None);
        }
        // only for what this page is about: a switch in Preferences took a
        // chapter back to its first verse
        if self.root.is_mapped() && !self.is_reading() && *self.shows.borrow() != self.state() {
            self.shown();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{ctx, find_named, gtk_test, has_text, in_window, pump};

    fn press(v: &Children, id: &str) {
        find_named(v.root.upcast_ref(), id).and_downcast::<gtk::Button>().unwrap_or_else(|| panic!("no {id}")).emit_clicked();
        pump();
    }

    #[test]
    fn the_stories_are_offered_then_read_a_page_at_a_time() {
        gtk_test(|| {
            let _ = stories::remove();
            let c = ctx();
            let v = Children::new(&c);
            let _w = in_window(&v.widget());
            assert!(!v.in_sidebar(), "not there till it's switched on");
            v.shown();
            assert!(has_text(v.root.upcast_ref(), "Stories from the Bible") && find_named(v.root.upcast_ref(), "kid-get").is_some());
            stories::put_samples();
            v.shown();
            pump();
            assert!(has_text(v.root.upcast_ref(), "50. Jesus Returns"));
            press(&v, "kid-story-3");
            assert_eq!(v.title.title(), "3. The Flood");
            assert!(find_named(v.list.upcast_ref(), "kid-rest").is_some(), "no pictures yet: the rest can be got");
            assert_eq!(v.words.text(), "The first page of story 3.");
            assert!(!v.prev.is_sensitive() && v.next.is_sensitive() && v.after.first_child().is_none());
            press(&v, "kid-next");
            assert_eq!(v.count.text(), "2 of 2");
            assert!(!v.next.is_sensitive());
            press(&v, "kid-next-story");
            assert_eq!((v.title.title().as_str(), v.page.get()), ("4. God’s Covenant with Abraham", 0), "on to the next, from its start");
            // from its end into their Bible, at its passage
            press(&v, "kid-next");
            press(&v, "kid-from");
            assert!(v.bible_t.is_active());
            assert_eq!(c.config.borrow().children_at, ("Gen".to_string(), 1));
            assert!(has_text(v.root.upcast_ref(), "An easy Bible"), "to get, the first time");
            v.stories_t.set_active(true);
            press(&v, "kid-back");
            assert_eq!(v.stack.visible_child_name().as_deref(), Some("list"));
            assert!(crate::testutil::crooked(v.root.upcast_ref()).is_empty(), "{:?}", crate::testutil::crooked(v.root.upcast_ref()));
            stories::remove().unwrap();
            v.refresh();
            assert!(v.list.first_child().is_none(), "removed, they aren't shown");
        });
    }

    #[test]
    fn the_page_follows_the_reading_until_it_s_turned_by_hand() {
        gtk_test(|| {
            stories::put_samples();
            let c = ctx();
            let v = Children::new(&c);
            let _w = in_window(&v.widget());
            v.open(1);
            v.follows.set(true);
            v.to_page(1);
            assert!(v.follows.get());
            v.turn(-1);
            assert!(!v.follows.get() && v.page.get() == 0);
            // a recording on its way counts as reading: the button stops it
            v.coming.set(true);
            assert!(v.is_reading());
            v.listen.emit_clicked();
            assert!(!v.is_reading() && !v.speaker.is_speaking());
            // something else changed: the page stays as it is
            v.to_page(1);
            v.words.set_text("untouched");
            v.refresh();
            assert_eq!(v.words.text(), "untouched");
            let _ = stories::remove();
        });
    }
}
