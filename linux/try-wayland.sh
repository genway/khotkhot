#!/bin/bash
# Presses keys on a keyboard that the kernel makes up, and looks whether the program notices them the way it does in
# Wayland. Needs python3-evdev, and may use sudo. Start it with xvfb-run and dbus-run-session.
# Usage: linux/try-wayland.sh <program> <folder>
set -u
program=$(realpath "$1"); out=$(realpath "$2"); fail=0
check() { if [ "$2" = 1 ]; then echo "ok    $1"; else echo "FAIL  $1"; fail=1; fi; }
sudo modprobe uinput || { echo "no uinput here"; exit 0; }
cat > /tmp/press.py <<'P'
import sys, time
from evdev import UInput, ecodes as e
board = UInput(name="Test keyboard")
time.sleep(float(sys.argv[1]))
for word in sys.argv[2:]:
    keys = [getattr(e, "KEY_" + key) for key in word.split("+")]
    for key in keys: board.write(e.EV_KEY, key, 1); board.syn(); time.sleep(0.05)
    for key in reversed(keys): board.write(e.EV_KEY, key, 0); board.syn(); time.sleep(0.05)
    time.sleep(0.4)
P
home=$(mktemp -d)
start() { sudo env -u XDG_CONFIG_HOME -u XDG_DATA_HOME DISPLAY="$DISPLAY" XAUTHORITY="${XAUTHORITY:-}" HOME="$home" XDG_RUNTIME_DIR="$home" WAYLAND_DISPLAY=none XDG_SESSION_TYPE=wayland "$@"; }
sudo -E python3 /tmp/press.py 5 K H O T LEFTALT+LEFTSHIFT+K & keys=$!
sleep 1.5
# As root, which may read the keyboard like the members of the group "input".
start timeout -s KILL 12 "$program" > "$out/wayland.log" 2>&1 &
wait $keys; sleep 1
import -window root "$out/wayland.png"
paused=$(sudo python3 -c 'import json; print(json.load(open("'"$home"'/.config/khotkhot/settings.json"))["Paused"])')
check "the shortcut works from the keyboard itself" $([ "$paused" = 1 ] && echo 1 || echo 0)
cat "$out/wayland.log"
# Without permission, the window tells what to do.
env -u XDG_CONFIG_HOME HOME="$(mktemp -d)" XDG_RUNTIME_DIR="$(mktemp -d)" WAYLAND_DISPLAY=none XDG_SESSION_TYPE=wayland timeout -s KILL 6 "$program" & sleep 4
import -window root "$out/wayland-asks.png"
wait
exit $fail
