# Bible

[![Downloads](https://img.shields.io/github/downloads/fonzi/bible/total?label=downloads)](https://github.com/fonzi/bible/releases)

An offline Bible app for GNOME. Start with the Bible, offline; add the
original languages, cross-references, maps, history and the church year
when you want them. Written in Rust with GTK 4 and libadwaita. Free software
under the GPL-3.0-or-later.

**Website:** [fonzi.github.io/bible](https://fonzi.github.io/bible/) ·
**Download:** [latest release](https://github.com/fonzi/bible/releases/latest) ·
**Sources:** [where it all comes from](SOURCES.md)

| Light | Dark |
|---|---|
| ![Today: the church day, the passage of the day, today in church history, light](website/screenshots/today-light.png) | ![Today: the church day, the passage of the day, today in church history, dark](website/screenshots/today-dark.png) |

Most Bible apps now want an account and a connection, and the ones that
still work offline tend to look like another decade. This one is meant to
feel at home on a modern GNOME desktop and to keep working with the network
switched off. Nothing is fetched until you ask for it.

## Reading and study

Bibles from any SWORD library (CrossWire, eBible.org or your own), read
offline, two side by side. Beside the text: a commentary, your notes and a
map of the chapter's places, and the Greek or Hebrew word by word from STEP
Bible, with grammar in plain English.

Point at a word and the bar along the bottom says what's behind it: the Greek
or Hebrew and what that means, who someone is, or where a place is. Click it
for its word study. Ctrl+F finds a word in the chapter, and one more click
widens it to the whole Bible.

| Light | Dark |
|---|---|
| ![Colossians 1 beside the World English Bible, with a commentary, light](website/screenshots/reader-light.png) | ![Colossians 1 beside the World English Bible, with a commentary, dark](website/screenshots/reader-dark.png) |

| Light | Dark |
|---|---|
| ![Pointing at a word: the bar tells the Greek behind it, light](website/screenshots/word-bar-light.png) | ![Pointing at a word: the bar tells the Greek behind it, dark](website/screenshots/word-bar-dark.png) |
| ![Find in the chapter, in the bar along the bottom, light](website/screenshots/find-light.png) | ![Find in the chapter, in the bar along the bottom, dark](website/screenshots/find-dark.png) |

Everyone the Bible names has a page: their family, every verse that names
them, and a family tree from Adam to Jesus, counted from STEP Bible's tagged
text. Wikipedia and the Encyclopædia Britannica of 1911 have their say on the
books, the people, the church fathers and the timeline, saved to read offline.

Have any version read aloud by your computer's voice, or by a real reader in
the Berean Standard Bible, with one switch between them.

Keep your tabs as a study, with a name and a colour, and open them all again
as you left them.

| Light | Dark |
|---|---|
| ![A study open at John 3, with its other passages in tabs, light](website/screenshots/study-light.png) | ![A study open at John 3, with its other passages in tabs, dark](website/screenshots/study-dark.png) |
| ![The Studies page, light](website/screenshots/studies-light.png) | ![The Studies page, dark](website/screenshots/studies-dark.png) |

Every book has an introduction with its places and events, and there's a
Reading room for dictionaries, books, devotionals and the 37 volumes of the
church fathers.

| Light | Dark |
|---|---|
| ![The introduction to a book, with its places and events, light](website/screenshots/intro-light.png) | ![The introduction to a book, with its places and events, dark](website/screenshots/intro-dark.png) |
| ![The Reading room, light](website/screenshots/books-light.png) | ![The Reading room, dark](website/screenshots/books-dark.png) |

## Cross-references

OpenBible.info's 343,000 cross-references as a rainbow of arcs, a circle or
a matrix. Type a passage to see its links, or a word to see every verse that
has it and how they connect. The bar along the bottom keeps count of what
you're looking at, and whose references they are.

| Light | Dark |
|---|---|
| ![The links of John 3:16, found with the search box, light](website/screenshots/rainbow-light.png) | ![The links of John 3:16, found with the search box, dark](website/screenshots/rainbow-dark.png) |
| ![Every verse with "grace", and the links between them, light](website/screenshots/search-light.png) | ![Every verse with "grace", and the links between them, dark](website/screenshots/search-dark.png) |

Ripples puts one verse in the centre with rings of what it references; the
verse map shows the whole Bible on one canvas, with themes from Nave's or
Torrey's topical index or your own.

| Light | Dark |
|---|---|
| ![Ripples round Colossians 1:16, light](website/screenshots/ripples-light.png) | ![Ripples round Colossians 1:16, dark](website/screenshots/ripples-dark.png) |
| ![The verse map, light](website/screenshots/versemap-light.png) | ![The verse map, dark](website/screenshots/versemap-dark.png) |

## The church year

The church day for your tradition (Catholic, Orthodox, Anglican, Lutheran,
Reformed and others), a fasting calendar, reading plans, and a timeline from
the patriarchs to the apostles.

| Light | Dark |
|---|---|
| ![The fasting calendar, light](website/screenshots/fasting-light.png) | ![The fasting calendar, dark](website/screenshots/fasting-dark.png) |
| ![The timeline, light](website/screenshots/timeline-light.png) | ![The timeline, dark](website/screenshots/timeline-dark.png) |

## For children

A page of their own, off until you switch it on in Preferences: Open Bible
Stories, fifty stories with a picture and a few words at a time, read aloud by
a real reader; and a Bible in about a thousand easy words and large letters.
And, if you like, a little friend: a lamb, a dove, a raven, a donkey, a lion or
a great fish that lives on top of the app, can be dragged about, and eats and
sleeps when it's left alone.

| Light | Dark |
|---|---|
| ![A story for children, with the raven, light](website/screenshots/kids-light.png) | ![A story for children, with the raven, dark](website/screenshots/kids-dark.png) |

## And the rest

Notes as plain Markdown files you own (Obsidian-compatible), highlights in
six named colours, bookmarks, export, chapter audio for the Berean Standard
Bible, GNOME Shell search, presentation mode and classic printed-Bible
typography. Browse in Downloads lists all there is to have, by kind, with how
large it is and how much room there is; any download can be stopped, and a bar
along the bottom shows how it's going, whatever page you're on. Bring your
notes over from e-Sword, theWord, MySword, Xiphos or BibleTime.

| Light | Dark |
|---|---|
| ![Downloads, light](website/screenshots/library-light.png) | ![Downloads, dark](website/screenshots/library-dark.png) |
| ![Preferences, light](website/screenshots/prefs-light.png) | ![Preferences, dark](website/screenshots/prefs-dark.png) |

Downloads also lists texts from outside historic Christianity, always below
the Bible's own: the New World Translation and the Book of Mormon (linked,
since they can't be downloaded freely), and the Quran in Arabic with an
English translation, for study and comparison.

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
    wp["Wikipedia<br/>en.wikipedia.org<br/>Articles on books, people and history"]
    ws["Wikisource<br/>en.wikisource.org<br/>Britannica, 1911"]
    obs["unfoldingWord<br/>door43.org, raw.githubusercontent.com<br/>Stories for children, and their recordings"]
  end
  gh["GitHub<br/>api.github.com<br/>update check (not in the Flatpak)"]
  app --> cw & eb & xi
  app --> step & ccel & tz & au & wp & ws & obs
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

The app is one crate on top of four that know nothing of GTK:

```mermaid
flowchart TD
  app["bible-app<br/>the window and its pages (GTK 4, libadwaita)"]
  sword["bible-sword<br/>SWORD modules: read, search, download"]
  step["bible-step<br/>STEP Bible's Greek and Hebrew"]
  import["bible-import<br/>notes from e-Sword, theWord,<br/>MySword, Xiphos and BibleTime"]
  core["bible-core<br/>references, people, places, timeline,<br/>church calendars, reading plans"]
  app --> sword & step & import & core
  step --> sword & core
  import --> sword & core
  sword --> core
```

How the code is laid out, and the architecture its tests enforce, are in
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Where it all comes from

The people and places of the Bible, their families and the verses that
mention them, and the Greek and Hebrew, come from [STEPBible.org](https://www.stepbible.org) (Tyndale House,
Cambridge, CC BY 4.0). We use its data only, never the descriptions in it
that an AI wrote.

- OpenBible.info: cross-references, and where places are, CC BY 4.0
- Wikipedia: book introductions and articles, CC BY-SA 4.0
- Encyclopædia Britannica, 1911, from Wikisource: articles and pictures, public domain
- unfoldingWord's Open Bible Stories: words, pictures (© Sweet Publishing) and
  recordings, CC BY-SA 4.0
- CrossWire Bible Society and eBible.org: Bibles, commentaries and books,
  each under its own licence
- Christian Classics Ethereal Library: the church fathers, public domain
- Berean Standard Bible audio: read by Bob Souer, public domain
- Natural Earth: map outlines, public domain
- Wikimedia Commons: pictures, and the sung Kyrie by Paterm, CC BY-SA 3.0

**[SOURCES.md](SOURCES.md)** has the full list, and says which parts don't
have a source yet.

## Licence

GPL-3.0-or-later. See [LICENSE](LICENSE).
