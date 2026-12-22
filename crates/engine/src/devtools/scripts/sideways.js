// Part of the agent: tells whether the page has a use for a wheel that goes sideways. When it has
// none, the browser may turn back or forward instead.
({ send, on }) => {
  // The window takes these from the document or from its body.
  const styles = (element, isPage) =>
    [element, ...(isPage && document.body ? [document.body] : [])].map((node) => getComputedStyle(node));
  const uses = (element, by) => {
    const isPage = element === document.scrollingElement;
    const found = styles(element, isPage);
    const some = (name, pattern) => found.some((style) => pattern.test(style[name]));
    const scrolls = isPage ? !some("overflowX", /hidden|clip/) : some("overflowX", /auto|scroll/);
    // A page made of a grid or of a map asks this way not to be left by accident.
    if ((isPage || scrolls) && some("overscrollBehaviorX", /contain|none/)) return true;
    if (!scrolls) return false;
    // From right to left, places are counted down from 0.
    const room = element.scrollWidth - element.clientWidth;
    const at = element.scrollLeft + (found[0].direction === "rtl" ? room : 0);
    return by < 0 ? at > 1 : at < room - 1;
  };

  // Chromium scrolls without waiting for scripts: when those of a busy page hear of the wheel, what
  // it moved may have reached its end already. Hearing of the scroll comes after the wheel.
  const places = new WeakMap();
  on("scroll", (event) => {
    const [target] = event.composedPath();
    const element = target === document ? document.scrollingElement : target;
    if (element) places.set(element, element.scrollLeft);
  }, true);
  const moved = (element, by) => (element.scrollLeft - (places.get(element) ?? 0)) * by > 0;

  // Listening passively: the page scrolls without waiting for us.
  on("wheel", (event) => {
    const { deltaX, deltaY, ctrlKey, isTrusted } = event;
    if (!isTrusted || ctrlKey || Math.abs(deltaX) <= Math.abs(deltaY)) return;
    const path = event.composedPath().filter((node) => node instanceof Element);
    const used = path.some((element) => uses(element, deltaX) || moved(element, deltaX));
    // Listeners of the page come after this one, and may take the movement for themselves.
    setTimeout(() => send({ kind: "sideways", used: used || event.defaultPrevented }));
  }, true);

  return {};
}
