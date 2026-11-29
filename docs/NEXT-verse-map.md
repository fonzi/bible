# Next: drawer, reading trail, verse map

Designs: the "Cross-reference drawer mocks" canvas (rows C, D, F).
Build in this order; each with tests (testutil::gtk_test) before moving on.

## 1. Drawer C (app/src/crossrefs.rs)
- Replace the ⓘ help panel's content with the selected chapter's links when
  something is picked; keep help when nothing is (mock C1).
- List: `refs_of(ch, verse)` already returns the links. One row per target:
  dot in the arc colour (same hue as `draw`), reference, source verses.
- Sort: By book / By distance / By verse (mock C3 groups distance into
  Nearby, Half the Bible away, Opposite ends).
- Hover a row: set a `hover_link` cell and queue_draw; draw that arc bright.
- Preview at the bottom: target verse text + source verse, Read button
  (`ctx.open(osis)`), "Show its links" (select that chapter).

## 2. Reading trail D (new helper app/src/trail.rs + reader header)
- `Trail { items: Vec<(osis, how)> }` where how = picker | search | xref.
- Push on every `Reader::open`; dedupe consecutive; cap 50.
- Bar under the reader header (and cross-reference header): chips, current
  one highlighted; older than 5 fold into an "N earlier" menu grouped by day.
- Ask the owner: keep the trail across restarts or start fresh.

## 3. Verse map (new view app/src/versemap.rs, new layer "view")
- Data already in memory: chapters/verse counts (crossrefs_data::chapters),
  links (Vec<[u16;4]>). Themes: Nave's (SWORD module "Nave"), Torrey's
  ("Torrey"), OpenBible topics (download, CC BY). Source + category menus.
- Layouts: Pages (books as bordered blocks in reading order, packed into
  rows by text length; tools/versemap.py has the packing) and Columns.
- Zoom: one DrawingArea the size of the viewport (NOT the content: GTK
  can't draw wider than 32,767 px; see the timeline fix). Keep a view
  transform; draw text lines as grey bars until glyphs reach ~6 px, then
  real text for the visible verses only.
- Threads: links whose both ends are in the selected themes, drawn as
  node-graph curves in the accent colour; all links faint behind.
- Pick a book/passage: filter links by chapter range (binary search on a
  sorted copy), draw only those; cache per zoom level.
- Footer: sources line (text, cross-references, themes). "Save image".
- Add to README diagram (architecture test will insist).

## 4. Then
Screenshots of every page, README and website update, release.
