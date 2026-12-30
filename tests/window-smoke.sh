#!/usr/bin/env bash
set -euo pipefail
app="$(realpath "$1")"
session="$(mktemp -d)"
out="${SMOCK_WINDOW_QA:-$session/shots}"
mkdir -p "$out"
out="$(realpath "$out")"
export HOME="$session/home" XDG_DATA_HOME="$session/data" XDG_CONFIG_HOME="$session/config" XDG_CACHE_HOME="$session/cache"
export SMOCK_STATS="$session/first-frame.txt" SMOCK_X11_QA_WINDOW="$session/window-id.txt"
mkdir -p "$HOME" "$XDG_DATA_HOME" "$XDG_CONFIG_HOME" "$XDG_CACHE_HOME"
unset WAYLAND_DISPLAY WAYLAND_SOCKET
export XDG_SESSION_TYPE=x11
wm="" pid="" wid="" probe=""
cleanup(){
  status=$?
  trap - EXIT
  if [ "$status" -ne 0 ]; then
    echo "Native X11 smoke failed (status $status); DISPLAY=$DISPLAY XDG_SESSION_TYPE=$XDG_SESSION_TYPE"
    xprop -root _NET_SUPPORTING_WM_CHECK _NET_ACTIVE_WINDOW _NET_CLIENT_LIST _NET_SUPPORTED || true
    xwininfo -root -tree || true
    cat "$SMOCK_X11_QA_WINDOW" 2>/dev/null || true
    if [[ "$wid" =~ ^[0-9]+$ ]]; then xprop -id "$wid" WM_CLASS _NET_WM_PID _NET_WM_DESKTOP _NET_WM_STATE || true; xwininfo -id "$wid" || true; import -window "$wid" "$out/failure.png" 2>/dev/null || true; fi
    cat "$session/wm.log" "$session/app.log" "$session/probe.log" "$SMOCK_STATS" 2>/dev/null || true
  fi
  if [ -n "$probe" ]; then kill "$probe" 2>/dev/null || true; wait "$probe" 2>/dev/null || true; fi
  if [ -n "$pid" ]; then kill "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true; fi
  if [ -n "$wm" ]; then kill "$wm" 2>/dev/null || true; wait "$wm" 2>/dev/null || true; fi
  rm -rf "$session"
  exit "$status"
}
trap cleanup EXIT
fail(){ echo "$*" >&2; exit 1; }
wm_ready(){
  local root supported check clients
  root="$(xprop -root _NET_SUPPORTING_WM_CHECK 2>/dev/null)" || return 1
  [[ "$root" =~ (0x[0-9a-fA-F]+)$ ]] || return 1
  check="${BASH_REMATCH[1]}"
  [ "$check" != 0x0 ] || return 1
  supported="$(xprop -root _NET_SUPPORTED 2>/dev/null)" || return 1
  [[ "$supported" == *"_NET_WM_STATE_FULLSCREEN"* ]] || return 1
  root="$(xprop -id "$check" _NET_SUPPORTING_WM_CHECK 2>/dev/null)" || return 1
  [[ "$root" == *"$check" ]] || return 1
  clients="$(xprop -root _NET_CLIENT_LIST 2>/dev/null)" || return 1
  [[ "$clients" == *"window id #"* ]]
}
managed(){
  local clients desktop hex id="${1:-$wid}"
  [[ "$id" =~ ^[0-9]+$ ]] || return 1
  hex="$(printf '0x%x' "$id")"
  clients="$(xprop -root _NET_CLIENT_LIST 2>/dev/null)" || return 1
  [[ "$clients" =~ (^|[,\ ])$hex([,\ ]|$) ]] || return 1
  desktop="$(xprop -id "$id" _NET_WM_DESKTOP 2>/dev/null)" || return 1
  [[ "$desktop" =~ =[[:space:]]*[0-9]+ ]]
}

openbox >"$session/wm.log" 2>&1 &
wm=$!
for _ in $(seq 1 100); do
  kill -0 "$wm" 2>/dev/null || fail "Openbox exited before becoming ready"
  if wm_ready; then break;fi
  sleep 0.1
done
wm_ready || fail "Openbox did not advertise EWMH fullscreen support and client-list property"

