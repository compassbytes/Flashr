#!/usr/bin/env python3
"""Flashr Client against the FlashrNet server, both for real on this PC: page, download, connecting with a code, sending a job.
   python3 tools/try_client.py <flashr program>     Linux: as root (network ports). Nothing is installed."""
import json, os, queue, re, socket, subprocess, sys, tempfile, threading, time, urllib.request
EXE = os.path.abspath(sys.argv[1]); PORT = 18080; IP = "127.0.0.1"
def local(q):
    with socket.create_connection((IP, 47811), 5) as c:
        c.sendall(f"FLASHR {q}\n".encode()); b = b""
        while d := c.recv(65536): b += d
    return json.loads(b)
def until(what, f, secs=40):
    end = time.time() + secs
    while time.time() < end:
        try:
            if r := f(): print("ok  ", what); return r
        except (OSError, ValueError): pass
        time.sleep(.3)
    raise SystemExit(f"FAILED: {what}")
class Server:
    def __init__(s, clients):
        s.p = subprocess.Popen([EXE, "--netserver"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
        s.seen, s.paired = {}, None
        s.say({"ip": IP, "port": PORT, "items": [], "clients": clients, "client_exe": EXE}); threading.Thread(target=s.read, daemon=True).start()
    def say(s, v): s.p.stdin.write(json.dumps(v) + "\n"); s.p.stdin.flush()
    def read(s):
        for l in s.p.stdout:
            v = json.loads(l)
            if v["ev"] == "seat": s.seen[v["seat"]["id"]] = v["seat"]
            elif v["ev"] == "paired": s.paired = v["client"]
            elif v["ev"] in ("log", "error"): print("    ", v["msg"])
    def stop(s): s.say({"cmd": "stop"}); s.p.wait(20)
def get(p): return urllib.request.urlopen(f"http://{IP}:{PORT}/{p}", timeout=10)
with tempfile.TemporaryDirectory() as d:
    env = {**os.environ, "FLASHR_CLIENT_DIR": d}
    start = lambda: subprocess.Popen([EXE, "--client-agent"], env=env)
    srv, agent = Server([]), start()
    try:
        page = until("the page for a laptop", lambda: get("client").read().decode())
        link = re.search(r'href="/(client/[^"]+\.exe)"', page)[1]; r = get(link)
        assert r.headers["Content-Disposition"] == f'attachment; filename="Flashr-Client {IP}-{PORT}.exe"' and int(r.headers["Content-Length"]) == os.path.getsize(EXE); print("ok   the download")
        until("the client answers", lambda: local("state")); assert not local("server nonsense")["server"]
        local(f"server {IP}:{PORT}")
        code = until("a code on the laptop", lambda: local("state")["code"])
        seat = until("the same code on the server", lambda: next((x for x in srv.seen.values() if x["code"] == code), None))
        srv.say({"cmd": "client-job", "id": seat["id"], "job": {"no": 1, "drivers": True}}); time.sleep(3); assert not local("state")["paired"]
        srv.say({"cmd": "client-ok", "id": seat["id"]})
        until("connected", lambda: local("state")["paired"] and srv.paired); assert not local("state")["code"]
        assert local("server 10.9.9.9:80")["server"] == f"{IP}:{PORT}"; print("ok   a connected laptop stays with its server")
        key = srv.paired; srv.stop(); until("offline", lambda: not local("state")["online"])
        srv = Server([key]); until("back after a restart of the server", lambda: local("state")["online"])
        agent.kill(); agent.wait(); agent = start(); until("back after a restart of the laptop", lambda: local("state")["online"] and local("state")["paired"])
        srv.say({"cmd": "client-help", "id": key["id"], "code": "ABC123"}); until("the code to look along", lambda: local("state")["help"] == "ABC123"); assert not local("helped")["help"]
        srv.say({"cmd": "client-job", "id": key["id"], "job": {"no": 7, "drivers": True, "bios": False, "apps": [{"id": "x & calc", "name": "no"}]}})
        rep = until("the job arrives and ends", lambda: (x := srv.seen[key["id"]]["report"])["job"] == 7 and x["step"] in ("done", "restart") and x, 900)
        print("    ", json.dumps(rep))
        for bad in (b"{}", b"x", b"\xff" * 100):
            try: urllib.request.urlopen(f"http://{IP}:{PORT}/client/poll", bad, 5); raise SystemExit("FAILED: nonsense accepted")
            except urllib.error.HTTPError as e: assert e.code == 403
        print("ok   nonsense is refused")
    finally: agent.kill(); srv.stop() if srv.p.poll() is None else None
print("All good")
