"""Stands in for the website when the build tests the app's own update.

    python scripts/pretend-site.py KIND FILE [VERSION]     (KIND: windows, mac-arm or android)

It says FILE is version 99.0.0, or VERSION. Point the app at it with LAMMA_UPDATES=http://127.0.0.1:8899
(on a phone: android/README.md, "Updates").
"""
import hashlib, http.server, json, sys

kind, data = sys.argv[1], open(sys.argv[2], "rb").read()
version = sys.argv[3] if len(sys.argv) > 3 else "99.0.0"
answer = {"version": "v" + version, "notes": ["A test"], "files": {kind: {"version": version, "size": len(data), "sha256": hashlib.sha256(data).hexdigest()}}}


class Site(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        body = json.dumps(answer).encode() if self.path == "/api/release" else data if self.path == "/get/" + kind else None
        self.send_response(200 if body else 404)
        self.send_header("Content-Length", str(len(body or b"")))
        self.end_headers()
        self.wfile.write(body or b"")


http.server.ThreadingHTTPServer(("127.0.0.1", 8899), Site).serve_forever()
