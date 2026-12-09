# Contributing to atolcalc

This file is for people who change atolcalc. To use it, see the
[README](README.md).

## Build and check

```sh
cargo run -p atolcalc                  # debug build, runs the app
cargo test --workspace                 # every test, including the interface
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```

CI (`.github/workflows/ci.yml`) runs the last three on Ubuntu, so run them
before sending a change. The minimum Rust version is 1.89, declared as
`rust-version` in both `Cargo.toml` files. The history lock uses
`File::lock`, which is why it is 1.89.

Slint warnings do not show in `cargo build -q` or in clippy. To see them,
run `touch app/build.rs`, then a plain `cargo build`.

## Layout

The project is a Cargo workspace with two crates:

| Path | Content |
|---|---|
| `core/` | `atolcalc-core`: the engine, with no interface. All the maths is here and tested here. |
| `app/` | `atolcalc`: the Slint window, keyboard, history, settings, theme and exchange rates. |
| `app/ui/` | the interface in `.slint` files, compiled by `app/build.rs` |
| `app/lang/pt/LC_MESSAGES/atolcalc.po` | the Portuguese translation, bundled into the binary |
| `data/atolcalc.desktop` | the launcher entry |
| `data/io.github.rothleonardo.atolcalc.metainfo.xml` | the AppStream metadata for software centers; check it with `appstreamcli validate` |
| `data/icons/hicolor/` | the app icon; the PNG files are exported from `scalable/apps/atolcalc.svg` with `rsvg-convert` |
| `assets/screenshots/` | the README images, made by a test (see below) |
| `install.sh` | the installer that the README's `curl` command runs; each release carries a copy |
| `.github/workflows/release.yml` | builds and publishes a release when a `v*` tag is pushed; the tag must match the version in `app/Cargo.toml` |

### `core`

| Module | Role |
|---|---|
| `lexer.rs` | Splits the input into tokens. Reads `,` and `.` as the decimal point, `2e3` as a number, and `x` as times only after a value. |
| `parser.rs` | Recursive descent parser (grammar at the top of the file). Turns `a + b%` into `AddPct`. Limits: 1000 tokens and depth 200. |
| `eval.rs` | Evaluates the tree with `astro-float` numbers of 256 bits. Owns the noise rules, power, factorial and `mod`. |
| `functions.rs` | Functions and constants. |
| `format.rs` | Writes a number with the chosen significant digits and notation. |
| `session.rs` | State of a running calculator: `ans`, variables, memory, the result on screen, and "pins". |
| `units.rs` | Unit categories. Each unit maps to the base unit as `(value + offset) × factor`; factor and offset are exact expressions. |
| `programmer.rs` | Integer mode: its own tokenizer and a one-pass precedence-climbing evaluator over `u64` bit patterns. |

### `app`

| Module | Role |
|---|---|
| `main.rs` | Builds the window and connects every Slint callback (the `wire` function). Holds the interface tests. |
| `controller.rs` | What the interface asks of the engine and the disk, for the calculator; `controller/programmer.rs` and `controller/converter.rs` cover the other modes. |
| `storage.rs` | History and settings files in the XDG directories. |
| `rates.rs` | Downloads, checks, saves and applies the exchange rates. |
| `theme.rs` | Built-in palettes and the Atol (matugen) palette. |

## How some things work

**Precision and noise.** Every operation uses 256 bits. Rounding noise is
removed in three places: a sum whose size is below 2⁻²⁴⁰ of its operands is
zero; a value that close to a whole number becomes that number in
`snap_integer`; and `sin` and `cos` of an angle of a radian or more drop a
residue of the same size. The limit is close to the precision on purpose: it
still clears `0.1 + 0.2 - 0.3`, while exact sums of numbers up to about 72
digits keep their digits. `mod` uses the exact remainder of `astro-float`.

**Results on screen and full values.** The screen shows rounded digits, but
the session keeps full values in two ways:

- Typing an operator right after a result continues from `ans`
  (`continue_from_result`), so `1/3` = then `*3` gives `1`.
- Values inserted from the memory or the history are *pinned*: the session
  remembers that the text `0.333333333333` stands for the full value, and the
  evaluator uses it when it meets that literal. History entries store the full
  value in `value` when the rounded result lacks digits.

**Percentages.** The parser decides the relative form: in `a + b`, when the
term `b` ends with `%` (with or without a sign) it becomes `AddPct`. Parentheses
end with `)`, so `200 + (10%)` stays a plain fraction.

**Files.** Writes go through a temporary file and a rename. A file that was
read but does not parse is renamed to a new `.bak`, `.bak.1`… A file that
cannot be read is never written over. History writes hold `history.lock`, and
re-read the file under it, so several windows keep every entry. Settings are
parsed one key at a time, so a bad value only loses itself.

**Network.** Only `rates.rs` touches the network, in a thread, when the
currency category comes on screen or the user presses ↻. The reply is checked
strictly (date, three-letter codes, plain positive decimals, 64 KiB at most)
and rates are kept as decimal text, never as floats.

## Tests

- `core/tests/` covers the lexer, parser, evaluation, functions, units, the
  programmer mode and the session.
- `app/src/*` has unit tests for storage, rates and the controllers, with
  temporary directories and a local HTTP server for the download.
- `app/src/main.rs` drives the real window through
  `i-slint-backend-testing`: key presses, clicks found by accessible label,
  and the converter shortcuts. These tests need no display.

A bug fix comes with a test that fails without it.

## Screenshots

The README images are made by an ignored test that renders the real window
in memory with Slint's software renderer. It needs no display and does not
touch your settings or history:

```sh
cargo test -p atolcalc screenshots -- --ignored
```

It rewrites `assets/screenshots/*.png`. Change the scenes in the
`screenshots` module at the end of `app/src/main.rs`.

## Translations

Interface text is marked with `@tr("…")` in the `.slint` files. Translations
live in `app/lang/<language>/LC_MESSAGES/atolcalc.po` and are compiled into the
binary by `app/build.rs`. `main.rs` picks Portuguese from the locale variables.

To add or update strings, edit the `.po` file: each `msgid` is the English text
exactly as written in `@tr`, `{}` included. To add a language, create its
folder and `.po` file, then extend `is_portuguese` and the decimal choice in
`main.rs`.

## Style

- Comments and documentation are short, plain sentences that say why.
- Commit messages follow Conventional Commits: `fix(core): …`,
  `feat(app): …`, `docs: …`.
- Keep the core free of interface code, and never execute input.
