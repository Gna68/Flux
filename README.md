<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/logo-white.png">
    <img src="docs/images/logo.png" alt="Flux" width="460">
  </picture>
</p>

<p align="center">
  A modern, lightweight, keyboard-first terminal file manager for Linux, written in Rust.
</p>

<p align="center">
  <a href="README.md"><b>English</b></a> ·
  <a href="README.id.md">Bahasa Indonesia</a>
</p>

<p align="center">
  <img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-blue">
  <img alt="Rust 1.85+" src="https://img.shields.io/badge/rust-1.85%2B-orange">
  <img alt="Platform: Linux" src="https://img.shields.io/badge/platform-linux-lightgrey">
</p>

---

## Demo

<p align="center">
  <a href="docs/videos/demo.mp4">
    <img src="docs/images/screenshot-main.png" width="860" alt="Flux demo: click to play the video">
  </a>
</p>
<p align="center"><em>Click the screenshot to play the demo video.</em></p>

<p align="center">
  <img src="docs/images/screenshot-image-preview.png" width="860" alt="Flux previewing an image inside the terminal">
</p>

## Features

- **Three columns**: parent directory, current directory and a live preview. The layout adapts to
  the terminal: below 100 columns the parent column is hidden, below 60 the preview is hidden, and
  below 40x8 a short "terminal too small" notice replaces a broken layout.
- **Syntax-highlighted code preview** for Rust, Python, JavaScript/TypeScript, PHP (including
  Blade), HTML/XML, CSS, JSON, TOML/INI/.env, YAML, Markdown, shell/Dockerfile, C/C++, Go,
  Java/Kotlin/C#, SQL and Lua. Colours come from the active theme.
- **Images inside the terminal**: PNG, JPEG, GIF (first frame), WebP and BMP, with EXIF rotation
  applied. Uses the Kitty, iTerm2 or Sixel protocol when your terminal has one, and coloured
  half-blocks (works in any truecolor terminal) otherwise. Decoding runs on a worker thread.
- **Icons** for files and folders (Nerd Font), coloured per language and file type.
- **Resizable columns**: keyboard (`<` `>` `{` `}`) or drag the column borders with the mouse.
- **Safe file operations**: copy, move, rename, delete, new file, new directory. Nothing is
  overwritten silently, deletion needs confirmation, symlinks are never followed when copying or
  deleting, and the filesystem root and your home directory cannot be deleted.
- **Bulk rename** with a live *old → new* preview. Collisions and invalid names block the
  operation before anything is touched.
- **Live search**: case-insensitive filter with highlighted matches.
- **Git status** markers (`M` `A` `D` `R` `?` `U`) per file, a `•` for directories with changes, and the
  branch name. Queries run on a worker thread, so navigation never waits for Git.
- **Bookmarks** (persisted) and **tabs** (up to 9, each with its own directory, cursor, selection and sort).
- **Open with the default application** (`o`, via `xdg-open`, no shell involved).
- **Three themes**, selectable from the command line: *Modern Minimal*, *Nordic Dark*, *Cyberpunk*.
- Terminal state is restored on exit, on error and on panic.

## Themes

| Modern Minimal | Nordic Dark | Cyberpunk |
|:---:|:---:|:---:|
| <img src="docs/images/theme-modern-minimal.png" alt="Modern Minimal"> | <img src="docs/images/theme-nordic-dark.png" alt="Nordic Dark"> | <img src="docs/images/theme-cyberpunk.png" alt="Cyberpunk"> |
| neutral charcoal, sand accent, plain borders | deep blue, frost accent, rounded borders | violet-black, magenta and cyan, double borders |

## Requirements

