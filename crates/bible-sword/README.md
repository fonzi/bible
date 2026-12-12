# bible-sword

An independent Rust implementation of the SWORD module formats used by the
CrossWire Bible Society and compatible libraries (eBible.org, Xiphos and
others). It reads modules installed on disk and installs new ones from
"raw" repositories over HTTPS. It doesn't use or link the C++ SWORD library,
and it shares `~/.sword` with other SWORD apps.

| Module | What it does |
|---|---|
| `module` | Finds installed modules and reads verse-keyed text: Bibles and commentaries (zText, zText4, zCom, zCom4, RawText, RawText4, RawCom, RawCom4) |
| `ld` | Dictionaries, lexicons and daily devotionals (RawLD, RawLD4, zLD) |
| `genbook` | General books (RawGenBook): a tree of sections, each with its text |
| `conf` | Module `.conf` files, including repeated keys and continued lines |
| `markup` | Turns OSIS, GBF and ThML markup into styled spans for the interface to render |
| `install` | Repository catalogues, installing and removing modules |

Each module keeps its own licence, given in its `.conf`; this code is
GPL-3.0-or-later. Tests: `cargo test -p bible-sword`.
