/* Connects an ISO of the FlashrNet server as a DVD drive in WinPE. WinPE has the iSCSI driver but not the program for it,
   so this asks the driver itself. Usage: flashriso <address> <port> <name> */
#include <windows.h>
#include <wmistr.h>
#include <stdio.h>

typedef struct { ULONG type, v4; UCHAR v6[16]; ULONG flow, scope; WCHAR text[257]; } Addr;
typedef struct { Addr addr; ULONG reserved; USHORT port; } Portal;
typedef struct { ULONG set, head, data, conns, wait, retain, flags, auth; } Options;
typedef struct { ULONGLONG lun; ULONG os, reserved; } Lun;
typedef struct { ULONG bus, target; ULONGLONG session; ULONG luns; WCHAR name[224]; BOOLEAN kept; ULONGLONG reserved; Lun list[1]; } Mapping;
typedef struct {
  ULONG port; Options opt; ULONG kind; ULONGLONG security; Portal portal; ULONG user, pass, key; USHORT isid; BOOLEAN keep;
  WCHAR me[224], alias[256], target[224]; Mapping map; UCHAR keys[8];
} Login;
typedef struct { ULONG status; ULONGLONG session, conn; } Result;

ULONG WINAPI WmiOpenBlock(GUID *, ULONG, HANDLE *);
ULONG WINAPI WmiCloseBlock(HANDLE);
ULONG WINAPI WmiQueryAllDataW(HANDLE, ULONG *, void *);
ULONG WINAPI WmiExecuteMethodW(HANDLE, const WCHAR *, ULONG, ULONG, void *, ULONG *, void *);

static GUID ops = { 0xea4d82bf, 0x29da, 0x4e12, { 0x80, 0x0a, 0xe5, 0x43, 0x79, 0x64, 0x46, 0x2c } };
static GUID hba = { 0x58515bf3, 0x2f59, 0x4f37, { 0xb7, 0x4f, 0x85, 0xae, 0xec, 0x65, 0x2a, 0xd6 } };

static int instance(WCHAR *name, int max) {
  static UCHAR buf[65536]; HANDLE h; ULONG n = sizeof buf, e = WmiOpenBlock(&hba, 1, &h);
  if (e) { printf("open info %lu\n", e); return 0; }
  e = WmiQueryAllDataW(h, &n, buf); WmiCloseBlock(h);
  WNODE_ALL_DATA *w = (void *)buf;
  if (e || !w->InstanceCount) { printf("info %lu\n", e); return 0; }
  UCHAR *s = buf + *(ULONG *)(buf + w->OffsetInstanceNameOffsets); int k = *(USHORT *)s / 2; if (k >= max) return 0;
  memcpy(name, s + 2, k * 2); name[k] = 0; return 1;
}

int main(int c, char **v) {
  if (c < 4) return 2;
  WCHAR name[512]; int i;
  for (i = 0; !instance(name, 512); i++) { if (i == 5) return 3; Sleep(500); }
  printf("driver %ls\n", name);
  HANDLE h; ULONG e = WmiOpenBlock(&ops, 0x13, &h); if (e) { printf("open %lu\n", e); return 4; }
  unsigned a, b, d, f; if (sscanf(v[1], "%u.%u.%u.%u", &a, &b, &d, &f) != 4) return 2;
  for (i = 0; i < 6; i++) {
    static Login l; Result r = {0}; ULONG n = sizeof r;
    memset(&l, 0, sizeof l);
    l.port = i & 1 ? 0 : 0xffffffff; l.kind = 2; l.portal.port = atoi(v[2]); l.isid = 1;
    l.portal.addr.type = 1; l.portal.addr.v4 = a | b << 8 | d << 16 | f << 24;
    MultiByteToWideChar(CP_ACP, 0, v[1], -1, l.portal.addr.text, 257);
    wcscpy(l.me, L"iqn.1991-05.com.microsoft:winpe"); MultiByteToWideChar(CP_ACP, 0, v[3], -1, l.target, 224);
    l.map.bus = l.map.target = 0xffffffff;
    ULONG t = GetTickCount(); e = WmiExecuteMethodW(h, name, 30, sizeof l, &l, &n, &r);
    printf("login %d: error %lu status %lx session %llx size %lu, %lu ms\n", i, e, r.status, r.session, n, GetTickCount() - t);
    if (!e && !r.status) return 0;
    Sleep(1000);
  }
  return 1;
}
