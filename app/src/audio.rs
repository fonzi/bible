//! Chapter audio: a slim player bar under the reader, downloads a chapter
//! (or a whole book) at a time, and plays what has been downloaded.

use crate::ctx::Ctx;
use adw::prelude::*;
use bible_core::audio::{self, AudioSource};
use gstreamer as gst;
use gstreamer::prelude::*;
use gtk::{gio, glib};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// Audio playback through GStreamer's classic `playbin` (audio only).
/// GTK's media player uses decodebin3, which aborts the whole program on some
/// MP3 files in GStreamer 1.24 ("mq_slot_handle_stream_start: assertion failed").
pub struct Playback {
    bin: gst::Element,
    _watch: Option<gst::bus::BusWatchGuard>,
    timer: RefCell<Option<glib::SourceId>>,
    playing: Cell<bool>,
    ended: Cell<bool>,
}

impl Playback {
    pub fn open(path: &std::path::Path, on_tick: impl Fn() + 'static, on_ended: impl Fn() + 'static, on_error: impl Fn(String) + 'static) -> Option<Rc<Playback>> {
        if let Err(e) = gst::init() {
            crate::log::error(&format!("audio: GStreamer unavailable: {e}"));
            return None;
        }
        let bin = gst::ElementFactory::make("playbin").build().ok()?;
        let uri = gio::File::for_path(path).uri();
        bin.set_property("uri", uri.as_str());
        // audio only: cover art in the MP3 must not open a video sink
        bin.set_property_from_str("flags", "audio+soft-volume");
        let bus = bin.bus()?;
        let tick = Rc::new(on_tick);
        let pb = Rc::new_cyclic(|weak: &std::rc::Weak<Playback>| {
            let w = weak.clone();
            let watch = bus
                .add_watch_local(move |_, msg| {
                    use gst::MessageView;
                    let Some(pb) = w.upgrade() else { return glib::ControlFlow::Break };
                    match msg.view() {
                        MessageView::Eos(_) => {
                            pb.playing.set(false);
                            pb.ended.set(true);
                            pb.stop_timer();
                            on_ended();
                        }
                        MessageView::Error(e) => {
                            pb.playing.set(false);
                            pb.stop_timer();
                            let _ = pb.bin.set_state(gst::State::Null);
                            on_error(format!("{} ({:?})", e.error(), e.debug()));
                        }
                        _ => {}
                    }
                    glib::ControlFlow::Continue
                })
                .ok();
            Playback { bin, _watch: watch, timer: RefCell::new(None), playing: Cell::new(false), ended: Cell::new(false) }
        });
        // position updates while playing
        let w = Rc::downgrade(&pb);
        let t2 = tick.clone();
        *pb.timer.borrow_mut() = Some(glib::timeout_add_local(std::time::Duration::from_millis(250), move || {
            if w.upgrade().is_none() {
                return glib::ControlFlow::Break;
            }
            t2();
            glib::ControlFlow::Continue
        }));
        let _ = pb.bin.set_state(gst::State::Paused);
        Some(pb)
    }

    fn stop_timer(&self) {}

    pub fn is_playing(&self) -> bool {
        self.playing.get()
    }

    pub fn is_ended(&self) -> bool {
        self.ended.get()
    }

    pub fn play(&self) {
        self.ended.set(false);
        if self.bin.set_state(gst::State::Playing).is_ok() {
            self.playing.set(true);
        }
    }

    pub fn pause(&self) {
        let _ = self.bin.set_state(gst::State::Paused);
        self.playing.set(false);
    }

    /// microseconds
    pub fn seek(&self, us: i64) {
        self.ended.set(false);
        let _ = self.bin.seek_simple(gst::SeekFlags::FLUSH | gst::SeekFlags::KEY_UNIT, gst::ClockTime::from_useconds(us.max(0) as u64));
    }

    /// microseconds
    pub fn timestamp(&self) -> i64 {
        self.bin.query_position::<gst::ClockTime>().map(|t| t.useconds() as i64).unwrap_or(0)
    }

    /// microseconds, 0 if not known yet
    pub fn duration(&self) -> i64 {
        self.bin.query_duration::<gst::ClockTime>().map(|t| t.useconds() as i64).unwrap_or(0)
    }
}

impl Drop for Playback {
    fn drop(&mut self) {
        if let Some(t) = self.timer.borrow_mut().take() {
            t.remove();
        }
        let _ = self.bin.set_state(gst::State::Null);
    }
}

pub struct Player {
    ctx: Rc<Ctx>,
    /// The bar, revealed under the text
    pub root: gtk::Revealer,
    /// "You can listen to this chapter" tip, shown above the text
    pub tip: gtk::Revealer,
    play: gtk::Button,
    title: gtk::Label,
    sub: gtk::Label,
    scale: gtk::Scale,
    time: gtk::Label,
    dl: gtk::Button,
    dl_book: gtk::Button,
    progress: gtk::ProgressBar,
    controls: gtk::Box,
    continuous: gtk::ToggleButton,
    media: RefCell<Option<Rc<Playback>>>,
    /// the downloaded file for the current chapter, opened only when played
    pending: RefCell<Option<std::path::PathBuf>>,
    /// (source id, book, chapter, chapters in book)
    current: RefCell<(String, String, u16, u16)>,
    /// set when a chapter ended and the next should start by itself
    autoplay: Cell<bool>,
    seeking: Cell<bool>,
    busy: Cell<bool>,
    on_next: RefCell<Option<Box<dyn Fn()>>>,
    on_prev: RefCell<Option<Box<dyn Fn()>>>,
    me: RefCell<std::rc::Weak<Player>>,
    /// reading aloud with the desktop's voice, where no recording reads
    /// this translation (or recordings are off)
    voice: Cell<bool>,
    /// The recording reads this version but isn't on this computer: Play
    /// reads with the voice until it is.
    stands_in: Cell<bool>,
    /// back and forward 15 seconds: for recordings only
    skips: [gtk::Button; 2],
    /// the voice's speed, in the player: for reading aloud only
    speed_row: gtk::Box,
    /// who reads: the recording, or the voice
    who: gtk::Box,
    by: [gtk::ToggleButton; 2],
    /// the recording is of another version
    differs: gtk::Label,
    /// the verse the voice is at
    at: Cell<u16>,
    /// after a change of reader: the voice's verse to go on from, and how
    /// far into its file the recording does
    /// (with the verse you were on then: pick another, and that one counts)
    from: Cell<Option<(u16, u16)>>,
    /// this chapter's recording was asked for, whoever reads the others
    this_one: Cell<bool>,
    resume: Cell<Option<f64>>,
    speaker: crate::speech::Speaker,
    /// the chapter's verses, the one to begin at and their language
    verses: RefCell<Option<Box<dyn Fn() -> (Vec<(u16, String)>, u16, String)>>>,
    /// hears each verse as it's read, then 0 at the end
    on_verse: RefCell<Option<Box<dyn Fn(u16)>>>,
    /// the module being read
    module: RefCell<String>,
    /// and the language it's in
    lang: RefCell<String>,
}

/// Whether the desktop's voice reads `module`: reading aloud is on and
/// there's a voice, and no recording reads it (or recordings are off).
pub fn reads_with_voice(read_aloud: bool, have_voice: bool, use_recordings: bool, recording_reads_it: bool) -> bool {
    read_aloud && have_voice && (!use_recordings || !recording_reads_it)
}

fn clock(us: i64) -> String {
    let s = (us / 1_000_000).max(0);
    format!("{}:{:02}", s / 60, s % 60)
}

impl Player {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<Player> {
        let play = gtk::Button::from_icon_name("media-playback-start-symbolic");
        play.add_css_class("circular");
        play.add_css_class("suggested-action");
        play.set_valign(gtk::Align::Center);
        play.set_tooltip_text(Some(&crate::i18n::t("Play")));
        let back = gtk::Button::from_icon_name("media-skip-backward-symbolic");
        back.add_css_class("flat");
        back.set_valign(gtk::Align::Center);
        back.set_tooltip_text(Some(&crate::i18n::t("Back 15 seconds")));
        let fwd = gtk::Button::from_icon_name("media-skip-forward-symbolic");
        fwd.add_css_class("flat");
        fwd.set_valign(gtk::Align::Center);
        fwd.set_tooltip_text(Some(&crate::i18n::t("Forward 15 seconds")));

