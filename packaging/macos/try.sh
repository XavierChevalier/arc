#!/bin/bash
# Starts a packaged Solstice.app, waits until a page has run its script, then asks it to leave.
# What this proves cannot be proved without a bundle: the framework is found, the helpers start and
# enter the sandbox, the two loops of events share a thread, and the end is a polite one.
#
#     packaging/macos/try.sh dist/macos/Solstice.app [directory for the evidence]
set -euo pipefail

application=$1
evidence=${2:-$(mktemp -d)}
patience=90
mkdir -p "$evidence"
work=$(mktemp -d)

cat > "$work/index.html" <<'PAGE'
<!doctype html><title>Solstice starts</title>
<h1>Solstice starts</h1><script>requestAnimationFrame(() => fetch("/drawn"))</script>
PAGE
echo > "$work/drawn"
: > "$evidence/server.log"
python3 -u -m http.server 0 --bind 127.0.0.1 --directory "$work" >> "$evidence/server.log" 2>&1 &
server=$!
program=
trap 'kill $server $program 2>/dev/null || true' EXIT

until port=$(sed -n 's/.*port \([0-9]*\).*/\1/p' "$evidence/server.log") && test -n "$port"; do sleep 0.2; done
"$application/Contents/MacOS/Solstice" --directory "$work/data" "http://127.0.0.1:$port/" \
  > "$evidence/solstice.log" 2>&1 &
program=$!

for ((second = 0; ; second++)); do
  if grep -q "GET /drawn" "$evidence/server.log"; then break; fi
  if ! kill -0 "$program" 2>/dev/null || ((second >= patience)); then
    screencapture -x "$evidence/screen.png" || true
    find "$work/data" -name chromium.log -exec cp {} "$evidence" \; || true
    cat "$evidence/solstice.log"
    echo "The page was not drawn: see $evidence" >&2
    exit 1
  fi
  sleep 1
done
# The picture is for people: a machine without a screen may refuse it.
screencapture -x "$evidence/screen.png" || true

kill -TERM "$program"
for ((second = 0; second < patience; second++)); do
  if ! kill -0 "$program" 2>/dev/null; then
    wait "$program" && status=0 || status=$?
    program=
    echo "The page was drawn, and the browser left with the code $status."
    exit "$status"
  fi
  sleep 1
done
echo "The browser does not leave when it is asked to: see $evidence" >&2
exit 1
