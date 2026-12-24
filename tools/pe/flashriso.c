/* Connects an ISO of the FlashrNet server as a DVD drive in WinPE. WinPE has the iSCSI driver but not the program for it,
   so this asks the driver itself. Usage: flashriso <address> <port> <name> */
#include <winsock2.h>
#include <windows.h>
#include <setupapi.h>
#include <cfgmgr32.h>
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

/* Try-out: can this PC reach the server at all? */
static void reach(const char *ip, int port) {
  WSADATA w; WSAStartup(0x202, &w); ULONG t = GetTickCount();
  for (int i = 0; i < 20; i++) {
    SOCKET s = socket(AF_INET, SOCK_STREAM, 0); struct sockaddr_in a = { AF_INET, htons(port) }; a.sin_addr.s_addr = inet_addr(ip);
    int r = connect(s, (struct sockaddr *)&a, sizeof a), e = r ? WSAGetLastError() : 0; closesocket(s);
    printf("tcp %d: %d after %lu ms\n", i, e, GetTickCount() - t); if (!r) return; Sleep(500);
  }
}

/* Text in these structures starts with its length in bytes. */
static void counted(WCHAR *to, const WCHAR *t) { wcscpy(to + 1, t); to[0] = (WCHAR)(wcslen(t) * 2); }

static int instance(WCHAR *name, int max) {
  static UCHAR buf[65536]; HANDLE h; ULONG n = sizeof buf, e = WmiOpenBlock(&hba, 1, &h);
  if (e) { printf("open info %lu\n", e); return 0; }
  e = WmiQueryAllDataW(h, &n, buf); WmiCloseBlock(h);
  WNODE_ALL_DATA *w = (void *)buf;
  if (e || !w->InstanceCount) { printf("info %lu\n", e); return 0; }
  UCHAR *s = buf + *(ULONG *)(buf + w->OffsetInstanceNameOffsets); int k = *(USHORT *)s / 2; if (k >= max) return 0;
  memcpy(name, s + 2, k * 2); name[k] = 0; return 1;
}

