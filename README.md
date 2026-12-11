# Bible

[![Downloads](https://img.shields.io/github/downloads/fonzi/bible/total?label=downloads)](https://github.com/fonzi/bible/releases)

An offline Bible app for GNOME. It works offline first, then reaches into
the wider Christian tradition as far as you want to take it. Written in Rust
with GTK 4 and libadwaita. Free software under the GPL-3.0-or-later.

**Website:** [fonzi.github.io/bible](https://fonzi.github.io/bible/) ·
**Download:** [latest release](https://github.com/fonzi/bible/releases/latest)

| Light | Dark |
|---|---|
| ![Today in light mode](website/screenshots/today-light.png) | ![Today in dark mode](website/screenshots/today-dark.png) |
| ![Reading in light mode](website/screenshots/reader-light.png) | ![Reading in dark mode](website/screenshots/reader-dark.png) |
| ![Cross-references with the links drawer, light](website/screenshots/rainbow-light.png) | ![Cross-references with the links drawer, dark](website/screenshots/rainbow-dark.png) |
| ![The verse map, light](website/screenshots/versemap-light.png) | ![The verse map, dark](website/screenshots/versemap-dark.png) |

## Why

Most Bible apps now want an account and a connection. The ones that still work offline tend to look like they belong to another decade. This one is meant to feel at home on a modern GNOME desktop and to keep working with the network switched off.

The background to each book (who wrote it, when, and for whom) shouldn’t sit behind a study Bible’s copyright. For now the introductions come from Wikipedia under an open licence, and more open sources will follow.

Start with the Bible, offline. Add the original languages, maps, history, the church year and the wider Christian tradition when you want them, and take it as far as you like.

## Other traditions and the Quran

Bible is a Christian study app. Downloads also lists texts from outside
historic Christianity, always below the Bible's own: the New World
Translation and the Book of Mormon (linked, since they can't be downloaded
freely), and the Quran in Arabic with an English translation and the Arabic's
pronunciation. They're there for study and comparison, for example for
apologetics or for understanding what neighbours and friends believe.

## Features

- **Read offline.** Download Bibles, commentaries, dictionaries, books and
  devotionals from SWORD repositories (CrossWire, eBible.org or any server
  you add), then read without a connection. You can read versions side by
  side, and the words of Christ can show in red.
- **Interlinear Greek and Hebrew.** Word-by-word data from STEP Bible
  (Tyndale House), with glosses, grammar in plain English, lexicon entries
  and every occurrence of a word.
- **Church fathers.** The Ante-Nicene and Nicene and Post-Nicene Fathers,
  37 volumes from Clement and Ignatius to Augustine, Chrysostom and the
  councils, downloaded one at a time from the Christian Classics Ethereal
  Library and read offline.
- **Cross-reference map.** OpenBible.info's 343,000 cross-references drawn as
  arcs. Zoom down to a single verse and see everything that meets there. You
  can also view them as a circle or a matrix, and order the books by events,
  date written, writer, language, culture, genre or literary form. Ripples
  puts one verse in the centre with rings of what it references, then what
  those reference; a Sankey shows which Old Testament books the New leans
  on; a hive plot shows which parts of the Bible talk to which.
- **Introductions to every book.** Built in for the 66 books and the 18
  deuterocanonical books (Apocrypha), with each book's places on a map and
  its events on a timeline. You can also download the full Wikipedia article
  with its pictures, which then reads offline.
- **Notes and highlights.** Six named colours, notes kept as plain Markdown
  files you own (Obsidian-compatible), bookmarks with tags, and export.
- **Today.** The church day for your tradition (Catholic, Orthodox, Anglican,
  Lutheran, Reformed and others), a passage of the day, today in church
  history, your reading plan, and an optional fasting calendar.
- **Listen.** Chapter audio for the Berean Standard Bible, downloaded per
  chapter, with GNOME media controls.
- **Also:** reading plans, a timeline from the patriarchs to the apostles,
  maps, word study, presentation mode, GNOME Shell search, classic
  printed-Bible typography, and an optional splash screen and startup sound.

### Everything it does

**Reading**
- Bibles from any SWORD repository, read offline; versions side by side
  (parallel), with verse numbers, red letters, footnotes and headings.
- Passage picker: type a reference ("John 3:16") or pick book, chapter and
  verse; previous and next chapter.
- The chapter's name stays at the top while you scroll.
- Apocrypha / Deuterocanon for the versions that include it (optional).
- Classic typography: old-style type with a large initial letter.
- Zoom, presentation mode for projecting, and a light or dark look with
  your choice of accent colour.

**Study**
- Side panel beside the text: commentary (with the verses each entry
  covers), your notes, and a map of the chapter's places.
- Study mode: one button opens the commentary and the Greek or Hebrew
  beside the text, and both follow the verse you're reading as you scroll.
- Interlinear Greek and Hebrew from STEP Bible: glosses, grammar in plain
  English, lexicon entries and every occurrence of a word (Word study).
- Book introductions for 66 books and 18 deuterocanonical books, with
  places and events; full Wikipedia articles to download and read offline.
- Search across your Bible.
- Reading room: dictionaries, books and devotionals, each opened at the
  right entry, with pictures where the work has them.
- Church fathers: 37 volumes of the Ante-Nicene and Nicene and
  Post-Nicene Fathers, downloaded one by one.

**Cross-references and the verse map**
- 343,000 cross-references from OpenBible.info as arcs, a circle or a
  matrix; books ordered by events, date, writer, language, culture, genre
  or literary form.
- Ripples: one verse in the centre, rings of the verses it references, then
  what those reference, one step further each ring. Click a verse to centre
  it.
- A Sankey of the Old Testament flowing into the New, and a hive plot of
  which parts of the Bible cross-reference which.
- A links drawer listing every passage a verse points to, with a preview.
- A reading trail: the passages you've visited, as chips across the top.
- Verse map: the whole Bible on one canvas, zoomable from all 66 books down
  to readable verses, as pages or as columns, coloured by group (Law,
  History, Poetry, Prophets, Gospels, Acts, Letters, Revelation).
- Themes on the map from Nave's or Torrey's topical index (one click to
  download), each in its own colour, with threads between their verses.
- Your own themes: a named list of verses, saved as a .json file you can
  share and import.
- Highlight any word or phrase across the map; click a book to see its
  connections; double-click a verse to read it.

**Your things**
- Notes as plain Markdown files in a folder you choose (Obsidian-compatible
  bible:// links if you like).
- Highlights in six named colours; bookmarks with tags; export.
- Reading plans with progress.

**The church year**
- Today: the church day for your tradition (Catholic, Orthodox, Anglican,
  Lutheran, Reformed and others), a passage of the day, today in church
  history, a devotional and your reading plan.
- Fasting calendar: fast and abstinence days for your tradition, as a month
  with a legend that marks each kind by shape as well as colour.
- Timeline from the patriarchs to the apostles, linked from the reader.

**Listening**
- Chapter audio for the Berean Standard Bible, per chapter, with GNOME
  media controls.

**Downloads and the desktop**
- Downloads lists what you have first, then the catalogue by kind and
  language; add your own sources, or work fully offline.
- Other traditions listed apart, below the Bible's own (see above).
- GNOME Shell search, an optional splash screen and startup sound, English
  and Spanish, and an optional once-a-day check for new versions (nothing
  else is sent).

| Light | Dark |
|---|---|
| ![Cross-references, light](website/screenshots/rainbow-light.png) | ![Cross-references, dark](website/screenshots/rainbow-dark.png) |
| ![Ripples round Colossians 1:16, light](website/screenshots/ripples-light.png) | ![Ripples round Colossians 1:16, dark](website/screenshots/ripples-dark.png) |
| ![Book introduction, light](website/screenshots/intro-light.png) | ![Book introduction, dark](website/screenshots/intro-dark.png) |
| ![Timeline, light](website/screenshots/timeline-light.png) | ![Timeline, dark](website/screenshots/timeline-dark.png) |
| ![Downloads, light](website/screenshots/library-light.png) | ![Downloads, dark](website/screenshots/library-dark.png) |
| ![Reading room, light](website/screenshots/books-light.png) | ![Reading room, dark](website/screenshots/books-dark.png) |
| ![Fasting calendar, light](website/screenshots/fasting-light.png) | ![Fasting calendar, dark](website/screenshots/fasting-dark.png) |

## Install

### Requirements

GTK 4.14 or newer and libadwaita 1.5 or newer. That means:

| Works | Too old |
|---|---|
| Ubuntu 24.04 and later, Pop!_OS 24.04, Linux Mint 22, Debian 13, Fedora 40+, Arch | Ubuntu 22.04, Pop!_OS 22.04, Debian 12: use the Flatpak below |

On a system that's too old, apt refuses the package and changes nothing, so
it can't break your system. (If you installed it with `dpkg -i` and it was
left half-installed, `sudo apt --fix-broken install` removes it again.)

### Ubuntu, Debian, Pop!_OS, Mint

Download the `.deb` from the [latest release](https://github.com/fonzi/bible/releases/latest), then:

```sh
sudo apt install ./bible-app_*_amd64.deb
```

### Any distribution, including older ones (Flatpak)

The Flatpak brings its own GNOME libraries, so it runs on Pop!_OS and
Ubuntu 22.04, Debian 12 and most other distributions. Download the
`.flatpak` from the [latest release](https://github.com/fonzi/bible/releases/latest), then:

```sh
flatpak remote-add --if-not-exists --user flathub https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak install --user ./bible-app-*.flatpak
```

The first install also fetches the GNOME runtime (a few hundred MB, shared
with other GNOME Flatpaks). Pop!_OS has Flathub set up already, so the first
line can be skipped there.

### Arch Linux

Download the `.pkg.tar.zst` from the [latest release](https://github.com/fonzi/bible/releases/latest), then:

```sh
sudo pacman -U ./bible-app-*-x86_64.pkg.tar.zst
```

Or build it yourself from the PKGBUILD:

```sh
git clone https://github.com/fonzi/bible.git
cd bible/packaging/arch
makepkg -si
```

Modules install into `~/.sword`, so other SWORD apps share them.

### Windows and macOS (untested, at your own risk)

Bible is made for GNOME first. Each release also has Windows and macOS zips,
named `_untested`: they're built and pass the tests automatically, but we have
no Windows PC or Mac to try them on. There are no plans to support them:
use them at your own risk. Issues reported from Windows or macOS are closed
automatically; pull requests that fix them are welcome.

- **Windows:** unzip and run `bin\bible-app.exe`. The app isn't code-signed
  (a certificate costs money every year), so SmartScreen may say it
  "protected your PC". Choose *More info*, then *Run anyway*.
- **macOS** (Apple Silicon): unzip and drag Bible.app to Applications. It
  isn't notarized by Apple, so the first time macOS refuses to open it; then
  choose *Open Anyway* in System Settings, Privacy & Security.

## Build from source

```sh
sudo apt install build-essential libgtk-4-dev libadwaita-1-dev \
    libgstreamer1.0-dev libssl-dev pkg-config
cargo build --release
cargo test --workspace        # widget tests need a display: xvfb-run -a cargo test --workspace
# coverage (CI fails below the floor in .github/workflows/ci.yml)
cargo install cargo-tarpaulin && xvfb-run -a cargo tarpaulin --workspace --engine llvm
# Debian package
cargo install cargo-deb && cargo deb -p bible-app
```

## Layout

- `crates/bible-core`: versification, references, notes, church year,
  plans, calendars and built-in data (no UI)
- `crates/bible-sword`: an independent GPL-3 reader and installer for SWORD
  module formats
- `crates/bible-step`: STEP Bible interlinear and lexicon data
- `app`: the GTK interface
- `tools`: the scripts that build the bundled data
- `docs/TODO.md`: what's planned next

## Where downloads come from

Bible works offline. Nothing is fetched until you ask for it, and Preferences
has a "Work offline" switch that stops every download. These are the only
places it ever connects to:

```mermaid
flowchart LR
  app(("Bible app"))
  subgraph SWORD["SWORD libraries (Downloads)"]
    cw["CrossWire, and its beta library<br/>crosswire.org<br/>Bibles, commentaries, dictionaries,<br/>Nave's and Torrey's topical indexes"]
    eb["eBible.org<br/>Bibles in hundreds of languages"]
    xi["Xiphos repository<br/>ftp.xiphos.org"]
  end
  subgraph Study["Study packs"]
    step["STEP Bible data (Tyndale House)<br/>raw.githubusercontent.com<br/>Original-language words, lexicons"]
    ccel["CCEL<br/>ccel.org<br/>Church fathers"]
    tz["Tanzil<br/>tanzil.net<br/>Quran text and transliteration"]
    au["OpenBible.com<br/>Berean Standard Bible audio"]
    wp["Wikipedia<br/>en.wikipedia.org<br/>Book introductions, church history"]
  end
  gh["GitHub<br/>api.github.com<br/>update check (not in the Flatpak)"]
  app --> cw & eb & xi
  app --> step & ccel & tz & au & wp
  app -.-> gh
```

Built in, with no download: the OpenBible.info cross-references (from the
Treasury of Scripture Knowledge), Natural Earth map data, the timeline and
the church calendars.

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
    end
    subgraph Explore
      timeline["timeline (Timeline)"]
      crossrefs["crossrefs (Verse map: rainbow and other views)"]
      search["search (Search)"]
    end
    subgraph Yours
      notes_view["notes_view (Notes and highlights)"]
      bookmarks["bookmarks (Bookmarks)"]
    end
    subgraph Below[" "]
      library["library (Downloads)"]
    end
    subgraph Opened["Opened from other pages"]
      versemap["versemap (verse map page, from its menu)"]
      wordstudy["wordstudy (Word study)"]
      fathers["fathers (church fathers and Quran reader)"]
      fasting["fasting (Fasting)"]
      prefs["prefs (Preferences)"]
      about["about (About)"]
    end
  end
  Views --> Helpers
  subgraph Helpers
    direction LR
    render; i18n; loader; config; log; theme; trail
    wiki; history; fathers_data; crossrefs_data; versemap_data
    audio; mpris; sounds; map; xrefflow
    splash; searchprovider; export; present; initial; update
  end
  Helpers --> core["bible-core: references, calendars, plans"]
  Helpers --> sword["bible-sword: SWORD modules, markup, installs"]
  Helpers --> step["bible-step: lexicons, morphology"]
```

## Credits

Data and media come from many generous projects. The full list is on the
About page in the app:

- STEP Bible: Tyndale House, Cambridge, CC BY 4.0
- OpenBible.info: cross-references and places, CC BY 4.0
- Wikipedia: book introductions and articles, CC BY-SA 4.0
- Wikimedia Commons: pictures, and the sung Kyrie by Paterm, CC BY-SA 3.0
- Natural Earth: map outlines, public domain
- Berean Standard Bible audio: read by Bob Souer, public domain
- CrossWire Bible Society and eBible.org: SWORD modules, each under its
  own licence

## Licence

GPL-3.0-or-later. See [LICENSE](LICENSE).
