#!/bin/bash
# The report about a problem: what it holds, that it says nothing about who sends it, and the way through a terminal. Sends only to a server of its own.
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail; cd "$(dirname "$0")"; T="$(mktemp -d)"; trap 'kill ${S:-} 2>/dev/null || true; rm -rf "$T"' EXIT
R="${1:-$T/report}"; [ -n "${1:-}" ] || rustc --edition 2024 -o "$R" report.rs
echo "The picture is black" | "$R" problem | python3 -c 'import json,sys; t=json.load(sys.stdin)["report"]; print(t[:200]); assert t.startswith("FloppaOS ") and "== Graphics" in t and "The picture is black" in t and len(t.encode())<=48000, t'
cat >"$T/server.py" <<'P'
import http.server,sys
class H(http.server.BaseHTTPRequestHandler):
    def do_POST(s): open(sys.argv[1],"wb").write(s.rfile.read(int(s.headers["Content-Length"]))); s.send_response(200); s.end_headers(); s.wfile.write(b"ABC234\n")
    def log_message(s,*a): pass
h=http.server.HTTPServer(("127.0.0.1",0),H); print(h.server_port,flush=True); h.serve_forever()
P
python3 "$T/server.py" "$T/got" >"$T/port" & S=$!; sleep 1; export FLOPPAOS_REPORT_TO="http://127.0.0.1:$(cat "$T/port")/"; ln -s "$(realpath "$R")" "$T/floppaos-report"
printf 'No sound\nn\n' | "$T/floppaos-report" | tail -1 | grep -q "Nothing was sent"; [ ! -e "$T/got" ]
printf 'No sound\ny\n' | "$T/floppaos-report" | tail -1 | grep -q "Its number: ABC234"; grep -q "No sound" "$T/got"
echo "a page" | "$R" update | python3 -c 'import json,sys; assert "== PC" in json.load(sys.stdin)["report"]'
echo "FloppaOS shown text" | "$R" --send | grep -q ABC234; grep -qx "FloppaOS shown text" "$T/got"
FLOPPAOS_REPORT_TO=http://127.0.0.1:9/ "$R" --send <<<x | grep -q '"sent": "", "unsent": "It could not be sent: '
echo ok
