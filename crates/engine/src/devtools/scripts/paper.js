// Runs in the page itself. Chromium's own printing cannot be kept from opening windows on Linux,
// so `print()` only raises a signal, under a name pages do not know, that the agent hears.
((signal) => {
  "use strict";
  // Bound, a function reads as native code, and nothing can be learnt from it.
  const give = (view, name, action) => {
    const value = Object.defineProperty(action.bind(undefined), "name", { value: name, configurable: true });
    Object.defineProperty(view, name, { value, writable: true, enumerable: true, configurable: true });
  };
  const equip = (view) => {
    const { Event: Signal, EventTarget: { prototype } } = view;
    const raise = prototype.dispatchEvent.bind(view);
    const listen = prototype.addEventListener.bind(view);
    const ask = () => {
      // The agent answers by cancelling the event. If it is not there yet, it says when it is.
      if (raise(new Signal(signal, { cancelable: true }))) listen(`${signal}!`, ask, { once: true });
    };
    give(view, "print", () => {
      // A page still loading is printed once it is complete, as sites expect.
      if (view.document.readyState === "complete") ask();
      else listen("load", ask, { once: true });
    });
  };
  equip(window);

  // An empty window is often written, printed and closed in one go, before this script gets there.
  const open = window.open.bind(window);
  give(window, "open", (...wanted) => {
    const opened = open(...wanted);
    try {
      if (opened) equip(opened);
    } catch { /* It belongs to another site, and has its own script. */ }
    return opened;
  });
})
