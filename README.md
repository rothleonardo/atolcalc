# atolcalc

A fast scientific calculator for Wayland, written in Rust with
[Slint](https://slint.dev). It was made for the Atol desktop, but it runs on any
Wayland compositor and needs nothing from GNOME, KDE or Atol.

[Leia em português](README.pt-BR.md) · [Contributing](CONTRIBUTING.md)

![The calculator showing 200+10% = 220](assets/screenshots/calculator.png)

- **Exact where it matters.** Numbers carry 256 bits (about 77 digits), so
  `0.1 + 0.2` is `0.3` and `1/3*3` is `1`.
- **Result while you type.** The answer appears below the expression on each
  key press.
- **Scientific functions:** trigonometry in degrees, radians or gradians;
  logarithms, roots and factorials; physical constants; variables, `ans` and
  memory.
- **Programmer mode:** HEX, DEC, OCT and BIN side by side; words of 8 to 64 bits,
  signed or unsigned; bitwise operators and a bit keypad.
- **Converter:** 12 unit categories and currencies at European Central Bank
  rates.
- **History** that survives restarts, a **light and dark theme**, and a full
  **keyboard** workflow.
- The interface is in **English and Portuguese**.

## Contents

- [Install](#install)
- [The calculator](#the-calculator)
- [What you can type](#what-you-can-type)
- [Programmer mode](#programmer-mode)
- [Converter](#converter)
- [History and memory](#history-and-memory)
- [Settings](#settings)
- [Keyboard shortcuts](#keyboard-shortcuts)
- [Files and privacy](#files-and-privacy)
- [Troubleshooting](#troubleshooting)
- [License](#license)

## Install

### Download a release

Run this in a terminal:

```sh
curl -fsSL https://github.com/rothleonardo/atolcalc/releases/latest/download/install.sh | sh
```

The script picks the build for your machine (`x86_64` or `aarch64`), checks
its SHA-256 sum and installs it in `~/.local`. atolcalc then appears in your
application launcher. It needs a Wayland session, `fontconfig` and
`libxkbcommon`, which almost every desktop already has. Run the same command
again to update.

To uninstall (your history and settings are kept):

```sh
curl -fsSL https://github.com/rothleonardo/atolcalc/releases/latest/download/install.sh | sh -s -- --uninstall
```

To read the script before running it, open
[install.sh](install.sh). Two variables change what it does:
`ATOLCALC_VERSION=0.1.0` installs that release, and `ATOLCALC_PREFIX=/some/dir`
installs somewhere other than `~/.local`.

Each [release](https://github.com/rothleonardo/atolcalc/releases) also has the
archives, which can be extracted by hand into a prefix such as `~/.local`
with `tar -xzf <archive> -C ~/.local --strip-components=1`.

### Build from source

You need:

- Rust, stable, version 1.89 or newer ([rustup](https://rustup.rs)).
- The development files of `fontconfig` and `libxkbcommon`, and `pkg-config`.
- A Wayland session with OpenGL (EGL) drivers, which every desktop with Mesa
  or a proprietary driver has.

| System | Packages |
|---|---|
| Arch Linux | `sudo pacman -S --needed rust fontconfig libxkbcommon pkgconf` |
| Debian, Ubuntu | `sudo apt install libfontconfig1-dev libxkbcommon-dev pkg-config` |
| Fedora | `sudo dnf install fontconfig-devel libxkbcommon-devel pkgconf-pkg-config` |

On Debian, Ubuntu and Fedora, install Rust with rustup: the packaged version
may be older than 1.89.

Then build and install:

```sh
git clone https://github.com/rothleonardo/atolcalc.git
cd atolcalc
cargo install --path app
install -Dm644 data/atolcalc.desktop ~/.local/share/applications/atolcalc.desktop
mkdir -p ~/.local/share/icons && cp -r data/icons/hicolor ~/.local/share/icons/
```

`cargo install` puts the program in `~/.cargo/bin`, which must be in your
`PATH`. The last two commands add atolcalc and its icon to your application launcher.

To run it without installing: `cargo run --release -p atolcalc`.

#### Update

From the cloned folder: `git pull`, then `cargo install --path app` again.

#### Uninstall

```sh
cargo uninstall atolcalc
rm ~/.local/share/applications/atolcalc.desktop
rm ~/.local/share/icons/hicolor/*/apps/atolcalc.*
# Optional: your history, saved rates and settings.
rm -r ~/.local/share/atolcalc ~/.config/atolcalc
```

## The calculator

Type an expression or click the keys. The result shows below as you type;
**Enter** or **=** confirms it. The result then replaces the expression, so you
can go on from it: after `1/3` **=**, typing `*3` gives exactly `1`, because
the full value is used, not the 12 digits on screen.

An expression that is only half typed, such as `12*`, shows no result instead
of an error. Press Enter to see what is wrong.

The **Scientific** button (Ctrl+E) opens the function keys. In a wide window
they sit beside the keypad; in a narrow one they cover it and close after each
use. History and settings behave the same way. Below 640 pixels of width, a
panel covers the keypad.

![Wide window with scientific keys, keypad and history](assets/screenshots/scientific.png)

### How results are shown

- Up to the number of **significant digits** set in the settings (12 at first,
  1 to 50).
- Whole numbers up to 15 digits are shown in full, whatever that setting.
- Numbers from 10¹⁵ up, or below 10⁻⁹, use e-notation: `1.5e-10`,
  `2.84625968092e35659`. The settings can force e-notation for every result.
- Residue of rounding is removed: `sin(180)` in degrees is `0`, not `1e-77`.

### Messages

| Message | Cause |
|---|---|
| Syntax error | Something that cannot be read, such as `2+*3` or `1.234,56` |
| Incomplete expression | The expression stops too soon, such as `(2+3` |
| Unknown name: x | A name that is not a function, constant or variable |
| Reserved name: x | An attempt to assign to a function or constant, such as `pi = 3` |
| Division by zero | `1/0`, `0^-1`, `5 mod 0` |
| Outside the function's domain | `sqrt(-1)`, `ln(0)`, `asin(2)`, `(-8)^(1/3)` |
| Number too large | A result beyond about 10³⁶⁰⁰⁰, or a factorial above 10000 |

## What you can type

### Numbers and operators

| Input | Meaning |
|---|---|
| `+ - * / ^`, also `× ÷ −` | operations and power |
| `2x3` | after a number, `x` also means times |
| `7 mod 3` | remainder, with the sign of the left side: `-7 mod 3` is `-1` |
| `5!` | factorial, for whole numbers from 0 to 10000 |
| `√2`, `√(1+3)` | square root |
| `0,1` or `0.1` | decimal comma or point; thousands separators are not accepted |
| `2e3`, `1.5e-7` | e-notation (`2e` alone is 2 times the constant `e`) |
| `2pi`, `3(4+1)`, `(1+1)(2+2)` | implicit multiplication |
| `root(8;3)`, `logb(8;2)` | function arguments are separated by `;` |

Precedence, from highest to lowest: `!` and `%`; `^` (from the right:
`2^3^2` is `2^9`); the signs `-`, `+` and `√`; then `* / mod` and implicit
multiplication; then `+ -`. So `-2^2` is `-4` and `2^-1` is `0.5`.

### Percentages

Percentages follow the pocket-calculator convention:

| Input | Result | Why |
|---|---|---|
| `200 + 10%` | `220` | 10% of 200, added |
| `200 - 10%` | `180` | 10% of 200, taken away |
| `200 + 10% + 10%` | `242` | each step applies to the total so far |
| `200 * 10%` | `20` | elsewhere `10%` is `0.1` |
| `200 / 10%` | `2000` | |
| `50%` | `0.5` | |
| `200 + 10% * 2` | `200.2` | the multiplication comes first, so `10%` is `0.1` |
| `200 + (10%)` | `200.1` | parentheses keep it a plain fraction |

### Functions

Function names can be written in any case (`SIN(30)` works).

| Functions | Notes |
|---|---|
| `sin cos tan` | in the angle unit of the settings: degrees at first |
| `asin acos atan` | answer in the angle unit of the settings |
| `sinh cosh tanh asinh acosh atanh` | hyperbolic |
| `ln log log2 logb(x;b)` | natural, base 10, base 2, base b |
| `exp` | e to the power x |
| `sqrt cbrt root(x;n)` | square, cube and n-th root; odd roots of negatives are real: `root(-8;3)` is `-2` |
| `abs round floor ceil` | `round` takes halves away from zero: `round(-2.5)` is `-3` |

### Constants

Constant names are case sensitive.

| Name | Value |
|---|---|
| `pi`, `tau`, `e`, `phi` | π, 2π, Euler's number, golden ratio |
| `c` | speed of light, 299 792 458 m/s |
| `h` | Planck constant, 6.62607015×10⁻³⁴ J·s |
| `G` | gravitational constant, 6.67430×10⁻¹¹ m³/(kg·s²) |
| `g0` | standard gravity, 9.80665 m/s² |
| `qe` | elementary charge, 1.602176634×10⁻¹⁹ C |
| `NA` | Avogadro constant, 6.02214076×10²³ 1/mol |
| `kB` | Boltzmann constant, 1.380649×10⁻²³ J/K |
| `me` | electron mass, 9.1093837139×10⁻³¹ kg |
| `mp` | proton mass, 1.67262192595×10⁻²⁷ kg |
| `R` | gas constant, 8.31446261815324 J/(mol·K) |

### Variables and `ans`

- `r = 5` stores a variable; then `pi*r^2` uses it. Names are letters and
  digits, starting with a letter, and are case sensitive. Variables last until
  the program closes.
- `ans` is the last result, with every digit.
- Function and constant names, `ans` and `mod` cannot be variables.

## Programmer mode

Open it with the **Programmer** button or Ctrl+P. Each mode keeps its own
expression, so you can switch and come back.

![Programmer mode in hexadecimal, 16-bit signed](assets/screenshots/programmer.png)

- The value is shown in **HEX, DEC, OCT and BIN** at once, with its character
  below when it has one (`'Z'` for 90).
- **Click a row** to make that base the input base. What you typed is
  converted, never reinterpreted: `10+5` in DEC becomes `A+5` in HEX.
- Numbers without a prefix are read in the input base. `0x` and `0o` always
  work; `0b` works except in HEX, where `B` is a digit.
- **Word size** is 8, 16, 32 or 64 bits, **signed** or not. Arithmetic wraps
  around like a processor: in signed 8 bits, `127 + 1` is `-128`. Changing the
  word cuts a lone value to the new size.
- A number must fit in the word: in unsigned 8 bits, `256` is too large. In
  signed 8 bits, `0xFF` is `-1`.
- Operators, from lowest to highest precedence: `or` (`|`), `xor`,
  `and` (`&`), `<<` `>>`, `+ -`, `* / mod`, then the unary `-`, `~` and `not`.
- `>>` keeps the sign in signed words. Division truncates toward zero.
- `'A'` is the code of a character. There are no fractions, powers or
  percentages in this mode.
- **Bits** opens a keypad with one key per bit: click a bit to flip it.

## Converter

Open it with the **Converter** button or Ctrl+U. Choose the category and the
two units with the buttons or the keyboard (Ctrl+K, Ctrl+F, Ctrl+T, then the
arrows and Enter); ⇄ or Ctrl+I swaps them. Each category remembers its units.

The value can be a calculation, such as `12*2.54`. Enter adds the conversion
to the history (`10 km → mi`) and keeps the value on screen.

![Converter from kilometres to miles](assets/screenshots/converter.png)

| Category | Units |
|---|---|
| Length | mm, cm, m, km, in, ft, yd, mi, nmi |
| Mass | mg, g, kg, t, oz, lb, st |
| Volume | mL, L, m³, tsp, tbsp, cup, fl oz, gal US, gal UK (US kitchen measures) |
| Area | cm², m², ha, km², in², ft², ac, mi² |
| Temperature | °C, °F, K |
| Time | ms, s, min, h, d, wk, mo, yr (a year is 365.25 days; a month is 1/12 of it) |
| Speed | m/s, km/h, mph, kn, ft/s |
| Data | bit, B, kB, MB, GB, TB, KiB, MiB, GiB, TiB, Mbit, Gbit |
| Energy | J, kJ, cal, kcal, Wh, kWh, eV, BTU (thermochemical calorie, IT BTU) |
| Power | W, kW, MW, hp (mechanical), cv |
| Pressure | Pa, kPa, MPa, bar, atm, psi, mmHg, inHg |
| Angle | rad, °, grad, rev |
| Currency | about 30 currencies (see below) |

Factors are exact definitions (an inch is exactly 0.0254 m), written as
fractions where needed, so conversions do not drift.

### Exchange rates

Rates are the European Central Bank reference rates, published once per
working day and served by [Frankfurter](https://frankfurter.dev).

- atolcalc goes online only when the currency category comes on screen: once
  per run, and again when you press ↻.
- The last rates are saved with their date and used offline. The bar under the
  units says which rates are in use, or that none could be downloaded.
- Without saved rates, the unit lists are empty; opening one tries to download
  again.

## History and memory

**History** (↺ or Ctrl+H) lists the last 200 calculations, newest first, and
keeps them after the program closes. Click an entry to insert its result at
the cursor; a negative result joins other text in parentheses. The inserted
digits stand for the full value: inserting `0.142857142857` from `1/7` and
multiplying by 7 gives exactly `1`. "Clear history" erases the list.

- Programmer entries are written in decimal, marked `DEC:`. In programmer mode,
  an entry that is not a whole number fitting the word inserts nothing.
- The same calculation twice in a row is kept once.
- Several open windows share the history without losing entries.

**Memory** is in the scientific keys: **M+** adds the value of the expression
to the memory, **M−** subtracts it, **MR** inserts the memory (again with its
full value), **MC** clears it. The memory lasts until the program closes.

## Settings

Open them with the settings button or Ctrl+,.

![Settings in the light theme](assets/screenshots/settings-light.png)

| Setting | Choices |
|---|---|
| Angle unit | DEG, RAD, GRAD (also on the scientific keys) |
| Significant digits | 1 to 50 |
| Notation | Automatic, or e-notation for every result |
| Theme | Automatic, Light, Dark |

**Keyboard shortcuts**, at the bottom, lists every key.

The language follows the system: Portuguese when the first of `LC_ALL`,
`LC_MESSAGES` and `LANG` that is set starts with `pt`, English otherwise. In
Portuguese the decimal key and results use a comma. Both `,` and `.` are always
accepted when typing.

### Theme

With the theme on **Automatic**, atolcalc takes its colours from the Atol
palette at `~/.cache/matugen/colors.json`, and uses its own dark theme when that
file is missing. Any shell can provide that file; it is JSON with `#RRGGBB`
colours:

```json
{
  "surfaces": { "background": "#121010", "surface": "#1A1614", "surface_container": "#221D1B" },
  "text": { "foreground": "#F2ECE8", "foreground_muted": "#A89F9A", "on_accent": "#2A140A" },
  "accents": { "primary": "#91D5AD" },
  "semantic_ansi": { "red": "#F2766B" }
}
```

The palette is read when the program starts and when the theme is set back
to Automatic.

## Keyboard shortcuts

| Key | Action |
|---|---|
| Enter | calculate |
| Esc | close the open list, panel or scientific keys; with none open, clear the expression |
| Ctrl+C | copy the result (or the selected text) |
| Ctrl+V | paste |
| Ctrl+E | scientific keys |
| Ctrl+P | programmer mode |
| Ctrl+U | converter |
| Ctrl+H | history |
| Ctrl+, | settings |
| Ctrl+K | converter: choose the category |
| Ctrl+F, Ctrl+T | converter: choose the unit to convert from, to |
| ↑ ↓, Enter | move in an open list and choose |
| Ctrl+I | converter: swap the units |

![The list of shortcuts in the settings](assets/screenshots/shortcuts-light.png)

## Files and privacy

atolcalc follows the XDG directories:

| File | Content |
|---|---|
| `~/.config/atolcalc/config.toml` | settings, the last mode and the converter units |
| `~/.local/share/atolcalc/history.json` | the history |
| `~/.local/share/atolcalc/rates.json` | the last exchange rates and their date |
| `~/.local/share/atolcalc/history.lock` | lets several windows take turns writing |

A file that cannot be parsed is kept as `.bak` (then `.bak.1`, `.bak.2`…)
and a new one is started. A file that cannot be read, for example because of
its permissions, is left untouched and not written over. In the settings
file, a value that makes no sense is ignored and the other settings are kept.

The settings file can be edited by hand while atolcalc is closed:

```toml
angle = "degrees"      # degrees, radians or gradians
digits = 12            # 1 to 50
scientific = false     # e-notation for every result
theme = "auto"         # auto, light or dark
mode = "scientific"    # scientific, programmer or converter: opened at start
category = "length"    # converter category, or "currency"
base = 10              # programmer: 2, 8, 10 or 16
word_bits = 64         # programmer: 8, 16, 32 or 64
signed = true

[pairs]                # converter units, per category
length = ["km", "mi"]
```

The only network access is the download of exchange rates described above.
The request is a plain `GET https://api.frankfurter.dev/v1/latest` with the
user agent `atolcalc`, and carries nothing about you. Input is never run as
code.

## Troubleshooting

- **atolcalc exits at once with a platform error.** It needs a Wayland
  session; X11 alone is not supported. Check that `WAYLAND_DISPLAY` is set and
  that OpenGL drivers are installed.
- **The build fails looking for `fontconfig` or `xkbcommon`.** Install the
  development packages listed under [Install](#install).
- **"atolcalc: command not found".** Add `~/.cargo/bin` to your `PATH`.
- **Currencies stay empty.** The first download needs a connection; press ↻
  once online. Messages about files and downloads are printed on the terminal
  when atolcalc is started from one.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).

The settings icon is "settings" from
[Codicons](https://github.com/microsoft/vscode-codicons) by Microsoft,
licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
