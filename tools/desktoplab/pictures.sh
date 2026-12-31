#!/bin/bash
# pictures.sh FOLDER: writes the pictures into the log, small enough to be read there. SPDX-License-Identifier: GPL-3.0-or-later
command -v convert >/dev/null || sudo apt-get install -y -qq imagemagick >/dev/null
find "$1" -name '*.png' | sort | head -${MOST:-40} | while read -r f; do
  convert "$f" -resize '1920x>' -quality 82 /tmp/p.jpg && echo "PIC $(realpath --relative-to="$1" "$f" | tr '/ ' '--' | sed 's/\.png$//') $(base64 -w0 /tmp/p.jpg)"
done; exit 0