        let title = gtk::Label::new(None);
        title.set_xalign(0.0);
        title.add_css_class("heading");
        title.set_ellipsize(gtk::pango::EllipsizeMode::End);
        title.set_max_width_chars(18);
        let sub = gtk::Label::new(None);
        sub.set_xalign(0.0);
        sub.add_css_class("caption");
        sub.add_css_class("dim-label");
        sub.set_ellipsize(gtk::pango::EllipsizeMode::End);
        sub.set_max_width_chars(24);
        sub.set_width_chars(8);
        title.set_width_chars(8);
        let labels = gtk::Box::new(gtk::Orientation::Vertical, 0);
        labels.set_valign(gtk::Align::Center);
        labels.set_hexpand(false);
        labels.set_width_request(90);
        labels.append(&title);
        labels.append(&sub);

        let scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 1.0, 0.001);
        scale.set_draw_value(false);
        scale.set_hexpand(true);
        scale.set_width_request(60);
        scale.set_valign(gtk::Align::Center);
        let time = gtk::Label::new(Some("0:00"));
        time.add_css_class("numeric");
        time.add_css_class("caption");
        time.set_width_chars(9);

        let controls = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        controls.set_hexpand(true);
        controls.append(&scale);
        controls.append(&time);

        // icons, each naming itself on hover, so the bar fits half a
        // laptop screen
        let dl = gtk::Button::from_icon_name("folder-download-symbolic");
        dl.set_tooltip_text(Some(&crate::i18n::t("Download this chapter’s audio")));
        dl.update_property(&[gtk::accessible::Property::Label("Download this chapter’s audio")]);
        dl.add_css_class("suggested-action");
        dl.set_valign(gtk::Align::Center);
        let dl_book = gtk::Button::from_icon_name("bibleapp-book-symbolic");
        dl_book.set_valign(gtk::Align::Center);
        dl_book.set_tooltip_text(Some(&crate::i18n::t("Download every chapter of this book")));
        dl_book.update_property(&[gtk::accessible::Property::Label("Download every chapter of this book")]);
        let progress = gtk::ProgressBar::new();
        progress.set_valign(gtk::Align::Center);
        progress.set_hexpand(true);
        progress.set_show_text(true);
        progress.set_width_request(80);
        progress.set_visible(false);

        let continuous = gtk::ToggleButton::new();
        continuous.set_icon_name("media-playlist-consecutive-symbolic");
        continuous.add_css_class("flat");
        continuous.set_valign(gtk::Align::Center);
        continuous.set_tooltip_text(Some(&crate::i18n::t("Keep playing into the next chapter")));
        continuous.set_active(true);
        let close = gtk::Button::from_icon_name("window-close-symbolic");
        close.add_css_class("flat");
        close.add_css_class("circular");
        close.set_valign(gtk::Align::Center);
        close.set_tooltip_text(Some(&crate::i18n::t("Close the player")));

        // The pill, at the right of the row under the header: play or
        // pause, what's playing (a click opens the whole player), the
        // downloads while there's a recording to get, and close.
        play.remove_css_class("suggested-action");
        play.add_css_class("pill-play");
        labels.set_orientation(gtk::Orientation::Horizontal);
        labels.set_spacing(8);
        labels.set_width_request(-1);
        sub.set_max_width_chars(28);
        title.set_max_width_chars(16);
        title.set_width_chars(3);
        sub.set_width_chars(3);
        let info = gtk::MenuButton::builder().child(&labels).build();
        info.add_css_class("flat");
        info.set_widget_name("player-info");
        info.set_tooltip_text(Some(&crate::i18n::t("Open the player")));
        dl.set_child(Some(&adw::ButtonContent::builder().icon_name("folder-download-symbolic").label(crate::i18n::t("This chapter")).can_shrink(true).build()));
        dl_book.set_child(Some(&adw::ButtonContent::builder().icon_name("folder-download-symbolic").label(crate::i18n::t("Whole book")).can_shrink(true).build()));
        dl_book.add_css_class("flat");
        progress.set_width_request(60);
        progress.set_show_text(false);
        close.set_tooltip_text(Some(&crate::i18n::t("Close the player")));
        let bar = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        bar.add_css_class("player-pill");
        bar.set_valign(gtk::Align::Center);
        bar.append(&play);
        bar.append(&dl);
        bar.append(&info);
        bar.append(&progress);
        bar.append(&dl_book);
        bar.append(&close);
        // the whole player, as the bar at the bottom had it
        let head_title = gtk::Label::new(None);
        head_title.add_css_class("heading");
        head_title.set_xalign(0.0);
        title.bind_property("label", &head_title, "label").sync_create().build();
        let head_sub = gtk::Label::new(None);
        head_sub.add_css_class("dim-label");
        head_sub.set_xalign(0.0);
        head_sub.set_wrap(true);
        sub.bind_property("label", &head_sub, "label").sync_create().build();
        let big = gtk::Button::from_icon_name("media-playback-start-symbolic");
        big.add_css_class("circular");
        big.add_css_class("suggested-action");
        big.add_css_class("player-big");
        big.set_widget_name("player-big");
        play.bind_property("icon-name", &big, "icon-name").sync_create().build();
        play.bind_property("tooltip-text", &big, "tooltip-text").sync_create().build();
        play.bind_property("sensitive", &big, "sensitive").sync_create().build();
        let steps = gtk::Box::new(gtk::Orientation::Horizontal, 14);
        steps.set_halign(gtk::Align::Center);
        steps.append(&back);
        steps.append(&big);
        steps.append(&fwd);
        controls.set_orientation(gtk::Orientation::Vertical);
        time.set_xalign(1.0);
        let keep_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let keep_label = gtk::Label::new(Some(&crate::i18n::t("Keep playing into the next chapter")));
        keep_label.set_hexpand(true);
        keep_label.set_xalign(0.0);
        keep_row.append(&keep_label);
        let keep = gtk::Switch::new();
        keep.set_valign(gtk::Align::Center);
        // on by default, as the bar's toggle was
        continuous.bind_property("active", &keep, "active").bidirectional().sync_create().build();
        keep_row.append(&keep);
        // the voice's speed, for reading aloud
        let speed_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        speed_row.set_widget_name("player-speed");
        let speed = gtk::Scale::with_range(gtk::Orientation::Horizontal, -60.0, 60.0, 10.0);
        speed.set_draw_value(false);
        speed.set_hexpand(true);
        speed.add_mark(0.0, gtk::PositionType::Bottom, None);
        speed.set_value(f64::from(ctx.config.borrow().speech_rate));
        speed.update_property(&[gtk::accessible::Property::Label("Speed")]);
        let c = ctx.clone();
        speed.connect_value_changed(move |s| {
            c.config.borrow_mut().speech_rate = s.value().round() as i32;
            c.save_config();
        });
        speed.set_widget_name("player-speed-scale");
        speed_row.append(&gtk::Label::new(Some(&crate::i18n::t("Slower"))));
        speed_row.append(&speed);
        speed_row.append(&gtk::Label::new(Some(&crate::i18n::t("Faster"))));
        speed_row.set_visible(false);
        let pop_box = gtk::Box::new(gtk::Orientation::Vertical, 12);
        pop_box.set_margin_top(6);
        pop_box.set_margin_bottom(6);
        pop_box.set_margin_start(6);
        pop_box.set_margin_end(6);
        pop_box.set_width_request(280);
        pop_box.append(&head_title);
        pop_box.append(&head_sub);
        pop_box.append(&controls);
        pop_box.append(&steps);
        pop_box.append(&keep_row);
        pop_box.append(&speed_row);
        // who reads: a recording, or the computer's voice. Always in the same
        // place, both to be seen, and either a click away
        let who = gtk::Box::builder().homogeneous(true).css_classes(["linked"]).visible(false).build();
        who.set_widget_name("player-who");
        who.set_accessible_role(gtk::AccessibleRole::Group);
        who.update_property(&[gtk::accessible::Property::Label(&crate::i18n::t("Who reads"))]);
        let side = |icon: &str, label: &str, id: &str| {
            let b = gtk::ToggleButton::builder().child(&adw::ButtonContent::builder().icon_name(icon).label(crate::i18n::t(label)).build()).build();
            b.set_widget_name(id);
            b
        };
        let by = [side("audio-headphones-symbolic", "Recording", "player-recording"), side("audio-input-microphone-symbolic", "Computer’s voice", "player-voice")];
        by[1].set_group(Some(&by[0]));
        for b in &by {
            who.append(b);
        }
        pop_box.insert_child_after(&who, Some(&head_title));
        let differs = gtk::Label::builder().wrap(true).xalign(0.0).max_width_chars(34).visible(false).css_classes(["dim-label", "caption"]).build();
        differs.set_text(&crate::i18n::t("The words differ a little from the version on the page."));
        pop_box.insert_child_after(&differs, Some(&head_sub));
        let pop = gtk::Popover::builder().child(&pop_box).build();
        info.set_popover(Some(&pop));
        info.set_always_show_arrow(true); // there's more in it
        let root = gtk::Revealer::builder()
            .child(&bar)
            .transition_type(gtk::RevealerTransitionType::Crossfade)
            .build();
        root.set_widget_name("media-player");

