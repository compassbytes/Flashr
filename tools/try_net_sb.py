#!/usr/bin/env python3
"""Starts an ISO over the network with Secure Boot on: the app is the server, a virtual PC hangs on its cable. Linux, as root.
usage: try_net_sb.py program iso uefi-settings.fd text-that-must-appear"""
import json, os, re, shutil, socket, subprocess, sys, tempfile, threading, time
EXE, ISO, VARS, WANT = sys.argv[1], os.path.abspath(sys.argv[2]), sys.argv[3], sys.argv[4]
d = tempfile.mkdtemp(); shutil.copy(VARS, d + '/v.fd'); log = []
for c in ('ip tuntap add cable0 mode tap', 'ip link set cable0 up'): subprocess.run(c.split(), check=True)
app = subprocess.Popen([EXE, '--netserver'], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
def follow():
    for l in app.stdout: log.append(l); print('  app:', l.strip()[:220], flush=True)
threading.Thread(target=follow, daemon=True).start()
app.stdin.write(json.dumps(dict(ip='', iface='cable0', direct=True, port=8099, firewall=False, default=0, timeout=2, opts={}, items=[dict(name='PE', folder='Own', path=ISO, size=os.path.getsize(ISO))])) + '\n'); app.stdin.flush()
vm = subprocess.Popen(['qemu-system-x86_64', '-m', '8192', '-smp', '4', '-accel', 'kvm', '-cpu', 'host', '-machine', 'q35,smm=on', '-display', 'none', '-monitor', f'unix:{d}/m,server,nowait',
    '-global', 'driver=cfi.pflash01,property=secure,value=on', '-drive', 'if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.ms.fd', '-drive', f'if=pflash,format=raw,file={d}/v.fd',
    '-netdev', 'tap,id=n,ifname=cable0,script=no,downscript=no', '-device', 'e1000e,netdev=n,bootindex=0']); time.sleep(2)
s = socket.socket(socket.AF_UNIX); s.connect(d + '/m')
def say(x): s.sendall((x + '\n').encode()); time.sleep(.5)
def screen():
    say(f'screendump {d}/s.ppm'); time.sleep(1); subprocess.run(['convert', d + '/s.ppm', '-colorspace', 'Gray', '-resize', '200%', d + '/s.png'])
    return re.sub(r'\s*\n\s*', ' | ', subprocess.run(['tesseract', d + '/s.png', '-', '--psm', '11'], capture_output=True, text=True).stdout.strip())
begin = last = time.time(); resets = 0; old = ''; ok = False
while time.time() - begin < 600 and not ok:
    time.sleep(5); t = screen(); ok = bool(re.search(WANT, t))
    if t != old: print(f'{time.time() - begin:.0f} s: {t[-300:]}', flush=True); old = t
    # The first time the PC refuses the boot file without a signature. The next time it gets the signed one
    if resets < 3 and not ok and time.time() - last > 75 and not any('boot.wim' in l or 'starts' in l.lower() for l in log[-6:]): print('restart the PC'); say('system_reset'); resets += 1; last = time.time()
print('ok  ' if ok else 'FAIL', 'over the network with Secure Boot', os.path.basename(VARS)); vm.kill(); app.kill(); subprocess.run(['ip', 'link', 'del', 'cable0']); sys.exit(not ok)