# EWMH atoms alone can precede actual MapRequest handling during startup.
# Require a real ordinary probe window to become managed and viewable,
# then close it before launching Smock. Never manually map Smock's window.
probe_ok=0
for attempt in $(seq 1 5); do
  kill -0 "$wm" 2>/dev/null || fail "Openbox exited before readiness probe"
  xmessage -title "Smock WM readiness probe $attempt" -center -buttons "OK:0" "Window manager readiness" >"$session/probe.log" 2>&1 &
  probe=$!
  for _ in $(seq 1 25); do
    kill -0 "$wm" 2>/dev/null || fail "Openbox exited while mapping probe"
    probe_id="$(xdotool search --onlyvisible --name "^Smock WM readiness probe $attempt$" 2>/dev/null | head -1 || true)"
    if [ -n "$probe_id" ] && managed "$probe_id"; then probe_ok=1;break;fi
    sleep 0.1
  done
  kill "$probe" 2>/dev/null || true; wait "$probe" 2>/dev/null || true; probe=""
  if [ "$probe_ok" = 1 ]; then break;fi
  echo "Openbox has not yet handled a real client (probe $attempt)"
done
[ "$probe_ok" = 1 ] || fail "Openbox never mapped and managed a real X11 client"
for _ in $(seq 1 30); do
  kill -0 "$wm" 2>/dev/null || fail "Openbox exited after probe"
  if ! managed "$probe_id"; then break;fi
  sleep 0.1
done
if managed "$probe_id"; then fail "Probe was not removed from Openbox's client list";fi
echo "Openbox mapped and managed probe $probe_id; probe closed"

"$app" >"$session/app.log" 2>&1 &
pid=$!
for _ in $(seq 1 160); do
  kill -0 "$pid" 2>/dev/null || fail "Smock exited before startup"
  kill -0 "$wm" 2>/dev/null || fail "Openbox exited before Smock was managed"
  if [ -s "$SMOCK_X11_QA_WINDOW" ]; then read -r wid < "$SMOCK_X11_QA_WINDOW";fi
  if managed && [ -s "$SMOCK_STATS" ] && grep -q '^first picture [0-9][0-9]* ms' "$SMOCK_STATS"; then break;fi
  sleep 0.25
done
[[ "$wid" =~ ^[0-9]+$ ]] || fail "Smock did not report its actual X11 window handle"
managed || fail "Smock reported X11 window $wid but Openbox did not manage it"
[[ "$(xprop -id "$wid" _NET_WM_PID 2>/dev/null)" =~ =[[:space:]]*$pid$ ]] || fail "Reported X11 window is not owned by the launched Smock process"
grep -q '^first picture [0-9][0-9]* ms' "$SMOCK_STATS" || fail "Smock never completed its first actual render"
echo "Smock managed window $wid; $(head -1 "$SMOCK_STATS")"

focus(){
  local active focused
  for _ in $(seq 1 10); do
    kill -0 "$pid" 2>/dev/null || fail "Smock exited"
    kill -0 "$wm" 2>/dev/null || fail "Openbox exited"
    if managed && timeout 2s xdotool windowactivate --sync "$wid" 2>/dev/null &&
       timeout 2s xdotool windowfocus --sync "$wid" 2>/dev/null; then
      active="$(xdotool getactivewindow 2>/dev/null || true)"
      focused="$(xdotool getwindowfocus 2>/dev/null || true)"
      if [ "$active" = "$wid" ] && [ "$focused" = "$wid" ]; then return 0;fi
    fi
    sleep 0.1
  done
  fail "Smock never received actual active window and keyboard focus"
}
capture(){ import -window "$wid" "$out/$1.png"; }
state_is(){
  local state
  kill -0 "$pid" 2>/dev/null && kill -0 "$wm" 2>/dev/null && managed || return 1
  state="$(xprop -id "$wid" _NET_WM_STATE 2>/dev/null)" || return 1
  if [ "$1" = full ]; then [[ "$state" == *"_NET_WM_STATE_FULLSCREEN"* ]];else [[ "$state" != *"_NET_WM_STATE_FULLSCREEN"* ]];fi
}
wait_state(){
  for _ in $(seq 1 60); do
    kill -0 "$pid" 2>/dev/null || fail "Smock exited during fullscreen transition"
    if state_is "$1"; then return 0;fi
    sleep 0.2
  done
  fail "Window manager never reached expected state: $1"
}
fullscreen(){
  local name="$1"
  focus
  state_is normal || fail "$name unexpectedly started fullscreen"
  xdotool key --clearmodifiers F11
  wait_state full
  sleep 0.5
  state_is full || fail "$name lost fullscreen state"
  capture "$name-fullscreen"
  focus
  xdotool key --clearmodifiers F11
  wait_state normal
  sleep 0.5
  state_is normal || fail "$name lost normal window state"
  capture "$name-windowed"
  echo "$name F11 enter/leave: verified actual EWMH state, still alive"
}
fullscreen home
focus
timeout 5s xdotool windowsize --sync "$wid" 1000 680
xdotool mousemove --window "$wid" 15 20
sleep 0.5
capture home-before-new
xdotool key --clearmodifiers ctrl+n
for _ in $(seq 1 20); do
  kill -0 "$pid" 2>/dev/null || fail "Smock exited while opening New dialog"
  capture new-dialog
  if ! compare -metric AE "$out/home-before-new.png" "$out/new-dialog.png" null: 2>/dev/null; then break;fi
  sleep 0.2
