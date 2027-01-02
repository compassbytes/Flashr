#!/usr/bin/env python3
"""Installs Windows over the network on a virtual PC with a network card that Windows Setup does not know, like a new laptop.
The app is the server. Checks that Setup loads the driver FlashrNet sends along, and that the new Windows has it too. Linux with KVM, as root.
With "Drivers and BIOS after Windows" on: the new Windows then gets the drivers of its other virtual hardware from Windows Update.
"ask" has no answers of its own: Setup must still ask its questions with the answer file of Flashr. "ask-old" is a PC without a TPM: Setup of Windows 11 stops there with an answer file, and must then start again without one and go on.
usage: try_net_win.py program windows.iso folder-with-drivers|none|ask"""
import json, os, re, shutil, socket, subprocess, sys, tempfile, threading, time, urllib.request
EXE, ISO, LAN = sys.argv[1], os.path.abspath(sys.argv[2]), sys.argv[3]; OLD = LAN == 'ask-old'; LAN = 'ask' if OLD else LAN
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
d = tempfile.mkdtemp(); shutil.copy('/usr/share/OVMF/OVMF_VARS_4M.ms.fd', d + '/v.fd'); log = []
def sh(c, **k): return subprocess.run(c, shell=True, check=k.pop('check', True), text=True, capture_output=True, **k).stdout
sh('ip link add net0 type bridge; ip link set net0 up; ip tuntap add cable0 mode tap; ip link set cable0 master net0; ip link set cable0 up')
# An empty disk
sh(f'truncate -s 64M {d}/a.img; mkfs.vfat {d}/a.img; qemu-img create -q -f raw {d}/disk.raw 80G')
app = subprocess.Popen([EXE, '--netserver'], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
def follow():
    for l in app.stdout:
        log.append(l)
        if '"ev":"log"' in l: print(f'  {time.time() - begin:.0f} s app:', l.strip()[:220], flush=True)
begin = time.time(); threading.Thread(target=follow, daemon=True).start()
app.stdin.write(json.dumps(dict(ip='', iface='net0', direct=True, port=8099, firewall=False, default=0, timeout=2, opts=dict(updates=True), lan=None if LAN in ('none', 'ask') else os.path.abspath(LAN),
    items=[dict(name='Windows', folder='Windows', path=ISO, size=os.path.getsize(ISO), windows=True)])) + '\n'); app.stdin.flush(); time.sleep(20)
if LAN != 'ask':
    # The answers for Setup on a small stick. Flashr leaves those alone, so its own part is put in here
    own = urllib.request.urlopen('http://10.42.0.1:8099/w/0/flashr.xml').read().decode()
    c = lambda name, body: f'<component name="{name}" processorArchitecture="amd64" publicKeyToken="31bf3856ad364e35" language="neutral" versionScope="nonSxS">{body}</component>'
    add = own[own.index('  <settings pass="specialize">'):own.index('</unattend>')] + '<settings pass="oobeSystem">' + c('Microsoft-Windows-International-Core', ''.join(f'<{x}>en-US</{x}>' for x in ('InputLocale', 'SystemLocale', 'UILanguage', 'UserLocale'))) + c('Microsoft-Windows-Shell-Setup',
        '<OOBE><HideEULAPage>true</HideEULAPage><HideOnlineAccountScreens>true</HideOnlineAccountScreens><HideWirelessSetupInOOBE>true</HideWirelessSetupInOOBE><ProtectYourPC>3</ProtectYourPC></OOBE><UserAccounts><LocalAccounts><LocalAccount wcm:action="add"><Name>try</Name><Group>Administrators</Group><Password><Value></Value><PlainText>true</PlainText></Password></LocalAccount></LocalAccounts></UserAccounts>') + '</settings>'
    x = open(HERE + '/boot-engine/test/uefi/autounattend.xml').read(); open(d + '/autounattend.xml', 'w').write(x.replace('</unattend>', add + '</unattend>'))
    sh(f'mcopy -i {d}/a.img {d}/autounattend.xml ::')
TPM = [] if LAN != 'ask' or OLD else ['-chardev', f'socket,id=c,path={d}/tpm', '-tpmdev', 'emulator,id=tpm0,chardev=c', '-device', 'tpm-tis,tpmdev=tpm0']
if TPM: subprocess.Popen(['swtpm', 'socket', '--tpm2', '--tpmstate', 'dir=' + d, '--ctrl', f'type=unixio,path={d}/tpm']); time.sleep(1)
def start(*more): return subprocess.Popen(['qemu-system-x86_64', '-m', '8192', '-smp', '4', '-accel', 'kvm', '-cpu', 'host', '-machine', 'q35,smm=on', '-display', 'none', '-monitor', f'unix:{d}/m,server,nowait',
    '-global', 'driver=cfi.pflash01,property=secure,value=on', '-drive', 'if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.ms.fd', '-drive', f'if=pflash,format=raw,file={d}/v.fd',
    '-device', 'qemu-xhci', '-drive', f'if=none,id=a,format=raw,file={d}/a.img', '-device', 'usb-storage,drive=a,removable=on',
    '-drive', f'if=none,id=t,format=raw,file={d}/disk.raw,cache=unsafe', '-device', 'ide-hd,drive=t,bus=ide.0,bootindex=1',
    '-netdev', 'tap,id=n,ifname=cable0,script=no,downscript=no', '-device', ('e1000e' if LAN == 'ask' else 'virtio-net-pci') + ',netdev=n,bootindex=' + ('9' if more[0] == '-netdev' else '0'), *TPM, *more])
vm = start('-action', 'reboot=shutdown,shutdown=pause'); time.sleep(2)
s = socket.socket(socket.AF_UNIX); s.connect(d + '/m')
def screen():
    s.sendall(f'screendump {d}/s.ppm\n'.encode()); time.sleep(1); sh(f"convert {d}/s.ppm -colorspace Gray -resize 200% {d}/s.png", check=False)
    # White on a colour is hard to read: then the other way around as well
    if LAN == 'ask': sh(f"convert {d}/s.ppm -colorspace Gray -resize 200% -negate -normalize {d}/n.png", check=False)
    return re.sub(r'\s*\n\s*', ' | ', ' '.join(sh(f'tesseract {d}/{f}.png - --psm {m}', check=False).strip() for f, m in ([('s', 11), ('n', 11), ('n', 3)] if LAN == 'ask' else [('s', 11)])))
def stopped():
    # A restart or a crash leaves the PC standing still, with its last picture on the screen
    s.settimeout(3); s.sendall(b'info status\n'); time.sleep(.3)
    return 'paused' in s.recv(1 << 20).decode(errors='replace').rsplit('info status', 1)[-1]
old = ''; done = False; has = lambda x: any(x in l for l in log); ok = False
while not done and time.time() - begin < (900 if LAN == 'ask' else 2700):
    time.sleep(1 if has('as a drive') else 4); done = stopped(); t = screen()
    if t != old: print(f'{time.time() - begin:.0f} s: {t[-400:]}', flush=True); old = t
    if LAN == 'ask':
        if OLD and re.search("Select setup option|can.t run Windows 11|doesn.t currently meet|minimum (system )?requirements", t): ok = True; break
        # The next page: until Setup lists the editions, or shows the license when it has only one. That is past the language and the key, and nothing is on the disk yet
        if re.search('Select (the operating system|image)|Windows 1[01] (Home|Pro)|MICROSOFT SOFTWARE LICENSE', t): ok = not OLD; break
        if re.search('agree everything|Select setup option', t): s.sendall(b'sendkey spc\n'); time.sleep(1)
        if re.search('language|keyboard|Install now|agree everything|Select setup|product key', t, re.I): s.sendall(b'sendkey alt-n\n'); time.sleep(1); s.sendall(b'sendkey ret\n')
    if re.search('License Terms. Make sure', t): break
    if LAN == 'none' and has('did not ask for an address'): ok = not has('(Windows'); break
    if re.search('installation has failed|unexpected error|unknown command-line', t): break
if LAN == 'ask': sh(f'convert {d}/s.ppm screen.png', check=False)
vm.kill(); vm.wait()
if LAN not in ('none', 'ask'):
    if not has('(Windows'): print('FAIL Windows Setup has no network')
    elif not done: print('FAIL Windows was not installed')
    else:
        got = sh(f'L=$(losetup -fP --show {d}/disk.raw); mkdir {d}/w; mount -t ntfs-3g -o ro,force ${{L}}p3 {d}/w; ls {d}/w/Windows/System32/DriverStore/FileRepository | grep -iE "netkvm|flashr"; ls {d}/w {d}/w/Windows/Panther | tr "\\n" " "; umount {d}/w; losetup -d $L', check=False)
        print('in the new Windows:', got.strip() or 'no driver'); ok = 'netkvm' in got
    if ok:
        # The first start of the new Windows, now also with internet and with hardware that Windows has no driver for
        vm = start('-netdev', 'user,id=i', '-device', 'e1000e,netdev=i', '-device', 'virtio-balloon-pci', '-device', 'virtio-serial-pci', '-device', 'virtio-rng-pci'); time.sleep(2)
        s = socket.socket(socket.AF_UNIX); s.connect(d + '/m'); t0 = time.time(); again = False; end = False
        while not end and time.time() - t0 < 3600:
            time.sleep(10); t = screen(); end = has('up to date, as far as')
            if t != old: print(f'{time.time() - begin:.0f} s: {t[-200:]}', flush=True); old = t
            if has('restart this PC to finish') and not again: again = True; print('restart'); time.sleep(20); s.sendall(b'system_powerdown\n'); time.sleep(90); vm.kill(); vm.wait(); vm = start('-netdev', 'user,id=i', '-device', 'e1000e,netdev=i', '-device', 'virtio-balloon-pci', '-device', 'virtio-serial-pci', '-device', 'virtio-rng-pci'); time.sleep(2); s = socket.socket(socket.AF_UNIX); s.connect(d + '/m')
        time.sleep(20); s.sendall(b'system_powerdown\n'); time.sleep(60); vm.kill(); vm.wait()
        got = sh(f'exec 2>&1; L=$(losetup -fP --show {d}/disk.raw); sleep 1; mount -t ntfs-3g -o ro,force ${{L}}p3 {d}/w || lsblk -f $L; ls {d}/w/Windows/Temp | grep flashr; cat {d}/w/Windows/Temp/flashr-updates.log; umount {d}/w; losetup -d $L', check=False)
        # Windows Update has no drivers for virtual hardware (looked at on 2 January 2027), so none may be installed here
        print(got); ok = end and 'up to date' in got and 'flashr-updates.ps1' not in got.split('\n20')[0]
    if ok:
        # The same PC again, now with Updates from the menu: that puts it in the Windows that is there, and Windows does the rest at its next start
        print('Updates from the menu'); log.clear(); ok = False; vm = start('-action', 'reboot=shutdown,shutdown=pause'); time.sleep(2); s = socket.socket(socket.AF_UNIX); s.connect(d + '/m'); t0 = time.time()
        while time.time() - t0 < 180 and not has('loaded the Flashr menu'): time.sleep(.5)
        for k in ('down', 'down', 'ret', 'ret'): time.sleep(1.5); s.sendall(f'sendkey {k}\n'.encode())
        done = False; same = time.time()
        while not done and time.time() - t0 < 600:
            time.sleep(4); done = stopped(); t = screen()
            if t != old: print(f'{time.time() - begin:.0f} s: {t[-500:]}', flush=True); old = t; same = time.time()
            # Windows was shut down with fast startup: the question if it may be shut down for real
            elif has('starts Updates') and time.time() - same > 25: print('answer: Y'); [(s.sendall(f'sendkey {k}\n'.encode()), time.sleep(.3)) for k in ('y', 'ret')]; same = time.time()
        vm.kill(); vm.wait()
        got = sh(f'L=$(losetup -fP --show {d}/disk.raw); mount -t ntfs-3g -o ro,force ${{L}}p3 {d}/w; ls {d}/w/Windows | grep flashr; umount {d}/w; losetup -d $L', check=False); print('on the disk:', got.strip())
        if done and has('starts Updates') and 'flashr-updates.ps1' in got:
            vm = start('-netdev', 'user,id=i', '-device', 'e1000e,netdev=i'); t0 = time.time()
            while time.time() - t0 < 1200 and not ok: time.sleep(5); ok = has('up to date, as far as')
            s = socket.socket(socket.AF_UNIX); s.connect(d + '/m'); s.sendall(b'system_powerdown\n'); time.sleep(60); vm.kill(); vm.wait()
            if not ok: print(sh(f'exec 2>&1; L=$(losetup -fP --show {d}/disk.raw); sleep 1; mount -t ntfs-3g -o ro,force ${{L}}p3 {d}/w; ls -la {d}/w/Windows/flashr*; cat {d}/w/Windows/flashr-updates.log; for v in DeleteFlag Start Type ImagePath; do echo "$v: $(hivexget {d}/w/Windows/System32/config/SYSTEM "ControlSet001\\Services\\FlashrUpdates" $v)"; done; umount {d}/w; losetup -d $L', check=False))
        print('ok   ' if ok else 'FAIL', 'Updates from the menu')
app.stdin.close(); time.sleep(3); app.kill()
print('ok  ' if ok else 'FAIL', 'Windows over the network,', {'none': 'without drivers', 'ask': 'questions of Setup' + (', PC without a TPM' if OLD else '')}.get(LAN, 'with drivers and updates'))
sys.exit(not ok)
