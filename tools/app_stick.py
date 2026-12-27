#!/usr/bin/env python3
"""Makes a stick with the code of the app and puts one system from the catalog on it. Linux: stick.img, Windows: stick.vhd (as administrator).
usage: app_stick.py test-program name-in-catalog
win11-bios = for an old BIOS, win11-answer = with settings from the app, a+b+c = several systems on one stick"""
import bz2, glob, hashlib, json, os, shutil, subprocess, sys, time, urllib.request, zipfile
APP, ID = os.path.abspath(sys.argv[1]), sys.argv[2]
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CAT = json.load(open(HERE + '/src-tauri/catalog.json', encoding='utf-8'))
WIN11 = 'https://software-static.download.prss.microsoft.com/dbazure/888969d5-f34g-4e03-ac9d-1f9786c66749/26100.1742.240906-0331.ge_release_svc_refresh_CLIENTENTERPRISEEVAL_OEMRET_x64FRE_en-us.iso'
WIN10 = 'https://software-static.download.prss.microsoft.com/dbazure/988969d5-f34g-4e03-ac9d-1f9786c66750/19045.2006.220908-0225.22h2_release_svc_refresh_CLIENTENTERPRISEEVAL_OEMRET_x64FRE_en-us.iso'
FOLDERS = {'Desktop': 'Linux', 'Server & NAS': 'Server', 'Windows': 'Windows', 'Tools': 'Tools'}

def fetch(url, to, sha=''):
    print('download', url, flush=True)
    subprocess.run(['curl', '-fsSL', '--retry', '4', '--retry-all-errors', '-A', 'curl', '-o', to, url], check=True)
    if sha:
        h = hashlib.file_digest(open(to, 'rb'), 'sha256').hexdigest()
        if h != sha.lower(): raise SystemExit(f'checksum of {to}: {h}, expected {sha}')

STOCK = ID.startswith('stock+'); ID = ID.removeprefix('stock+')  # to compare: a stick made by Ventoy itself
# As if the start partition is full: everything starts from the ISO itself
if ID.startswith('direct+'): ID = ID.removeprefix('direct+'); os.environ['FLASHR_TEST_DIRECT'] = '1'
size = 0
for one in ID.split('+'):
    if one in ('own', 'own2'):  # an own ISO from the working folder; own2 = the same again
        os.makedirs('files/Own', exist_ok=True); shutil.copy('own.iso', f'files/Own/{one}.iso'); size += os.path.getsize('own.iso'); continue
    item = next(i for i in CAT['items'] + CAT.get('moreItems', []) if i['id'] == one.replace('-answer', '').replace('-bios', ''))
    folder = 'files/' + FOLDERS[item['group']]; os.makedirs(folder, exist_ok=True)
    iso = folder + '/' + item['file']
    packed = item.get('url', '').endswith(('.bz2', '.zip'))
    # The checksum in the catalog belongs to the ISO itself
    fetch({'win11': WIN11, 'win10': WIN10}.get(one[:5], item['url']), iso, '' if packed else item.get('sha256') or '')
    if packed:
        os.rename(iso, 'packed')
        if item['url'].endswith('.bz2'): shutil.copyfileobj(bz2.open('packed'), open(iso, 'wb'))
        else:
            z = zipfile.ZipFile('packed'); shutil.copyfileobj(z.open(next(n for n in z.namelist() if n.endswith('.iso'))), open(iso, 'wb'))
        os.remove('packed')
        h = hashlib.file_digest(open(iso, 'rb'), 'sha256').hexdigest()
        if item.get('sha256') and h != item['sha256'].lower(): raise SystemExit(f"checksum of {iso}: {h}, expected {item['sha256']}")
    size += os.path.getsize(iso)
if ID in ('win11', 'win11-bios', 'win10', 'win10-bios'): shutil.copy(f"{HERE}/boot-engine/test/{'bios' if ID.endswith('bios') else 'uefi'}/autounattend.xml", 'files/')
if ID == 'win11-answer':
    os.makedirs('files/ventoy/windows')
    json.dump({'user': 'test', 'region': 'nl-NL', 'privacy': True, 'edition': '', 'pc': 'TESTPC'}, open('files/ventoy/windows/settings.json', 'w'))
