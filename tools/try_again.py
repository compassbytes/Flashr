#!/usr/bin/env python3
""""Reinstall" from FlashrNet on a virtual PC with a real Windows and the Flashr Client. Linux with KVM, as root.
First Windows comes on it through FlashrNet, with the Client and an old Autopilot file. Then the server asks for a reinstall:
net = the PC starts from the network by itself and gets a new Windows, on the right one of its two disks. reset = Windows resets itself, and that also empties the other disk. reset-keep = the same, but the Autopilot file may stay: does it survive?
usage: try_again.py program flashr-for-windows.exe windows.iso net|reset|reset-keep"""
import json, os, re, socket, subprocess, sys, tempfile, threading, time, urllib.request, shutil
EXE, CLIENT, ISO, MODE = sys.argv[1], os.path.abspath(sys.argv[2]), os.path.abspath(sys.argv[3]), sys.argv[4]
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); JSON = 'Windows/Provisioning/Autopilot/AutopilotConfigurationFile.json'
d = tempfile.mkdtemp(); shutil.copy('/usr/share/OVMF/OVMF_VARS_4M.ms.fd', d + '/v.fd'); log, seats, paired, stages = [], {}, [], []; begin = time.time()
def sh(c, **k): return subprocess.run(c, shell=True, check=k.pop('check', True), text=True, capture_output=True, **k).stdout
def say(*a): print(f'{time.time() - begin:.0f} s:', *a, flush=True)
sh('ip link add net0 type bridge; ip link set net0 up; ip tuntap add cable0 mode tap; ip link set cable0 master net0; ip link set cable0 up')
sh(f'truncate -s 64M {d}/a.img; mkfs.vfat {d}/a.img; truncate -s 80G {d}/disk.raw; truncate -s 2G {d}/other.raw; sgdisk -n1:0:0 -t1:0700 {d}/other.raw')
sh(f'L=$(losetup -fP --show {d}/other.raw); mkfs.ntfs -Q ${{L}}p1; mkdir {d}/o {d}/w; mount -t ntfs-3g ${{L}}p1 {d}/o; echo mine > {d}/o/mine.txt; umount {d}/o; losetup -d $L')
app = subprocess.Popen([EXE, '--netserver'], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
def tell(**v): app.stdin.write(json.dumps(v) + '\n'); app.stdin.flush()
def follow():
    for l in app.stdout:
        v = json.loads(l); e = v['ev']
        if e == 'log': log.append(v['msg']); say('app:', v['msg'][:220])
        elif e == 'seat': seats[v['seat']['id']] = v['seat']
        elif e == 'paired': paired.append(v['client'])
        elif e == 'again': stages.append((v['stage'], v['pct'])); say('again:', v['stage'], v['pct'])
threading.Thread(target=follow, daemon=True).start(); has = lambda x: any(x in l for l in log)
tell(ip='', iface='net0', direct=True, port=8099, firewall=False, default=0, timeout=2, opts=dict(client=True), client_exe=CLIENT, client_key='11' * 32, items=[dict(name='Windows', folder='Windows', path=ISO, size=os.path.getsize(ISO), windows=True)]); time.sleep(20)
own = urllib.request.urlopen('http://10.42.0.1:8099/w/0/flashr.xml').read().decode()
c = lambda name, body: f'<component name="{name}" processorArchitecture="amd64" publicKeyToken="31bf3856ad364e35" language="neutral" versionScope="nonSxS">{body}</component>'
add = own[own.index('  <settings pass="specialize">'):own.index('</unattend>')] + '<settings pass="oobeSystem">' + c('Microsoft-Windows-International-Core', ''.join(f'<{x}>en-US</{x}>' for x in ('InputLocale', 'SystemLocale', 'UILanguage', 'UserLocale'))) + c('Microsoft-Windows-Shell-Setup',
    '<OOBE><HideEULAPage>true</HideEULAPage><HideOnlineAccountScreens>true</HideOnlineAccountScreens><HideWirelessSetupInOOBE>true</HideWirelessSetupInOOBE><ProtectYourPC>3</ProtectYourPC></OOBE><UserAccounts><LocalAccounts><LocalAccount wcm:action="add"><Name>try</Name><Group>Administrators</Group><Password><Value></Value><PlainText>true</PlainText></Password></LocalAccount></LocalAccounts></UserAccounts>') + '</settings>'
# Without fast startup and encryption, or this test could not put a file on the disk
add = add.replace('</RunSynchronousCommand>', '</RunSynchronousCommand><RunSynchronousCommand wcm:action="add"><Order>2</Order><Path>reg add "HKLM\\SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Power" /v HiberbootEnabled /t REG_DWORD /d 0 /f</Path></RunSynchronousCommand><RunSynchronousCommand wcm:action="add"><Order>3</Order><Path>reg add HKLM\\SYSTEM\\CurrentControlSet\\Control\\BitLocker /v PreventDeviceEncryption /t REG_DWORD /d 1 /f</Path></RunSynchronousCommand>', 1)
x = open(HERE + '/boot-engine/test/uefi/autounattend.xml').read(); open(d + '/autounattend.xml', 'w').write(x.replace('</unattend>', add + '</unattend>')); sh(f'mcopy -i {d}/a.img {d}/autounattend.xml ::')
subprocess.Popen(['swtpm', 'socket', '--tpm2', '--tpmstate', 'dir=' + d, '--ctrl', f'type=unixio,path={d}/tpm'])
def start(first):
    if not first: subprocess.Popen(['swtpm', 'socket', '--tpm2', '--tpmstate', 'dir=' + d, '--ctrl', f'type=unixio,path={d}/tpm'])
    time.sleep(1); stick = ['-drive', f'if=none,id=a,format=raw,file={d}/a.img', '-device', 'usb-storage,drive=a,removable=on'] if first else ['-drive', f'if=none,id=o,format=raw,file={d}/other.raw', '-device', 'ide-hd,drive=o,bus=ide.0']
    p = subprocess.Popen(['qemu-system-x86_64', '-m', '8192', '-smp', '4', '-accel', 'kvm', '-cpu', 'host', '-machine', 'q35,smm=on', '-display', 'none', '-monitor', f'unix:{d}/m,server,nowait', '-qmp', f'unix:{d}/q,server,nowait',
        '-global', 'driver=cfi.pflash01,property=secure,value=on', '-drive', 'if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.ms.fd', '-drive', f'if=pflash,format=raw,file={d}/v.fd', '-device', 'qemu-xhci', '-device', 'usb-tablet', *stick,
        '-chardev', f'socket,id=c,path={d}/tpm', '-tpmdev', 'emulator,id=tpm0,chardev=c', '-device', 'tpm-tis,tpmdev=tpm0',
        # The disk comes first, like in any laptop: only an empty disk or the question of the Client starts the network
        '-drive', f'if=none,id=t,format=raw,file={d}/disk.raw,cache=unsafe', '-device', 'ide-hd,drive=t,bus=ide.2,bootindex=1', '-netdev', 'tap,id=n,ifname=cable0,script=no,downscript=no', '-device', 'e1000e,netdev=n,bootindex=2'])
    time.sleep(2); m = socket.socket(socket.AF_UNIX); m.connect(d + '/m'); return p, m
vm, s = start(True); old = ''
def screen():
    global old
    s.sendall(f'screendump {d}/s.ppm\n'.encode()); time.sleep(1); sh(f'convert {d}/s.ppm -colorspace Gray -resize 200% {d}/s.png', check=False)
    t = re.sub(r'\s*\n\s*', ' | ', sh(f'tesseract {d}/s.png - --psm 11', check=False).strip())
    if t != old: say(t[-240:]); old = t
    return t
rep = lambda: (seats.get(paired[0]['id']) or {}).get('report') or {}
def until(what, f, mins):
    t0 = time.time()
    while time.time() - t0 < mins * 60:
        if r := f(screen()): say('ok  ', what); return r
        if (paired and rep() or {}).get('step') == 'kept': break
        time.sleep(5)
    sh(f'convert {d}/s.ppm screen.png', check=False); say('FAIL', what, json.dumps(seats)[-1500:]); app.kill(); vm.kill(); sys.exit(1)
def off():
    s.sendall(b'system_powerdown\n')
    try: vm.wait(120)
    except subprocess.TimeoutExpired: vm.kill(); vm.wait()
def disk(run, img='disk', part=3, how='remove_hiberfile'):
    return sh(f'exec 2>&1; L=$(losetup -fP --show {d}/{img}.raw); sleep 1; P=${{L}}p{part}; if mount -t ntfs-3g -o {how} $P {d}/w; then cd {d}/w; {run}; cd /; umount {d}/w; else blkid $P; fi; losetup -d $L', check=False)
KEYS = {' ': 'spc', ':': 'shift-semicolon', '\\': 'backslash', '.': 'dot', '/': 'slash', '>': 'shift-dot', '&': 'shift-7', '(': 'shift-9', ')': 'shift-0', '%': 'shift-5', '\n': 'ret'}
def press(*keys):
    for k in keys: s.sendall(f'sendkey {k}\n'.encode()); time.sleep(.15)
def click():
    """On the window with the command line: Windows 11 opens it, but keeps typing in its own questions"""
    words = [l.split('\t') for l in sh(f'tesseract {d}/s.png - --psm 11 tsv', check=False).splitlines()]; hit = next((w for w in words if w[-1].startswith('Microsoft')), None)
    if not hit: return say('no command line seen')
    wide, high = map(int, sh(f'identify -format "%w %h" {d}/s.png').split()); q = socket.socket(socket.AF_UNIX); q.connect(d + '/q')
    ev = lambda *e: json.dumps(dict(execute='input-send-event', arguments=dict(events=list(e))))
    axis = lambda a, v: dict(type='abs', data=dict(axis=a, value=int(v))); btn = lambda down: dict(type='btn', data=dict(down=down, button='left'))
    for c in (json.dumps(dict(execute='qmp_capabilities')), ev(axis('x', (int(hit[6]) + 40) * 32767 / wide), axis('y', (int(hit[7]) + 200) * 32767 / high)), ev(btn(True)), ev(btn(False))): q.sendall(c.encode()); time.sleep(.5)
    say('click:', q.recv(4096).decode()[-300:].replace('\r\n', ' ')); q.close()
def inside():
    """What is on drive C, asked in the new Windows itself (Shift+F10) and written on the other disk: Windows 11 encrypts its own disk. Then it really shuts down"""
    ask = 'for %i in (d e f) do if exist %i:\\ dir /b /a c:\\ c:\\windows\\provisioning\\autopilot c:\\windows\\system32\\ntoskrnl.exe >%i:\\r.txt 2>&1\nshutdown /s /f /t 0\n'
    for n in range(3):
        if n == 0: press('shift-f10'); time.sleep(15)
        screen(); click(); time.sleep(2)
        press(*(KEYS.get(k, k) for k in ask)); screen()
        try: vm.wait(150); return
        except subprocess.TimeoutExpired: screen()
    sh(f'convert {d}/s.ppm screen.png', check=False); vm.kill(); vm.wait()
seat = until('Windows is installed, with the Client', lambda t: next((v for v in seats.values() if v['code']), None), 60)
tell(cmd='client-ok', id=seat['id']); until('connected', lambda t: paired, 3); time.sleep(20); off()
put = disk(f'mkdir -p {os.path.dirname(JSON)} OSDCloud/Autopilot/Profiles; echo \'{{"CloudAssignedTenantDomain":"example.com"}}\' | tee {JSON} > OSDCloud/Autopilot/Profiles/a.json; echo old > old.txt; ls {JSON} old.txt'); print(put); assert set(put.split()) == {JSON, 'old.txt'}, 'the old files are not on the disk'
seats.clear(); vm, s = start(False); 
about = until('the laptop tells about itself', lambda t: (a := rep().get('about') or {}).get('disk') and a, 15); print('    ', about)
assert about['left'] and not about['org'] and about['macs'] and about['edition'] and re.fullmatch('[0-9A-Fa-f]{4}:[0-9A-Fa-f]{8}', about['keys']), about
tell(cmd='client-job', id=seat['id'], item=0, job=dict(no=int(time.time() * 1000), wipe=dict(net=MODE == 'net', free=MODE != 'reset-keep')))
until('it counts down', lambda t: rep().get('step') == 'wipe' or (rep().get('step') == 'kept' and sys.exit(f'FAIL it does not want to: {rep()["name"]}')), 5); print('    ', rep()['at'], 'seconds')
until('it starts', lambda t: rep().get('step') == 'wiping', 7)
if MODE == 'net':
    until('it starts from the network by itself', lambda t: has('its new Windows starts by itself'), 5)
    until('the new Windows is ready', lambda t: ('ready', 100) in stages, 60); assert any(p for st, p in stages if st == 'boot'), stages
else: until('Windows asks its first questions', lambda t: re.search('right country|country or region|right keyboard|Let.s connect|name your (device|PC)', t) and rep().get('step') == 'wiping', 90)
if MODE == 'net':
    t0 = time.time()
    while time.time() - t0 < 600 and not re.search('right country|country or region|start with region|right keyboard|Let.s connect|name your (device|PC)', screen()): time.sleep(5)
time.sleep(20); inside(); win = disk('cat r.txt', 'other', 1, 'ro'); print('in the new Windows:', win); mine = disk('cat mine.txt', 'other', 1, 'ro').strip()
left = 'AutopilotConfigurationFile' in win or 'OSDCloud' in win; ok = 'ntoskrnl' in win and 'old.txt' not in win and (mine == 'mine' or MODE != 'net') and (MODE == 'reset-keep' or not left)
print('the other disk:', mine, '| the Autopilot file is', 'still there' if left else 'gone')
app.stdin.close(); time.sleep(3); app.kill(); print('ok  ' if ok else 'FAIL', 'reinstall:', MODE); sys.exit(not ok)