        // the listen-along tip
        let tip_label = gtk::Label::new(None);
        tip_label.set_markup("<b>You can listen along.</b> Download this chapter’s audio and it plays here, offline.");
        tip_label.set_wrap(true);
        tip_label.set_xalign(0.0);
        tip_label.set_hexpand(true);
        let tip_btn = gtk::Button::with_label(&crate::i18n::t("Listen"));
        tip_btn.add_css_class("pill");
        tip_btn.set_valign(gtk::Align::Center);
        let tip_close = gtk::Button::from_icon_name("window-close-symbolic");
        tip_close.add_css_class("flat");
        tip_close.add_css_class("circular");
        tip_close.set_tooltip_text(Some(&crate::i18n::t("Dismiss")));
        tip_close.set_valign(gtk::Align::Center);
        let tip_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        tip_row.add_css_class("tip-bar");
        tip_row.append(&gtk::Image::from_icon_name("audio-headphones-symbolic"));
        tip_row.append(&tip_label);
        tip_row.append(&tip_btn);
        tip_row.append(&tip_close);
        let tip = gtk::Revealer::builder()
            .child(&tip_row)
            .transition_type(gtk::RevealerTransitionType::SlideDown)
            .build();

        let p = Rc::new(Player {
            ctx: ctx.clone(),
            root,
            tip,
            play,
            title,
            sub,
            scale,
            time,
            dl,
            dl_book,
            progress,
            controls,
            continuous,
            media: RefCell::new(None),
            pending: RefCell::new(None),
            current: RefCell::new((String::new(), String::new(), 0, 0)),
            autoplay: Cell::new(false),
            seeking: Cell::new(false),
            busy: Cell::new(false),
            on_next: RefCell::new(None),
            on_prev: RefCell::new(None),
            me: RefCell::new(std::rc::Weak::new()),
            voice: Cell::new(false),
            stands_in: Cell::new(false),
            skips: [back.clone(), fwd.clone()],
            speed_row: speed_row.clone(),
            who,
            by: by.clone(),
            differs,
            at: Cell::new(0),
            from: Cell::new(None),
            this_one: Cell::new(false),
            resume: Cell::new(None),
            lang: RefCell::default(),
            speaker: crate::speech::Speaker::new(),
            verses: RefCell::new(None),
            on_verse: RefCell::new(None),
            module: RefCell::new(String::new()),
        });
        *p.me.borrow_mut() = Rc::downgrade(&p);
        let w = Rc::downgrade(&p);
        by[1].connect_toggled(move |b| {
            if let Some(p) = w.upgrade() {
                p.read_by(b.is_active());
            }
        });
        p.register_mpris();

