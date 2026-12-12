# Bible

[![Downloads](https://img.shields.io/github/downloads/fonzi/bible/total?label=downloads)](https://github.com/fonzi/bible/releases)

An offline Bible app for GNOME. Start with the Bible, offline; add the
original languages, cross-references, maps, history and the church year
when you want them. Written in Rust with GTK 4 and libadwaita. Free software
under the GPL-3.0-or-later.

**Website:** [fonzi.github.io/bible](https://fonzi.github.io/bible/) ·
**Download:** [latest release](https://github.com/fonzi/bible/releases/latest)

| Light | Dark |
|---|---|
| ![Colossians 1 beside the World English Bible, with a commentary, light](website/screenshots/reader-light.png) | ![Colossians 1 beside the World English Bible, with a commentary, dark](website/screenshots/reader-dark.png) |
| ![The links of John 3:16 on the Rainbow, found with the search box, light](website/screenshots/rainbow-light.png) | ![The links of John 3:16 on the Rainbow, found with the search box, dark](website/screenshots/rainbow-dark.png) |

Most Bible apps now want an account and a connection, and the ones that
still work offline tend to look like another decade. This one is meant to
feel at home on a modern GNOME desktop and to keep working with the network
switched off. Nothing is fetched until you ask for it.

## Features

**Reading**
- Bibles from any SWORD library (CrossWire, eBible.org, or a server you
  add), read offline, with footnotes, headings and the words of Christ in
  red.
- Two versions side by side; type a reference ("John 3:16") or pick book,
  chapter and verse.
- A reading trail of the passages you've opened, as chips you can go back to.
- Classic printed-Bible typography, the Apocrypha / Deuterocanon for the
  versions that have it, presentation mode, and light or dark with an accent
  colour that can follow the church year.

**Study**
- A side panel beside the text: commentary, your notes, and a map of the
  chapter's places. Study mode keeps the commentary and the Greek or Hebrew
  on the verse you're reading.
- Interlinear Greek and Hebrew from STEP Bible (Tyndale House): glosses,
  grammar in plain English, lexicon entries, and every place a word is used.
- Introductions to all 66 books and the 18 deuterocanonical books, with
  their places and events; full Wikipedia articles to download and read
  offline.
- A Reading room for dictionaries, books and devotionals, and the 37 volumes
  of the Ante-Nicene and Nicene and Post-Nicene Fathers.
- Search across your Bible, and GNOME Shell search.

**Cross-references and the verse map**
- OpenBible.info's 343,000 cross-references as a rainbow of arcs, a circle or
  a matrix, with the books in Bible order or by date, writer, language,
  genre and more.
- A search box in every view: type a passage to see its links, or a word to
  see every verse that has it and how they connect.
- Ripples (one verse with rings of what it references), a Sankey of the Old
  Testament flowing into the New, and a hive plot of the Bible's parts.
- The verse map: the whole Bible on one canvas, from all 66 books down to
  readable verses, with themes from Nave's or Torrey's topical index or your
  own.

**The church year**
- Today: the church day for your tradition (Catholic, Orthodox, Anglican,
  Lutheran, Reformed and others), a passage of the day, today in church
  history, a devotional and your reading plan.
- A fasting calendar, a timeline from the patriarchs to the apostles, and
  reading plans with progress.

**Yours**
- Notes as plain Markdown files in a folder you choose (Obsidian-compatible
  links if you like), highlights in six named colours, bookmarks with tags,
  and export.

**Listening**
- Chapter audio for the Berean Standard Bible, with GNOME media controls.

**Other traditions.** Downloads also lists texts from outside historic
Christianity, always below the Bible's own: the New World Translation and
the Book of Mormon (linked, since they can't be downloaded freely), and the
Quran in Arabic with an English translation. They're there for study and
comparison.

| Light | Dark |
|---|---|
| ![Every verse with "grace", and the links between them, light](website/screenshots/search-light.png) | ![Every verse with "grace", and the links between them, dark](website/screenshots/search-dark.png) |
| ![Ripples round Colossians 1:16, light](website/screenshots/ripples-light.png) | ![Ripples round Colossians 1:16, dark](website/screenshots/ripples-dark.png) |
| ![The verse map, light](website/screenshots/versemap-light.png) | ![The verse map, dark](website/screenshots/versemap-dark.png) |
| ![Today, light](website/screenshots/today-light.png) | ![Today, dark](website/screenshots/today-dark.png) |
| ![Book introduction, light](website/screenshots/intro-light.png) | ![Book introduction, dark](website/screenshots/intro-dark.png) |
| ![Timeline, light](website/screenshots/timeline-light.png) | ![Timeline, dark](website/screenshots/timeline-dark.png) |
| ![Reading room, light](website/screenshots/books-light.png) | ![Reading room, dark](website/screenshots/books-dark.png) |
| ![Fasting calendar, light](website/screenshots/fasting-light.png) | ![Fasting calendar, dark](website/screenshots/fasting-dark.png) |
| ![Downloads, light](website/screenshots/library-light.png) | ![Downloads, dark](website/screenshots/library-dark.png) |
| ![Preferences, light](website/screenshots/prefs-light.png) | ![Preferences, dark](website/screenshots/prefs-dark.png) |

## Install

Bible needs GTK 4.14 and libadwaita 1.5 or newer: Ubuntu 24.04 and later,
Pop!_OS 24.04, Linux Mint 22, Debian 13, Fedora 40 and later, and Arch. On
older systems (Ubuntu 22.04, Pop!_OS 22.04, Debian 12), use the Flatpak.
Every file is on the [latest release](https://github.com/fonzi/bible/releases/latest).

**Ubuntu, Debian, Pop!_OS, Mint:** download the `.deb`, then

```sh
sudo apt install ./bible-app_*_amd64.deb
```

On a system that's too old, apt refuses the package and changes nothing.

**Any distribution (Flatpak):** download the `.flatpak`, then

```sh
flatpak remote-add --if-not-exists --user flathub https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak install --user ./bible-app-*.flatpak
```

The first install also fetches the GNOME runtime (a few hundred MB, shared
with other GNOME Flatpaks).

**Arch Linux:** download the `.pkg.tar.zst`, then

```sh
sudo pacman -U ./bible-app-*-x86_64.pkg.tar.zst
```

or build it from the PKGBUILD: `git clone https://github.com/fonzi/bible.git`,
then `cd bible/packaging/arch && makepkg -si`.

Modules install into `~/.sword`, so other SWORD apps share them.

**Windows and macOS** zips (named `_untested`) are built and tested
automatically, but nobody has tried them on a real PC or Mac, and there are
no plans to support them. Issues from Windows or macOS are closed
automatically; pull requests that fix them are welcome. On Windows, run
`bin\bible-app.exe` and choose *More info*, *Run anyway* if SmartScreen
stops it; on macOS, drag Bible.app to Applications and choose *Open Anyway*
in System Settings, Privacy & Security.

## What it connects to

Nothing, until you ask. Preferences has a "Work offline" switch that stops
every connection. These are the only places it ever reaches:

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

## Build from source

```sh
sudo apt install build-essential libgtk-4-dev libadwaita-1-dev \
    libgstreamer1.0-dev libssl-dev pkg-config
cargo build --release
xvfb-run -a cargo test --workspace   # widget tests need a display
```

How the code is laid out, and the architecture its tests enforce, are in
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Credits

Data and media come from many generous projects; the full list is on the
About page in the app.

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
