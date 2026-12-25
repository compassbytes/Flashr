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
    { L"TCPConnectTime", 15 }, { L"TCPDisconnectTime", 15 }, { L"WMIRequestTimeout", 30 }, { L"SrbTimeoutDelta", 15 }, { L"PortalRetryCount", 5 }, { L"NetworkReadyRetryCount", 1 },
    { L"ErrorRecoveryLevel", 2 }, { L"ImmediateData", 1 }, { L"InitialR2T", 0 }, { L"EnableNOPOut", 0 }, { L"IPSecConfigTimeout", 1 } };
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


/* The driver asks the iSCSI service for its consent before every connection, and WinPE has no such service.
   This answers in its place, as long as the PC runs, so a lost connection comes back too. */
static HANDLE port(void) {
  static BYTE b[2000]; GUID g = { 0x2accfe60, 0xc130, 0x11d2, { 0xb0, 0x82, 0x00, 0xa0, 0xc9, 0x1e, 0xfb, 0x8b } };
  HDEVINFO l = SetupDiGetClassDevsW(&g, NULL, NULL, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE); SP_DEVICE_INTERFACE_DATA d = { sizeof d }; HANDLE f = INVALID_HANDLE_VALUE;
  for (int i = 0; f == INVALID_HANDLE_VALUE && SetupDiEnumDeviceInterfaces(l, NULL, &g, i, &d); i++) {
    SP_DEVICE_INTERFACE_DETAIL_DATA_W *t = (void *)b; WCHAR u[600]; t->cbSize = sizeof *t;
    if (!SetupDiGetDeviceInterfaceDetailW(l, &d, t, sizeof b, NULL, NULL)) continue;
    wcsncpy(u, t->DevicePath, 599); u[599] = 0; CharUpperW(u);
    if (wcsstr(u, L"ISCSIPRT")) f = CreateFileW(t->DevicePath, GENERIC_READ | GENERIC_WRITE, 3, NULL, OPEN_EXISTING, 0, NULL);
  }
  SetupDiDestroyDeviceInfoList(l); return f;
}
typedef struct { ULONG version, pad, size, what; ULONGLONG a, id; UCHAR rest[0x10820]; } Ask;
static int answer(void) {
  static Ask in, out; static UCHAR more[0x10878]; HANDLE f = port(), r = port(); DWORD n; int bad = 0;
  if (f == INVALID_HANDLE_VALUE || r == INVALID_HANDLE_VALUE) return 5;
  while (bad < 200) {
    memset(&in, 0, sizeof in); in.version = 1; in.size = 0x438; in.what = 0x11; memset(more, 0, sizeof more);
    if (!DeviceIoControl(f, 0x4d038, &in, sizeof in, more, sizeof more, &n, NULL) || n < 0x20) { bad++; Sleep(50); continue; }
    Ask *q = (void *)more; if (q->what != 5) continue;
    memset(&out, 0, 0x840); out.version = 1; out.size = 0x438; out.what = 0x0e; out.id = q->a;
    DeviceIoControl(r, 0x4d038, &out, 0x840, NULL, 0, &n, NULL); bad = 0;
  }
  return 6;
}

/* Tells the server that this did not work here: then the next start connects the drive another way. */
static int failed(char **v, int why) {
  WSADATA w; WSAStartup(0x202, &w); SOCKET s = socket(AF_INET, SOCK_STREAM, 0); struct sockaddr_in a = { AF_INET, htons(atoi(v[2])) }; a.sin_addr.s_addr = inet_addr(v[1]);
  const char *n = strrchr(v[3], ':'); char t[200]; if (!n || strncmp(n, ":iso", 4)) return why; printf("failed %d\n", why);
  if (!connect(s, (struct sockaddr *)&a, sizeof a)) { int k = snprintf(t, sizeof t, "GET /w/%d/nodisc HTTP/1.1\r\nHost: flashr\r\nConnection: close\r\n\r\n", atoi(n + 4)); send(s, t, k, 0); recv(s, t, sizeof t, 0); }
  closesocket(s); return why;
}

/* Never keeps the start of the PC waiting: the server has another way to hand over the files. */
static DWORD WINAPI enough(void *v) { Sleep(60000); ExitProcess(failed(v, 9)); }

int main(int c, char **v) {
  if (c == 2 && !strcmp(v[1], "answer")) return answer();
  if (c < 4) return 2;
  WCHAR name[512], me[MAX_PATH + 20]; int i;
  setvbuf(stdout, NULL, _IONBF, 0);
  CreateThread(NULL, 0, enough, v, 0, NULL);
  if (!instance(name, 512)) device();
  for (i = 0; !instance(name, 512); i++) { if (i == 100) return failed(v, 3); Sleep(50); }
  HANDLE h; ULONG e = WmiOpenBlock(&ops, 0x13, &h); if (e) { printf("open %lu\n", e); return failed(v, 4); }
  { STARTUPINFOW s = { sizeof s }; PROCESS_INFORMATION p; me[0] = '"'; i = GetModuleFileNameW(NULL, me + 1, MAX_PATH); wcscpy(me + 1 + i, L"\" answer"); if (CreateProcessW(NULL, me, NULL, NULL, FALSE, CREATE_NO_WINDOW, NULL, NULL, &s, &p)) { CloseHandle(p.hThread); CloseHandle(p.hProcess); } }
  unsigned a, b, d, f; if (sscanf(v[1], "%u.%u.%u.%u", &a, &b, &d, &f) != 4) return 2;
  for (i = 0; i < 5; i++) {
    static Login l; Result r = {0}; ULONG n = sizeof r; WCHAR tx[224];
    memset(&l, 0, sizeof l);
    l.port = 0xffffffff; l.kind = 2; l.portal.port = atoi(v[2]); l.isid = 1; l.security = 1;
    l.portal.addr.type = 1; l.portal.addr.v4 = a | b << 8 | d << 16 | f << 24;
    counted(l.me, L"iqn.1991-05.com.microsoft:winpe");
    MultiByteToWideChar(CP_ACP, 0, v[3], -1, tx, 224); counted(l.target, tx);
    l.map.bus = l.map.target = 0xffffffff;
    ULONG t = GetTickCount(); e = WmiExecuteMethodW(h, name, 30, sizeof l, &l, &n, &r);
    printf("login %d: error %lu status %lx, %lu ms\n", i, e, r.status, GetTickCount() - t);
    if (!e && (!r.status || r.status == 0xefff003f)) return 0;
    Sleep(500);
  }
  return failed(v, 1);
}