done
if compare -metric AE "$out/home-before-new.png" "$out/new-dialog.png" null: 2>/dev/null; then fail "New document dialog did not visibly open";fi
focus
xdotool key --clearmodifiers Return
xdotool mousemove --window "$wid" 15 20

# Software GPU pipeline warm-up can take seconds. Wait for the actual
# blank canvas checkerboard in the drawing area instead of a fixed sleep.
# Each of its two alternating neutral gray tile colors must occupy a large
# fraction of the crop; a dimmed New dialog or a few antialiased pixels fail.
canvas_ready(){
  python3 - "$out/editor-before-paint.png" <<'PYTHON'
import collections, subprocess, sys
raw = subprocess.check_output(['convert', sys.argv[1], '-crop', '200x160+240+230',
                               '+repage', '-depth', '8', 'rgb:-'])
assert len(raw) == 200*160*3
gray = collections.Counter(r for r,g,b in zip(raw[0::3],raw[1::3],raw[2::3])
                           if r == g == b and 80 <= r <= 125)
sys.exit(0 if sum(n >= 6000 for n in gray.values()) >= 2 else 1)
PYTHON
}
for _ in $(seq 1 40); do
  kill -0 "$pid" 2>/dev/null || fail "Smock exited while creating a document"
  capture editor-before-paint
  if canvas_ready; then break;fi
  sleep 0.5
done
canvas_ready || fail "New document never displayed a real canvas checkerboard"
echo "Editor canvas visibly rendered"

# Actual orange default brush stroke. Move the cursor away, then wait for
# real painted pixels rather than relying on lag-prone screenshot timing.
focus
xdotool mousemove --window "$wid" 330 310 mousedown 1
sleep 0.15
xdotool mousemove --window "$wid" 350 320
sleep 0.15
xdotool mousemove --window "$wid" 390 330
sleep 0.15
xdotool mouseup 1 mousemove --window "$wid" 15 20
painted(){
  python3 - "$out/editor-before-paint.png" "$out/editor-painted.png" <<'PYTHON'
import subprocess, sys
def count(path):
    raw = subprocess.check_output(['convert', path, '-crop', '200x160+240+230',
                                   '+repage', '-depth', '8', 'rgb:-'])
    assert len(raw) == 200*160*3
    return sum(r>=140 and r>g+40 and r>b+40 for r,g,b in zip(raw[0::3],raw[1::3],raw[2::3]))
before, after = map(count, sys.argv[1:])
assert after >= before+10, (before, after, 'No orange brush stroke painted on the actual canvas')
print(f'Actual editor brush stroke: orange pixels {before} -> {after}')
PYTHON
}
for _ in $(seq 1 40); do
  kill -0 "$pid" 2>/dev/null || fail "Smock exited while drawing"
  capture editor-painted
  if painted 2>/dev/null; then break;fi
  sleep 0.5
done
painted || fail "Actual brush stroke did not render"
fullscreen editor
kill -0 "$pid"
echo "PASS: real managed probe, native first render and X11 handle, Home/editor F11 enter/leave, New dialog and actual brush stroke"
