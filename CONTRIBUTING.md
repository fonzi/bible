# Helping out

Thank you. Reports of what confused you are as useful as code.

## Facts need a source

Anything the app shows as fact comes from a named source that others can
check, and **never from an AI**, however likely it looks.

- Say where it's from, with a link and its licence, and add it to
  [SOURCES.md](SOURCES.md).
- The licence must allow sharing it with a GPL-3.0-or-later app.
- If the source marks something as uncertain, so do we.
- Some parts still have no source. SOURCES.md lists them, and finding one is
  a very good way to help.

The app is neutral between church traditions, and gives no advice on how to
read the Bible.

## Code

Much of the code is written with AI help, openly; yours may be too, if you
understand it and have tested it.

```sh
cargo build
xvfb-run -a cargo test --workspace   # widget tests need a display
```

- Every bug fixed gets a test that failed before the fix.
- Look at a changed page at 1280 px wide.
- Add a line in plain words under `## Unreleased` in
  [CHANGELOG.md](CHANGELOG.md).
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) shows how it's laid out; its
  tests enforce it.
- For anything big, open an issue first, so no work is wasted.
- [docs/TODO.md](docs/TODO.md) is what's planned.

## Words

Text in the app is plain and short. To translate it, copy `po/es.po` to your
language's code (`po/fr.po`), and add it to `CATALOGS` in
`app/src/i18n.rs`.

## Licence

What you contribute is shared under GPL-3.0-or-later, as the app is.
