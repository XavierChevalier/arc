# Architecture

```
          events                         state
 winit ──────────►  application::Core  ─────────►  views ──► ui ──► Scene ──► render ──► wgpu
 CEF   ──────────►  (state machine)                                             ▲
                         │ effects                                              │ page pictures
                         ▼                                                      │
                  ports: engine, storage, platform  ───────────────────────────┘
```

- **domain** holds the rules as values and functions. The `Workspace` aggregate owns profiles,
  spaces, tabs, folders, splits and the archive, and guarantees their invariants.
- **application** is a state machine. `Core::handle(event) -> effects` never performs an effect.
  Each feature owns its commands and its slice of state, and only changes that state: `reconcile`
  then compares it with what the engine and the windows were last told, `persist` with what was
  saved, and they ask for the difference.
- **ui** is a generic toolkit: element tree → layout → scene, plus input, animation and
  accessibility. It does not know it is used by a browser.
- **views** maps the state to element trees. Interactions produce `Command`s.
- **render** draws a `Scene` with wgpu, to a window or to a buffer for golden-image tests.
- **engine**, **storage**, **platform** implement the ports.
- **testkit** serves tests only: a browser in memory, golden images, a local web server.
- **apps/solstice** wires everything and runs the event loop.

`cargo xtask architecture` checks these arrows, and that `domain`, `application`, `ui` and `views`
use neither a library nor a function that would bring them a clock, a file, the environment, chance
or an order that changes. It also keeps `unsafe` in `engine` and `platform`, and files short.

## The program

`apps/solstice` is a library with a thin `main`, so that tests run the same loop as users.

- **launch** goes from the command line to the loop. Chromium starts the program again for its other
  processes: `run_subprocess_if_needed` comes first. Then the lock on the data (a second launch
  gives its addresses to the first one and leaves; it waits for its turn when the first one is
  already ending), the documents (a damaged one is kept aside and its last good copy used), Chromium,
  and the event loop. What prevents a launch is said in a window of the desktop, and written in
  `refused-launch.txt` next to the data. What was lost without preventing it, such as a history that
  does not open, is told by the core once there is a window.
- **shell** is the loop. It gives events to the core, performs effects in order, routes input and
  draws windows. It reaches clocks, windows and system services through the `Host` trait.
- **desktop** is the host of users: winit windows, one surface and one toolkit per window, one
  graphics device for all. **headless** is the host of tests: windows in memory, input injected.
- **workers** own what is slow, each on its thread: history, passwords, files. **pictures** decodes
  icons and images, which are untrusted, within limits of size and memory. **filters** compiles the
  lists of trackers. They answer with messages that wake the loop up.

A turn: collect what the system and the threads said, let Chromium work if it asked for it, run the
core, perform the effects, and ask the display for a frame of each window that shows something new.
At the next refresh the view is built, painted and presented. Nothing is drawn while idle, and
nothing at all for a window nobody sees: its pages are told that they are hidden.

Chromium does not announce everything it has to do. It is also called every 33 ms while something
happens to its pages, and every second the rest of the time. On Linux it leaves what the desktop
says, for the clipboard for instance, to the main loop of GLib: a thread of the engine sleeps on
what that loop listens to, and wakes ours up.

On Linux, Chromium is always told which display server to use, and it is the one of X11, through
Xwayland in a Wayland session. Wayland gives the clipboard to the window that has the keyboard, and
pages have no window. `platform` carries what they copy and paste between X11 and the desktop
(`linux/page_clipboard`). Our own windows are those of winit, on Wayland where there is one. What
winit leaves out there, dropped files and windows that come to the front, is asked for on its own
connection (`linux/wayland`), and read at each turn of the loop. A desktop only lets a window come
to the front with a token that the click gave: it goes with the addresses of a second launch, and
with a click on a notification, and the next window that opens or comes forward uses it.

Chromium paints a page at most as often as the fastest screen shows pictures, and a window is not
drawn twice for one picture of its screen.

Pages are painted by Chromium into pictures, copied to textures by damaged areas, and composed with
the interface. A drop-down of a page is a second picture right above its page. Textures of pages out
of sight are kept for the last eight, and leave with their page. What a picture costs, and why
textures are not shared with Chromium, is in `docs/adr/0004-copied-pictures.md`. When the graphics device is lost,
everything is uploaded and drawn again.

Input: a shortcut first (unless the settings are recording one), then the toolkit, then the page
that has the keyboard. Pointer and wheel events of a page go straight to Chromium, without waiting
for the core or for a frame. Moves are grouped: only the last position before a turn counts. Escape
that nobody wanted becomes `Command::Dismiss`.

A window held by an empty area follows the pointer only once it has moved a little: the system takes
the pointer from then on, and would keep the second press of a double click.

Each window describes itself to assistive technologies through AccessKit, only while one listens.
They may ask before the first frame. Chromium then describes the content of pages too:
`engine::access` puts the documents of a page together, frames included, and tells what changed;
the shell hangs each page under the element that shows it. What is asked of a node of a page goes
back through the developer tools. The consumers of AccessKit stop the program when a node is missing
or has two parents, whatever Chromium said: property tests feed them.

F6 takes the keyboard from one part of a window to the next (`shell::areas`), and the Tab key goes
out of a page at its ends.

The program ends when the core says so, or when the system asks (`SIGTERM`, the end of the session):
documents are flushed, threads finish their jobs, and Chromium closes its pages.
The core only says so once every page agreed: those with something to lose are asked first
(`windows::leaving`), the one on screen before the others, and staying on one of them keeps the
browser open. A page that agrees is gone at once, and loads again when it is shown. The system does
not wait: a signal ends the program without asking anything.
Chromium listens to these signals too and would end the program its own way, so
`TerminationWatcher` takes its place once it has started.

### Testing the program

- `tests/shell`: the loop with a pretend engine and a clock moved by hand.
- `tests/end_to_end`: the loop with a real Chromium and pages served on this machine. Scenarios use
  the interface by role and name, through the accessibility tree. Each launch is a process of its
  own, because Chromium starts once per process. `cargo test -p solstice --test end_to_end -- word`
  runs the scenarios whose name contains `word`; a failure leaves a picture of the window.
- `tests/program`: the real binary on a display in memory (needs `Xvfb`).

Decisions are recorded in `docs/adr`.
