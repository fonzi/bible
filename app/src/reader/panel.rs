//! A verse's cross-references for the reader's panel.

// ----- the cross-references of a verse --------------------------------------

/// (book index in Bible order, chapter, verse)
pub(super) type Key = (u8, u16, u16);

/// Every verse's cross-references, both ways, with OpenBible.info's votes:
/// made once, the first time it's asked for.
pub(super) fn links_of(book: &str, chapter: u16, verse: u16) -> Vec<(Key, i32)> {
    static INDEX: std::sync::OnceLock<std::collections::HashMap<Key, Vec<(Key, i32)>>> = std::sync::OnceLock::new();
    let index = INDEX.get_or_init(|| {
        let books = bible_core::plans::books();
        let key = |osis: &str| -> Option<Key> {
            let first = osis.split('-').next()?;
            let mut p = first.split('.');
            let name = p.next()?;
            let b = books.iter().position(|x| *x == name)? as u8;
            Some((b, p.next()?.parse().ok()?, p.next()?.parse().ok()?))
        };
        let mut m: std::collections::HashMap<Key, Vec<(Key, i32)>> = Default::default();
        for (from, to, votes) in bible_core::crossrefs::all() {
            if let (Some(a), Some(b)) = (key(&from), key(&to)) {
                m.entry(a).or_default().push((b, votes));
                m.entry(b).or_default().push((a, votes));
            }
        }
        for v in m.values_mut() {
            // most votes first; each passage once
            v.sort_by(|x, y| y.1.cmp(&x.1).then(x.0.cmp(&y.0)));
            let mut seen = std::collections::HashSet::new();
            v.retain(|(k, _)| seen.insert(*k));
        }
        m
    });
    let books = bible_core::plans::books();
    let Some(b) = books.iter().position(|x| *x == book) else { return vec![] };
    index.get(&(b as u8, chapter, verse)).cloned().unwrap_or_default()
}

/// The colour of a link by how far apart its two verses are in the Bible,
/// on the same scale as the cross-reference drawings' key: red for
/// neighbours, through yellow and green, to violet for opposite ends.
pub(super) fn distance_colour(from_book: usize, to_book: usize) -> (f64, f64, f64) {
    crate::crossrefs_data::distance_colour((from_book as f64 - to_book as f64).abs() / 65.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sections::{Sections, Spec};
    use adw::prelude::*;
    use std::cell::Cell;
    use std::rc::Rc;

    #[test]
    fn the_readers_cross_references_use_the_colour_blind_safe_distance_colours() {
        assert_eq!(distance_colour(40, 40), crate::crossrefs_data::distance_colour(0.0), "a neighbour: gold");
        assert_eq!(distance_colour(0, 65), crate::crossrefs_data::distance_colour(1.0), "the far ends: violet");
        let seen = |b| crate::testutil::seen_as(distance_colour(0, b))[2].0;
        assert!(seen(5) > seen(30) && seen(30) > seen(60), "darker the further, for every kind of sight");
    }

    #[test]
    fn a_verse_s_links_come_both_ways_most_votes_first() {
        let l = links_of("Col", 1, 16);
        assert!(l.len() > 30, "{}", l.len());
        let books = bible_core::plans::books();
        let name = |k: &Key| format!("{}.{}.{}", books[k.0 as usize], k.1, k.2);
        let top: Vec<String> = l.iter().take(3).map(|x| name(&x.0)).collect();
        assert!(top.contains(&"Gen.1.1".to_string()) && top.contains(&"Rom.11.36".to_string()), "OpenBible.info's top votes, both ways: {top:?}");
        assert!(l.windows(2).all(|w| w[0].1 >= w[1].1), "most votes first");
        let mut keys: Vec<Key> = l.iter().map(|x| x.0).collect();
        keys.dedup();
        assert_eq!(keys.len(), l.len(), "each passage once");
        assert!(links_of("Nope", 1, 1).is_empty());
    }

    #[test]
    fn colours_go_from_red_for_neighbours_to_violet_for_opposite_ends() {
        let (r, g, b) = distance_colour(0, 0);
        assert!(r > g && r > b, "red");
        let (r, g, b) = distance_colour(0, 65);
        assert!(b > g && r > g, "violet");
    }

    #[test]
    fn sections_stack_fold_and_report_what_is_on() {
        crate::testutil::gtk_test(|| {
            let mk = |name, title| Spec { name, title, icon: "document-edit-symbolic", what: "test", body: gtk::Label::new(Some(title)).upcast(), extra: None };
            let s = Sections::new(vec![mk("commentary", "Commentary"), mk("notes", "Notes"), mk("xrefs", "Cross-references"), mk("map", "Map")]);
            let changes = Rc::new(Cell::new(0));
            let c = changes.clone();
            s.connect_changed(move || c.set(c.get() + 1));
            assert!(!s.any_on() && s.visible_child_name().is_none());
            // several at once
            s.set_visible_child_name("commentary");
            s.toggle("xrefs").unwrap().set_active(true);
            assert!(s.is_on("commentary") && s.is_on("xrefs") && !s.is_on("notes"));
            assert_eq!(s.visible_child_name().as_deref(), Some("xrefs"), "the last switched on");
            assert!(s.items.iter().filter(|i| i.section.is_visible()).count() == 2, "both shown, stacked");
            // folding keeps it on, gives its room away
            s.fold("commentary", true);
            assert!(s.is_on("commentary") && s.is_folded("commentary"));
            // asking for a section opens it, as a tab did
            s.set_visible_child_name("commentary");
            assert!(!s.is_folded("commentary"));
            assert_eq!(s.visible_child_name().as_deref(), Some("commentary"));
            // closing the panel switches them all off, in one change; opening brings the last back
            let before = changes.get();
            s.set_open(false);
            assert!(!s.any_on());
            assert_eq!(changes.get(), before + 1);
            s.set_open(true);
            assert_eq!(s.visible_child_name().as_deref(), Some("commentary"));
            // each switch is an icon that says what it is
            for it in &s.items {
                assert!(it.toggle.label().is_none() && it.toggle.icon_name().is_some());
                assert!(it.toggle.tooltip_text().is_some_and(|t| t.contains(": ")));
            }
        });
    }
}
