# Verse map: architecture

The verse map shows the whole Bible as pages or columns, zooms from the
whole Bible down to readable text, highlights themes and draws threads
between their verses. Designs: the "Cross-reference drawer mocks" canvas,
row F. Build order and features: docs/NEXT-verse-map.md.

The rule everything follows: **the cost of a frame depends on what's on
screen, never on the size of the Bible.**

## Data (small, built once, cached)

| Data | Form | Size | Built |
|---|---|---|---|
| Links | `Vec<[u16; 4]>` (from chapter, verse, to chapter, verse), sorted by from chapter, plus a chapter → first index table | ~2.7 MB | from crossrefs_data, already cached on disk |
| Layout | one entry per verse: book, rectangle in map units (f32) | ~31k entries, ~0.5 MB | background thread, cached on disk per Bible and layout (Pages/Columns) |
| Themes | per source: category → theme → sorted verse ids (u32) | small | parsed once from Nave's / Torrey's modules, OpenBible download; cached |
| Verse text | not kept: read from the SWORD module for visible verses only, LRU cache of recent verses | bounded | on demand |

Lookups: links of a passage = binary search the sorted links by chapter
range. Verse at a point = per-book grid lookup in the layout.

## Drawing

- One `gtk::DrawingArea` the size of the **viewport**, never the content
  (GTK can't draw wider than 32,767 px: see the timeline fix).
- A view transform (scale, offset) in map units.
- Levels of detail, picked by zoom:
  1. Far: book blocks with border and title, a line texture for text.
  2. Mid: verse highlights for selected themes; threads.
  3. Near: real text for visible verses only (from ~6 px glyphs).
- Each book block is rendered once per level into a GSK render node
  (gtk::Snapshot) and moved/scaled by the transform while zooming; it is
  re-rendered sharper only when zooming stops or a level is crossed.
- Faint background strings (all links) are drawn into a cached image per
  zoom level; panning moves the image.
- While dragging or pinching: show cached images only, skip text and
  threads; full detail ~150 ms after movement stops.
- Threads: at most N at once (default 2,000), strongest first by
  OpenBible votes; the rest faded, with a "+N more" hint.

## Work off the main thread

- Layout, theme parsing and link sorting run on a background thread with
  the loading spinner; results come back over a channel.
- Detail is built one book block per frame, so the first picture shows at
  once and sharpens.
- Every job carries a generation number; a newer zoom cancels older jobs.

## Adapting to the machine

- Time each frame. Over budget (16 ms) for a few frames: step down (fewer
  threads, then no background strings, then no text until zoom stops).
- Software rendering (no GPU) or power saver: start one step down.
- Respect "Reduce animation": no animated zoom.
- Preferences: "Lighter drawing" switch for very old machines.

## Interaction

- Click / hover: point → verse via the layout grid (as in the rainbow).
- Pick a book or passage: links filtered by chapter range, drawn alone.
- "Save image": export the visible view as SVG or PNG.

## Tests

- Unit: link range search, layout packing (blocks don't overlap, fill the
  box, reading order), point → verse, theme parsing per source.
- Widget (testutil::gtk_test, in a window): every level draws; zoom limits;
  nothing is ever requested wider than the viewport.
- Benchmark: draw a fixed view N times; fail if it gets much slower
  (a floor, like the coverage floor).
- Memory: the cached layout stays under a set size.

## Where it lives

- `app/src/versemap.rs`: the view (layer "view" in architecture.rs).
- `app/src/versemap_data.rs`: layout, themes, link index (layer "helper").
- Add both to the README diagram; the architecture test requires it.

## Learned from trekhleb/bible-cross-references (MIT)

- Vote filter: hide only down-voted links by default (~0.4%), with a
  Filters menu to raise the minimum votes. Use OpenBible votes the same way
  for the thread cap.
- Direction toggle: outgoing, incoming, or both links for a passage.
- Data pipeline: keep raw upstream files unchanged with SHA-256 pins and
  generate app data from them; re-index links to KJV numbering and
  validate against all 31,102 verses.
- Bidirectional link index (from → to and to → from), so incoming links are
  as fast as outgoing.
- Visualizations isolated from each other; shared domain code free of UI.
- Credit them in "Built on the work of others".

### Their architecture, and what to copy
- Domain code free of UI, shared by the app and the data pipeline
  (books, versification, references; dataset formats and validation).
  For us: keep verse-map layout, link index and theme parsing in
  versemap_data.rs / bible-core with no GTK, so they're unit-testable.
- One registry per data kind (translations, cross-reference sources),
  each source a plugin with a manifest. For us: a small `ThemeSource`
  trait (Nave's, Torrey's, OpenBible) behind one registry, so adding a
  source is one file.
- One folder per visualization; they never import each other, one file
  lists them, and a test enforces it. We already enforce views not calling
  each other (architecture.rs); keep the verse map's modes (Pages, Columns)
  as separate drawers behind one view.
- A data pipeline with one importer per source and raw files pinned by
  SHA-256, validated against all 31,102 KJV verses.
- Not needed for us: URL state and the web service worker (we're offline).
