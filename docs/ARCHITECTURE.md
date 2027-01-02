# How Bible is built

For people working on the code. What the app does is in the
[README](../README.md).

## Layout

- `crates/bible-core`: versification, references, notes, church year,
  plans, calendars and built-in data (no UI)
- `crates/bible-sword`: an independent GPL-3 reader and installer for SWORD
  module formats
- `crates/bible-step`: STEP Bible interlinear and lexicon data
- `crates/bible-import`: bringing study over from e-Sword, theWord,
  MySword, Xiphos and BibleTime: notes, topic notes, the person's own
  modules, read from a safe copy
- `app`: the GTK interface
- `tools`: the scripts that build the bundled data
- `docs/TODO.md`: what's planned next
- `docs/TRACKER.md`: every feature and bug, and where it stands

## How it fits together

`main` builds the `window`, which holds the sidebar and one page per view.
Views share state and talk to each other only through `ctx`. They are built
from shared helpers, and the helpers sit on the three library crates. A
view never calls another view, and a helper never calls a view;
`cargo test` checks this against the real code (app/src/architecture.rs),
and also checks that every module is named here.

```mermaid
flowchart TB
  main --> window & ctx
  window --> Views
  ctx --> Views
  subgraph Views["Views, grouped as in the sidebar"]
    direction LR
    subgraph Read[" "]
      today["today (Today)"]
      reader["reader (Bible; interlinear, intro)"]
      books["books (Reading room)"]
      plans["plans (Reading plans)"]
      children["children (For children)"]
    end
    subgraph Explore
      timeline["timeline (Timeline)"]
      crossrefs["crossrefs (Verse map: rainbow and other views)"]
      search["search (Search)"]
    end
    subgraph Yours
      studies_view["studies_view (Studies: tabs kept under a name)"]
      notes_view["notes_view (Notes and highlights)"]
      bookmarks["bookmarks (Bookmarks)"]
    end
    subgraph Below[" "]
      library["library (Downloads)"]
    end
    subgraph Opened["Opened from other pages"]
      versemap["versemap (verse map page, from its menu)"]
      drawings["drawings (Connections: people, places, time and words, one page for them all)"]
      wordstudy["wordstudy (Word study)"]
      journey["journey (Places in Order)"]
      atlas["atlas (Map: through time, and following someone)"]
      fathers["fathers (church fathers and Quran reader)"]
      fasting["fasting (Fasting)"]
      prefs["prefs (Preferences)"]
      about["about (About)"]
      welcome["welcome and setup (first open, and the move from e-Sword)"]
      tour["tour (Guide Me: around the app, or the page you’re on)"]
      upgrade["upgrade (first open after an upgrade: everything into one folder)"]
    end
  end
  Views --> Helpers
  subgraph Helpers
    direction LR
    render; i18n; loader; config; log; theme; trail
    wiki; article; shelf; jobs; statusbar; peek; connections; connections_art; drawing_panel; theme_picker; pets; stories; authors; characters; familytree; accent; gallery; hexbox; lang; history; fathers_data; crossrefs_data; versemap_data
    audio; mpris; sounds; map; placed; xrefflow
    splash; searchprovider; export; present; initial; update; suggest; sections; colours; note_format; note_about; note_print; study_notes; notes_two; fresh; clock; carry; state; sync; golden; speech; tabs; studies; translations; report
    folder; gather; onefile; takeaway
  end
  Helpers --> core["bible-core: references, calendars, plans"]
  Helpers --> sword["bible-sword: SWORD modules, markup, installs"]
  Helpers --> step["bible-step: lexicons, morphology"]
  Helpers --> import["bible-import: e-Sword, theWord, MySword, Xiphos, BibleTime"]
```

## How notes are kept

Plain Markdown files in the person's own notes folder, read and written by
`crates/bible-core/src/notes.rs`:

- `Bible/43 John/John 03.md`: a chapter's. Front matter with `book`, `chapter`
  and the highlights (any other field is kept as it is), then text of the
  person's own, then notes under headings.
- `Bible/43 John/John.md`: on the whole book, each under `## Whole book`.
- `Studies/<name>/<title>.md`: a study's own, beside `Studies/<name>.json`:
  `# Title`, then the text (`app/src/study_notes.rs`).

In a chapter's file, in this order:

| Heading | What the note is on |
| --- | --- |
| `## Chapter 3` | the whole chapter |
| `## 3:14-18` | those verses |
| `## 3:16 (2)` | verse 16, its second note (then `(3)`…) |
| `## 3:16` | verse 16, its first |

The same heading twice is two notes, except `## 3:16`, where it's one note in
two parts (as it was before there could be more). A line in a note that would
pass for one of these has a `\` before it. Typed by hand, they can stand in any
order, with either dash.

People run two versions on two computers, over one folder, and 0.25 knows only
`## 3:16`. What stands before the first of those it keeps word for word, as the
person's own text, so every other kind goes there: after a verse's heading it
would have become part of that verse's note, and gone with it.
`crates/bible-core/tests/notes_through_025.rs` takes each kind through 0.25's
own code and back. Any new kind has to pass it too.

Two copies of a file (a syncing program's) are compared and settled by
`app/src/notes_two.rs`; what isn't kept goes to `Sync/Set aside`.
