---
name: run-labwc-tweaks-gtk4
description: Build, run, drive and screenshot the labwc-tweaks-gtk4 GTK4 settings editor headlessly (Xvfb + xdotool) against an isolated config, including an Apply/save round trip.
---

Paths are relative to the repo root. The app is a GTK4 editor for labwc's rc.xml; the agent path is a headless
Xvfb session driven by `drive.sh`, with a throwaway config and a stub `labwc` so nothing live is touched.

## Prerequisites
Rust >= 1.89, GTK4 dev files, and `Xvfb xdotool scrot` (all present on this machine).

## Run (agent path)
    D=.claude/skills/run-labwc-tweaks-gtk4/drive.sh
    $D start                      # builds release, starts Xvfb :97 and the app (window at 0,0, 820x620)
    $D shot out/run/s.png         # then Read the PNG
    $D click 780 137              # Appearance page: Corner radius "+" (8 -> 9)
    $D click 635 22               # Apply; status line says "Saved and reloaded"
    cat out/run/cfg/rc.xml        # verify the saved file (header comment must still be there)
    cat out/run/labwc-calls.log   # the stub records the `labwc -r` the app ran
    $D stop

Coordinates are screen pixels; sidebar rows are x~70, y = 73 + 38*n (Appearance, Behaviour, Mouse, ...).

## Run (human path)
`LABWC_CONFIG_DIR=/tmp/copy cargo run --release` under a Wayland/X11 session. Use a copy of your config:
Apply really saves and runs `labwc -r`.

## Test
`cargo test --offline` (20+ unit tests); `python3 tools/gui-smoke.py` for page smoke; `python3 tools/nested-labwc.py` for a real nested labwc reload.

## Gotchas
- Without the stub, `labwc -r` reloads the *live* compositor even from Xvfb. `drive.sh` puts a stub first on PATH.
- Under Xvfb with no window manager the window sits at 0,0 so click coordinates are stable. In a live labwc session
  the window moves; blind `wlrctl pointer` clicks missed and opened unrelated panel dialogs. Don't click blind there.
- Keyboard Tab/Up/Down in the sidebar changes pages rather than moving into the content.
- Harmless warning on start: missing `org.freedesktop.portal.Settings`.
- An empty Icon theme dropdown just means rc.xml has no `<icon>`.
