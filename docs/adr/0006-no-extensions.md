# 6. No browser extensions

**Status:** accepted

**Context.** Extensions need the browser layer of Chromium (tabs, toolbar, windows), which CEF only
has in its "Chrome" style, with windows drawn by Chromium. Off screen there is only the other style.
Writing the extension APIs ourselves would mean following hundreds of functions at the pace of
Chromium.

**Decision.** No extensions. What most people install them for is part of the browser: blocking
trackers, passwords, tweaks of sites, captures, dark or light appearance.

**Consequences.**
- Some users cannot come: those who depend on one extension. `README.md` says so.
- No third party reads the pages, and nothing has to be reviewed or updated in the background.
- Request filtering uses `adblock` inside the engine, with public lists.
