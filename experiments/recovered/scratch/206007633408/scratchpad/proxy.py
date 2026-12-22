"""Serve a test copy of trainctl.html at / and pass /api/* and /viewer through to the live server."""
import http.server, sys, urllib.request
PAGE, UP = sys.argv[1], "http://127.0.0.1:8765"
class H(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def go(self, body=None):
        if self.path.split("?")[0] in ("/", "/index.html"):
            b = open(PAGE, "rb").read(); self.send_response(200); self.send_header("Content-Type", "text/html; charset=utf-8")
        else:
            req = urllib.request.Request(UP + self.path, data=body, method=self.command,
                                         headers={k: v for k, v in self.headers.items() if k.lower() in ("x-token", "content-type")})
            try:
                with urllib.request.urlopen(req, timeout=60) as r: b, code, ct = r.read(), r.status, r.headers.get("Content-Type", "")
            except urllib.error.HTTPError as e: b, code, ct = e.read(), e.code, e.headers.get("Content-Type", "")
            self.send_response(code); self.send_header("Content-Type", ct)
        self.send_header("Content-Length", str(len(b))); self.end_headers(); self.wfile.write(b)
    def do_GET(self): self.go()
    def do_POST(self): self.go(self.rfile.read(int(self.headers.get("Content-Length", 0))))
http.server.ThreadingHTTPServer(("127.0.0.1", 8797), H).serve_forever()
