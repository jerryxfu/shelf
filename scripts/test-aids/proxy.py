# Stands between Shelf and LM Studio: writes down each question (its file, when, how many at once), passes it on.
import json, sys, time, threading, urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
LOG = sys.argv[1]; T0 = time.time(); inflight = 0; lock = threading.Lock()
def log(line):
    with lock, open(LOG, "a") as f: f.write("%6.2f %s\n" % (time.time() - T0, line))
class H(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.0"
    def log_message(self, *a): pass
    def pass_on(self, body):
        global inflight
        req = urllib.request.Request("http://localhost:1234" + self.path, data=body, headers={"Content-Type": "application/json"} if body else {})
        with urllib.request.urlopen(req, timeout=300) as r: data = r.read()
        self.send_response(200); self.send_header("Content-Type", "application/json"); self.send_header("Content-Length", str(len(data))); self.end_headers(); self.wfile.write(data)
        return data
    def do_GET(self): self.pass_on(None)
    def do_POST(self):
        global inflight
        body = self.rfile.read(int(self.headers["Content-Length"]))
        q = json.loads(body); user = q["messages"][1]["content"]; name = user.split("\n")[0]
        with lock: inflight += 1; n = inflight
        log("ASK  %s (at once: %d, letters: %d)" % (name, n, len(user)))
        t = time.time()
        try:
            data = self.pass_on(body)
            m = json.loads(data)["choices"][0]["message"]; a = m.get("content") or m.get("reasoning_content")
            log("SAID %s -> %s (%.1f s)" % (name, a.replace("\n", " ")[:110], time.time() - t))
        finally:
            with lock: inflight -= 1
ThreadingHTTPServer(("127.0.0.1", 1299), H).serve_forever()
