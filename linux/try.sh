#!/bin/bash
# Starts the program on a screen in memory, types and clicks in it, records what it plays, and takes pictures.
# Usage: linux/try.sh <program> <folder for the pictures>
set -u
program=$(realpath "$1"); out=$(realpath -m "$2"); mkdir -p "$out"
export HOME=$(mktemp -d) DISPLAY=:77 XDG_RUNTIME_DIR=$(mktemp -d) XDG_CURRENT_DESKTOP=XFCE
unset WAYLAND_DISPLAY XDG_CONFIG_HOME XDG_DATA_HOME; chmod 700 "$XDG_RUNTIME_DIR"
Xvfb :77 -screen 0 1280x800x24 +extension Composite > "$out/xvfb.log" 2>&1 & screen=$!
sleep 1.5
eval "$(dbus-launch --sh-syntax)"
openbox > /dev/null 2>&1 &
picom --backend xrender > "$out/picom.log" 2>&1 &
pulseaudio --start --exit-idle-time=-1 --load="module-null-sink sink_name=ear" --load="module-native-protocol-unix" > /dev/null 2>&1
xsetroot -solid '#3a6ea5'
sleep 1
fail=0
check() { if [ "$2" = 1 ]; then echo "ok    $1"; else echo "FAIL  $1"; fail=1; fi; }
picture() { import -window root "$out/$1.png"; }
# The work of each thread while nothing happens, in hundredths of a second.
work() { cat /proc/$app/task/*/stat | awk '{print $1, $14 + $15}'; }
rests() {
  sleep 1.5; work > /tmp/from; sleep 2; work > /tmp/to
  local sum=$(join /tmp/from /tmp/to | awk '{s += $3 - $2} END {print s}')
  check "it rests $1: $sum hundredths in 2 seconds" $([ "$sum" -le 6 ] && echo 1 || echo 0)
  if [ "$sum" -gt 6 ]; then
    join /tmp/from /tmp/to | awk '$3 - $2 > 1 {print "      thread", $1 - '$app', $3 - $2}'
    sudo timeout 1 strace -f -tt -p $app -o "$out/strace-${1// /-}.txt" 2> /dev/null
  fi
}
click() { xdotool mousemove "$1" "$2"; sleep 0.3; xdotool click 1; sleep "${3:-0.7}"; }

# The places of the clicks below are for the small window.
mkdir -p "$HOME/.config/khotkhot"; echo '{"Size": 100}' > "$HOME/.config/khotkhot/settings.json"
"$program" > "$out/app.log" 2>&1 & app=$!
sleep 4
picture 1-start
kill -0 $app 2>/dev/null; check "it runs" $((! $?))
window=$(xdotool search --name '^KhotKhot$' | head -1)
eval "$(xdotool getwindowgeometry --shell "$window")"
echo "window at $X,$Y of ${WIDTH}x$HEIGHT"
check "the window has its size" $([ "$WIDTH" = 780 ] && [ "$HEIGHT" = 590 ] && echo 1 || echo 0)

rests "at first"

# The loudest sample, first while nothing happens, and then while another program is typed in.
loud() { timeout "$1" parec -d ear.monitor --format=s16le --rate=48000 --channels=2 > "$out/heard.raw" 2>/dev/null; python3 -c '
import array, sys
a = array.array("h"); a.frombytes(open(sys.argv[1], "rb").read()[:-3 // 4 * 4 or None][:len(open(sys.argv[1], "rb").read()) // 2 * 2]); print(max(map(abs, a), default=0))' "$out/heard.raw"; }
sleep 3
still=$(loud 1)
xterm -geometry 60x12+20+20 > /dev/null 2>&1 &
sleep 2
(sleep 0.6; xdotool type --delay 90 'khotkhot') &
typed=$(loud 2.2)
echo "loudness: $still while still, $typed while typing"
check "it is silent by itself" $([ "$still" -lt 50 ] && echo 1 || echo 0)
check "typing in another program is heard" $([ "$typed" -gt 1000 ] && echo 1 || echo 0)

xdotool windowactivate "$window"; sleep 0.5
xdotool keydown k; sleep 0.25; picture 2-key; xdotool keyup k
click $((X + 645)) $((Y + 68)) 1; picture 3-settings
# Pages are below each other, under the names of their groups.
page() { local at=(154 187 254 287 354 387 420 487 520); click $((X + 110)) $((Y + ${at[$1]})); }
page 2; click $((X + 720)) $((Y + 140)) 1; picture 4-strokes
(xdotool keydown ctrl; sleep 0.2; xdotool key c; sleep 0.2; xdotool keyup ctrl) & sleep 1.0; picture 5-shown; wait $! 2>/dev/null
rests "with keys on the screen"
page 3; click $((X + 720)) $((Y + 140)) 1; picture 6-pointer
rests "with a mouse highlight"
for n in 0 1 4 5 6 7 8; do page $n; picture 7-page$n; done
# Each look with another keyboard, and the window's sizes.
look() { page 4; click $((X + 292 + 186 * $1)) $((Y + 220)); click $((X + 269 + 139 * $2)) $((Y + 383)); }
for n in 0 1 2; do look $n $n; click $((X + 50)) $((Y + 68)) 1; picture 7-look$n; click $((X + 645)) $((Y + 68)) 1; done
page 4; click $((X + 584)) $((Y + 478)) 1; picture 7-medium
wide=$(xdotool getwindowgeometry --shell "$window" | tr '\n' ' ')
echo "medium: $wide"; check "the window grows" $([[ "$wide" == *"WIDTH=936 HEIGHT=708"* ]] && echo 1 || echo 0)
eval "$(xdotool getwindowgeometry --shell "$window")"
click $((X + 484 * 6 / 5)) $((Y + 478 * 6 / 5)) 1
eval "$(xdotool getwindowgeometry --shell "$window")"
check "the window shrinks" $([ "$WIDTH" = 780 ] && [ "$HEIGHT" = 590 ] && echo 1 || echo 0)
before=$(xprop -id "$window" _NET_FRAME_EXTENTS WM_STATE | tr '\n' ' ')
xdotool key --window "$window" Escape; sleep 0.5
# Moved by its own title bar.
xdotool mousemove $((X + 300)) $((Y + 10)) mousedown 1; sleep 0.2; xdotool mousemove_relative --sync 60 40; sleep 0.2; xdotool mousemove_relative --sync 20 20; sleep 0.3; xdotool mouseup 1; sleep 0.5
eval "$(xdotool getwindowgeometry --shell "$window" | sed 's/^X=/NX=/; s/^Y=/NY=/')"
echo "moved from $X,$Y to $NX,$NY"
check "the title bar moves the window" $([ "$NX" -gt $((X + 40)) ] && echo 1 || echo 0)
picture 8-moved
# Alt+Shift+K pauses.
xdotool key alt+shift+k; sleep 0.8; picture 9-paused
paused=$(python3 -c 'import json,glob; print(json.load(open(glob.glob("'"$HOME"'/.config/khotkhot/settings.json")[0]))["Paused"])' 2>/dev/null)
check "the shortcut pauses" $([ "$paused" = 1 ] && echo 1 || echo 0)
xdotool key alt+shift+k; sleep 0.3
# The close button only hides it, and a second start brings it back.
click $((NX + 757)) $((NY + 16)) 1
xdotool search --onlyvisible --name '^KhotKhot$' > /dev/null; check "closing hides the window" $?
kill -0 $app 2>/dev/null; check "it goes on after closing" $((! $?))
rests "while closed"
timeout 5 "$program"; sleep 1
xdotool search --onlyvisible --name '^KhotKhot$' > /dev/null; check "a second start brings it back" $((! $?))
picture 10-back
rests "at the end"
ps -o rss=,time= -p $app | awk '{print "memory: " int($1/1024) " MB, processor time: " $2}'
kill $app; sleep 0.5
cat "$out/app.log"
rm -f "$out/heard.raw"
kill $screen
exit $fail
