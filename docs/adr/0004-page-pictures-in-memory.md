# 4. Pages reach the renderer as pictures in memory

**Status:** accepted

**Context.** Off screen, Chromium can give each frame in two ways: a buffer in memory with the areas
that changed (`OnPaint`), or a texture shared between processes (`OnAcceleratedPaint`): dma-buf on
Linux, IOSurface on macOS. The second avoids a copy, but each system, driver and graphics API needs
import code of its own, `unsafe` all along, and it does not work without a real graphics card.

**Decision.** Use the buffer. The engine lends it for the length of a call through the `FrameSink`
port; the application copies the damaged areas to a texture of its own.

**Consequences.**
- One path for every machine, tests without a graphics card included, and little `unsafe`.
- Moving pages cost memory bandwidth: a full 4K frame is 33 MB. Damaged areas and the pictures kept
  for the last eight pages out of sight only soften it.
- Shared textures would be another method of `FrameSink`. Views and scenes would not change.
