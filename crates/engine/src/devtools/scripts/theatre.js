// Part of the agent: gives the whole page to its main video, or to the frame that holds it.
//
// The element goes to the top layer, above everything, where the boxes, transforms and layers it
// lives in have no hold on it. The page keeps its own styles underneath: letting the element go
// is enough to have it back as it was.
({ mainVideo, on }, name) => {
  const css = `
    @layer ${name} {
      :root { scrollbar-width: none !important; }
      [popover="${name}"] {
        all: initial !important;
        display: block !important;
        position: fixed !important;
        inset: 0 !important;
        width: 100% !important;
        height: 100% !important;
        object-fit: contain !important;
        background: black !important;
      }
      [popover="${name}"]::backdrop { background: black !important; }
      [popover="${name}"]::-webkit-media-controls { display: none !important; }
    }`;

  // Gives the element to show, which is not the same one all along.
  let choose = null;
  let shown = null;

  const scroll = (event) => event.preventDefault();
  const adopt = ({ roots, sheet }) => {
    for (const root of roots) {
      const sheets = root.adoptedStyleSheets;
      if (!sheets.includes(sheet)) root.adoptedStyleSheets = [...sheets, sheet];
    }
  };
  const lift = ({ element }) => {
    if (element.getAttribute("popover") !== name) element.setAttribute("popover", name);
    // Refused while the element is on the whole screen by itself, where it needs no help.
    try { if (!element.matches(":popover-open")) element.showPopover(); } catch {}
  };

  const show = (element) => {
    const sheet = new CSSStyleSheet();
    sheet.replaceSync(css);
    const roots = new Set([document, element.getRootNode()]);
    shown = { element, before: element.getAttribute("popover"), roots, sheet };
    // Pages move their player, or make another, when their size changes.
    shown.watcher = new MutationObserver(arrange);
    for (const root of roots) {
      shown.watcher.observe(root, { childList: true, subtree: true, attributes: true, attributeFilter: ["popover"] });
    }
    // The page underneath must be found where it was left.
    addEventListener("wheel", scroll, { capture: true, passive: false });
  };
  const hide = () => {
    const { element, before, roots, sheet, watcher } = shown;
    shown = null;
    watcher.disconnect();
    removeEventListener("wheel", scroll, { capture: true });
    if (element.matches(":popover-open")) element.hidePopover();
    if (before === null) element.removeAttribute("popover");
    else element.setAttribute("popover", before);
    for (const root of roots) {
      root.adoptedStyleSheets = root.adoptedStyleSheets.filter((it) => it !== sheet);
    }
  };
  const arrange = () => {
    const wanted = choose?.();
    const element = wanted?.isConnected ? wanted : null;
    const settled = shown?.element === element && [...shown.roots].includes(element.getRootNode());
    if (shown && !settled) hide();
    if (!element) return;
    if (!shown) show(element);
    adopt(shown);
    lift(shown);
  };
  on("playing loadedmetadata emptied", arrange);

  // Both tell whether what they show already has the whole page, or only a frame of it.
  const give = (choice) => {
    choose = choice;
    arrange();
    return self === top;
  };
  return {
    isolate: () => give(mainVideo),
    enlarge: (frame) => give(() => frame),
    release: () => {
      choose = null;
      arrange();
    },
  };
}
