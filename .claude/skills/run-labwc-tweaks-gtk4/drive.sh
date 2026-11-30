#!/usr/bin/env bash
# Headless driver for labwc-tweaks-gtk4: Xvfb + xdotool + scrot, isolated config.
# Usage (from repo root): .claude/skills/run-labwc-tweaks-gtk4/drive.sh start|shot FILE|click X Y|key KEY...|window|stop|status
# State lives in out/run/. A stub `labwc` on PATH replaces `labwc -r` so the live compositor is never reloaded (calls logged to out/run/labwc-calls.log).
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
RUN=$ROOT/out/run
mkdir -p "$RUN"
export DISPLAY=:97
cmd=${1:-}; shift || true
case $cmd in
start)
  "$0" stop >/dev/null 2>&1 || true
  rm -rf "$RUN/cfg"; mkdir "$RUN/cfg"
  cat > "$RUN/cfg/rc.xml" <<'X'
<?xml version="1.0"?>
<!-- header comment that must survive a save -->
<labwc_config>
  <theme><name>Adwaita</name><cornerRadius>8</cornerRadius></theme>
</labwc_config>
X
  : > "$RUN/cfg/environment"
  mkdir -p "$RUN/bin"; printf '#!/bin/sh\necho "stub labwc $*" >> "%s/labwc-calls.log"\n' "$RUN" > "$RUN/bin/labwc"; chmod +x "$RUN/bin/labwc"
  cargo build --release --offline --manifest-path "$ROOT/Cargo.toml" 2>&1 | tail -1
  Xvfb :97 -screen 0 1024x768x24 -nolisten tcp >"$RUN/xvfb.log" 2>&1 & echo $! > "$RUN/xvfb.pid"
  sleep 1
  PATH="$RUN/bin:$PATH" GDK_BACKEND=x11 GSK_RENDERER=cairo LABWC_CONFIG_DIR="$RUN/cfg" \
    "$ROOT/target/release/labwc-tweaks-gtk4" >"$RUN/app.log" 2>&1 & echo $! > "$RUN/app.pid"
  sleep 3; "$0" status ;;
shot) scrot -o "${1:-$RUN/shot.png}"; echo "${1:-$RUN/shot.png}" ;;
click) xdotool mousemove "$1" "$2" click 1 ;;
key) xdotool key "$@" ;;
window) xdotool search --name "Labwc Tweaks" getwindowname %@ getwindowgeometry %@ ;;
status) kill -0 "$(cat "$RUN/app.pid")" && echo "app running" ;;
stop) for f in app xvfb; do [ -f "$RUN/$f.pid" ] && kill "$(cat "$RUN/$f.pid")" 2>/dev/null || true; rm -f "$RUN/$f.pid"; done ;;
*) sed -n 2,4p "$0"; exit 2 ;;
esac
