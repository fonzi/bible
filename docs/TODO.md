# To do

**Vision:** an offline Bible first; then everything in Christendom, as far
as each user wants to take it. Everything optional is downloaded from a
source that will last (Wikimedia Commons, Wikipedia, CrossWire, public
archives), even if the user has to click Download. We don't invent data:
anything shown as fact comes from a named source.

Last release: 0.25.0. What's done is in CHANGELOG.md (by release, and under
"Unreleased" for what's waiting); this file lists only what's left.

## Next: 0.25.1

- **An audit of what we're built on.** The Flatpak is on GNOME 48, unsupported
  since March 2026: to 51. The image it's built in is from an archived project.
  Then the crates, the GitHub actions, Rust, and the data we carry.
- **Nothing downloaded twice on GitHub.** Kept between runs: the Flatpak's
  runtime, Arch's and Homebrew's packages, the crates.
- **GTK's own warnings in the test log**: `gtk_list_box_row_grab_focus`,
  `gtk_root_get_focus` and `gtk_widget_measure` are ours to find; then any new
  one fails the tests. Tests that fail something on purpose say so in the log.
- **Reading aloud "can get really messy"** (the owner): a bug hunt of that
  module by itself, and a look at how it's used, with Orca and without.
- **A right click on the little friend**: another one, or none.
- **The easy Bible under Stories for children** in Downloads, too.

## Then: 0.26

