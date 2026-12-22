// Runs in the page of the developer tools, before anything else. Its front end looks for the
// program that hosts it, or makes up one that is connected to nothing. We let it, then connect it
// to the inspected page.
(binding => {
    if (self !== top) return;
    const send = globalThis[binding];
    let host;
    Object.defineProperty(globalThis, 'InspectorFrontendHost', {
        configurable: true,
        get: () => host,
        set(candidate) {
            // Chromium offers its own host before the document exists. It has nobody to talk to.
            if (!document.body) return;
            candidate.isHostedMode = () => false;
            candidate.sendMessageToBackend = message => send(message);
            host = candidate;
            send('ready');
        },
    });
})