- Linux
- A terminal with 24-bit colour (kitty, alacritty, wezterm, foot, GNOME Terminal, Konsole, iTerm2, ...)
- A [Nerd Font](https://www.nerdfonts.com) for the icons (or set `icons = false`)
- Optional: `git` (Git status) and `xdg-open` (the `o` key)
- To build: Rust 1.85 or newer, from <https://rustup.rs>

## Installation

```bash
git clone https://github.com/YOUR-USERNAME/flux.git
cd flux
./install.sh                 # builds and installs to ~/.local/bin/flux
# system-wide: PREFIX=/usr/local sudo -E ./install.sh
```

Or with Cargo only:

```bash
cargo install --path .       # installs to ~/.cargo/bin/flux
```

Make sure the install directory is in your `PATH`.

## Usage

```bash
flux                          # open the current directory with the configured theme
flux "Nordic Dark"            # choose a theme for this session
flux Cyberpunk                # theme names are case-insensitive
flux nordic dark              # quotes are optional
flux --dir ~/projects         # open a specific directory
flux --list-themes            # print the available themes
flux -h                       # everything Flux can do: options, themes, all shortcuts, files
```

An unknown theme prints an error listing the available ones. A theme given on the command line
applies to that session only and never changes your config. Press `T` inside Flux to cycle themes.

## Keyboard shortcuts

Press `?` inside Flux for the same list.

| Key | Action |
|---|---|
| `↑` / `k`, `↓` / `j` | Move cursor |
| `Enter` / `l` / `→` | Open directory (on a file: focus the preview) |
| `Backspace` / `h` / `←` | Go to parent directory |
| `Home` / `g`, `End` / `G` | First / last item |
| `PgUp` / `PgDn` | Move one page |
| `Tab` | Focus the preview and back (scroll it with `↑↓`, `PgUp`, `PgDn`) |
| `Space` | Select item and move down |
| `a` | Select all / none |
| `/` | Search (`Enter` keeps the filter, `Esc` clears it) |
| `Esc` | Clear search, then selection |
| `c` / `m` | Copy / move the selection (or the item under the cursor) to the clipboard |
| `p` | Paste the clipboard into the current directory |
| `r` | Rename the item under the cursor |
| `R` | Bulk rename the selected items |
| `d` / `Delete` | Delete the selection (or item) after confirmation (`y` confirms) |
| `n` / `N` | New file / new directory |
| `o` | Open the item with the default application |
| `.` | Toggle hidden files |
| `s` / `S` | Cycle sort key (name, size, modified) / reverse order |
| `T` | Cycle theme (session only) |
| `i` / `I` | Toggle icons / cycle image protocol (kitty, iterm2, sixel, halfblocks, off) |
| `<` / `>` | Narrow / widen the files column (the preview gets the rest) |
| `{` / `}` | Narrow / widen the parent column |
| `=` | Reset column widths |
| `F5` / `Ctrl+R` | Reload the directory |
| `Ctrl+T` / `Ctrl+W` | New tab / close tab |
| `]` / `[` | Next / previous tab |
| `b` | Open bookmarks (`Enter` go, `a` add current, `d` remove) |
| `B` | Bookmark the current directory |
| `?` | Help |
| `q` / `Ctrl+C` | Quit |
| Mouse | Drag a column border to resize; click selects; the wheel scrolls the list or the preview |

**Copy and move** work in two steps, like a clipboard: press `c` or `m`, go to the destination,
press `p`. Pasting into the folder the items already live in creates `name copy`, `name copy 2`, and
so on. In every other case an existing destination is never replaced: the item is skipped and the
reason is shown.

### Bulk rename

Select files with `Space` (or `a`), press `R`, then fill in the two fields (`Tab` switches between them):

- **Find** non-empty: every literal occurrence in each file name is replaced by **Replace**.
- **Find** empty: **Replace** becomes the whole new name.
- **Replace** understands `{n}` (counter from 1), `{n:3}` (zero-padded), `{name}` (name without
  extension) and `{ext}` (extension without the dot).

Example: Find empty, Replace `photo_{n:3}.{ext}` gives `photo_001.jpg`, `photo_002.jpg`, ...
The dialog shows `old → new` while you type. Colliding or invalid items are marked, and `Enter`
refuses to apply until they are fixed.

## Image preview

Flux picks the method automatically; press `I` to try another one, or set `image_protocol` in the config.

| Method | Used for |
|---|---|
| `kitty` | kitty, Ghostty |
| `iterm2` | WezTerm, iTerm2 |
| `sixel` | foot, xterm, mlterm |
| `halfblocks` | everything else (Alacritty, GNOME Terminal, tmux, ...) |
| `none` | disables image previews |

## Configuration

`~/.config/flux/config.toml` (or `$XDG_CONFIG_HOME/flux/config.toml`; `FLUX_CONFIG_DIR` overrides
the directory). It is created with these defaults when missing:

```toml
[general]
default_theme = "Modern Minimal"   # "Modern Minimal", "Nordic Dark" or "Cyberpunk"
show_hidden = false
opener = "xdg-open"                # program run by the `o` key: <opener> <path>, no shell

[interface]
show_preview = true
show_git_status = true
icons = true                       # Nerd Font icons
mouse = true                       # drag borders, click, wheel (Shift+drag still selects text)
image_protocol = "auto"            # "auto", "kitty", "iterm2", "sixel", "halfblocks" or "none"
```

Missing keys use their defaults. A malformed file, a wrong value type or an unknown value shows a
warning in the status bar and Flux continues with defaults. **Flux never rewrites an existing
config file.** Bookmarks are stored next to it in `bookmarks.toml`.

## Architecture

```text
src/
├── main.rs        terminal setup/restore, panic hook, event loop
├── lib.rs         library crate (used by the binary and the tests)
├── cli.rs         Clap arguments and the -h text
├── config.rs      config.toml and bookmarks.toml
├── app.rs         application state and operations (no rendering)
├── input.rs       keyboard and mouse handling; single source of the help table
├── icons.rs       Nerd Font icon table
├── opener.rs      detached xdg-open launcher (no shell)
├── media/         image decoding; half-block, Kitty, iTerm2 and Sixel encoders
├── theme/         theme struct plus one file per theme
├── filesystem/    navigation, operations, preview, syntax highlighting, search, bulk rename
├── git/           git status via the git CLI on a worker thread
└── ui/            layout, panels, dialogs, header/status/footer, text helpers
tests/             filesystem, app (key-driven), UI rendering, images, themes, config, git
docs/              images and videos used by this README
```

Rendering is a pure function of the application state, filesystem logic never touches the UI, and
themes contain colours only: adding a theme means one new file in `src/theme/` plus one line in
`Theme::all()`.

## Performance

Measured on the release build in a pseudo-terminal with a 300-file directory: idle CPU use was
0.000 s over 6 s (also with an image on screen) and resident memory about 4–5 MB. The event loop
blocks on input and only wakes for input, resizes, pending Git queries or image decoding, and
expiring status messages. Directories are scanned once per navigation, previews are cached and
capped at 64 KiB, and only the visible rows of the file list are built. These figures come from one
machine; measure on yours if it matters.

## Known limitations

- Timestamps are shown in UTC (the standard library has no time-zone support).
- Deletion is permanent; there is no trash integration.
- Bulk rename refuses chains and swaps (renaming `a` to the current name of another selected file).
- Search filters by name in the current directory only (no recursive search).
- Syntax highlighting is a lightweight line-based tokenizer, not a full parser, so exotic
  constructs (nested templates, heredocs) can be mis-coloured.
- Images: SVG, AVIF, HEIC and TIFF are not decoded; animated GIFs show the first frame; files over
  100 MiB are not previewed. Inside tmux images fall back to half-blocks.
- With mouse support on, the terminal's own text selection needs Shift held down
  (`mouse = false` disables it). Column widths are per session and not saved.
- There is no built-in editor launcher.

## Troubleshooting

- **Colours look wrong or washed out**: your terminal or multiplexer is not advertising truecolor.
  Try `export COLORTERM=truecolor`; in tmux add `set -ga terminal-overrides ",*256col*:Tc"`.
- **Empty boxes instead of icons**: use a Nerd Font in your terminal, or turn icons off with `i` / `icons = false`.
- **Images look blocky or do not appear**: Flux guessed your terminal wrongly. Press `I` to cycle
  kitty / iterm2 / sixel / halfblocks / off, then put the one that works in `image_protocol`.
- **An image stays on screen after leaving it** (rare, Sixel/iTerm2 terminals): press `F5`.
- **Git markers missing**: check `git --version`, that the directory is inside a repository, and
  that `show_git_status` is `true`.
- **"Terminal too small"**: enlarge the window to at least 40x8.
- **Warning about the config in the status bar**: Flux is using defaults; fix the file named in the
  message. It is never modified automatically.
- **Terminal left in a strange state** after `SIGKILL`: run `reset`. Normal exit, errors and panics
  restore the terminal automatically.

## Development

```bash
cargo fmt --check
cargo clippy --all-targets --all-features
cargo test
cargo build --release
```

The test suite uses temporary directories for every filesystem test and renders the real UI into an
in-memory terminal. The Git integration test is skipped when `git` is not installed.

### Adding your own screenshots and video

Put screenshots in [`docs/images/`](docs/images) and videos in [`docs/videos/`](docs/videos),
using the file names listed in the README of each folder, and this README picks them up.

## License

MIT, see [LICENSE](LICENSE).
