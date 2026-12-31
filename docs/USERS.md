# The simulated users, and what they teach us

Seven simulated users try each release: **pastor, noob, loves it, hates it,
middle**, **can't see** (keyboard and screen reader) and, from the release with
the children's pages, **seven years old** (the owner, 30 December): reads
slowly and only short words, presses whatever moves, never reads a tooltip or
a setting, and gives up on a page of small text; a parent has switched the
children's pages on. They aren't real
people: they find things to check, they don't prove what people think.

## Scores

| | round 1 | round 2 | round 3 | 0.20.0 | before 0.20.1 | with the lenses | before 0.23 | Characters | all of 0.23 | again, fixed |
|---|---|---|---|---|---|---|---|---|---|---|
| pastor | 3 | | 7 | 6 | 7 | 8 | 8 | 6 | 7 | 7 |
| noob | 6 | | 7 | 5 | 5 | 7 | 7 | 7 | 6 | 6 |
| loves it | 8 | | 9 | 8 | 8 | 8 | 9 | | 8 | 8 |
| hates it | 6 | 4 | 5 | 6 | 5 | 6 | 6 | | 6 | 6 |
| middle | 5 | | 7 | 6 | 7 | 7 | 7 | | 7 | 7 |
| can't see | | | 6 | 4 | 6 | 6 | 3, then 8 | 7 | 6 | 7 |

One user of each kind, doing different things each time: a point up or down
means little. What they ran into means more.

**Six new ones** (29 December, simulated by another model than the one that
writes the app, exploring freely with no errands): a Spanish-speaking
Catholic 5, a student who isn't Christian 4, a dyslexic listener 4, an e-Sword
teacher 6, an Orthodox seminarian 7, a blind choir director 6. They found bugs
293 to 304.

**Before 0.23** (0.22 was never released on its own), *can't see* gave 3:
Preferences opened from the main menu, closed with Escape, left the whole
keyboard dead. On the fixed build she gave 8, her best yet. The fix itself then broke the
colour box for the next user: a guard over the whole window is tried by a user
before it's believed.

**Characters** (three users, before the fixes): the *pastor* read the family
links against the text and found readings said as fact. A source's data is
checked against itself (two of a kind married, a wife who's a sister) before
anyone sees it. The *noob* and he both met a layout broken by a last change
made after I'd looked: look again after the last change.

**All of 0.23** (all six, before the fixes): nobody went up but the *pastor*.
Four of them wanted the same thing: who is this, and what does this word mean,
in a sentence. The *pastor*'s doubt about one name led to a rule of the
source's that had misplaced hundreds: when one fact is wrong, ask what rule
made it. *Can't see*'s stand-in for a screen reader made two complaints of its
own; it's checked against Orca's code now.

**Again, fixed** (all six): level, though every bug of the round before was
gone. The owner: "it's a downward trend, not good". Bugs weren't what held the
scores: each said what decides theirs, and it was a thing the app didn't do for
them (say who someone was, be findable, keep their place). Ask what decides
the score, and work on that before the list of bugs. They also tried a debug
build, ten times slower than what people get: give them the release build.

**Before 0.26** (31 December; five, each new): *seven years old* 6, a
*first-timer* 8, a *Spanish catechist* 5, a *pastor* with two computers 8,
*can't see* 7. Syncing by a folder worked for the pastor without help. The
catechist found a thing said wrongly that no test of ours knew to ask: what
the rule does on its exceptions (a solemnity on a Friday). *Can't see* found
three keys that worked and said nothing: a key is checked by what's heard after
it. Bugs 401 to 411. Put off: plainer words for "splash", "hex code" and
"liturgical colour".

**The map and side by side** (31 December; five, each new, on the test build):
a *pastor* in Acts 7, a *teacher who's never read the Bible* 7, a *student* who
compares versions 6, a *Spanish history teacher* 6, *can't see* 5½. Two who knew
the ground found what no test had: Asia, the Philistines and Moses' camps drawn
where they never were. The source fills what it doesn't know with a neighbour's
spot, so a map of someone's way is looked at by someone who knows the way. Can't
see met a page that changed without a word: what a button does elsewhere on the
page is said. Bugs 413 to 426. Not done, and on the list: a few well-known
journeys by name, printing the map, two plain sentences on who someone was,
modern countries, Tab past the verses.

**How the next ones are asked** (the owner, 29 December): "they're supposed to
just explore and give feedback". No errands: who they are, and nothing about
what to do. Not the same model that wrote the app. A critique is then sorted:
a wrong fact or a lost place blocks the release; the same wall for two people
changes the app; too much for a newcomer goes one click away; one person's
wish goes on the list.

## What went wrong in 0.20.0

**1. We fixed the spot, not the journey.** Round 3 said "Search looks in the
wrong Bible", so Search was made to start in the right one. Nobody then
clicked a result (it opened in another Bible) or changed the Bible (nothing
happened). The same with Back (it returned to the chapter, not the verse),
and the commentary's place (right with a verse picked, wrong for a chapter).

**2. The screen said one thing and did another.** "Verse map" opened the last
drawing. A panel headed "John 3:14" showed "Verses 1-8". "Everything is as
you left it" dropped a change without a word.

**3. Our tests check parts.** 529 tests passed with every one of these in the
app. Each part worked; the steps between them weren't tested.

**4. Part of it was our own set-up.** The test screens had no window manager,
so menus had black boxes round them (all five who can see said it looked
broken) and the keyboard went dead after a window closed (can't see's 4). The
"ear" didn't hear spoken announcements either, so they sounded like silence.
None of the three is the app. All are fixed in the set-up.

**5. Known gaps, not bugs.** Printing or sending notes, a modern translation,
their own Bibles from e-Sword. These cap middle and hates it until built.

## What changes

- A fix isn't done until its whole journey is walked: where you came from,
  the thing, what you do next, and back.
- Each user's main journey is one test in the real window, run with the
  others (`app/src/walks.rs`). They also check that what's on screen is in
  shape: round, lined up, nothing cut off.
- What a button or heading says is tested, not only that it works.
- The users run on the build before a release, not after it.
- The set-up has a window manager, and hears announcements.
- A walk starts as a newcomer too, with no Bible picked. All of ours had one
  picked, so none saw that every click sent a newcomer back to verse 1; one
  user met it in his first minutes ("hates it", before 0.20.1).
- The set-up's mouse glides like a hand's. It used to jump, and "Next" in
  the tour seemed to need two clicks: the app never saw it arrive.
