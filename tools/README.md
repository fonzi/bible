# tools

One-off scripts that built the data files the app ships with. Someone ran
them by hand; their output is committed, and the app's build and releases
never run them, so no one needs Python to build or use Bible.

They're in Python because they reshape text, tables and sound once or twice
and are then done with. Rerun one only to update its data, then commit what
it writes.

| Script | What it makes | From |
|---|---|---|
| `mkintros.py` | `crates/bible-core/data/intros.json`: each book's introduction | the Wikipedia text in the `intros_*.py` files, plus the traditional author and date, written for this app |
| `intros_part1.py`, `intros_part2.py`, `intros_part3.py` | data only: the opening of each book's Wikipedia article, read by `mkintros.py` | Wikipedia, CC BY-SA 4.0 |
| `intros_apocrypha.py` | the same for the 18 deuterocanonical books, written into `intros.json` | Wikipedia, CC BY-SA 4.0 |
| `mkplaces.py` | the places list: name, position and the verses (never its descriptions, which an AI wrote) | STEP Bible's TIPNR (CC BY 4.0), with OpenBible.info's locations |
| `mkpeople.py` | everyone the Bible names, their family and verses, and the family tree's layout (never its descriptions) | STEP Bible's TIPNR (CC BY 4.0) |
| `mkgeo.py` | the map outlines, in a compact text format | Natural Earth, public domain |
| `mktimeline.py` | the timeline's people and events | written for this app |
| `mksounds.py` | the optional startup sounds, synthesised note by note (no recordings) | public-domain hymn tunes |

The one script that does run with every release is
`scripts/metainfo-releases.py`, which copies the changelog into the app's
store listing (GNOME Software, Flathub).