        for b in [&p.play, &big] {
            let w = Rc::downgrade(&p);
            b.connect_clicked(move |_| {
                if let Some(p) = w.upgrade() {
                    p.toggle();
                }
            });
        }
        let w = Rc::downgrade(&p);
        back.connect_clicked(move |_| {
            if let Some(p) = w.upgrade() {
                p.skip(-15);
            }
        });
        let w = Rc::downgrade(&p);
        fwd.connect_clicked(move |_| {
            if let Some(p) = w.upgrade() {
                p.skip(15);
            }
        });
        let w = Rc::downgrade(&p);
        p.scale.connect_change_value(move |_, _, v| {
            if let Some(p) = w.upgrade() {
                if let Some(m) = p.media.borrow().as_ref() {
                    if !p.seeking.get() && m.duration() > 0 {
                        m.seek((v.clamp(0.0, 1.0) * m.duration() as f64) as i64);
                    }
                }
            }
            glib::Propagation::Proceed
        });
        let w = Rc::downgrade(&p);
        p.dl.connect_clicked(move |_| {
            if let Some(p) = w.upgrade() {
                p.download(false);
            }
        });
        let w = Rc::downgrade(&p);
        p.dl_book.connect_clicked(move |_| {
            if let Some(p) = w.upgrade() {
                p.download(true);
            }
        });
        let w = Rc::downgrade(&p);
        // (once the hand has stopped: each change begins the verse again)
        let turn = Rc::new(Cell::new(0u32));
        speed.connect_value_changed(move |_| {
            turn.set(turn.get().wrapping_add(1));
            let (w, turn, mine) = (w.clone(), turn.clone(), turn.get());
            glib::timeout_add_local_once(std::time::Duration::from_millis(350), move || {
                if let Some(p) = w.upgrade().filter(|_| turn.get() == mine) {
                    p.speaker.change(p.way());
                }
            });
        });
        let w = Rc::downgrade(&p);
        close.connect_clicked(move |_| {
            if let Some(p) = w.upgrade() {
                p.hide();
            }
        });
        let w = Rc::downgrade(&p);
        tip_btn.connect_clicked(move |_| {
            if let Some(p) = w.upgrade() {
                p.dismiss_tip();
                p.show();
            }
        });
        let w = Rc::downgrade(&p);
        tip_close.connect_clicked(move |_| {
            if let Some(p) = w.upgrade() {
                p.dismiss_tip();
            }
        });
        p
    }

    pub fn set_on_next(&self, f: impl Fn() + 'static) {
        *self.on_next.borrow_mut() = Some(Box::new(f));
    }

    pub fn set_on_prev(&self, f: impl Fn() + 'static) {
        *self.on_prev.borrow_mut() = Some(Box::new(f));
    }

    /// Where the voice gets the chapter's verses and their language.
    pub fn set_verses(&self, f: impl Fn() -> (Vec<(u16, String)>, u16, String) + 'static) {
        *self.verses.borrow_mut() = Some(Box::new(f));
    }

    #[cfg(test)]
    pub fn to_read(&self) -> Vec<(u16, String)> {
        self.verses.borrow().as_ref().map(|f| f()).map(|(v, from, _)| v.into_iter().filter(|v| v.0 >= from).collect()).unwrap_or_default()
    }

    /// Told each verse as the voice starts it, and 0 when it stops.
    pub fn set_on_verse(&self, f: impl Fn(u16) + 'static) {
        *self.on_verse.borrow_mut() = Some(Box::new(f));
    }

    /// Reads the chapter aloud, from the verse you're on.
    fn speak(&self) {
        let Some((mut verses, from, lang)) = self.verses.borrow().as_ref().map(|f| f()) else { return };
        let from = self.from.take().filter(|f| f.1 == from).map_or(from, |f| f.0);
        verses.retain(|(v, _)| *v >= from);
        if verses.is_empty() {
            return;
        }
        self.ctx.bar().begin("reader");
        *self.lang.borrow_mut() = lang;
        let way = self.way();
        let w = self.me.borrow().clone();
        // a voice that "reads" every verse in a blink said nothing at all
        let (began, least) = (std::time::Instant::now(), std::time::Duration::from_millis(80 * verses.len() as u64));
        // (before it begins: a voice that can't, says so at once)
        self.set_playing_icon(true);
        self.speaker.speak(verses, way, move |v| {
            let Some(p) = w.upgrade() else { return };
            let failed = v == crate::speech::FAILED;
            let v = if failed { 0 } else { v };
            // where it goes on from, if it's paused; at the end, nowhere
            p.at.set(v);
            // (Preferences may have changed how it reads)
            if v > 0 {
                p.speaker.change(p.way());
            }
            if failed {
                let c = p.ctx.clone();
                p.ctx.toast_action(&crate::i18n::t("Your computer’s voice couldn’t read this."), &crate::i18n::t("Choose a Voice"), move || {
                    c.prefs_page.set(Some("reading"));
                    c.go("prefs");
                });
            }
            // "Reading 3:16" while it reads, the chapter when it stops
            let (_, book, chapter, _) = p.current.borrow().clone();
            p.title.set_text(&if failed {
                // (it stays said: the message is gone in a moment)
                crate::i18n::t("The voice didn’t answer")
            } else if v > 0 {
                format!("Reading {chapter}:{v}")
            } else {
                bible_core::Ref::new(&book, chapter, 0).to_string()
            });
            if let Some(f) = p.on_verse.borrow().as_ref() {
                f(v);
            }
            if v == 0 {
                p.set_playing_icon(false);
                // the chapter's done: on into the next, if that's wanted
                if p.continuous.is_active() && !failed && began.elapsed() >= least {
                    p.turn(true);
                }
            }
        });
    }

    /// The keyboard goes to Play: opened by a key, nothing said where it was.
    pub fn focus_play(&self) {
        // (off without a voice and a recording: then to what it has)
        if !self.play.grab_focus() {
            self.root.child_focus(gtk::DirectionType::TabForward);
        }
    }

    fn way(&self) -> crate::speech::Way {
        crate::speech::Way::of(&self.ctx.config.borrow(), &self.lang.borrow())
    }

    /// Whether it's reading, or about to go on into the next chapter: what's
    /// on the page is heard already, and needn't be told as well.
    pub fn is_reading(&self) -> bool {
        self.autoplay.get() || self.speaker.is_speaking() || self.media.borrow().as_ref().is_some_and(|m| m.is_playing())
    }

    /// Into the next chapter (or the one before) and on reading there. At
    /// either end of the Bible nothing turns, and nothing starts by itself
    /// when another chapter is opened later.
    fn turn(&self, next: bool) {
        self.autoplay.set(true);
        let f = if next { &self.on_next } else { &self.on_prev };
        if let Some(f) = f.borrow().as_ref() {
            f();
        }
        self.autoplay.set(false);
    }

    /// How far into the chapter each verse begins, by its share of the words.
    fn parts(&self) -> Vec<(u16, f64)> {
        let Some((verses, ..)) = self.verses.borrow().as_ref().map(|f| f()) else { return vec![] };
        let all = verses.iter().map(|v| v.1.len()).sum::<usize>().max(1) as f64;
        let mut before = 0;
        verses
            .iter()
            .map(|(v, t)| {
                let p = before as f64 / all;
                before += t.len();
                (*v, p)
            })
            .collect()
    }

    /// The other reader, from about where this one is; reading on if it was.
    fn read_by(&self, voice: bool) {
        if !self.who.get_visible() || voice == self.voice.get() {
            return;
        }
        let on = self.speaker.is_speaking() || self.media.borrow().as_ref().is_some_and(|m| m.is_playing());
        let parts = self.parts();
        // (a recording doesn't say its verses: by the share of the words)
        let far = match self.media.borrow().as_ref() {
            Some(m) if m.duration() > 0 => m.timestamp() as f64 / m.duration() as f64,
            _ => parts.iter().find(|p| p.0 == self.at.get()).map_or(0.0, |p| p.1),
        };
        self.stop_voice();
        self.this_one.set(false);
        {
            let mut c = self.ctx.config.borrow_mut();
            (c.narrated, c.voiced) = (!voice, voice);
        }
        self.ctx.save_config();
        let (_, book, chapter, chapters) = self.current.borrow().clone();
        let module = self.module.borrow().clone();
        self.set_chapter(&module, &book, chapter, chapters, false);
        if voice {
            let on = self.verses.borrow().as_ref().map_or(0, |f| f().1);
            self.from.set(parts.iter().rev().find(|p| p.1 <= far + 0.001).map(|p| (p.0, on)).filter(|_| far > 0.0));
        } else {
            self.resume.set((far > 0.0).then_some(far));
            if self.stands_in.get() {
                // it isn't here: picking it gets it, and it plays when it comes
                return self.download(false);
            }
        }
        if on {
            self.start();
        }
    }

    /// Whether Play is the computer's voice now.
    fn by_voice(&self) -> bool {
        self.voice.get() || self.stands_in.get()
    }

    fn stop_voice(&self) {
        if self.speaker.is_speaking() {
            self.speaker.stop();
            // paused: it goes on from this verse, unless you pick another
            if self.at.get() > 0 {
                let on = self.verses.borrow().as_ref().map_or(0, |f| f().1);
                self.from.set(Some((self.at.get(), on)));
            }
            if let Some(f) = self.on_verse.borrow().as_ref() {
                f(0);
            }
        }
        self.set_playing_icon(false);
        // the recording came while the voice stood in for it: it's ready now
        if self.stands_in.get() && !self.voice.get() && !self.autoplay.get() {
            let (_, book, chapter, _) = self.current.borrow().clone();
            if audio::path(self.source(), &book, chapter).is_file() {
                self.load(true);
            }
        }
    }

    /// Hook up GNOME's media controls (MPRIS) once the app is on the bus.
    fn register_mpris(self: &Rc<Self>) {
        let Some(app) = gio::Application::default().and_downcast::<adw::Application>() else { return };
        let w = Rc::downgrade(self);
        let w2 = Rc::downgrade(self);
        crate::mpris::register(
            &app,
            move || w.upgrade().and_then(|p| p.media.borrow().as_ref().map(|m| m.timestamp())).unwrap_or(0),
            move |cmd| {
                if let Some(p) = w2.upgrade() {
                    p.asked(cmd);
                }
            },
        );
    }

    /// A media key, or a button in GNOME's panel.
    fn asked(&self, cmd: crate::mpris::Command) {
        use crate::mpris::Command as C;
        // a children's story is being heard: the keys are for it
        if cmd != C::Raise && self.ctx.bar().other_than("reader", &cmd) {
            return;
        }
        // (closed, it doesn't read with nothing to show for it)
        if matches!(cmd, C::PlayPause | C::Play) {
            self.show();
        }
        match cmd {
            C::PlayPause => self.toggle(),
            C::Play => self.start(),
            C::Pause => {
                // the voice stops: it can't wait in the middle
                if self.by_voice() {
                    self.stop_voice();
                } else if self.media.borrow().as_ref().is_some_and(|m| m.is_playing()) {
                    self.toggle();
                }
            }
            C::Next | C::Previous => {
                self.turn(matches!(cmd, C::Next));
            }
            C::Raise => {
                if let Some(w) = self.ctx.window.get() {
                    w.present();
                }
            }
        }
    }

    /// Sharing a row with little room: the downloads as icons (their tips
    /// say the rest), and what's playing without its recording's name.
    pub fn set_short(&self, on: bool) {
        for (b, words) in [(&self.dl, "This chapter"), (&self.dl_book, "Whole book")] {
            if let Some(c) = b.child().and_downcast::<adw::ButtonContent>() {
                c.set_label(if on { "" } else { words });
            }
        }
        self.sub.set_visible(!on);
    }

    /// Call when what it holds changes, and so its width.
    pub fn on_width(&self, f: impl Fn() + 'static) {
        let f = Rc::new(f);
        for b in [&self.dl, &self.dl_book] {
            let f = f.clone();
            b.connect_visible_notify(move |_| f());
        }
        let f2 = f.clone();
        self.sub.connect_label_notify(move |_| f2());
    }

    /// What's being read aloud, or paused, for the bar at the bottom.
    pub fn now(&self) -> Option<crate::statusbar::Now> {
        let (_, book, chapter, _) = self.current.borrow().clone();
        let title = bible_core::Ref::new(&book, chapter, 0).to_string();
        if self.speaker.is_speaking() {
            return Some(crate::statusbar::Now { title, who: crate::i18n::t("read aloud"), playing: true, far: None });
        }
        if self.by_voice() && self.from.get().is_some() && self.is_shown() {
            // paused: the way to go on stays where it was
            return Some(crate::statusbar::Now { title, who: crate::i18n::t("read aloud"), playing: false, far: None });
        }
        let m = self.media.borrow().clone()?;
        let (at, of) = (m.timestamp(), m.duration());
        // (one that was only opened isn't being heard)
        (m.is_playing() || (at > 0 && !m.is_ended())).then(|| crate::statusbar::Now {
            title,
            who: self.source().narrator.to_string(),
            playing: m.is_playing(),
            far: (of > 0).then(|| (at as f64 / of as f64).clamp(0.0, 1.0)),
        })
    }

    /// Reading aloud ends, from wherever you are.
    pub fn quiet(&self) {
        self.stop_voice();
        self.from.set(None);
        self.at.set(0);
        if let Some(m) = self.media.borrow().as_ref() {
            m.pause();
            m.seek(0);
        }
        self.set_playing_icon(false);
    }

    #[cfg(test)]
    pub fn set_by_voice(&self) {
        self.voice.set(true);
    }

    /// The verse the voice is at.
    #[cfg(test)]
    pub fn verse(&self) -> u16 {
        self.at.get()
    }

    pub fn is_shown(&self) -> bool {
        self.root.reveals_child()
    }

    pub fn show(&self) {
        self.root.set_reveal_child(true);
        self.tip.set_reveal_child(false);
    }


    pub fn hide(&self) {
        self.stop_voice();
        let m = self.media.borrow().clone();
        if let Some(m) = m {
            m.pause();
        }
        self.root.set_reveal_child(false);
    }

    fn dismiss_tip(&self) {
        self.tip.set_reveal_child(false);
        let mut c = self.ctx.config.borrow_mut();
        if !c.dismissed_tips.iter().any(|t| t == "audio") {
            c.dismissed_tips.push("audio".into());
        }
        drop(c);
        self.ctx.save_config();
    }

    fn source(&self) -> &'static AudioSource {
        audio::source(&self.current.borrow().0).unwrap_or(&audio::SOURCES[0])
    }

    /// Follow the reader to a chapter. `module` is the text being read.
    pub fn set_chapter(
        &self,
        module: &str,
        book: &str,
        chapter: u16,
        chapters: u16,
        tip_allowed: bool,
    ) {
        let src = audio::for_version(module).unwrap_or(&audio::SOURCES[0]);
        let same = {
            let c = self.current.borrow();
            c.0 == src.id && c.1 == book && c.2 == chapter
        };
        *self.current.borrow_mut() = (src.id.to_string(), book.to_string(), chapter, chapters);
        let available = src.url(book, chapter).is_some();
        let moved = *self.module.borrow() != module || !same;
        *self.module.borrow_mut() = module.to_string();
        if moved {
            self.this_one.set(false);
        }
        let voice = !self.this_one.get() && {
            let c = self.ctx.config.borrow();
            reads_with_voice(c.read_aloud, crate::speech::available(), c.use_recordings, (src.reads(module) || c.narrated) && available && !c.voiced)
        };
        self.voice.set(voice);
        if moved {
            self.at.set(0);
            self.from.set(None);
            self.resume.set(None);
        }
        self.offer_other_reader(src, module, available);
        if voice {
            self.stands_in.set(false);
            self.set_voice_chapter(module, book, chapter, moved);
            return;
        }
        // the same page drawn again: the voice reads on
        if !moved && self.stands_in.get() && self.speaker.is_speaking() {
            return;
        }
        self.stop_voice();
        self.play.set_visible(true);
        for b in &self.skips {
            b.set_visible(true);
        }
        self.speed_row.set_visible(false);
        let cfg = self.ctx.config.borrow();
        let show_tip = tip_allowed
            && available
            && cfg.feature_tips
            && !cfg.dismissed_tips.iter().any(|t| t == "audio")
            && !self.is_shown();
        drop(cfg);
        self.tip.set_reveal_child(show_tip);
        let name = bible_core::Ref::new(book, chapter, 0).book_name();
        self.title.set_text(&format!("{name} {chapter}"));
        if same && !self.stands_in.get() && (self.media.borrow().is_some() || self.pending.borrow().is_some()) {
            return;
        }
        self.load(available);
    }

    /// The recording and who reads it.
    fn reader_line(&self) -> String {
        let src = self.source();
        let note = if src.reads(&self.module.borrow()) { String::new() } else { format!(" · reads the {}", src.versions[0]) };
        format!("{}, read by {}{note}", src.title, src.narrator)
    }

    /// Who can read this chapter, and who does.
    fn offer_other_reader(&self, src: &AudioSource, module: &str, available: bool) {
        let c = self.ctx.config.borrow();
        let choice = available && c.use_recordings && c.read_aloud && (self.voice.get() || crate::speech::available());
        drop(c);
        // (hidden while it's set: `read_by` hears only a person)
        self.who.set_visible(false);
        self.by[usize::from(self.voice.get())].set_active(true);
        self.who.set_visible(choice);
        self.by[0].set_tooltip_text(Some(&format!("{} {}: {}", crate::i18n::t("Read by"), src.narrator, src.title)));
        self.differs.set_visible(!self.voice.get() && available && !src.reads(module));
    }

    /// The bar for a chapter the voice reads: Play, and what reads it.
    fn set_voice_chapter(&self, module: &str, book: &str, chapter: u16, moved: bool) {
        self.tip.set_reveal_child(false);
        if let Some(m) = self.media.borrow_mut().take() {
            m.pause();
        }
        *self.pending.borrow_mut() = None;
        let name = bible_core::Ref::new(book, chapter, 0).book_name();
        self.title.set_text(&format!("{name} {chapter}"));
        // the abbreviation people know ("KJV"), not the module's file name
        let abbr = self.ctx.lib().get(module).map(|m| m.abbreviation().to_string()).unwrap_or_else(|| module.to_string());
        self.sub.set_text(&format!("{abbr} · {}", crate::i18n::t("your computer's voice")));
        self.controls.set_visible(false);
        for b in &self.skips {
            b.set_visible(false);
        }
        self.speed_row.set_visible(true);
        self.dl.set_visible(false);
        self.dl_book.set_visible(false);
        self.play.set_visible(true);
        self.play.set_sensitive(true);
        if moved {
            self.speaker.stop();
            if self.autoplay.replace(false) {
                // into the next chapter: read on once it's on screen
                let w = self.me.borrow().clone();
                glib::idle_add_local_once(move || {
                    if let Some(p) = w.upgrade() {
                        p.speak();
                    }
                });
            } else {
                self.stop_voice();
            }
        }
    }

    /// Show the current chapter's state: ready to play, or offer to download it.
    /// The audio file itself is opened only when playback starts.
    fn load(&self, available: bool) {
        let old = self.media.borrow_mut().take();
        if let Some(m) = old {
            m.pause();
        }
        let (_, book, chapter, _) = self.current.borrow().clone();
        let src = self.source();
        let path = audio::path(src, &book, chapter);
        let have = path.is_file();
        self.controls.set_visible(have);
        // no recording here (or it can't be had, offline): the voice reads
        let c = self.ctx.config.borrow();
        let stands_in = !have && c.read_aloud && crate::speech::available();
        drop(c);
        self.stands_in.set(stands_in);
        self.speed_row.set_visible(stands_in);
        for b in &self.skips {
            b.set_visible(!stands_in);
        }
        self.play.set_sensitive(have || stands_in);
        self.dl.set_visible(!have && available && !self.busy.get());
        self.dl_book.set_visible(!have && available && !self.busy.get());
        if !available {
            self.sub.set_text(&crate::i18n::t("No recording of this book yet"));
        } else if stands_in {
            self.sub.set_text(&crate::i18n::t("Your computer’s voice, until the recording is downloaded"));
        } else {
            self.sub.set_text(&self.reader_line());
        }
        self.set_playing_icon(false);
        self.scale.set_value(0.0);
        self.time.set_text("0:00");
        *self.pending.borrow_mut() = have.then_some(path);
        if !have {
            if self.autoplay.replace(false) && stands_in {
                // into the next chapter: read on once it's on screen
                let w = self.me.borrow().clone();
                glib::idle_add_local_once(move || {
                    if let Some(p) = w.upgrade().filter(|p| p.stands_in.get()) {
                        p.speak();
                    }
                });
            }
            return;
        }
        if self.autoplay.replace(false) {
            self.start();
        }
    }

    /// The media for the current chapter, opening the file on first use.
    fn media(&self) -> Option<Rc<Playback>> {
        if let Some(m) = self.media.borrow().as_ref() {
            return Some(m.clone());
        }
        let path = self.pending.borrow().clone()?;
        crate::log::info(&format!("audio: opening {}", path.display()));
        let w1 = self.me.borrow().clone();
        let w2 = self.me.borrow().clone();
        let w3 = self.me.borrow().clone();
        let m = Playback::open(
            &path,
            move || {
                if let Some(p) = w1.upgrade() {
                    p.tick();
                }
            },
            move || {
                let Some(p) = w2.upgrade() else { return };
                p.set_playing_icon(false);
                if p.continuous.is_active() {
                    let pw = p.me.borrow().clone();
                    glib::idle_add_local_once(move || {
                        if let Some(p) = pw.upgrade() {
                            p.turn(true);
                        }
                    });
                }
            },
            move |e| {
                if let Some(p) = w3.upgrade() {
                    crate::log::error(&format!("audio: playback error: {e}"));
                    p.ctx.toast(&crate::i18n::t("Couldn’t play this audio file"));
                    p.set_playing_icon(false);
                }
            },
        )?;
        *self.media.borrow_mut() = Some(m.clone());
        let (_, book, chapter, _) = self.current.borrow().clone();
        let src = self.source();
        crate::mpris::set_track(crate::mpris::Track {
            title: bible_core::Ref::new(&book, chapter, 0).to_string(),
            artist: src.narrator.to_string(),
            album: src.title.to_string(),
            length: 0,
        });
        Some(m)
    }

    fn start(&self) {
        if self.by_voice() {
            if !self.speaker.is_speaking() {
                self.speak();
            }
            return;
        }
        if let Some(m) = self.media() {
            self.ctx.bar().begin("reader");
            if m.is_ended() {
                m.seek(0);
            }
            m.play();
            self.set_playing_icon(m.is_playing());
        }
    }

    fn tick(&self) {
        let Some(m) = self.media.borrow().clone() else { return };
        let d = m.duration();
        if let Some(far) = self.resume.get().filter(|_| d > 0) {
            self.resume.set(None);
            m.seek((far * d as f64) as i64);
        }
        let t = m.timestamp();
        self.seeking.set(true);
        self.scale
            .set_value(if d > 0 { t as f64 / d as f64 } else { 0.0 });
        self.seeking.set(false);
        self.time.set_text(&format!("{} / {}", clock(t), clock(d)));
    }

    fn set_playing_icon(&self, playing: bool) {
        crate::mpris::set_status(if playing { "Playing" } else if self.media.borrow().is_some() { "Paused" } else { "Stopped" });
        self.play.set_icon_name(if playing {
            "media-playback-pause-symbolic"
        } else {
            "media-playback-start-symbolic"
        });
        let does = crate::i18n::t(if playing { "Pause" } else { "Play" });
        self.play.set_tooltip_text(Some(&does));
        // (its name, too: a screen reader said "Play" of it all along)
        self.play.update_property(&[gtk::accessible::Property::Label(&does)]);
    }

    pub fn toggle(&self) {
        if self.by_voice() {
            if self.speaker.is_speaking() {
                self.stop_voice();
            } else {
                self.speak();
            }
            return;
        }
        let playing = self.media.borrow().as_ref().is_some_and(|m| m.is_playing());
        if playing {
            if let Some(m) = self.media.borrow().clone() {
                m.pause();
            }
            self.set_playing_icon(false);
        } else {
            self.start();
        }
    }

    /// Start the current chapter (used by the Library's play buttons).
    pub fn play_now(&self) {
        self.show();
        self.start();
    }

    /// Start this chapter's recording, asked for by name: the computer's
    /// voice goes on reading the others, if that's what you've picked.
    pub fn play_recording(&self) {
        if self.voice.get() {
            let (_, book, chapter, chapters) = self.current.borrow().clone();
            let module = self.module.borrow().clone();
            self.stop_voice();
            self.this_one.set(true);
            self.set_chapter(&module, &book, chapter, chapters, false);
        }
        self.play_now();
    }

    fn skip(&self, secs: i64) {
        let m = self.media.borrow().clone();
        if let Some(m) = m {
            let t = (m.timestamp() + secs * 1_000_000).clamp(0, m.duration().max(0));
            m.seek(t);
        }
    }

    fn download(&self, whole_book: bool) {
        let (sid, book, chapter, chapters) = self.current.borrow().clone();
        let Some(src) = audio::source(&sid) else {
            return;
        };
        let list: Vec<u16> = if whole_book {
            (1..=chapters.max(1))
                .filter(|c| !audio::is_downloaded(src, &book, *c))
                .collect()
        } else {
            vec![chapter]
        };
        if list.is_empty() {
            return;
        }
        if self.busy.get() || matches!(crate::jobs::stands(&format!("audio:{}:{book}", src.id)), Some(crate::jobs::Stands::Coming(_) | crate::jobs::Stands::Later)) {
            return self.ctx.toast(&crate::i18n::t("It’s downloading already"));
        }
        self.busy.set(true);
        self.dl.set_visible(false);
        self.dl_book.set_visible(false);
        self.progress.set_visible(true);
        self.progress.set_fraction(0.0);
        self.progress.set_text(Some("Starting…"));
        let (tx, rx) = std::sync::mpsc::channel::<(usize, usize, u64, u64)>();
        let bar = self.progress.clone();
        let tick = glib::timeout_add_local(std::time::Duration::from_millis(120), move || {
            while let Ok((i, n, d, t)) = rx.try_recv() {
                let part = if t > 0 { d as f64 / t as f64 } else { 0.0 };
                bar.set_fraction((i as f64 + part) / n as f64);
                bar.set_text(Some(&if n > 1 {
                    format!("Chapter {} of {n}", i + 1)
                } else {
                    format!(
                        "{} of {}",
                        audio::size(d),
                        if t > 0 { audio::size(t) } else { "?".into() }
                    )
                }));
            }
            glib::ControlFlow::Continue
        });
        let w = self.me.borrow().clone();
        let total = list.len();
        glib::spawn_future_local(async move {
            let b = book.clone();
            let res = gio::spawn_blocking(move || crate::jobs::run(&format!("audio:{}:{b}", src.id), &format!("{} · {}", bible_core::Ref::new(&b, 1, 0).book_name(), crate::i18n::t("read aloud")), "audio-headphones-symbolic", None, || -> Result<usize, String> {
                let mut got = 0;
                for (i, c) in list.iter().enumerate() {
                    let Some(url) = src.url(&b, *c) else { continue };
                    if total > 1 {
                        crate::jobs::parts(i as u64, total as u64);
                    }
                    let dest = audio::path(src, &b, *c);
                    bible_sword::install::download_file(&url, &dest, &mut |d, t| {
                        let _ = tx.send((i, total, d, t));
                    })
                    .map_err(|e| {
                        format!("{} {c}: {e}", bible_core::Ref::new(&b, *c, 0).book_name())
                    })?;
                    got += 1;
                }
                Ok(got)
            }))
            .await;
            tick.remove();
            let Some(p) = w.upgrade() else { return };
            p.busy.set(false);
            p.progress.set_visible(false);
            // what's being heard now goes on: the bar changes only if nothing is
            let now = p.current.borrow().clone();
            let quiet = !p.voice.get() && !p.speaker.is_speaking() && !p.media.borrow().as_ref().is_some_and(|m| m.is_playing());
            let load = |play: bool| {
                if quiet {
                    p.autoplay.set(play && p.is_shown() && !p.ctx.bar().is_other("reader") && (&now.0, &now.1, now.2) == (&sid, &book, chapter));
                    p.load(p.source().url(&now.1, now.2).is_some());
                }
            };
            match res {
                Ok(Ok(n)) => {
                    crate::log::info(&format!("audio: downloaded {n} chapter(s) of {book}"));
                    p.ctx.toast(&if n == 1 {
                        "Chapter audio downloaded".to_string()
                    } else {
                        format!("Downloaded {n} chapters")
                    });
                    load(!whole_book);
                    p.ctx.refresh_all();
                }
                Ok(Err(e)) => {
                    crate::log::error(&format!("audio: download failed: {e}"));
                    p.ctx.toast_download_failed(&e.to_string());
                    load(false);
                }
                Err(_) => load(false),
            }
        });
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use gtk::prelude::*;

    #[test]
    fn the_player_bar_fits_half_a_laptop_screen() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let p = super::Player::new(&ctx);
            let (min, _, _, _) = p.root.measure(gtk::Orientation::Horizontal, -1);
            // the pill shares a row with the trail or the tabs at 640 px
            assert!(min <= 300, "the player pill needs {min} px");
            // the downloads say what they get, in words and on hover
            for b in [&p.dl, &p.dl_book] {
                assert!(b.tooltip_text().is_some_and(|t| t.starts_with("Download")));
                assert!(b.child().and_downcast::<adw::ButtonContent>().is_some_and(|c| !c.label().is_empty()));
            }
            // the whole player opens from the pill
            let pop = crate::testutil::find_named(p.root.upcast_ref(), "player-info").and_downcast::<gtk::MenuButton>().and_then(|b| b.popover()).expect("the player");
            let inside = crate::testutil::descendants(pop.upcast_ref());
            assert!(inside.iter().any(|w| w.widget_name() == "player-big"), "play and pause, large");
            assert!(inside.iter().any(|w| w.is::<gtk::Scale>()), "the scrubber");
            let keep = inside.iter().find_map(|w| w.clone().downcast::<gtk::Switch>().ok()).expect("keep playing into the next chapter");
            assert!(keep.is_active(), "on to begin with");
        });
    }

    #[test]
    fn the_voice_reads_where_no_recording_does() {
        use super::reads_with_voice as v;
        assert!(v(true, true, true, false), "the KJV: no recording reads it");
        assert!(!v(true, true, true, true), "the BSB: its recording does");
        assert!(v(true, true, false, true), "recordings off: the voice reads the BSB too");
        assert!(!v(false, true, false, false), "reading aloud off");
        assert!(!v(true, false, false, false), "no voice on this computer");
    }

    /// The owner: "figure out how to quickly switch between recorded audio
    /// and orca reader".
    #[cfg(unix)]
    #[test]
    fn who_reads_is_one_switch_and_goes_on_from_the_same_place() {
        with_voice(|p| {
            voice("who", "sleep 5");
            {
                let mut c = p.ctx.config.borrow_mut();
                (c.read_aloud, c.use_recordings, c.narrated, c.voiced) = (true, true, false, false);
            }
            if !crate::speech::available() {
                return;
            }
            let src = &bible_core::audio::SOURCES[0];
            p.set_chapter("AKJV", "Lev", 27, 27, false);
            assert!(p.who.get_visible() && p.by[1].is_active() && !p.differs.get_visible(), "both are there, and who reads is marked");
            assert!(!p.ctx.config.borrow().narrated, "only when asked for");
            // halfway through, to the recording
            bible_sword::install::set_offline(true);
            p.at.set(6);
            p.by[0].set_active(true);
            assert!(!p.voice.get() && p.differs.get_visible());
            assert!(p.resume.get().is_some_and(|f| (0.4..0.6).contains(&f)), "about where it was: {:?}", p.resume.get());
            assert!(p.busy.get() || p.stands_in.get(), "it's being got");
            assert!(p.ctx.config.borrow().narrated, "kept for the next chapter");
            wait(300);
            bible_sword::install::set_offline(false);
            // and back
            p.by[1].set_active(true);
            assert!(p.voice.get() && p.ctx.config.borrow().voiced && !p.ctx.config.borrow().narrated);
            // the version the recording reads can have the voice too
            p.set_chapter(src.versions[0], "Lev", 27, 27, false);
            assert!(p.voice.get() && p.who.get_visible());
            // QA: a chapter's recording asked for by name is what plays, and
            // the voice still reads the others
            p.play_recording();
            assert!(!p.voice.get() && p.by[0].is_active() && p.ctx.config.borrow().voiced);
            p.set_chapter(src.versions[0], "Lev", 27, 27, false);
            assert!(!p.voice.get(), "the page drawn again");
            p.stop_voice();
            p.set_chapter(src.versions[0], "Lev", 26, 27, false);
            assert!(p.voice.get(), "the next is as you've picked");
            // QA: back to the voice from verse 6, and then another verse picked:
            // it reads from that one
            let on = std::rc::Rc::new(std::cell::Cell::new(1));
            let o = on.clone();
            p.set_verses(move || ((1..=9).map(|v| (v, "words words".to_string())).collect(), o.get(), "en".into()));
            p.from.set(Some((6, 1)));
            on.set(3);
            p.speak();
            assert_eq!(p.from.get(), None);
            wait(300);
            assert_eq!(p.at.get(), 3);
            p.stop_voice();
            // QA: it's being got already: the progress stays
            p.busy.set(true);
            p.progress.set_visible(true);
            p.by[0].set_active(true);
            assert!(p.busy.get() && p.progress.get_visible());
            p.busy.set(false);
            // with recordings off there's nothing to choose
            p.ctx.config.borrow_mut().use_recordings = false;
            p.set_chapter("AKJV", "Lev", 27, 27, false);
            assert!(!p.who.get_visible());
            let mut c = p.ctx.config.borrow_mut();
            (c.use_recordings, c.narrated, c.voiced) = (true, false, false);
            c.save();
        });
    }

    #[test]
    fn a_chapter_for_the_voice_shows_play_and_who_reads_it() {
        crate::testutil::gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let p = super::Player::new(&ctx);
            p.set_verses(|| (vec![(1, "In the beginning".into())], 0, "en".into()));
            let heard = std::rc::Rc::new(std::cell::Cell::new(99));
            let h = heard.clone();
            p.set_on_verse(move |v| h.set(v));
            p.voice.set(true);
            p.set_voice_chapter("KJV", "Gen", 1, true);
            assert!(p.voice.get());
            assert_eq!(p.sub.text(), "KJV · your computer's voice");
            assert!(!p.controls.is_visible() && !p.dl.is_visible(), "no recording to scrub or download");
            assert!(p.skips.iter().all(|b| !b.is_visible()));
            assert!(p.play.is_visible() && p.play.is_sensitive());
            // stopping when nothing is read leaves Play ready
            p.stop_voice();
            assert!(p.play.icon_name().is_some_and(|i| i.contains("start")), "Play again after Stop");
            p.hide();
            let _ = heard.get();
        });
    }

    /// spd-say's stand-in: reads its input, then runs `body`.
    #[cfg(unix)]
    pub(crate) fn voice(name: &str, body: &str) {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("bible-voice-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let s = d.join("spd-say");
        std::fs::write(&s, format!("#!/bin/sh\n[ \"$1\" = -S ] && exit 0\ncat > /dev/null\n{body}\n")).unwrap();
        std::fs::set_permissions(&s, std::fs::Permissions::from_mode(0o755)).unwrap();
        *crate::speech::tests::STAND_IN.lock().unwrap() = Some(s);
    }

    #[cfg(unix)]
    fn wait(ms: u64) {
        let t = std::time::Instant::now();
        while t.elapsed().as_millis() < ms as u128 {
            crate::testutil::pump();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    /// Runs `f` with a player that reads Genesis 1 with the voice.
    #[cfg(unix)]
    fn with_voice(f: fn(std::rc::Rc<super::Player>)) {
        crate::testutil::gtk_test(move || {
            let _one = crate::speech::tests::ONE.lock().unwrap_or_else(|e| e.into_inner());
            let p = super::Player::new(&crate::testutil::ctx());
            p.set_verses(|| ((1..=10).map(|v| (v, format!("verse {v}"))).collect(), 0, "en".into()));
            p.voice.set(true);
            p.set_voice_chapter("KJV", "Gen", 1, true);
            f(p);
            *crate::speech::tests::STAND_IN.lock().unwrap() = None;
        });
    }

    #[cfg(unix)]
    #[test]
    fn the_media_controls_start_and_stop_the_voice() {
        use crate::mpris::Command as C;
        with_voice(|p| {
            voice("keys", "sleep 5");
            p.asked(C::PlayPause);
            wait(200);
            assert!(p.speaker.is_speaking());
            p.asked(C::Pause);
            assert!(!p.speaker.is_speaking(), "Pause, and Stop");
        });
    }

    /// Marcus: a recording that couldn't download left Play greyed out, with
    /// a voice in the computer that could have read.
    #[cfg(unix)]
    #[test]
    fn without_its_recording_the_voice_reads() {
        with_voice(|p| {
            voice("standsin", "sleep 5");
            // a chapter whose recording isn't downloaded, in the version it reads
            p.ctx.config.borrow_mut().read_aloud = true;
            p.ctx.config.borrow_mut().use_recordings = true;
            p.stop_voice();
            let src = &bible_core::audio::SOURCES[0];
            assert!(!bible_core::audio::is_downloaded(src, "Lev", 27));
            p.set_chapter(src.versions[0], "Lev", 27, 27, false);
            if !crate::speech::available() {
                return; // no voice on this computer at all
            }
            assert!(!p.voice.get() && p.play.is_sensitive(), "Play works");
            assert!(p.dl.get_visible(), "and the recording is still offered");
            assert!(p.sub.text().contains("voice"), "{}", p.sub.text());
            p.toggle();
            wait(200);
            assert!(p.speaker.is_speaking());
            p.set_chapter(src.versions[0], "Lev", 27, 27, false);
            assert!(p.speaker.is_speaking(), "the page drawn again: it reads on");
            p.toggle();
            assert!(!p.speaker.is_speaking());
            // on into the next chapter, which has none either
            p.autoplay.set(true);
            p.set_chapter(src.versions[0], "Num", 1, 36, false);
            wait(300);
            assert!(p.speaker.is_speaking(), "the next chapter too");
            p.stop_voice();
        });
    }

    #[cfg(unix)]
    #[test]
    fn a_voice_that_cant_speak_doesnt_turn_the_pages() {
        with_voice(|p| {
            for body in ["exit 1", "exit 0"] {
                voice("silent", body);
                let n = std::rc::Rc::new(std::cell::Cell::new(1u16));
                let (w, m) = (std::rc::Rc::downgrade(&p), n.clone());
                p.set_on_next(move || {
                    m.set(m.get() + 1);
                    if m.get() < 50 {
                        w.upgrade().unwrap().set_voice_chapter("KJV", "Gen", m.get(), true);
                    }
                });
                p.speak();
                wait(1500);
                let said = p.title.text();
                p.set_on_next(|| {});
                p.stop_voice();
                assert_eq!(n.get(), 1, "{body}: nothing was heard");
                if body == "exit 1" {
                    // Marcus: it went back to Play, and nothing said why
                    assert_eq!(said, "The voice didn’t answer");
                }
            }
        });
    }

    #[cfg(unix)]
    #[test]
    fn after_the_last_chapter_another_opened_by_hand_stays_quiet() {
        with_voice(|p| {
            voice("last", "sleep 0.1");
            let asked = std::rc::Rc::new(std::cell::Cell::new(0));
            let a = asked.clone();
            p.set_on_next(move || a.set(a.get() + 1)); // Revelation 22: nowhere to go
            p.speak();
            wait(3000);
            assert_eq!(asked.get(), 1, "read to its end");
            voice("last2", "sleep 5");
            p.set_voice_chapter("KJV", "John", 3, true);
            wait(300);
            let speaks = p.speaker.is_speaking();
            p.stop_voice();
            assert!(!speaks);
        });
    }

    #[cfg(unix)]
    #[test]
    fn a_download_that_ends_leaves_the_voice_s_player_alone() {
        with_voice(|p| {
            bible_sword::install::set_offline(true);
            p.voice.set(false);
            p.ctx.config.borrow_mut().read_aloud = false;
            p.set_chapter("BSB", "Gen", 1, 50, false);
            p.download(false);
            voice("dl", "sleep 3");
            p.voice.set(true);
            p.set_voice_chapter("KJV", "Gen", 1, true);
            p.speak();
            wait(800);
            let (sens, icon, dl, speaking) = (p.play.is_sensitive(), p.play.icon_name(), p.dl.is_visible(), p.speaker.is_speaking());
            p.stop_voice();
            bible_sword::install::set_offline(false);
            assert!(speaking && sens && !dl, "Play {sens}, Download shown {dl}");
            assert_eq!(icon.as_deref(), Some("media-playback-pause-symbolic"));
        });
    }

    /// QA, 31 December: Pause in the bottom bar took its own Play away; the
    /// media keys read with no player to be seen; a recording that came while
    /// the voice stood in was passed over; and the button's name stayed "Play".
    #[cfg(unix)]
    #[test]
    fn paused_it_waits_where_it_was_and_the_media_keys_show_the_player() {
        use crate::mpris::Command as C;
        with_voice(|p| {
            voice("pause", "sleep 0.1");
            p.set_verses(|| ((1..=40).map(|v| (v, format!("verse {v}"))).collect(), 0, "en".into()));
            p.asked(C::Play);
            assert!(p.is_shown() && p.speaker.is_speaking());
            for _ in 0..100 {
                wait(20);
                if p.at.get() >= 4 {
                    break;
                }
            }
            p.asked(C::Pause);
            let at = p.from.get().expect("where it goes on from").0;
            assert!(at >= 4 && p.now().is_some_and(|n| !n.playing), "still there, to go on");
            p.toggle();
            wait(150);
            assert!(p.now().is_some_and(|n| n.playing) && p.at.get() >= at, "on from {at}, at {}", p.at.get());
            // stopped, it's over
            p.quiet();
            assert!(p.now().is_none() && p.from.get().is_none());
            // one thing at a time: a story begins, and the Bible stops
            let (a, b, c) = (p.clone(), p.clone(), p.clone());
            p.ctx.bar().set_aloud("reader", crate::statusbar::Aloud { now: Box::new(move || a.now()), toggle: Box::new(move || b.toggle()), stop: Box::new(move || c.quiet()) });
            p.toggle();
            wait(50);
            p.ctx.bar().begin("children");
            assert!(!p.speaker.is_speaking());
        });
    }
}
