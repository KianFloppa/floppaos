#!/bin/bash
# The report about a problem: what it holds, that it says nothing about who sends it, and the way through a terminal. Sends only to a server of its own.
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail; cd "$(dirname "$0")"; T="$(mktemp -d)"; trap 'kill ${S:-} 2>/dev/null || true; rm -rf "$T"' EXIT
python3 - <<'P'
import importlib.machinery, importlib.util
l=importlib.machinery.SourceFileLoader("report","./report"); r=importlib.util.module_from_spec(importlib.util.spec_from_loader("report",l)); l.exec_module(r)
no=lambda t: r.without_names(t,{"Kian","kian","Mein WLAN 5G","kians-pc"})
for a,b in ((r"C:\Users\Kian E\x /home/kian/y","C:\\Users\\(name)\\x /home/(name)/y"),("Auto Mein WLAN 5G on kians-pc","Auto (name) on (name)"),("SSID='Haus 7' ok","SSID=(name) ok"),
            ("from 192.168.178.20 to 1.1.1.1 version 610.43.02","from (address) to (address) version 610.43.02"),("aa:bb:cc:0d:1e:2f fe80::1ff:fe23:4567:890a","(address) (address)"),("a.b@mail.de getty@tty1.service","(mail) getty@tty1.service"),
            ("token=abc123 Serial: S6XY","token=(hidden) Serial: (hidden)"),("0000:01:00.0 at 20:07:33 id 6c69626f-6273-4c00-9d88-c5136d61696e","0000:01:00.0 at 20:07:33 id (id)"),("floppaos-common 1.0.6.38-1, x","floppaos-common 1.0.6.38-1, x"),("Linux 7.3.11.4 NVRM: Xid (PCI:0000:01:00): 79","Linux (address) NVRM: Xid (PCI:0000:01:00): 79")):
    assert no(a)==b,(a,no(a),b)
s=r.short("\n".join(f"Dec 27 20:07:{i:02d} pc kernel: amdgpu 0x{i:x} ring {i} timeout" for i in range(50))+"\nDec 27 20:08:00 pc x: other"); assert s.count("\n")==1 and "(50 times)" in s,s
t=r.compose("problem","The picture is black"*3); print(t[:200]); assert t.startswith("FloppaOS ") and "== Graphics" in t and "The picture is black" in t and len(t.encode())<=r.MOST
assert "TypeError" not in t and "Error:" not in t, t
P
cat >"$T/server.py" <<'P'
import http.server,sys
class H(http.server.BaseHTTPRequestHandler):
    def do_POST(s): open(sys.argv[1],"wb").write(s.rfile.read(int(s.headers["Content-Length"]))); s.send_response(200); s.end_headers(); s.wfile.write(b"ABC234\n")
    def log_message(s,*a): pass
h=http.server.HTTPServer(("127.0.0.1",0),H); print(h.server_port,flush=True); h.serve_forever()
P
python3 "$T/server.py" "$T/got" >"$T/port" & S=$!; sleep 1; export FLOPPAOS_REPORT_TO="http://127.0.0.1:$(cat "$T/port")/"; ln -s "$PWD/report" "$T/floppaos-report"
printf 'No sound\nn\n' | python3 "$T/floppaos-report" | tail -1 | grep -q "Nothing was sent"; [ ! -e "$T/got" ]
printf 'No sound\ny\n' | python3 "$T/floppaos-report" | tail -1 | grep -q "Its number: ABC234"; grep -q "No sound" "$T/got"
echo "a page" | python3 report update | python3 -c 'import json,sys; assert "== PC" in json.load(sys.stdin)["report"]'
echo "FloppaOS shown text" | python3 report --send | grep -q ABC234; grep -qx "FloppaOS shown text" "$T/got"
echo ok
