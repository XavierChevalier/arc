// Part of the agent: keeps the page on its site. A link that leads out of it is handed over
// instead of being followed.
//
// This is done here, where links are, because further on nothing tells a link from a script that
// changes the address after a click.
({ send, on }) => {
  let site = null;
  const isHome = (host) => host === site || host.endsWith(`.${site}`);
  const isKept = () => {
    // A frame may send the whole page away, whose address it does not know in full.
    try { return isHome(self === top ? location.hostname : new URL([...location.ancestorOrigins].at(-1)).hostname); }
    catch { return false; }
  };

  // Who signs in elsewhere comes back to the page that was left, which has to be this one. These
  // are the parameters of OAuth, OpenID, SAML and WS-Federation.
  const ROUND_TRIPS = ["client_id", "redirect_uri", "openid.return_to", "SAMLRequest", "wtrealm"];
  // More would not fit in a message.
  const LONGEST = 65536;
  const leaves = ({ href, protocol, hostname, search }) => {
    if (!/^https?:$/.test(protocol) || href.length > LONGEST || isHome(hostname)) return false;
    const parameters = new URLSearchParams(search);
    return !ROUND_TRIPS.some((name) => parameters.has(name));
  };
  // Whether the link opens in the place of the page, or in a new one that owes it nothing.
  const concernsPage = (link) => {
    const base = document.querySelector("base[target]")?.target;
    const target = (link.target || base || "_self").toLowerCase();
    if (target === "_top") return true;
    if (target === "_parent") return parent === top;
    return self === top && (target === "_self" || (target === "_blank" && !link.relList.contains("opener")));
  };
  const isPlain = ({ isTrusted, button, ctrlKey, metaKey, shiftKey, altKey }) =>
    isTrusted && button === 0 && !(ctrlKey || metaKey || shiftKey || altKey);
  const isLink = (node) =>
    (node instanceof HTMLAnchorElement || node instanceof HTMLAreaElement) && node.href;

  on("click", (event) => {
    if (site === null || !isPlain(event) || !isKept()) return;
    const path = event.composedPath();
    const link = path.find(isLink);
    if (!link) return;
    // The page has the first word: the decision comes after its own listeners, at the last place
    // the event goes through. That is the window, unless a listener stops it on the way.
    const decide = () => {
      const isLast = event.cancelBubble || event.currentTarget === self;
      if (!isLast || event.defaultPrevented) return;
      // Clicking on a link that is being written only places the cursor.
      if (link.isContentEditable || link.hasAttribute("download")) return;
      if (!concernsPage(link) || !leaves(link)) return;
      event.preventDefault();
      send({ kind: "departure", url: link.href });
    };
    for (const node of path) node.addEventListener("click", decide);
    setTimeout(() => {
      for (const node of path) node.removeEventListener("click", decide);
    });
  });

  return { keepOnSite: (name) => { site = name || null; } };
}
