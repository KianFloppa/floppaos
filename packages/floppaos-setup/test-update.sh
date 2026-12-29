#!/bin/bash
# Test of the updater with a pretend helper: a normal update, one whose watcher was killed in the middle, and one that failed.
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
cd "$(dirname "$0")"; T="$(mktemp -d)"; trap 'rm -rf "$T"' EXIT
sh -n update-system
U="${1:-$T/update}"; [ -n "${1:-}" ] || rustc --edition 2024 -o "$U" update.rs
export XDG_RUNTIME_DIR="$T" FLOPPAOS_UPDATE_LOG="$T/log" FLOPPAOS_UPDATE_LOCK="$T/lock" FLOPPAOS_UPDATE_RESULT="$T/result" FLOPPAOS_UPDATE_BYTES="$T/bytes" FLOPPAOS_RESTART_NEEDED="$T/restart" FLOPPAOS_UPDATE_HELPER="$T/helper"
mkdir "$T/bin"; printf '#!/bin/sh\nexec "$@"\n' > "$T/bin/pkexec"
cat > "$T/helper" <<H
#!/bin/sh
exec 8>"$T/lock"; flock -w 5 8 || exit 1
rm -f "$T/result"; trap 'c=\$?; echo \$c > "$T/result"; exit \$c' EXIT
exec > "$T/log" 2>&1
printf 'Packages (1) a-1\n\nTotal Download Size: 5.00 MiB\n'; sleep 2; echo 'upgrading a...'; exit \$(cat "$T/code")
H
chmod +x "$T/helper" "$T/bin/pkexec"; export PATH="$T/bin:$PATH"
is() { if [ "$2" = "$3" ]; then echo "ok $1"; else echo "FAIL $1: '$2' instead of '$3'"; exit 1; fi; }
up() { "$U" --install "$@" > "$T/out" && echo 0 || echo $?; }
echo 0 > "$T/code"; is "a normal update" "$(up)" 0; is "and it says how far it is" "$(grep -c 'Installing 1 of 1' "$T/out")" 1
"$U" --install > "$T/first" & w=$!; sleep 1; kill -9 $w; is "the watcher is gone, the update still runs" "$("$U" --facts | grep -c '"running": true')" 1
is "it is followed again" "$(up --follow)" 0; is "to the end" "$(grep -c 'upgrading a' "$T/out")" 1
"$U" --install > "$T/first" & w=$!; sleep 1; kill -9 $w; sleep 2.5; is "ended while nobody watched: it went well" "$(up --follow)" 0
echo 3 > "$T/code"; is "one that failed says so" "$(up)" 3; is "also to who comes later" "$(up --follow)" 3
"$U" --install > "$T/first" & sleep 1; is "pressing Update twice follows the first one" "$(up)" 3
rm "$T/result"; is "nothing to follow" "$(up --follow)" 1
# Apps that updated their own copy are not offered again
sum() { sha256sum "$1" | cut -d' ' -f1; }
export XDG_DATA_HOME="$T/share" XDG_STATE_HOME="$T/state" CHECKUPDATES_DB="$T/lists"; A="$T/share/floppaos/apps/FinalsData-linux-x86_64"; mkdir -p "$T/lists/sync" "$(dirname "$A")"
printf '#!/bin/sh\nprintf "floppaos-finals-data 1.13-1 -> 1.15-1\\n%%b" "$(cat %s/more)"\n' "$T" > "$T/bin/checkupdates"; chmod +x "$T/bin/checkupdates"; : > "$T/more"
offer() { mkdir -p "$T/d/floppaos-finals-data-1.15-1"; printf '%%BUILDDATE%%\n%s\n\n%%PROVIDES%%\napp-build-floppaos-finals-data=%s\n' "$1" "$2" > "$T/d/floppaos-finals-data-1.15-1/desc"; tar -C "$T/d" -czf "$T/lists/sync/floppaos.db" floppaos-finals-data-1.15-1; }
found() { "$U" --check | tail -n 1 | python3 -c 'import json,sys; d=json.load(sys.stdin); print(d["found"], d["names"])'; }
now=$(date +%s); echo v13 > "$A"; sum "$A" > "$A.packaged"; offer $((now - 60)) 1234
is "the copy is as it came: offered" "$(found)" "some FINALS-DATA"
echo v15 > "$A"; offer $((now + 60)) "$(sum "$A")"; is "the app fetched the same build itself: not offered" "$(found)" "none "
offer $((now - 60)) 1234; is "the app fetched a newer one: not offered" "$(found)" "none "
offer $((now + 60)) 1234; is "a newer build came out since: offered" "$(found)" "some FINALS-DATA"
offer $((now - 60)) 1234; echo 'mesa 1-1 -> 2-1\n' > "$T/more"; is "only the others are named" "$(found)" "some Graphics driver"
rm "$A"; is "never opened by this user: offered" "$(found)" "some FINALS-DATA, Graphics driver"
is "the answer is kept for the next time the page opens" "$("$U" --facts | grep -c '"found": "some"')" 1
# looking says what it does meanwhile
printf '#!/bin/sh\nsleep 1; head -c 3000000 /dev/zero > "$CHECKUPDATES_DB/sync/extra.db.part"; sleep 1; rm "$CHECKUPDATES_DB/sync/extra.db.part"; exit 2\n' > "$T/bin/checkupdates"
is "it says what it loads" "$("$U" --check | grep -c 'step": "Loading the package lists: 2.9 MB"\|step": "Asking\|found": "none"')" 3
printf '#!/bin/sh\n[ -e "%s/twice" ] && exit 2; : > "%s/twice"; exit 1\n' "$T" "$T" > "$T/bin/checkupdates"; export FLOPPAOS_UPDATE_WAIT=0.1
is "it tries again by itself" "$("$U" --check | grep -c 'Trying again\|found": "none"')" 2
# and run-app keeps the newer one of the two
sed "s|/usr/lib/floppaos/apps|$T/apps|" run-app > "$T/run-app"; mkdir -p "$T/apps"; S="$T/apps/App"; H="$T/share/x/App"
pack() { printf '#!/bin/sh\necho %s\n' "$1" > "$S"; touch -d "$2" "$S"; sum "$S" > "$S.sha256"; }; run() { sh "$T/run-app" App data:x; }
pack 1 '3 hours ago'; is "first start" "$(run)" 1; pack 2 '2 hours ago'; is "a newer package" "$(run)" 2
printf '#!/bin/sh\necho 4\n' > "$H"; touch -d '1 hour ago' "$H"; is "updated itself" "$(run)" 4
pack 3 '90 minutes ago'; is "an older package does not put it back" "$(run)" 4; is "nor at the next start" "$(run)" 4; pack 5 '1 minute ago'; is "a newer one does" "$(run)" 5
