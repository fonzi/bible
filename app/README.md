# bible-app

The GTK 4 and libadwaita interface: the window, its pages, and the helpers
they share. It builds on the three library crates in `crates/`
(`bible-core`, `bible-sword`, `bible-step`).

How it's organised, and the layering its tests enforce (a page never calls
another page; helpers never call pages), is in
[docs/ARCHITECTURE.md](../docs/ARCHITECTURE.md). What the app does is in the
main [README](../README.md).

- `src/`: one file per page or helper; `src/reader/` is the Bible page.
- `sounds/`: the optional startup sounds (made by `tools/mksounds.py`).
- `tests/`: checks on the packaging.

Run with `cargo run -p bible-app`; test with `xvfb-run -a cargo test -p
bible-app` (the widget tests need a display). GPL-3.0-or-later.
