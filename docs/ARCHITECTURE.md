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
      wordstudy["wordstudy (Word study)"]
      journey["journey (Places in Order)"]
      atlas["atlas (Map: through time, and following someone)"]
      fathers["fathers (church fathers and Quran reader)"]
      fasting["fasting (Fasting)"]
      prefs["prefs (Preferences)"]
      about["about (About)"]
      welcome["welcome and setup (first open, and the move from e-Sword)"]
      tour["tour (Guide Me: five steps around the app)"]
    end
  end
  Views --> Helpers
  subgraph Helpers
    direction LR
    render; i18n; loader; config; log; theme; trail
    wiki; article; shelf; jobs; statusbar; peek; connections; connections_art; drawing_panel; theme_picker; pets; stories; authors; characters; familytree; accent; gallery; hexbox; lang; history; fathers_data; crossrefs_data; versemap_data
    audio; mpris; sounds; map; placed; xrefflow
    splash; searchprovider; export; present; initial; update; suggest; sections; colours; note_format; fresh; clock; carry; state; sync; golden; speech; tabs; studies; translations; report
  end
  Helpers --> core["bible-core: references, calendars, plans"]
  Helpers --> sword["bible-sword: SWORD modules, markup, installs"]
  Helpers --> step["bible-step: lexicons, morphology"]
  Helpers --> import["bible-import: e-Sword, theWord, MySword, Xiphos, BibleTime"]
```
