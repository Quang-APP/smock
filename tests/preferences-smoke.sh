#!/usr/bin/env bash
# Actual desktop settings/restart, independent of the user's profile.
set -euo pipefail
app="$(realpath "$1")"
session="$(mktemp -d)"
export HOME="$session/home" XDG_CONFIG_HOME="" XDG_DATA_HOME="$session/data" XDG_CACHE_HOME="$session/cache"
mkdir -p "$HOME/.config/smock" "$XDG_DATA_HOME" "$XDG_CACHE_HOME" "$session/elsewhere"
unset WAYLAND_DISPLAY WAYLAND_SOCKET
export XDG_SESSION_TYPE=x11
profile="$HOME/.config/smock/settings.json"
# An unsupported enum must not wipe otherwise valid settings (or unknown keys).
printf '%s\n' '{"lang":"En","dark":true,"calm":false,"fill":"FutureFill","window":[1360,850],"press":1.7,"future":42}' > "$profile"
pid=""
cleanup(){ if [ -n "$pid" ]; then kill "$pid" 2>/dev/null || true; fi; cat "$session/app.log" 2>/dev/null || true; rm -rf "$session"; }
trap cleanup EXIT
start(){
  "$app" >>"$session/app.log" 2>&1 &
  pid=$!
  wid=""
  for _ in $(seq 1 120); do
    kill -0 "$pid"
    wid="$(xdotool search --onlyvisible --pid "$pid" 2>/dev/null | head -1 || true)"
    [ -n "$wid" ] && break
    sleep .25
  done
  test -n "$wid"
  xdotool windowfocus --sync "$wid"
  sleep 1
}
capture(){
  if [ -n "${SMOCK_PREF_QA:-}" ]; then mkdir -p "$SMOCK_PREF_QA"; import -window "$wid" "$SMOCK_PREF_QA/$1.png"; fi
}
assert_prefs(){
  python3 - "$profile" "$1" "$2" "$3" <<'PYTHON'
import json, sys
s=json.load(open(sys.argv[1]))
assert s["lang"] == sys.argv[2], s
assert s["dark"] == (sys.argv[3] == "true"), s
assert s["calm"] == (sys.argv[4] == "true"), s
assert s["press"] == 1.7 and s["future"] == 42, s
PYTHON
}
start
xdotool key --clearmodifiers ctrl+comma
sleep .7
capture settings-before
# Fixed 1360x850 logical-size window in the CI Xvfb screen, Settings is centered.
xdotool mousemove --window "$wid" 784 218 click 1
sleep .3
xdotool mousemove --window "$wid" 784 278 click 1
sleep 1
capture settings-vi-light
assert_prefs Vi false false
# Change one quieter preference, then stop interacting: scheduled idle flush.
xdotool mousemove --window "$wid" 874 313 click 1
sleep 4
capture settings-quiet-save
assert_prefs Vi false true
xdotool key --clearmodifiers Escape
sleep .2
xdotool key --clearmodifiers ctrl+q
for _ in $(seq 1 30); do kill -0 "$pid" 2>/dev/null || break; sleep .2; done
! kill -0 "$pid" 2>/dev/null
wait "$pid"
pid=""
cd "$session/elsewhere"
# Relative XDG paths are invalid per spec, so the same HOME profile is used.
export XDG_CONFIG_HOME=relative
start
capture reopened-vi-light
assert_prefs Vi false true
xdotool key --clearmodifiers ctrl+comma
sleep .6
capture reopened-settings
xdotool mousemove --window "$wid" 576 218 click 1
sleep .4
xdotool mousemove --window "$wid" 576 278 click 1
sleep 1
capture settings-en-dark
assert_prefs En true true
xdotool key --clearmodifiers Escape
sleep .2
xdotool key --clearmodifiers ctrl+q
for _ in $(seq 1 30); do kill -0 "$pid" 2>/dev/null || break; sleep .2; done
! kill -0 "$pid" 2>/dev/null
wait "$pid"
pid=""
echo "Actual settings UI, idle flush and changed-directory restart passed."
