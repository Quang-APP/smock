#!/usr/bin/env bash
set -euo pipefail
app="$(realpath "$1")"
session="$(mktemp -d)"
out="${SMOCK_WINDOW_QA:-$session/shots}"
mkdir -p "$out"
out="$(realpath "$out")"
export HOME="$session/home" XDG_DATA_HOME="$session/data" XDG_CONFIG_HOME="$session/config" XDG_CACHE_HOME="$session/cache"
export SMOCK_STATS="$session/first-frame.txt"
mkdir -p "$HOME" "$XDG_DATA_HOME" "$XDG_CONFIG_HOME" "$XDG_CACHE_HOME"
unset WAYLAND_DISPLAY
wm="" pid="" wid=""
cleanup(){
  status=$?
  trap - EXIT
  if [ "$status" -ne 0 ]; then
    echo "Native X11 smoke failed (status $status); EWMH/app diagnostics:"
    xprop -root _NET_SUPPORTING_WM_CHECK _NET_ACTIVE_WINDOW _NET_CLIENT_LIST _NET_SUPPORTED || true
    if [ -n "$wid" ]; then xprop -id "$wid" _NET_WM_DESKTOP _NET_WM_STATE || true; xdotool getwindowgeometry "$wid" || true; import -window "$wid" "$out/failure.png" 2>/dev/null || true; fi
    cat "$session/wm.log" "$session/app.log" "$SMOCK_STATS" 2>/dev/null || true
  fi
  if [ -n "$pid" ]; then kill "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true; fi
  if [ -n "$wm" ]; then kill "$wm" 2>/dev/null || true; wait "$wm" 2>/dev/null || true; fi
  rm -rf "$session"
  exit "$status"
}
trap cleanup EXIT
fail(){ echo "$*" >&2; exit 1; }
wm_ready(){
  local root supported check
  root="$(xprop -root _NET_SUPPORTING_WM_CHECK 2>/dev/null)" || return 1
  [[ "$root" =~ (0x[0-9a-fA-F]+)$ ]] || return 1
  check="${BASH_REMATCH[1]}"
  [ "$check" != 0x0 ] || return 1
  supported="$(xprop -root _NET_SUPPORTED 2>/dev/null)" || return 1
  [[ "$supported" == *"_NET_WM_STATE_FULLSCREEN"* ]] || return 1
  root="$(xprop -id "$check" _NET_SUPPORTING_WM_CHECK 2>/dev/null)" || return 1
  [[ "$root" == *"$check" ]]
}
openbox >"$session/wm.log" 2>&1 &
wm=$!
for _ in $(seq 1 100); do
  kill -0 "$wm" 2>/dev/null || fail "Openbox exited before becoming ready"
  if wm_ready; then break; fi
  sleep 0.1
done
wm_ready || fail "Openbox did not advertise EWMH fullscreen support"
echo "Openbox EWMH ready"

managed(){
  local clients desktop hex
  [ -n "$wid" ] || return 1
  hex="$(printf '0x%x' "$wid")"
  clients="$(xprop -root _NET_CLIENT_LIST 2>/dev/null)" || return 1
  [[ "$clients" =~ (^|[,\ ])$hex([,\ ]|$) ]] || return 1
  desktop="$(xprop -id "$wid" _NET_WM_DESKTOP 2>/dev/null)" || return 1
  [[ "$desktop" =~ =[[:space:]]*[0-9]+ ]]
}
"$app" >"$session/app.log" 2>&1 &
pid=$!
for _ in $(seq 1 160); do
  kill -0 "$pid" 2>/dev/null || fail "Smock exited before startup"
  wid="$(xdotool search --onlyvisible --pid "$pid" 2>/dev/null | head -1 || true)"
  if managed && [ -s "$SMOCK_STATS" ] && grep -q '^first picture [0-9][0-9]* ms' "$SMOCK_STATS"; then break; fi
  sleep 0.25
done
managed || fail "Smock's native window was not managed by Openbox"
grep -q '^first picture [0-9][0-9]* ms' "$SMOCK_STATS" || fail "Smock never completed its first actual render"
echo "Smock managed window $wid; $(head -1 "$SMOCK_STATS")"

focus(){
  local active focused
  for _ in $(seq 1 10); do
    kill -0 "$pid" 2>/dev/null || fail "Smock exited"
    if managed && timeout 2s xdotool windowactivate --sync "$wid" 2>/dev/null &&
       timeout 2s xdotool windowfocus --sync "$wid" 2>/dev/null; then
      active="$(xdotool getactivewindow 2>/dev/null || true)"
      focused="$(xdotool getwindowfocus 2>/dev/null || true)"
      if [ "$active" = "$wid" ] && [ "$focused" = "$wid" ]; then return 0; fi
    fi
    sleep 0.1
  done
  fail "Smock never received actual active window and keyboard focus"
}
capture(){ import -window "$wid" "$out/$1.png"; }
state_is(){
  local state
  kill -0 "$pid" 2>/dev/null && managed || return 1
  state="$(xprop -id "$wid" _NET_WM_STATE 2>/dev/null)" || return 1
  if [ "$1" = full ]; then [[ "$state" == *"_NET_WM_STATE_FULLSCREEN"* ]]; else [[ "$state" != *"_NET_WM_STATE_FULLSCREEN"* ]]; fi
}
wait_state(){
  for _ in $(seq 1 60); do
    kill -0 "$pid" 2>/dev/null || fail "Smock exited during fullscreen transition"
    if state_is "$1"; then return 0; fi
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
sleep 0.5
capture home-before-new
xdotool key --clearmodifiers ctrl+n
sleep 0.8
capture new-dialog
if compare -metric AE "$out/home-before-new.png" "$out/new-dialog.png" null: 2>/dev/null; then fail "New document dialog did not visibly open"; fi
focus
xdotool key --clearmodifiers Return
sleep 1.5
kill -0 "$pid" 2>/dev/null || fail "Smock exited while creating a document"
xdotool mousemove --window "$wid" 15 20
sleep 0.5
capture editor-before-paint
# Draw on the actual canvas with Smock's default orange brush, then move the
# pointer off the canvas so cursor/hover pixels cannot satisfy this check.
focus
xdotool mousemove --window "$wid" 330 310 mousedown 1
sleep 0.1
xdotool mousemove --window "$wid" 350 320
sleep 0.1
xdotool mousemove --window "$wid" 390 330
sleep 0.1
xdotool mouseup 1 mousemove --window "$wid" 15 20
sleep 0.5
capture editor-painted
python3 - "$out/editor-before-paint.png" "$out/editor-painted.png" <<'PYTHON'
import subprocess, sys
def painted(path):
    raw = subprocess.check_output(['convert', path, '-crop', '200x160+240+230',
                                   '+repage', '-depth', '8', 'rgb:-'])
    assert len(raw) == 200*160*3
    return sum(r>=140 and r>g+40 and r>b+40 for r,g,b in zip(raw[0::3],raw[1::3],raw[2::3]))
before, after = map(painted, sys.argv[1:])
assert after >= before+10, (before, after, 'No orange brush stroke painted on the actual canvas')
print(f'Actual editor brush stroke: orange pixels {before} -> {after}')
PYTHON
fullscreen editor
kill -0 "$pid"
echo "PASS: native first render, managed and focused window, Home and editor F11 enter/leave, New dialog and actual brush stroke"
