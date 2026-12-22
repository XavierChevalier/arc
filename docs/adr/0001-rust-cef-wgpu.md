# 1. Rust, CEF off-screen rendering and wgpu

**Status:** accepted

**Context.** The browser must run Chromium, on macOS and Linux, in Rust, with an interface where
pages take part in animations: rounded cards, previews, splits, swipes between spaces.

**Decision.** Embed Chromium through CEF in off-screen mode. Each page is painted into a buffer,
uploaded as a texture and composed by our wgpu renderer. The interface is drawn by the same
renderer.

**Alternatives.**
- *Fork Chromium*: full control, but a build of several hours on machines we do not have, and a
  permanent rebase burden.
- *CEF windowed mode with native child windows*: no blending between pages and interface, so no
  overlay, rounded corner or transition that crosses a page.
- *System WebViews*: WebKit on both platforms, not Chromium.

**Consequences.**
- One compositor: any effect can apply to a page.
- Input, cursor, drag and drop, IME and pop-ups must be forwarded by us.
- Copying frames costs memory bandwidth; shared textures can replace copies behind `FrameSink`.
- Chrome extensions, Google sync and Widevine DRM are not available in this mode.
