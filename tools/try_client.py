#!/usr/bin/env python3
"""Flashr Client against the FlashrNet server, both for real on this PC: page, download, connecting with a code, sending a job.
   python3 tools/try_client.py <flashr program>
   Linux: as root (network ports), nothing is installed. Windows: as administrator; really installs the Client and an app, and removes the Client."""
import hashlib, json, os, re, shutil, socket, subprocess, sys, tempfile, threading, time, urllib.request
EXE = os.path.abspath(sys.argv[1]); PORT = 18080; WIN = os.name == "nt"; IP = "127.0.0.1"
if WIN:
    # Windows does not let a server use its network ports on 127.0.0.1. Nothing is sent here, this only asks for the own address
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as u: u.connect(("8.8.8.8", 53)); IP = u.getsockname()[0]
APP = {"id": "PuTTY.PuTTY", "name": "PuTTY"} if WIN else {"id": "x & calc", "name": "no"}
DIR = r"C:\Program Files\Flashr Client"; DATA = r"C:\ProgramData\Flashr Client"
# Started from PowerShell 7, Windows PowerShell cannot find its own modules
CLEAN = {k: v for k, v in os.environ.items() if k.upper() != "PSMODULEPATH"}
def ps(c): return subprocess.run(["powershell", "-NoProfile", "-Command", c], capture_output=True, text=True, env=CLEAN).stdout.strip()
def local(q):
    with socket.create_connection(("127.0.0.1", 47811), 5) as c:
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
    def __init__(s, clients, ip=IP, port=PORT):
        s.p = subprocess.Popen([EXE, "--netserver"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
        s.seen, s.paired = {}, None
        s.say({"ip": ip, "port": port, "items": [], "clients": clients, "client_exe": EXE, "client_key": SEED}); threading.Thread(target=s.read, daemon=True).start()
    def say(s, v): s.p.stdin.write(json.dumps(v) + "\n"); s.p.stdin.flush()
    def read(s):
        for l in s.p.stdout:
            v = json.loads(l)
            if v["ev"] == "seat": s.seen[v["seat"]["id"]] = v["seat"]
            elif v["ev"] == "paired": s.paired = v["client"]
            elif v["ev"] in ("log", "error"): print("    ", v["msg"])
    def stop(s): s.say({"cmd": "stop"}); s.p.wait(20)
def get(p): return urllib.request.urlopen(f"http://{IP}:{PORT}/{p}", timeout=10)
SEED, HOME = "11" * 32, "d04ab232742bb4ab3a1368bd4615e4e6d0224ab71a016baf8520a332c9778737"
with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as d:
    env = {**os.environ, "FLASHR_CLIENT_DIR": d, "FLASHR_WIPE_SECS": "6"}
    step = lambda: (r := (srv.seen.get(key["id"]) or {}).get("report") or {"step": ""})["step"] + (":" + r["name"] if r["step"] == "kept" else "")
    def again(no, **w): srv.say({"cmd": "client-job", "id": key["id"], "item": 0, "job": {"no": no, "wipe": w}})
    start = lambda: subprocess.Popen([EXE, "--client-agent"], env=env)
    srv, agent = Server([]), None if WIN else start()
    try:
        page = until("the page for a laptop", lambda: get("client").read().decode())
        link = re.search(r'href="/(client/[^"]+\.exe)"', page)[1]; r = get(link)
        assert r.headers["Content-Disposition"] == f'attachment; filename="Flashr-Client {IP}-{PORT}.exe"' and int(r.headers["Content-Length"]) == os.path.getsize(EXE); print("ok   the download")
        if WIN:
            # The downloaded file is the installer. It knows the address from its own name
            own = os.path.join(d, f"Flashr-Client {IP}-{PORT}.exe"); shutil.copyfile(EXE, own); subprocess.Popen([own])
            assert until("installed and answering", lambda: local("state"), 120)["server"] == f"{IP}:{PORT}"
            until("the window", lambda: ps("Get-Process Flashr-Client* | Where-Object MainWindowTitle -eq 'Flashr Client'"))
            print(ps(f"(Get-ScheduledTask 'Flashr Client').State; (Get-ScheduledTask 'Flashr Client').Principal.UserId; icacls '{DATA}'; Get-ItemProperty 'HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Flashr Client' | Format-List Display*, UninstallString"))
            who = ps(f"(Get-Acl '{DATA}').Access.IdentityReference.Value -join ','"); assert set(who.split(",")) == {"NT AUTHORITY\\SYSTEM", "BUILTIN\\Administrators"}, who; print("ok   the key is only for administrators")
        else:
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
        
        if WIN: ps("Stop-ScheduledTask 'Flashr Client'; Start-Sleep 2; Start-ScheduledTask 'Flashr Client'")
        else: agent.kill(); agent.wait(); agent = start()
        until("back after a restart of the laptop", lambda: local("state")["online"] and local("state")["paired"])
        srv.say({"cmd": "client-help", "id": key["id"], "code": "ABC123"}); until("the code to look along", lambda: local("state")["help"] == "ABC123"); assert not local("helped")["help"]
        # Which of the chosen apps are there already, and is there a newer one
        if not WIN: open(os.path.join(d, "installed.txt"), "w").write("{1}\t7-Zip 19.00 (x64)\t19.00\nGit_is1\tGit\t999.0\n")
        srv.say({"cmd": "client-look", "apps": [{"id": i, "name": i} for i in ("7zip.7zip", "Git.Git", "PuTTY.PuTTY", "VideoLAN.VLC")]})
        has = until("which apps are on it", lambda: {a["id"]: a for a in srv.seen[key["id"]]["report"]["apps"]}, 120); print("    ", has)
        if not WIN: assert has["7zip.7zip"]["state"] == "old" and has["7zip.7zip"]["newest"] and has["Git.Git"]["state"] == "ok" and "PuTTY.PuTTY" not in has
        srv.say({"cmd": "client-job", "id": key["id"], "job": {"no": 7, "drivers": True, "bios": False, "apps": [APP]}})
        rep = until("the job arrives and ends", lambda: (x := srv.seen[key["id"]]["report"])["job"] == 7 and x["step"] in ("done", "restart") and x, 900)
        print("    ", json.dumps(rep))
        if WIN: assert os.path.exists(r"C:\Program Files\PuTTY\putty.exe") and local("state")["apps"] == [APP]; print("ok   the app is installed")
        mine = until("the app is reported with its version", lambda: next((a for a in srv.seen[key["id"]]["report"]["apps"] if a["id"] == APP["id"] and a["mine"]), None) if WIN else True, 120); print("    ", mine)
        if WIN:
            assert mine["state"] == "ok" and mine["version"]
            srv.say({"cmd": "client-job", "id": key["id"], "job": {"no": 8, "apps": [APP], "update": True}}); t0 = time.time()
            until("sent again: skipped", lambda: (x := srv.seen[key["id"]]["report"])["job"] == 8 and x["step"] in ("done", "restart") and not x["failed"], 120); print(f"     {time.time() - t0:.0f} s")
        if not WIN:
            # Another address for the PC with FlashrNet: the laptop looks it up
            srv.stop(); srv = Server([key], port=PORT + 1); until("found at another address", lambda: local("state")["online"] and local("state")["server"].endswith(f":{PORT + 1}"), 90)
            srv.stop(); srv = Server([key]); until("back at the first address", lambda: get("client"))
        # Reinstall. Here nothing is wiped: Linux only pretends, and a PC of GitHub has no network card that can start
        if WIN:
            about = until("what this PC tells about itself", lambda: (a := srv.seen[key["id"]]["report"]["about"])["disk"] and a, 120); print("    ", {**about, "serial": bool(about["serial"])})
            again(20, net=True, free=True); print("     network:", until("it knows if this PC can start from the network", lambda: step() in ("kept:NO_CABLE", "kept:NO_NET_BOOT", "wipe") and step(), 180))
            srv.say({"cmd": "client-job", "id": key["id"], "job": {"no": 21, "stop": True}}); until("and that can be stopped", lambda: step() != "wipe")
            again(22, net=False, free=True); print("     reset:", until("it knows if Windows can reset itself", lambda: (step().startswith("kept:NO_RE") or step() == "wipe") and step(), 120))
            srv.say({"cmd": "client-job", "id": key["id"], "job": {"no": 23, "stop": True}}); until("and it can be stopped", lambda: step() != "wipe")
        else:
            did = lambda: open(d + "/again.log").read().split() if os.path.exists(d + "/again.log") else []
            again(20, net=True, free=True); until("it counts down", lambda: step() == "wipe"); local("keep"); until("the user can say no", lambda: step() == "kept:USER")
            again(21, net=True, free=True); until("it counts down again", lambda: step() == "wipe"); srv.say({"cmd": "client-job", "id": key["id"], "job": {"no": 22, "stop": True}}); until("the administrator can stop it", lambda: step() == "idle")
            time.sleep(8); assert "clean" not in did() and "pause" not in did(); print("ok   and then nothing happens")
            again(23, net=True, free=True); until("it starts", lambda: step() == "wiping"); until("the Autopilot file goes first", lambda: did()[-3:] == ["check-net", "clean", "pause"]); local("keep"); time.sleep(3); assert step() == "wiping"
            agent.kill(); agent.wait(); agent = start(); until("the same Windows again: it did not start", lambda: step() == "kept:NOT_STARTED")
            again(24, net=False, free=False); until("Windows resets itself", lambda: step() == "wiping" and did()[-1] == "reset"); assert did()[-2] == "check-reset"
            agent.kill(); agent.wait(); agent = start(); until("the same Windows again: not reset", lambda: step() == "kept:RESET_FAILED")
            again(25, net=False, free=False); until("it counts down once more", lambda: step() == "wipe"); srv.stop(); time.sleep(30); srv = Server([key]); until("without FlashrNet it does not start", lambda: step() == "kept:NO_SERVER"); assert did()[-1] == "check-reset"
        for bad in (b"{}", b"x", b"\xff" * 100):
            try: urllib.request.urlopen(f"http://{IP}:{PORT}/client/poll", bad, 5); raise SystemExit("FAILED: nonsense accepted")
            except urllib.error.HTTPError as e: assert e.code == 403
        print("ok   nonsense is refused")
        if WIN:
            subprocess.run([DIR + r"\Flashr-Client.exe", "--client-remove"]); until("removed again", lambda: not os.path.exists(DIR) and not os.path.exists(DATA) and not ps("Get-ScheduledTask 'Flashr Client' -ErrorAction SilentlyContinue"))
        # Now the way it comes along with a new Windows: no address, only which FlashrNet it belongs to
        srv.stop(); srv = Server([])
        if WIN:
            get_it = open(os.path.join(os.path.dirname(__file__), "../src-tauri/netboot/client-get.ps1")).read().replace("@HOME@", HOME).replace("@SHA@", hashlib.sha256(open(EXE, "rb").read()).hexdigest())
            out = ps(f"$ErrorActionPreference='Stop'; $ProgressPreference='SilentlyContinue'; $Server='{IP}:{PORT}'; function Say($t) {{ Write-Output \"said: $t\" }}\n{get_it}\nClient"); print("    ", out); assert out.endswith("True")
        else:
            agent.kill(); agent.wait(); env["FLASHR_CLIENT_DIR"] = d + "/new"; os.mkdir(d + "/new"); open(d + "/new/client.json", "w").write(json.dumps({"home": "22" * 32})); agent = start()
            until("the client answers", lambda: local("state")); time.sleep(5); assert not srv.seen and not local("state")["server"]; print("ok   it does not go to another FlashrNet")
            agent.kill(); agent.wait(); open(d + "/new/client.json", "w").write(json.dumps({"home": HOME})); agent = start()
        code = until("it found its FlashrNet by itself", lambda: local("state")["code"], 60)
        seat = until("it waits in the Updater", lambda: next((x for x in srv.seen.values() if x["code"] == code), None))
        srv.say({"cmd": "client-ok", "id": seat["id"]}); until("connected with one click", lambda: local("state")["paired"])
        if WIN: subprocess.run([DIR + r"\Flashr-Client.exe", "--client-remove"]); until("removed again", lambda: not os.path.exists(DIR) and not os.path.exists(DATA))
    finally:
        if agent: agent.kill()
        srv.stop() if srv.p.poll() is None else None
print("All good")
