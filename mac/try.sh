#!/bin/bash
# Starts the app, clicks and types in it, and takes pictures. For the build machines of GitHub.
# Usage: mac/try.sh <KhotKhot.app> <folder for the pictures>
set -u
app=$1; out=$2; mkdir -p "$out"
fail=0
check() { if [ "$2" = 1 ]; then echo "ok    $1"; else echo "FAIL  $1"; fail=1; fi; }
picture() { screencapture -x "$out/$1.png"; }
csrutil status; sw_vers -productVersion
# The places of the clicks below are for the small window.
home="$HOME/Library/Application Support/khotkhot"; mkdir -p "$home"; echo '{"Size": 100}' > "$home/settings.json"
"$app/Contents/MacOS/khotkhot" > "$out/app.log" 2>&1 & id=$!
sleep 6
picture 1-start
kill -0 $id 2>/dev/null; check "it runs" $((! $?))
# Sizes and places of its windows, from the window server.
cat > /tmp/windows.swift <<'S'
import CoreGraphics
let id = Int(CommandLine.arguments[1])!
let list = CGWindowListCopyWindowInfo(.optionOnScreenOnly, kCGNullWindowID) as! [[String: Any]]
for w in list where (w["kCGWindowOwnerPID"] as! Int) == id {
  let b = w["kCGWindowBounds"] as! [String: Any]
  print(w["kCGWindowLayer"]!, b["X"]!, b["Y"]!, b["Width"]!, b["Height"]!)
}
S
cat > /tmp/act.swift <<'S'
import CoreGraphics
import Foundation
// act click x y | act key code [flags] | act move x y
let a = CommandLine.arguments
func post(_ e: CGEvent?) { e?.post(tap: .cghidEventTap); usleep(120000) }
switch a[1] {
case "key":
  let code = CGKeyCode(Int(a[2])!), flags = CGEventFlags(rawValue: a.count > 3 ? UInt64(a[3])! : 0)
  // The modifiers as keys of their own: command, shift and option.
  let held = [(55, CGEventFlags.maskCommand), (56, .maskShift), (58, .maskAlternate)].filter { flags.contains($0.1) }
  var now = CGEventFlags()
  for (key, bit) in held { now.insert(bit); let e = CGEvent(keyboardEventSource: nil, virtualKey: CGKeyCode(key), keyDown: true); e?.flags = CGEventFlags(rawValue: now.rawValue | (key == 55 ? 8 : key == 56 ? 2 : 32)); post(e) }
  defer { for (key, bit) in held.reversed() { now.remove(bit); let e = CGEvent(keyboardEventSource: nil, virtualKey: CGKeyCode(key), keyDown: false); e?.flags = now; post(e) } }
  for down in [true, false] { let e = CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: down); if flags.rawValue != 0 { e?.flags = flags }; post(e) }
