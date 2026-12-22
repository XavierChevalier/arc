// Part of the agent: tells what was scrolled. Chromium does not tell assistive technologies before
// something else changes, and they would show things where they no longer are.
({ send, on }) => {
  // Often enough to follow, not at every step of a movement.
  const PACE = 100;
  const moved = new Set();
  // In the order they were told, until they are asked for.
  const told = [];
  const tell = () => {
    for (const place of moved) {
      const box = place === document ? { scrollLeft: scrollX, scrollTop: scrollY } : place;
      const [x, y] = [box.scrollLeft, box.scrollTop].map((length) => Math.round(length * devicePixelRatio));
      told.push(place);
      send({ kind: "scrolled", x, y });
    }
    moved.clear();
  };
  let follows = false;
  return {
    followScrolls: () => {
      if (follows) return;
      follows = true;
      on("scroll", (event) => {
        if (moved.size === 0) setTimeout(tell, PACE);
        moved.add(event.composedPath()[0]);
      });
    },
    scrolled: () => told.shift(),
  };
}
