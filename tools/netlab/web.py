"""Pretends to be the speed test: GET /__down sends zeros, POST /__up reads everything. SPDX-License-Identifier: GPL-3.0-or-later"""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


class H(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def do_GET(self):
        n = 100_000_000
        self.send_response(200)
        self.send_header("Content-Length", str(n))
        self.end_headers()
        try:
            while n > 0:
                n -= self.wfile.write(bytes(min(n, 65536)))
        except OSError:
            self.close_connection = True

    def do_POST(self):   # Python answers "Expect: 100-continue" by itself
        n = int(self.headers.get("Content-Length", 0))
        while n > 0 and (d := self.rfile.read(min(n, 65536))):
            n -= len(d)
        self.send_response(200)
        self.send_header("Content-Length", "0")
        self.end_headers()

    def log_message(self, *a):
        pass


ThreadingHTTPServer(("0.0.0.0", 8000), H).serve_forever()