The owner, 30 December 2026: the list, then QA, then the simulated users; **no
release until he has seen it** and says so. (0.25.1's fixes go in it too.)

- ~~More side by side~~ and ~~the map through time~~: done, 31 December.
- **From the simulated users of the map**: journeys to pick by name ("Moses
  leaves Egypt"), print or save the map, today's countries on it (both mocked first, he says), two plain
  sentences at the top of "Who is…", Tab leaving the verses, the keyboard in the
  text after the welcome.
- **The big library jumps** (gtk4 0.11, libadwaita 0.9, gstreamer 0.25, cairo
  0.22, ureq 3): a release of their own, after 0.26.
- When 0.26 goes out: the website and README get the map and side by side, with
  pictures.
- **"Follow my reading" goes** (the owner: "don't think it works, we can remove
  it"): the side panel stays on the verse you click.
- **The computer's voices, each once** in Preferences (the owner: "a bunch of
  duplicates"), your language's first.
- **More Spanish.**

- **One file that says how the app stands.** The owner: "settings kept as json
  so we can launch apps quickly in that setting, compare screenshots, and
  syncing". The settings are JSON already (~/.config/bible-app/config.json);
  what isn't in it is where you are: the page, the passage, what's open beside
  it, the tabs. With those in one file too, `bible-app --state x.json` opens
  the app just so, a golden screenshot is a state and its picture, and syncing
  is that file with your notes, studies and bookmarks.
- **Golden screenshots.** The owner, 30 December 2026: "take golden screenshots
  in a golden state, and no deviation, too much changes". Every page, by day and
  by night, with everything that opens on it: right click, double click, menus,
  popovers, dialogs, the welcome; and the six animals in each thing they do.
  The state is always the same (books, clock, random numbers, fonts, no
  animation). A picture that differs fails the build and leaves the two and the
  difference to look at; a wanted change is one command.

## Characters and family trees

The owner, 27 December 2026. In the Reading room beside the books, not in
the sidebar. Mocked on the canvas ("Characters and family trees").

- **Never AI text shown as fact** (the owner, 27 December: "stepbible never
  AI"). TIPNR's @Briefest, @Brief, @Short and @Article lines were adapted from
  an AI's output, its own header says. Use its data only: names, family, time,
  tribe, verses. Places no longer carry them.
- [ ] **For children, still to do**: LibriVox's reading of their Bible's Old
  Testament (Mark Penfold, public domain; several chapters to a file, so where
  each starts has to be found); the stories in Spanish and other languages
  (unfoldingWord has them); the raven on the website
- [ ] **First of all in the next version** (the owner, 30 December: "no AI",
  "everything must be real"): the parts with no source (SOURCES.md): the timeline's dates and
  summaries, Today in church history, the introductions' author and date, and
  the fasting calendar. Replace each from a named source, or take it out.
- Done for 0.23: the pages, the search, the tree, and the names in a verse's
  menu. Someone is TIPNR's own entry, never a name.
- [x] A Wikipedia article for each, read in the app; or the Britannica of
  1911. One counts only if it names a verse of theirs.
- [ ] The tree shows no dates: our timeline's have no source yet.
- [ ] Angels and demons without a name need another source.

## Next: 0.21, and what 0.20.0 did

0.20.0 is out; what's still open here is for 0.21. "Found by" says
which of the five simulated users (December 2026: a pastor, a beginner,
one who loves the app, one who hates it, one undecided) ran into it.

**From the users before 0.20.1, for 0.21**

- [ ] The side panel's switches before what they switch (F6 reaches it now).
- [x] Tab stops twice on each verse; the notes list's Tab passes a note by.
- [ ] The verse map, read out as text: which books, how many links.
- [ ] Search, word study and map count a word three ways: say why.

- [ ] A Bible with other numbering (Vulgate psalms): links, map and Places
  in Order use the King James's numbers.

**Bugs**

- [x] Opening a passage landed on a later verse, so a note could go on the
  wrong one (three users; in every release since 0.18.1).
- [x] A crash as a menu closed (0.23.1): GTK read what had had the keyboard
  after letting go of it.
- [x] A study moved down its chapter each time it was opened: the same
  cause. Its Genesis 22 tab had followed the cross-reference to Hebrews 11,
  as tabs do; its trail still leads back.
- [x] Notes and highlights shows the file's own code ("book: Ps ...
  color: promises"). Show the verse, its colour and the note; the file
  stays as it is, and can still be edited as text.
- [x] Psalm headings stack one word per line in the KJV.
- [x] The panel said Hebrews 10:39 while the page was at 10:1 (seen once).
- [x] Tabs shrink to "Ho..." with the side panel open, though there's room.
- [x] The note toolbar's last button is cut off in the side panel.
- [x] The window asked for more than it had, while the side panel slid away.
- [x] Stray underscores in Greek dictionary entries ("__I.").
- [x] "Downloaded the greek new testament": keep the capitals.
- [x] The book list doesn't filter while you type "psalm 23" (tried once).
- [x] What the bug hunt found in December 2026, first round: 20 in the
  import, 20 in notes, search and reports, 14 in the reader and studies.
  Each is fixed with a test.
- [ ] "Next" in Guide Me needed two clicks (seen once).

**Confusing**

- [x] The welcome suggests a daily devotional. No advice on how or where
  to read the Bible, and no reading plan of our own for beginners (the
  owner's decision).
- [x] A plain line under each version in the version menu, from facts
  (its full name and date), so KJV and WEB aren't just letters.
- [x] "Pick up where you left off" before anything was read: "Start
  reading" instead.
- [x] A search with no results says the Bible may word it differently, and
  offers your other Bibles.
- [x] Offline: "You're not connected to the internet", not proxies and web
  addresses; the detail goes to the log.
- [x] "Get commentaries" opens Downloads at the commentaries; the same for
  "Browse" devotionals.
- [x] Say a highlight's name when it's picked (yellow is "Promises").
- [x] The trail starts with a plain "Back to Genesis 22"; "<" is the
  previous chapter and says so.
- [x] The sidebar stays when the Original opens, if there's room.
- [x] Plain names: no "engKJV2006eb", "gloss", "TAGNT"; sources in the
  credits.
- [x] Icons stay without words (the owner's decision): clearer tooltips.
- [x] Small grey print: check its contrast.

**New**

- [x] A record of what you did, kept in the log on your computer (buttons
  and pages, never what you type), and "Save a Problem Report" to look at
  and send yourself. Nothing is sent by the app. A crash writes where it
  happened.
- [x] The three lenses: the fathers on this verse, how a word was
  translated, places in order.

**Then, in this order** (the owner's)

- [x] The QA bug hunt on the fixed app, with a unit test for every bug,
  and fix what it finds.
- [x] The same five simulated users again, so the scores compare
  (before: pastor 3, beginner 6, loves it 8, hates it 6, undecided 5).
- [ ] Coverage: 80% on every file, and raise the CI floor.
- [ ] (0.21) Faster checks, still free: split the tests over three CI machines
  (GTK tests run one at a time in a process, so threads don't help).
- [ ] (0.21) Push nothing under .github/workflows while a release builds:
  GitHub then refuses to create it. Make the release job say so, or try again.
- [ ] (0.21) Tests wait until the page is ready, not a fixed time (`settled` in
  reader/keeps.rs): faster, and steady on a busy machine.
- [x] The final check at 1280 and 640 px, and the release notes agreed.

Also moved here from 0.19:

- **Cognitive accessibility fixes:** the findings are in
  docs/ACCESSIBILITY.md; fix them in the order it gives. First the ones
  that need no decision: Undo for removing a bookmark, a highlight or the
  trail; Reduce animation for the loader and splash; the three wordings.
  Then decide on labels beside icons, the cross-reference header, help on
  more pages, a Focus switch and line spacing.
- **Narrow window (640 px):** the previous and next chapter arrows hide,
  to make room for the panel's switches; chapters change from the passage
  menu. Look again: perhaps the switches fold into one menu there instead.
- **A slow-machine test:** `flow_picking_switching_views_and_highlighting_never_get_stuck`
  gives up after 2 minutes of drawing; the release's Linux build hit it
  once (it passed on a rerun, and in CI on the same commit). Make it wait
  on the drawing finishing rather than on the clock.
- **Test oddity:** in the test window, opening John 3:16 and then letting
  GTK run moves the selection to 3:9; the running app doesn't. Find out why.
- **Code health:** split the most complex functions (the cross-reference
  page's constructor first), time the slowest drawing and search paths.
  No dead code or unused dependencies were found (December 2026).
- **Coverage: 80% on every file** (77% overall in December 2026; the CI
  floor is 60%). Least covered first: reader/mod.rs, library.rs, prefs.rs,
  reader/intro.rs, wiki.rs, reader/signals.rs, update.rs,
  searchprovider.rs, mpris.rs. Raise the floor as files pass.

## Next: freeing people from Windows

The mockups are on the design canvas "Moving from e-Sword: the migration
flow". The app stays Linux-only: the Windows build exists but isn't
tested or offered.

- **The move, next steps** (the welcome, the import and test mode are in):
  Bibles and commentaries people made themselves, as a library source or
  converted; free copies of locked ones offered by name in Downloads; a
  progress page for big moves; the sermons in .docx/.odt/.rtf files
  (bible-import reads them already).
- **Guide me:** a short tour of the reader for newcomers, saying where
  each familiar thing from e-Sword is; again from Help.
- **Read aloud** (Preferences › General, beside Colours): any translation,
  verse by verse, following along, on the desktop's speech engine
  (speech-dispatcher); recordings first where there are some (the BSB).
- **A "Coming from e-Sword" page on the website.**
- **What people ask for on forums, and what we have of it:**
  docs/WISHES.md.
- **What e-Sword lists that we don't have yet** (its features page,
  December 2026): Compare (one verse in every Bible you have), Scripture
  tooltips (hover a reference in a note or commentary to read it),
  Strong's tooltips (hover a word for its entry), and printing (a chapter,
  or notes rendered from their Markdown, rather than a WYSIWYG editor).
- **What Xiphos has that we don't yet** (xiphos.org/about and its
  manual, December 2026). Xiphos is the other GNOME SWORD app, so its
  users are the nearest to bring over. Bible already shares ~/.sword
  with it (outside the Flatpak), so their installed Bibles appear here.
  Missing:
  - **Bringing their own work over:** done (personal commentaries,
    annotations, prayer lists and journals, bookmarks, StudyPad files),
    from where Xiphos 4.x keeps them. Left: verses marked with no note
    (Xiphos highlights them; they could become highlights here), the
    bookmark folders' colours, and a check on a real install.
  - **Search:** indexed search (near-instant after indexing), wildcards,
    a range (Old Testament, a book, from–to), searching commentaries,
    dictionaries and books (several at once), and saved sets of books to
    search.
  - **Bookmarks in folders,** with a colour per folder that highlights
    their verses; importing AndBible's bookmarks.
  - **Parallel view of many versions,** one verse in each (like e-Sword's
    Compare), and saving sets of versions.
  - **Images in modules** shown fitted, opened full size on a click
    (the Reading room shows a book's images; check commentaries and
    dictionaries).
  - **Spellcheck in the note editor.**
  - **Detached windows** (a second window for a Bible or the commentary).
  - **BibleSync** (following a leader's passage over the network, for a
    class or a church's screens).
  - **Printing,** and the interface in more languages (Xiphos has 30,
    with right-to-left ones; we have Spanish started).
  - Already alike: tabs that come back, a module manager with CrossWire's
    and Xiphos's sources, Strong's search, read aloud, the interlinear
    with morphology, journals and prayer lists (as notes).
- **What BibleTime has that we don't yet** (bibletime.info and its
  handbook, December 2026). Its personal commentary and bookmarks come
  over now. Missing: a search analysis (a chart of the hits in each
  book), copying, saving or printing a search's results at once,
  dragging a reference onto a Bible or a window to open it there,
  dragging references into bookmark folders, writing in the personal
  commentary as a column beside the text, and scrolling the text on its
  own at a chosen speed (for reading aloud to a group).
- **Workspaces** (mockups on the design canvas "Workspaces"). Two steps:
  tabs in the reader first (Ctrl+T; each tab its own passage, Bibles side
  by side, commentary and notes; tabs come back when the app opens), then
  Studies: "Keep these tabs as a study…" saves the set under a name
  ("Sunday: so loved") as a small file in the notes folder, under
  Studies, listed on a Studies page with what each holds. esword4linux
  has the tabs; nobody we've seen keeps them as a study.
- **From esword4linux** (a Linux e-Sword reader, GPL-3.0-only; we read its
  format notes for facts, never its code, and never decrypt as it does):
  four search modes (all words, any word, phrase, pattern) with filters
  for a book, a testament or a range, and the verse shown on hover in the
  results; a dictionary's A–Z index; separate fonts for the app and for
  Scripture; reading e-Sword, theWord and MySword Bibles where they are,
  as a library source, rather than only importing them.
- **The mockups' look, for Preferences and these pages:** sections with a
  bold small heading, rows with a title and a plain line under it, one
  control on the right; the owner prefers it to the current thin menu.
- **Where switchers are:** Windows 10's end of support pushed many to
  Linux Mint and Zorin; e-Sword, theWord and Logos users ask on forums for
  a native app. Listings: AlternativeTo (as an e-Sword, BibleTime and
  Xiphos alternative); the owner posts, never spam.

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
- **Store listing (metainfo).** It has three screenshots; add
  cross-references, Ripples and the verse map, a short opening paragraph
  before the feature list, light and dark brand colours (`<branding>`), and
  the display requirements (`<requires>`/`<recommends>`).
- **Smoother rainbow zoom.** Zooming stretches the last picture, then
  redraws sharp after a short pause (now on every core). Could draw the
  zoomed view at lower detail first, or keep a sharper picture to stretch.

## Ideas

- **The map through time, with a play button; follow a person** (the owner,
  30 December 2026, with pictures of beautifulbibledata.com/map; to lead
  0.26). A year, what happens in it (the timeline's events, their places from
  their verses), a bar along the bottom that plays at so many years a second;
  pick a person and their stops are joined in the order of the text, each
  opening its verse, dated only where the timeline has a date. Empires' areas
  need borders we don't have: look for a freely licensed set (check the
  licence), else only their names. Theirs puts the tabernacle in Egypt and
  Moses at the Transfiguration on his route: ours mustn't. Mock first.

- **A strength slider for the cross-references** (the owner, 30 December 2026,
  from beautifulbibledata.com): only links with at least so many votes.
  crossrefs.tsv has the votes; `crossrefs_data::compute` drops them. Their
  /map page couldn't be opened here: ask him for a picture of it.

- **From viz.bible** (the owner, 30 December 2026: "see what we can take …
  with our data"). Robert Rouse's site; the ideas, never his drawings, made
  from our own data: a chapter at a glance (who, where, when, the words that
  stand out); who's in a book, chapters across and people down; the ages from
  Adam to Abraham as bars (Genesis 5 and 11); colour words on the verse map;
  who was in power in Jesus' day. A harmony of the Gospels needs parallels we
  don't have: look for Eusebius's canons. Not: prophecies fulfilled
  (interpretation), or moods scored for people. His own data, Theographic, is
  CC BY 4.0 by its site; we don't need it.

- **What words set two passages apart** (the owner's find, 30 December 2026):
  pick two chapters or books and see which Hebrew or Greek words each uses far
  more than the other, counted from STEP Bible's words. The method is from
  Faigenbaum-Golovin and others, "Critical biblical studies via word frequency
  analysis", PLOS ONE 20(6), 2025 (e0322905, CC BY 4.0): word counts compared
  by Higher Criticism. Then maybe the verse map coloured by likeness. Only
  counts, never who wrote what; chapters, not verses (they say it fails under
  about 10 verses). Their data (doi 10.7924/r4cr61n46): licence not checked.

- **One folder, for 0.26; syncing waits for 0.27** (the owner, 1 January 2027). Everything lives in
  `Bible Notes`; the only exception is `.sword`.
  - Yours: `Bible/`, `Studies/`, `Exports/`, `Themes/`, `Sync/`. The app's:
    `App files (used by Bible)/` with `What is this.txt`, `Downloads/`,
    `Cache/`, `Computers/<name>/` (settings, log) and `Import/`. Not hidden:
    its name says what it is.
  - Downloads sync too, whenever network sync is on; Preferences shows the size.
  - It can be copied to a USB stick by hand: nothing in it may depend on the
    computer, and every name has to be one a stick takes. A new computer finds
    it in Documents, or the welcome opens it from the stick and merges. There's
    also one file to save and open, with the `.sword` works whose licence allows it.
  - Backwards compatible: the old places become links, so 0.25 still works
    (to be tried in the Flatpak first). Copied and checked before anything old
    goes. Stories for children mustn't be `.md` there, or 0.25 lists them as notes.
  - Every setting is tested: from a 0.25 file and back, and each is listed as
    synced or kept here; one that's on neither list fails the tests. So does
    a real file written anywhere else.
- **Notes on more than a verse** (the owner, 1 January 2027; mocked, "Notes" in
  Bible mockups; in 0.27). A plus beside the notes: on
  this verse, more verses, the whole chapter, the whole book or the study, as
  many as you like on each. What a note is about can be changed: from and to,
  or dragging the line beside the text. A study has its own notes, with titles,
  in `Studies/<name>/`, which 0.26 leaves room for. Printing and saving as PDF:
  a note, a study's, or all on a book, with the verses or without. 0.25 has to
  go on reading the files.
- **The website's "Why this exists"** (the owner, 1 January 2027: "the entire app
  exist because i got tired of paid features"). Up with 0.26, and the README:
  "I got tired of paid features. So I made a Bible app that has none: every tool
  in it is free, for everyone, with nothing to unlock later." With new pictures.
  Then: "The Bible was put into everyday language so anyone could read it. The
  tools to study it should be for anyone too." Never "democratize", and no
  Luther by name: the app is for every tradition. He agreed to both, this one
  first, and it ends "There's no better hobby than this."
- **All of 0.27 is in 0.26 now** (the owner, the same day): syncing, notes with
  the plus and printing, the drawings, and "Names". The seven drawings stay, with
  the switch at the top listing them all. The board of every screen is brought up
  to date after each part.
- **0.27 is syncing, notes with the plus and printing, and the connection
  drawings** (the owner, 1 January 2027: "let's mock those up now"). All mocked:
  "Notes" and "Connection drawings" in Bible mockups. Eight drawings: who's with
  whom, the way between two passages (shortest by cross-references with 5 votes
  or more), word river, what a New Testament chapter points back to, through
  time, on the map, what the fathers quoted, word neighbours; on a page grouped
  by passages, people, words. In the people data some "Judah" verses are about
  the Jews or Judea (Acts 2:14, 12:3): look at it before drawing who's with whom.
- **Names** (mocked, "Names and where things are"): Connections for Verse map and
  Cross-references, one Map page for three, a name each for the church fathers.
- **Syncing, for 0.27**: written and tested, switched off by `sync::OUT`. Its line
  for the changelog:

  > - **The same on your other computers.** Share the notes folder with Syncthing,
  >   Nextcloud or any program that keeps a folder alike: your bookmarks, reading
  >   plan and where you were reading now travel in it, beside the notes and the
  >   studies. Today offers the passage you reached elsewhere. A chapter changed on
  >   two computers at once shows both copies, and neither is ever thrown away.
  >   Nothing goes through us. (Preferences, Notes)

- **A guide for each page** (the owner, 1 January 2027): the first time a page is
  opened, 2 to 4 steps on that page alone; Guide Me runs the one for the page
  you're on. Skip, and one switch for them all. And a tooltip on every button
  without words, with a test. Mocked before it's built.
- **Sync and add-ons, before passage wallpapers** (the owner, 27 December).
  Sync by the notes folder is done (`sync.rs`, 0.26): bookmarks, plan, place,
  and both copies of a conflict. One day, an Android app that reads them too.
  Text size, colours and windows stay per device. Add-ons: packs of files
  only (themes for the map, plans, colours), none that run code.
- **Add-on: sync with your own server** (asked for by the owner,
  December 2026; for later, once add-ons exist). An optional add-on that
  keeps notes, highlights, bookmarks and studies the same on each of your
  devices, through a server you host yourself: no account with us, nothing
  sent anywhere unless you set it up. e-Sword users ask on forums how to
  get their phone's notes onto the computer. To decide: our own small
  server or one people already run (WebDAV, as in Nextcloud, or
  Syncthing), encryption, and what happens when the same note changed in
  two places. Notes are plain Markdown files, so first try sharing the
  notes folder with one of those and write down how.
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

- **Security, left after the 0.20 review.** Pin the GitHub Actions to
  commits; sign the .deb; give the PKGBUILD a real checksum; warn that
  Xiphos's own repository is http only; an overall time limit for downloads.
- **Reader's height.** With every panel on, the page asks for 829 px where
  a 1366x768 laptop has about 810.

- **From the third round of simulated users (after 0.20).** Print or send a
  page of notes; get notes onto a phone (they're plain files, so say how); a
  first reading plan for beginners that doesn't open with a list of names;
  a starting set at the welcome (a Bible, a commentary, a devotional); say in
  plain words what Markdown, a trail and "WEB" are; bring the person's own
  Bibles and commentaries over from e-Sword. Users to add: low vision, and
  unsteady hands.

## On hold

- **GNOME Circle** (held by the owner, December 2026). Expects the app on
  Flathub (dropped earlier), and has adopted the GNOME Shell extensions' AI
  policy; this app is written largely with AI help, openly. Also means
  moving to each new GNOME SDK on Flathub every release cycle.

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
- [ ] From the round of 29 December (0.23, all six): put a character, the
  family tree or a map in a study, and print them (loves it); two different
  chapters side by side (hates it); the panel's icons move under the mouse as
  it opens (hates it); a beginner's plan that doesn't open on a list of names
  (noob); a note's words as large as the text (middle); the open tree takes a
  new accent only when you come back to it (loves it).
- [x] Search in the psalms' titles ("Song of degrees" finds nothing; bug hunt, 29 December).
- [ ] From the six new users (29 December): the Flood isn't on the timeline;
  psalms by their Septuagint numbers; bringing things from a Windows computer
  that's somewhere else; a named source for the fasting calendar, the timeline and the
  introductions.

## Each drawing's panel (mocked, 1 January 2027: "Each view: what it is and its controls")

- One panel on every drawing, in one order: what it is, its key, what can be changed, what can be done. Only what works on that drawing. The key takes over from the legend drawn on the picture.
- The version, order and themes menus leave the header for the panel. Zoom goes on the drawing, and isn't there on Rivers (its buttons do nothing today).
- A pick turns the same panel to what's picked; "About Ripples" turns it back.
- "‹ Connections" at the top left of every drawing; the sidebar's Connections opens the main page each time; "All Connections" is first in the switch.
- Bugs found: the same help on all six, telling people to drag, zoom and pick verses where they can't; "1 step" drawn over a verse's name in Ripples.

## The same notes changed on two computers (mocked: nt-two, on Notes)

- A page and not a box: a list of the chapters with how many differ, only what differs shown, the rest folded, both can be ticked, Keep Both for All.
