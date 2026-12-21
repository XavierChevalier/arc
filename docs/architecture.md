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
  Each feature owns its commands and its slice of state.
- **ui** is a generic toolkit: element tree → layout → scene, plus input, animation and
  accessibility. It does not know it is used by a browser.
- **views** maps the state to element trees. Interactions produce `Command`s.
- **render** draws a `Scene` with wgpu, to a window or to a buffer for golden-image tests.
- **engine**, **storage**, **platform** implement the ports.
- **apps/solstice** wires everything and runs the event loop.

The frame loop: collect events, let Chromium work, run the core, perform effects, and if something
visible changed, build the view, paint the scene and present it. Nothing is drawn while idle.

Decisions are recorded in `docs/adr`.
