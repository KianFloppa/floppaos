#!/bin/bash
# Test of the updater with a pretend helper: a normal update, one whose watcher was killed in the middle, and one that failed.
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
cd "$(dirname "$0")"; T="$(mktemp -d)"; trap 'rm -rf "$T"' EXIT
sh -n update-system
export XDG_RUNTIME_DIR="$T" FLOPPAOS_UPDATE_LOG="$T/log" FLOPPAOS_UPDATE_LOCK="$T/lock" FLOPPAOS_UPDATE_RESULT="$T/result" FLOPPAOS_UPDATE_BYTES="$T/bytes" FLOPPAOS_RESTART_NEEDED="$T/restart" FLOPPAOS_UPDATE_HELPER="$T/helper"
mkdir "$T/bin"; printf '#!/bin/sh\nexec "$@"\n' > "$T/bin/pkexec"
cat > "$T/helper" <<H
#!/bin/sh
exec 8>"$T/lock"; flock -w 5 8 || exit 1
rm -f "$T/result"; trap 'c=\$?; echo \$c > "$T/result"; exit \$c' EXIT
exec > "$T/log" 2>&1
printf 'Packages (1) a-1\n\nTotal Download Size: 5.00 MiB\n'; sleep 2; echo 'upgrading a...'; exit \$(cat "$T/code")
H
chmod +x "$T/helper" "$T/bin/pkexec"; export PATH="$T/bin:$PATH"; P="${PYTHON:-python3}"
is() { if [ "$2" = "$3" ]; then echo "ok $1"; else echo "FAIL $1: '$2' instead of '$3'"; exit 1; fi; }
up() { "$P" floppaos-update --install "$@" > "$T/out" && echo 0 || echo $?; }
echo 0 > "$T/code"; is "a normal update" "$(up)" 0; is "and it says how far it is" "$(grep -c 'Installing 1 of 1' "$T/out")" 1
"$P" floppaos-update --install > "$T/first" & w=$!; sleep 1; kill -9 $w; is "the watcher is gone, the update still runs" "$("$P" floppaos-update --facts | grep -c '"running": true')" 1
is "it is followed again" "$(up --follow)" 0; is "to the end" "$(grep -c 'upgrading a' "$T/out")" 1
"$P" floppaos-update --install > "$T/first" & w=$!; sleep 1; kill -9 $w; sleep 2.5; is "ended while nobody watched: it went well" "$(up --follow)" 0
echo 3 > "$T/code"; is "one that failed says so" "$(up)" 3; is "also to who comes later" "$(up --follow)" 3
"$P" floppaos-update --install > "$T/first" & sleep 1; is "pressing Update twice follows the first one" "$(up)" 3
rm "$T/result"; is "nothing to follow" "$(up --follow)" 1
