//! Characters, a page of their own: everyone the Bible names, and the family
//! tree beside them. (In the Reading room nobody looked for people.)

use crate::characters::Characters;
use crate::ctx::{page, Ctx, Section};
use crate::familytree::FamilyTree;
use crate::i18n::t;
use gtk::prelude::*;
use std::rc::Rc;

pub struct CharactersView {
    ctx: Rc<Ctx>,
    root: adw::ToolbarView,
    sides: gtk::Stack,
    tabs: [gtk::ToggleButton; 2],
    characters: Rc<Characters>,
    family: Rc<FamilyTree>,
}

const SIDES: [(&str, &str); 2] = [("characters", "Everyone"), ("family", "Family tree")];

impl CharactersView {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<CharactersView> {
        let (characters, family) = (Characters::new(ctx), FamilyTree::new(ctx));
        let sides = gtk::Stack::builder().hexpand(true).build();
        sides.add_named(&characters.root, Some("characters"));
        sides.add_named(&family.root, Some("family"));
        let (root, hb) = page(ctx, "Characters", "", &sides);
        let both = gtk::Box::builder().css_classes(["linked"]).build();
        let tabs = SIDES.map(|(id, title)| {
            let b = gtk::ToggleButton::with_label(&t(title));
            b.set_widget_name(&format!("side-of-{id}"));
            both.append(&b);
            b
        });
        tabs[1].set_group(Some(&tabs[0]));
        tabs[0].set_active(true);
        hb.set_title_widget(Some(&both));
        let v = Rc::new(CharactersView { ctx: ctx.clone(), root, sides, tabs, characters, family });
        for (b, (id, _)) in v.tabs.iter().zip(SIDES) {
            let w = Rc::downgrade(&v);
            b.connect_toggled(move |b| {
                if let Some(v) = w.upgrade().filter(|_| b.is_active()) {
                    v.sides.set_visible_child_name(id);
                    v.ctx.say(&t(if id == "family" { "Family tree" } else { "Everyone" }));
                }
            });
        }
        let w = Rc::downgrade(&v);
        v.characters.set_tree(move |i| {
            if let Some(v) = w.upgrade() {
                v.tabs[1].set_active(true);
                v.family.show(i);
            }
        });
        let w = Rc::downgrade(&v);
        ctx.set_open_character(move |i| {
            if let Some(v) = w.upgrade() {
                v.tabs[0].set_active(true);
                v.characters.show_from_reader(i);
            }
        });
        v
    }
}

impl Section for CharactersView {
    fn id(&self) -> &'static str {
        "characters"
    }
    fn title(&self) -> &'static str {
        crate::i18n::ts("Characters")
    }
    fn icon(&self) -> &'static str {
        "avatar-default-symbolic"
    }
    fn widget(&self) -> gtk::Widget {
        self.root.clone().upcast()
    }
    /// Ready to type a name.
    fn shown(&self) {
        self.characters.arrived();
        if self.tabs[0].is_active() && self.characters.root.visible_child_name().as_deref() == Some("list") {
            self.characters.start();
        } else if self.tabs[1].is_active() {
            self.family.start();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{find_named, gtk_test};

    #[test]
    fn the_people_and_their_tree_are_one_page() {
        gtk_test(|| {
            let ctx = crate::testutil::ctx();
            let v = CharactersView::new(&ctx);
            // half a screen, with room to spare: other fonts are wider
            for (what, w) in [("characters", v.characters.root.upcast_ref::<gtk::Widget>()), ("family", v.family.root.upcast_ref())] {
                let needs = w.measure(gtk::Orientation::Horizontal, -1).0;
                assert!(needs <= 340, "{what} needs {needs}");
            }
            let side = || (v.sides.visible_child_name().unwrap().to_string(), v.tabs[1].is_active());
            ctx.open_character(bible_core::people::people().find("Ruth@Rut.1.4").unwrap());
            assert_eq!(side(), ("characters".to_string(), false));
            // her page's button goes to the tree, and the top says so
            find_named(v.characters.root.upcast_ref(), "character-tree").and_downcast::<gtk::Button>().unwrap().emit_clicked();
            assert_eq!(side(), ("family".to_string(), true));
            v.tabs[0].set_active(true);
            assert_eq!(side(), ("characters".to_string(), false));
        });
    }
}
