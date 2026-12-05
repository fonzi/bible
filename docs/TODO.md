# To do

**Vision:** an offline Bible first; then everything in Christendom, as far
as each user wants to take it. Everything optional is downloaded from a
source that will last (Wikimedia Commons, Wikipedia, CrossWire, public
archives), even if the user has to click Download. We don't invent data:
anything shown as fact comes from a named source.

Last release: 0.15.1 (2026-12-01). Details of every change are in
CHANGELOG.md.

## Next

- **Verse tags (#).** A "#" button in the verse popover, with your existing
  tags suggested as you type. Decided so far:
  - Tags are their own thing, separate from bookmarks.
  - Not read from inside notes for now (free text would make accidental
    tags); maybe a Preferences option later.
  - Idea: turn a tag, or the verses a note refers to, into one of your
    themes (and so a shareable .json) for the verse map and cross-references.
  - Open: should every tag show on the map automatically, or only the ones
    you choose?
- **Original-word threads on the verse map.** You can already highlight an
  English word like "firstborn". Highlighting by Strong's number instead
  (G4416, prototokos) would show every place the Greek or Hebrew word
  appears, however each translation renders it: the strongest form of
  reading it out of the text. Needs a Bible with Strong's numbers (KJV)
  and a way to pick the word (from the Original pane or by typing G4416).
- **Store listing (metainfo).** New screenshots (the ones in data/screenshots
  are from November 23), a short opening paragraph before the feature list,
  light and dark brand colours, and the display requirements.
- **README and website screenshots.** Retake them: the reader header,
  Preferences, the verse map and the cross-reference views have all changed.
- **Intro page width.** Opening a book introduction (Romans) at 1280 px
  logs "AdwOverlaySplitView exceeds AdwApplicationWindow width: requested
  1279 px, 1270 px available"; find what asks for the extra 9 px.
- **Smoother rainbow zoom.** Zooming stretches the last picture, then
  redraws sharp after a short pause (now on every core). Could draw the
  zoomed view at lower detail first, or keep a sharper picture to stretch.

## Decide

- **GNOME Circle.** Expects the app on Flathub (dropped earlier), and has
  adopted the GNOME Shell extensions' AI policy (Flathub has tightened its
  own too); this app is written largely with AI help, openly. Read the
  current criteria and that policy before starting. Also means moving to
  each new GNOME SDK on Flathub every release cycle. The HIG work above
  (640 px, store listing) is worth doing either way.

## Ideas

- **Story shapes.** Two parts, both honest about where they come from:
  - Emotional arcs measured from the text: each story's tone scored with an
    open word list, drawn as a shape, and counted ("which shapes the Bible
    uses most"). Story boundaries from the Bibles' section headings. Check
    how well the word list copes with older English.
  - Booker's seven plots as an empty theme kit the reader fills in
    (their reading, labelled as theirs, shareable as .json). No stories
    assigned by the app: there's no open dataset, and it's interpretation.
    (Scholarly article to read: "Basic Plots in the Bible", BTB 2019.)
- **Cross-references over time.** The views animated through history: books
  appear in the order they were written, their links lighting up as each
  arrives.
- **Verse map: save image** to share.
- **Verse map: themes by category** (God, Christ, spiritual beings...) from
  the source itself, if a source groups its topics. OpenBible.info topics
  as another source.
- **Passage wallpapers.** Generate desktop wallpapers from passages.
- **Art gallery.** One place for public-domain biblical artwork: paintings,
  engravings (Doré), icons, illuminated manuscripts. Each piece is linked to
  its passages, so it shows up in the reader and on Today. Sources:
  Wikimedia Commons, the Met and Art Institute of Chicago open access (CC0),
  Rijksmuseum. Download on demand and credit every piece.
- **Church fathers, next steps.** Link each father's comments on a verse
  from the reader (their scripture references are marked in the ThML),
  search inside the volumes, and a Wikisource source as it fills in.

## Check on a real computer

- **Wikipedia downloads:** that the pacing and retries are enough; if not,
  pace further (one book every 3 s).
- **Church fathers:** download one volume from CCEL (the build machine's
  network is blocked).
- **The new splash screens** (Alpha and Omega, Heavens) at full size, on a
  light and a dark desktop.

## Ongoing

- **Translations.** Spanish is started (po/es.po): the sidebar, page titles,
  Today, Preferences and the newer verse-map and cross-reference strings.
  Still to do: the rest of the interface, book names and feast names (from
  the Bible module's language where possible), dates in the local format,
  and the website. To add a language, copy po/es.po to po/xx.po and add it
  to CATALOGS in app/src/i18n.rs.

## On hold

- **Writings outside the canon** (asked for: opt in). A Downloads section,
  off until switched on in Preferences: 1 Enoch (R. H. Charles, 1917),
  Jubilees, the Odes of Solomon, the Didache, the Shepherd of Hermas, the
  Gospel of Thomas and others. Only public-domain or freely licensed
  translations, each with its source and a neutral note on which
  traditions, if any, read it; clearly labelled, never mixed into search or
  the verse map unless chosen. Waiting for a lasting source: CrossWire's
  catalogue lists none today (its "Other traditions" are AFV2020, the
  Diaglott and the JST).
- **Chant school.** Follow-along only; see docs/NEXT-chant-school.md.
  Sources: GABC scores from GregoBase (gregobase.selapa.net), public-domain
  Liber Usualis and Graduale scans, freely licensed recordings on Wikimedia
  Commons; downloaded when the user clicks.

## Done recently (0.12 to 0.15.1)

- **Verse map:** the whole Bible as pages or columns, zoomable down to the
  words, coloured by group; themes from Nave's or your own (shareable
  .json), with chips for what's on; threads; clickable lines that stay
  highlighted; the theme lock; hide books with no links; zoom hint; smooth
  zoom and drag (the last drawing is moved, then redrawn sharp).
- **Cross-references:** drawn on every core; each view's drawing kept so
  switching back is instant; clickable links; themes in every view; the
  faint drawing turns off on a pick (your choice sticks); the links drawer
  with a preview and theme verses; the reading trail.
- **Reader:** study mode (follows the verse in the middle of the page,
  switched on from the side panel); the chapter name stays in view; the
  commentary label shows its range; the pencil opens a verse's note.
- **GNOME:** main menu with Preferences, Keyboard Shortcuts and About;
  Preferences and About as dialogs; the desktop accent colour by default;
  Preferences fits its dialog.
- **Downloads:** installed first; topical indexes as their own category;
  the Installed tab has the category list; version menus tell two Bibles
  with one abbreviation apart.
- **Design-critique list:** all done (fasting legend, softer red letters,
  reading room section list, and the rest).
- **Splash screens:** six styles, including Alpha and Omega and Heavens.
- **Tests:** flow tests that use the cross-reference views and the verse map
  the way a person does; coverage floor 60% in CI.
- **Dropped:** Torrey's as a theme source (its topics came out empty).
