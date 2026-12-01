# To do

**Vision:** an offline Bible first; then everything in Christendom, as far
as each user wants to take it. Everything optional is downloaded from a
source that will last (Wikimedia Commons, Wikipedia, CrossWire, public
archives), even if the user has to click Download.

**Done since the last release:** study mode (commentary and Original
follow the verse at the top of the page).

**Done in 0.6.0:** apocrypha intros (18 books, built in, plus their full
Wikipedia articles), gentler Wikipedia downloads, and a large centred
spinner on the cross-reference map.

- **Intro page width.** Opening a book introduction (Romans) at 1280 px
  logs "AdwOverlaySplitView exceeds AdwApplicationWindow width: requested
  1279 px, 1270 px available" three times at startup; find what asks for
  the extra 9 px.
- **Verse tags (#).** A "#" button in the verse popover, with your existing
  tags suggested as you type. Decided so far:
  - Tags are their own thing, separate from bookmarks.
  - Not read from inside notes for now (free text would make accidental
    tags); maybe a Preferences option later.
  - Idea: turn a tag, or the verses a note refers to, into one of your
    themes (and so a shareable .json) for the verse map and cross-references.
  - Open: should every tag show on the map automatically, or only the ones
    you choose?
- **Writings outside the canon.** Opt-in download section. CrossWire's
  catalogue has no such modules listed today (only "Other traditions":
  AFV2020, Diaglott, JST), so this waits for a lasting source.
- **Chant school.** Follow-along only; see docs/NEXT-chant-school.md.
- **Check Wikipedia downloads.** Confirm on a real internet connection that
  the pacing and retries in 0.5.3 are enough; if not, pace further (one
  book every 3 s).
- **Small windows.** At about 1280 px wide, the Bible view's header is a few
  pixels too wide.
- **Passage wallpapers.** Generate desktop wallpapers from passages.
- **Art gallery.** One place for public-domain biblical artwork: paintings,
  engravings (Doré), icons, illuminated manuscripts. Each piece is linked to
  its passages, so it shows up in the reader and on Today. Sources:
  Wikimedia Commons, the Met and Art Institute of Chicago open access (CC0),
  Rijksmuseum. Download on demand and credit every piece.
- **Writings outside the canon (on hold until asked).** 1 Enoch (R. H.
  Charles, 1917, public domain), Jubilees, the Odes of Solomon, the
  Didache, the Shepherd of Hermas and others: public-domain translations,
  with Wikipedia intros, in their own "Other ancient writings" shelf. Mark
  them clearly as outside the canon, like the "Other traditions" group in
  the Library.
- **Chant school sources (on hold).** GABC scores from GregoBase
  (gregobase.selapa.net), public-domain Liber Usualis and Graduale scans,
  and freely licensed recordings on Wikimedia Commons; downloaded when the
  user clicks.
- **Church fathers (done in 0.8.0; next steps).** The 37 volumes download
  from CCEL and read in the Reading room. Still to do: link each father's
  comments on a verse from the reader (their scripture references are marked
  in the ThML), search inside the volumes, and a Wikisource source as it
  fills in. The real CCEL download hasn't been tried from the build machine
  (its network is blocked); check one volume on a desktop.
- **Translations.** Spanish is started (po/es.po): the sidebar, page titles,
  Today and Preferences. Still to do: the rest of the interface, book names
  and feast names (from the Bible module's language where possible), dates
  in the local format, and the website. To add a language, copy po/es.po to
  po/xx.po and add it to CATALOGS in app/src/i18n.rs.

## Cross-references over time (later)

An animation of the cross-reference views through time: books appear in the
order they were written, and their links light up as each one arrives.
Suggested 2026-11-21.

## Verse map (designed, not built)

Mocks: the "Cross-reference drawer mocks" canvas, row F.

- The whole Bible as pages, one bordered block per book, or as columns;
  zoom continuously from the whole Bible to readable verses.
- Themes from trusted sources the reader picks (Nave's Topical Bible,
  Torrey's New Topical Textbook, OpenBible.info topics), grouped by
  category (God, Christ, Spiritual beings incl. Satan, ...). Divine council
  needs its own sourced list. Credit each source on screen.
- Theme verses highlighted in the theme's colour; threads between them,
  node-graph style, in the accent colour; all cross-references faint behind.
- Pick any book or passage to see its connections. Keep it light: links
  stay in memory as compact arrays, only visible wires are drawn, cached
  per zoom level.
- "Save image" for sharing.

## From the design critique (left for later)

- Downloads: put installed works first in "Installed", move packs not yet
  downloaded to Browse.
- Commentary label shows the range an entry covers (John 3:1-8), not one verse.
- Reader opens with the chapter heading or a pinned title in view.
- Fasting legend: brighter swatches plus a mark, not colour alone.
- Reading room: hide the section list when there is only one section.
- Red letters a little less saturated in dark mode.
- Build drawer C and reading trail D.

## Writings outside the canon (asked for: opt in)

- A Downloads section, off until switched on in Preferences, for books
  outside the canons: 1 Enoch, Jubilees, the Gospel of Thomas, etc.
- Only public-domain or freely licensed translations (CrossWire modules
  where they exist), each with its source and a neutral note on which
  traditions, if any, read it.
- Clearly labelled as outside the canon wherever it appears; never mixed
  into Bible search or the verse map unless chosen.

