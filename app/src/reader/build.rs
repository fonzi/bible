//! The reader's widgets, built in parts: the header, the passage picker
//! and the text. Reader::new wires them together.

use super::*;

/// The chapter's text: the verse list, the tip bar and the empty state.
pub(super) struct Text {
    pub list: gtk::ListBox,
    pub clamp: adw::Clamp,
    pub tip_label: gtk::Label,
    pub tip_btn: gtk::Button,
    pub tip_close: gtk::Button,
    pub tip: gtk::Revealer,
    pub scroller: gtk::ScrolledWindow,
    pub empty_btn: gtk::Button,
    pub content_stack: gtk::Stack,
    pub sticky: gtk::Label,
}

pub(super) fn text(player: &crate::audio::Player) -> Text {
    let list = gtk::ListBox::new();
    list.add_css_class("verses");
    list.set_selection_mode(gtk::SelectionMode::None);
    let clamp = adw::Clamp::builder()
        .maximum_size(760)
        .tightening_threshold(600)
        .child(&list)
        .build();
    clamp.set_margin_top(18);
    clamp.set_margin_bottom(48);
    clamp.set_margin_start(24);
    clamp.set_margin_end(24);
    let tip_label = gtk::Label::new(None);
    tip_label.set_wrap(true);
    tip_label.set_xalign(0.0);
    tip_label.set_hexpand(true);
    let tip_btn = gtk::Button::with_label(crate::i18n::t("Open Downloads").as_str());
    tip_btn.add_css_class("suggested-action");
    let tip_close = gtk::Button::from_icon_name("window-close-symbolic");
    tip_close.add_css_class("flat");
    tip_close.add_css_class("circular");
    tip_close.set_tooltip_text(Some(crate::i18n::t("Dismiss").as_str()));
    let tip_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    tip_row.add_css_class("tip-bar");
    tip_row.append(&gtk::Image::from_icon_name("dialog-information-symbolic"));
    tip_row.append(&tip_label);
    tip_row.append(&tip_btn);
    tip_row.append(&tip_close);
    let tip = gtk::Revealer::builder()
        .child(&tip_row)
        .transition_type(gtk::RevealerTransitionType::SlideDown)
        .build();
    let text_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
    text_box.append(&tip);
    text_box.append(&player.tip);
    text_box.append(&clamp);
    let scroller = gtk::ScrolledWindow::builder()
        .child(&text_box)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .build();
    scroller.add_css_class("reader-page");
    let empty = adw::StatusPage::builder()
        .icon_name("bibleapp-book-symbolic")
        .title(crate::i18n::t("No Bibles yet").as_str())
        .description(crate::i18n::t("Download a Bible from Downloads to start reading. It suggests the one that turns on the most features, and everything works offline once it’s installed.").as_str())
        .build();
    let empty_btn = gtk::Button::with_label(crate::i18n::t("Open Downloads").as_str());
    empty_btn.add_css_class("pill");
    empty_btn.add_css_class("suggested-action");
    empty_btn.set_halign(gtk::Align::Center);
    empty.set_child(Some(&empty_btn));
    let content_stack = gtk::Stack::new();
    content_stack.set_transition_type(gtk::StackTransitionType::Crossfade);
    // once the chapter heading scrolls away, a small one stays at the top
    let sticky = gtk::Label::builder().xalign(0.0).hexpand(true).css_classes(["sticky-heading"]).build();
    let sticky_rev = gtk::Revealer::builder()
        .transition_type(gtk::RevealerTransitionType::Crossfade)
        .child(&sticky)
        .valign(gtk::Align::Start)
        .halign(gtk::Align::Fill)
        .hexpand(true)
        .can_target(false)
        .build();
    let r = sticky_rev.clone();
    scroller.vadjustment().connect_value_changed(move |a| r.set_reveal_child(sticky_shows(a.value())));
    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(&scroller));
    overlay.add_overlay(&sticky_rev);
    content_stack.add_named(&overlay, Some("text"));
    content_stack.add_named(&empty, Some("empty"));
    Text { list, clamp, tip_label, tip_btn, tip_close, tip, scroller, empty_btn, content_stack, sticky }
}

/// The small heading shows once the page has scrolled past the big one.
pub(super) fn sticky_shows(scrolled: f64) -> bool {
    scrolled > 72.0
}

/// The passage picker: type a reference, or pick a book and then a chapter.
pub(super) struct Picker {
    pub picker_stack: gtk::Stack,
    pub go_entry: gtk::SearchEntry,
    pub book_list: gtk::ListBox,
    pub chapter_box: gtk::FlowBox,
    pub back: gtk::Button,
    pub picker_book_title: gtk::Label,
}

