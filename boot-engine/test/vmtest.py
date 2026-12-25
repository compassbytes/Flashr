#!/usr/bin/env python3
"""Start een image in een VM, kiest een regel in het menu en leest het scherm tot de verwachte tekst er staat.
Gebruik: vmtest.py image bios|uefi|sb "toetsen" "regex" [seconden] [toetsen-na-treffer]"""
import base64, os, re, shutil, socket, subprocess, sys, tempfile, time
img, mode, keys, want = sys.argv[1:5]
limit = int(sys.argv[5]) if len(sys.argv) > 5 else 240
after = sys.argv[6].split() if len(sys.argv) > 6 else []
d = tempfile.mkdtemp()
kvm = os.access("/dev/kvm", os.W_OK)
cmd = ["qemu-system-x86_64", "-m", "6144", "-smp", "2", "-vga", "std", "-display", "none", "-net", "none", "-monitor", f"unix:{d}/m,server,nowait",
       "-machine", "q35,smm=on", "-accel", "kvm" if kvm else "tcg", "-cpu", "host" if kvm else "max", "-device", "qemu-xhci", "-device", "usb-tablet",
       "-drive", f"file={img},format=raw,if=none,id=d,snapshot=on", "-device", "usb-storage,drive=d,removable=on,bootindex=0"]
subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", f"{d}/doel.qcow2", "80G"], check=True)
cmd += ["-drive", f"file={d}/doel.qcow2,if=none,id=t", "-device", "ide-hd,drive=t,bus=ide.0"]
if mode != "bios":
    ms = ".ms" if mode == "sb" else ""
    shutil.copy(f"/usr/share/OVMF/OVMF_VARS_4M{ms}.fd", f"{d}/v.fd")
    cmd += ["-global", "driver=cfi.pflash01,property=secure,value=on", "-drive", f"if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M{'.ms' if ms else ''}.fd", "-drive", f"if=pflash,format=raw,file={d}/v.fd"]
    if not ms: cmd = [c for c in cmd if c not in ("-global", "driver=cfi.pflash01,property=secure,value=on")]
if os.environ.get("INSTALL"): cmd.append("-no-reboot")
vm = subprocess.Popen(cmd)
time.sleep(2)
s = socket.socket(socket.AF_UNIX); s.connect(f"{d}/m")
def say(x): s.sendall((x + "\n").encode()); time.sleep(.4)
def screen():
    say(f"screendump {d}/s.ppm"); time.sleep(1)
    subprocess.run(["convert", f"{d}/s.ppm", "-colorspace", "Gray", "-resize", "200%", f"{d}/s.png"])
    t = subprocess.run(["tesseract", f"{d}/s.png", "-", "--psm", "11"], capture_output=True, text=True).stdout
    return re.sub(r"\s*\n\s*", " | ", t.strip())
def show(tag):
    b = subprocess.run(["convert", f"{d}/s.ppm", "-resize", "640x", "-quality", "35", "jpg:-"], capture_output=True).stdout
    print(f"BEELD {tag} {base64.b64encode(b).decode()}")
def out(ok, t):
    print("LAATSTE SCHERM:", t[-1500:]); show("eind"); print("OK  " if ok else "FOUT", mode, os.path.basename(img), want); vm.kill(); sys.exit(0 if ok else 1)
def second():
    """Windows is gekopieerd en wil herstarten: start nu zonder de stick, van de schijf zelf."""
    global vm, s, t0
    print("kopieren klaar na", int(time.time() - t0), "s, start van de schijf")
    i = next(k for k, c in enumerate(cmd) if c.startswith(f"file={img}")); c2 = cmd[:i - 1] + cmd[i + 3:]; c2.remove("-no-reboot")
    if os.path.exists(f"{d}/m"): os.unlink(f"{d}/m")
    vm = subprocess.Popen(c2); time.sleep(2)
    s = socket.socket(socket.AF_UNIX); s.connect(f"{d}/m"); t0 = time.time()
t0 = time.time(); text = ""
menu = r"What do you want|GNU GRUB"
while not re.search(menu, text):
    if time.time() - t0 > 90: out(False, "geen menu: " + text)
    time.sleep(3); text = screen()
print("menu na", int(time.time() - t0), "s:", text[:400])
for k in keys.split():
    if re.fullmatch(r"\d+s", k): time.sleep(int(k[:-1]))
    else: say(f"sendkey {k}"); time.sleep(1.2)
if os.environ.get("INSTALL"):
    while vm.poll() is None:
        if time.time() - t0 > 1200: out(False, "installeren duurt te lang: " + screen())
        time.sleep(20)
        if vm.poll() is None:
            try: print(int(time.time() - t0), screen()[-160:])
            except OSError: break
    vm.wait(); second()
while time.time() - t0 < limit:
    time.sleep(6); text = screen()
    if re.search(want, text, re.I):
        print("treffer na", int(time.time() - t0), "s")
        for k in after:
            if k == "beeld": print("TUSSENSCHERM:", screen()[-700:]); show("tussen")
            elif k.endswith("s") and k[:-1].isdigit(): time.sleep(int(k[:-1]))
            else: say(f"sendkey {k}")
        out(True, screen())
out(False, text)
