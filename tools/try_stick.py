"""Makes sticks on virtual disks with Ventoy2Disk.exe and with Flashr and compares them byte for byte. Windows, as administrator.
usage: try_stick.py flashr-app.exe ventoy.zip [part of a case name]"""
import hashlib, json, os, shutil, subprocess, sys, tempfile, time, zipfile
import compare_sticks
APP,ZIP=map(os.path.abspath,sys.argv[1:3]); ONLY=sys.argv[3] if len(sys.argv)>3 else ''
W=os.path.realpath(tempfile.mkdtemp()); SHA=hashlib.sha256(open(ZIP,'rb').read()).hexdigest(); zipfile.ZipFile(ZIP).extractall(W+'/v')
VENTOY=next(os.path.join(d,'') for d,_,f in os.walk(W+'/v') if 'Ventoy2Disk.exe' in f)
def ps(s):
    r=subprocess.run(['powershell','-NoProfile','-Command',"$ProgressPreference='SilentlyContinue';"+s],capture_output=True,text=True)
    if r.returncode or r.stderr.strip(): print('  powershell:',r.stderr.strip()[:600])
    return r.stdout.strip()
def diskpart(*l):
    p=W+'/dp.txt'; open(p,'w').write('\n'.join(l)); r=subprocess.run(['diskpart','/s',p],capture_output=True,text=True)
    if r.returncode: raise SystemExit(r.stdout)
def attach(p,letters=False):
    """The disk number. Checked twice: a wrong number would mean writing to another disk."""
    n=ps(f"Mount-DiskImage -ImagePath '{p}' -StorageType VHD -Access ReadWrite {'' if letters else '-NoDriveLetter'} | Out-Null; for($i=0;$i -lt 40;$i++){{ $d=Get-Disk | Where-Object Location -eq '{p}'; if($d){{ break }}; Start-Sleep -Milliseconds 250 }}; if($d.IsOffline){{ Set-Disk $d.Number -IsOffline $false }}; $d.Number")
    if not n.isdigit() or int(n)==0: raise SystemExit(f'virtual disk not attached: {n!r} '+ps('Get-Disk | Format-List Number,Location,Size,BusType'))
    return int(n)
def detach(p): ps(f"Dismount-DiskImage -ImagePath '{p}' | Out-Null")
def new(p,mb): diskpart(f'create vdisk file="{p}" maximum={mb} type=expandable'); return attach(p)
def ventoy(n,*a):
    log=VENTOY+'cli_done.txt'
    if os.path.exists(log): os.remove(log)
    subprocess.run([VENTOY+'Ventoy2Disk.exe','VTOYCLI',*a,f'/PhyDrive:{n}','/NoUSBCheck'],cwd=VENTOY,timeout=400)
    ok=os.path.exists(log) and open(log).read().strip()=='0'
    if not ok and os.path.exists(VENTOY+'cli_log.txt'): print(open(VENTOY+'cli_log.txt',errors='replace').read()[-2500:])
    return ok
def flashr(n,op,gpt=False,sb=True,fs='exfat',reserve=0):
    json.dump(dict(disk=str(n),archive=ZIP,sha=SHA,op=op,gpt=gpt,secure_boot=sb,fs=fs,reserve_mb=reserve,label='Ventoy',serial=0x4E210000),open(W+'/o.json','w'))
    if os.path.exists(W+'/r.txt'): os.remove(W+'/r.txt')
    subprocess.run([APP,'--stick',W+'/o.json',W+'/r.txt'],env={**os.environ,'FLASHR_TEST_DISK':str(n)},timeout=400)
    r=open(W+'/r.txt',encoding='utf-8').read() if os.path.exists(W+'/r.txt') else 'no result'
    if r!='ok': print('  Flashr:',r)
    return r=='ok'
def look(n):
    return ps(f"Get-Partition -DiskNumber {n} | ForEach-Object {{ $v=Get-Volume -Partition $_ -ErrorAction SilentlyContinue; \"$($_.Offset) $($_.Size) letter=$([bool][int]$_.DriveLetter) $($v.FileSystem) $($v.FileSystemLabel) $($v.AllocationUnitSize) $($v.HealthStatus)\" }}").splitlines()
