// Part of the agent: Chromium hides every scroll bar while it takes a picture, sometimes a little
// after its answer. It then allows them again without looking at the page, where they would only
// return at its next change.
() => {
  const PACE = 25;
  const TURNS = 20;
  const STYLE = {
    all: "initial",
    position: "fixed",
    visibility: "hidden",
    width: "99px",
    height: "99px",
    overflow: "scroll",
  };
  // It loses its bar when the page loses its own.
  let witness;

  const hasBar = () => witness.offsetWidth > witness.clientWidth;
  const leave = () => {
    witness?.remove();
    witness = undefined;
  };
  const layOut = () => {
    const sheet = new CSSStyleSheet();
    sheet.replaceSync("* { scrollbar-width: none !important }");
    const present = document.adoptedStyleSheets;
    document.adoptedStyleSheets = [...present, sheet];
    witness.offsetWidth;
    document.adoptedStyleSheets = present;
  };
  const watch = (box, turns) => {
    // Another picture has begun, with a witness of its own.
    if (box !== witness) return;
    if (turns === 0) return leave();
    if (!hasBar()) layOut();
    setTimeout(watch, PACE, box, turns - 1);
  };

  return {
    noteBars: () => {
      leave();
      if (!document.documentElement) return;
      witness = document.createElement("div");
      for (const [name, value] of Object.entries(STYLE)) witness.style.setProperty(name, value, "important");
      document.documentElement.append(witness);
      // Some lie over the content and take no place.
      if (!hasBar()) leave();
    },
    showBars: () => witness && watch(witness, TURNS),
  };
}
