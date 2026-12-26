#!/usr/bin/env python3
"""Welke delen van de stick krijgen in Windows een schijfletter? Hangt per indeling een kleine stick aan een VM met
Windows Setup, opent daar de opdrachtregel en laat diskpart de lijst tonen. Namen: indeling, r (verwisselbaar) of f (vast), deel."""
import base64, os, socket, struct, subprocess, sys, time
sh = lambda c: subprocess.run(c, shell=True, check=True, stdout=subprocess.DEVNULL)
GPT = lambda a, t="0700": f"-t2:{t} -t3:{t} " + "".join(f"-A{p}:set:{b} " for p in (2, 3) for b in a)
# Bit 62 en 63 samen verbergt wel, maar dan stopt Windows Setup met fout 0x80070001 - 0x4002F
LAYOUT = {"A": GPT([63]), "B": GPT([62, 63]), "L": GPT([], "8300"), "N": GPT([63], "8300"), "R": GPT([0, 63], "2700"), "M": GPT([], "0c01"), "D": (0xEF, 0x1C)}
def make(how, name, f, extra=None):
    sh(f"rm -f {f}; truncate -s 200M {f}")
    parts = [(2048, 131072), (133120, 65536), (198656, 131072)]
    if isinstance(how, str): sh(f"sgdisk -a 2048 " + " ".join(f"-n{i+1}:{s}:{s+l-1}" for i, (s, l) in enumerate(parts)) + f" -t1:0700 {how} {f}")
    else:
        t = b"".join(struct.pack("<B3sB3sII", 0x80 if i == 0 else 0, b"\xfe\xff\xff", x, b"\xfe\xff\xff", s, l) for i, ((s, l), x) in enumerate(zip(parts, (7, *how))))
        with open(f, "r+b") as o: o.seek(440); o.write(os.urandom(4) + b"\0\0" + t + bytes(16) + b"\x55\xaa")
    for i, (s, l) in enumerate(parts):
        sh(f"rm -f p; truncate -s {l*512} p; " + (f"mkfs.ntfs -F -Q -q -L {name}{i+1} p" if i == 0 else f"mkfs.fat -n {name}{i+1} p") + (f"; ntfscp -f p {extra} autounattend.xml" if extra and i == 0 else "") + f"; dd if=p of={f} bs=1M seek={s*512} oflag=seek_bytes conv=notrunc status=none")
if sys.argv[1] == "make":  # letters.py make indeling stick.img autounattend.xml: voor de installatieproef in vmtest.py
    make(LAYOUT[sys.argv[2]], sys.argv[2], *sys.argv[3:]); sys.exit()
drives = []
for n, how in LAYOUT.items():
    for kind in "rf":
        make(how, n + kind, f"{n}{kind}.img")
        drives += ["-drive", f"file={n}{kind}.img,format=raw,if=none,id={n}{kind}", "-device", f"usb-storage,drive={n}{kind},removable={'on' if kind == 'r' else 'off'}"]
sh("cp /usr/share/OVMF/OVMF_VARS_4M.fd v.fd")
vm = subprocess.Popen(["qemu-system-x86_64", "-m", "6144", "-smp", "2", "-vga", "std", "-display", "none", "-net", "none", "-monitor", "unix:mon,server,nowait", "-machine", "q35", "-accel", "kvm", "-cpu", "host",
    "-device", "qemu-xhci,p2=15,p3=15", "-drive", "if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd", "-drive", "if=pflash,format=raw,file=v.fd",
    "-drive", f"file={sys.argv[1]},if=none,id=cd,media=cdrom,readonly=on", "-device", "ide-cd,drive=cd,bus=ide.1,bootindex=0"] + drives)
time.sleep(2); s = socket.socket(socket.AF_UNIX); s.connect("mon")
def say(x): s.sendall((x + "\n").encode()); time.sleep(.15)
def typ(t):
    for c in t: say("sendkey " + {" ": "spc", "\n": "ret"}.get(c, c))
def shot():
    say("screendump s.ppm"); time.sleep(1); sh("convert s.ppm -resize 200% s.png")
    print(subprocess.run(["tesseract", "s.png", "-", "--psm", "6"], capture_output=True, text=True).stdout)
    print("BEELD", base64.b64encode(subprocess.run(["convert", "s.ppm", "-quality", "50", "jpg:-"], capture_output=True).stdout).decode())
for _ in range(12): say("sendkey ret"); time.sleep(1)
time.sleep(70); say("sendkey shift-f10"); time.sleep(6)
typ("mode con lines=60\n"); time.sleep(2); typ("diskpart\n"); time.sleep(8); typ("list volume\n"); time.sleep(5); shot(); vm.kill()
