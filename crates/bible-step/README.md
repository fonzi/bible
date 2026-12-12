# bible-step

Interlinear Greek and Hebrew from STEP Bible's open data (Tyndale House,
Cambridge; CC BY 4.0, www.STEPBible.org): each word of the original with its
gloss, its grammar in plain English, a brief lexicon entry, and every other
place it's used.

The raw files are downloaded only when you ask for them (from STEP Bible's
data on GitHub) and converted once into a compact local copy, so everything
works offline afterwards.

| Module | What it does |
|---|---|
| `lib` | Downloading and converting the data, then looking up a verse's words, a lexicon entry, and a word's uses |
| `morph` | Grammar codes in plain English: Robinson codes for Greek (`V-AAI-3S`) and the OpenScriptures/STEP codes for Hebrew (`HVqp3ms`) |

The data is CC BY 4.0 and credited in the app; this code is
GPL-3.0-or-later. Tests: `cargo test -p bible-step`.
