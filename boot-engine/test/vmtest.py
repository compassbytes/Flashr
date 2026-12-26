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
if os.environ.get("CD"):  # vergelijking: de originele ISO als dvd, zonder onze stick (image bevat alleen autounattend.xml)
    cmd[cmd.index("usb-storage,drive=d,removable=on,bootindex=0")] = "usb-storage,drive=d,removable=on"
    cmd += ["-drive", f"file={os.environ['CD']},if=none,id=cd,media=cdrom,readonly=on", "-device", "ide-cd,drive=cd,bus=ide.1,bootindex=0"]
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
    c2 = [c.replace(",bootindex=0", "") for c in cmd if c != "-no-reboot"]; i = next(k for k, c in enumerate(c2) if c.startswith(f"file={img}")); c2 = c2[:i - 1] + c2[i + 3:]
    if os.path.exists(f"{d}/m"): os.unlink(f"{d}/m")
    vm = subprocess.Popen(c2); time.sleep(2)
    s = socket.socket(socket.AF_UNIX); s.connect(f"{d}/m"); t0 = time.time()
t0 = time.time(); text = ""
menu = r"What do you want|GNU GRUB"
if os.environ.get("CD"):
    for _ in range(12): say("sendkey ret"); time.sleep(1)
while not os.environ.get("CD") and not re.search(menu, text):
    if time.time() - t0 > 90: out(False, "geen menu: " + text)
    time.sleep(3); text = screen()
if not os.environ.get("CD"): print("menu na", int(time.time() - t0), "s:", text[:400])
for k in [] if os.environ.get("CD") else keys.split():
    if re.fullmatch(r"\d+s", k): time.sleep(int(k[:-1]))
    else: say(f"sendkey {k}"); time.sleep(1.2)
if os.environ.get("INSTALL"):
    while vm.poll() is None:
        if time.time() - t0 > 1200: out(False, "installeren duurt te lang: " + screen())
        time.sleep(20)
        if os.environ.get("STOP") and time.time() - t0 > int(os.environ["STOP"]): out(True, screen())
        if vm.poll() is None:
            try:
                text = screen(); print(int(time.time() - t0), text[-160:])
                if re.search("installation has failed|stopped by itself|encountered an unexpected error", text): out(False, text)
                if re.search("Select location", text): say("sendkey alt-n")
            except OSError: break
    vm.wait(); second()
while time.time() - t0 < limit:
    time.sleep(6); text = screen()
    if re.search(want, text, re.I) and not re.search(menu, text):
        print("treffer na", int(time.time() - t0), "s")
        for k in after:
            if k == "beeld": print("TUSSENSCHERM:", screen()[-700:]); show("tussen")
            elif k.endswith("s") and k[:-1].isdigit(): time.sleep(int(k[:-1]))
            else: say(f"sendkey {k}")
        out(True, screen())
out(False, text)
