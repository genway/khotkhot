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
    if word == "WAIT": time.sleep(3); continue
    keys = [getattr(e, "KEY_" + key) for key in word.split("+")]
    for key in keys: board.write(e.EV_KEY, key, 1); board.syn(); time.sleep(0.05)
    for key in reversed(keys): board.write(e.EV_KEY, key, 0); board.syn(); time.sleep(0.05)
    time.sleep(0.4)
P
start() { env -u XDG_CONFIG_HOME -u XDG_DATA_HOME HOME="$1" XDG_RUNTIME_DIR="$1" WAYLAND_DISPLAY=none XDG_SESSION_TYPE=wayland timeout -s KILL "$2" "$program"; }
sudo python3 /tmp/press.py 6 K H O T LEFTALT+LEFTSHIFT+K WAIT &
sleep 1.5
# Without permission, the window tells what to do.
sudo chmod 600 /dev/input/event*
start "$(mktemp -d)" 3 & sleep 2.5
import -window root "$out/wayland-asks.png"
# With it, like for the members of the group "input".
sudo chmod 666 /dev/input/event*
sleep 0.6; home=$(mktemp -d); start "$home" 9 & sleep 7.5
import -window root "$out/wayland.png"
paused=$(python3 -c 'import json; print(json.load(open("'"$home"'/.config/khotkhot/settings.json"))["Paused"])')
check "the shortcut works from the keyboard itself" $([ "$paused" = 1 ] && echo 1 || echo 0)
exit $fail
