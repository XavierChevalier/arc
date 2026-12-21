# 3. A small UI toolkit of our own

**Status:** accepted

**Context.** The interface needs springs, transitions between layouts, frosted glass over live
pages, drag and drop across zones, and precise typography. Existing Rust toolkits either own the
frame loop and the GPU device, or do not animate layout changes.

**Decision.** Build a declarative toolkit on proven parts: `taffy` for layout, `cosmic-text` for
text, `accesskit` for accessibility. It outputs a `Scene`, a plain list of drawing commands.

**Consequences.**
- Views are tested through the accessibility tree and pictures are tested by comparing images.
- We maintain text fields and scrolling ourselves.