default:
  let at = CGPoint(x: Double(a[2])!, y: Double(a[3])!), button: CGMouseButton = a[1] == "right" ? .right : .left
  post(CGEvent(mouseEventSource: nil, mouseType: .mouseMoved, mouseCursorPosition: at, mouseButton: .left))
  if a[1] != "move" {
    post(CGEvent(mouseEventSource: nil, mouseType: a[1] == "right" ? .rightMouseDown : .leftMouseDown, mouseCursorPosition: at, mouseButton: button))
    post(CGEvent(mouseEventSource: nil, mouseType: a[1] == "right" ? .rightMouseUp : .leftMouseUp, mouseCursorPosition: at, mouseButton: button))
  }
}
S
swiftc -O -o /tmp/windows /tmp/windows.swift 2>&1 | grep error; swiftc -O -o /tmp/act /tmp/act.swift 2>&1 | grep error
/tmp/windows $id
read -r _ X Y W H <<< "$(/tmp/windows $id | awk '$4==780' | head -1)"
echo "window at $X,$Y of ${W}x$H"
check "the window has its size" $([ "${W:-0}" = 780 ] && [ "${H:-0}" = 590 ] && echo 1 || echo 0)
seconds() { ps -o time= -p $id | awk -F: '{print $1 * 60 + $2}'; }
rests() {
  # The sound stays open for 15 seconds after a key, so that the next one is not late. Then nothing may work.
  sleep 17; local from=$(seconds); sleep 4; local to=$(seconds)
  check "it rests $1: from $from to $to seconds of work" $(echo "$from $to" | awk '{print ($2 - $1 <= 0.05)}')
}
rests "at first"
click() { /tmp/act click "$1" "$2"; sleep "${3:-1}"; }
click $((X + 645)) $((Y + 68)); picture 2-settings
# Pages are below each other, under the names of their groups.
page() { local at=(154 187 254 287 354 387 420 487 520); click $((X + 110)) $((Y + ${at[$1]})); }
page 2; click $((X + 720)) $((Y + 140)) 1.5; picture 3-strokes
/tmp/act key 40; sleep 0.3; picture 4-key
rests "with keys on the screen"
page 3; click $((X + 720)) $((Y + 140)); picture 5-pointer
for n in 0 1 4 5 6 7 8; do page $n; picture 6-page$n; done
# Each look with another keyboard, and the window's sizes.
look() { page 4; click $((X + 292 + 186 * $1)) $((Y + 220)); click $((X + 269 + 139 * $2)) $((Y + 383)); }
for n in 0 1 2; do look $n $n; click $((X + 50)) $((Y + 68)); picture 6-look$n; click $((X + 645)) $((Y + 68)); done
page 4; click $((X + 584)) $((Y + 478)); picture 6-medium
read -r _ X Y W H <<< "$(/tmp/windows $id | awk '$1==0 && $4>800' | head -1)"
# Medium is 936 wide, but no larger than the screen.
echo "medium: ${W:-0}x${H:-0}"; check "the window grows" $([ "${W:-0}" -gt 800 ] && [ "${W:-0}" -le 936 ] && echo 1 || echo 0)
click $((X + 484 * W / 780)) $((Y + 478 * W / 780))
read -r _ X Y W H <<< "$(/tmp/windows $id | awk '$4==780' | head -1)"
check "the window shrinks" $([ "${W:-0}" = 780 ] && [ "${H:-0}" = 590 ] && echo 1 || echo 0)
# The menu, from its icon.
read -r _ MX MY MW MH <<< "$(/tmp/windows $id | awk '$1==25' | head -1)"
/tmp/act right $((MX + MW / 2)) $((MY + MH / 2)); sleep 1; picture 8-menu; /tmp/windows $id
/tmp/act key 53; sleep 0.6
# Shift, Command and K are only shown.
/tmp/act key 40 1179648; sleep 0.3; picture 9-shortcut
# Option, Shift and K pause.
/tmp/act key 40 655360; sleep 1; picture 7-paused
grep -o '"Paused": [01]' "$HOME/Library/Application Support/khotkhot/settings.json"
check "the shortcut pauses" $(grep -c '"Paused": 1' "$HOME/Library/Application Support/khotkhot/settings.json")
/tmp/windows $id
rests "while paused"
click $((X + 757)) $((Y + 16))
check "closing hides the window" $([ -z "$(/tmp/windows $id | awk '$4==780')" ] && echo 1 || echo 0)
kill -0 $id 2>/dev/null; check "it still runs" $((! $?))
ps -o rss=,time= -p $id | awk '{print "memory: " int($1/1024) " MB, processor time: " $2}'
/tmp/act key 40; sleep 0.3; picture 9-typed-elsewhere
"$app/Contents/MacOS/khotkhot"; sleep 1
check "a second start brings it back" $([ -n "$(/tmp/windows $id | awk '$4==780')" ] && echo 1 || echo 0)
kill $id; cat "$out/app.log"; sleep 1
# The way people start it. It asks for its permission then.
open "$app"; sleep 5; picture 10-opened
id=$(pgrep -x khotkhot); echo "running: $id"
shown() { /tmp/windows "$id" | awk '$4==780'; }
check "it opens like other apps" $([ -n "$(shown)" ] && echo 1 || echo 0)
read -r _ X Y W H <<< "$(shown | head -1)"
click $((X + 757)) $((Y + 16)); check "it closes" $([ -z "$(shown)" ] && echo 1 || echo 0)
open "$app"; sleep 2; picture 11-again; echo "running: $(pgrep -x khotkhot)"
check "opening it again brings it back" $([ -n "$(shown)" ] && echo 1 || echo 0)
osascript -e 'quit app "KhotKhot"' & sleep 2; check "it quits when asked" $(pgrep -x khotkhot > /dev/null && echo 0 || echo 1)
exit $fail
