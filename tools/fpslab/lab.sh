#!/usr/bin/env bash
# Does fps.rs count exactly the pictures of the game, whatever else shows some? With a pretend X server and pretend games (game.rs).
# SPDX-License-Identifier: GPL-3.0-or-later
set -uo pipefail
cd "$(dirname "$0")/../.."; T=$(mktemp -d); bad=0
rustc --edition 2024 -O -D warnings -o "$T/fps" packages/floppaos-setup/fps.rs && rustc --edition 2024 -O -o "$T/game" tools/fpslab/game.rs || exit 1
export DISPLAY=:97; Xvfb :97 -screen 0 1920x1080x24 >/dev/null 2>&1 & X=$!; sleep 1.5
is() { local got; got=$("$T/fps"); if python3 -c "import json,sys; f=json.loads(sys.argv[1]).get('fps'); w=sys.argv[2]; sys.exit(0 if (f is None if w=='none' else f is not None and abs(f-float(w))<=max(1,float(w)*.02)) else 1)" "$got" "$2"; then echo "ok    $1 ($got)"; else echo "FAIL  $1: $got, not $2"; bad=1; fi; }
is "no game" none
"$T/game" 400 60 firefox & O=$!; sleep 0.3; is "only another program" none
for r in 60 143 280; do "$T/game" $r 4 & G=$!; sleep 0.6; is "a game limited to $r, next to a faster program" $r; wait $G; done
"$T/game" 90 4 Discovery.exe & G=$!; sleep 0.5; is "a game without Steam" 90; kill $G
kill $O $X; rm -r "$T"; exit $bad
