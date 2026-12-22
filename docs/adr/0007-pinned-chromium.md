# 7. One exact version of Chromium

**Status:** accepted

**Context.** The `cef` bindings describe one version of a C interface that changes at each release,
and `cef-dll-sys` chooses which Chromium is downloaded. Cargo would normally accept any later one.
Besides, a page is shown right only because of details no interface promises: messages of the
developer tools, names of preferences, switches.

**Decision.** `cef` and `cef-dll-sys` are pinned with `=`, to the same version. Changing it is a
change of its own, made by hand: read what CEF announces, change both, run the checks of
`crates/engine/tests/browser` and the scenarios of `apps/solstice`, look at the warnings
"a preference could not be set".

**Consequences.**
- The same commit always gives the same browser.
- Security fixes wait for us: Chromium publishes some about every week, and nothing updates itself.
  Somebody has to watch its releases once the browser is given to others.
