// Applies the tweaks of the user to the sites they were made for, in a world of their own.
(function start(tweaks) {
  "use strict";
  let host = "";
  try {
    // Frames without an address of their own share the origin of their parent.
    host = new URL(self.origin).hostname;
  } catch {
    return;
  }
  const concerns = (tweak) => host === tweak.host || host.endsWith(`.${tweak.host}`);
  const mine = tweaks.filter((tweak) => tweak.host && concerns(tweak));

  // A window opened by a page, or a frame touched early by a script, keeps its globals when it
  // leaves its first, empty document.
  if (globalThis.tweakState?.document !== document) {
    globalThis.tweakState = { document, sheet: null, ran: new Set() };
  }
  const state = globalThis.tweakState;
  state.tweaks = tweaks;
  const moved = () => state.document !== document;
  const css = mine.map((tweak) => tweak.css).filter(Boolean);
  if (css.length > 0 || state.sheet) {
    state.sheet ??= new CSSStyleSheet();
    state.sheet.replaceSync(css.join("\n"));
    const adopt = () => {
      if (moved() || document.adoptedStyleSheets.includes(state.sheet)) return;
      document.adoptedStyleSheets = [...document.adoptedStyleSheets, state.sheet];
    };
    adopt();
    // Some pages set the list themselves while they start.
    for (const type of ["DOMContentLoaded", "load"]) addEventListener(type, adopt, { once: true });
  }

  const again = () => {
    if (moved()) start(state.tweaks);
  };
  addEventListener("DOMContentLoaded", again, { once: true });

  const run = (script) => {
    try {
      // Compiled apart, so that no script can close the test on the host above and run elsewhere.
      new Function(script)();
    } catch (error) {
      console.error("Tweak:", error);
    }
  };
  // Tweaks act on elements, so their scripts wait for the document to be complete. Each runs once
  // per document, however many times the list of tweaks changes.
  for (const { script } of mine) {
    if (!script || state.ran.has(script)) continue;
    state.ran.add(script);
    if (document.readyState !== "loading") run(script);
    else addEventListener("DOMContentLoaded", () => run(script), { once: true });
  }
})