pub(super) fn picker(passage_popover: &gtk::Popover) -> Picker {
    let picker_stack = gtk::Stack::new();
    picker_stack.set_transition_type(gtk::StackTransitionType::SlideLeftRight);
    let go_entry = gtk::SearchEntry::new();
    go_entry.set_placeholder_text(Some(crate::i18n::t("Go to… John 3:16").as_str()));
    let book_list = gtk::ListBox::new();
    book_list.add_css_class("navigation-sidebar");
    let books_scroll = gtk::ScrolledWindow::builder()
        .child(&book_list)
        .min_content_height(380)
        .max_content_height(460)
        .propagate_natural_height(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .build();
    let books_page = gtk::Box::new(gtk::Orientation::Vertical, 8);
    books_page.append(&go_entry);
    books_page.append(&books_scroll);
    let chapter_box = gtk::FlowBox::new();
    chapter_box.set_max_children_per_line(8);
    chapter_box.set_min_children_per_line(6);
    chapter_box.set_selection_mode(gtk::SelectionMode::None);
    chapter_box.set_homogeneous(true);
    chapter_box.set_row_spacing(4);
    chapter_box.set_column_spacing(4);
    let back = gtk::Button::from_icon_name("go-previous-symbolic");
    back.set_tooltip_text(Some(crate::i18n::t("Back to books").as_str()));
    back.add_css_class("flat");
    let picker_book_title = gtk::Label::new(None);
    picker_book_title.add_css_class("heading");
    let ch_head = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    ch_head.append(&back);
    ch_head.append(&picker_book_title);
    let ch_scroll = gtk::ScrolledWindow::builder()
        .child(&chapter_box)
        .min_content_height(200)
        .max_content_height(420)
        .propagate_natural_height(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .build();
    let ch_page = gtk::Box::new(gtk::Orientation::Vertical, 8);
    ch_page.append(&ch_head);
    ch_page.append(&ch_scroll);
    picker_stack.add_named(&books_page, Some("books"));
    picker_stack.add_named(&ch_page, Some("chapters"));
    picker_stack.set_size_request(320, -1);
    picker_stack.set_vhomogeneous(false);
    picker_stack.set_interpolate_size(true);
    passage_popover.set_child(Some(&picker_stack));

    Picker { picker_stack, go_entry, book_list, chapter_box, back, picker_book_title }
}

/// The header bar and everything in it: passage, verse and version menus, the panel toggles and the More menu.
pub(super) struct Header {
    pub header: adw::HeaderBar,
    pub prev: gtk::Button,
    pub next: gtk::Button,
    pub passage_btn: gtk::MenuButton,
    pub passage_popover: gtk::Popover,
    pub version_dd: gtk::DropDown,
    pub version_notes: Rc<RefCell<Vec<String>>>,
    pub title_box: gtk::Box,
    pub verse_btn: gtk::MenuButton,
    pub verse_flow: gtk::FlowBox,
    pub verse_pop: gtk::Popover,
    pub panel_toggle: gtk::ToggleButton,
    pub par_toggle: gtk::ToggleButton,
    pub par_dd: gtk::DropDown,
    #[cfg_attr(not(test), allow(dead_code))]
    pub par_btn: gtk::MenuButton,
    pub il_toggle: gtk::ToggleButton,
    pub study_btn: gtk::ToggleButton,
    pub listen_toggle: gtk::ToggleButton,
    pub listen_b: gtk::Button,
    pub present_b: gtk::Button,
    pub arcs_b: gtk::Button,
    pub export_b: gtk::Button,
    pub copy_ch_b: gtk::Button,
    pub more_pop: gtk::Popover,
    pub player: Rc<crate::audio::Player>,
}

/// A version picker: a menu button showing the chosen Bible's short,
/// ellipsized name, with every Bible (and its note) listed in its popover.
/// It drives `version_dd`, which holds the list and the choice. The first
/// version and the side-by-side one use the same picker, so they look and
/// read the same.
fn version_picker(version_dd: &gtk::DropDown, version_notes: &Rc<RefCell<Vec<String>>>, what: &'static str) -> gtk::MenuButton {
    let version_btn = gtk::MenuButton::new();
    version_btn.set_always_show_arrow(true);
    version_btn.set_tooltip_text(Some(crate::i18n::t(what).as_str()));
    let version_lab = gtk::Label::new(None);
    version_lab.set_ellipsize(gtk::pango::EllipsizeMode::End);
    version_lab.set_max_width_chars(10);
    version_lab.set_width_chars(4);
    version_btn.set_child(Some(&version_lab));
    let version_list = gtk::ListBox::new();
    version_list.set_selection_mode(gtk::SelectionMode::None);
    version_list.add_css_class("navigation-sidebar");
    let version_scroll = gtk::ScrolledWindow::builder()
        .child(&version_list)
        .max_content_height(420)
        .propagate_natural_height(true)
        .propagate_natural_width(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .build();
    let version_pop = gtk::Popover::new();
    version_pop.set_child(Some(&version_scroll));
    version_btn.set_popover(Some(&version_pop));
    {
        let dd = version_dd.clone();
        let pop = version_pop.clone();
        version_list.connect_row_activated(move |_, row| {
            dd.set_selected(row.index() as u32);
            pop.popdown();
        });
    }
    {
        let lab = version_lab.clone();
        let btn = version_btn.clone();
        let list = version_list.clone();
        let notes = version_notes.clone();
        let update = move |dd: &gtk::DropDown| {
            let text = dd
                .selected_item()
                .and_downcast::<gtk::StringObject>()
                .map(|o| o.string().to_string())
                .unwrap_or_default();
            lab.set_text(&text);
            btn.set_tooltip_text(Some(&format!("{}: {text}", crate::i18n::t(what))));
            while let Some(c) = list.first_child() {
                list.remove(&c);
            }
            if let Some(m) = dd.model() {
                for i in 0..m.n_items() {
                    let s = m
                        .item(i)
                        .and_downcast::<gtk::StringObject>()
                        .map(|o| o.string().to_string())
                        .unwrap_or_default();
                    let row = gtk::Box::new(gtk::Orientation::Vertical, 2);
                    row.set_margin_top(3);
                    row.set_margin_bottom(3);
                    let l = gtk::Label::new(Some(&s));
                    l.set_xalign(0.0);
                    if i == dd.selected() {
                        l.add_css_class("heading");
                    }
                    row.append(&l);
                    let note = notes.borrow().get(i as usize).cloned().unwrap_or_default();
                    if !note.is_empty() && note != s {
                        let n = gtk::Label::new(Some(&note));
                        n.set_xalign(0.0);
                        n.set_wrap(true);
                        n.set_max_width_chars(34);
                        n.add_css_class("caption");
                        n.add_css_class("dim-label");
                        row.append(&n);
                    }
                    list.append(&row);
                }
            }
        };
        let u = update.clone();
        version_dd.connect_selected_notify(move |dd| u(dd));
        version_dd.connect_model_notify(move |dd| update(dd));
    }
    version_btn
}

pub(super) fn header(ctx: &Rc<Ctx>) -> Header {
    let header = adw::HeaderBar::new();
    header.pack_start(&sidebar_button(ctx));
    let prev = icon_button("go-previous-symbolic", "Previous chapter");
    let next = icon_button("go-next-symbolic", "Next chapter");

    let passage_btn = gtk::MenuButton::new();
    passage_btn.set_always_show_arrow(true);
    let passage_popover = gtk::Popover::new();
    passage_btn.set_popover(Some(&passage_popover));
    let version_dd = gtk::DropDown::from_strings(&[]);
    // full name and coverage shown under each short name in the menu
    let version_notes: Rc<RefCell<Vec<String>>> = Rc::default();
    version_dd.set_tooltip_text(Some(crate::i18n::t("Version").as_str()));
    version_dd.set_enable_search(true);
    let title_box = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    title_box.append(&prev);
    title_box.append(&passage_btn);
    // jump to a verse in this chapter
    let verse_btn = gtk::MenuButton::new();
    verse_btn.set_always_show_arrow(true);
    verse_btn.set_label(crate::i18n::t("Verse").as_str());
    verse_btn.set_tooltip_text(Some(crate::i18n::t("Go to a verse").as_str()));
    let verse_flow = gtk::FlowBox::new();
    verse_flow.set_max_children_per_line(8);
    verse_flow.set_min_children_per_line(6);
    verse_flow.set_selection_mode(gtk::SelectionMode::None);
    verse_flow.set_homogeneous(true);
    verse_flow.set_row_spacing(4);
    verse_flow.set_column_spacing(4);
    let verse_scroll = gtk::ScrolledWindow::builder()
        .child(&verse_flow)
        .min_content_width(300)
        .max_content_height(420)
        .propagate_natural_height(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .build();
    let verse_pop = gtk::Popover::new();
    verse_pop.set_child(Some(&verse_scroll));
    verse_btn.set_popover(Some(&verse_pop));
    title_box.append(&verse_btn);
    title_box.append(&next);
    // the header shows a menu button with a short, ellipsized name, so a
    // long abbreviation never widens the window; it drives version_dd
    let version_btn = version_picker(&version_dd, &version_notes, "Version");
    title_box.append(&version_btn);
    header.pack_start(&title_box);
    header.set_title_widget(Some(&gtk::Box::new(gtk::Orientation::Horizontal, 0)));

    // labelled, so the study tools can be found without hovering
    let panel_toggle = gtk::ToggleButton::new();
    panel_toggle.set_child(Some(
        &adw::ButtonContent::builder()
            .icon_name("sidebar-show-right-symbolic")
            .label(crate::i18n::t("Panel").as_str())
            // in a narrow window the word gives way to the icon
            .can_shrink(true)
            .build(),
    ));
    panel_toggle.set_tooltip_text(Some(crate::i18n::t("Side panel: commentary, notes and map").as_str()));
    // The word only shows while the panel is closed: open, the panel
    // names itself and the header needs the room.
    panel_toggle.connect_active_notify(|b| {
        if let Some(c) = b.child().and_downcast::<adw::ButtonContent>() {
            c.set_label(if b.is_active() { "" } else { crate::i18n::ts("Panel") });
        }
    });
    panel_toggle.set_active(true);
    let par_toggle = gtk::ToggleButton::new();
    par_toggle.set_icon_name("view-dual-symbolic");
    par_toggle.set_tooltip_text(Some(crate::i18n::t("Side by side").as_str()));
    // the side-by-side version: the same picker as the first; par_dd holds
    // its list and choice, and its visibility shows or hides the button
    let par_dd = gtk::DropDown::from_strings(&[]);
    par_dd.set_visible(false);
    let par_btn = version_picker(&par_dd, &version_notes, "Second version");
    par_dd.bind_property("visible", &par_btn, "visible").sync_create().build();
    let il_toggle = gtk::ToggleButton::new();
    // "Αω" (Alpha and Omega) in the scripture serif; the font list lives in CSS, since
    // Pango markup can't fall back through a list on Windows
    let il_box = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let il_aa = gtk::Label::new(Some("Αω"));
    il_aa.add_css_class("il-label");
    il_box.append(&il_aa);
    let il_word = gtk::Label::new(Some(crate::i18n::t("Original").as_str()));
    il_word.set_widget_name("il-word");
    il_box.append(&il_word);
    il_toggle.set_child(Some(&il_box));
    il_toggle.set_tooltip_text(Some(crate::i18n::t("Interlinear: Greek and Hebrew word by word").as_str()));
    header.pack_end(&panel_toggle);
    header.pack_end(&par_btn);
    header.pack_end(&il_toggle);
    // study mode: commentary and Original together, following as you read
    let study_btn = gtk::ToggleButton::builder()
        .child(&adw::ButtonContent::builder().icon_name("view-continuous-symbolic").label(crate::i18n::t("Study").as_str()).build())
        .tooltip_text(crate::i18n::t("Study mode: the commentary and the Greek or Hebrew open beside the text and follow the verse you're reading").as_str())
        .build();
    // study mode lives in the side panel's own header (see study_panel), so
    // the reader's header keeps one control for the panel
    let listen_toggle = gtk::ToggleButton::new();
    listen_toggle.set_icon_name("audio-headphones-symbolic");
    listen_toggle.set_tooltip_text(Some(crate::i18n::t("Listen to this chapter").as_str()));
    let more = gtk::MenuButton::new();
    more.set_icon_name("view-more-symbolic");
    more.set_tooltip_text(Some(crate::i18n::t("More").as_str()));
    let more_box = gtk::Box::new(gtk::Orientation::Vertical, 2);
    more_box.set_margin_top(6);
    more_box.set_margin_bottom(6);
    more_box.set_margin_start(6);
    more_box.set_margin_end(6);
    let menu_item = |label: &str, icon: &str| {
        let b = gtk::Button::new();
        let r = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        r.append(&gtk::Image::from_icon_name(icon));
        let l = gtk::Label::new(Some(label));
        l.set_xalign(0.0);
        r.append(&l);
        b.set_child(Some(&r));
        b.add_css_class("flat");
        more_box.append(&b);
        b
    };
    // side by side lives in the menu: the header has no room to spare
    let side_b = menu_item("Side by side", "view-dual-symbolic");
    {
        let t = par_toggle.clone();
        side_b.connect_clicked(move |_| t.set_active(!t.is_active()));
        let b = side_b.clone();
        par_toggle.connect_sensitive_notify(move |t| b.set_sensitive(t.is_sensitive()));
    }
    let listen_b = menu_item("Listen to this chapter", "audio-headphones-symbolic");
    let present_b = menu_item("Present full screen", "view-fullscreen-symbolic");
    let arcs_b = menu_item("Cross-reference rainbow", "emblem-shared-symbolic");
    let export_b = menu_item("Export chapter as Markdown", "document-save-symbolic");
    let copy_ch_b = menu_item("Copy chapter", "edit-copy-symbolic");
    // text size lives here now, with its shortcuts shown so they can be learnt
    let with_key = |b: &gtk::Button, key: &str| {
        if let Some(r) = b.child().and_downcast::<gtk::Box>() {
            if let Some(l) = r.last_child().and_downcast::<gtk::Label>() {
                l.set_hexpand(true);
            }
            let k = gtk::Label::new(Some(key));
            k.add_css_class("dim-label");
            k.add_css_class("caption");
            r.append(&k);
        }
    };
    let bigger_b = menu_item("Larger text", "zoom-in-symbolic");
    with_key(&bigger_b, "Ctrl +");
    let smaller_b = menu_item("Smaller text", "zoom-out-symbolic");
    with_key(&smaller_b, "Ctrl −");
    for (b, step) in [(&bigger_b, 1), (&smaller_b, -1)] {
        let c = ctx.clone();
        b.connect_clicked(move |_| c.zoom(step));
    }
    let more_pop = gtk::Popover::new();
    more_pop.set_child(Some(&more_box));
    more.set_popover(Some(&more_pop));
    {
        let p = more_pop.clone();
        side_b.connect_clicked(move |_| p.popdown());
    }
    header.pack_end(&more);
    let player = crate::audio::Player::new(ctx);

    Header { header, prev, next, passage_btn, passage_popover, version_dd, version_notes, title_box, verse_btn, verse_flow, verse_pop, panel_toggle, par_toggle, par_dd, par_btn, il_toggle, study_btn, listen_toggle, listen_b, present_b, arcs_b, export_b, copy_ch_b, more_pop, player }
}

/// The study panel beside the text (Commentary, Notes, Map), the word details under the Original pane, and the split view that holds them.
/// Labels for a drop-down of strings: shortened with "…" (for its button)
/// or whole and wrapping (for its list).
pub(super) fn dropdown_labels(short: bool) -> gtk::SignalListItemFactory {
    let f = gtk::SignalListItemFactory::new();
    f.connect_setup(move |_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else { return };
        let l = gtk::Label::new(None);
        l.set_xalign(0.0);
        if short {
            l.set_ellipsize(gtk::pango::EllipsizeMode::End);
            l.set_width_chars(10);
        } else {
            l.set_wrap(true);
            l.set_max_width_chars(40);
        }
        item.set_child(Some(&l));
    });
    f.connect_bind(|_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else { return };
        let (Some(l), Some(s)) = (item.child().and_downcast::<gtk::Label>(), item.item().and_downcast::<gtk::StringObject>()) else { return };
        l.set_text(&s.string());
        l.set_tooltip_text(Some(&s.string()));
    });
    f
}

pub(super) struct StudyPanel {
    pub panel_stack: adw::ViewStack,
    pub com_dd: gtk::DropDown,
    pub com_ref: gtk::Label,
    pub com_text: gtk::Label,
    pub com_get: gtk::Button,
    pub com_stack: gtk::Stack,
    pub note_ref: gtk::Label,
    pub hl_box: gtk::Box,
    pub note_view: gtk::TextView,
    pub note_status: gtk::Label,
    pub w_lemma: gtk::Label,
    pub w_sub: gtk::Label,
    pub w_form: gtk::Label,
    pub w_gloss: gtk::Label,
    pub w_def: gtk::Label,
    pub w_dicts: gtk::Box,
    pub w_search: gtk::Button,
    pub w_stack: gtk::Stack,
    pub map: Rc<crate::map::MapView>,
    pub split: adw::OverlaySplitView,
}

/// What the study panel is built around, from the other parts.
pub(super) struct PanelParts {
    pub header: adw::HeaderBar,
    pub il_box: gtk::Box,
    pub il_stack: gtk::Stack,
    pub il_toggle: gtk::ToggleButton,
    pub panel_toggle: gtk::ToggleButton,
    pub study_btn: gtk::ToggleButton,
    pub main_area: gtk::Box,
    pub player: Rc<crate::audio::Player>,
}

pub(super) fn study_panel(ctx: &Rc<Ctx>, parts: PanelParts) -> StudyPanel {
    let PanelParts { header, il_box, il_stack, il_toggle, panel_toggle, study_btn, main_area, player } = parts;
    // ----- study panel -----
    let panel_stack = adw::ViewStack::new();
    let com_dd = gtk::DropDown::from_strings(&[]);
    com_dd.set_enable_search(true);
    // a commentary's full name ("Matthew Henry's Concise Commentary on the
    // Whole Bible") would widen the panel past the window: shortened on the
    // button, whole in the list
    com_dd.set_factory(Some(&dropdown_labels(true)));
    com_dd.set_list_factory(Some(&dropdown_labels(false)));
    let com_ref = gtk::Label::new(None);
    com_ref.add_css_class("dim-label");
    com_ref.add_css_class("caption-heading");
    com_ref.set_xalign(0.0);
    let com_text = gtk::Label::new(None);
    com_text.set_wrap(true);
    com_text.set_xalign(0.0);
    com_text.set_selectable(true);
    com_text.set_use_markup(true);
    com_text.add_css_class("commentary");
    let com_body = gtk::Box::new(gtk::Orientation::Vertical, 10);
    com_body.set_margin_start(16);
    com_body.set_margin_end(16);
    com_body.set_margin_top(8);
    com_body.set_margin_bottom(24);
    com_body.append(&com_dd);
    com_body.append(&com_ref);
    com_body.append(&com_text);
    let com_none = adw::StatusPage::builder()
        .icon_name("bibleapp-book-symbolic")
        .title(crate::i18n::t("No commentaries").as_str())
        .description(crate::i18n::t("Install Calvin, Matthew Henry, the Geneva notes and more from Downloads. Only download what you want.").as_str())
        .build();
    com_none.add_css_class("compact");
    let com_get = gtk::Button::with_label(crate::i18n::t("Get commentaries").as_str());
    com_get.add_css_class("pill");
    com_get.set_halign(gtk::Align::Center);
    com_none.set_child(Some(&com_get));
    let com_stack = gtk::Stack::new();
    com_stack.add_named(
        &gtk::ScrolledWindow::builder()
            .child(&com_body)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .build(),
        Some("text"),
    );
    com_stack.add_named(&com_none, Some("none"));
    panel_stack.add_titled_with_icon(
        &com_stack,
        Some("commentary"),
        crate::i18n::ts("Commentary"),
        "bibleapp-book-symbolic",
    );

    let note_ref = gtk::Label::new(Some(crate::i18n::t("Select a verse to write a note").as_str()));
    note_ref.add_css_class("heading");
    note_ref.set_xalign(0.0);
    let hl_box = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let note_view = gtk::TextView::new();
    note_view.set_wrap_mode(gtk::WrapMode::WordChar);
    note_view.add_css_class("note-editor");
    note_view.set_vexpand(true);
    note_view.set_top_margin(10);
    note_view.set_bottom_margin(10);
    note_view.set_left_margin(12);
    note_view.set_right_margin(12);
    let note_frame = gtk::Frame::new(None);
    note_frame.set_child(Some(&note_view));
    let note_status = gtk::Label::new(None);
    note_status.add_css_class("dim-label");
    note_status.add_css_class("caption");
    note_status.set_xalign(0.0);
    note_status.set_wrap(true);
    let notes_body = gtk::Box::new(gtk::Orientation::Vertical, 10);
    notes_body.set_margin_start(16);
    notes_body.set_margin_end(16);
    notes_body.set_margin_top(8);
    notes_body.set_margin_bottom(16);
    notes_body.append(&note_ref);
    notes_body.append(&hl_box);
    notes_body.append(&note_frame);
    notes_body.append(&note_status);
    panel_stack.add_titled_with_icon(
        &notes_body,
        Some("notes"),
        crate::i18n::ts("Notes"),
        "document-edit-symbolic",
    );

    let w_lemma = gtk::Label::new(None);
    w_lemma.add_css_class("orig-lemma");
    w_lemma.set_xalign(0.0);
    w_lemma.set_selectable(true);
    let w_sub = gtk::Label::new(None);
    w_sub.add_css_class("dim-label");
    w_sub.set_xalign(0.0);
    let w_form = gtk::Label::new(None);
    w_form.set_wrap(true);
    w_form.set_xalign(0.0);
    w_form.set_use_markup(true);
    let w_gloss = gtk::Label::new(None);
    w_gloss.add_css_class("title-4");
    w_gloss.set_wrap(true);
    w_gloss.set_xalign(0.0);
    let w_def = gtk::Label::new(None);
    w_def.set_wrap(true);
    w_def.set_xalign(0.0);
    w_def.set_selectable(true);
    w_def.set_use_markup(true);
    w_def.add_css_class("commentary");
    let w_dicts = gtk::Box::new(gtk::Orientation::Vertical, 14);
    let w_search = gtk::Button::with_label(crate::i18n::t("Word study").as_str());
    w_search.add_css_class("pill");
    w_search.set_tooltip_text(Some(
        "Every use of this word, how it is translated and where it appears",
    ));
    w_search.set_halign(gtk::Align::Start);
    let w_credit = gtk::Label::new(Some(bible_step::CREDIT));
    w_credit.add_css_class("caption");
    w_credit.add_css_class("dim-label");
    w_credit.set_wrap(true);
    w_credit.set_xalign(0.0);
    let w_body = gtk::Box::new(gtk::Orientation::Vertical, 10);
    w_body.set_margin_start(16);
    w_body.set_margin_end(16);
    w_body.set_margin_top(8);
    w_body.set_margin_bottom(24);
    for wdg in [
        w_lemma.upcast_ref::<gtk::Widget>(),
        w_sub.upcast_ref(),
        w_form.upcast_ref(),
        w_gloss.upcast_ref(),
        w_def.upcast_ref(),
        w_dicts.upcast_ref(),
        w_search.upcast_ref(),
        w_credit.upcast_ref(),
    ] {
        w_body.append(wdg);
    }
    let w_empty = adw::StatusPage::builder()
        .icon_name("bibleapp-words-symbolic")
        .title(crate::i18n::t("Pick a word").as_str())
        .description(crate::i18n::t("Tap a Greek or Hebrew word to see its meaning, grammar and lexicon entry. The lexicon comes with the Greek and Hebrew download (STEP Bible), so nothing else is needed.").as_str())
        .build();
    w_empty.add_css_class("compact");
    // turn it on from here, not only from the header
    {
        let b = gtk::Button::with_label(crate::i18n::t("Show Greek and Hebrew").as_str());
        b.add_css_class("pill");
        b.add_css_class("suggested-action");
        b.set_halign(gtk::Align::Center);
        let t = il_toggle.clone();
        b.connect_clicked(move |_| t.set_active(true));
        let b2 = b.clone();
        il_toggle.connect_active_notify(move |t| b2.set_visible(!t.is_active()));
        w_empty.set_child(Some(&b));
    }
    let w_stack = gtk::Stack::new();
    w_stack.add_named(
        &gtk::ScrolledWindow::builder()
            .child(&w_body)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .build(),
        Some("info"),
    );
    w_stack.add_named(&w_empty, Some("empty"));
    w_stack.set_visible_child_name("empty");
    // word details live inside the Original pane, under the Greek and
    // Hebrew, and appear once a word is tapped
    w_stack.set_visible(false);
    il_box.remove(&il_stack);
    let il_paned = gtk::Paned::new(gtk::Orientation::Vertical);
    il_paned.set_start_child(Some(&il_stack));
    il_paned.set_end_child(Some(&w_stack));
    il_paned.set_shrink_start_child(false);
    il_paned.set_shrink_end_child(false);
    il_paned.set_position(420);
    il_paned.set_vexpand(true);
    il_box.append(&il_paned);
    {
        let ws = w_stack.clone();
        il_toggle.connect_active_notify(move |t| {
            if !t.is_active() {
                ws.set_visible(false);
            }
        });
    }
    let map = crate::map::MapView::new(ctx);
    panel_stack.add_titled_with_icon(&map.root, Some("map"), crate::i18n::ts("Map"), "mark-location-symbolic");

    let panel_header = adw::HeaderBar::new();
    panel_header.set_show_start_title_buttons(false);
    let switcher = adw::ViewSwitcher::new();
    switcher.set_stack(Some(&panel_stack));
    switcher.set_policy(adw::ViewSwitcherPolicy::Narrow);
    panel_header.set_title_widget(Some(&switcher));
    // study mode: from the panel, where its commentary and Greek or Hebrew are
    panel_header.pack_start(&study_btn);
    let panel_tv = adw::ToolbarView::new();
    panel_tv.add_top_bar(&panel_header);
    panel_tv.set_content(Some(&panel_stack));

    let content_tv = adw::ToolbarView::new();
    content_tv.add_top_bar(&header);
    content_tv.add_top_bar(&crate::trail::bar(ctx));
    content_tv.set_content(Some(&main_area));
    content_tv.add_bottom_bar(&player.root);
    let split = adw::OverlaySplitView::builder()
        .content(&content_tv)
        .sidebar(&panel_tv)
        .sidebar_position(gtk::PackType::End)
        .show_sidebar(true)
        .min_sidebar_width(260.0)
        .max_sidebar_width(400.0)
        .sidebar_width_fraction(0.32)
        .build();
    split
        .bind_property("show-sidebar", &panel_toggle, "active")
        .bidirectional()
        .sync_create()
        .build();
    split
        .bind_property("show-sidebar", &header, "show-end-title-buttons")
        .invert_boolean()
        .sync_create()
        .build();

    StudyPanel { panel_stack, com_dd, com_ref, com_text, com_get, com_stack, note_ref, hl_box, note_view, note_status, w_lemma, w_sub, w_form, w_gloss, w_def, w_dicts, w_search, w_stack, map, split }
}

#[cfg(test)]
mod tests {
    //! These build real widgets, so they need a display: CI runs them under
    //! xvfb-run. Each runs on GTK's one test thread.
    use super::*;

    use crate::testutil::{gtk_test, stack_names as names};

    #[test]
    fn picker_has_books_then_chapters() {
        gtk_test(|| {
            let pop = gtk::Popover::new();
            let p = picker(&pop);
            assert_eq!(names(&p.picker_stack), ["books", "chapters"]);
            assert_eq!(pop.child().as_ref(), Some(p.picker_stack.upcast_ref::<gtk::Widget>()));
            assert!(p.go_entry.placeholder_text().is_some_and(|t| !t.is_empty()));
        });
    }

    #[test]
    fn text_shows_verses_or_an_empty_page() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let player = crate::audio::Player::new(&ctx);
            let t = text(&player);
            assert_eq!(names(&t.content_stack), ["text", "empty"]);
            assert!(!t.tip.reveals_child(), "the tip bar starts hidden");
            assert_eq!(t.list.selection_mode(), gtk::SelectionMode::None);
        });
    }

    #[test]
    fn header_menus_open_their_popovers() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let h = header(&ctx);
            assert_eq!(h.passage_btn.popover().as_ref(), Some(&h.passage_popover));
            assert_eq!(h.verse_btn.popover().as_ref(), Some(&h.verse_pop));
            assert!(h.panel_toggle.is_active(), "the study panel starts open");
            assert!(!h.il_toggle.is_active(), "Original starts closed");
            assert!(!h.par_dd.is_visible() && !h.par_btn.is_visible(), "the side-by-side picker shows only when asked");
            // both pickers are the same widget, showing a label the same way
            h.version_dd.set_model(Some(&gtk::StringList::new(&["KJV (Authorized)", "ASV"])));
            h.par_dd.set_model(Some(&gtk::StringList::new(&["KJV (Authorized)", "ASV"])));
            h.version_dd.set_selected(0);
            h.par_dd.set_selected(1);
            h.par_dd.set_visible(true);
            assert!(h.par_btn.is_visible());
            let label = |b: &gtk::MenuButton| b.child().and_downcast::<gtk::Label>().map(|l| (l.text().to_string(), l.max_width_chars(), l.ellipsize()));
            let first = h.title_box.last_child().and_downcast::<gtk::MenuButton>().expect("the version picker ends the title");
            let (a, b) = (label(&first).unwrap(), label(&h.par_btn).unwrap());
            assert_eq!((a.0.as_str(), b.0.as_str()), ("KJV (Authorized)", "ASV"));
            assert_eq!((a.1, a.2), (b.1, b.2), "same width and shortening");
            assert!(h.par_btn.popover().is_some() && h.par_btn.tooltip_text().is_some_and(|t| t.ends_with(": ASV")));
            for b in [&h.listen_b, &h.present_b, &h.arcs_b, &h.export_b, &h.copy_ch_b] {
                assert!(b.child().is_some(), "every More item has a label");
            }
        });
    }

    #[test]
    fn original_pane_starts_hidden_with_three_states() {
        gtk_test(|| {
            let p = super::super::interlinear::pane();
            assert_eq!(names(&p.il_stack), ["words", "missing", "loading"]);
            assert!(!p.il_revealer.reveals_child());
            assert!(!p.il_progress.is_visible());
            assert_eq!(p.il_box.width_request(), 380);
        });
    }
}
