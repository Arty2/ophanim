#!/usr/bin/env bash
# Retakes the README's pictures on Linux. See README.md beside this file.
#   bash docs/screenshots/capture.sh [folder to write to] [window styles dial context minimap]
set -euo pipefail

repo=$(cd "$(dirname "$0")/../.." && pwd)
out=$repo/docs/screenshots
if [ $# -gt 0 ]; then
  out=$(mkdir -p "$1" && cd "$1" && pwd)
  shift
fi
parts=("${@:-window styles dial context minimap}")
app_bin=$repo/target/debug/ophanim
work=$(mktemp -d)
app=
xvfb=

stop() {
  if [ -n "$app" ]; then kill "$app" 2>/dev/null || true; wait "$app" 2>/dev/null || true; app=; fi
  if [ -n "$xvfb" ]; then kill "$xvfb" 2>/dev/null || true; wait "$xvfb" 2>/dev/null || true; xvfb=; fi
}
trap 'stop; rm -rf "$work"' EXIT

# start <screen height> <display scale> <settings beyond the common ones>
start() {
  stop
  export DISPLAY=:${CAPTURE_DISPLAY:-99}
  Xvfb "$DISPLAY" -screen 0 "1920x${1}x24" >"$work/xvfb.log" 2>&1 &
  xvfb=$!
  sleep 2
  rm -rf "$work/data"
  mkdir -p "$work/data/ophanim"
  echo "{\"schema_version\":3,\"check_updates\":false,\"guide_seen\":true$3}" >"$work/data/ophanim/settings.json"
  XDG_DATA_HOME=$work/data WINIT_X11_SCALE_FACTOR=$2 "$app_bin" >"$work/app.log" 2>&1 &
  app=$!
  sleep 14
  win=$(xdotool search --name Ophanim | tail -1)
  xdotool windowsize "$win" 1920 "$1" windowmove "$win" 0 0
  sleep 6
  # There's no window manager to give it the keys.
  xdotool windowfocus "$win"
  sleep 1
}

# The app runs on a software graphics card: every press is held long enough to be seen.
move() { xdotool mousemove "$1" "$2"; sleep 3; }
press() { xdotool mousemove "$1" "$2"; sleep 2; xdotool mousedown "$3"; sleep 0.4; xdotool mouseup "$3"; sleep 4; }
keys() { # keys <modifier> <key>
  xdotool keydown "$1"; sleep 0.3; xdotool keydown "$2"; sleep 0.3
  xdotool keyup "$2"; sleep 0.2; xdotool keyup "$1"; sleep 0.3
}
drag() {
  xdotool mousemove "$1" "$2"; sleep 1; xdotool mousedown 1; sleep 0.6
  xdotool mousemove $((($1 + $3) / 2)) $((($2 + $4) / 2)); sleep 0.6
  xdotool mousemove "$3" "$4"; sleep 0.8; xdotool mouseup 1; sleep 2
}
clear_drawing() { keys ctrl a; sleep 1; xdotool key Delete; sleep 3; }
shot() { import -window root "$work/$1.png"; }
# crop <shot> <file> <left> <top> <width> <height>
crop() {
  python3 -I -c '
import sys
from PIL import Image
src, dst, x, y, w, h = sys.argv[1:]
image = Image.open(src).convert("RGB").crop((int(x), int(y), int(x) + int(w), int(y) + int(h)))
options = {"lossless": True, "method": 6} if dst.endswith(".webp") else {"optimize": True}
image.save(dst, **options)
' "$work/$1.png" "$out/$2" "${@:3}"
}

window() {
  start 1080 1 ''
  # Over the title bar, the pen's ring isn't drawn.
  move 960 26
  sleep 3
  shot window
  crop window window.png 0 0 1920 1080
}

styles() {
  start 1080 1 ',"map":false'
  move 600 150
  local style wait
  for style in line cell clay; do
    case $style in
      cell) keys shift r; wait=30 ;;
      clay) keys shift r; wait=70 ;;
      *) wait=4 ;;
    esac
    sleep "$wait"
    shot "$style"
    # The cat, the person and the easel.
    crop "$style" "style-$style.webp" 978 218 720 862
  done
}

dial() {
  start 1080 1 ',"map":false,"ui_scale":150'
  clear_drawing
  press 732 546 2 # the Action Ring, at the pointer
  press 632 357 1 # the pen, which closes it
  press 732 546 2
  move 632 357 # its fan
  move 588 270 # Manual
  sleep 3
  shot dial
  crop dial dial.png 380 139 680 680
}

context() {
  start 1080 1 ',"map":false,"ui_scale":150'
  clear_drawing
  # A monitor, by its name: only a screen has both icons in the middle.
  press 732 546 2
  press 943 520 1
  xdotool type --delay 300 monitor
  sleep 2
  xdotool key Return
  sleep 4
  drag 732 546 1800 400 # the dial's button, out of the way
  sleep 8
  press 800 603 2 # the monitor's Context Ring
  # The monitor gets small and leaves; the ring stays.
  local _
  for _ in $(seq 60); do keys shift Down; done
  move 702 488 # Motion's fan
  sleep 3
  shot context
  crop context context-ring.png 401 187 680 680
}

minimap() {
  # At twice the scale its buttons are as large as the rings' icons; on a taller screen the
  # drawing stays below it.
  start 1600 2 ',"map_size":125,"isometric":true,"puck":[0.05,0.9]'
  move 600 300
  move 1620 380 # over the map, its buttons show
  sleep 3
  shot minimap
  crop minimap minimap.png 1208 84 680 680
}

cargo build -p ophanim-app --manifest-path "$repo/Cargo.toml"
read -ra parts <<<"${parts[*]}"
for part in "${parts[@]}"; do "$part"; done
