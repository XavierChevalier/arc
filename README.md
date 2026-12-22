# Solstice

A web browser for macOS and Linux whose tabs live in a sidebar. Pages are drawn by Chromium; the
rest is written in Rust and drawn on the GPU.

It is young: version 0.1, not released, and so far only tried on Linux.

## What it does

- **Spaces**, each with its colours, its pinned tabs and its tabs of the day, and **profiles** that
  keep cookies, passwords and favourites apart.
- **Folders**, live folders fed by RSS or Atom, favourites, and an archive for the tabs you leave
  behind.
- **Split views** of two to four pages, previews of links, mini windows, private windows, a
  floating video player.
- A **command bar** for addresses, searches, open tabs and every action. Shortcuts can be changed.
- **Boards** to draw on, captures of an area or of a whole page.
- **Tweaks**: your own colours, fonts, styles and scripts for a site, or parts of it hidden.
- Downloads, history, find in page, zoom, printing and PDF, permissions for each site, rules that
  say where links open.
- A password manager, encrypted with a key kept in the keychain of the system.
- Import from the browsers installed on the computer.
- English and French, light and dark, reduced motion, screen readers.

## Build

You need `rustup`, which fetches the version of Rust in `rust-toolchain.toml`, CMake and Ninja. On Debian or Ubuntu:

    sudo apt install cmake ninja-build pkg-config libgtk-3-dev libdbus-1-dev libxkbcommon-dev \
      libxkbcommon-x11-dev libwayland-dev libx11-xcb-dev libnss3 mesa-vulkan-drivers

The first build downloads Chromium: 340 MB on Linux, 140 MB on macOS. Set `CEF_PATH` to a directory
to keep it there and share it between copies of the repository.

    cargo run                 # Linux
    cargo xtask bundle        # macOS, then open dist/macos/Solstice.app

`--directory <dir>` keeps everything in one place, which is handy to try something without touching
your data.

## Test

    cargo test --workspace
    cargo clippy --workspace --all-targets -- -D warnings
    cargo xtask architecture
    cargo deny check

On Linux, `xvfb-run -a -s "-screen 0 1440x900x24"` in front of the tests runs them without a screen;
the few that need one are skipped otherwise. Those that make sure Chromium opens no window of its own
also need `xdotool`, and say so when it is missing. `CONTEXT.md` gives the vocabulary,
`docs/architecture.md` the structure, `docs/design.md` the looks, `docs/adr` the decisions.

## Measure

    cargo xtask bench --against /usr/bin/chromium

opens the same pages in this browser and in another one, and compares how long they take, how
regularly they draw and what they use. `docs/performance.md` holds results and says how to read them.

## Package

    cargo xtask bundle --release

writes in `dist` an archive, a Debian package and the directory of an AppImage on Linux, an
application and a disk image on macOS. `docs/packaging.md` explains the details, among them the
sandbox on Ubuntu and signatures on macOS.

## Privacy

There is no account and no telemetry. Chromium's own services (sync, component updates, field
trials, crash reports, network time) are turned off, and a test checks that the engine contacts
nobody while it runs.

Besides the pages you open, the browser contacts:

- the default search engine, with what you type in the command bar, to suggest searches. This can be
  turned off. What looks like an address, a path or a secret is not sent, nor anything typed in a
  private window;
- `easylist.to`, every few days, for the lists of trackers to block;
- the sites themselves for their icons, and for the feeds of your live folders.

Trackers and third-party cookies are blocked, HTTPS is tried first, and the Global Privacy Control
signal is sent. Each of these can be turned off.

## Limits

- No browser extensions: Chromium does not offer them in the mode that lets us draw pages.
- No Google sync.
- No warning about dangerous sites: Safe Browsing asks Google about what you open, and is off.
- No Widevine: films of most paying services do not play.
- No automatic updates: a security fix of Chromium reaches you when you install a new version.
- No Windows version.
- On Wayland, pages reach the clipboard through Xwayland, which nearly every desktop has. Without it
  what pages copy stays in pages. The same goes for a desktop that neither shares the clipboard with
  Xwayland at all times, as GNOME does, nor speaks the protocol of clipboard managers, as KDE Plasma,
  Sway and Hyprland do.

## Licences

The project has no licence yet, so nobody has been given the right to copy or change it.

Chromium and the Chromium Embedded Framework are under BSD licences, the Geist fonts under the SIL
Open Font License, and the libraries under licences that `deny.toml` lists. The packages carry all
their texts; `cargo xtask licences` writes those of the libraries.
