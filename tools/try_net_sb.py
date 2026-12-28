#!/usr/bin/env python3
"""Starts an ISO over the network with Secure Boot on: the app is the server, a virtual PC hangs on its cable. Linux, as root.
usage: try_net_sb.py program iso uefi-settings.fd text-that-must-appear
Or with a FlashrNet stick in a second virtual PC as the server: try_net_sb.py FlashrNet.iso stick.img uefi-settings.fd text
With ROUTER=1 there is also a router that hands out the addresses. TRIES = how often the PC may start again (3)."""
import json, os, re, shutil, socket, subprocess, sys, tempfile, threading, time
EXE, ISO, VARS, WANT = sys.argv[1], os.path.abspath(sys.argv[2]), sys.argv[3], sys.argv[4]
d = tempfile.mkdtemp(); shutil.copy(VARS, d + '/v.fd'); log = []
STICK = EXE.endswith('.iso')
NET = 'tap,id=n,ifname=cable0,script=no,downscript=no'
ROUTER = os.environ.get('ROUTER')
def do(*l): [subprocess.run(c.split(), check=True) for c in l]
do('ip link add net0 type bridge', 'ip link set net0 up')
for c in ('cable0', 'cable1'): do(f'ip tuntap add {c} mode tap', f'ip link set {c} master net0', f'ip link set {c} up')
if ROUTER:
    do('ip addr add 10.9.0.2/24 dev net0', 'ip netns add router', 'ip link add wan0 type veth peer name lan0', 'ip link set lan0 netns router', 'ip link set wan0 master net0', 'ip link set wan0 up', 'ip -n router addr add 10.9.0.1/24 dev lan0', 'ip -n router link set lan0 up')
    router = subprocess.Popen('ip netns exec router dnsmasq -k -C /dev/null --port=0 --interface=lan0 --bind-interfaces --dhcp-range=10.9.0.50,10.9.0.90,1h'.split())
if STICK:
    app = subprocess.Popen(['qemu-system-x86_64', '-m', '4096', '-smp', '2', '-accel', 'kvm', '-cpu', 'host', '-display', 'none', '-cdrom', EXE, '-boot', 'd', '-device', 'qemu-xhci',
        '-drive', f'if=none,id=s,format=raw,readonly=on,file={ISO}', '-device', 'usb-storage,drive=s', '-monitor', f'unix:{d}/server,server,nowait',
        '-netdev', 'tap,id=n,ifname=cable1,script=no,downscript=no', '-device', 'e1000e,netdev=n,mac=52:54:00:aa:bb:cc']); time.sleep(60)  # looks for a router first
else:
    app = subprocess.Popen([EXE, '--netserver'], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    def follow():
        for l in app.stdout: log.append(l); print('  app:', l.strip()[:220], flush=True)
    threading.Thread(target=follow, daemon=True).start()
    app.stdin.write(json.dumps(dict(ip='10.9.0.2' if ROUTER else '', iface='net0', direct=not ROUTER, port=8099, firewall=False, default=0, timeout=2, opts={}, items=[dict(name='PE', folder='Own', path=ISO, size=os.path.getsize(ISO))])) + '\n'); app.stdin.flush(); time.sleep(12)
vm = subprocess.Popen(['qemu-system-x86_64', '-m', '8192', '-smp', '4', '-accel', 'kvm', '-cpu', 'host', '-machine', 'q35,smm=on', '-display', 'none', '-monitor', f'unix:{d}/m,server,nowait',
    '-global', 'driver=cfi.pflash01,property=secure,value=on', '-drive', 'if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.ms.fd', '-drive', f'if=pflash,format=raw,file={d}/v.fd',
    '-netdev', NET, '-device', 'e1000e,netdev=n,bootindex=0']); time.sleep(2)
s = socket.socket(socket.AF_UNIX); s.connect(d + '/m')
def say(x): s.sendall((x + '\n').encode()); time.sleep(.5)
def screen():
    say(f'screendump {d}/s.ppm'); time.sleep(1); subprocess.run(['convert', d + '/s.ppm', '-colorspace', 'Gray', '-resize', '200%', d + '/s.png'])
    return re.sub(r'\s*\n\s*', ' | ', subprocess.run(['tesseract', d + '/s.png', '-', '--psm', '11'], capture_output=True, text=True).stdout.strip())
begin = last = time.time(); resets = 0; old = ''; ok = False
while time.time() - begin < 600 and not ok:
    time.sleep(5); t = screen(); ok = bool(re.search(WANT, t))
    if t != old: print(f'{time.time() - begin:.0f} s: {t[-300:]}', flush=True); old = t
    if STICK and not ok:  # the text menu: first the folder, then the system
        if re.search(r'own disk|Back', t): say('sendkey ret'); log.append('starts')
        elif re.search(r'iPXE|wim|http', t): log.append('starts')
    # The first time the PC refuses the boot file without a signature. The next time it gets the signed one
    if resets < int(os.environ.get('TRIES', 3)) and not ok and time.time() - last > 75 and not any('boot.wim' in l or 'starts' in l.lower() for l in log[-6:]): print('restart the PC'); say('system_reset'); resets += 1; last = time.time()
print('ok  ' if ok else 'FAIL', 'over the network with Secure Boot', os.path.basename(VARS)); vm.kill(); app.kill()
if ROUTER: router.kill(); subprocess.run('ip netns del router'.split())
for x in ('cable0', 'cable1', 'wan0', 'net0'): subprocess.run(['ip', 'link', 'del', x], stderr=subprocess.DEVNULL)
sys.exit(not ok)