/* The driver only starts by itself when the firmware passed on an iSCSI disk. Otherwise its device has to be made or started. */
static GUID scsi = { 0x4d36e97b, 0xe325, 0x11ce, { 0xbf, 0xc1, 0x08, 0x00, 0x2b, 0xe1, 0x03, 0x18 } };
static const char *way = "";
static void device(void) {
  SP_DEVINFO_DATA d = { sizeof d }; HDEVINFO l = SetupDiGetClassDevsW(NULL, L"ROOT", NULL, DIGCF_ALLCLASSES); int have = 0;
  for (DWORD i = 0; SetupDiEnumDeviceInfo(l, i, &d); i++) {
    WCHAR id[300] = L""; ULONG st = 0, pr = 0; SetupDiGetDeviceInstanceIdW(l, &d, id, 300, NULL);
    CONFIGRET r = CM_Get_DevNode_Status(&st, &pr, d.DevInst, 0); CharUpperW(id);
    if (!wcsstr(id, L"ISCSI")) continue;
    have = 1; printf("device %ls cr %lu status %lx problem %lu\n", id, r, st, pr);
    printf("enable %lu\n", CM_Enable_DevNode(d.DevInst, 0)); printf("setup %lu\n", CM_Setup_DevNode(d.DevInst, CM_SETUP_DEVNODE_READY));
  }
  SetupDiDestroyDeviceInfoList(l);
  if (have) return;
  /* The installer of Windows waits forever here, so this writes down itself what it would have: device, driver and settings. */
  static const WCHAR hw[] = L"Root\\iSCSIPrt\0"; DWORD e = 0, zero = 0; WCHAR id[300] = L"";
  struct { const WCHAR *name; DWORD v; } set[] = {
    { L"MaxTransferLength", 262144 }, { L"MaxBurstLength", 262144 }, { L"FirstBurstLength", 65536 }, { L"MaxRecvDataSegmentLength", 65536 },
    { L"MaxPendingRequests", 255 }, { L"MaxConnectionRetries", 0xffffffff }, { L"MaxRequestHoldTime", 60 }, { L"LinkDownTime", 15 }, { L"DelayBetweenReconnect", 5 },
    { L"TCPConnectTime", 15 }, { L"TCPDisconnectTime", 15 }, { L"WMIRequestTimeout", 30 }, { L"SrbTimeoutDelta", 15 }, { L"PortalRetryCount", 5 }, { L"NetworkReadyRetryCount", strcmp(way, "wmi2") ? 1 : 10 },
    { L"ErrorRecoveryLevel", 2 }, { L"ImmediateData", 1 }, { L"InitialR2T", 0 }, { L"EnableNOPOut", 0 }, { L"IPSecConfigTimeout", strcmp(way, "wmi3") ? 1 : 0 } };
  l = SetupDiCreateDeviceInfoList(&scsi, NULL); d.cbSize = sizeof d;
  if (!SetupDiCreateDeviceInfoW(l, L"iSCSIPrt", &scsi, L"Microsoft iSCSI Initiator", NULL, DICD_GENERATE_ID, &d)) e = GetLastError();
  if (!e && !SetupDiSetDeviceRegistryPropertyW(l, &d, SPDRP_HARDWAREID, (const BYTE *)hw, sizeof hw)) e = GetLastError();
  if (!e && !SetupDiRegisterDeviceInfo(l, &d, 0, NULL, NULL, NULL)) e = GetLastError();
  printf("made %lx\n", e); if (e) return;
  HKEY k = SetupDiCreateDevRegKeyW(l, &d, DICS_FLAG_GLOBAL, 0, DIREG_DRV, NULL, NULL), q;
  if (k == INVALID_HANDLE_VALUE) printf("key %lx\n", GetLastError());
  else {
    if (!RegCreateKeyExW(k, L"Parameters", 0, NULL, 0, KEY_WRITE, NULL, &q, NULL)) { for (unsigned i = 0; i < sizeof set / sizeof *set; i++) RegSetValueExW(q, set[i].name, 0, REG_DWORD, (const BYTE *)&set[i].v, 4); RegCloseKey(q); }
    RegCloseKey(k);
  }
  if (!SetupDiSetDeviceRegistryPropertyW(l, &d, SPDRP_SERVICE, (const BYTE *)L"iScsiPrt", 18)) printf("service %lx\n", GetLastError());
  if (!SetupDiSetDeviceRegistryPropertyW(l, &d, SPDRP_CONFIGFLAGS, (const BYTE *)&zero, 4)) printf("flags %lx\n", GetLastError());
  SetupDiGetDeviceInstanceIdW(l, &d, id, 300, NULL); DEVINST n; ULONG st = 0, pr = 0;
  CONFIGRET r = CM_Locate_DevNodeW(&n, id, CM_LOCATE_DEVNODE_NORMAL); printf("start %ls %lu", id, r);
  printf(" setup %lu", CM_Setup_DevNode(n, CM_SETUP_DEVNODE_RESET)); printf(" again %lu", CM_Setup_DevNode(n, CM_SETUP_DEVNODE_READY));
  printf(" look %lu", CM_Reenumerate_DevNode(n, CM_REENUMERATE_SYNCHRONOUS));
  r = CM_Get_DevNode_Status(&st, &pr, n, 0); printf(" cr %lu status %lx problem %lu\n", r, st, pr);
}

/* Never keeps the start of the PC waiting: the server has another way to hand over the files. */
static DWORD WINAPI enough(void *x) { (void)x; Sleep(150000); printf("too long\n"); ExitProcess(9); }