def same(name,v,f,fs):
    old=sys.argv; sys.argv=['',v,f]+['--windows']+(['--fs'] if fs else [])
    try: return compare_sticks.main()==0
    finally: sys.argv=old
def case(name,mb,vargs,fargs,before=None,exact=False):
    if ONLY not in name: return None
    print('==',name,flush=True); v,f=(os.path.join(W,f'{name}-{x}.vhd') for x in 'vf')
    n=new(v,mb)
    if before: before(n); detach(v); shutil.copy(v,f); n=attach(v,True)
    # Ventoy2Disk gives up at once when Windows still has the disk open
    ok=ventoy(n,*vargs) or (time.sleep(5) or ventoy(n,*vargs)); lv=look(n); detach(v)
    n=attach(f,True) if before else new(f,mb)
    ok&=flashr(n,**fargs); lf=look(n)
    if before: kept=ps(f"Get-Partition -DiskNumber {n} | Where-Object DriveLetter | ForEach-Object {{ Get-Content \"$($_.DriveLetter):\\mine.txt\" }}"); ok&=kept=='keep me'; print('  file kept:',kept=='keep me')
    detach(f); print('  Ventoy',lv); print('  Flashr',lf); ok&=[x.split() for x in lf if '33554432' not in x]==[x.split() for x in lv if '33554432' not in x] and len(lv)==len(lf)
    ok&=not any('33554432 letter=True' in x for x in lf)   # Ventoy2Disk sometimes leaves a drive letter on the small partition
    ok&=same(name,v,f,exact)
    os.remove(v); os.remove(f); print('ok  ' if ok else 'FAIL',name,flush=True); return ok
def own(style,size=''):   # a stick with files of your own
    return lambda n: print(ps(f"Initialize-Disk {n} -PartitionStyle {style}; Get-Partition -DiskNumber {n} -ErrorAction SilentlyContinue | Remove-Partition -Confirm:$false; $p=New-Partition -DiskNumber {n} -Offset 1MB {size or '-UseMaximumSize'} -AssignDriveLetter; Format-Volume -Partition $p -FileSystem NTFS -NewFileSystemLabel Mine -Confirm:$false | Out-Null; Set-Content \"$($p.DriveLetter):\\mine.txt\" 'keep me'"),end='')
def stick(*a):
    def f(n):
        ventoy(n,'/I',*a)
        ps(f"$l=(Get-Partition -DiskNumber {n} | Where-Object DriveLetter | Select-Object -First 1).DriveLetter; Set-Content \"${{l}}:\\mine.txt\" 'keep me'")
    return f
res=[case(*c) for c in [
 ('fresh-mbr-exfat',4096,['/I'],dict(op='fresh'),None,True),
 ('fresh-gpt-exfat-nosb-r500',8192,['/I','/GPT','/NoSB','/R:500'],dict(op='fresh',gpt=True,sb=False,reserve=500),None,True),
 ('fresh-gpt-exfat-64g',65536,['/I','/GPT'],dict(op='fresh',gpt=True),None,True),
 ('fresh-mbr-ntfs',4096,['/I','/FS:NTFS'],dict(op='fresh',fs='ntfs')),
 ('fresh-gpt-ntfs-r300',8192,['/I','/GPT','/FS:NTFS','/R:300'],dict(op='fresh',gpt=True,fs='ntfs',reserve=300)),
 ('fresh-mbr-fat32',8192,['/I','/FS:FAT32'],dict(op='fresh',fs='fat32')),
 ('fresh-gpt-fat32-64g',65536,['/I','/GPT','/FS:FAT32'],dict(op='fresh',gpt=True,fs='fat32'),None,True),
 ('update-mbr',4096,['/U'],dict(op='update'),stick()),
 ('update-gpt',4096,['/U'],dict(op='update',gpt=True),stick('/GPT','/FS:NTFS')),
 ('keep-mbr-full',4096,['/I','/NonDest'],dict(op='keep'),own('MBR')),
 ('keep-gpt-full',4096,['/I','/NonDest','/GPT'],dict(op='keep',gpt=True),own('GPT')),
 ('keep-mbr-room',4096,['/I','/NonDest'],dict(op='keep'),own('MBR','-Size 3GB')),
]]
shutil.rmtree(W,ignore_errors=True); res=[r for r in res if r is not None]; print(sum(res),'of',len(res),'good'); sys.exit(not all(res))