gb = size // 2**30 + 4
engine = CAT['engine']['windows' if os.name == 'nt' else 'linux']; arch = engine['url'].split('/')[-1]
fetch(engine['url'], arch, engine['sha256'])

if os.name != 'nt':
    if STOCK:
        subprocess.run(f'''set -e; tar xf {arch}; truncate -s {gb}G stick.img; L=$(sudo losetup -fP --show stick.img); d=$PWD
            cd ventoy-*/; yes | sudo bash Ventoy2Disk.sh -i $L; cd "$d"; sudo partprobe $L; mkdir m; sudo mount ${{L}}p1 m; sudo cp -r files/* m/; sudo umount m; sudo losetup -d $L; rm -rf files''', shell=True, check=True)
        print('"ready": []'); sys.exit()
    os.chmod(APP, 0o755)
    subprocess.run(['sudo', '--preserve-env=FLASHR_TEST_DIRECT', HERE + '/tools/make_stick.sh', 'stick.img', str(gb), arch, APP, 'files', 'start'], check=True)
    subprocess.run(f'sudo chown $USER stick.img; rm -rf files; df -h / | tail -1', shell=True, check=True); sys.exit()

def ps(s):
    r = subprocess.run(['powershell', '-NoProfile', '-Command', "$ProgressPreference='SilentlyContinue';" + s], capture_output=True, text=True)
    if r.returncode or r.stderr.strip(): print('  powershell:', r.stderr.strip()[:800])
    return r.stdout.strip()
vhd = os.path.abspath('stick.vhd')
open('dp.txt', 'w').write(f'create vdisk file="{vhd}" maximum={gb * 1024} type=expandable'); subprocess.run(['diskpart', '/s', 'dp.txt'], check=True)
n = ps(f"Mount-DiskImage -ImagePath '{vhd}' -StorageType VHD -Access ReadWrite -NoDriveLetter | Out-Null; for($i=0;$i -lt 40;$i++){{ $d=Get-Disk | Where-Object Location -eq '{vhd}'; if($d){{ break }}; Start-Sleep -Milliseconds 250 }}; if($d.IsOffline){{ Set-Disk $d.Number -IsOffline $false }}; $d.Number")
if not n.isdigit() or n == '0': raise SystemExit(f'virtual disk not attached: {n!r}')
json.dump(dict(disk=n, archive=os.path.abspath(arch), sha=engine['sha256'], op='fresh', gpt=False, secure_boot=True, start=True, fs='ntfs', reserve_mb=0, label='Flashr'), open('o.json', 'w'))
env = {**os.environ, 'FLASHR_TEST_DISK': n, 'FLASHR_ORDER': os.path.abspath('o.json')}
subprocess.run([APP, 'prepare_stick', '--include-ignored', '--nocapture'], env=env, check=True)
print(ps(f"Get-Partition -DiskNumber {n} | Format-Table PartitionNumber,Offset,Size,DriveLetter,Type,IsHidden,NoDefaultDriveLetter; Get-Volume | Format-Table DriveLetter,FileSystemLabel,FileSystem,Size"))
root = ps(f"(Get-Partition -DiskNumber {n} | Where-Object DriveLetter).DriveLetter")
if len(root) != 1: raise SystemExit(f'expected one drive letter, got {root!r}')
root += ':\\'
shutil.copytree('files', root, dirs_exist_ok=True)
for _ in range(2): subprocess.run([APP, 'fill_stick', '--include-ignored', '--nocapture'], env={**env, 'FLASHR_ROOT': root}, check=True)
if not json.load(open(root + 'flashr.json', encoding='utf-8'))['secureBoot']['ready']: raise SystemExit('nothing is ready for Secure Boot')
# Updating the engine must leave everything in place
o = json.load(open('o.json')); o['op'] = 'update'; json.dump(o, open('o.json', 'w'))
subprocess.run([APP, 'prepare_stick', '--include-ignored', '--nocapture'], env=env, check=True)
subprocess.run([APP, 'fill_stick', '--include-ignored', '--nocapture'], env={**env, 'FLASHR_ROOT': root}, check=True)
print(ps(f"Dismount-DiskImage -ImagePath '{vhd}'"))
