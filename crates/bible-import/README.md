# bible-import

Bringing Bible study over from e-Sword, theWord and MySword, the Windows
programs most people move from. No interface: the app's welcome and import
pages use it.

What comes over is the person's own work (study notes on verses, chapters
and books, topic notes, journals, prayer requests, memory verses and verse
lists). This crate can also read sermons kept as documents, and the Bibles,
commentaries and dictionaries they made or downloaded free; the app doesn't
offer those yet. Anything locked by its publisher is reported as locked and
never opened further: a file encrypted as a whole, one whose text reads as
scrambled bytes, theWord's encrypted extensions (`.ontx`…) and theWord
modules whose settings say `do.encrypt=1` or `secure=1`.

| Module | What it does |
|---|---|
| `lib` | Telling a file's program and kind, spotting locked ones, reading notes, topics, Bibles and commentaries |
| `places` | Where to look: Windows (NTFS) partitions, Wine, Bottles and CrossOver, USB sticks, Documents and Downloads; only the programs' own folders, never a whole drive |
| `docs` | (Not used by the app yet) Sermons and studies kept as documents: Word (.docx), LibreOffice (.odt), RTF, text and Markdown, each a topic note |
| `copy` | The safe copy every import reads from; the originals are never changed |
| `write` | Notes into the app's chapter Markdown files beside the person's own, topics as files of their own; a second import adds nothing |
| `rtf`, `html`, `tags` | The text formats these programs store, turned into Markdown or plain words |
| `sample` | Files in each program's shapes, with public-domain text, for the tests and the app's test mode |

The formats aren't published. The table layouts come from e-Sword's own
version 9 converter, from readers of later versions, and from notes on real
theWord modules; tables are recognised by their columns rather than their
names, since e-Sword renamed them between versions.
