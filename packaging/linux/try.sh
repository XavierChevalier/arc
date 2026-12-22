#!/bin/bash
# Starts a packaged Solstice on a display in memory, waits until a page is on it, then asks the
# browser to leave. What this proves cannot be proved with the program that cargo builds: every
# file Chromium opens is in the package, and sites are kept in the sandbox that users have.
#
#     packaging/linux/try.sh solstice [directory for the evidence]
#
# Needs Xvfb and python3, and an ordinary user: Chromium has no sandbox for root.
set -euo pipefail

program=$1
evidence=${2:-$(mktemp -d)}
patience=60
mkdir -p "$evidence"
work=$(mktemp -d)

cat > "$work/index.html" <<'PAGE'
<!doctype html><title>Solstice starts</title><body style="background: rgb(255 0 255)">
PAGE
: > "$evidence/server.log"
python3 -u -m http.server 0 --bind 127.0.0.1 --directory "$work" >> "$evidence/server.log" 2>&1 &
server=$!
mkdir "$work/screen"
Xvfb -screen 0 1280x800x24 -nolisten tcp -fbdir "$work/screen" -displayfd 3 \
  3> "$work/display" 2> "$evidence/xvfb.log" &
display=$!
browser=
# The browser writes until its end, which may have been asked for politely in vain.
trap 'kill -KILL $browser 2>/dev/null || true
  kill $server $display 2>/dev/null || true; wait; rm -rf "$work" || true' EXIT

fail() {
  cp "$work/screen/Xvfb_screen0" "$evidence/screen.xwd" 2>/dev/null || true
  find "$work/data" -name chromium.log -exec cp {} "$evidence" \; 2>/dev/null || true
  cat "$evidence/solstice.log" >&2 || true
  echo "$1: see $evidence" >&2
  exit 1
}

# Tries again until the command succeeds, or fails with the message given first.
wait_for() {
  local message=$1 end=$((SECONDS + patience))
  shift
  until "$@"; do
    if ((SECONDS >= end)); then fail "$message"; fi
    sleep 0.2
  done
}

port() { sed -n 's/.*port \([0-9]*\).*/\1/p' "$evidence/server.log"; }
is_serving() { test -n "$(port)"; }
has_display() { test -s "$work/display"; }
is_gone() { ! kill -0 "$browser" 2>/dev/null; }

# The file is in the format of `xwd`: a header that says its length and that of the table of
# colours, then blue, green, red and one more byte for each pixel.
is_drawn() {
  if is_gone; then fail "The browser left by itself"; fi
  python3 - "$work/screen/Xvfb_screen0" <<'LOOK'
import struct, sys
screen = open(sys.argv[1], "rb").read()
header = struct.unpack(">25I", screen[:100])
pixels = screen[header[0] + header[19] * 12:]
colours = zip(pixels[0::4], pixels[1::4], pixels[2::4])
sys.exit(sum(colour == (255, 0, 255) for colour in colours) < len(pixels) / 4 * 0.3)
LOOK
}

# Whether the system lets one of the processes of the browser do next to nothing: with
# `--no-sandbox` there are none. Those that show sites keep the name of the one they come from.
is_isolated() {
  local process
  for process in $(pgrep -f -- "--type=.*$work/data"); do
    if grep -qs '^Seccomp:[[:space:]]*2$' "/proc/$process/status"; then return; fi
  done
  return 1
}

wait_for "The server of the page did not start" is_serving
wait_for "The display did not start" has_display
env -u WAYLAND_DISPLAY DISPLAY=":$(tr -d '[:space:]' < "$work/display")" \
  "$program" --directory "$work/data" "http://127.0.0.1:$(port)/" > "$evidence/solstice.log" 2>&1 &
browser=$!

wait_for "The page is not on the display" is_drawn
wait_for "Sites are not in the sandbox" is_isolated
kill -TERM "$browser"
wait_for "The browser does not leave when it is asked to" is_gone
wait "$browser" && status=0 || status=$?
browser=
echo "The page was drawn in $SECONDS seconds, and the browser left with the code $status."
exit "$status"