/* The request with which the driver asks the service for help */
static DWORD WINAPI serve(void *x) {
  (void)x; static UCHAR in[0x10840]; DWORD n = 0; GUID g = { 0x2accfe60, 0xc130, 0x11d2, { 0xb0, 0x82, 0x00, 0xa0, 0xc9, 0x1e, 0xfb, 0x8b } };
  HDEVINFO l = SetupDiGetClassDevsW(&g, NULL, NULL, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE); SP_DEVICE_INTERFACE_DATA d = { sizeof d };
  for (int i = 0; SetupDiEnumDeviceInterfaces(l, NULL, &g, i, &d); i++) {
    static BYTE b[2000]; SP_DEVICE_INTERFACE_DETAIL_DATA_W *t = (void *)b; t->cbSize = sizeof *t; if (!SetupDiGetDeviceInterfaceDetailW(l, &d, t, sizeof b, NULL, NULL)) continue;
    WCHAR u[600]; wcsncpy(u, t->DevicePath, 599); u[599] = 0; CharUpperW(u); if (!wcsstr(u, L"ISCSIPRT")) continue;
    HANDLE f = CreateFileW(t->DevicePath, GENERIC_READ | GENERIC_WRITE, 3, NULL, OPEN_EXISTING, 0, NULL); printf("port %ls %lu\n", t->DevicePath, f == INVALID_HANDLE_VALUE ? GetLastError() : 0);
    for (int t = 0; t < 6; t++) {
      memset(in, 0, sizeof in); ((ULONG *)in)[0] = 1; ((ULONG *)in)[2] = 0x438; ((ULONG *)in)[3] = 0x11; static UCHAR out[0x10878]; memset(out, 0, sizeof out);
      BOOL ok = DeviceIoControl(f, 0x4d038, in, sizeof in, out, sizeof out, &n, NULL);
      printf("request %d ok %d error %lu size %lu at %lu\n", t, ok, GetLastError(), n, GetTickCount());
      for (DWORD k = 0; k < sizeof out; k += 16) { int any = 0; for (int q = 0; q < 16; q++) any |= out[k + q]; if (!any) continue; printf("  %04lx", k); for (int q = 0; q < 16; q++) printf(" %02x", out[k + q]); printf("\n"); }
    }
  }
  return 0;
}

int main(int c, char **v) {
  if (c < 4) return 2;
  WCHAR name[512]; int i;
  if (c > 4) way = v[4];
  setvbuf(stdout, NULL, _IONBF, 0);
  CreateThread(NULL, 0, enough, NULL, 0, NULL);
  reach(v[1], atoi(v[2]));
  if (!instance(name, 512)) device();
  for (i = 0; !instance(name, 512); i++) { if (i == 10) return 3; Sleep(500); }
  printf("driver %ls\n", name);
  ULONG was = GetTickCount(); HANDLE h; ULONG e = WmiOpenBlock(&ops, 0x13, &h); if (e) { printf("open %lu\n", e); return 4; }
  printf("ready %lu ms\n", GetTickCount() - was);
  unsigned a, b, d, f; if (sscanf(v[1], "%u.%u.%u.%u", &a, &b, &d, &f) != 4) return 2;
  static const ULONGLONG sec[] = { 1, 0, 1, 1 };
  for (i = 0; i < 4; i++) {
    /* What the Windows service does when it starts: name of this PC, then a zero, then a request that stays open */
    if (i == 1) { static WCHAR me[224]; ULONG z = 0, st[4] = {0}, m = sizeof st; wcscpy(me + 1, L"iqn.1991-05.com.microsoft:winpe"); me[0] = 446;
      e = WmiExecuteMethodW(h, name, 92, sizeof me, me, &m, st); printf("name %lu %lx size %lu\n", e, st[0], m);
      m = sizeof st; e = WmiExecuteMethodW(h, name, 71, 4, &z, &m, st); printf("zero %lu %lx size %lu\n", e, st[0], m); }
    if (i == 2) CreateThread(NULL, 0, serve, NULL, 0, NULL), Sleep(1500);
    static Login l; Result r = {0}; ULONG n = sizeof r; WCHAR tx[224];
    memset(&l, 0, sizeof l);
    l.port = 0xffffffff; l.kind = 2; l.portal.port = atoi(v[2]); l.isid = 1; l.security = sec[i];
    l.portal.addr.type = 1; l.portal.addr.v4 = a | b << 8 | d << 16 | f << 24;
    counted(l.me, L"iqn.1991-05.com.microsoft:winpe");
    MultiByteToWideChar(CP_ACP, 0, v[3], -1, tx, 224); counted(l.target, tx);
    if (i == 3) { MultiByteToWideChar(CP_ACP, 0, v[1], -1, tx, 224); counted(l.portal.addr.text, tx); l.map.bus = l.map.target = 0; } else l.map.bus = l.map.target = 0xffffffff;
    ULONG t = GetTickCount(); e = WmiExecuteMethodW(h, name, 30, sizeof l, &l, &n, &r);
    printf("login %d: security %llx error %lu status %lx session %llx size %lu, %lu ms\n", i, sec[i], e, r.status, r.session, n, GetTickCount() - t);
    if (!e && !r.status) return 0;
    Sleep(1000);
  }
  return 1;
}
