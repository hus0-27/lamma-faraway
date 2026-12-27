"""Stands in for the website when the build tests the app's own update.

    python scripts/pretend-site.py KIND FILE [SEAL]     (KIND: windows, mac-arm or android)

It hands out FILE and passes on SEAL: a release.seal.json made for FILE with a key the app under
test was built to accept (LAMMA_SEAL_TEST_KEY), by

    cargo run --release -p lamma_core --example seal -- make KEY-FILE FOLDER --as-version 99.0.0 --yes FILE

Without SEAL it answers as the website did before releases were sealed, which no Lamma takes for a
new version. Point the app at it with LAMMA_UPDATES=http://127.0.0.1:8899 (on a phone:
android/README.md, "Updates").
"""
import hashlib, http.server, json, sys

kind, data = sys.argv[1], open(sys.argv[2], "rb").read()
answer = {"version": "v99.0.0", "notes": ["A test"], "files": {kind: {"version": "99.0.0", "size": len(data), "sha256": hashlib.sha256(data).hexdigest()}}}
if len(sys.argv) > 3:
    answer.update(json.load(open(sys.argv[3], encoding="utf-8")))


class Site(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        body = json.dumps(answer).encode() if self.path == "/api/release" else data if self.path == "/get/" + kind else None
        self.send_response(200 if body else 404)
        self.send_header("Content-Length", str(len(body or b"")))
        self.end_headers()
        self.wfile.write(body or b"")


http.server.ThreadingHTTPServer(("127.0.0.1", 8899), Site).serve_forever()
