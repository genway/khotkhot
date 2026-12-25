#!/bin/bash
# Installs a .flatpak for this user, starts it on a screen in memory, and takes a picture.
# Usage: xvfb-run -a dbus-run-session linux/try-flatpak.sh <file> <folder for the picture>
set -eu
id=io.github.genway.khotkhot
flatpak install --user -y --noninteractive "$1" > /dev/null
flatpak run --command=sh $id -c 'for tool in curl pactl gio xdg-open; do command -v $tool || echo "without $tool"; done'
flatpak run $id > "$2/flatpak.log" 2>&1 &
sleep 6
import -window root "$2/flatpak.png"
cat "$2/flatpak.log"
flatpak ps --columns=application | grep $id
flatpak kill $id
