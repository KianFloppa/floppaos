#!/bin/bash
# Tests taskbar.rs with a pretend taskbar: a normal one and one that hangs. SPDX-License-Identifier: GPL-3.0-or-later
set -u; cd "$(dirname "$0")"; T=$(mktemp -d); trap 'pkill -9 -f "$T/plasmashell"; rm -rf "$T"' EXIT; export T PATH="$T/bin:$PATH"; mkdir "$T/bin"
rustc --edition 2024 -D warnings -C opt-level=s -C strip=symbols -o "$T/taskbar" taskbar.rs || exit 1
printf '#include <signal.h>\n#include <unistd.h>\nint main(int c, char **v) { if (c > 1) signal(SIGTERM, SIG_IGN); for (;;) pause(); }\n' | cc -x c - -o "$T/plasmashell"
# "restart" asks the old one to go and starts a new one once it has gone, as systemd does
cat > "$T/bin/systemctl" <<'S'
#!/bin/bash
echo "$*" >> "$T/log"; case "$*" in *restart*) ;; *) exit 0 ;; esac
( p=$(cat "$T/pid"); kill $p; while [ -d /proc/$p ]; do sleep 0.05; done; setsid "$T/plasmashell" & echo $! > "$T/pid" ) > /dev/null 2>&1 &
S
chmod +x "$T/bin/systemctl"; bad=0
for how in "" hangs; do
  ( setsid "$T/plasmashell" $how & echo $! > "$T/pid" ); sleep 0.2; old=$(cat "$T/pid"); a=$(date +%s%N); "$T/taskbar"; rc=$?; ms=$(( ($(date +%s%N) - a) / 1000000 ))
  if [ $rc = 0 ] && [ ! -d /proc/$old ] && [ -d "/proc/$(cat "$T/pid")" ] && [ $ms -lt 7000 ]; then echo "ok ${how:-normal}: a new taskbar after $ms ms"; else echo "FAIL ${how:-normal}: $rc after $ms ms"; bad=1; fi
  kill -9 "$(cat "$T/pid")"
done
: > "$T/log"; "$T/taskbar" after-reset; [ -s "$T/log" ] && { echo "FAIL restarted without a reset of the card"; bad=1; } || echo "ok no reset of the card: nothing happens"
exit $bad
