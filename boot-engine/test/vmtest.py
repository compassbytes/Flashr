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
PC = os.environ.get("PC", "")
def swap(a, b): cmd[cmd.index(a)] = b
def setv(k, v): cmd[cmd.index(k) + 1] = v
if PC:
    # Echte pc's nagebootst. 2008: BIOS, Core 2, 2 GB, USB 2, IDE, klein scherm. 2012: Core i van de derde generatie, 4 GB, USB 2, SATA.
    # nieuw: 8 GB, NVMe, TPM 2.0, scherm van 2560x1440. nieuw23: ook alleen de Secure Boot-sleutels van 2023
    if PC in ("2008", "2012"):
        setv("-m", "2048" if PC == "2008" else "4096"); swap("qemu-xhci", "usb-ehci")
        if kvm: setv("-cpu", "Penryn" if PC == "2008" else "IvyBridge")
        if PC == "2008": setv("-machine", "pc"); i = cmd.index("-vga"); cmd[i:i + 2] = ["-vga", "none", "-device", "VGA,vgamem_mb=4"]
    else:
        setv("-m", "8192"); setv("-smp", "4"); swap("ide-hd,drive=t,bus=ide.0", "nvme,drive=t,serial=nvme1")
        i = cmd.index("-vga"); cmd[i:i + 2] = ["-vga", "none", "-device", "VGA,vgamem_mb=64,edid=on,xres=2560,yres=1440"]
        if not os.environ.get("NOTPM"): cmd += ["-chardev", f"socket,id=tpm,path={d}/tpm.sock", "-tpmdev", "emulator,id=tpm0,chardev=tpm", "-device", "tpm-crb,tpmdev=tpm0"]
        if PC == "nieuw23": shutil.copy(os.environ["VARS23"], f"{d}/v.fd")
def start(c):
    if "tpm-crb,tpmdev=tpm0" in c:
        os.makedirs(f"{d}/tpm", exist_ok=True)
        subprocess.Popen(["swtpm", "socket", "--tpm2", "--tpmstate", f"dir={d}/tpm", "--ctrl", f"type=unixio,path={d}/tpm.sock", "--terminate"]); time.sleep(1)
    return subprocess.Popen(c)
if os.environ.get("INSTALL"): cmd.append("-no-reboot")
vm = start(cmd)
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
    print("LAATSTE SCHERM:", t[-1500:]); show("eind"); print("OK  " if ok else "FOUT", mode, os.path.basename(img), want); sys.stdout.flush(); vm.kill(); sys.exit(0 if ok else 1)
def logs():
    """Na een mislukte installatie: het einde van de logboeken van Setup van de doelschijf halen"""
    try:
        vm.kill(); vm.wait(); r = f"{d}/doel.raw"
        subprocess.run(["qemu-img", "convert", "-O", "raw", f"{d}/doel.qcow2", r], check=True)
        L = subprocess.run(["sudo", "losetup", "-fP", "--show", r], capture_output=True, text=True).stdout.strip()
        subprocess.run(f'''sudo fdisk -l {L}; mkdir {d}/w; for p in {L}p*; do sudo mount -t ntfs-3g -o ro,force $p {d}/w || continue; sudo ls -la {d}/w
            sudo find {d}/w -name setuperr.log -o -name setupact.log | while read -r f; do echo "#### $f"; sudo iconv -f UTF-8 -t UTF-8 -c "$f" | tail -n $([[ $f == *err.log ]] && echo 40 || echo 60) | cut -c1-300; done; sudo umount {d}/w; done''', shell=True, executable="/bin/bash")
    except Exception as e: print("geen logboek:", e)
def second():
    """Windows is gekopieerd en wil herstarten: start nu zonder de stick, van de schijf zelf."""
    global vm, s, t0
    print("kopieren klaar na", int(time.time() - t0), "s, start van de schijf")
    c2 = [c.replace(",bootindex=0", "") for c in cmd if c != "-no-reboot"]; i = next(k for k, c in enumerate(c2) if c.startswith(f"file={img}")); c2 = c2[:i - 1] + c2[i + 3:]
    if os.path.exists(f"{d}/m"): os.unlink(f"{d}/m")
    vm = start(c2); time.sleep(2)
    s = socket.socket(socket.AF_UNIX); s.connect(f"{d}/m"); t0 = time.time()
t0 = time.time(); text = ""
menu = r"What do you want|GNU GRUB|TreeView"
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
                if re.search("installation has failed|stopped by itself|encountered an unexpected error", text): show("fout"); logs(); out(False, text)
                if re.search("Select location", text): say("sendkey alt-n")
            except OSError: break
    vm.wait()
    if os.environ.get("DRIVER"):  # deze driver hoort Windows Setup van de stick te hebben overgenomen
        r = f"{d}/doel.raw"; subprocess.run(["qemu-img", "convert", "-O", "raw", f"{d}/doel.qcow2", r], check=True)
        got = subprocess.run(f'''L=$(sudo losetup -fP --show {r}); mkdir {d}/w; for p in ${{L}}p*; do sudo mount -t ntfs-3g -o ro,force $p {d}/w 2>/dev/null || continue
            ls {d}/w/Windows/System32/DriverStore/FileRepository 2>/dev/null | grep -iE "$DRIVER"; sudo umount {d}/w; done; sudo losetup -d $L; rm {r}''', shell=True, executable="/bin/bash", capture_output=True, text=True).stdout.split()
        print("DRIVERS op de schijf:", got)
        if not got: out(False, "de drivers van de stick staan niet in Windows")
    second()
# want = "kijk": geen vaste tekst, maar tot het scherm stil blijft; het laatste beeld wordt met het oog bekeken
last, same = "", 0
while time.time() - t0 < limit:
    if os.environ.get("FILM"):
        time.sleep(1); t2 = screen()
        if t2 != text: print(int(time.time() - t0), "s:", t2[:600]); show("film"); sys.stdout.flush()
        text = t2
        if os.environ.get("BAD") and re.search(os.environ["BAD"], text): out(False, text)
    else: time.sleep(6); text = screen()
    if re.search(r"keys to select|enter: boot|\[Tab\]|to boot the selected|Automatic boot|automatically in|ENTER to boot|enter: select|Boot in normal mode|Graphical install", text, re.I): say("sendkey ret"); continue
    if want == "kijk":
        same = same + 1 if text == last and len(text) > 15 else 0; last = text
        if time.time() - t0 > int(os.environ.get("LOOK", 130)) and same >= 3: out(True, text)
        continue
    if re.search(want, text, re.I) and not re.search(menu, text):
        print("treffer na", int(time.time() - t0), "s")
        for k in after:
            if k == "beeld": print("TUSSENSCHERM:", screen()[-700:]); show("tussen")
            elif k.endswith("s") and k[:-1].isdigit(): time.sleep(int(k[:-1]))
            else: say(f"sendkey {k}")
        out(True, screen())
out(want == "kijk", text)
