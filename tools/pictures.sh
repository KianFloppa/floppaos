#!/bin/sh
# Makes the pictures of the README (docs/) from the real output on the pretend systems of tools/pretend.py. SPDX-License-Identifier: GPL-3.0-or-later
set -e
cd "$(dirname "$0")/.."
cargo build --release --locked
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT; mkdir -p docs "$tmp/home"
python3 tools/pretend.py "$tmp"
run() { env -i PATH="$PATH" HOME="$tmp/home" USER=sam XDG_SESSION_TYPE=wayland FLOPPAFETCH_ROOT="$tmp/$1" XDG_CURRENT_DESKTOP="$2" target/release/floppafetch --color $3; }
run arch KDE | python3 tools/png.py '[sam@desk ~]$ floppafetch' docs/floppafetch.png
run fedora GNOME '--picture example/balloon.png' | python3 tools/png.py 'sam@laptop ~ % floppafetch --picture balloon.png' docs/own-picture.png
run fedora GNOME '--letters' | python3 tools/png.py 'sam@laptop ~ % floppafetch --letters' docs/letters.png
ls -l docs
