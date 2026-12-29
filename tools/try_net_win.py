#!/usr/bin/env python3
"""Installs Windows over the network on a virtual PC with a network card that Windows Setup does not know, like a new laptop.
The app is the server. Checks that Setup loads the driver FlashrNet sends along, and that the new Windows has it too. Linux with KVM, as root.
usage: try_net_win.py program windows.iso folder-with-drivers|none"""
import json, os, re, shutil, socket, subprocess, sys, tempfile, threading, time
EXE, ISO, LAN = sys.argv[1], os.path.abspath(sys.argv[2]), sys.argv[3]
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
d = tempfile.mkdtemp(); shutil.copy('/usr/share/OVMF/OVMF_VARS_4M.ms.fd', d + '/v.fd'); log = []
def sh(c, **k): return subprocess.run(c, shell=True, check=k.pop('check', True), text=True, capture_output=True, **k).stdout
sh('ip link add net0 type bridge; ip link set net0 up; ip tuntap add cable0 mode tap; ip link set cable0 master net0; ip link set cable0 up')
# The answers for Setup on a small stick, an empty disk
sh(f'truncate -s 64M {d}/a.img; mkfs.vfat {d}/a.img; mcopy -i {d}/a.img {HERE}/boot-engine/test/uefi/autounattend.xml ::; qemu-img create -q -f raw {d}/disk.raw 80G')
app = subprocess.Popen([EXE, '--netserver'], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
def follow():
    for l in app.stdout:
        log.append(l)
        if '"ev":"log"' in l: print(f'  {time.time() - begin:.0f} s app:', l.strip()[:220], flush=True)
begin = time.time(); threading.Thread(target=follow, daemon=True).start()
app.stdin.write(json.dumps(dict(ip='', iface='net0', direct=True, port=8099, firewall=False, default=0, timeout=2, opts={}, lan=None if LAN == 'none' else os.path.abspath(LAN),
    items=[dict(name='Windows', folder='Windows', path=ISO, size=os.path.getsize(ISO), windows=True)])) + '\n'); app.stdin.flush(); time.sleep(20)
vm = subprocess.Popen(['qemu-system-x86_64', '-m', '8192', '-smp', '4', '-accel', 'kvm', '-cpu', 'host', '-machine', 'q35,smm=on', '-display', 'none', '-action', 'reboot=shutdown,shutdown=pause', '-monitor', f'unix:{d}/m,server,nowait',
    '-global', 'driver=cfi.pflash01,property=secure,value=on', '-drive', 'if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.ms.fd', '-drive', f'if=pflash,format=raw,file={d}/v.fd',
    '-device', 'qemu-xhci', '-drive', f'if=none,id=a,format=raw,file={d}/a.img', '-device', 'usb-storage,drive=a,removable=on',
    '-drive', f'if=none,id=t,format=raw,file={d}/disk.raw,cache=unsafe', '-device', 'ide-hd,drive=t,bus=ide.0',
    '-netdev', 'tap,id=n,ifname=cable0,script=no,downscript=no', '-device', os.environ.get('CARD', 'virtio-net-pci') + ',netdev=n,bootindex=0']); time.sleep(2)
s = socket.socket(socket.AF_UNIX); s.connect(d + '/m')
def screen():
    s.sendall(f'screendump {d}/s.ppm\n'.encode()); time.sleep(1); sh(f"convert {d}/s.ppm -colorspace Gray -resize 200% {d}/s.png", check=False)
    return re.sub(r'\s*\n\s*', ' | ', sh(f'tesseract {d}/s.png - --psm 11', check=False).strip())
def stopped():
    # A restart or a crash leaves the PC standing still, with its last picture on the screen
    s.settimeout(3); s.sendall(b'info status\n'); time.sleep(.3)
    return 'paused' in s.recv(1 << 20).decode(errors='replace').rsplit('info status', 1)[-1]
old = ''; done = False; has = lambda x: any(x in l for l in log); ok = False
while not done and time.time() - begin < 1500:
    time.sleep(1 if has('as a drive') else 4); done = stopped(); t = screen()
    if t != old: print(f'{time.time() - begin:.0f} s: {t[-700:]}', flush=True); old = t
    if LAN == 'none' and has('did not ask for an address'): ok = not has('(Windows'); break
    if re.search('installation has failed|unexpected error', t): break
vm.kill(); app.stdin.close(); time.sleep(3); app.kill()
if LAN != 'none':
    if not has('(Windows'): print('FAIL Windows Setup has no network')
    elif not done: print('FAIL Windows was not installed')
    else:
        got = sh(f'L=$(losetup -fP --show {d}/disk.raw); mkdir {d}/w; mount -t ntfs-3g -o ro,force ${{L}}p3 {d}/w; ls {d}/w/Windows/System32/DriverStore/FileRepository | grep -iE 'netkvm|flashr'; ls {d}/w {d}/w/Windows/Panther | tr '\\n' ' '; umount {d}/w; losetup -d $L', check=False)
        print('in the new Windows:', got.strip() or 'no driver'); ok = 'netkvm' in got
print('ok  ' if ok else 'FAIL', 'Windows over the network,', 'without drivers' if LAN == 'none' else 'with drivers')
sys.exit(not ok)
