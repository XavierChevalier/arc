// Runs in every document, in a world of its own: it sees the page, the page does not see it.
// Everything it reports goes through `binding`, a function that exists only in this world.
((binding, printing, theatre, parts) => {
  "use strict";
  if (globalThis.agent) return;

  const send = (message) => globalThis[binding]?.(JSON.stringify(message));
  const handlers = [];
  const listen = () => {
    for (const [type, handler, passive] of handlers) addEventListener(type, handler, { capture: true, passive });
  };
  const on = (types, handler, passive = false) => {
    handlers.push(...types.split(" ").map((type) => [type, handler, passive]));
    listen();
  };
  const target = (event) => event.composedPath()[0];
  const shown = (element) =>
    element.getClientRects().length > 0 &&
    element.checkVisibility({ visibilityProperty: true, opacityProperty: true });

  // --- Style sheets -------------------------------------------------------------------------

  const text = ({ cssRules }) => Array.from(cssRules, (rule) => rule.cssText).join("\n");
  // Constructed sheets are not subject to the content policy of the page and leave its tree
  // untouched. Pages may replace the list, so ours are put back when that happens.
  const sheets = new Map();
  const keepSheets = () => {
    const present = document.adoptedStyleSheets;
    const missing = [...sheets.values()].filter((sheet) => !present.includes(sheet));
    if (missing.length > 0) document.adoptedStyleSheets = [...present, ...missing];
  };
  const style = (name, css) => {
    if (!sheets.has(name)) sheets.set(name, new CSSStyleSheet());
    sheets.get(name).replaceSync(css);
    keepSheets();
  };
  // A sheet only serves the document it was made in.
  const remakeSheets = () => {
    const before = [...sheets].map(([name, sheet]) => [name, text(sheet)]);
    sheets.clear();
    for (const [name, css] of before) style(name, css);
  };

  // --- Cosmetic filters ---------------------------------------------------------------------

  let known = null;
  let hidden = "";
  const collect = (root, names) => {
    const note = (prefix, name, list) => {
      const key = prefix + name;
      if (!name || known.has(key)) return;
      known.add(key);
      list.push(name);
    };
    const read = (element) => {
      if (element.id) note("#", element.id, names.ids);
      for (const name of element.classList) note(".", name, names.classes);
    };
    if (root.nodeType === Node.ELEMENT_NODE) read(root);
    for (const element of root.querySelectorAll?.("[id],[class]") ?? []) read(element);
  };
  const reportNames = (roots) => {
    const names = { kind: "names", classes: [], ids: [] };
    for (const root of roots) collect(root, names);
    while (names.classes.length + names.ids.length > 0) {
      send({ kind: "names", classes: names.classes.splice(0, 500), ids: names.ids.splice(0, 500) });
    }
  };

  // --- Logins -------------------------------------------------------------------------------

  let formFound = false;
  let lastLogin = "";
  const passwords = (root = document) =>
    [...root.querySelectorAll("input[type=password]")].filter((field) => !field.disabled);
  const lookForForm = (also) => {
    const present = passwords().some(shown) || (also?.type === "password" && shown(also));
    if (present && !formFound) send({ kind: "login-form" });
    formFound = present;
  };
  const surroundings = (field) => field.form ?? field.closest("form, dialog, main, section") ?? field.getRootNode();
  const usernameFor = (field) => {
    const fields = [...surroundings(field).querySelectorAll("input")].filter(
      (input) => ["text", "email", "tel", ""].includes(input.type) && !input.disabled,
    );
    const declared = fields.find((input) => /\b(username|email)\b/.test(input.autocomplete));
    const before = fields.filter(
      (input) => input.compareDocumentPosition(field) & Node.DOCUMENT_POSITION_FOLLOWING,
    );
    return declared ?? before.filter(shown).at(-1) ?? before.at(-1);
  };
  // On a page that changes a password the fields are: current, new, new again.
  const chosenPassword = (fields) => {
    const filled = fields.filter((field) => field.value);
    return (
      filled.find((field) => field.autocomplete.includes("new-password")) ??
      (filled.length > 2 ? filled[1] : filled[0])
    );
  };
  const reportLogin = (near) => {
    const around = near instanceof HTMLInputElement ? surroundings(near) : near.closest?.("form");
    let fields = around ? passwords(around) : [];
    if (fields.length === 0) fields = passwords();
    if (near.type === "password" && !fields.includes(near)) fields.push(near);
    const field = chosenPassword(fields);
    if (!field) return;
    const username = usernameFor(field)?.value ?? "";
    const login = JSON.stringify([username, field.value]);
    if (login === lastLogin) return;
    lastLogin = login;
    send({ kind: "login", username, password: field.value });
  };
  const write = (field, value) => {
    field.focus();
    field.value = value;
    for (const type of ["input", "change"]) {
      field.dispatchEvent(new Event(type, { bubbles: true, composed: true }));
    }
  };
  const fill = (username, password) => {
    const field = passwords().find(shown);
    if (!field) return false;
    const name = usernameFor(field);
    if (name && username && !name.readOnly) write(name, username);
    write(field, password);
    return true;
  };

  on("submit", (event) => reportLogin(event.target));
  on("focusin", (event) => {
    if (target(event).type === "password") lookForForm(target(event));
  });

  // --- Media --------------------------------------------------------------------------------

  let current = null;
  let lastMedia = "";
  const sounding = new Set();
  const hasSound = (element) =>
    !element.muted && element.volume > 0 && (element.webkitAudioDecodedByteCount ?? 1) > 0;
  // Decoration is not media: a silent looping background must not offer playback controls.
  const matters = (element) => !element.muted || element.controls;
  const reportMedia = () => {
    if (current && !current.currentSrc) current = null;
    const described = navigator.mediaSession?.metadata;
    const media = current && {
      playing: !current.paused && !current.ended,
      title: described?.title || document.title,
      artist: described?.artist || "",
      video: current.videoWidth > 0 ? [current.videoWidth, current.videoHeight] : null,
    };
    const message = { kind: "media", media, audible: sounding.size > 0 };
    const text = JSON.stringify(message);
    if (text === lastMedia) return;
    lastMedia = text;
    send(message);
  };
  on("play playing pause ended emptied volumechange loadedmetadata resize timeupdate", (event) => {
    const element = target(event);
    if (!(element instanceof HTMLMediaElement)) return;
    const playing = !element.paused && !element.ended;
    if (playing && hasSound(element)) sounding.add(element);
    else sounding.delete(element);
    if (playing && matters(element)) current = element;
    if (current || sounding.size > 0 || lastMedia) reportMedia();
  });
  const togglePlayback = () => {
    const media = current ?? [...document.querySelectorAll("video, audio")].find((it) => it.currentSrc);
    if (!media) return false;
    if (media.paused || media.ended) media.play().catch(() => {});
    else media.pause();
    return true;
  };

  const mainVideo = () => {
    const videos = [...document.querySelectorAll("video")].filter((it) => it.videoWidth > 0);
    return current?.isConnected && current.videoWidth > 0 ? current : videos[0];
  };

  // --- Picking an element -------------------------------------------------------------------

  let picker = null;
  const unique = (selector) => {
    try {
      return document.querySelectorAll(selector).length === 1;
    } catch {
      return false;
    }
  };
  const selectorOf = (element) => {
    const steps = [];
    for (let node = element; node && node !== document.documentElement; node = node.parentElement) {
      const tag = CSS.escape(node.localName);
      // Names made of digits are usually generated and change at each visit.
      if (node.id && !/\d{3,}/.test(node.id) && unique(`#${CSS.escape(node.id)}`)) {
        steps.unshift(`#${CSS.escape(node.id)}`);
        break;
      }
      const siblings = [...(node.parentElement?.children ?? [])].filter((it) => it.localName === node.localName);
      const position = siblings.length > 1 ? `:nth-of-type(${siblings.indexOf(node) + 1})` : "";
      const classes = [...node.classList].filter((name) => !/\d{3,}/.test(name)).slice(0, 2);
      const named = tag + classes.map((name) => `.${CSS.escape(name)}`).join("");
      const isNamed = classes.length > 0 && unique([named, ...steps].join(" > "));
      steps.unshift(isNamed ? named : tag + position);
      // A tag or a rank that is alone in this page would match anything in the others of the site:
      // without a name, the path starts from the top.
      if (isNamed) break;
    }
    return steps.join(" > ") || element.localName;
  };
  const endPicking = () => {
    picker?.host.remove();
    picker = null;
  };
  const startPicking = () => {
    endPicking();
    // The pointer may already rest on an element, and not move again. Asked before it is covered.
    // In pages without a doctype, `:hover` by itself only means links.
    const under = [...document.querySelectorAll(":is(:hover)")].at(-1);
    const host = document.createElement("div");
    host.style.cssText = "all:initial!important;position:fixed!important;inset:0!important;z-index:2147483647!important;cursor:crosshair!important";
    const frame = document.createElement("div");
    frame.style.cssText =
      "position:fixed;display:none;box-sizing:border-box;border:2px solid #ff8a5c;border-radius:4px;background:#ff8a5c33;pointer-events:none";
    host.attachShadow({ mode: "closed" }).append(frame);
    document.documentElement.append(host);
    picker = { host, frame, element: null };
    outline(under);
  };
  const outline = (under) => {
    if (!under || under === document.documentElement) return;
    const { left, top, width, height } = under.getBoundingClientRect();
    picker.element = under;
    Object.assign(picker.frame.style, {
      display: "block", left: `${left}px`, top: `${top}px`, width: `${width}px`, height: `${height}px`,
    });
  };
  const pointAt = (event) =>
    outline(document.elementsFromPoint(event.clientX, event.clientY).find((it) => it !== picker.host));
  const swallow = (event) => {
    event.preventDefault();
    event.stopImmediatePropagation();
  };
  on("pointerdown pointerup mousedown mouseup dblclick auxclick contextmenu mouseover pointerover", (event) => {
    if (picker) swallow(event);
  });
  on("pointermove mousemove", (event) => {
    if (!picker) return;
    swallow(event);
    pointAt(event);
  });
  on("click", (event) => {
    if (picker) {
      swallow(event);
      pointAt(event);
      const element = picker.element;
      endPicking();
      send({ kind: "picked", selector: element && selectorOf(element) });
    } else if (event.isTrusted && target(event).closest?.("button, input[type=submit], [role=button]")) {
      reportLogin(target(event));
    }
  });
  on("keydown", (event) => {
    if (picker && event.key === "Escape") {
      swallow(event);
      endPicking();
      send({ kind: "picked", selector: null });
    } else if (event.isTrusted && event.key === "Enter" && target(event) instanceof HTMLInputElement) {
      if (passwords(surroundings(target(event))).length > 0) reportLogin(target(event));
    }
  });

  // --- Paper --------------------------------------------------------------------------------

  const mayPrint = () => {
    if (navigator.userActivation.hasBeenActive) return true;
    // An advertisement has no business at the printer.
    try { return Boolean(top.document); } catch { return false; }
  };
  // The document as it is now, without its scripts: what they and the user did is written down.
  const copy = () => {
    // Nothing is loaded nor run in this one.
    const desk = document.implementation.createHTMLDocument("");
    const root = desk.importNode(document.documentElement, true);
    const changing = "canvas, input, option, style, textarea";
    const twins = root.querySelectorAll(changing);
    // The end of an element, inside a sheet, would be taken for the end of the sheet.
    const sheet = (rules) => text(rules).replaceAll("</", "<\\/");
    for (const [index, element] of document.querySelectorAll(changing).entries()) {
      const twin = twins[index];
      if (element.localName === "canvas") {
        const picture = desk.createElement("img");
        for (const { name, value } of element.attributes) picture.setAttribute(name, value);
        // Refused when the drawing contains pictures of another site.
        try { picture.src = element.toDataURL(); } catch { continue; }
        twin.replaceWith(picture);
      } else if (element.localName === "style") {
        if (element.sheet) twin.textContent = sheet(element.sheet);
      } else if (element.localName === "textarea") {
        twin.textContent = element.value;
      } else if (element.localName === "option") {
        twin.toggleAttribute("selected", element.selected);
      } else if (element.type === "password") {
        twin.setAttribute("value", "*".repeat(element.value.length));
      } else {
        twin.setAttribute("value", element.value);
        twin.toggleAttribute("checked", element.checked);
      }
    }
    for (const element of root.querySelectorAll("script, noscript, base, meta[http-equiv]")) element.remove();
    const head = root.querySelector("head") ?? root;
    const base = desk.createElement("base");
    base.href = document.baseURI;
    head.prepend(base);
    for (const adopted of document.adoptedStyleSheets) {
      head.append(Object.assign(desk.createElement("style"), { textContent: sheet(adopted) }));
    }
    return (document.compatMode === "CSS1Compat" ? "<!doctype html>" : "") + root.outerHTML;
  };
  on(printing, (event) => {
    event.preventDefault();
    if (self === top) {
      send({ kind: "print" });
    } else if (mayPrint()) {
      dispatchEvent(new Event("beforeprint"));
      send({ kind: "print-frame", html: copy() });
      dispatchEvent(new Event("afterprint"));
    }
  });
  const arrive = () => dispatchEvent(new Event(`${printing}!`));

  // --- Following changes --------------------------------------------------------------------

  const added = new Set();
  let scheduled = false;
  const settle = () => {
    scheduled = false;
    keepSheets();
    lookForForm();
    if (known) reportNames(added);
    added.clear();
  };
  const schedule = () => {
    if (scheduled) return;
    scheduled = true;
    setTimeout(settle, 100);
  };
  const watcher = new MutationObserver((changes) => {
    // A script that writes the document anew takes our listeners away with the old one.
    if (changes.some(({ target }) => target === document)) {
      listen();
      arrive();
    }
    for (const change of changes) {
      if (known) for (const node of change.type === "childList" ? change.addedNodes : [change.target]) added.add(node);
    }
    schedule();
  });

  // A window opened by a page, or a frame touched early by a script, keeps its globals when it
  // leaves its first, empty document. What was tied to that document starts again in the new one.
  let home = null;
  const moveIn = () => {
    if (document === home) return;
    home = document;
    remakeSheets();
    watcher.observe(document, { childList: true, subtree: true, attributes: true, attributeFilter: ["class", "id", "type"] });
    if (known) reportNames([document]);
    schedule();
    arrive();
  };
  on("DOMContentLoaded load", () => {
    moveIn();
    keepSheets();
    lookForForm();
  });
  moveIn();

  Object.defineProperty(globalThis, "agent", {
    value: Object.freeze({
      ...Object.assign({}, ...parts.map((part) => part({ send, on, mainVideo }, theatre))),
      moveIn,
      fill,
      togglePlayback,
      startPicking,
      stopPicking: endPicking,
      hide: (css) => {
        hidden += css;
        style("filters", hidden);
      },
      watchNames: () => {
        if (known) return;
        known = new Set();
        reportNames([document]);
      },
    }),
  });
})
