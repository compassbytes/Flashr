"""Compare two stick images byte for byte. Fields that are random on every stick (ids and the checksums over them) are blanked in both first.
usage: compare_sticks.py A B [--fs]    --fs: also compare partition 1.  Raw images and .vhd files both work.
--windows: accept up to 4 sectors that Windows wrote itself on connecting (folder System Volume Information, with the time),
and other times of that folder on partition 2"""
import os, sys, struct, zlib
S=512
def rd(f,a,n): f.seek(a); return bytearray(f.read(n))
def size(f): f.seek(0,2); n=f.tell(); f.seek(max(0,n-512)); return n-512 if f.read(8)==b'conectix' else n   # VHD footer
def norm_head(h,gpt):
    h[0x180:0x190]=bytes(16); h[440:444]=bytes(4)
    if gpt: norm_gpt(h,512,1024)
def norm_gpt(b,ho,to):
    hdr=b[ho:ho+92]; crc=struct.unpack_from('<I',hdr,16)[0]; hdr[16:20]=bytes(4)
    assert zlib.crc32(hdr)==crc,'GPT header checksum wrong'
    assert zlib.crc32(b[to:to+16384])==struct.unpack_from('<I',b,ho+88)[0],'GPT table checksum wrong'
    b[ho+16:ho+20]=bytes(4); b[ho+88:ho+92]=bytes(4); b[ho+56:ho+72]=bytes(16)
    for i in range(128):
        if any(b[to+i*128:to+i*128+16]): b[to+i*128+16:to+i*128+32]=bytes(16)
def diff(name,x,y,base=0):
    if x==y: print(f'  {name}: identical ({len(x)} bytes)'); return 0
    d=[i for i in range(min(len(x),len(y))) if x[i]!=y[i]]
    print(f'  {name}: {len(d)} bytes differ, first at {[hex(base+i) for i in d[:12]]}, {[(x[i],y[i]) for i in d[:12]]}'); return 1
class Vhd:
    """A growing .vhd: a table says where each block sits in the file, blocks never written read as zeros."""
    def __init__(self,path):
        self.f=open(path,'rb'); self.at=0; h=self.f.read(1536); self.size=struct.unpack_from('>Q',h,48)[0]
        table,n,self.block=struct.unpack_from('>Q4xII',h,512+16); self.f.seek(table)
        self.table=struct.unpack(f'>{n}I',self.f.read(4*n)); self.head=(self.block//4096+511)//512*512
    def seek(self,n,how=0): self.at=n if how==0 else self.size+n
    def tell(self): return self.at
    def used(self,at): return self.table[at//self.block]!=0xFFFFFFFF
    def read(self,n):
        out=bytearray()
        while n>0 and self.at<self.size:
            i,o=divmod(self.at,self.block); m=min(n,self.block-o,self.size-self.at)
            if self.used(self.at): self.f.seek(self.table[i]*512+self.head+o); out+=self.f.read(m)
            else: out+=bytes(m)
            self.at+=m; n-=m
        return bytes(out)
def load(path):
    with open(path,'rb') as f: return Vhd(path) if f.read(8)==b'conectix' else open(path,'rb',buffering=0)   # unbuffered, because filled() moves the position too
def filled(a,b,s,e):
    """Blocks of 1 MB that hold data in either image; holes in sparse files read as zeros in both."""
    M=1<<20; todo=set()
    for f in (a,b):
        at=s
        if isinstance(f,Vhd):
            todo.update((x-s)//M for x in range(s,e,M) if f.used(x) or f.used(min(e,x+M)-1)); continue
        while at<e:
            if hasattr(os,'SEEK_DATA'):
                try: at=os.lseek(f.fileno(),at,os.SEEK_DATA)
                except OSError: break
                end=min(e,os.lseek(f.fileno(),at,os.SEEK_HOLE))
            else: end=e
            todo.update(range((at-s)//M,(end-s+M-1)//M)); at=end
    for i in sorted(todo): yield s+i*M,min(M,e-s-i*M)
def files(b):
    """First sector of the root folder on exFAT or FAT32; everything before it is the layout."""
    if b[3:8]==b'EXFAT': return struct.unpack_from('<I',b,88)[0]+(struct.unpack_from('<I',b,96)[0]-2<<b[109])
    if b[82:87]==b'FAT32': return struct.unpack_from('<H',b,14)[0]+b[16]*struct.unpack_from('<I',b,36)[0]+(struct.unpack_from('<I',b,44)[0]-2)*b[13]
    return 1<<62
def main():
    a,b=load(sys.argv[1]),load(sys.argv[2]); n=size(a); bad=0
    if n!=size(b): print('sizes differ',n,size(b)); return 1
    A,B=rd(a,0,1<<20),rd(b,0,1<<20); gpt=A[450]==0xEE
    if gpt!=(B[450]==0xEE): print('one is GPT, the other MBR'); return 1
    def parts(H):
        if gpt: return [struct.unpack_from('<QQ',H,1024+i*128+32) for i in range(2)]
        return [(s,s+c-1) for s,c in (struct.unpack_from('<II',H,446+i*16+8) for i in range(2))]
    pa,pb=parts(A),parts(B); print('  partitions',pa)
    if pa!=pb: print('  partitions differ',pb); return 1
    norm_head(A,gpt); norm_head(B,gpt)
    bad|=diff('first 1 MB',A,B)
    x,y=[rd(f,pa[1][0]*S,32<<20) for f in (a,b)]
    if '--windows' in sys.argv and len(x)==len(y):
        d=[i for i in range(len(x)) if x[i]!=y[i]]
        # Only the times of the folder System Volume Information and what Windows puts in it
        line=lambda i: bytes(x[i//32*32:i//32*32+11]); inside=b'\x0c\0\0\0'   # WPSettings.dat: its length and a time
        names={line(i) for i in d if line(i)[:4]!=inside}
        if d: print('  partition 2: other times on',sorted(n.decode('latin1').strip() for n in names))
        if {n[:8].strip() for n in names}<={b'SYSTEM~1',b'.',b'..',b'WPSETT~1',b'INDEXE~1'} and all(4<=i%32<12 if line(i)[:4]==inside else i%32 in (13,14,15,16,17,18,19,22,23,24,25) for i in d): y=x
    bad|=diff('partition 2',x,y)
    if gpt:
        x,y=[rd(f,n-33*S,33*S) for f in (a,b)]
        for t in (x,y): norm_gpt(t,32*S,0)
        bad|=diff('backup GPT',x,y)
    if '--fs' in sys.argv:
        s,e=pa[0][0]*S,(pa[0][1]+1)*S; cnt=0; first=None; own=0; root=files(rd(a,s,512))
        for at,m in filled(a,b,s,e):
            x,y=rd(a,at,m),rd(b,at,m)
            if x!=y:
                for o in range(0,m,512):
                    if x[o:o+512]!=y[o:o+512]:
                        if '--windows' in sys.argv and (at+o-s)//512>=root and own<4: own+=1; continue
                        cnt+=1
                        if first is None: first=(at+o-s)//512; d=[(i,x[o+i],y[o+i]) for i in range(512) if x[o+i]!=y[o+i]][:8]
        if own: print(f'  partition 1: {own} sectors by Windows itself, from sector {root} (root folder) on')
        if cnt: print(f'  partition 1: {cnt} sectors differ, first is sector {first}, bytes {d}'); bad=1
        else: print(f'  partition 1: identical ({(e-s)>>20} MB)')
    return bad
if __name__=='__main__': sys.exit(main())
