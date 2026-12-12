# bible-core

The Bible app's logic with no interface: what the app knows without
downloading anything. Nothing here touches the network or GTK, so it's fast
to test and could serve another front end.

| Module | What it holds |
|---|---|
| `refs` | References: parsing ("Jn 3:16", "Rom. 8:28–30", "John.3.16"), formatting, `bible://` links, and finding references in free text |
| `v11n` | Versification: which books exist, their chapters and verses, and the index layout SWORD modules use |
| `notes` | Notes and highlights, kept as plain Markdown files the user owns |
| `crossrefs` | OpenBible.info's 343,000 cross-references, built in |
| `intros` | An introduction to each book, built in |
| `places` | Biblical places with coordinates, and the base map |
| `timeline` | Biblical, world and church history for the Timeline |
| `churchyear` | The church year, computed offline: Easter and what moves with it, feasts, seasons, liturgical colours |
| `fasting` | Fast and abstinence days as kept in each tradition |
| `daily` | A passage for every day |
| `onthisday` | Today in church history |
| `plans` | Reading plans |
| `audio` | Where each chapter's audio recording comes from and where it's kept |

## Built-in data (`data/`)

| File | From |
|---|---|
| `crossrefs.tsv.gz` | OpenBible.info, CC BY 4.0, largely from the public-domain Treasury of Scripture Knowledge |
| `intros.json` | Wikipedia, CC BY-SA 4.0, plus the traditional author and date (built by `tools/mkintros.py`) |
| `places.tsv.gz` | STEP Bible's TIPNR, CC BY 4.0, with OpenBible.info's locations (`tools/mkplaces.py`) |
| `geo.txt.gz` | Natural Earth, public domain (`tools/mkgeo.py`) |
| `timeline.json` | written for the app (`tools/mktimeline.py`) |
| `versification.json` | the versification systems |

GPL-3.0-or-later. Tests: `cargo test -p bible-core`.
