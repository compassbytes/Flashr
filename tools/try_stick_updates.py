#!/usr/bin/env python3
"""Folder Updates in the boot menu of a stick: starts it on a virtual PC that has a Windows on its disk, and looks at what that Windows got.
Linux with KVM, as root. usage: try_stick_updates.py stick.img windows.iso uefi|sb|bios"""
import os, re, shutil, socket, subprocess, sys, tempfile, time
STICK, ISO, MODE = sys.argv[1:4]; d = tempfile.mkdtemp()
def sh(c, check=True): return subprocess.run(c, shell=True, check=check, text=True, capture_output=True).stdout
# A disk with just enough of a real Windows: its registry and the files that are looked for
print(sh(f'''set -e; cd {d}; mkdir i w; mount -o loop,ro "{os.path.abspath(ISO)}" i; W=$(ls i/sources/install.*); truncate -s 3G disk.raw; sgdisk -n 1:0:0 -t 1:0700 disk.raw
L=$(losetup -fP --show disk.raw); mkntfs -Q -q ${{L}}p1; mount -t ntfs-3g ${{L}}p1 w; mkdir -p w/Windows/System32/config
for f in System32/config/SYSTEM explorer.exe; do wimlib-imagex extract $W 1 /Windows/$f --to-stdout > w/Windows/$f; done; ls -lR w; umount w i; losetup -d $L'''))
cmd = ['qemu-system-x86_64', '-m', '6144', '-smp', '4', '-accel', 'kvm', '-cpu', 'host', '-machine', 'q35,smm=on', '-display', 'none', '-net', 'none', '-no-reboot', '-monitor', f'unix:{d}/m,server,nowait', '-device', 'qemu-xhci',
    '-drive', f'file={STICK},format=raw,if=none,id=s,snapshot=on', '-device', 'usb-storage,drive=s,removable=on,bootindex=0', '-drive', f'file={d}/disk.raw,format=raw,if=none,id=t', '-device', 'ide-hd,drive=t,bus=ide.0']
if MODE != 'bios':
    ms = '.ms' if MODE == 'sb' else ''; shutil.copy(f'/usr/share/OVMF/OVMF_VARS_4M{ms}.fd', d + '/v.fd')
    if ms: cmd += ['-global', 'driver=cfi.pflash01,property=secure,value=on']
    cmd += ['-drive', f'if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M{ms}.fd', '-drive', f'if=pflash,format=raw,file={d}/v.fd']
vm = subprocess.Popen(cmd); time.sleep(2); s = socket.socket(socket.AF_UNIX); s.connect(d + '/m'); begin = time.time(); old = ''; log = ''
def screen():
    global old, log
    try: s.sendall(f'screendump {d}/s.ppm\n'.encode())
    except OSError: return old
    time.sleep(1); sh(f'convert {d}/s.ppm -colorspace Gray -resize 200% -negate -normalize {d}/s.png', False); t = re.sub(r'\s*\n\s*', ' | ', sh(f'tesseract {d}/s.png - --psm 11', False).strip())
    if t and t != old: print(f'{time.time() - begin:.0f} s: {t[:500]}', flush=True); old = t; log += t + '\n'; sh(f'cp {d}/s.ppm {d}/last.ppm', False)
    return t
while time.time() - begin < 90 and not re.search('What do you want|GNU GRUB|TreeView|Flashr', screen()): time.sleep(1)
time.sleep(3)
# Ventoy: the folder Updates, past "back", the first line, normal mode. With Secure Boot it is one list: Windows, then Updates
for k in ('down', 'ret') if MODE == 'sb' else ('ret', '4', 'down', '1', 'ret', '8', 'ret'):
    if k.isdigit(): time.sleep(int(k)); screen(); continue
    s.sendall(f'sendkey {k}\n'.encode()); time.sleep(1.5); screen()
while vm.poll() is None and time.time() - begin < 420: screen()
ended = vm.poll() is not None; vm.kill(); vm.wait(); sh(f'convert {d}/last.ppm screen.png', False)
got = sh(f'L=$(losetup -fP --show {d}/disk.raw); mount -t ntfs-3g -o ro,force ${{L}}p1 {d}/w; ls {d}/w/Windows; hivexget {d}/w/Windows/System32/config/SYSTEM "ControlSet001\\Services\\FlashrUpdates" ImagePath; umount {d}/w; losetup -d $L', False)
print('on the disk:', got.strip()); ok = ended and 'flashr-updates.ps1' in got and '-What both' in got
print('ok  ' if ok else 'FAIL', MODE, 'restarted' if ended else 'did not restart'); sys.exit(not ok)
