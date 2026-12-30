#!/usr/bin/env bash
set -euo pipefail
app="$1"
session="$(mktemp -d)"
export HOME="$session/home" XDG_DATA_HOME="$session/data" XDG_CONFIG_HOME="$session/config" XDG_CACHE_HOME="$session/cache"
mkdir -p "$HOME" "$XDG_DATA_HOME" "$XDG_CONFIG_HOME" "$XDG_CACHE_HOME"
unset WAYLAND_DISPLAY
openbox >"$session/wm.log" 2>&1 &
wm=$!
pid=""
cleanup(){ if [ -n "$pid" ];then kill "$pid" 2>/dev/null || true; fi; kill "$wm" 2>/dev/null || true; cat "$session/app.log" 2>/dev/null || true; rm -rf "$session"; }
trap cleanup EXIT
"$app" >"$session/app.log" 2>&1 &
pid=$!
wid=""
for i in $(seq 1 120);do
  kill -0 "$pid"
  wid="$(xdotool search --onlyvisible --pid "$pid" 2>/dev/null | head -1 || true)"
  [ -n "$wid" ] && break
  sleep 0.25
done
test -n "$wid"
xdotool windowactivate --sync "$wid"
fullscreen(){
  xdotool key --clearmodifiers F11
  for i in $(seq 1 30); do
    kill -0 "$pid"
    if xprop -id "$wid" _NET_WM_STATE | grep -q _NET_WM_STATE_FULLSCREEN;then break;fi
    sleep 0.2
  done
  xprop -id "$wid" _NET_WM_STATE | grep -q _NET_WM_STATE_FULLSCREEN
  xdotool key --clearmodifiers F11
  for i in $(seq 1 30); do
    kill -0 "$pid"
    if ! xprop -id "$wid" _NET_WM_STATE | grep -q _NET_WM_STATE_FULLSCREEN;then break;fi
    sleep 0.2
  done
  ! xprop -id "$wid" _NET_WM_STATE | grep -q _NET_WM_STATE_FULLSCREEN
}
fullscreen
xdotool key --clearmodifiers ctrl+n
sleep 0.6
xdotool key --clearmodifiers Return
sleep 1.0
kill -0 "$pid"
xdotool windowsize "$wid" 1000 680
sleep 0.3
fullscreen
kill -0 "$pid"
